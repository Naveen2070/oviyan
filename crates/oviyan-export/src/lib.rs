//! Headless SVG, PNG and PDF export of Oviyan display lists (the last two behind the `png` and
//! `pdf` features).
//!
//! `svg` replays finished display lists into one SVG string by the rules of
//! `docs/web-draw-semantics.md`; `docs/svg-export.md` lists the differences.

mod clip;
mod error;
mod escape;
#[cfg(feature = "png")]
mod fonts;
mod options;
#[cfg(feature = "pdf")]
mod pdf;
#[cfg(feature = "png")]
mod png;
mod svg;

pub use error::ExportError;
#[cfg(feature = "png")]
pub use fonts::FontSet;
pub use options::{Options, Part};
pub use oviyan_core::DISPLAY_LIST_VERSION;
#[cfg(feature = "pdf")]
pub use pdf::pdf;
#[cfg(feature = "png")]
pub use png::png;
pub use svg::svg;
