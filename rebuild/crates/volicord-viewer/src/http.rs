#[path = "page_route.rs"]
mod page_route;
#[path = "http_wire.rs"]
mod wire;
use crate::render::ViewerDelivery;
use crate::{ViewerAdapter, ViewerError, ViewerLocale, ViewerRequest, ViewerView};
use std::{
    io::{Read, Write},
    net::SocketAddr,
};
use volicord_context::{ContextItemId, ProjectId};
use volicord_operations::{ConfirmationDecision, ConfirmationRequestId};
use wire::{write_chunk, FormData, HttpFailure, HttpRequest, HttpResponse};

pub struct ViewerServer {
    adapter: ViewerAdapter,
    project_id: ProjectId,
    default_locale: ViewerLocale,
    default_view: ViewerView,
    requested_language: String,
    session: String,
    authority: String,
    origin: String,
    request_authenticity: String,
}

impl ViewerServer {
    pub fn new(
        adapter: ViewerAdapter,
        project_id: ProjectId,
        default_locale: ViewerLocale,
        default_view: ViewerView,
        requested_language: String,
        authority: SocketAddr,
    ) -> Result<Self, ViewerError> {
        if !authority.ip().is_loopback() {
            return Err(ViewerError::new(
                "the local viewer authority must use a loopback address",
            ));
        }
        let authority = authority.to_string();
        Ok(Self {
            adapter,
            project_id,
            default_locale,
            default_view,
            requested_language,
            session: format!("viewer-process-{}", std::process::id()),
            origin: format!("http://{authority}"),
            authority,
            request_authenticity: new_request_authenticity()?,
        })
    }

    pub fn adapter(&self) -> &ViewerAdapter {
        &self.adapter
    }

    pub fn serve_connection(
        &self,
        reader: &mut impl Read,
        writer: &mut impl Write,
    ) -> Result<(), ViewerError> {
        let prepared = HttpRequest::read(reader).and_then(|request| {
            let initial = request.method == "GET"
                && request.path == "/"
                && request.fetch_mode.as_deref() == Some("navigate")
                && request.fetch_destination.as_deref() == Some("document");
            self.route(request).map(|response| (response, initial))
        });
        let response = match prepared {
            Ok((RoutedResponse::Page(selected), true)) if selected.guarded_request.is_none() => {
                return self.stream_initial(&selected, writer);
            }
            Ok((RoutedResponse::Page(selected), _)) => self
                .render_selected(&selected, ViewerDelivery::Document)
                .unwrap_or_else(HttpResponse::error),
            Ok((RoutedResponse::RejectedCatalogueSearch { request, draft }, _)) => self
                .adapter
                .render_rejected_catalogue_search(&request, &draft)
                .map(|html| {
                    let mut response = HttpResponse::html(html);
                    response.status = 400;
                    response.reason = "Bad Request";
                    response
                })
                .unwrap_or_else(|error| HttpResponse::error(domain_failure(error))),
            Ok((RoutedResponse::Complete(response), _)) => response,
            Err(error) => HttpResponse::error(error),
        };
        response.write(writer).map_err(|error| {
            ViewerError::new(format!("cannot write local viewer response: {error}"))
        })
    }

    fn route(&self, request: HttpRequest) -> Result<RoutedResponse, HttpFailure> {
        self.validate_authority(&request)?;
        if request.method == "GET"
            && (request.origin.as_deref().is_some_and(|s| s != self.origin)
                || request.fetch_site.as_deref().is_some_and(|s| {
                    !["same-origin", "none"].contains(&s) && !request.user_document_navigation()
                }))
        {
            return Err(HttpFailure::forbidden());
        }
        if matches!(
            request.path.as_str(),
            "/inspection"
                | "/inspection.json"
                | "/memory/context/correct"
                | "/memory/decision/correct"
                | "/memory/decision/supersede"
                | "/memory/forget"
                | "/documents/export"
        ) {
            return Err(HttpFailure::not_found());
        }
        if request.method == "POST" {
            let (form, guarded_return) = self.authorized_form(&request)?;
            return match request.path.as_str() {
                "/guarded/confirm" => self
                    .confirm_guarded(&form, guarded_return)
                    .map(RoutedResponse::Complete),
                path if path.starts_with("/guarded/") => {
                    Err(HttpFailure::method_not_allowed("GET"))
                }
                _ => Err(HttpFailure::not_found()),
            };
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => self.select_page(request.query, None),
            ("GET", "/citation") => self.read_citation(request).map(RoutedResponse::Complete),
            (_, path) if path.starts_with("/guarded/") => {
                if request.method != "GET" {
                    return Err(HttpFailure::method_not_allowed("GET"));
                }
                let value = path.strip_prefix("/guarded/").unwrap_or_default();
                if value.is_empty() || value.contains('/') {
                    return Err(HttpFailure::not_found());
                }
                self.select_page(
                    request.query,
                    Some(ConfirmationRequestId::from_bytes(identity(value)?)),
                )
            }
            ("GET", _) => Err(HttpFailure::not_found()),
            _ => Err(HttpFailure::method_not_allowed("GET, POST")),
        }
    }

    fn confirm_guarded(
        &self,
        form: &FormData,
        guarded_return: Option<ConfirmationRequestId>,
    ) -> Result<HttpResponse, HttpFailure> {
        form.require_only(&[
            "confirmation_request_id",
            "request_revision",
            "effect_fingerprint",
            "confirmation_decision",
            "user_turn",
            "page",
            "view",
            "work",
            "scope",
            "entity",
            "decision",
            "tool",
            "locale",
            "language",
            "guarded",
            "request_authenticity",
        ])?;
        let decision = match form.required("confirmation_decision")? {
            "confirm" => ConfirmationDecision::Confirmed,
            "deny" => ConfirmationDecision::Denied,
            _ => return Err(HttpFailure::bad_request("decision must be confirm or deny")),
        };
        let request_id =
            ConfirmationRequestId::from_bytes(identity(form.required("confirmation_request_id")?)?);
        let target = self
            .adapter
            .operations()
            .guarded_request(request_id)
            .map_err(|_| HttpFailure::not_found())?;
        if target.project_id != self.project_id {
            return Err(HttpFailure::not_found());
        }
        if guarded_return.is_some_and(|id| id != request_id) {
            return Err(HttpFailure::bad_request(
                "Guarded return identity does not match target",
            ));
        }
        self.adapter
            .confirm_guarded(
                request_id,
                form.u64("request_revision")?,
                form.required("effect_fingerprint")?,
                decision,
                self.session.clone(),
                form.required("user_turn")?.to_owned(),
            )
            .map_err(domain_failure)?;
        Ok(HttpResponse::redirect(page_route::return_location(form)))
    }

    fn read_citation(&self, request: HttpRequest) -> Result<HttpResponse, HttpFailure> {
        // Host was checked before routing. This read allows no cross-origin fetch,
        // redirect, mutation token, Source ID, path or general browsing selector.
        if request.origin.as_deref().is_some_and(|s| s != self.origin)
            || request
                .fetch_site
                .as_deref()
                .is_some_and(|s| s != "same-origin")
        {
            return Err(HttpFailure::forbidden());
        }
        let q = request.query;
        q.require_only(&[
            "project",
            "subject",
            "language",
            "publication",
            "realization",
            "unit",
            "citation",
            "offset",
        ])?;
        let subject = match q.required("subject")?.split_once(':') {
            Some(("work", id)) => volicord_projections::ExplanationSubject::Work(
                ContextItemId::from_bytes(identity(id)?),
            ),
            Some(("work_summary", id)) => volicord_projections::ExplanationSubject::WorkSummary(
                ContextItemId::from_bytes(identity(id)?),
            ),
            Some(("repository", id)) => volicord_projections::ExplanationSubject::Repository(
                volicord_repository_intelligence::AnalysisSnapshotId::from_hex(id)
                    .map_err(HttpFailure::bad_request)?,
            ),
            _ => {
                return Err(HttpFailure::bad_request(
                    "citation requires an exact Work or repository subject",
                ))
            }
        };
        let integer = |name| {
            usize::try_from(q.u64(name)?)
                .map_err(|_| HttpFailure::bad_request("citation selector is too large"))
        };
        let selection = volicord_operations::ExplanationCitationSelection {
            publication_id: q.required("publication")?.into(),
            realization_fingerprint: q.required("realization")?.into(),
            unit_index: integer("unit")?,
            citation_index: integer("citation")?,
            offset: integer("offset")?,
        };
        let mut result = match self.adapter.operations().read_explanation_citation(q.optional("project").map(identity).transpose()?.map(ProjectId::from_bytes).unwrap_or(self.project_id),
            subject,q.required("language")?,&selection) {
            Ok(result) => result,
            Err(error) => return Ok(HttpResponse {
                status:409,reason:"Conflict",content_type:"application/json; charset=utf-8",location:None,
                body:serde_json::to_vec(&serde_json::json!({"reason":error.reading_failure().unwrap_or(volicord_projections::ExplanationFailureReason::Unavailable),
                    "publication_readable":error.publication_readable(),
                    "error":"This exact citation is unavailable or changed. Return to the explanation and reopen its current permitted version."}))
                    .map_err(|_|HttpFailure::bad_request("citation failure encoding failed"))?,
            }),
        };
        // Decorate only the bytes returned by the scoped, current Source reader.
        // This ephemeral presentation metadata has no retained format/authority.
        let chunk = &result["chunk"];
        if let (Ok(citation), Some(source)) = (
            serde_json::from_value::<volicord_projections::ExplanationCitation>(
                chunk["citation"].clone(),
            ),
            chunk["text"].as_str(),
        ) {
            let origin = serde_json::from_value::<volicord_projections::VerifiedCodeOrigin>(
                chunk["code_origin"].clone(),
            )
            .ok();
            let language =
                crate::source_highlight::origin_language(origin.as_ref()).or_else(|| {
                    crate::source_highlight::language(
                        &citation,
                        chunk["source_representation"].as_str(),
                        !chunk["execution"].is_null(),
                    )
                });
            result["highlight"] = crate::source_highlight::decoration(source, language);
        }
        let mut body = serde_json::to_vec(&result)
            .map_err(|_| HttpFailure::bad_request("citation encoding failed"))?;
        if body.len() > 32_768 {
            // Decoration must fit the existing transport budget. Plain text is
            // an honest visual fallback, never a reason to truncate Source.
            result.as_object_mut().map(|o| o.remove("highlight"));
            body = serde_json::to_vec(&result)
                .map_err(|_| HttpFailure::bad_request("citation encoding failed"))?;
        }
        Ok(HttpResponse {
            status: 200,
            reason: "OK",
            content_type: "application/json; charset=utf-8",
            body,
            location: None,
        })
    }

    fn validate_authority(&self, request: &HttpRequest) -> Result<(), HttpFailure> {
        if request.host.as_deref() != Some(self.authority.as_str()) {
            return Err(HttpFailure::new(
                421,
                "Misdirected Request",
                "request Host does not match the active local viewer authority",
            ));
        }
        Ok(())
    }

    fn authorized_form(
        &self,
        request: &HttpRequest,
    ) -> Result<(FormData, Option<ConfirmationRequestId>), HttpFailure> {
        if request.origin.as_deref() != Some(self.origin.as_str()) {
            return Err(HttpFailure::forbidden());
        }
        if request
            .fetch_site
            .as_deref()
            .is_some_and(|value| value != "same-origin")
        {
            return Err(HttpFailure::forbidden());
        }
        let form = request.form()?;
        let view = self.view_parameters(&form.values)?;
        let guarded_return = form
            .optional("guarded")
            .map(identity)
            .transpose()?
            .map(ConfirmationRequestId::from_bytes);
        let supplied = form
            .optional("request_authenticity")
            .ok_or_else(HttpFailure::forbidden)?;
        if !constant_time_equal(supplied.as_bytes(), self.request_authenticity.as_bytes()) {
            return Err(HttpFailure::forbidden());
        }
        self.adapter
            .validate_view(self.project_id, &view.view)
            .map_err(domain_failure)?;
        Ok((form, guarded_return))
    }

    fn render_selected(
        &self,
        selected: &ViewerRequest,
        delivery: ViewerDelivery,
    ) -> Result<HttpResponse, HttpFailure> {
        let page = match delivery {
            ViewerDelivery::Document => self.adapter.render(selected, &self.request_authenticity),
            ViewerDelivery::InitialContent => self
                .adapter
                .render_initial_content(selected, &self.request_authenticity),
        };
        match page {
            Ok(page) => Ok(HttpResponse::html(page.html)),
            Err(error) if error.not_found && selected.guarded_request.is_none() => {
                let page = self
                    .adapter
                    .render_not_found(selected, delivery)
                    .map_err(domain_failure)?;
                let mut response = HttpResponse::html(page.html);
                response.status = 404;
                response.reason = "Not Found";
                Ok(response)
            }
            Err(error) => Err(domain_failure(error)),
        }
    }

    fn stream_initial(
        &self,
        selected: &ViewerRequest,
        writer: &mut impl Write,
    ) -> Result<(), ViewerError> {
        let (prefix, project) = match self.adapter.initial_shell(selected) {
            Ok(frame) => frame,
            Err(error) => {
                // Preserve ordinary validation/error statuses before streaming.
                let response = if error.not_found {
                    self.render_selected(selected, ViewerDelivery::Document)
                        .unwrap_or_else(HttpResponse::error)
                } else {
                    HttpResponse::error(domain_failure(error))
                };
                return response
                    .write(writer)
                    .map_err(|error| ViewerError::new(error.to_string()));
            }
        };
        let pending = format!(
            "{prefix}<script data-viewer-reading>{}</script><div data-initial-content>",
            crate::interaction::SCRIPT
        );
        HttpResponse::html(String::new())
            .write_headers(writer, None)
            .and_then(|()| write_chunk(writer, pending.as_bytes()))
            .and_then(|()| writer.flush())
            .map_err(|error| {
                ViewerError::new(format!("cannot send initial Viewer shell: {error}"))
            })?;

        // Expensive history, analysis, publications and diagrams start only after
        // the identity-only frame is on the wire. No duplicate projection read.
        let response = self
            .render_selected(selected, ViewerDelivery::InitialContent)
            .unwrap_or_else(HttpResponse::error);
        let status = response.status;
        let html = String::from_utf8_lossy(&response.body);
        let body = if response.content_type.starts_with("text/html") {
            html.into_owned()
        } else {
            crate::render::render_initial_error(selected, &project, &html)
        };
        let tail = crate::render::finish_initial_document(body, status);
        write_chunk(writer, tail.as_bytes())
            .and_then(|()| writer.write_all(b"0\r\n\r\n"))
            .and_then(|()| writer.flush())
            .map_err(|error| {
                ViewerError::new(format!("cannot finish initial Viewer response: {error}"))
            })
    }
}

enum RoutedResponse {
    Complete(HttpResponse),
    Page(ViewerRequest),
    RejectedCatalogueSearch {
        request: ViewerRequest,
        draft: String,
    },
}

fn domain_failure(error: ViewerError) -> HttpFailure {
    if error.not_found {
        HttpFailure::new(
            404,
            "Not Found",
            "selected identity is absent from this Project",
        )
    } else {
        HttpFailure::new(422, "Unprocessable Content", error.to_string())
    }
}

fn identity(value: &str) -> Result<[u8; 16], HttpFailure> {
    if value.len() != 32 {
        return Err(HttpFailure::bad_request(
            "identity must contain 32 hexadecimal digits",
        ));
    }
    let mut bytes = [0_u8; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let pair =
            std::str::from_utf8(pair).map_err(|_| HttpFailure::bad_request("invalid identity"))?;
        bytes[index] = u8::from_str_radix(pair, 16)
            .map_err(|_| HttpFailure::bad_request("identity contains a non-hexadecimal digit"))?;
    }
    Ok(bytes)
}

fn new_request_authenticity() -> Result<String, ViewerError> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| {
        ViewerError::new(format!(
            "operating-system randomness for viewer request authenticity is unavailable: {error}"
        ))
    })?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push_str(&format!("{byte:02x}"));
    }
    Ok(encoded)
}

fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}
