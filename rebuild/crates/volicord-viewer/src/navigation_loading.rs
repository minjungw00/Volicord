use super::presentation::{locale_key, text};
use super::ViewerLocale;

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
    }
}

pub(super) fn render(html: &mut String, locale: ViewerLocale, scope: Scope) {
    let message = scope.message(locale);
    html.push_str(&format!(concat!(
        "<p class=\"page-loading-message\"><span class=\"page-loading-spinner\" aria-hidden=\"true\"></span>{}</p>",
        "<div class=\"page-loading-skeleton\" aria-hidden=\"true\"><span></span><span></span><span></span></div>"
    ), message));
}
