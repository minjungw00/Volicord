use super::presentation::{escape, locale_key, text};
use super::ViewerLocale;

#[derive(Clone, Copy)]
enum Scope {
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
}

pub(super) fn templates(html: &mut String) {
    for locale in [ViewerLocale::English, ViewerLocale::Korean] {
        for scope in [Scope::Page, Scope::Results] {
            html.push_str(&format!(
                "<template data-navigation-error-template=\"{}\" lang=\"{}\">",
                scope.key(),
                locale_key(locale)
            ));
            render(html, locale, scope, None, None);
            html.push_str("</template>");
        }
    }
}

pub(super) fn initial(html: &mut String, locale: ViewerLocale, reload: &str, diagnostic: &str) {
    render(html, locale, Scope::Page, Some(reload), Some(diagnostic));
}

fn render(
    html: &mut String,
    locale: ViewerLocale,
    scope: Scope,
    reload: Option<&str>,
    diagnostic: Option<&str>,
) {
    let (heading, title) = match scope {
        Scope::Page => (
            "h1",
            text(
                locale,
                "Could not load this page",
                "페이지를 불러오지 못했습니다",
            ),
        ),
        Scope::Results => (
            "h2",
            text(
                locale,
                "Could not load these results",
                "결과를 불러오지 못했습니다",
            ),
        ),
    };
    let message = text(
        locale,
        "Reload the page or choose another destination.",
        "페이지를 새로고침하거나 다른 화면을 선택하세요.",
    );
    let retry = text(locale, "Try again", "다시 시도");
    html.push_str(&format!(
        "<section class=\"page-navigation-error\" role=\"alert\" data-navigation-error lang=\"{}\"><{heading}>{title}</{heading}><p>{message}</p><button type=\"button\" class=\"button\" data-retry-page=\"true\" hidden>{retry}</button>",
        locale_key(locale)
    ));
    reload_link(html, locale, reload);
    if let Some(detail) = diagnostic {
        html.push_str(&format!(
            "<details><summary>{}</summary><pre>{}</pre></details>",
            text(locale, "Error details", "오류 상세"),
            escape(detail)
        ));
    }
    html.push_str("</section>");
}

pub(super) fn reload_link(html: &mut String, locale: ViewerLocale, target: Option<&str>) {
    let label = text(locale, "Reload page", "페이지 새로고침");
    let href = target.map_or_else(String::new, |url| format!(" href=\"{}\"", escape(url)));
    html.push_str(&format!(
        "<a class=\"button\" data-native-navigation=\"true\"{href}>{label}</a>"
    ));
    if target.is_some() {
        html.push_str(&format!(
            "<noscript> <span data-native-reload-note>{}</span></noscript>",
            text(
                locale,
                "Use the browser’s reload command to keep the exact reading position.",
                "정확한 읽기 위치를 유지하려면 브라우저의 새로고침을 사용하세요.",
            )
        ));
    }
}
