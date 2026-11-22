//! Oviyan core: scales, ticks, downsampling, layout, hit-testing, and display-list builder.
//! Implemented in v0.1 after v0.0 baseline benchmarks are recorded.

pub mod downsample;
pub mod scale;
pub mod ticks;

pub const DISPLAY_LIST_VERSION: u32 = 1;