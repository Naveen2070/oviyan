//! Downsampling: a total, gap-aware linear scan and the min/max pyramid.

mod pyramid;
mod scan;

pub use pyramid::Pyramid;
pub use scan::{scan, LineMode, Window};
