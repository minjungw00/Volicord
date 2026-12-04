//! HTML document framing for live reads, streaming and static exports.
use super::presentation::{escape, locale_key, reader_url, STYLESHEET};
use super::{navigation_error, navigation_loading, reading, ViewerLocale, ViewerRequest};
use crate::interaction::SCRIPT;
use crate::reader_font;
use volicord_context::ProjectId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ViewerDelivery<'a> {
    Document(Option<NavigationDefaults<'a>>),
    InitialContent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NavigationDefaults<'a> {
    pub(crate) project: ProjectId,
    pub(crate) locale: ViewerLocale,
    pub(crate) view: &'static str,
    pub(crate) language: &'a str,
}

#[derive(Clone, Copy)]
pub(super) enum ReaderFrame<'a> {
    LiveDocument(Option<NavigationDefaults<'a>>),
    InitialShell(NavigationDefaults<'a>),
    InitialContent,
    Snapshot,
}

impl<'a> From<ViewerDelivery<'a>> for ReaderFrame<'a> {
    fn from(delivery: ViewerDelivery<'a>) -> Self {
        match delivery {
            ViewerDelivery::Document(defaults) => Self::LiveDocument(defaults),
            ViewerDelivery::InitialContent => Self::InitialContent,
        }
    }
}

impl ReaderFrame<'_> {
    pub(super) fn is_snapshot(self) -> bool {
        matches!(self, Self::Snapshot)
    }

    pub(super) fn open(self, html: &mut String, request: &ViewerRequest, observation: &str) {
        let route = if matches!(self, Self::LiveDocument(_) | Self::InitialContent) {
            format!(
                "<meta name=\"volicord-reader-route\" content=\"{}\">",
                escape(&reader_url(request, &request.view))
            )
        } else {
            String::new()
        };
        let (snapshot, pending, defaults) = match self {
            Self::LiveDocument(defaults) => (false, false, defaults),
            Self::InitialShell(defaults) => (false, true, Some(defaults)),
            Self::Snapshot => (true, false, None),
            Self::InitialContent => {
                html.push_str(&format!(
                    "<template data-initial-head>{observation}{route}</template>"
                ));
                return;
            }
        };
        reader_opening(
            html,
            request,
            &format!("{observation}{route}"),
            snapshot,
            pending,
            defaults,
        );
    }

    pub(super) fn finish(self, html: &mut String, locale: ViewerLocale) {
        html.push_str("</main>");
        if matches!(self, Self::LiveDocument(_) | Self::InitialContent) {
            reading::publication::render_live_comparison_copy(html, locale);
        }
        match self {
            Self::LiveDocument(_) => {
                append_reader_script(html);
                html.push_str("</body></html>");
            }
            Self::InitialShell(_) => {
                html.push_str("</div>");
                append_reader_script(html);
                html.push_str("<div data-initial-content>");
            }
            Self::InitialContent => {}
            Self::Snapshot => {
                reader_font::embed_for_snapshot(html);
                html.push_str("</body></html>");
            }
        }
    }
}

fn append_reader_script(html: &mut String) {
    html.push_str("<script data-viewer-reading>");
    html.push_str(SCRIPT);
    html.push_str("</script>");
}

fn reader_opening(
    html: &mut String,
    request: &ViewerRequest,
    observation: &str,
    snapshot: bool,
    pending: bool,
    defaults: Option<NavigationDefaults<'_>>,
) {
    let mode = if snapshot { "snapshot" } else { "live" };
    let initial = if pending {
        " data-initial-read=\"pending\""
    } else {
        ""
    };
    html.push_str(&format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>Volicord</title>{observation}<style>{STYLESHEET}",
        locale_key(request.locale)
    ));
    if !snapshot {
        html.push_str(reader_font::live_css());
    }
    html.push_str("</style>");
    if let Some(defaults) = defaults {
        html.push_str(&format!(
            "<meta name=\"volicord-navigation-defaults\" data-project=\"{}\" data-locale=\"{}\" data-view=\"{}\" data-language=\"{}\">",
            defaults.project,
            locale_key(defaults.locale),
            defaults.view,
            escape(defaults.language)
        ));
    }
    if !snapshot {
        navigation_error::templates(html);
        navigation_loading::templates(html);
    }
    html.push_str(&format!(
        "</head><body data-view=\"{}\" data-viewer-mode=\"{mode}\" data-project-id=\"{}\" data-requested-language=\"{}\"{initial}>",
        request.view.key(), request.project_id, escape(&request.requested_language)
    ));
}

pub(crate) fn finish_initial_document(mut html: String, status: u16) -> String {
    html.push_str(&format!(
        "</div><span data-initial-ready data-initial-status=\"{status}\" hidden></span>"
    ));
    // The inline fallback can show the delivered document as it arrives.
    // Keep the first-frame reload control until these completion bytes arrive.
    html.push_str(concat!(
        "<style>@supports not selector(body:has(*)){",
        "body:not([data-initial-enhanced]) > [data-initial-indicator]{display:none}",
        "}</style></body></html>"
    ));
    html
}
