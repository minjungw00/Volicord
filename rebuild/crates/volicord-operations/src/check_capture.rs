//! Source-bound Checkpoint admission. Explicit reported assertions are validated
//! against retained stream coordinates; process exit never manufactures a pass.
use crate::operations::new_operation_id;
use crate::{CommandVerificationDraft, Error, LocalOperations};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use volicord_context::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkCheckRecording {
    #[serde(with = "volicord_context::check_work_id")]
    pub work_item_id: ContextItemId,
    #[serde(with = "volicord_context::check_source_id")]
    pub source_id: SourceId,
    pub assertion_state: AssertionState,
    pub assertion_evidence: Option<AssertionEvidence>,
    pub retest: Option<CheckRetestBasis>,
    pub outcome: String,
    pub next_step: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct WorkCheckReceipt {
    #[serde(with = "volicord_context::check_checkpoint_id")]
    pub checkpoint_id: CheckpointId,
    pub checkpoint_revision: u64,
    #[serde(with = "volicord_context::check_source_id")]
    pub source_id: SourceId,
    #[serde(with = "volicord_context::check_work_id")]
    pub work_item_id: ContextItemId,
    pub effective_work_state: &'static str,
    pub process_outcome: WorkCheckProcessOutcome,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorkCheckProcessOutcome {
    pub exit_code: Option<i32>,
    pub termination: String,
    pub process_tree_cleanup: Option<String>,
    pub operation_state: String,
}
impl LocalOperations {
    pub fn record_work_check(
        &self,
        project: ProjectId,
        request: WorkCheckRecording,
    ) -> Result<WorkCheckReceipt, Error> {
        let _mutation = self.layout().acquire_mutation_lock()?;
        let basis = self.canonical_basis(project)?;
        let work = basis
            .context_items
            .iter()
            .find(|w| w.id == request.work_item_id && w.role == ContextItemRole::Goal)
            .ok_or_else(|| Error::new("Work unavailable in Project"))?;
        let effective_work_state = basis
            .checkpoint_history
            .iter()
            .chain(&basis.latest_checkpoint)
            .filter(|checkpoint| {
                checkpoint.work_item_id == Some(work.id) && !checkpoint.is_scoped_check_report()
            })
            .max_by_key(|checkpoint| (checkpoint.recorded_at, checkpoint.id))
            .map_or("open", |checkpoint| checkpoint.work_state.as_str());
        let observation = self
            .retained_source_observation(&basis, work.id, request.source_id)?
            .ok_or_else(|| {
                Error::new("exact command observation unavailable; cannot attach check")
            })?;
        let detail = &observation.detail;
        if detail["kind"] != "command"
            || detail["check_capture"]["authority"] != "explicit_local_capture"
        {
            return Err(Error::new("Source has no explicit local check declaration"));
        }
        let source = basis
            .sources
            .iter()
            .find(|s| s.source.id == request.source_id && s.availability == Availability::Available)
            .ok_or_else(|| Error::new("Command Source unavailable"))?;
        let SourcePayload::CommandExecution {
            invocation_fingerprint,
            outcome,
            ..
        } = &source.source.payload
        else {
            return Err(Error::new("not a Command Source"));
        };
        if request.assertion_state == AssertionState::Passed
            && (outcome.exit_code != Some(0)
                || outcome.termination != CommandTermination::Exited
                || detail["timeout_detected"] != false
                || detail["cancellation_requested"] != false)
        {
            return Err(Error::new(
                "passed assertion contradicts process termination",
            ));
        }
        if let Some(evidence) = &request.assertion_evidence {
            let stream = match evidence.stream {
                AssertionStream::Stdout => "stdout",
                AssertionStream::Stderr => "stderr",
            };
            let body = detail[stream]["body"]
                .as_str()
                .ok_or_else(|| Error::new("assertion stream unavailable"))?;
            let slice = body
                .get(evidence.start_byte..evidence.end_byte)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| Error::new("invalid assertion evidence coordinates"))?;
            if format!("{:x}", Sha256::digest(slice.as_bytes())) != evidence.sha256 {
                return Err(Error::new("assertion evidence hash mismatch"));
            }
        }
        let body = serde_json::to_value(&observation)
            .map_err(|e| Error::with_source("cannot inspect observation", e))?;
        let mut run = captured_check_run(
            work.id,
            work.revision,
            body["analysis_snapshot_id"]
                .as_str()
                .ok_or_else(|| Error::new("analysis missing"))?,
            body["repository_snapshot_id"]
                .as_str()
                .ok_or_else(|| Error::new("repository missing"))?,
            serde_json::from_value(body["repository_source_id"].clone())
                .map_err(|e| Error::with_source("repository Source missing", e))?,
            invocation_fingerprint,
            detail,
        )?
        .ok_or_else(|| Error::new("captured check basis missing"))?;
        run.assertion_state = request.assertion_state;
        run.assertion_evidence = request.assertion_evidence;
        run.retest = request.retest;
        // The relation is recorded even when its stated comparison cannot be
        // supported. Readers expose non-comparability, never repair causality.
        if let Some(previous) = &run.retest {
            let checkpoint = basis
                .checkpoint_history
                .iter()
                .find(|c| {
                    c.id == previous.checkpoint_id
                        && c.revision == previous.checkpoint_revision
                        && c.work_item_id == Some(work.id)
                })
                .ok_or_else(|| {
                    Error::new("retest requires an exact same-Work Checkpoint revision")
                })?;
            let prior = checkpoint
                .verification
                .get(previous.verification_index)
                .filter(|v| v.source_id == Some(previous.source_id))
                .and_then(|v| v.scoped_run.as_ref())
                .ok_or_else(|| {
                    Error::new("retest must name a previously recorded scoped execution")
                })?;
            if prior.ended_at_unix_micros >= run.started_at_unix_micros
                || previous.source_id == request.source_id
            {
                return Err(Error::new(
                    "retest must follow a different recorded execution",
                ));
            }
        }
        // No statement of current whole-tree coverage or acceptance is made.
        let operation_state = detail["operation_state"]
            .as_str()
            .ok_or_else(|| Error::new("missing command operation state"))?;
        let execution_complete =
            operation_state == "succeeded" && detail["process_tree_cleanup"] == "NotRequired";
        let state = match run.assertion_state {
            AssertionState::Passed if execution_complete => VerificationState::Passed,
            AssertionState::Failed => VerificationState::Failed,
            AssertionState::Passed | AssertionState::NotObserved => VerificationState::Partial,
        };
        let mut known_limits = vec!["Explicit local capture; assertions and coverage are operator reports grounded to stream coordinates. Artifact end-point samples are not an atomic snapshot or proof of whole-tree coverage. Trusted-host capture and human acceptance are unobserved.".into()];
        if run.assertion_state == AssertionState::Passed && !execution_complete {
            known_limits.push(
                "The reported assertion passed. Overall command completion remains unconfirmed."
                    .into(),
            );
        }
        let mut store = self.open_canonical()?;
        let checkpoint = store
            .record_checkpoint(
                new_operation_id()?,
                project,
                CheckpointDraft {
                    expected_project_revision: basis.project.revision,
                    work_item_id: Some(work.id),
                    kind: CheckpointKind::Pause,
                    goal: work.statement.clone(),
                    work_state: WorkState::Paused,
                    state_change: None,
                    source_basis: vec![request.source_id, run.repository_source_id],
                    changed_source_basis: vec![],
                    changed_paths: vec![],
                    applied_decisions: vec![],
                    verification: vec![VerificationFact {
                        state,
                        source_id: Some(request.source_id),
                        outcome: Some(request.outcome),
                        scoped_run: Some(run),
                    }],
                    user_review: UserReviewFact {
                        state: UserReviewState::NotRequested,
                        source_id: None,
                    },
                    user_acceptance: UserAcceptanceFact {
                        state: UserAcceptanceState::NotRequested,
                        source_id: None,
                    },
                    known_limits,
                    non_goals: vec![],
                    open_questions: vec![],
                    next_step: request.next_step,
                    handoff_to: None,
                },
            )
            .map_err(|e| Error::with_source("cannot record scoped check Checkpoint", e))?
            .value;
        Ok(WorkCheckReceipt {
            checkpoint_id: checkpoint.id,
            checkpoint_revision: checkpoint.revision,
            source_id: request.source_id,
            work_item_id: work.id,
            effective_work_state,
            process_outcome: WorkCheckProcessOutcome {
                exit_code: outcome.exit_code,
                termination: match outcome.termination {
                    CommandTermination::Exited => "exited",
                    CommandTermination::Signaled => "signaled",
                    CommandTermination::SpawnFailed => "spawn_failed",
                    CommandTermination::Indeterminate => "indeterminate",
                }
                .into(),
                process_tree_cleanup: detail["process_tree_cleanup"].as_str().map(str::to_owned),
                operation_state: operation_state.to_owned(),
            },
        })
    }
}

pub(crate) fn validate_terminal_capture(
    basis: &CanonicalReadBasis,
    work: ContextItemId,
    request: &CommandVerificationDraft,
) -> Result<(), Error> {
    let Some(id) = request.captured_source_id else {
        return Ok(());
    };
    let invalid = || {
        Error::new("terminal verification must match the exact same-Work recorded check Source, label, JSON program/argv, and observed exit and termination")
    };
    let source = basis
        .sources
        .iter()
        .find(|row| row.source.id == id && row.source.project_id == basis.project.id)
        .ok_or_else(invalid)?;
    let SourcePayload::CommandExecution {
        command_label,
        invocation_fingerprint,
        outcome,
        capture_fingerprint: Some(_),
        ..
    } = &source.source.payload
    else {
        return Err(invalid());
    };
    let mut attached = basis
        .checkpoint_history
        .iter()
        .filter(|checkpoint| checkpoint.work_item_id == Some(work))
        .flat_map(|checkpoint| &checkpoint.verification)
        .filter(|fact| {
            fact.source_id == Some(id)
                && fact.scoped_run.as_ref().is_some_and(|run| {
                    run.work_item_id == work
                        && run.invocation_fingerprint == *invocation_fingerprint
                })
        })
        .peekable();
    let invocation = request.command_invocation.as_deref().ok_or_else(invalid)?;
    let command: TerminalCaptureInvocation =
        serde_json::from_str(invocation).map_err(|_| invalid())?;
    let descriptor = serde_json::to_vec(&(command.program, command.args)).map_err(|_| invalid())?;
    if attached.peek().is_none()
        || format!("sha256:{:x}", Sha256::digest(descriptor)) != *invocation_fingerprint
        || request.command_label.as_ref() != Some(command_label)
        || request.termination != Some(outcome.termination)
        || request.exit_code != outcome.exit_code
    {
        return Err(invalid());
    }
    if request.state == VerificationState::Passed
        && !attached.any(|fact| fact.state == VerificationState::Passed)
    {
        return Err(Error::new(
            "terminal verification can only report Passed for a captured check recorded as Passed",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerminalCaptureInvocation {
    program: String,
    args: Vec<String>,
}

pub(crate) fn captured_check_run(
    work: ContextItemId,
    revision: u64,
    analysis: &str,
    repository: &str,
    repository_source: SourceId,
    invocation: &str,
    detail: &serde_json::Value,
) -> Result<Option<ScopedCheckRun>, Error> {
    let capture = &detail["check_capture"];
    if capture.is_null() {
        return Ok(None);
    }
    let string = |name: &str| {
        detail[name]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::new(format!("missing command {name}")))
    };
    Ok(Some(ScopedCheckRun {
        work_item_id: work,
        work_revision: revision,
        declaration: serde_json::from_value(capture["declaration"].clone())
            .map_err(|e| Error::with_source("invalid captured check declaration", e))?,
        artifacts: serde_json::from_value(capture["artifacts"].clone())
            .map_err(|e| Error::with_source("invalid captured check artifacts", e))?,
        operation_id: string("operation_id")?,
        invocation_fingerprint: invocation.into(),
        analysis_snapshot_id: analysis.into(),
        repository_snapshot_id: repository.into(),
        repository_source_id: repository_source,
        started_at_unix_micros: detail["started_at_unix_micros"]
            .as_i64()
            .ok_or_else(|| Error::new("missing start"))?,
        ended_at_unix_micros: detail["ended_at_unix_micros"]
            .as_i64()
            .ok_or_else(|| Error::new("missing end"))?,
        target_unchanged_during_run: capture["target_unchanged_during_run"]
            .as_bool()
            .ok_or_else(|| Error::new("missing target stability"))?,
        assertion_state: AssertionState::NotObserved,
        assertion_evidence: None,
        retest: None,
    }))
}
