//! Chart layout: turns a config and data into display-list ops through `dl::Builder`.

pub(crate) mod axes;
pub mod bar;
pub mod candle;
pub mod chart;
pub mod heatmap;
pub mod hit;
pub mod labels;
pub mod legend;
pub mod line;
pub mod pie;
pub(crate) mod scatter;
pub use scatter::DOT_SIZE_PX;

use crate::downsample::{LineMode, Pyramid};
use crate::error::ConfigError;
use crate::limits::{
    DEFAULT_TOTAL_POINTS, MAX_DPR, MAX_HEIGHT_PX, MAX_TICKS, MAX_TOTAL_POINTS, MAX_WIDTH_PX,
};
use crate::timefmt::{OffsetSource, TickFormatter, Utc};
use crate::xs::Xs;
use std::rc::Rc;

/// A rectangle in logical CSS pixels, y down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Outer padding of the viewport, in css px.
pub const PAD: f32 = 8.0;
/// Space between a tick label and the axis.
pub const LABEL_GAP: f32 = 4.0;
pub const GRID_STROKE: f32 = 1.0;
pub const SERIES_STROKE: f32 = 1.5;

/// Series colours as 0xRRGGBBAA: series `i` without its own colour takes `PALETTE[i % 8]`.
pub const PALETTE: [u32; 8] = [
    0x2C5282FF, 0xD9621EFF, 0x0A9E86FF, 0x8C6D00FF, 0xE0609AFF, 0x1D7A1DFF, 0x8A63F2FF, 0xC4262EFF,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesKind {
    Line,
    /// Refused by line layout; bars are laid out by `bar::build_bar`, one series at a time.
    Bar,
    /// A line that is also filled down or up to zero.
    Area,
    /// A dot at each point; x may be in any order.
    Scatter,
    /// Open, high, low and close at each x; `Series::y` is the close and `Series::candles` the rest.
    Candlestick,
    /// A grid of values drawn as colours; `Series::y` is the grid and `Series::heat` the rest.
    Heatmap,
    /// Slices of a disc or a ring; `Series::y` is the values and `Series::pie` the rest.
    Pie,
}

impl SeriesKind {
    /// Drawn as a path through its points (a line or an area), not as bars.
    pub fn is_path(self) -> bool {
        matches!(self, SeriesKind::Line | SeriesKind::Area)
    }
}

/// The side of the plot a y axis stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Left,
    Right,
}

/// One y axis of a line chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YAxis {
    pub side: Side,
    /// A fixed lower end; otherwise taken from the data.
    pub min: Option<f32>,
    /// A fixed upper end; otherwise taken from the data.
    pub max: Option<f32>,
    /// Written above the axis, at most `MAX_UNIT_BYTES`; empty for none.
    pub unit: String,
    /// A least width for the label column, in pixels, so charts stacked above one another can
    /// line their plots up; 0 for none. NaN and negative count as none; one wider than the chart leaves no plot.
    pub label_width: f32,
}

/// Where a legend stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendPosition {
    #[default]
    Bottom,
    Left,
    Right,
}

/// How a bottom legend places its items; a side legend is always one column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendLayout {
    /// Equal columns filled row by row, scrolling up and down.
    #[default]
    Grid,
    /// One row, scrolling sideways.
    Line,
}

/// The legend of a line chart.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Legend {
    pub position: LegendPosition,
    pub layout: LegendLayout,
    /// The height of a bottom grid or the width of a side legend, arrows included; 0 (or not
    /// finite or negative) for the default. Out of range values are clamped.
    pub size: f32,
}

/// One series of a chart, borrowed from the caller.
#[derive(Clone, Copy)]
pub struct Series<'a> {
    /// Finite and non-decreasing. A bar series needs a stored slice.
    pub x: Xs<'a>,
    pub y: &'a [f32],
    /// Built over `y`, if the caller keeps one.
    pub pyr: Option<&'a Pyramid>,
    /// 0xRRGGBBAA; `None` takes the palette colour of the series index.
    pub rgba: Option<u32>,
    pub name: &'a str,
    /// A hidden series is not drawn and does not affect the axes.
    pub visible: bool,
    pub kind: SeriesKind,
    /// Index into `ChartConfig::y_axes`; 0 when no axes are listed.
    pub axis: u8,
    /// Set for a candlestick series.
    pub candles: Option<candle::Candles<'a>>,
    /// Set for a heatmap series.
    pub heat: Option<heatmap::Heat<'a>>,
    /// Set for a pie series.
    pub pie: Option<pie::Pie<'a>>,
}

/// The colour series `i` is drawn in (its rising colour for a candlestick).
pub(crate) fn series_rgba(s: &Series, i: usize) -> u32 {
    if let Some(h) = s.heat {
        return h.scale.top();
    }
    s.rgba.unwrap_or(if s.kind == SeriesKind::Candlestick {
        candle::CANDLE_UP_RGBA
    } else {
        PALETTE[i % PALETTE.len()]
    })
}

/// A time x axis: x is epoch milliseconds, ticks fall on calendar boundaries of the local time
/// the offset source describes, and a host formatter may replace the English labels.
#[derive(Clone)]
pub struct TimeAxis {
    pub offsets: Rc<dyn OffsetSource>,
    pub formatter: Option<Rc<dyn TickFormatter>>,
}

impl TimeAxis {
    /// Local time is UTC and labels are English.
    pub fn utc() -> TimeAxis {
        TimeAxis {
            offsets: Rc::new(Utc),
            formatter: None,
        }
    }
}

impl std::fmt::Debug for TimeAxis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TimeAxis")
            .field("formatter", &self.formatter.is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct ChartConfig {
    pub width: f32,
    pub height: f32,
    pub dpr: f32,
    pub mode: LineMode,
    pub x_ticks: usize,
    pub y_ticks: usize,
    pub font_size: f32,
    pub line_rgba: u32,
    pub grid_rgba: u32,
    pub axis_rgba: u32,
    pub text_rgba: u32,
    pub x_domain: Option<(f64, f64)>,
    pub y_domain: Option<(f32, f32)>,
    /// Points allowed over all series together, at most `MAX_TOTAL_POINTS`.
    pub max_points: usize,
    /// The y axes of a line chart, at most `MAX_Y_AXES`. Empty means one left axis taking
    /// `y_domain`; a non-empty list ignores `y_domain`. Bar charts ignore it.
    pub y_axes: Vec<YAxis>,
    /// Writes each unit in the colour of the first visible series on its axis.
    pub color_units: bool,
    /// The legend of a line chart laid out by `legend::build_chart`; other layouts ignore it.
    pub legend: Option<Legend>,
    /// Draws x as a time axis. Line charts only: the bar layout ignores it.
    pub x_time: Option<TimeAxis>,
}

impl Default for ChartConfig {
    fn default() -> Self {
        ChartConfig {
            width: 640.0,
            height: 360.0,
            dpr: 1.0,
            mode: LineMode::MinMax,
            x_ticks: 6,
            y_ticks: 5,
            font_size: 12.0,
            line_rgba: 0x2C5282FF,
            grid_rgba: 0xE2E8F0FF,
            axis_rgba: 0x4A5568FF,
            text_rgba: 0x1A202CFF,
            x_domain: None,
            y_domain: None,
            max_points: DEFAULT_TOTAL_POINTS,
            y_axes: Vec::new(),
            color_units: false,
            legend: None,
            x_time: None,
        }
    }
}

/// Config checks shared by every chart, in the fixed order: dpr, viewport (both dimensions finite
/// and non-negative, then both within the caps), tick counts, font size, explicit domains, point
/// budget.
pub(crate) fn validate_view(cfg: &ChartConfig) -> Result<(), ConfigError> {
    use ConfigError::*;
    if !(cfg.dpr.is_finite() && cfg.dpr > 0.0 && cfg.dpr <= MAX_DPR) {
        return Err(InvalidDpr);
    }
    let view = [(cfg.width, MAX_WIDTH_PX), (cfg.height, MAX_HEIGHT_PX)];
    if !view.iter().all(|&(v, _)| v.is_finite() && v >= 0.0) {
        return Err(InvalidViewport);
    }
    if view.iter().any(|&(v, cap)| v > cap as f32) {
        return Err(ViewportTooLarge);
    }
    if cfg.x_ticks > MAX_TICKS || cfg.y_ticks > MAX_TICKS {
        return Err(InvalidTickCount);
    }
    if !(cfg.font_size.is_finite() && cfg.font_size > 0.0) {
        return Err(InvalidFontSize);
    }
    let bad = |a: f64, b: f64| !(a.is_finite() && b.is_finite() && a <= b);
    if cfg.x_domain.is_some_and(|(a, b)| bad(a, b))
        || cfg.y_domain.is_some_and(|(a, b)| bad(a.into(), b.into()))
    {
        return Err(InvalidDomain);
    }
    if cfg.max_points > MAX_TOTAL_POINTS {
        return Err(InvalidPointBudget);
    }
    Ok(())
}

/// A zero-span domain becomes one unit wide, or 2e-6 of its magnitude when that is larger, so the
/// widening survives narrowing to f32 (above 2^23 a fixed +-0.5 rounds away). A side that would
/// pass `+-limit` (`f32::MAX` for a domain narrowed to f32, else `f64::MAX`) stays where it is,
/// so the span stays finite and non-zero.
pub(crate) fn widen((a, b): (f64, f64), limit: f64) -> (f64, f64) {
    if a == b {
        let d = (a.abs() * 1e-6).max(0.5);
        let lo = if a - d >= -limit { a - d } else { a };
        let hi = if b + d <= limit { b + d } else { b };
        (lo, hi)
    } else {
        (a, b)
    }
}

/// Tick spacing for label formatting; the domain span when there are fewer than two ticks.
pub(crate) fn tick_step(ticks: &[f64], d0: f64, d1: f64) -> f64 {
    match ticks {
        [a, b, ..] => b - a,
        _ => d1 - d0,
    }
}

/// Plot box `(left, top, width, height)` inside the given left, right and top margins; the
/// bottom margin holds the x labels. The width is whole pixels so the plot, its clip and the
/// downsampler's columns share one span. `None` when no plot fits.
pub(crate) fn plot_box(
    cfg: &ChartConfig,
    left: f64,
    right: f64,
    top: f64,
) -> Option<(f64, f64, f64, f64)> {
    let (pad, gap) = (f64::from(PAD), f64::from(LABEL_GAP));
    let bottom = f64::from(cfg.font_size) * 1.2 + pad + gap;
    let w = (f64::from(cfg.width) - left - right).floor();
    let h = f64::from(cfg.height) - top - bottom;
    (w > 0.0 && h > 0.0).then_some((left, top, w, h))
}

/// Placement of y tick labels at pixel rows `rows` (any order): each centre is pulled inside the
/// viewport height `vh`, then labels `h` px tall are thinned from the bottom up, so the lowest
/// (baseline) label always survives and a higher one is kept only if it clears the last kept
/// label by `LABEL_GAP`. Returns the kept
/// `(index, centre)` pairs in index order, so the emitted op order does not change.
pub(crate) fn y_label_rows(rows: &[f64], h: f64, vh: f64) -> Vec<(usize, f64)> {
    let mut order: Vec<(usize, f64)> = rows.iter().map(|&r| inside(r, h, vh)).enumerate().collect();
    // bottom first: thin runs left to right, so feed it the rows mirrored (-y ascending)
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let spans: Vec<(f32, f32)> = order
        .iter()
        .map(|&(_, c)| ((-c - h / 2.0) as f32, (-c + h / 2.0) as f32))
        .collect();
    let keep = labels::thin(&spans, LABEL_GAP);
    let mut kept: Vec<(usize, f64)> = order
        .into_iter()
        .zip(keep)
        .filter(|p| p.1)
        .map(|p| p.0)
        .collect();
    kept.sort_by_key(|p| p.0);
    kept
}

/// Moves a label centre `c` so a label of size `w` stays inside a viewport of size `vw` (used
/// for widths and heights); a label larger than the viewport is centred.
pub(crate) fn inside(c: f64, w: f64, vw: f64) -> f64 {
    if w > vw {
        vw / 2.0
    } else {
        c.clamp(w / 2.0, vw - w / 2.0)
    }
}
