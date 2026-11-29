//! Common verification warning rules for indexed catalogue facts and full Work reads.
use super::{
    ReportedCheckState, RetestComparison, VerificationApplicability, VerificationReading,
    VerificationReference, WorkVerificationReport,
};
use std::collections::BTreeSet;
use volicord_context::AssertionState;

pub(super) fn resolves_failed_report(
    state: ReportedCheckState,
    comparison: &RetestComparison,
) -> Option<&VerificationReference> {
    if let (
        ReportedCheckState::Passed,
        RetestComparison::Comparable {
            previous,
            later_assertion: AssertionState::Passed,
            ..
        },
    ) = (state, comparison)
    {
        Some(previous)
    } else {
        None
    }
}

pub(super) struct WarningIndex<Report, Checkpoint> {
    resolved: BTreeSet<Report>,
    passing_checkpoints: BTreeSet<Checkpoint>,
    latest_pass: Option<i64>,
}

impl<Report: Ord, Checkpoint: Ord> WarningIndex<Report, Checkpoint> {
    pub(super) fn new(resolved: impl IntoIterator<Item = Report>) -> Self {
        Self {
            resolved: resolved.into_iter().collect(),
            passing_checkpoints: BTreeSet::new(),
            latest_pass: None,
        }
    }

    pub(super) fn record_pass(&mut self, checkpoint: Checkpoint, observed_at: i64) {
        self.passing_checkpoints.insert(checkpoint);
        self.latest_pass = self.latest_pass.max(Some(observed_at));
    }

    fn historical(&self, report: &Report, before_recorded_change: bool) -> bool {
        before_recorded_change || self.resolved.contains(report)
    }

    pub(super) fn unresolved_failure(
        &self,
        state: ReportedCheckState,
        report: &Report,
        before_recorded_change: bool,
    ) -> bool {
        state == ReportedCheckState::Failed && !self.historical(report, before_recorded_change)
    }

    pub(super) fn has_later_or_same_checkpoint_pass(
        &self,
        checkpoint: &Checkpoint,
        observed_at: i64,
    ) -> bool {
        self.latest_pass.is_some_and(|time| time > observed_at)
            || self.passing_checkpoints.contains(checkpoint)
    }
}

/// Current warning classification over the original report order.
pub struct WorkVerificationWarnings<'a> {
    checks: &'a [VerificationReading],
    index: WarningIndex<&'a VerificationReference, &'a str>,
}

impl WorkVerificationReport {
    pub fn warnings(&self) -> WorkVerificationWarnings<'_> {
        let mut index = WarningIndex::new(self.checks.iter().filter_map(|check| {
            resolves_failed_report(check.reported_state, &check.retest_comparison)
        }));
        for check in &self.checks {
            if check.reported_state == ReportedCheckState::Passed {
                index.record_pass(
                    check.original.checkpoint_id.as_str(),
                    check.reported_at_unix_micros,
                );
            }
        }
        WorkVerificationWarnings {
            checks: &self.checks,
            index,
        }
    }
}

impl<'a> WorkVerificationWarnings<'a> {
    pub fn historical(&self, check: &'a VerificationReading) -> bool {
        self.index
            .historical(&&check.original, before_recorded_change(check))
    }

    pub fn historical_reference(&self, reference: &VerificationReference) -> bool {
        self.checks
            .iter()
            .any(|check| &check.original == reference && self.historical(check))
    }

    pub fn unresolved_failures(
        &self,
    ) -> impl Iterator<Item = (usize, &'a VerificationReading)> + '_ {
        self.checks.iter().enumerate().filter(|(_, check)| {
            self.index.unresolved_failure(
                check.reported_state,
                &&check.original,
                before_recorded_change(check),
            )
        })
    }

    pub fn has_pass_alongside_unresolved_failure(&self) -> bool {
        self.unresolved_failures().any(|(_, check)| {
            self.index.has_later_or_same_checkpoint_pass(
                &check.original.checkpoint_id.as_str(),
                check.reported_at_unix_micros,
            )
        })
    }
}

fn before_recorded_change(check: &VerificationReading) -> bool {
    check.applicability == VerificationApplicability::HistoricalAfterRecordedChange
}
