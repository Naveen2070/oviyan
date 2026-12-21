//! Oviyan core: scales, ticks, downsampling, layout, hit-testing, and display-list builder.

pub mod dl;
pub mod downsample;
pub mod error;
pub mod layout;
pub mod limits;
pub mod math;
pub mod scale;
pub mod text;
pub mod ticks;
pub mod timefmt;
pub mod xs;

pub use error::ConfigError;
pub use xs::Xs;

/// Display-list format version. 0 = experimental draft, no compatibility promise until 1.0.
pub const DISPLAY_LIST_VERSION: u32 = 0;

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_zero() {
        assert_eq!(super::DISPLAY_LIST_VERSION, 0);
    }
}
