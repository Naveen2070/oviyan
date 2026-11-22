//! Every numeric cap in one place. Public entry points clamp or reject against these instead of
//! trusting input, because the release profile aborts on panic.

pub const MAX_WIDTH_PX: usize = 16_384;
pub const MAX_HEIGHT_PX: usize = 16_384;
/// Requested tick count per axis.
pub const MAX_TICKS: usize = 64;
pub const MAX_LABELS: usize = 512;
pub const MAX_TEXT_BYTES: usize = 65_536;
/// The pyramid stores `u32` indices and reserves `u32::MAX` as a sentinel.
pub const MAX_SERIES_LEN: usize = (u32::MAX - 1) as usize;
pub const MAX_DPR: f32 = 16.0;
/// Elements per display-list section (floats, ints) before the builder drops ops.
pub const MAX_SECTION_LEN: usize = 1 << 22;
