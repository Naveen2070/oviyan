//! Downsampling: a total, gap-aware linear scan and the NaN-safe min/max pyramid. Both share the
//! window clamping, sample mapping, column bounds and break bookkeeping defined here, so `query`
//! produces exactly `scan`'s output for finite, sorted x whose samples map to finite pixel
//! coordinates (otherwise both stay total and finite but may differ).

mod pyramid;
mod scan;

pub use pyramid::{Pyramid, query};
pub use scan::scan;

use crate::limits::{MAX_HEIGHT_PX, MAX_WIDTH_PX};
use crate::xs::Xs;

#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub x0: f64,
    pub x1: f64,
    pub width_px: usize,
    pub height_px: f32,
    pub y_min: f32,
    pub y_max: f32,
    pub ox: f32,
    pub oy: f32,
}

impl Window {
    pub fn is_valid(&self) -> bool {
        self.x0.is_finite()
            && self.x1.is_finite()
            && self.height_px.is_finite()
            && self.y_min.is_finite()
            && self.y_max.is_finite()
            && self.ox.is_finite()
            && self.oy.is_finite()
            && self.x1 > self.x0
            && self.height_px > 0.0
            && self.width_px > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineMode {
    MinMax,
    M4,
}

/// A valid window clamped to the caps, bound to the data, with the visible index range
/// `start..=end` (one sample of context on the left, as the scan has always done).
struct Frame<'a> {
    x: Xs<'a>,
    y: &'a [f32],
    w: &'a Window,
    width: usize,
    height: f32,
    x_scale: f64,
    y_scale: f64,
    start: usize,
    end: usize,
}

impl<'a> Frame<'a> {
    /// `None` when nothing can be drawn: empty data, invalid window or empty visible range.
    fn new(x: Xs<'a>, y: &'a [f32], w: &'a Window) -> Option<Self> {
        let n = x.len().min(y.len());
        if n == 0 || !w.is_valid() {
            return None;
        }
        let (x, y) = (x.truncate(n), y.get(..n)?);
        let width = w.width_px.min(MAX_WIDTH_PX);
        let height = w.height_px.min(MAX_HEIGHT_PX as f32);
        // f64: y_max - y_min can overflow f32 (e.g. -3e38..3e38)
        let range = f64::from(w.y_max) - f64::from(w.y_min);
        let range = if range == 0.0 { 1.0 } else { range };
        let start = x.count_below(w.x0, false).saturating_sub(1);
        let end = x.count_below(w.x1, false).min(n - 1);
        (end >= start).then_some(Frame {
            x,
            y,
            w,
            width,
            height,
            x_scale: width as f64 / (w.x1 - w.x0),
            y_scale: f64::from(height) / range,
            start,
            end,
        })
    }

    /// (px, py, y) of sample i, or `None` when it is unusable: x, y, px or py non-finite.
    fn map(&self, i: usize) -> Option<(f32, f32, f32)> {
        let (xi, yi) = (self.x.get(i)?, *self.y.get(i)?);
        if !xi.is_finite() || !yi.is_finite() {
            return None;
        }
        let px = self.w.ox + ((xi - self.w.x0) * self.x_scale) as f32;
        let dy = (f64::from(yi) - f64::from(self.w.y_min)) * self.y_scale;
        let py = self.w.oy + (f64::from(self.height) - dy) as f32;
        (px.is_finite() && py.is_finite()).then_some((px, py, yi))
    }

    /// True when the visible samples are reduced per pixel column instead of emitted as they are.
    fn reduced(&self) -> bool {
        self.end - self.start + 1 > self.width * 2
    }

    /// Inclusive sample range of pixel column `col` (only meaningful when `reduced`).
    fn column(&self, col: usize) -> (usize, usize) {
        let step = (self.end - self.start + 1) as f64 / self.width as f64;
        let a = self.start + (col as f64 * step) as usize;
        let b = self
            .end
            .min((self.start + ((col + 1) as f64 * step) as usize).saturating_sub(1));
        (a, b)
    }

    /// Emits one column's candidates `[first, min, max, last]` (M4) or `[min, max]` (MinMax) in
    /// x order, deduplicated, dropping unusable ones. A column that emits nothing is a gap.
    fn emit_column(&self, sink: &mut Sink, mode: LineMode, c: [Option<usize>; 4]) {
        let mut c = match mode {
            LineMode::M4 => c,
            LineMode::MinMax => [c[1], c[2], None, None],
        };
        c.sort_unstable(); // None sorts first and is skipped
        let (before, mut prev) = (sink.points(), None);
        for i in c.into_iter().flatten() {
            if prev != Some(i) {
                prev = Some(i);
                if let Some((px, py, _)) = self.map(i) {
                    sink.push(px, py);
                }
            }
        }
        if sink.points() == before {
            sink.gap = true;
        }
    }
}

/// Output points and run breaks. `gap` is set when an unusable sample or empty column lies after
/// the last emitted point; the next emitted point then starts a new run (no break before the first).
struct Sink<'a> {
    out: &'a mut Vec<f32>,
    breaks: &'a mut Vec<u32>,
    gap: bool,
}

impl<'a> Sink<'a> {
    fn new(out: &'a mut Vec<f32>, breaks: &'a mut Vec<u32>) -> Self {
        out.clear();
        breaks.clear();
        Sink {
            out,
            breaks,
            gap: false,
        }
    }

    fn push(&mut self, px: f32, py: f32) {
        if self.gap && !self.out.is_empty() {
            // points <= 4 * MAX_WIDTH_PX, fits in u32
            self.breaks.push(self.points() as u32);
        }
        self.gap = false;
        self.out.push(px);
        self.out.push(py);
    }

    fn points(&self) -> usize {
        self.out.len() / 2
    }
}
