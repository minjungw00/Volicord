//! Exact citation selection and presentation over the authorized local HTTP route.
use super::{identity, FormData, HttpFailure, HttpResponse};
use crate::source_highlight;
use serde_json::Value;
use volicord_context::{ContextItemId, ProjectId};
use volicord_operations::{Error, ExplanationCitationSelection, LocalOperations};
use volicord_projections::{
    ExplanationCitation, ExplanationFailureReason, ExplanationSubject, VerifiedCodeOrigin,
};
use volicord_repository_intelligence::AnalysisSnapshotId;

const RESPONSE_BYTE_LIMIT: usize = 32_768;

struct CitationRequest<'a> {
    project: ProjectId,
    subject: ExplanationSubject,
    language: &'a str,
    selection: ExplanationCitationSelection,
}

impl<'a> CitationRequest<'a> {
    fn parse(query: &'a FormData, default_project: ProjectId) -> Result<Self, HttpFailure> {
        query.require_only(&[
            "project",
            "subject",
            "language",
            "publication",
            "realization",
            "unit",
            "citation",
            "offset",
        ])?;
        let subject = match query.required("subject")?.split_once(':') {
            Some(("work", id)) => {
                ExplanationSubject::Work(ContextItemId::from_bytes(identity(id)?))
            }
            Some(("work_summary", id)) => {
                ExplanationSubject::WorkSummary(ContextItemId::from_bytes(identity(id)?))
            }
            Some(("repository", id)) => ExplanationSubject::Repository(
                AnalysisSnapshotId::from_hex(id).map_err(HttpFailure::bad_request)?,
            ),
            _ => {
                return Err(HttpFailure::bad_request(
                    "citation requires an exact Work or repository subject",
                ))
            }
        };
        let integer = |name| {
            usize::try_from(query.u64(name)?)
                .map_err(|_| HttpFailure::bad_request("citation selector is too large"))
        };
        let selection = ExplanationCitationSelection {
            publication_id: query.required("publication")?.into(),
            realization_fingerprint: query.required("realization")?.into(),
            unit_index: integer("unit")?,
            citation_index: integer("citation")?,
            offset: integer("offset")?,
        };
        let project = query
            .optional("project")
            .map(identity)
            .transpose()?
            .map(ProjectId::from_bytes)
            .unwrap_or(default_project);
        Ok(Self {
            project,
            subject,
            language: query.required("language")?,
            selection,
        })
    }
}

pub(super) fn read(
    operations: &LocalOperations,
    default_project: ProjectId,
    query: &FormData,
) -> Result<HttpResponse, HttpFailure> {
    let request = CitationRequest::parse(query, default_project)?;
    match operations.read_explanation_citation(
        request.project,
        request.subject,
        request.language,
        &request.selection,
    ) {
        Ok(result) => present(result),
        Err(error) => unavailable(&error),
    }
}

fn json_response(status: u16, reason: &'static str, body: Vec<u8>) -> HttpResponse {
    HttpResponse {
        status,
        reason,
        content_type: "application/json; charset=utf-8",
        body,
        location: None,
    }
}

fn unavailable(error: &Error) -> Result<HttpResponse, HttpFailure> {
    let body = serde_json::to_vec(&serde_json::json!({
        "reason": error.reading_failure().unwrap_or(ExplanationFailureReason::Unavailable),
        "publication_readable": error.publication_readable(),
        "error": "This exact citation is unavailable or changed. Return to the explanation and reopen its current permitted version.",
    }))
    .map_err(|_| HttpFailure::bad_request("citation failure encoding failed"))?;
    Ok(json_response(409, "Conflict", body))
}

fn present(mut result: Value) -> Result<HttpResponse, HttpFailure> {
    // Only the already admitted Source bytes may be decorated.
    let chunk = &result["chunk"];
    if let (Ok(citation), Some(source)) = (
        serde_json::from_value::<ExplanationCitation>(chunk["citation"].clone()),
        chunk["text"].as_str(),
    ) {
        let origin =
            serde_json::from_value::<VerifiedCodeOrigin>(chunk["code_origin"].clone()).ok();
        let language = source_highlight::origin_language(origin.as_ref()).or_else(|| {
            source_highlight::language(
                &citation,
                chunk["source_representation"].as_str(),
                !chunk["execution"].is_null(),
            )
        });
        result["highlight"] = source_highlight::decoration(source, language);
    }
    let encode = |result: &Value| {
        serde_json::to_vec(result).map_err(|_| HttpFailure::bad_request("citation encoding failed"))
    };
    let mut body = encode(&result)?;
    if body.len() > RESPONSE_BYTE_LIMIT {
        // Operations already bounds the response without highlighting.
        if let Some(response) = result.as_object_mut() {
            response.remove("highlight");
        }
        body = encode(&result)?;
    }
    Ok(json_response(200, "OK", body))
}
