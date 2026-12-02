//! Server-rendered catalogue and Overview in the common project shell.
use super::*;
use crate::ViewerView;
use volicord_projections::{
    CatalogueArticle, ProjectUnderstanding, WorkCatalogueEntry, WorkCatalogueOrder,
    WorkCataloguePage, WorkCatalogueQuery, WORK_CATALOGUE_PAGE_SIZE,
    WORK_CATALOGUE_SEARCH_MAX_BYTES,
};

fn href(r: &ViewerRequest, query: WorkCatalogueQuery) -> String {
    reader_url(r, &ViewerView::WorkQuery { query })
}
fn name_basis(entry: &WorkCatalogueEntry) -> &'static str {
    if entry.name.is_some() {
        "generated-interpretation"
    } else {
        "neutral-label"
    }
}

struct CardText<'a> {
    value: &'a str,
    language: String,
}

impl<'a> CardText<'a> {
    fn read(value: Option<&'a str>, fallback: &'static str, request: &ViewerRequest) -> Self {
        Self {
            value: value.unwrap_or(fallback),
            language: if value.is_some() {
                content_language_tag(&request.requested_language)
            } else {
                locale_key(request.locale).into()
            },
        }
    }
}

fn name<'a>(entry: &'a WorkCatalogueEntry, request: &ViewerRequest) -> CardText<'a> {
    CardText::read(
        entry.name.as_deref(),
        text(request.locale, "Recorded Work", "작업 기록"),
        request,
    )
}

fn summary<'a>(entry: &'a WorkCatalogueEntry, request: &ViewerRequest) -> CardText<'a> {
    CardText::read(
        entry.summary.as_deref(),
        text(request.locale,
            "Work summary is unavailable. Read the original instructions and available records in Work detail.",
            "작업 요약을 사용할 수 없습니다. 작업 상세에서 원래 지시와 사용 가능한 기록을 읽을 수 있습니다."),
        request,
    )
}
fn date(html: &mut String, r: &ViewerRequest, time: Option<i64>) {
    if let Some((time, (instant, calendar))) = time.and_then(|time| {
        observation_time(TimestampMicros::from_unix_micros(time)).map(|value| (time, value))
    }) {
        html.push_str(&format!(
            "<time datetime=\"{instant}\" data-recorded-at=\"{time}\" title=\"Unix microseconds: {time}\">{calendar}</time>"
        ));
    } else {
        html.push_str(text(r.locale, "Date unavailable", "날짜 확인 불가"));
    }
}
fn row(
    html: &mut String,
    r: &ViewerRequest,
    e: &WorkCatalogueEntry,
    origin: Option<&WorkCatalogueQuery>,
    snapshot: bool,
) {
    let target = if snapshot {
        format!("#work-{}", e.id)
    } else {
        reader_url(
            r,
            &origin.map_or(ViewerView::Work { work: Some(e.id) }, |query| {
                ViewerView::WorkContext {
                    work: e.id,
                    query: query.clone(),
                }
            }),
        )
    };
    let anchor = if snapshot && origin.is_none() {
        "recent-row"
    } else {
        "row"
    };
    let article = match e.article {
        CatalogueArticle::Missing => text(r.locale, "Records only", "진행 기록만"),
        CatalogueArticle::Recorded => text(r.locale, "Explanation recorded", "설명 기록 있음"),
        CatalogueArticle::Unavailable => text(r.locale, "Article unavailable", "설명 사용 불가"),
    };
    let warning =
        reading::failed_report_badge(r.locale, e.id, e.unresolved_failure_references.iter(), None);
    let comparison =
        reading::publication::repository_comparison_label(r.locale, e.repository_comparison);
    let comparison_state = reading::publication::repository_comparison_key(e.repository_comparison);
    let name = name(e, r);
    let summary_text = summary(e, r);
    let summary = format!(
        "<p lang=\"{}\">{}</p>",
        escape(&summary_text.language),
        crate::authored_text::code_only(summary_text.value)
    );
    html.push_str(&format!("<a class=\"work-row\" id=\"{anchor}-{}\" data-work-link=\"{}\" data-work-id=\"{}\" data-work-state=\"{}\" href=\"{}\"><div class=\"work-main\"><h3 lang=\"{}\" data-title-basis=\"{}\">{}</h3>{summary}</div><div class=\"work-row-state\">{}<span class=\"catalogue-reading-status\"><span class=\"catalogue-status-icon\" data-article-state=\"{:?}\" title=\"{article}\"><svg viewBox=\"0 0 24 24\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"><path d=\"M6 3h8l4 4v14H6zM14 3v5h4M8 12h7m-7 4h5\"/></svg><span>{article}</span></span><span class=\"catalogue-status-icon\" data-comparison-state=\"{comparison_state}\" title=\"{comparison}\">{}<span>{comparison}</span></span></span>{warning}</div><div class=\"work-row-date\">",e.id,e.id,e.id,work_state_key(e.state),escape(&target),escape(&name.language),name_basis(e),escape(name.value),reading::work_state_badge(e.state,r.locale),e.article,reading::publication::repository_comparison_icon()));
    date(html, r, e.updated_at);
    html.push_str(&format!(
        "<small>{} {}</small></div><span class=\"row-arrow\" aria-hidden=\"true\">›</span></a>",
        e.checkpoint_count,
        text(r.locale, "Checkpoint records", "개 진행 기록")
    ));
}
pub(super) fn index(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
) -> Result<(), ViewerError> {
    let c = p
        .work_catalogue
        .as_ref()
        .ok_or_else(|| ViewerError::new("Work catalogue projection unavailable"))?;
    start_index(
        html,
        r,
        &shell::ProjectNavigation::from(p),
        &c.query,
        Some(&c.basis),
        None,
    );
    if c.refreshed {
        html.push_str(&format!(
            "<p class=\"catalogue-refresh\" data-catalogue-reset role=\"status\">{}</p>",
            text(
                r.locale,
                "Records or query changed. Showing the first page of the current results.",
                "기록 또는 검색 조건이 바뀌어 현재 결과의 첫 페이지를 표시합니다."
            )
        ));
    }
    let start = if c.entries.is_empty() {
        0
    } else {
        c.query.page * WORK_CATALOGUE_PAGE_SIZE + 1
    };
    html.push_str(&format!("<div class=\"result-summary\" role=\"status\" data-result-count=\"{}\"><span>{}: {} · {}–{} {}</span><a href=\"{}\">{}</a></div>",c.matched_count,text(r.locale,"Results","검색 결과"),c.matched_count,start,start.saturating_sub(1)+c.entries.len(),text(r.locale,"shown","표시"),escape(&href(r,WorkCatalogueQuery::default())),text(r.locale,"Reset","조건 초기화")));
    start_rows(html, r.locale);
    for entry in &c.entries {
        row(html, r, entry, Some(&c.query), false);
    }
    if c.entries.is_empty() {
        html.push_str(&format!(
            "<div class=\"catalogue-empty\"><h2>{}</h2><p>{}</p></div>",
            if p.work_count == 0 {
                text(
                    r.locale,
                    "No Work has been recorded.",
                    "기록된 작업이 없습니다.",
                )
            } else {
                text(r.locale, "No matching Work", "조건에 맞는 작업이 없습니다.")
            },
            text(
                r.locale,
                "Choose another term or state filter.",
                "다른 단어로 찾거나 상태 필터를 바꿔보세요."
            )
        ));
    }
    html.push_str("</div>");
    let pages = c.matched_count.div_ceil(WORK_CATALOGUE_PAGE_SIZE);
    if pages > 1 {
        html.push_str(&format!(
            "<nav class=\"pagination\" aria-label=\"{}\">",
            text(r.locale, "Work list pages", "작업 목록 페이지")
        ));
        let mut targets = std::collections::BTreeSet::from([0, pages - 1]);
        targets.extend(c.query.page.saturating_sub(2)..=(c.query.page + 2).min(pages - 1));
        let mut previous = None;
        for page in targets {
            if previous.is_some_and(|n| n + 1 < page) {
                html.push_str("<span aria-hidden=\"true\">…</span>");
            }
            let mut query = c.query.clone();
            query.page = page;
            html.push_str(&format!(
                "<a href=\"{}\"{} aria-label=\"{} {}\">{}</a>",
                escape(&href(r, query)),
                if page == c.query.page {
                    " aria-current=\"page\""
                } else {
                    ""
                },
                text(r.locale, "Page", "페이지"),
                page + 1,
                page + 1
            ));
            previous = Some(page);
        }
        html.push_str("</nav>");
    }
    html.push_str("</div></section>");
    Ok(())
}

fn start_rows(html: &mut String, locale: ViewerLocale) {
    html.push_str(&format!("<div class=\"work-list-header\" aria-hidden=\"true\"><span>{}</span><span>{}</span><span>{}</span></div><div class=\"work-list\">",text(locale,"Work · summary","작업 · 요약"),text(locale,"State","상태"),text(locale,"Latest record","최근 기록")));
}

pub(super) fn snapshot_index(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    c: &WorkCataloguePage,
) {
    html.push_str("<section class=\"snapshot-page catalogue-page\" id=\"works\">");
    catalogue_header(
        html,
        r.locale,
        Some((&p.overview.project_name, p.work_count)),
    );
    html.push_str(&format!(
        "<p class=\"source-note catalogue-offline-note\">{}</p>",
        text(
            r.locale,
            "Search, filters and sorting are available in the live Viewer.",
            "검색, 필터, 정렬은 라이브 Viewer에서 사용할 수 있습니다."
        )
    ));
    if c.entries.len() < p.work_count {
        html.push_str(&format!(
            "<p class=\"source-note\">{} {}/{}</p>",
            text(
                r.locale,
                "Work included in this export",
                "내보내기에 포함된 작업"
            ),
            c.entries.len(),
            p.work_count
        ));
    }
    html.push_str("<div class=\"catalogue-results\">");
    start_rows(html, r.locale);
    for entry in &c.entries {
        row(html, r, entry, Some(&c.query), true);
    }
    if c.entries.is_empty() {
        html.push_str(&format!(
            "<div class=\"catalogue-empty\"><h2>{}</h2></div>",
            text(
                r.locale,
                "No Work has been recorded.",
                "기록된 작업이 없습니다."
            )
        ));
    }
    html.push_str("</div></div></section>");
}

pub(super) fn rejected_search(
    html: &mut String,
    r: &ViewerRequest,
    project: &shell::ProjectNavigation<'_>,
    query: &WorkCatalogueQuery,
    draft: &str,
) {
    start_index(html, r, project, query, None, Some(draft));
    html.push_str("</div></section>");
}

fn start_index(
    html: &mut String,
    r: &ViewerRequest,
    project: &shell::ProjectNavigation<'_>,
    query: &WorkCatalogueQuery,
    basis: Option<&str>,
    rejected_draft: Option<&str>,
) {
    let basis_attribute = basis.map_or_else(String::new, |value| {
        format!(" data-catalogue-basis=\"{}\"", escape(value))
    });
    html.push_str(&format!("<section class=\"snapshot-page catalogue-page\" id=\"works\" data-catalogue-route=\"{}\"{basis_attribute}>",escape(&href(r,query.clone()))));
    catalogue_header(html, r.locale, Some((project.name, project.work_count)));
    html.push_str("<form class=\"catalog-controls\" method=\"get\" action=\"/\" role=\"search\">");
    for (key, value) in [
        ("project", r.project_id.to_string()),
        ("view", "work".into()),
        ("locale", locale_key(r.locale).into()),
        ("language", r.requested_language.clone()),
    ] {
        html.push_str(&format!(
            "<input type=\"hidden\" name=\"{key}\" value=\"{}\">",
            escape(&value)
        ));
    }
    if let Some(state) = query.state {
        html.push_str(&format!(
            "<input type=\"hidden\" name=\"state\" value=\"{}\">",
            work_state_key(state)
        ));
    }
    let validation = if rejected_draft.is_some() {
        " aria-invalid=\"true\" aria-errormessage=\"work-search-error\" autofocus"
    } else {
        ""
    };
    html.push_str(&format!("<div class=\"search-field\"><label class=\"sr-only\" for=\"work-search\">{}</label><input id=\"work-search\" type=\"search\" name=\"q\" maxlength=\"{WORK_CATALOGUE_SEARCH_MAX_BYTES}\" data-search-max-bytes=\"{WORK_CATALOGUE_SEARCH_MAX_BYTES}\" value=\"{}\" placeholder=\"{}\"{validation}><button type=\"submit\">{}</button></div><label class=\"sort-field\"><span class=\"sr-only\">{}</span><select name=\"sort\">",text(r.locale,"Search Work name or summary","작업 이름이나 요약으로 찾기"),escape(rejected_draft.unwrap_or(&query.term)),text(r.locale,"Search name or summary","작업 이름이나 요약으로 찾기"),text(r.locale,"Search","검색"),text(r.locale,"Order","정렬")));
    for (order, key, label) in [
        (
            WorkCatalogueOrder::Recent,
            "recent",
            text(r.locale, "Recent update", "최근 변경순"),
        ),
        (
            WorkCatalogueOrder::Oldest,
            "oldest",
            text(r.locale, "Oldest update", "오래된 순"),
        ),
        (
            WorkCatalogueOrder::Name,
            "name",
            text(r.locale, "Name", "이름순"),
        ),
    ] {
        html.push_str(&format!(
            "<option value=\"{key}\"{}>{label}</option>",
            if query.order == order {
                " selected"
            } else {
                ""
            }
        ));
    }
    html.push_str(&format!(
        "</select></label><button class=\"sort-apply\" type=\"submit\">{}</button></form>",
        text(r.locale, "Apply order", "정렬 적용")
    ));
    let hidden = if rejected_draft.is_none() {
        " hidden"
    } else {
        ""
    };
    let limit = WORK_CATALOGUE_SEARCH_MAX_BYTES;
    let message = match r.locale {
        ViewerLocale::English => {
            format!("Shorten the search term to {limit} UTF-8 bytes or fewer.")
        }
        ViewerLocale::Korean => format!("검색어를 UTF-8 기준 {limit}바이트 이하로 줄이세요."),
    };
    html.push_str(&format!("<p class=\"catalogue-refresh\" id=\"work-search-error\" data-catalogue-search-error role=\"alert\"{hidden}>{message}</p>"));
    html.push_str(&format!(
        "<nav class=\"status-filters\" aria-label=\"{}\">",
        text(r.locale, "Work state filter", "작업 상태 필터")
    ));
    for state in std::iter::once(None).chain(crate::work_state::ORDER.into_iter().map(Some)) {
        let mut filter = query.clone();
        filter.state = state;
        filter.page = 0;
        filter.expected_basis = None;
        let label = state.map_or(text(r.locale, "All", "전체"), |s| {
            understanding_work_state_label(s, r.locale)
        });
        let count = state.map_or(project.work_count, |s| {
            project.state_counts.get(&s).copied().unwrap_or(0)
        });
        html.push_str(&format!(
            "<a class=\"filter-tab\" href=\"{}\"{}>{label}<span>{count}</span></a>",
            escape(&href(r, filter)),
            if state == query.state {
                " aria-current=\"true\""
            } else {
                ""
            }
        ));
    }
    html.push_str("</nav>");
    html.push_str(&format!(
        "<div class=\"catalogue-results\" data-catalogue-results data-catalogue-page-size=\"{WORK_CATALOGUE_PAGE_SIZE}\" role=\"region\" aria-label=\"{}\" aria-busy=\"false\">",
        text(r.locale, "Work search results", "작업 검색 결과")
    ));
}

pub(super) fn catalogue_header(
    html: &mut String,
    locale: ViewerLocale,
    project: Option<(&str, usize)>,
) {
    let (project_name, count) = match project {
        Some((name, count)) => (
            format!(
                "<p class=\"eyebrow\" data-project-name>{}</p>",
                escape(name)
            ),
            format!("<span>{count}</span>"),
        ),
        None => (
            "<p class=\"eyebrow\" data-loading-project-name></p>".into(),
            "<span data-loading-work-count></span>".into(),
        ),
    };
    html.push_str(&format!("<header class=\"page-header\">{project_name}<div class=\"heading-count\"><h1 class=\"index-title\">{}</h1>{count}</div><p class=\"overview-lead\">{}</p></header>",text(locale,"Work","작업"),text(locale,"Find and read recorded goals, progress and investigations.","진행 중인 일부터 지난 조사까지, 목표와 결과를 함께 찾아 읽습니다.")));
}

// The caller may add the Project Purpose before closing this header.
pub(super) fn overview_header(html: &mut String, locale: ViewerLocale, project: Option<&str>) {
    let marker = if project.is_none() {
        " data-loading-project-mark"
    } else {
        ""
    };
    let mark = project
        .map(|name| name.chars().next().unwrap_or('V').to_string())
        .unwrap_or_default();
    let title = project.map_or_else(
        || super::navigation_loading::unknown_title(locale),
        |name| format!("<h1>{}</h1>", escape(name)),
    );
    html.push_str(&format!("<header class=\"page-header\"><p class=\"eyebrow\">PROJECT OVERVIEW</p><div class=\"project-title\"><span class=\"project-emblem\" aria-hidden=\"true\"{marker}>{}</span><div>{title}<p class=\"project-meta\">{}</p></div></div>",escape(&mark),text(locale,"Local Project · retained records","로컬 프로젝트 · 보존된 기록")));
}

pub(super) fn overview(
    html: &mut String,
    r: &ViewerRequest,
    p: &ProjectProjection,
    u: &ProjectUnderstanding,
    c: &WorkCataloguePage,
    snapshot: bool,
) {
    html.push_str("<section id=\"overview\" class=\"snapshot-page overview-page\">");
    overview_header(html, r.locale, Some(&p.overview.project_name));
    reading::project_purpose(html, r, u);
    if snapshot {
        html.push_str(&format!("<p class=\"snapshot-link-help source-note\">{}</p>", text(r.locale,
            "Choose a page above. If a saved section link brought you here, that section is unavailable in this snapshot.",
            "위에서 읽을 문서를 선택하세요. 저장한 문단 링크로 이곳에 왔다면 이 스냅샷에서 해당 문단을 사용할 수 없습니다.")));
    }
    html.push_str("</header><div class=\"overview-grid\"><section class=\"continue-card\">");
    let featured = c.current.as_ref().or(c.entries.first());
    if let Some(work) = featured {
        let name = name(work, r);
        let summary = summary(work, r);
        html.push_str(&format!(
            "<p class=\"card-topline\">{}</p><h2 lang=\"{}\" data-title-basis=\"{}\">{}</h2><p lang=\"{}\">{}</p>",
            if c.current.is_some() {
                text(r.locale, "Recent work in progress", "최근 진행 중인 작업")
            } else {
                text(r.locale, "Most recently recorded Work", "최근 기록된 작업")
            },
            escape(&name.language),
            name_basis(work),
            escape(name.value),
            escape(&summary.language),
            crate::authored_text::code_only(summary.value)
        ));
        html.push_str(&format!(
            "<div class=\"card-bottom\"><small>{} · ",
            understanding_work_state_label(work.state, r.locale)
        ));
        date(html, r, work.updated_at);
        html.push_str("</small>");
        html.push_str(&reading::failed_report_badge(
            r.locale,
            work.id,
            work.unresolved_failure_references.iter(),
            None,
        ));
        let target = if snapshot {
            format!("#work-{}", work.id)
        } else {
            reader_url(
                r,
                &ViewerView::Work {
                    work: Some(work.id),
                },
            )
        };
        html.push_str(&format!(
            "<a class=\"button primary\" data-work-link=\"{}\" href=\"{}\">{} →</a></div>",
            work.id,
            escape(&target),
            text(r.locale, "Read Work", "작업 읽기")
        ));
    } else {
        html.push_str(&format!(
            "<h2>{}</h2><p>{}</p>",
            text(
                r.locale,
                "No Work has been recorded.",
                "기록된 작업이 없습니다."
            ),
            text(
                r.locale,
                "Recorded Work will appear here.",
                "작업을 기록하면 이곳에서 읽을 수 있습니다."
            )
        ));
    }
    html.push_str("</section>");
    reading::repository_introduction(html, r, p, snapshot);
    html.push_str("</div>");
    let all_work = if snapshot {
        "#works".into()
    } else {
        href(r, WorkCatalogueQuery::default())
    };
    html.push_str(&format!(
        "<div class=\"work-stats\"><a href=\"{}\">{} <b>{}</b></a>",
        escape(&all_work),
        text(r.locale, "Project Work", "프로젝트 작업"),
        p.work_count
    ));
    for state in crate::work_state::ORDER {
        let count = p.work_state_counts.get(&state).copied().unwrap_or(0);
        if count > 0 {
            if snapshot {
                html.push_str(&format!(
                    "<span>{} <b>{count}</b></span>",
                    understanding_work_state_label(state, r.locale)
                ));
                continue;
            }
            html.push_str(&format!(
                "<a href=\"{}\">{} <b>{count}</b></a>",
                escape(&href(
                    r,
                    WorkCatalogueQuery {
                        state: Some(state),
                        ..Default::default()
                    }
                )),
                understanding_work_state_label(state, r.locale)
            ));
        }
    }
    html.push_str(&format!("</div><div class=\"list-section-heading\"><div><h2>{}</h2></div><a href=\"{}\">{} →</a></div><div class=\"work-list recent\">",text(r.locale,"Recent Work","최근 작업"),escape(&all_work),text(r.locale,"All Work","전체 작업 보기")));
    for entry in c.entries.iter().take(5) {
        row(html, r, entry, None, snapshot);
    }
    html.push_str("</div></section>");
}
