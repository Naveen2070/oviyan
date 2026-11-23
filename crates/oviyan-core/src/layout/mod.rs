//! Chart layout: turns a config and data into display-list ops through `dl::Builder`.

pub mod bar;
pub mod labels;
pub mod line;

use crate::downsample::LineMode;
use crate::error::ConfigError;
use crate::limits::{MAX_DPR, MAX_HEIGHT_PX, MAX_TICKS, MAX_WIDTH_PX};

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
        }
    }
}

/// Config checks shared by every chart, in the fixed order: dpr, viewport, tick counts, font size,
/// explicit domains.
pub(crate) fn validate_view(cfg: &ChartConfig) -> Result<(), ConfigError> {
    use ConfigError::*;
    if !(cfg.dpr.is_finite() && cfg.dpr > 0.0 && cfg.dpr <= MAX_DPR) {
        return Err(InvalidDpr);
    }
    for (v, cap) in [(cfg.width, MAX_WIDTH_PX), (cfg.height, MAX_HEIGHT_PX)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(InvalidViewport);
        }
        if v > cap as f32 {
            return Err(ViewportTooLarge);
        }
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
    Ok(())
}

/// A zero-span domain becomes one unit wide.
pub(crate) fn widen((a, b): (f64, f64)) -> (f64, f64) {
    if a == b {
        (a - 0.5, b + 0.5)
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

/// Moves a label centre `c` so a label of width `w` stays inside a viewport of width `vw`; a label
/// wider than the viewport is centred.
pub(crate) fn inside(c: f64, w: f64, vw: f64) -> f64 {
    if w > vw {
        vw / 2.0
    } else {
        c.clamp(w / 2.0, vw - w / 2.0)
    }
}
