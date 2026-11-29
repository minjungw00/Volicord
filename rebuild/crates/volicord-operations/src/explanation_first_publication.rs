//! Bounded, local validation read of only the original publication in a scope.
use crate::explanation::PublicationRead;
use crate::operations::parse_identity;
use crate::{AnalysisSnapshotId, Error, LocalOperations};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use volicord_context::{ContextItemId, DecisionId, ProjectId};
use volicord_privacy::{ManagedDerivedId, ManagedDerivedKind, ManagedDerivedRecord};
use volicord_projections::{
    explanation_text_hash, CanonicalExplanationRead, ExplanationFailureReason, ExplanationSubject,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FirstPublicationRequest {
    id: String,
    body_sha256: Option<String>,
}

fn publication_scope(purpose: &str) -> Option<((&str, &str, &str), ExplanationSubject)> {
    let (kind, target) = purpose.strip_prefix("explanation:")?.split_once(':')?;
    let (subject, language) = target.split_once(':')?;
    if !matches!(language, "en" | "ko") {
        return None;
    }
    let selected = match kind {
        "work" => {
            ExplanationSubject::Work(ContextItemId::from_bytes(parse_identity(subject).ok()?))
        }
        "work_name" => {
            ExplanationSubject::WorkName(ContextItemId::from_bytes(parse_identity(subject).ok()?))
        }
        "work_summary" => ExplanationSubject::WorkSummary(ContextItemId::from_bytes(
            parse_identity(subject).ok()?,
        )),
        "decision" => {
            ExplanationSubject::Decision(DecisionId::from_bytes(parse_identity(subject).ok()?))
        }
        "repository" => ExplanationSubject::Repository(AnalysisSnapshotId::from_hex(subject).ok()?),
        _ => return None,
    };
    // The first Repository explanation remains the first when analysis changes.
    let subject_key = if kind == "repository" { "" } else { subject };
    Some(((kind, subject_key, language), selected))
}

fn first_publication_records(
    records: &[ManagedDerivedRecord],
) -> impl Iterator<Item = (&ManagedDerivedRecord, ExplanationSubject, &str)> {
    let mut seen = BTreeSet::new();
    records.iter().filter_map(move |record| {
        if record.kind != ManagedDerivedKind::CachedSummary {
            return None;
        }
        let (scope, subject) = publication_scope(&record.purpose)?;
        seen.insert(scope).then_some((record, subject, scope.2))
    })
}

fn publication_metadata(record: &ManagedDerivedRecord) -> Value {
    json!({
        "id": record.id.to_string(), "kind": record.kind, "purpose": record.purpose,
        "created_at_unix_micros": record.created_at.as_unix_micros(), "state": record.state
    })
}

impl LocalOperations {
    pub(crate) fn first_publication_index(&self, project: ProjectId) -> Result<Value, Error> {
        let _inspection = self.layout().acquire_health_lock()?;
        self.project_identity(project)?;
        let journal = self.explanation_dependencies(project)?;
        let records: Vec<_> = first_publication_records(&journal.managed_derived)
            .map(|(record, _, _)| publication_metadata(record))
            .collect();
        Ok(json!({
            "operation": "first_publication_index", "schema_version": 1,
            "project_id": project.to_string(), "records": records
        }))
    }

    pub(crate) fn first_publication_evidence(
        &self,
        project: ProjectId,
        requests: Vec<FirstPublicationRequest>,
    ) -> Result<Value, Error> {
        if !(1..=16).contains(&requests.len()) {
            return Err(Error::new("select 1..16 first publication identities"));
        }
        let mut ids = BTreeSet::new();
        let mut requests_with_ids = Vec::new();
        for request in requests {
            let id = ManagedDerivedId::from_bytes(parse_identity(&request.id)?);
            if id.to_string() != request.id || !ids.insert(id) {
                return Err(Error::new(
                    "first publication identities must be exact and distinct",
                ));
            }
            if request.body_sha256.as_deref().is_some_and(|value| {
                !value.strip_prefix("sha256:").is_some_and(|digest| {
                    digest.len() == 64
                        && digest
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
            }) {
                return Err(Error::new("invalid first publication body digest"));
            }
            requests_with_ids.push((id, request));
        }

        let _inspection = self.layout().acquire_health_lock()?;
        let canonical = self.canonical_basis(project)?;
        let records = self.explanation_dependencies(project)?;
        let read = PublicationRead::new(CanonicalExplanationRead::new(&canonical), &records);
        let first: BTreeMap<_, _> = first_publication_records(&records.managed_derived)
            .filter(|(record, _, _)| ids.contains(&record.id))
            .map(|(record, subject, language)| (record.id, (record, subject, language)))
            .collect();

        let mut results = Vec::with_capacity(requests_with_ids.len());
        for (id, request) in requests_with_ids {
            let Some(&(record, subject, language)) = first.get(&id) else {
                results.push(json!({"id": request.id, "state": "unavailable", "reason": "first_identity_unavailable"}));
                continue;
            };
            let admitted = self.permitted_publication_record(&read, record, subject, language)
                .and_then(|(retained, _)| {
                    self.read_retained_sources(&canonical, subject, &retained.realization, None)?;
                    let paragraphs: Vec<_> = retained.realization.paragraphs.iter()
                        .map(|unit| json!({"question": unit.question, "text": unit.text})).collect();
                    serde_json::to_string(&json!({"paragraphs": paragraphs, "diagrams": retained.realization.diagrams}))
                        .map_err(|error| Error::with_source("first publication encoding failed", error))
                });
            let body = match admitted {
                Ok(body) => body,
                Err(error) => {
                    let reason = error
                        .reading_failure()
                        .unwrap_or(ExplanationFailureReason::Unavailable);
                    results
                        .push(json!({"id": request.id, "state": "unavailable", "reason": reason}));
                    continue;
                }
            };
            let digest = explanation_text_hash(&body);
            match request.body_sha256.as_deref() {
                Some(expected) if expected != digest => results.push(json!({
                    "id": request.id, "state": "unavailable", "reason": "body_changed"
                })),
                Some(_) => results.push(json!({
                    "id": request.id, "state": "available", "body_sha256": digest,
                    "publication": publication_metadata(record), "body_json": body
                })),
                None => results.push(json!({
                    "id": request.id, "state": "available", "body_sha256": digest,
                    "publication": publication_metadata(record)
                })),
            }
        }
        Ok(json!({
            "operation": "first_publication_evidence", "schema_version": 2,
            "project_id": project.to_string(), "records": results
        }))
    }
}
