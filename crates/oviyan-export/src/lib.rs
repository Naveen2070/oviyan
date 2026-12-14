//! Headless SVG exporter for Oviyan display lists (PNG and PDF come later).
//!
//! `svg` replays finished display lists into one SVG string by the rules of
//! `docs/web-draw-semantics.md`; `docs/svg-export.md` lists the differences.

mod error;
mod escape;
mod options;
mod svg;

pub use error::ExportError;
pub use options::{Options, Part};
pub use oviyan_core::DISPLAY_LIST_VERSION;
pub use svg::svg;
