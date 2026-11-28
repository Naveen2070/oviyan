//! Chart layout: turns a config and data into display-list ops through `dl::Builder`.

pub mod bar;
pub mod labels;
pub mod line;

use crate::downsample::{LineMode, Pyramid};
use crate::error::ConfigError;
use crate::limits::{
    DEFAULT_TOTAL_POINTS, MAX_DPR, MAX_HEIGHT_PX, MAX_TICKS, MAX_TOTAL_POINTS, MAX_WIDTH_PX,
};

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
}

/// One series of a chart, borrowed from the caller.
#[derive(Clone, Copy)]
pub struct Series<'a> {
    /// Finite and non-decreasing.
    pub x: &'a [f64],
    pub y: &'a [f32],
    /// Built over `y`, if the caller keeps one.
    pub pyr: Option<&'a Pyramid>,
    /// 0xRRGGBBAA; `None` takes the palette colour of the series index.
    pub rgba: Option<u32>,
    pub name: &'a str,
    /// A hidden series is not drawn and does not affect the axes.
    pub visible: bool,
    pub kind: SeriesKind,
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

/// Plot box `(left, top, width, height)` for a viewport whose widest y label is `widest` px.
/// The width is whole pixels so the plot, its clip and the downsampler's columns share one span.
/// `None` when no plot fits.
pub(crate) fn plot_box(cfg: &ChartConfig, widest: f64) -> Option<(f64, f64, f64, f64)> {
    let (pad, gap) = (f64::from(PAD), f64::from(LABEL_GAP));
    let left = widest + pad + gap;
    let bottom = f64::from(cfg.font_size) * 1.2 + pad + gap;
    let w = (f64::from(cfg.width) - left - pad).floor();
    let h = f64::from(cfg.height) - pad - bottom;
    (w > 0.0 && h > 0.0).then_some((left, pad, w, h))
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
