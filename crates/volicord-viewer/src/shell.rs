//! Shared project navigation. Project identity is independent of authored prose.
use super::{navigation_loading, presentation::*, ViewerLocale, ViewerRequest};
use crate::ViewerView;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use volicord_context::Project;
use volicord_projections::{ProjectProjection, UnderstandingWorkState, WorkCatalogueQuery};

pub(super) struct ProjectNavigation<'a> {
    pub(super) name: &'a str,
    pub(super) revision: u64,
    pub(super) work_count: usize,
    pub(super) state_counts: &'a BTreeMap<UnderstandingWorkState, usize>,
}

impl<'a> From<&'a ProjectProjection> for ProjectNavigation<'a> {
    fn from(projection: &'a ProjectProjection) -> Self {
        Self {
            name: &projection.overview.project_name,
            revision: projection.overview.canonical_revision,
            work_count: projection.work_count,
            state_counts: &projection.work_state_counts,
        }
    }
}

fn href(r: &ViewerRequest, view: &ViewerView, snapshot: bool) -> String {
    if snapshot {
        return match view {
            ViewerView::Overview => "#overview",
            ViewerView::RepositoryExplanation => "#repository-explanation",
            _ => "#works",
        }
        .into();
    }
    reader_url(r, view)
}
fn destinations(locale: ViewerLocale) -> [(ViewerView, &'static str, &'static str); 3] {
    [
        (
            ViewerView::Overview,
            text(locale, "Overview", "개요"),
            r#"<path d="M2 3l6-1 6 1v11l-6-1-6 1zM8 2v11"/>"#,
        ),
        (
            ViewerView::RepositoryExplanation,
            text(locale, "Repository explanation", "저장소 설명"),
            r#"<path d="M5 4L1 8l4 4m6-8l4 4-4 4M9 1L7 15"/>"#,
        ),
        (
            ViewerView::Work { work: None },
            text(locale, "Work", "작업"),
            r#"<path d="M1 4h5l2 2h7v8H1z"/>"#,
        ),
    ]
}

fn page_label(r: &ViewerRequest) -> &'static str {
    destinations(r.locale)
        .into_iter()
        .find_map(|(view, label, _)| (view.key() == r.view.key()).then_some(label))
        .unwrap_or_else(|| text(r.locale, "Work", "작업"))
}

fn close_label(locale: ViewerLocale) -> &'static str {
    text(locale, "Close project menu", "프로젝트 메뉴 닫기")
}

fn skip_link(html: &mut String, locale: ViewerLocale) {
    html.push_str(&format!(
        "<a class=\"skip skip-link\" href=\"#viewer-content\">{}</a>",
        text(locale, "Skip to content", "본문으로 건너뛰기")
    ));
}

fn start_chrome(html: &mut String, r: &ViewerRequest, name: &str, location: &str, snapshot: bool) {
    let name = escape(name);
    let close_label = close_label(r.locale);
    let rail_close = if snapshot {
        String::new()
    } else {
        format!("<button class=\"rail-close\" type=\"button\" hidden aria-label=\"{close_label}\">×</button>")
    };
    html.push_str(&format!("<details class=\"project-shell\"><summary class=\"mobile-header\"><span class=\"menu-label\">{}</span><span class=\"menu-glyph\" aria-hidden=\"true\">☰</span><span class=\"mobile-project\" data-project-name>{name}</span><span class=\"mobile-location\">{location}</span></summary><aside class=\"project-rail\" aria-label=\"{}\"><div class=\"rail-top\"><div class=\"brand-line\"><a class=\"brand\" href=\"{}\"><span class=\"v-mark\" aria-hidden=\"true\">V</span>volicord</a>{rail_close}</div><p class=\"rail-heading\">{}</p>",text(r.locale,"Open project menu","프로젝트 메뉴 열기"),text(r.locale,"Project navigation","프로젝트 내 이동"),escape(&href(r,&ViewerView::Overview,snapshot)),text(r.locale,"Project","프로젝트")));
}

fn project_label(html: &mut String, name: &str, note: &str) {
    let note = if note.is_empty() {
        String::new()
    } else {
        format!("<small>{note}</small>")
    };
    html.push_str(&format!("<span class=\"project-mark\" aria-hidden=\"true\" data-project-mark>{}</span><span><span data-project-name>{}</span>{note}</span>",
        escape(&name.chars().next().unwrap_or('V').to_string()), escape(name)));
}

fn navigation(html: &mut String, r: &ViewerRequest, snapshot: bool, work_count: Option<usize>) {
    html.push_str("</div><div class=\"rail-navigation\"><nav class=\"project-navigation\" aria-label=\"Viewer\">");
    for (view, label, icon) in destinations(r.locale) {
        let selected = if !snapshot && view.key() == r.view.key() {
            " aria-current=\"page\""
        } else {
            ""
        };
        // CSS identifies the owning destination in a snapshot.
        let current = if snapshot {
            format!(
                "<span class=\"native-current\"> · {}</span>",
                text(r.locale, "Current page", "현재 페이지")
            )
        } else {
            String::new()
        };
        let count = match (view.key(), work_count) {
            ("work", Some(count)) => format!("<span class=\"nav-count\">{count}</span>"),
            _ => String::new(),
        };
        let spacing = if work_count.is_some() { " " } else { "" };
        html.push_str(&format!("<a class=\"nav-link\" data-destination=\"{}\" href=\"{}\"{selected}><svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" aria-hidden=\"true\">{icon}</svg>{label}{count}{current}{spacing}</a>",view.key(), escape(&href(r,&view,snapshot))));
    }
    html.push_str("</nav>");
}

fn start_main(html: &mut String, r: &ViewerRequest, snapshot: bool, main: &str) {
    html.push_str("</aside></details>");
    if !snapshot {
        html.push_str(&format!("<button class=\"nav-backdrop\" hidden type=\"button\" tabindex=\"-1\" aria-label=\"{}\"></button>",close_label(r.locale)));
    }
    html.push_str(&format!(
        "<main class=\"shell viewer-shell\" id=\"{main}\" tabindex=\"-1\">"
    ));
}

#[derive(Clone, Copy)]
pub(super) enum IdentityShell {
    Loading,
    Recovery,
}

/// Identity-only chrome uses the Project read before the full projection.
pub(super) fn start_identity(
    html: &mut String,
    r: &ViewerRequest,
    project: &Project,
    phase: IdentityShell,
) {
    if matches!(phase, IdentityShell::Recovery) {
        skip_link(html, r.locale);
    }
    start_chrome(html, r, &project.display_name, page_label(r), false);
    let main = match phase {
        IdentityShell::Loading => {
            html.push_str("<details class=\"project-picker\"><summary>");
            project_label(
                html,
                &project.display_name,
                navigation_loading::Scope::Page.message(r.locale),
            );
            html.push_str("</summary></details>");
            "viewer-pending-content"
        }
        IdentityShell::Recovery => {
            html.push_str("<div class=\"project-picker\"><div class=\"identity-project\">");
            project_label(html, &project.display_name, "");
            html.push_str("</div></div>");
            "viewer-content"
        }
    };
    navigation(html, r, false, None);
    html.push_str("</div>");
    start_main(html, r, false, main);
}
pub(super) fn start(
    html: &mut String,
    r: &ViewerRequest,
    project: &ProjectNavigation<'_>,
    choices: &[Project],
    snapshot: bool,
    applied_query: Option<&WorkCatalogueQuery>,
    language_view: Option<&ViewerView>,
) {
    let location = if snapshot {
        let mut context = String::new();
        let labels = destinations(r.locale)
            .into_iter()
            .map(|(view, label, _)| (view.key(), label))
            .chain([
                ("support", text(r.locale, "Export basis", "내보내기 기준")),
                ("all", text(r.locale, "Exported pages", "내보낸 문서들")),
            ]);
        for (kind, label) in labels {
            write!(context, "<span data-page-context=\"{kind}\">{label}</span>")
                .expect("writing to a String");
        }
        context
    } else {
        page_label(r).into()
    };
    skip_link(html, r.locale);
    start_chrome(html, r, project.name, &location, snapshot);
    html.push_str("<details class=\"project-picker\"><summary>");
    project_label(
        html,
        project.name,
        text(r.locale, "Retained local context", "보존된 로컬 맥락"),
    );
    html.push_str("<span aria-hidden=\"true\">⌄</span></summary>");
    if snapshot {
        html.push_str(&format!(
            "<p class=\"project-selection-note\">{}</p>",
            text(
                r.locale,
                "This export contains this Project only.",
                "이 내보내기에는 이 프로젝트만 포함됩니다."
            )
        ));
    } else {
        html.push_str(&format!(
            "<nav aria-label=\"{}\" data-project-choices>",
            text(r.locale, "Choose Project", "프로젝트 선택")
        ));
        for project in choices {
            let mut selected = r.clone();
            selected.project_id = project.id;
            html.push_str(&format!(
                "<a href=\"{}\"{} data-project-choice=\"{}\"><span data-project-choice-name{}>{}</span><small>{}</small></a>",
                escape(&href(&selected, &ViewerView::Overview, false)),
                if project.id == r.project_id {
                    " aria-current=\"true\""
                } else {
                    ""
                },
                project.id,
                if project.id == r.project_id {
                    " data-project-name"
                } else {
                    ""
                },
                escape(&project.display_name),
                project.id
            ));
        }
        html.push_str("</nav>");
        // A bounded list must not imply that other local identities do not exist.
        if choices.len() == 32 {
            html.push_str(&format!("<form method=\"get\" action=\"/\" data-project-lookup><label>{}<input name=\"project\" pattern=\"[0-9a-fA-F]{{32}}\" required></label><input type=\"hidden\" name=\"view\" value=\"overview\"><input type=\"hidden\" name=\"locale\" value=\"{}\"><input type=\"hidden\" name=\"language\" value=\"{}\"><button>{}</button></form>",text(r.locale,"First 32 local Projects · open another by ID","로컬 프로젝트 첫 32개 · 다른 ID로 열기"),locale_key(r.locale),escape(&r.requested_language),text(r.locale,"Open Project","프로젝트 열기")));
        }
    }
    html.push_str("</details>");
    navigation(html, r, snapshot, Some(project.work_count));
    let required_states = crate::work_state::ORDER
        .into_iter()
        .filter(|state| crate::work_state::visible_at_zero(*state))
        .map(work_state_key)
        .collect::<Vec<_>>()
        .join(" ");
    html.push_str(&format!(
        "<div class=\"rail-states\" data-required-states=\"{required_states}\"><p class=\"rail-heading\">{}</p>",
        text(r.locale, "Work by state", "상태별 작업")
    ));
    let selected_state = r.view.catalogue_state();
    for state in crate::work_state::ORDER {
        let count = project.state_counts.get(&state).copied().unwrap_or(0);
        if count == 0 && !crate::work_state::visible_at_zero(state) {
            continue;
        }
        let label = super::understanding_work_state_label(state, r.locale);
        let contents = format!("<span class=\"state-dot\" aria-hidden=\"true\"></span>{}<span class=\"nav-count\">{count}</span>", escape(label));
        if snapshot {
            html.push_str(&format!(
                "<span class=\"status-side-link\" data-state=\"{}\">{contents}</span>",
                work_state_key(state)
            ));
        } else {
            html.push_str(&format!(
                "<a class=\"status-side-link\" data-state=\"{}\" href=\"{}\"{}>{contents}</a>",
                work_state_key(state),
                escape(&href(r, &ViewerView::WorkFilter { state, page: 0 }, false)),
                if selected_state == Some(state) {
                    " aria-current=\"true\""
                } else {
                    ""
                }
            ));
        }
    }
    html.push_str("</div></div><footer class=\"rail-bottom\">");
    html.push_str(&format!(
        "<nav class=\"rail-language\" aria-label=\"{}\"><span>{}</span>",
        text(r.locale, "Language", "언어"),
        text(r.locale, "Language", "언어")
    ));
    if snapshot {
        html.push_str(&format!(
            "<p lang=\"{}\">{}<small>{}</small></p>",
            escape(&content_language_tag(&r.requested_language)),
            escape(&r.requested_language),
            text(
                r.locale,
                "This export contains one language.",
                "이 내보내기에는 한 언어만 포함됩니다."
            )
        ));
    } else {
        html.push_str(&format!(
            "<select data-language-picker disabled aria-label=\"{}\">",
            text(r.locale, "Language", "언어")
        ));
        if !((r.requested_language == "en" && r.locale == super::ViewerLocale::English)
            || (r.requested_language == "ko" && r.locale == super::ViewerLocale::Korean))
        {
            html.push_str(&format!(
                "<option selected disabled>{}</option>",
                escape(&r.requested_language)
            ));
        }
        let mut fallback = String::new();
        for (language, locale, label) in [
            ("en", super::ViewerLocale::English, "English"),
            ("ko", super::ViewerLocale::Korean, "한국어"),
        ] {
            let mut selected = r.clone();
            selected.locale = locale;
            selected.requested_language = language.into();
            if let Some(view) = language_view {
                selected.view = view.clone();
            } else if r.view.key() == "work" && r.view.exact_work().is_none() {
                if let Some(query) = applied_query {
                    selected.view = ViewerView::WorkQuery {
                        query: query.clone(),
                    };
                }
            }
            match &mut selected.view {
                ViewerView::WorkQuery { query } | ViewerView::WorkContext { query, .. } => {
                    query.expected_basis = None
                }
                _ => {}
            }
            let target = escape(&href(&selected, &selected.view, false));
            html.push_str(&format!(
                "<option value=\"{target}\" lang=\"{language}\"{}>{label}</option>",
                if r.requested_language == language && r.locale == locale {
                    " selected"
                } else {
                    ""
                }
            ));
            fallback.push_str(&format!(
                "<a href=\"{target}\" hreflang=\"{language}\" lang=\"{language}\">{label}</a>"
            ));
        }
        html.push_str(&format!("</select><noscript>{fallback}</noscript>"));
    }
    html.push_str(&format!(
        "</nav><p>{}</p><p>{}</p><small>{}: <span data-project-revision>{}</span></small></footer>",
        text(r.locale, "Read-only", "읽기 전용"),
        if snapshot {
            text(
                r.locale,
                "Export-time local context",
                "내보낸 시점의 로컬 맥락",
            )
        } else {
            text(r.locale, "Retained local records", "보존된 로컬 기록")
        },
        text(r.locale, "Canonical context revision", "정식 맥락 리비전"),
        project.revision
    ));
    start_main(html, r, snapshot, "viewer-content");
}
