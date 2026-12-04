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
/// Bars drawn in one chart (those in the window). A `FillRect` takes 5 floats and 1 int, so this
/// leaves the rest of the section for the axes and labels.
pub const MAX_BARS: usize = MAX_SECTION_LEN / 8;
/// Series in one chart.
pub const MAX_SERIES: usize = 32;
/// Hits in one hover query: at most one per series.
pub const MAX_HITS: usize = MAX_SERIES;
/// Y axes in one line chart.
pub const MAX_Y_AXES: usize = 4;
/// A y axis unit, in UTF-8 bytes.
pub const MAX_UNIT_BYTES: usize = 32;
/// A series name, in UTF-8 bytes.
pub const MAX_NAME_BYTES: usize = 256;
/// A host-formatted time tick label, in UTF-8 bytes; longer ones fall back to the English label.
pub const MAX_TICK_LABEL_BYTES: usize = 64;
/// Host offset calls per time axis per layout.
pub const MAX_OFFSET_CALLS: usize = 512;
/// A host offset is clamped to plus or minus this many milliseconds (26 hours).
pub const MAX_OFFSET_MS: f64 = 26.0 * 3_600_000.0;
/// Points summed over a chart's series unless the host sets its own budget.
pub const DEFAULT_TOTAL_POINTS: usize = 10_000_000;
/// The largest budget a host may set: about 480 MB at 24 bytes per point.
pub const MAX_TOTAL_POINTS: usize = 20_000_000;

/// Whether series of these lengths fit in `budget` points together. The sum cannot overflow.
pub fn within_point_budget(lengths: impl IntoIterator<Item = usize>, budget: usize) -> bool {
    lengths.into_iter().fold(0usize, usize::saturating_add) <= budget
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_point_budget_edges() {
        assert!(within_point_budget([4, 6], 10));
        assert!(!within_point_budget([4, 7], 10));
        assert!(!within_point_budget(
            [usize::MAX, usize::MAX],
            MAX_TOTAL_POINTS
        ));
        assert!(within_point_budget([], 0));
    }
}
