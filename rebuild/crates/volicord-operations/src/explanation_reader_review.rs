//! Explicit host reader review. Bindings never establish semantic or Human approval.
use crate::{Error, LocalOperations};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use volicord_context::{CanonicalReadBasis, ProjectId};
use volicord_projections::{
    explanation_text_hash, reader_review_obligations, validate_explanation,
    ExplanationFailureReason, ExplanationParagraph, ExplanationQuestion, ExplanationRealization,
    ExplanationSubject,
};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReaderReviewOutcome {
    Addressed,
    NotApplicable,
    InsufficientEvidence,
    NeedsRevision,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderReviewCheck {
    pub obligation: String,
    pub outcome: ReaderReviewOutcome,
    pub rationale: String,
    pub unit_indices: Vec<usize>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationReaderReview {
    pub realization: ExplanationRealization,
    pub checks: Vec<ReaderReviewCheck>,
    #[serde(default)]
    pub comparison_article_publication: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReaderReviewRecord {
    format_kind: String,
    format_version: u32,
    project_id: String,
    subject: ExplanationSubject,
    language: String,
    production_id: String,
    plan_fingerprint: String,
    pub(crate) realization_fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) comparison_article_publication: Option<String>,
    pub(crate) checks: Vec<ReaderReviewCheck>,
}

pub(crate) fn realization_fingerprint(
    realization: &ExplanationRealization,
) -> Result<String, Error> {
    serde_json::to_string(realization)
        .map(|value| explanation_text_hash(&value))
        .map_err(|e| Error::with_source("reader review realization encoding failed", e))
}

fn validate_checks(
    subject: ExplanationSubject,
    checks: &[ReaderReviewCheck],
    units: Option<&[ExplanationParagraph]>,
) -> Result<(), Error> {
    let expected = reader_review_obligations(subject);
    if expected.is_empty() || checks.len() != expected.len() {
        return Err(Error::new(
            "reader review requires every obligation for this scope exactly once",
        ));
    }
    let mut seen = BTreeSet::new();
    for check in checks {
        if !expected.contains(&check.obligation.as_str()) || !seen.insert(check.obligation.as_str())
        {
            return Err(Error::new("unknown or duplicate reader review obligation"));
        }
        if check.outcome == ReaderReviewOutcome::NotApplicable
            && matches!(
                check.obligation.as_str(),
                "grounding_and_limits" | "readable_structure" | "language_review"
            )
        {
            return Err(Error::new("grounding/limits, readable structure and language review always apply; missing evidence or inability to review stays incomplete"));
        }
        if check.outcome == ReaderReviewOutcome::NotApplicable
            && check.obligation == "state_and_next_action"
            && matches!(
                subject,
                ExplanationSubject::Work(_) | ExplanationSubject::WorkSummary(_)
            )
        {
            return Err(Error::new(
                "current state and next action apply to every Work article and summary",
            ));
        }
        if let Some(units) = units.filter(|_| check.obligation == "state_and_next_action") {
            let referenced = |question| {
                units.iter().enumerate().all(|(index, unit)| {
                    unit.question != question || check.unit_indices.contains(&index)
                })
            };
            if check.outcome == ReaderReviewOutcome::Addressed
                && (!referenced(ExplanationQuestion::NextStep)
                    || !referenced(ExplanationQuestion::Synopsis))
            {
                return Err(Error::new("state and next-action review must include every exact Synopsis and NextStep unit"));
            }
        }
        if check.rationale.trim().is_empty()
            || check.rationale.len() > 1536
            || check.rationale.contains('\0')
        {
            return Err(Error::new("reader review needs a concrete rationale within 1536 UTF-8 bytes; missing evidence is insufficient, not non-applicability"));
        }
        if check.unit_indices.len() > 128
            || check.unit_indices.iter().collect::<BTreeSet<_>>().len() != check.unit_indices.len()
            || units.is_some_and(|units| check.unit_indices.iter().any(|i| *i >= units.len()))
            || (check.outcome == ReaderReviewOutcome::Addressed && check.unit_indices.is_empty())
        {
            return Err(Error::new("reader review unit references must be exact, unique and in bounds; addressed needs actual units"));
        }
        if check.obligation == "language_review"
            && check.outcome == ReaderReviewOutcome::Addressed
            && units.is_some_and(|units| {
                check.unit_indices.iter().copied().collect::<BTreeSet<_>>()
                    != (0..units.len()).collect()
            })
        {
            return Err(Error::new("positive language review must cover every exact unit, including unchanged text; include diagram wording in the same whole-realization review"));
        }
        if let Some(units) = units.filter(|_| check.obligation == "purpose_and_journey") {
            let introduction = units
                .iter()
                .position(|unit| unit.question == ExplanationQuestion::Synopsis)
                .or_else(|| {
                    units
                        .iter()
                        .position(|unit| unit.question == ExplanationQuestion::Purpose)
                });
            match check.outcome {
                ReaderReviewOutcome::NotApplicable => {
                    return Err(Error::new("repository purpose and journey apply to the repository article; record insufficient evidence if needed"));
                }
                ReaderReviewOutcome::Addressed
                    if !introduction.is_some_and(|index| check.unit_indices.contains(&index)) =>
                {
                    return Err(Error::new("positive repository purpose review must reference the exact Synopsis or Purpose used in Overview"));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

impl ReaderReviewRecord {
    pub(crate) fn complete(&self) -> bool {
        self.checks.iter().all(|check| {
            matches!(
                check.outcome,
                ReaderReviewOutcome::Addressed | ReaderReviewOutcome::NotApplicable
            )
        })
    }
}

impl LocalOperations {
    pub(crate) fn summary_comparison_article(
        &self,
        canonical: &CanonicalReadBasis,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<Option<String>, Error> {
        let ExplanationSubject::WorkSummary(work) = subject else {
            return Ok(None);
        };
        let article = ExplanationSubject::Work(work);
        let records = self.explanation_dependencies(canonical.project.id)?;
        match self.permitted_publication_from(canonical, &records, article, language) {
            Ok((current, id)) => {
                let plan = self.prepare_subject_explanation(canonical, article, language)?;
                Ok((current.realization.plan_fingerprint == plan.fingerprint).then_some(id))
            }
            Err(error) if error.reading_failure().is_some() => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Review an admitted draft before normal production recording, not a model call.
    pub fn assess_explanation_reader(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        production_id: &str,
        review: ExplanationReaderReview,
    ) -> Result<Value, Error> {
        let _mutation = self.layout().acquire_mutation_lock()?;
        let plan = self.prepare_explanation(project, subject, language)?;
        self.validate_explanation_production(
            project,
            subject,
            language,
            production_id,
            &plan.fingerprint,
        )?;
        validate_explanation(&plan, &review.realization).map_err(Error::new)?;
        validate_checks(
            subject,
            &review.checks,
            Some(&review.realization.paragraphs),
        )?;
        if matches!(subject, ExplanationSubject::Decision(_))
            && plan.evidence.iter().any(|item| {
                item.key == "question_context" && item.content["availability"] == "Available"
            })
        {
            let opening = review
                .realization
                .paragraphs
                .iter()
                .position(|unit| unit.question == ExplanationQuestion::Synopsis);
            let compares_question = review.checks.iter().any(|check| {
                check.obligation == "question_and_alternatives"
                    && check.outcome == ReaderReviewOutcome::Addressed
            });
            if compares_question
                && !opening.is_some_and(|index| {
                    review.realization.paragraphs[index]
                        .evidence_keys
                        .iter()
                        .any(|key| key == "question_context")
                        && review.checks.iter().any(|check| {
                            check.obligation == "question_and_alternatives"
                                && check.unit_indices.contains(&index)
                        })
                })
            {
                return Err(Error::new("positive Decision review must name the opening Synopsis grounded in the exact Question context"));
            }
        }
        let canonical = self.canonical_basis(project)?;
        let comparison_article_publication =
            self.summary_comparison_article(&canonical, subject, language)?;
        if review.comparison_article_publication != comparison_article_publication {
            return Err(Error::new("reader review must name the current same-language Work article publication it compared; inspect status and reread the exact article"));
        }
        let sources = if matches!(subject, ExplanationSubject::Decision(_)) {
            vec![]
        } else {
            self.validate_subject_sources(&canonical, subject, &review.realization)?
                .dependencies
        };
        let record = ReaderReviewRecord {
            format_kind: "volicord_explanation_reader_review".into(),
            format_version: 1,
            project_id: project.to_string(),
            subject,
            language: language.into(),
            production_id: production_id.into(),
            plan_fingerprint: plan.fingerprint.clone(),
            realization_fingerprint: realization_fingerprint(&review.realization)?,
            comparison_article_publication,
            checks: review.checks,
        };
        let encoded = serde_json::to_string(&record)
            .map_err(|e| Error::with_source("reader review encoding failed", e))?;
        if encoded.len() > 16_384 {
            return Err(Error::new(format!("reader review metadata needs {} bytes; bound is 16384, preserve the obligation and report pressure", encoded.len())));
        }
        self.store_production_metadata(
            &plan,
            format!("explanation-reader-review:{production_id}"),
            encoded,
            &sources,
        )?;
        let mut status = self.explanation_production_status(project, subject, language)?;
        status["read_only"] = json!(false);
        status["metadata_written"] = json!(true);
        Ok(status)
    }

    pub(crate) fn explanation_reader_review(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        production_id: &str,
        fingerprint: &str,
    ) -> Result<Option<ReaderReviewRecord>, Error> {
        let Some(content) = self.read_production_metadata(
            project,
            &format!("explanation-reader-review:{production_id}"),
        )?
        else {
            return Ok(None);
        };
        let value: Value = serde_json::from_str(&content).map_err(|_| {
            Error::new("reader review metadata corrupt; explicitly produce a fresh refinement, then review its exact realization")
                .with_reading_failure(ExplanationFailureReason::Corrupt)
        })?;
        if value["format_kind"] != "volicord_explanation_reader_review"
            || value["format_version"] != 1
        {
            return Err(
                Error::new("reader review metadata unsupported; explicitly produce a fresh refinement, then review its exact realization")
                    .with_reading_failure(ExplanationFailureReason::Unsupported),
            );
        }
        let record: ReaderReviewRecord = serde_json::from_value(value).map_err(|_| {
            Error::new("reader review metadata malformed; explicitly produce a fresh refinement, then review its exact realization")
                .with_reading_failure(ExplanationFailureReason::Corrupt)
        })?;
        if record.project_id != project.to_string()
            || record.subject != subject
            || record.language != language
            || record.production_id != production_id
            || record.plan_fingerprint != fingerprint
        {
            return Err(Error::new(
                "reader review belongs to another Project, subject, language or preparation",
            ));
        }
        validate_checks(subject, &record.checks, None)?;
        Ok(Some(record))
    }

    pub(crate) fn validate_production_reader_review(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        production_id: &str,
        realization: &ExplanationRealization,
    ) -> Result<(), Error> {
        if reader_review_obligations(subject).is_empty() {
            return Ok(());
        }
        let record = self.explanation_reader_review(project, subject, language, production_id, &realization.plan_fingerprint)?
            .ok_or_else(|| Error::new("publication needs an explicit exact-realization host reader review before record; inspect reader_review_obligations and use production-review/action=review"))?;
        if record.realization_fingerprint != realization_fingerprint(realization)? {
            return Err(Error::new("realization changed after reader review; reread all changed units, claims and diagram roles and explicitly review the exact realization again"));
        }
        if matches!(subject, ExplanationSubject::WorkSummary(_)) {
            let canonical = self.canonical_basis(project)?;
            if record.comparison_article_publication
                != self.summary_comparison_article(&canonical, subject, language)?
            {
                return Err(Error::new("same-language Work article changed after summary review; compare the summary with the finalized article and review again before record"));
            }
        }
        validate_checks(subject, &record.checks, Some(&realization.paragraphs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_reader_review_covers_summary_and_next_action_independently() -> Result<(), Error> {
        let subject =
            ExplanationSubject::Work(volicord_context::ContextItemId::from_bytes([3; 16]));
        let units =
            [ExplanationQuestion::Synopsis, ExplanationQuestion::NextStep].map(|question| {
                ExplanationParagraph {
                    question,
                    text: "Grounded review control".into(),
                    evidence_keys: vec![],
                    citations: vec![],
                }
            });
        let mut checks: Vec<_> = reader_review_obligations(subject)
            .iter()
            .map(|obligation| ReaderReviewCheck {
                obligation: (*obligation).into(),
                outcome: ReaderReviewOutcome::Addressed,
                rationale: "Review control".into(),
                unit_indices: vec![0, 1],
            })
            .collect();
        validate_checks(subject, &checks, Some(&units))?;
        let direction = checks
            .iter_mut()
            .find(|check| check.obligation == "state_and_next_action")
            .ok_or_else(|| Error::new("missing direction obligation"))?;
        direction.unit_indices = vec![0];
        assert!(validate_checks(subject, &checks, Some(&units)).is_err());
        Ok(())
    }

    #[test]
    fn repository_review_names_the_intro_used_by_overview() -> Result<(), Error> {
        let subject = ExplanationSubject::Repository(
            volicord_repository_intelligence::AnalysisSnapshotId::from_hex(&"01".repeat(32))
                .map_err(Error::new)?,
        );
        let unit = |question| ExplanationParagraph {
            question,
            text: "Grounded review control".into(),
            evidence_keys: vec![],
            citations: vec![],
        };
        let mut units = [
            unit(ExplanationQuestion::Purpose),
            unit(ExplanationQuestion::Narrative),
        ];
        let mut checks: Vec<_> = reader_review_obligations(subject)
            .iter()
            .map(|obligation| ReaderReviewCheck {
                obligation: (*obligation).into(),
                outcome: ReaderReviewOutcome::Addressed,
                rationale: "Review control".into(),
                unit_indices: vec![0, 1],
            })
            .collect();
        let purpose = checks
            .iter()
            .position(|c| c.obligation == "purpose_and_journey")
            .expect("repository review obligation");
        checks[purpose].unit_indices = vec![0];
        validate_checks(subject, &checks, Some(&units))?;
        units[1].question = ExplanationQuestion::Synopsis;
        assert!(validate_checks(subject, &checks, Some(&units)).is_err());
        checks[purpose].unit_indices = vec![1];
        validate_checks(subject, &checks, Some(&units))?;

        units[0].question = ExplanationQuestion::Narrative;
        units[1].question = ExplanationQuestion::Narrative;
        assert!(validate_checks(subject, &checks, Some(&units)).is_err());
        validate_checks(subject, &checks, None)?;
        checks[purpose].outcome = ReaderReviewOutcome::InsufficientEvidence;
        validate_checks(subject, &checks, Some(&units))?;
        Ok(())
    }
}
