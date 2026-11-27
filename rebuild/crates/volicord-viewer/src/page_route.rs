//! Reader route selection and guarded return fields over decoded HTTP form data.
use super::{identity, FormData, HttpFailure, RoutedResponse, ViewerServer};
use crate::render::{percent_encode, NavigationDefaults};
use crate::{ViewerLocale, ViewerRequest, ViewerView};
use std::collections::BTreeMap;
use volicord_context::ProjectId;
use volicord_operations::ConfirmationRequestId;
use volicord_projections::WORK_CATALOGUE_SEARCH_MAX_BYTES;

const PAGE_CONTEXT_FIELDS: &[&str] = &[
    "from", "q", "sort", "basis", "state", "page", "view", "work", "scope", "entity", "decision",
    "tool", "locale", "language", "guarded",
];

pub(super) struct ViewParameters {
    pub(super) view: ViewerView,
    locale: ViewerLocale,
    language: String,
}

impl ViewerServer {
    pub(super) fn navigation_defaults(&self) -> NavigationDefaults<'_> {
        NavigationDefaults {
            project: self.project_id,
            locale: self.default_locale,
            view: self.default_view.key(),
            language: &self.requested_language,
        }
    }

    pub(super) fn select_page(
        &self,
        mut query: FormData,
        guarded_path: Option<ConfirmationRequestId>,
    ) -> Result<RoutedResponse, HttpFailure> {
        require_page_fields(&query, &["project"])?;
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
        // Give a plain catalogue GET an editable error view when only the
        // term is too long. All other route fields still pass normal parsing.
        let oversized_search = guarded_path.is_none()
            && query.optional("guarded").is_none()
            && !query.values.contains_key("work")
            && !query.values.contains_key("from")
            && query
                .values
                .get("view")
                .map(String::as_str)
                .unwrap_or(self.default_view.key())
                == "work"
            && query.optional("q").is_some_and(|term| {
                term.len() > WORK_CATALOGUE_SEARCH_MAX_BYTES && !term.chars().any(char::is_control)
            });
        let draft = if oversized_search {
            query.values.remove("q")
        } else {
            None
        };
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
        Ok(match draft {
            Some(draft) => RoutedResponse::RejectedCatalogueSearch {
                request: selected,
                draft,
            },
            None => RoutedResponse::Page(selected),
        })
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

pub(super) fn require_page_fields(form: &FormData, extra: &[&str]) -> Result<(), HttpFailure> {
    form.require_only(&[PAGE_CONTEXT_FIELDS, extra].concat())
}

pub(super) fn return_location(form: &FormData) -> String {
    let mut fields = Vec::new();
    for &key in PAGE_CONTEXT_FIELDS {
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
