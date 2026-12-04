//! Bounded browser presentation. The transport permits only this exact script.
use sha2::{Digest, Sha256};
pub(crate) const SCRIPT: &str = concat!(
    "(() => {\nif (typeof AbortController !== 'function' || typeof ResizeObserver !== 'function' || typeof matchMedia !== 'function' || !document.fonts) return;\n",
    include_str!("reader_runtime.js"),
    "\n",
    include_str!("reader_citation_response.js"),
    "\n",
    include_str!("reader_citation_display.js"),
    "\n",
    include_str!("reader_citations.js"),
    "\n",
    include_str!("reader_publication_state.js"),
    "\n",
    include_str!("reader_figures.js"),
    "\n",
    include_str!("reader_evidence.js"),
    "\n",
    include_str!("reader_fragment.js"),
    "\n",
    include_str!("reader_returns.js"),
    "\n",
    include_str!("reader_source_selection.js"),
    "\n",
    include_str!("reader_outline.js"),
    "\n",
    include_str!("shell.js"),
    "\n",
    include_str!("reader_failure_reviews.js"),
    "\n",
    include_str!("reader_routes.js"),
    "\n",
    include_str!("reader_navigation_controls.js"),
    "\n",
    include_str!("catalogue_results.js"),
    "\nlet readerGeneration=0;\nfunction startReader(navigatePage, initialDrawer = null) {\nconst readerNavigationScope=String(performance.timeOrigin)+':'+String(++readerGeneration);\nconst readerLifetime=createReaderLifetime();\nconst shellLifetime=createReaderLifetime();\nconst readerModal=createReaderModal(shellLifetime);\n",
    include_str!("reading.js"),
    "\n",
    include_str!("catalogue_navigation.js"),
    "\nmountFailureReviews(readerLifetime);\nfunction dispose() { readerLifetime.dispose(); shellLifetime.dispose(); }\nif (!navigatePage) shellLifetime.on(window,'pagehide',event=>{if(!event.persisted)dispose();});\nreturn {disposeContent:()=>readerLifetime.dispose(),dispose};\n}\n",
    include_str!("page_document.js"),
    "\n",
    include_str!("page_navigation_surface.js"),
    "\n",
    include_str!("initial_navigation.js"),
    "\n",
    include_str!("page_navigation.js"),
    "\nstartPageNavigation(startReader);\n})();"
);
pub(crate) fn csp_source() -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digest = Sha256::digest(SCRIPT.as_bytes());
    let mut encoded = String::new();
    for chunk in digest.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        encoded.push(char::from(ALPHABET[usize::from(a >> 2)]));
        encoded.push(char::from(ALPHABET[usize::from(((a & 3) << 4) | (b >> 4))]));
        encoded.push(if chunk.len() > 1 {
            char::from(ALPHABET[usize::from(((b & 15) << 2) | (c >> 6))])
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            char::from(ALPHABET[usize::from(c & 63)])
        } else {
            '='
        });
    }
    format!("'sha256-{encoded}'")
}
