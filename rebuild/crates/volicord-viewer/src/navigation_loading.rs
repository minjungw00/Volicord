use super::presentation::{locale_key, text};
use super::{catalogue, ViewerLocale};

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Page,
    Results,
}

impl Scope {
    fn key(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Results => "results",
        }
    }

    pub(super) fn message(self, locale: ViewerLocale) -> &'static str {
        match self {
            Self::Page => text(locale, "Loading content…", "내용을 불러오는 중입니다."),
            Self::Results => text(locale, "Loading results…", "결과를 불러오는 중입니다."),
        }
    }
}

pub(super) fn templates(html: &mut String) {
    for locale in [ViewerLocale::English, ViewerLocale::Korean] {
        for scope in [Scope::Page, Scope::Results] {
            html.push_str(&format!(
                "<template data-navigation-loading-template=\"{}\" lang=\"{}\">",
                scope.key(),
                locale_key(locale)
            ));
            render(html, locale, scope);
            html.push_str("</template>");
        }
        for (page, label, class) in [
            (
                "overview",
                text(locale, "Overview", "개요"),
                " overview-page",
            ),
            ("catalogue", text(locale, "Work", "작업"), " catalogue-page"),
            ("work", text(locale, "Work", "작업"), ""),
            (
                "repository",
                text(locale, "Repository explanation", "저장소 설명"),
                "",
            ),
        ] {
            html.push_str(&format!("<template data-navigation-page-template=\"{page}\" lang=\"{}\" data-page-label=\"{label}\"><section class=\"snapshot-page page-loading{class}\" lang=\"{}\">",locale_key(locale),locale_key(locale)));
            match page {
                "overview" => {
                    catalogue::overview_header(html, locale, None);
                    html.push_str("</header>");
                }
                "catalogue" => catalogue::catalogue_header(html, locale, None),
                _ => article_header(html, locale, page == "work"),
            }
            html.push_str("</section></template>");
        }
    }
}

pub(super) fn render(html: &mut String, locale: ViewerLocale, scope: Scope) {
    let message = scope.message(locale);
    html.push_str(&format!(concat!(
        "<p class=\"page-loading-message\"><span class=\"page-loading-spinner\" aria-hidden=\"true\"></span>{}</p>",
        "<div class=\"page-loading-skeleton\" aria-hidden=\"true\"><span></span><span></span><span></span></div>"
    ), message));
}

pub(super) fn unknown_title(locale: ViewerLocale) -> String {
    format!("<h1 data-loading-title aria-label=\"{}\"><span class=\"loading-title-placeholder\"></span></h1>",text(locale,"Loading title","제목을 불러오는 중"))
}

fn article_header(html: &mut String, locale: ViewerLocale, work: bool) {
    let (title, back) = if work {
        (
            text(locale, "Work explanation", "작업 설명"),
            text(locale, "← Work", "← 작업"),
        )
    } else {
        (
            text(locale, "Repository explanation", "저장소 설명"),
            text(locale, "← Overview", "← 개요"),
        )
    };
    html.push_str(&format!(concat!(
        "<article class=\"doc\" data-reading-layout=\"grouped\">",
        "<details class=\"document-nav\" data-overflow=\"true\" inert aria-hidden=\"true\"><summary>",
        "<span class=\"toc-label\">{}</span><span class=\"toc-cue\">{title}</span>",
        "<span class=\"toc-position\"></span><span>⌄</span></summary></details>",
        "<p class=\"breadcrumb\"><a data-loading-return>{back}</a></p>",
        "<section class=\"work-reading-group\" data-loading-content><header class=\"doc-head\">{}"
    ), text(locale,"Contents","목차"),unknown_title(locale),title=title,back=back));
    if work {
        html.push_str(&format!(
            "<p class=\"work-identifier\"><span>{}</span><code data-loading-work-id></code></p>",
            text(locale, "Work ID", "작업 ID")
        ));
    }
    html.push_str("</header></section></article>");
}
