//! Reader route selection and guarded return fields over decoded HTTP form data.
use super::{identity, FormData, HttpFailure, ViewerServer};
use crate::render::percent_encode;
use crate::{ViewerLocale, ViewerRequest, ViewerView};
use std::collections::BTreeMap;
use volicord_context::ProjectId;
use volicord_operations::ConfirmationRequestId;

const PAGE_FIELDS: &[&str] = &[
    "project", "from", "q", "sort", "basis", "state", "page", "view", "work", "scope", "entity",
    "decision", "tool", "locale", "language", "guarded",
];

pub(super) struct ViewParameters {
    pub(super) view: ViewerView,
    locale: ViewerLocale,
    language: String,
}

impl ViewerServer {
    pub(super) fn select_page(
        &self,
        query: FormData,
        guarded_path: Option<ConfirmationRequestId>,
    ) -> Result<ViewerRequest, HttpFailure> {
        query.require_only(PAGE_FIELDS)?;
        let project_id = query
            .optional("project")
            .map(identity)
            .transpose()?
            .map(ProjectId::from_bytes)
            .unwrap_or(self.project_id);
        self.adapter
            .operations()
            .project_identity(project_id)
            .map_err(|_| HttpFailure::not_found())?;
        let view = self.view_parameters(&query.values)?;
        let guarded_query = query
            .optional("guarded")
            .map(identity)
            .transpose()?
            .map(ConfirmationRequestId::from_bytes);
        if guarded_path.is_some() && guarded_query.is_some() && guarded_path != guarded_query {
            return Err(HttpFailure::bad_request(
                "guarded path and query identities do not match",
            ));
        }
        let guarded = guarded_path.or(guarded_query);
        if guarded.is_some() && project_id != self.project_id {
            return Err(HttpFailure::not_found());
        }
        let selected = ViewerRequest {
            project_id,
            locale: view.locale,
            view: view.view,
            requested_language: view.language,
            guarded_request: guarded,
        };
        Ok(selected)
    }

    pub(super) fn view_parameters(
        &self,
        values: &BTreeMap<String, String>,
    ) -> Result<ViewParameters, HttpFailure> {
        let view = ViewerView::parse(values, &self.default_view).map_err(|error| {
            if error.not_found {
                HttpFailure::not_found()
            } else {
                HttpFailure::bad_request(error.to_string())
            }
        })?;
        let locale = match values.get("locale").map(String::as_str) {
            None => self.default_locale,
            Some("en") => ViewerLocale::English,
            Some("ko") => ViewerLocale::Korean,
            Some(_) => return Err(HttpFailure::bad_request("unsupported fixed locale")),
        };
        let language = values
            .get("language")
            .cloned()
            .unwrap_or_else(|| self.requested_language.clone());
        if language.is_empty() || language.len() > 128 || language.chars().any(char::is_control) {
            return Err(HttpFailure::bad_request(
                "requested content language must contain 1 to 128 bytes",
            ));
        }
        Ok(ViewParameters {
            view,
            locale,
            language,
        })
    }
}

pub(super) fn return_location(form: &FormData) -> String {
    let mut fields = Vec::new();
    for &key in PAGE_FIELDS {
        if let Some(value) = form.optional(key) {
            fields.push(format!("{key}={}", percent_encode(value)));
        }
    }
    if fields.is_empty() {
        "/".into()
    } else {
        format!("/?{}", fields.join("&"))
    }
}
