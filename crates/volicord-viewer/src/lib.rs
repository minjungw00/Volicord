//! Thin local viewer and static snapshot renderer over projection and Local
//! Operations APIs.
//!
//! The viewer owns presentation, local HTTP transport, and explicit local
//! snapshot export only. It has no database, canonical authority, Candidate
//! lifecycle, or Guarded approval model of its own.

mod authored_text;
mod diagram;
mod http;
mod interaction;
mod reader_font;
mod render;
mod selection;
mod source_highlight;
mod work_state;
pub use selection::ViewerView;

pub use http::ViewerServer;
pub use render::{
    ViewerAdapter, ViewerError, ViewerLocale, ViewerPage, ViewerRenderProfile, ViewerRequest,
};

mod observation;
mod projected_readings;

/// Internal child-process entry only; uses process exit to dispose native state.
/// Bounded local geometry transport; no Project or Source authority.
#[doc(hidden)]
pub fn run_layout_worker() -> i32 {
    diagram::run_layout_worker()
}
