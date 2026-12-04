use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::sync::OnceLock;

pub(crate) const ROUTE: &str = "/reader-korean.woff2";
pub(crate) const WOFF2: &[u8] = include_bytes!("../vendor/reader-font/volicord-korean.woff2");
const LICENSE: &str = include_str!("../vendor/reader-font/OFL.txt");
const RANGE: &str = "U+1100-11FF,U+3130-318F,U+A960-A97F,U+AC00-D7FF,U+FFA0-FFDC";

fn font_face(source: &str) -> String {
    format!(
        "@font-face{{font-family:'Volicord Korean Fallback';src:url('{source}') format('woff2');font-display:swap;unicode-range:{RANGE}}}"
    )
}

pub(crate) fn live_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| font_face(ROUTE))
}

pub(crate) fn embed_for_snapshot(html: &mut String) {
    if !html.chars().any(|character| {
        matches!(character, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}' | '\u{ffa0}'..='\u{ffdc}')
    }) {
        return;
    }
    if let Some(stylesheet_end) = html.find("</style>") {
        static CSS: OnceLock<String> = OnceLock::new();
        let css = CSS.get_or_init(|| {
            let source = format!("data:font/woff2;base64,{}", STANDARD.encode(WOFF2));
            format!("/*\n{LICENSE}\n*/\n{}", font_face(&source))
        });
        html.insert_str(stylesheet_end, css);
    }
}
