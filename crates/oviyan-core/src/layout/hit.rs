//! Hover hit-testing: which samples sit under a pointer, for lines, bars and mixed charts.

use super::bar::group_rect;
use super::candle::CandleMark;
use super::heatmap::HeatLayout;
use super::pie::{PieLayout, RING};
use super::{Rect, Series, SeriesKind};
use crate::dl::Builder;
use crate::limits::MAX_HITS;
use crate::math;
use crate::scale::Linear;
use crate::xs::Xs;
use core::f64::consts::{FRAC_PI_2, TAU};

/// Reach of a grouped query around the anchor column, in CSS px.
pub const GROUP_REACH_PX: f32 = 24.0;
/// Reach of a solo query around the pointer, in CSS px.
pub const SOLO_REACH_PX: f32 = 40.0;

/// Colour of the vertical crosshair (grouped mode).
pub const CROSSHAIR_RGBA: u32 = 0x6B7280A0;
/// Crosshair stroke width in CSS px.
pub const CROSSHAIR_WIDTH_PX: f32 = 1.0;
/// Colour of every hit dot.
pub const DOT_RGBA: u32 = 0x111827FF;
/// Radius of a hit dot, in CSS px.
pub const DOT_RADIUS_PX: f32 = 3.5;
/// Radius of the nearest hit's dot, in CSS px.
pub const NEAREST_DOT_RADIUS_PX: f32 = 5.0;
/// Stroke width of the outline of a hit heatmap block, in CSS px.
pub const HEAT_OUTLINE_PX: f32 = 2.0;
/// Translucent fill over a hit bar.
pub const BAR_HIGHLIGHT_RGBA: u32 = 0x1118272E;

/// What the last build laid out, as far as hit-testing needs it.
#[derive(Clone, Debug)]
pub struct HitFrame {
    pub plot: Rect,
    /// The x window the plot shows.
    pub x: (f64, f64),
    /// One y domain per axis.
    pub y: Vec<(f64, f64)>,
    /// The bar slot in data x; 0 with no bars.
    pub slot: f64,
    /// Category axis: bar i sits at x = i.
    pub categories: bool,
    /// The scatter dots on screen, as (series, index); only these can be hit.
    pub dots: Vec<(u32, u32)>,
    /// The candles on screen; only these can be hit.
    pub candles: Vec<CandleMark>,
    /// Set for a heatmap: its cells are found from this and nothing else above.
    pub heat: Option<HeatLayout>,
    /// Set for a pie: its slices are found from this and nothing else above.
    pub pie: Option<PieLayout>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitMode {
    Grouped,
    Solo,
}

impl HitMode {
    /// 1 is solo, anything else grouped.
    pub fn from_u8(v: u8) -> HitMode {
        if v == 1 {
            HitMode::Solo
        } else {
            HitMode::Grouped
        }
    }
}

/// A sample under the pointer; `px, py` are canvas CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub series: u32,
    pub index: u32,
    pub x: f64,
    pub y: f64,
    pub px: f32,
    pub py: f32,
    /// A bar's column as plot-clamped `(left, right, baseline)` canvas CSS px; `None` for a line.
    pub bar: Option<(f32, f32, f32)>,
    /// The values of a candle; `y` is then its close and `index` its first row.
    pub candle: Option<CandleHit>,
    /// A heatmap cell or merged block; `y` is then its value or mean, `index` its first cell
    /// (`row * columns + column`), and `x, px, py` its centre.
    pub cell: Option<CellHit>,
    /// A pie slice's share of the visible total, 0 to 1; `series` is then its number, `y` its
    /// value, `index` its first value and `px, py` the middle of it.
    pub share: Option<f64>,
}

/// The finite values of the cells a heatmap hit covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellHit {
    pub count: u32,
    pub min: f32,
    pub max: f32,
}

/// What a candle shows besides its close: of one row, or merged over `rows`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CandleHit {
    pub open: f32,
    pub high: f32,
    pub low: f32,
    pub rows: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hits {
    pub hits: Vec<Hit>,
    /// Index into `hits` of the hit nearest the pointer (within the solo reach), or -1.
    pub nearest: i32,
    /// The anchor column in canvas CSS pixels; `None` with no hits.
    pub anchor_px: Option<f32>,
}

impl Default for Hits {
    fn default() -> Hits {
        Hits::none()
    }
}

impl Hits {
    pub fn none() -> Hits {
        Hits {
            hits: Vec::new(),
            nearest: -1,
            anchor_px: None,
        }
    }
}

struct Cand {
    hit: Hit,
    /// Distance to the pointer in px (horizontal only for a bar column).
    dist: f64,
}

struct Ctx<'a> {
    frame: &'a HitFrame,
    series: &'a [Series<'a>],
    xs: Linear,
    px: f64,
    py: f64,
    /// The pointer in data x.
    pd: f64,
}

/// Index of the sample nearest `t` in sorted `x`; ties and duplicate x take the lower index.
fn nearest_index(x: Xs, t: f64) -> Option<usize> {
    let hi = x.count_below(t, false);
    let dist = |i: usize| x.get(i).map(|v| (i, (v - t).abs()));
    let j = match (hi.checked_sub(1).and_then(dist), dist(hi)) {
        (Some(l), Some(r)) => {
            if l.1 <= r.1 {
                l.0
            } else {
                r.0
            }
        }
        (Some(e), None) | (None, Some(e)) => e.0,
        (None, None) => return None,
    };
    let xj = x.get(j)?;
    Some(x.count_below(xj, false))
}

impl Ctx<'_> {
    fn ymap(&self, axis: u8) -> Option<Linear> {
        let &(d0, d1) = self.frame.y.get(usize::from(axis))?;
        let p = self.frame.plot;
        Some(Linear {
            d0,
            d1,
            r0: f64::from(p.y) + f64::from(p.h),
            r1: f64::from(p.y),
        })
    }

    /// The bar position nearest the pointer: its x and the index of its first source value.
    fn bar_place(&self) -> Option<(f64, usize)> {
        let first = self
            .series
            .iter()
            .find(|s| s.kind == SeriesKind::Bar && s.visible)?;
        if self.frame.categories {
            let last = first.y.len().checked_sub(1)?;
            let i = (self.pd.round() as usize).min(last); // `as` saturates, NaN is 0
            Some((i as f64, i))
        } else {
            let i = nearest_index(first.x, self.pd)?;
            Some((first.x.get(i)?, i))
        }
    }

    /// The x of the line point nearest the pointer over the visible lines; on a category axis the
    /// nearest index.
    fn line_anchor(&self) -> Option<f64> {
        let lines = || self.series.iter().filter(|s| s.kind.is_path() && s.visible);
        if self.frame.categories {
            let last = lines().map(|s| s.y.len()).max()?.checked_sub(1)?;
            return Some((self.pd.round() as usize).min(last) as f64);
        }
        let mut best: Option<(f64, f64)> = None;
        for s in lines() {
            let Some(x) = nearest_index(s.x, self.pd).and_then(|i| s.x.get(i)) else {
                continue;
            };
            let d = (x - self.pd).abs();
            if best.is_none_or(|b| d < b.1) {
                best = Some((x, d));
            }
        }
        best.map(|b| b.0)
    }

    /// A line's sample nearest data x `t`; a non-finite sample is a gap.
    fn line_cand(&self, si: usize, s: &Series, t: f64) -> Option<Cand> {
        self.point_cand(si, s, nearest_index(s.x, t)?)
    }

    /// Sample `i` of a series; a non-finite one is a gap.
    fn point_cand(&self, si: usize, s: &Series, i: usize) -> Option<Cand> {
        let (x, y) = (s.x.get(i)?, *s.y.get(i)?);
        if !y.is_finite() {
            return None;
        }
        let (px, py) = (self.xs.map(x), self.ymap(s.axis)?.map(f64::from(y)));
        Some(Cand {
            hit: Hit {
                series: si as u32,
                index: i as u32,
                x,
                y: f64::from(y),
                px: px as f32,
                py: py as f32,
                bar: None,
                candle: None,
                cell: None,
                share: None,
            },
            // not `hypot`: it pulls in a software `fma` that costs over a kilobyte of wasm
            dist: ((px - self.px).powi(2) + (py - self.py).powi(2)).sqrt(),
        })
    }

    /// The nearest of the line, dot and candle anchors to the pointer; an earlier one wins a tie.
    fn point_anchor(&self) -> Option<f64> {
        let candles = self
            .frame
            .candles
            .iter()
            .filter(|m| {
                self.series
                    .get(m.series as usize)
                    .is_some_and(|s| s.visible)
            })
            .map(|m| self.xs.invert(f64::from(m.cx)));
        let both = self
            .line_anchor()
            .into_iter()
            .chain(self.dot_anchor())
            .chain(candles);
        both.min_by(|a, b| (a - self.pd).abs().total_cmp(&(b - self.pd).abs()))
    }

    /// The x of the dot nearest the pointer horizontally.
    fn dot_anchor(&self) -> Option<f64> {
        let xs = self.frame.dots.iter().filter_map(|&(si, i)| {
            let s = self.series.get(si as usize).filter(|s| s.visible)?;
            s.x.get(i as usize)
        });
        xs.min_by(|a, b| (a - self.pd).abs().total_cmp(&(b - self.pd).abs()))
    }

    /// The drawn dot of series `si` nearest the pointer; with `column` (canvas px), only one within
    /// the grouped reach of that column or of the pointer's own.
    fn dot_cand(&self, si: usize, s: &Series, column: Option<f64>) -> Option<Cand> {
        self.frame
            .dots
            .iter()
            .filter(|d| d.0 as usize == si)
            .filter_map(|d| self.point_cand(si, s, d.1 as usize))
            .filter(|c| {
                let near = |at: f64| (f64::from(c.hit.px) - at).abs() <= f64::from(GROUP_REACH_PX);
                column.is_none_or(|a| near(a) || near(self.px))
            })
            .min_by(|a, b| a.dist.total_cmp(&b.dist))
    }

    /// The drawn candle of series `si`. With `column` (as in `dot_cand`), the one closest to that
    /// column, so moving the pointer up or down never changes the row. Without it, the one nearest
    /// the pointer, counting no vertical distance between its high and low.
    fn candle_cand(&self, si: usize, s: &Series, column: Option<f64>) -> Option<Cand> {
        let p = self.frame.plot;
        let (top, bottom) = (f64::from(p.y), f64::from(p.y) + f64::from(p.h));
        let ym = self.ymap(s.axis)?;
        let at = |v: f32| ym.map(f64::from(v)).clamp(top, bottom);
        self.frame
            .candles
            .iter()
            .filter(|m| m.series as usize == si)
            .filter(|m| {
                let near = |a: f64| (f64::from(m.cx) - a).abs() <= f64::from(GROUP_REACH_PX);
                column.is_none_or(|a| near(a) || near(self.px))
            })
            .filter_map(|m| {
                let x = s.x.get(m.first as usize)?;
                let dx = f64::from(m.cx) - self.px;
                let dy = (at(m.high) - self.py).max(self.py - at(m.low)).max(0.0);
                Some(Cand {
                    hit: Hit {
                        series: si as u32,
                        index: m.first,
                        x,
                        y: f64::from(m.close),
                        px: m.cx,
                        py: at(m.close) as f32,
                        bar: None,
                        candle: Some(CandleHit {
                            open: m.open,
                            high: m.high,
                            low: m.low,
                            rows: m.rows,
                        }),
                        cell: None,
                        share: None,
                    },
                    dist: (dx * dx + dy * dy).sqrt(),
                })
            })
            .min_by(|a, b| {
                let off = |c: &Cand| column.map_or(0.0, |x| (f64::from(c.hit.px) - x).abs());
                off(a).total_cmp(&off(b)).then(a.dist.total_cmp(&b.dist))
            })
    }

    /// The bar of series `si` (place `k` of `n`) at the position `(bx, i)`.
    fn bar_cand(
        &self,
        si: usize,
        s: &Series,
        (k, n): (usize, usize),
        (bx, i): (f64, usize),
    ) -> Option<Cand> {
        let y = *s.y.get(i)?;
        if !y.is_finite() {
            return None;
        }
        let (from, to) = group_rect(bx, self.frame.slot, k, n);
        let p = self.frame.plot;
        let (pl, pr) = (f64::from(p.x), f64::from(p.x) + f64::from(p.w));
        let (l, r) = (
            self.xs.map(from).clamp(pl, pr),
            self.xs.map(to).clamp(pl, pr),
        );
        // a column wholly outside the plot is not drawn, so it is not hit
        if r <= l {
            return None;
        }
        let (top, bottom) = (f64::from(p.y), f64::from(p.y) + f64::from(p.h));
        let ym = self.ymap(s.axis)?;
        let py = ym.map(f64::from(y)).clamp(top, bottom);
        let zero = ym.map(0.0).clamp(top, bottom);
        Some(Cand {
            hit: Hit {
                series: si as u32,
                index: i as u32,
                x: bx,
                y: f64::from(y),
                px: ((l + r) / 2.0) as f32,
                py: py as f32,
                bar: Some((l as f32, r as f32, zero as f32)),
                candle: None,
                cell: None,
                share: None,
            },
            dist: (l - self.px).max(self.px - r).max(0.0),
        })
    }
}

/// The cells of one heatmap block, as `from..to` on each axis.
fn block_of(h: &HeatLayout, index: u32) -> (u32, u32, u32, u32) {
    let columns = h.columns.max(1);
    let (column, row) = (index % columns, index / columns);
    let right = column.saturating_add(h.block_cols).min(h.columns);
    let end = row.saturating_add(h.block_rows).min(h.rows);
    (column, right, row, end)
}

/// The rectangle `(left, top, right, bottom)` of those cells on the canvas.
fn block_rect(h: &HeatLayout, (left, right, row, end): (u32, u32, u32, u32)) -> [f32; 4] {
    let x = |c: u32| h.plot.x + h.cell_w * c as f32;
    let y = |r: u32| h.cell_h * r as f32;
    let (top, bottom) = if h.rows_down {
        (h.plot.y + y(row), h.plot.y + y(end))
    } else {
        let base = h.plot.y + h.plot.h;
        (base - y(end), base - y(row))
    };
    [x(left), top, x(right), bottom]
}

/// The block under the pointer, found by division; only its own cells are read. No hit for a block
/// without a finite value.
fn heat_hit(h: &HeatLayout, values: &[f32], px: f64, py: f64) -> Hits {
    let (l, t) = (f64::from(h.plot.x), f64::from(h.plot.y));
    let from_edge = if h.rows_down {
        py - t
    } else {
        t + f64::from(h.plot.h) - py
    };
    // the block's first cell along one axis
    let first = |d: f64, cell: f32, block: u32, n: u32| {
        let i = ((d / f64::from(cell)) as u32).min(n.saturating_sub(1));
        i - i % block.max(1)
    };
    let column = first(px - l, h.cell_w, h.block_cols, h.columns);
    let row = first(from_edge, h.cell_h, h.block_rows, h.rows);
    let Some(index) = row
        .checked_mul(h.columns)
        .and_then(|i| i.checked_add(column))
    else {
        return Hits::none();
    };
    let block = block_of(h, index);
    let (left, right, top, end) = block;
    let (mut sum, mut cell) = (0.0f64, None::<CellHit>);
    for r in top..end {
        let start = r as usize * h.columns as usize;
        let row = values.get(start + left as usize..start + right as usize);
        for &v in row.unwrap_or_default().iter().filter(|v| v.is_finite()) {
            sum += f64::from(v);
            let c = cell.get_or_insert(CellHit {
                count: 0,
                min: v,
                max: v,
            });
            *c = CellHit {
                count: c.count.saturating_add(1),
                min: c.min.min(v),
                max: c.max.max(v),
            };
        }
    }
    let Some(cell) = cell else {
        return Hits::none();
    };
    let step = (h.x.d1 - h.x.d0) / f64::from(h.columns);
    let [x0, y0, x1, y1] = block_rect(h, block);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    Hits {
        hits: vec![Hit {
            series: 0,
            index,
            x: h.x.d0 + step * f64::from(left + right) / 2.0,
            y: sum / f64::from(cell.count),
            px: cx,
            py: cy,
            bar: None,
            candle: None,
            cell: Some(cell),
            share: None,
        }],
        nearest: 0,
        anchor_px: Some(cx),
    }
}

/// The slice of the ring under the pointer.
fn pie_hit(l: &PieLayout, px: f64, py: f64) -> Hits {
    let (dx, dy) = (px - f64::from(l.cx), py - f64::from(l.cy));
    let (inner, outer) = (f64::from(l.r_inner), f64::from(l.r_outer));
    let d2 = dx * dx + dy * dy;
    if !(outer > 0.0 && d2 >= inner * inner && d2 <= outer * outer) {
        return Hits::none();
    }
    // the slices run one turn from 12 o'clock
    let mut a = math::atan2(dy, dx);
    if a < -FRAC_PI_2 {
        a += TAU;
    }
    let a = a as f32;
    let found = l
        .slices
        .iter()
        .enumerate()
        .find(|(_, s)| a >= s.start && a < s.end);
    let Some((k, s)) = found else {
        return Hits::none();
    };
    let mid = (f64::from(s.start) + f64::from(s.end)) / 2.0;
    let r = (inner + outer) / 2.0;
    let px = (f64::from(l.cx) + r * math::cos(mid)) as f32;
    let py = (f64::from(l.cy) + r * math::sin(mid)) as f32;
    Hits {
        hits: vec![Hit {
            series: k as u32,
            index: s.first,
            x: k as f64,
            y: s.value,
            px,
            py,
            bar: None,
            candle: None,
            cell: None,
            share: Some(s.share),
        }],
        nearest: 0,
        anchor_px: Some(px),
    }
}

/// The hits under the pointer `(px, py)` (canvas CSS px). Outside the plot, with no data or with a
/// zero-size plot there are none. Grouped lists one hit per visible series near the anchor column;
/// solo lists only the hit nearest the pointer.
pub fn hit_test(frame: &HitFrame, series: &[Series], px: f32, py: f32, mode: HitMode) -> Hits {
    let p = frame.plot;
    let (px, py) = (f64::from(px), f64::from(py));
    let (l, t) = (f64::from(p.x), f64::from(p.y));
    let (r, b) = (l + f64::from(p.w), t + f64::from(p.h));
    // strict: a pointer exactly on the plot edge is outside
    if !(px > l && px < r && py > t && py < b) {
        return Hits::none();
    }
    if let Some(h) = &frame.heat {
        let values = series.first().map_or(&[][..], |s| s.y);
        return heat_hit(h, values, px, py);
    }
    if let Some(l) = &frame.pie {
        return pie_hit(l, px, py);
    }
    let xs = Linear {
        d0: frame.x.0,
        d1: frame.x.1,
        r0: l,
        r1: r,
    };
    let cx = Ctx {
        frame,
        series,
        xs,
        px,
        py,
        pd: xs.invert(px),
    };

    let place = cx.bar_place();
    let in_slot = place.filter(|&(bx, _)| (cx.pd - bx).abs() <= frame.slot / 2.0);
    let (bars_at, line_at, anchor_px) = match mode {
        HitMode::Grouped => {
            let anchor = in_slot.map(|b| b.0).or_else(|| cx.point_anchor());
            (in_slot, anchor, anchor.map(|a| xs.map(a)))
        }
        HitMode::Solo => (place, Some(cx.pd), None),
    };
    let n_bars = series.iter().filter(|s| s.kind == SeriesKind::Bar).count();
    let mut k = 0;
    let mut cands: Vec<Cand> = Vec::new();
    for (si, s) in series.iter().enumerate() {
        let cand = match s.kind {
            SeriesKind::Bar => {
                k += 1;
                if !s.visible {
                    continue;
                }
                bars_at
                    .and_then(|at| cx.bar_cand(si, s, (k - 1, n_bars), at))
                    // solo: a bar counts only when the pointer is in its column
                    .filter(|c| mode == HitMode::Grouped || c.dist <= 0.0)
            }
            SeriesKind::Line | SeriesKind::Area if s.visible => {
                line_at.and_then(|t| cx.line_cand(si, s, t))
            }
            SeriesKind::Scatter if s.visible => {
                // the anchor is set in grouped mode only
                cx.dot_cand(si, s, anchor_px)
            }
            SeriesKind::Candlestick if s.visible => cx.candle_cand(si, s, anchor_px),
            SeriesKind::Line
            | SeriesKind::Area
            | SeriesKind::Scatter
            | SeriesKind::Candlestick
            | SeriesKind::Heatmap
            | SeriesKind::Pie => None,
        };
        // grouped lines must lie within reach of the anchor column
        let near_anchor = |c: &Cand| match (mode, anchor_px) {
            (HitMode::Grouped, Some(a)) if s.kind.is_path() => {
                (f64::from(c.hit.px) - a).abs() <= f64::from(GROUP_REACH_PX)
            }
            _ => true,
        };
        cands.extend(cand.filter(near_anchor));
        if cands.len() >= MAX_HITS {
            break;
        }
    }
    // the first of equal distances wins; a NaN distance never does
    let mut best: Option<usize> = None;
    for (i, c) in cands.iter().enumerate() {
        if c.dist <= f64::from(SOLO_REACH_PX) && best.is_none_or(|j| c.dist < cands[j].dist) {
            best = Some(i);
        }
    }
    match (mode, best) {
        (HitMode::Solo, None) => Hits::none(),
        (HitMode::Solo, Some(i)) => {
            let hit = cands[i].hit;
            Hits {
                hits: vec![hit],
                nearest: 0,
                anchor_px: Some(hit.px),
            }
        }
        (HitMode::Grouped, _) if cands.is_empty() => Hits::none(),
        (HitMode::Grouped, _) => Hits {
            hits: cands.iter().map(|c| c.hit).collect(),
            nearest: best.map_or(-1, |i| i as i32),
            anchor_px: anchor_px.map(|a| a as f32),
        },
    }
}

/// Writes the hover overlay into `b` (the caller has reset it and calls `finish`): clip to the
/// plot, a crosshair at the anchor (grouped only), a fill over each hit bar, a round dot per hit
/// (the nearest larger), restore. A heatmap hit is instead one outline of its block. No hits
/// writes nothing. A pie hit is instead one ring beyond its slice. At most 3 + 2 x hits ops.
pub fn overlay(frame: &HitFrame, hits: &Hits, mode: HitMode, b: &mut Builder) {
    if hits.hits.is_empty() {
        return;
    }
    let p = frame.plot;
    b.clip_rect(p.x, p.y, p.w, p.h);
    if let Some((heat, hit)) = frame.heat.as_ref().zip(hits.hits.first()) {
        let [l, t, r, bt] = block_rect(heat, block_of(heat, hit.index));
        let outline = [l, t, r, t, r, bt, l, bt, l, t];
        b.polyline_runs(&outline, &[], HEAT_OUTLINE_PX, DOT_RGBA, 0);
        b.restore();
        return;
    }
    if let Some((l, hit)) = frame.pie.as_ref().zip(hits.hits.first()) {
        if let Some(slice) = l.slices.get(hit.series as usize) {
            b.arc(
                l.cx,
                l.cy,
                l.r_outer,
                l.r_outer + RING as f32,
                slice.start,
                slice.end,
                slice.rgba,
            );
        }
        b.restore();
        return;
    }
    if let (HitMode::Grouped, Some(a)) = (mode, hits.anchor_px) {
        b.line(a, p.y, a, p.y + p.h, CROSSHAIR_WIDTH_PX, CROSSHAIR_RGBA, 0);
    }
    for h in hits.hits.iter().take(MAX_HITS) {
        if let Some((l, r, zero)) = h.bar {
            let (top, height) = (h.py.min(zero), (h.py - zero).abs());
            b.fill_rect(l, top, r - l, height, 0.0, BAR_HIGHLIGHT_RGBA);
        }
    }
    for (i, h) in hits.hits.iter().take(MAX_HITS).enumerate() {
        let r = if i32::try_from(i) == Ok(hits.nearest) {
            NEAREST_DOT_RADIUS_PX
        } else {
            DOT_RADIUS_PX
        };
        b.polyline_runs(&[h.px, h.py], &[], r * 2.0, DOT_RGBA, 0);
    }
    b.restore();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::{Op, decode};
    use proptest::prelude::*;

    fn ser<'a>(kind: SeriesKind, x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        Series {
            x: Xs::Slice(x),
            y,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        }
    }
    fn line<'a>(x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        ser(SeriesKind::Line, x, y)
    }
    fn bar<'a>(x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        ser(SeriesKind::Bar, x, y)
    }

    /// Plot 200 x 100 at (40, 10); x 0..2 is 100 px per unit; y 0..10 is 10 px per unit.
    fn frame() -> HitFrame {
        HitFrame {
            plot: Rect {
                x: 40.0,
                y: 10.0,
                w: 200.0,
                h: 100.0,
            },
            x: (0.0, 2.0),
            y: vec![(0.0, 10.0)],
            slot: 0.0,
            categories: false,
            dots: Vec::new(),
            candles: Vec::new(),
            heat: None,
            pie: None,
        }
    }
    /// Plot 300 wide at x -0.5..2.5: 100 px per unit, x = 0, 1, 2 at px 90, 190, 290.
    fn bar_frame() -> HitFrame {
        let mut f = frame();
        f.plot.w = 300.0;
        f.x = (-0.5, 2.5);
        f.slot = 1.0;
        f
    }
    fn at(f: &HitFrame, s: &[Series], px: f32, py: f32, m: HitMode) -> Hits {
        hit_test(f, s, px, py, m)
    }
    fn idx(h: &Hits) -> Vec<(u32, u32)> {
        h.hits.iter().map(|h| (h.series, h.index)).collect()
    }

    const X3: [f64; 3] = [0.0, 1.0, 2.0];
    const Y3: [f32; 3] = [1.0, 2.0, 3.0];

    #[test]
    fn outside_the_plot_has_no_hits() {
        let s = [line(&X3, &Y3)];
        for (px, py) in [
            (39.0, 50.0),
            (20.0, 50.0),
            (40.0, 50.0),
            (240.0, 50.0),
            (140.0, 10.0),
            (140.0, 110.0),
            (140.0, 130.0),
        ] {
            let h = at(&frame(), &s, px, py, HitMode::Grouped);
            assert!(h.hits.is_empty(), "{px},{py}");
            assert_eq!((h.nearest, h.anchor_px), (-1, None));
        }
        assert!(
            !at(&frame(), &s, 140.0, 50.0, HitMode::Grouped)
                .hits
                .is_empty()
        );
        assert!(
            at(&frame(), &s, f32::NAN, 50.0, HitMode::Grouped)
                .hits
                .is_empty()
        );
    }

    #[test]
    fn grouped_lists_each_series_within_reach() {
        let far_x = [100.0];
        let far_y = [1.0];
        let s = [line(&X3, &Y3), line(&X3, &Y3), line(&far_x, &far_y)];
        let h = at(&frame(), &s, 140.0, 50.0, HitMode::Grouped);
        assert_eq!(idx(&h), [(0, 1), (1, 1)]);
        assert_eq!(h.anchor_px, Some(140.0));
        assert_eq!((h.hits[0].x, h.hits[0].y), (1.0, 2.0));
        assert_eq!((h.hits[0].px, h.hits[0].py), (140.0, 90.0));
    }

    #[test]
    fn series_with_different_x_arrays_follow_the_reach() {
        let sy = [1.0, 1.0];
        let near = [0.77, 2.0]; // 23 px left of the anchor
        let far = [0.75, 2.0]; // 25 px
        let s = [line(&X3, &Y3), line(&near, &sy)];
        assert_eq!(
            idx(&at(&frame(), &s, 140.0, 50.0, HitMode::Grouped)),
            [(0, 1), (1, 0)]
        );
        let s = [line(&X3, &Y3), line(&far, &sy)];
        assert_eq!(
            idx(&at(&frame(), &s, 140.0, 50.0, HitMode::Grouped)),
            [(0, 1)]
        );
    }

    #[test]
    fn solo_returns_only_the_nearest_within_40_px() {
        let hi = [5.0f32; 3];
        let s = [line(&X3, &Y3), line(&X3, &hi)];
        // line 0 is at py 90, line 1 at py 60
        let h = at(&frame(), &s, 140.0, 85.0, HitMode::Solo);
        assert_eq!(idx(&h), [(0, 1)]);
        assert_eq!(h.nearest, 0);
        let top = [10.0f32; 3]; // py 10
        let s = [line(&X3, &top)];
        assert_eq!(idx(&at(&frame(), &s, 140.0, 50.0, HitMode::Solo)), [(0, 1)]);
    }

    #[test]
    fn solo_far_pointer_has_no_hit() {
        let top = [10.0f32; 3];
        let s = [line(&X3, &top)];
        let h = at(&frame(), &s, 140.0, 51.0, HitMode::Solo);
        assert!(h.hits.is_empty());
        assert_eq!((h.nearest, h.anchor_px), (-1, None));
    }

    #[test]
    fn nearest_is_set_in_grouped_mode() {
        let hi = [5.0f32; 3];
        let s = [line(&X3, &Y3), line(&X3, &hi)];
        let h = at(&frame(), &s, 140.0, 70.0, HitMode::Grouped);
        assert_eq!(h.hits.len(), 2);
        assert_eq!(h.nearest, 1);
        // out of the solo reach: still listed, nothing nearest
        let low = [0.0f32; 2];
        let lx = [1.0, 2.0];
        let s = [line(&lx, &low)];
        let h = at(&frame(), &s, 140.0, 12.0, HitMode::Grouped);
        assert_eq!((h.hits.len(), h.nearest), (1, -1));
    }

    #[test]
    fn nan_at_the_nearest_sample_is_a_gap() {
        let y = [1.0, f32::NAN, 3.0];
        let ok = [1.0f32; 3];
        let s = [line(&X3, &y), line(&X3, &ok)];
        for px in [140.0, 150.0, 120.0] {
            assert_eq!(
                idx(&at(&frame(), &s, px, 50.0, HitMode::Grouped)),
                [(1, 1)],
                "{px}"
            );
        }
        assert!(
            at(&frame(), &s[..1], 140.0, 50.0, HitMode::Solo)
                .hits
                .is_empty()
        );
    }

    #[test]
    fn all_nan_series_adds_nothing() {
        let nan = [f32::NAN; 3];
        let s = [line(&X3, &nan), line(&X3, &Y3)];
        assert_eq!(
            idx(&at(&frame(), &s, 140.0, 50.0, HitMode::Grouped)),
            [(1, 1)]
        );
        assert!(
            at(&frame(), &s[..1], 140.0, 50.0, HitMode::Grouped)
                .hits
                .is_empty()
        );
    }

    #[test]
    fn duplicate_x_resolve_to_the_lower_index() {
        let x = [0.0, 1.0, 1.0, 1.0, 2.0];
        let y = [1.0, 2.0, 3.0, 4.0, 5.0];
        let s = [line(&x, &y)];
        for px in [140.0, 120.0, 160.0] {
            assert_eq!(
                idx(&at(&frame(), &s, px, 50.0, HitMode::Grouped)),
                [(0, 1)],
                "{px}"
            );
        }
    }

    #[test]
    fn bar_slot_anchor_in_a_mixed_chart() {
        let by = [4.0f32, 5.0, 6.0];
        let ly = [1.0f32; 3];
        let l12 = [0.0, 1.2, 2.0]; // 20 px right of the slot centre
        let l13 = [0.0, 1.3, 2.0]; // 30 px
        let s = [
            bar(&X3, &by),
            bar(&X3, &by),
            line(&X3, &ly),
            line(&l12, &ly),
            line(&l13, &ly),
        ];
        let h = at(&bar_frame(), &s, 200.0, 50.0, HitMode::Grouped);
        assert_eq!(idx(&h), [(0, 1), (1, 1), (2, 1), (3, 1)]);
        assert_eq!(h.anchor_px, Some(190.0));
        // two bars side by side in the slot: centres at x 0.8 and 1.2
        assert_eq!((h.hits[0].px, h.hits[1].px), (170.0, 210.0));
        assert_eq!((h.hits[0].x, h.hits[0].y), (1.0, 5.0));
        // a hidden bar still takes its place
        let mut hidden = s;
        hidden[0].visible = false;
        let h = at(&bar_frame(), &hidden, 200.0, 50.0, HitMode::Grouped);
        assert_eq!((h.hits[0].series, h.hits[0].px), (1, 210.0));
    }

    #[test]
    fn pointer_above_a_bar_still_hits_its_column() {
        let by = [5.0f32; 3]; // top at py 60
        let s = [bar(&X3, &by)];
        let h = at(&bar_frame(), &s, 190.0, 20.0, HitMode::Solo);
        assert_eq!(idx(&h), [(0, 1)]);
        assert_eq!(h.hits[0].py, 60.0);
        assert_eq!(h.nearest, 0);
    }

    #[test]
    fn solo_ignores_a_bar_beside_its_column() {
        let by = [5.0f32; 3];
        let s = [bar(&X3, &by)];
        // x = 1.49: inside the slot of bar 1, in the padding beside its column
        let beside = at(&bar_frame(), &s, 239.0, 20.0, HitMode::Solo);
        assert!(beside.hits.is_empty() && beside.nearest == -1);
        let grouped = at(&bar_frame(), &s, 239.0, 20.0, HitMode::Grouped);
        assert_eq!(idx(&grouped), [(0, 1)]);
    }

    #[test]
    fn category_axis_anchor_is_the_nearest_index() {
        let mut f = bar_frame();
        f.categories = true;
        let s = [line(&X3, &Y3)];
        let h = at(&f, &s, 230.0, 50.0, HitMode::Grouped); // x = 1.4
        assert_eq!((idx(&h), h.anchor_px), (vec![(0, 1)], Some(190.0)));
        let by = [1.0f32, 2.0, 3.0];
        let s = [bar(&[], &by)];
        let h = at(&f, &s, 230.0, 50.0, HitMode::Grouped);
        assert_eq!((idx(&h), h.hits[0].x), (vec![(0, 1)], 1.0));
    }

    #[test]
    fn each_hit_uses_its_own_y_axis() {
        let mut f = frame();
        f.y.push((0.0, 100.0));
        let y = [5.0f32; 3];
        let mut b = line(&X3, &y);
        b.axis = 1;
        let s = [line(&X3, &y), b];
        let h = at(&f, &s, 140.0, 50.0, HitMode::Grouped);
        assert_eq!((h.hits[0].py, h.hits[1].py), (60.0, 105.0));
    }

    #[test]
    fn hits_never_exceed_max_hits() {
        let all: Vec<Series> = (0..MAX_HITS + 8).map(|_| line(&X3, &Y3)).collect();
        let h = at(&frame(), &all, 140.0, 50.0, HitMode::Grouped);
        assert_eq!(h.hits.len(), MAX_HITS);
    }

    #[test]
    fn empty_and_one_point_and_zero_plot_do_not_panic() {
        for m in [HitMode::Grouped, HitMode::Solo] {
            assert!(at(&frame(), &[], 140.0, 50.0, m).hits.is_empty());
            let (x, y) = ([1.0], [2.0f32]);
            let one = [line(&x, &y), bar(&x, &y)];
            let _ = at(&frame(), &one, 140.0, 90.0, m);
            let _ = at(&bar_frame(), &one, 140.0, 90.0, m);
            let mut z = frame();
            z.plot.w = 0.0;
            assert!(at(&z, &one, 40.0, 50.0, m).hits.is_empty());
            let mut z = frame();
            z.plot.h = 0.0;
            assert!(at(&z, &one, 140.0, 10.0, m).hits.is_empty());
            let mut z = frame();
            z.y.clear();
            assert!(at(&z, &one[..1], 140.0, 50.0, m).hits.is_empty());
        }
    }

    fn ops(h: &Hits, f: &HitFrame, m: HitMode) -> Vec<crate::dl::decode::Op> {
        let mut b = Builder::new();
        b.reset(300.0, 200.0, 1.0);
        overlay(f, h, m, &mut b);
        crate::dl::decode::decode(&b.finish().to_owned())
            .unwrap()
            .ops
    }
    fn dot_widths(o: &[crate::dl::decode::Op]) -> Vec<f32> {
        use crate::dl::decode::Op;
        o.iter()
            .filter_map(|o| match o {
                Op::Polyline { stroke_w, .. } => Some(*stroke_w),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn empty_hits_make_an_empty_list() {
        let h = Hits::none();
        assert!(ops(&h, &frame(), HitMode::Grouped).is_empty());
    }

    #[test]
    fn grouped_draws_clip_crosshair_dots_restore() {
        use crate::dl::decode::Op;
        let s = [line(&X3, &Y3), line(&X3, &Y3)];
        let f = frame();
        let h = at(&f, &s, 140.0, 50.0, HitMode::Grouped);
        let o = ops(&h, &f, HitMode::Grouped);
        assert_eq!(o.len(), 3 + 2);
        assert_eq!(
            o[0],
            Op::ClipRect {
                x: 40.0,
                y: 10.0,
                w: 200.0,
                h: 100.0
            }
        );
        assert_eq!(
            o[1],
            Op::Line {
                x0: 140.0,
                y0: 10.0,
                x1: 140.0,
                y1: 110.0,
                stroke_w: CROSSHAIR_WIDTH_PX,
                rgba: CROSSHAIR_RGBA,
                dash_id: 0
            }
        );
        let Op::Polyline { points, flags, .. } = &o[2] else {
            panic!("{:?}", o[2])
        };
        assert_eq!(points, &[140.0, 90.0, 140.0, 90.0]);
        assert_eq!(*flags, crate::dl::ops::POLY_ROUND_CAPS);
        assert_eq!(o[4], Op::Restore);
    }

    #[test]
    fn solo_has_no_crosshair() {
        use crate::dl::decode::Op;
        let s = [line(&X3, &Y3)];
        let f = frame();
        let h = at(&f, &s, 140.0, 85.0, HitMode::Solo);
        let o = ops(&h, &f, HitMode::Solo);
        assert_eq!(o.len(), 3);
        assert!(!o.iter().any(|o| matches!(o, Op::Line { .. })));
    }

    #[test]
    fn nearest_dot_is_larger() {
        let hi = [5.0f32; 3];
        let s = [line(&X3, &Y3), line(&X3, &hi)];
        let f = frame();
        let h = at(&f, &s, 140.0, 70.0, HitMode::Grouped);
        assert_eq!(h.nearest, 1);
        assert_eq!(
            dot_widths(&ops(&h, &f, HitMode::Grouped)),
            [DOT_RADIUS_PX * 2.0, NEAREST_DOT_RADIUS_PX * 2.0]
        );
        let h = Hits { nearest: -1, ..h };
        assert_eq!(
            dot_widths(&ops(&h, &f, HitMode::Grouped)),
            [DOT_RADIUS_PX * 2.0; 2]
        );
    }

    #[test]
    fn a_bar_hit_adds_a_translucent_fill_rect() {
        use crate::dl::decode::Op;
        let v = [4.0f32, 8.0, 2.0];
        let f = bar_frame();
        let h = at(&f, &[bar(&X3, &v)], 190.0, 50.0, HitMode::Grouped);
        let o = ops(&h, &f, HitMode::Grouped);
        // clip, crosshair, fill, dot, restore
        assert_eq!(o.len(), 5);
        // value 8 is py 30, the baseline 0 is py 110
        let Op::FillRect {
            y, h: fh, rgba, w, ..
        } = o[2]
        else {
            panic!("{:?}", o[2])
        };
        assert_eq!((y, fh, rgba), (30.0, 80.0, BAR_HIGHLIGHT_RGBA));
        assert!(w > 0.0 && w < 100.0);
    }

    #[test]
    fn a_negative_bar_hangs_from_the_baseline() {
        use crate::dl::decode::Op;
        let v = [4.0f32, -4.0, 2.0];
        let mut f = bar_frame();
        f.y = vec![(-5.0, 5.0)]; // baseline at py 60
        let h = at(&f, &[bar(&X3, &v)], 190.0, 50.0, HitMode::Grouped);
        let Op::FillRect { y, h: fh, .. } = ops(&h, &f, HitMode::Grouped)[2] else {
            panic!()
        };
        assert_eq!((y, fh), (60.0, 40.0));
    }

    #[test]
    fn a_bar_takes_its_baseline_from_its_own_axis() {
        use crate::dl::decode::Op;
        let v = [4.0f32; 3];
        let mut f = bar_frame();
        f.y = vec![(0.0, 10.0), (-5.0, 5.0)]; // axis 1: value 4 at py 20, baseline at py 60
        let mut s = bar(&X3, &v);
        s.axis = 1;
        let h = at(&f, &[s], 190.0, 50.0, HitMode::Grouped);
        let Op::FillRect { y, h: fh, .. } = ops(&h, &f, HitMode::Grouped)[2] else {
            panic!()
        };
        assert_eq!((y, fh), (20.0, 40.0));
    }

    #[test]
    fn a_bar_cut_by_the_plot_edge_stays_inside_the_plot() {
        let v = [4.0f32; 3];
        let mut f = bar_frame();
        f.x = (1.0, 2.5); // bar 1's column starts left of the plot
        let h = at(&f, &[bar(&X3, &v)], 50.0, 50.0, HitMode::Grouped);
        let (l, r, _) = h.hits[0].bar.unwrap();
        assert_eq!(l, 40.0);
        assert!(r > l && r <= 340.0);
        assert!(h.hits[0].px >= 40.0 && h.hits[0].px <= 340.0);
    }

    #[test]
    fn a_bar_wholly_outside_the_plot_is_not_hit() {
        let v = [4.0f32; 3];
        let mut f = bar_frame();
        f.x = (1.4, 2.5); // bar 1's column ends at about 1.35; the slot reaches 1.5
        let h = at(&f, &[bar(&X3, &v)], 50.0, 50.0, HitMode::Grouped);
        assert!(h.hits.is_empty());
    }

    #[test]
    fn overlay_never_exceeds_the_op_bound() {
        let x = [1.0];
        let ys: Vec<[f32; 1]> = (0..40).map(|i| [i as f32 / 10.0]).collect();
        let lines: Vec<Series> = ys.iter().map(|y| line(&x, y)).collect();
        let bars: Vec<Series> = ys.iter().map(|y| bar(&x, y)).collect();
        for (f, s) in [(frame(), &lines), (bar_frame(), &bars)] {
            let h = at(&f, s, 140.0, 50.0, HitMode::Grouped);
            assert_eq!(h.hits.len(), MAX_HITS);
            let n = ops(&h, &f, HitMode::Grouped).len();
            assert!(n <= 3 + 2 * MAX_HITS, "{n}");
        }
    }

    proptest! {
        #[test]
        fn grouped_anchor_equals_a_linear_scan(
            mut x in prop::collection::vec(0u32..400, 1..40),
            gaps in prop::collection::vec(any::<bool>(), 40),
            ptr in 1u32..999,
        ) {
            x.sort_unstable();
            let xs: Vec<f64> = x.iter().map(|&v| f64::from(v) / 4.0).collect();
            let ys: Vec<f32> = (0..xs.len())
                .map(|i| if gaps[i] { f32::NAN } else { i as f32 })
                .collect();
            let mut f = frame();
            f.plot.w = 1000.0;
            f.x = (0.0, 100.0);
            f.y = vec![(0.0, 100.0)];
            let px = 40.0 + ptr as f32;
            let pd = Linear { d0: 0.0, d1: 100.0, r0: 40.0, r1: 1040.0 }.invert(f64::from(px));
            let mut best = 0;
            for i in 1..xs.len() {
                if (xs[i] - pd).abs() < (xs[best] - pd).abs() {
                    best = i;
                }
            }
            let h = hit_test(&f, &[line(&xs, &ys)], px, 50.0, HitMode::Grouped);
            if ys[best].is_finite() {
                prop_assert_eq!(idx(&h), vec![(0, best as u32)]);
            } else {
                prop_assert!(h.hits.is_empty());
            }
        }
    }

    #[test]
    fn an_area_series_is_hit_like_a_line() {
        let area = [ser(SeriesKind::Area, &X3, &Y3)];
        let line = [line(&X3, &Y3)];
        for mode in [HitMode::Grouped, HitMode::Solo] {
            let want = at(&frame(), &line, 140.0, 90.0, mode);
            assert!(!want.hits.is_empty());
            let got = at(&frame(), &area, 140.0, 90.0, mode);
            assert_eq!((idx(&got), got.anchor_px), (idx(&want), want.anchor_px));
        }
    }

    fn dotted(dots: &[u32]) -> HitFrame {
        HitFrame {
            dots: dots.iter().map(|&i| (0, i)).collect(),
            ..frame()
        }
    }

    #[test]
    fn only_drawn_dots_are_hit_and_keep_their_own_index() {
        let sr = [ser(SeriesKind::Scatter, &[2.0, 0.0, 1.0], &[5.0, 5.0, 5.0])];
        let f = dotted(&[0, 2]);
        assert_eq!(idx(&at(&f, &sr, 141.0, 60.0, HitMode::Solo)), [(0, 2)]);
        // the point at x = 0 is not drawn, so there is nothing within reach of it
        assert!(at(&f, &sr, 42.0, 60.0, HitMode::Solo).hits.is_empty());
    }

    #[test]
    fn solo_takes_the_dot_nearest_in_both_directions() {
        let sr = [ser(SeriesKind::Scatter, &[1.0, 1.0], &[2.0, 8.0])];
        let h = at(&dotted(&[0, 1]), &sr, 142.0, 32.0, HitMode::Solo);
        assert_eq!(idx(&h), [(0, 1)]);
    }

    #[test]
    fn grouped_scatter_joins_a_line_only_near_its_column() {
        let scatter = |x: &'static [f64]| ser(SeriesKind::Scatter, x, &[5.0, 5.0]);
        let f = HitFrame {
            dots: vec![(1, 0), (1, 1)],
            ..frame()
        };
        let near = [line(&[1.0], &[5.0]), scatter(&[1.1, 1.9])];
        let h = at(&f, &near, 141.0, 60.0, HitMode::Grouped);
        assert_eq!(idx(&h), [(0, 0), (1, 0)]);
        let far = [line(&[1.0], &[5.0]), scatter(&[1.8, 1.9])];
        assert_eq!(idx(&at(&f, &far, 141.0, 60.0, HitMode::Grouped)), [(0, 0)]);
    }

    #[test]
    fn grouped_scatter_alone_anchors_on_the_nearest_dot_column() {
        let sr = [ser(SeriesKind::Scatter, &[0.5, 1.5], &[1.0, 9.0])];
        let h = at(&dotted(&[0, 1]), &sr, 100.0, 20.0, HitMode::Grouped);
        assert_eq!((idx(&h), h.anchor_px), (vec![(0, 0)], Some(90.0)));
    }

    #[test]
    fn a_dot_under_the_pointer_wins_the_column_from_a_far_line_point() {
        // a trend line with a sample only at each end, and a dot half way
        let sr = [
            line(&[0.0, 2.0], &[0.0, 10.0]),
            ser(SeriesKind::Scatter, &[1.0], &[2.0]),
        ];
        let f = HitFrame {
            dots: vec![(1, 0)],
            ..frame()
        };
        let h = at(&f, &sr, 140.0, 90.0, HitMode::Grouped);
        assert_eq!((idx(&h), h.anchor_px), (vec![(1, 0)], Some(140.0)));
        assert_eq!(h.nearest, 0);
    }

    #[test]
    fn a_dot_under_the_pointer_is_hit_inside_a_bar_slot() {
        // one bar slot covers the plot, and the dot is well off the bar's centre
        let sr = [
            bar(&[1.0], &[5.0]),
            ser(SeriesKind::Scatter, &[1.6], &[2.0]),
        ];
        let f = HitFrame {
            dots: vec![(1, 0)],
            slot: 2.0,
            ..frame()
        };
        let h = at(&f, &sr, 200.0, 90.0, HitMode::Grouped);
        assert_eq!(idx(&h), [(0, 0), (1, 0)]);
    }

    fn mark(series: u32, first: u32, rows: u32, cx: f32) -> CandleMark {
        CandleMark {
            series,
            first,
            rows,
            cx,
            open: 4.0,
            high: 9.0,
            low: 1.0,
            close: 6.0,
        }
    }

    fn candled(candles: Vec<CandleMark>) -> HitFrame {
        HitFrame { candles, ..frame() }
    }

    fn candle_series<'a>() -> Series<'a> {
        ser(SeriesKind::Candlestick, &X3, &Y3)
    }

    #[test]
    fn grouped_reports_a_candle_beside_a_line() {
        let f = candled(vec![mark(0, 1, 1, 140.0)]);
        let sr = [candle_series(), line(&X3, &Y3)];
        let h = at(&f, &sr, 141.0, 60.0, HitMode::Grouped);
        assert_eq!(idx(&h), [(0, 1), (1, 1)]);
        let c = h.hits[0];
        assert_eq!((c.x, c.y, c.px, c.py), (1.0, 6.0, 140.0, 50.0));
        let want = CandleHit {
            open: 4.0,
            high: 9.0,
            low: 1.0,
            rows: 1,
        };
        assert_eq!((c.candle, h.hits[1].candle), (Some(want), None));
    }

    #[test]
    fn the_anchor_is_the_nearer_of_point_and_candle() {
        let f = candled(vec![mark(0, 0, 1, 70.0)]);
        let sr = [candle_series(), line(&[1.0], &[5.0])];
        let h = at(&f, &sr, 75.0, 60.0, HitMode::Grouped);
        assert_eq!(h.anchor_px, Some(70.0));
        assert_eq!(idx(&h), [(0, 0)]);
    }

    #[test]
    fn grouped_picks_the_candle_in_the_column_however_far_above_the_pointer() {
        // candles 10 px apart, all inside the grouped reach; the neighbour reaches the pointer
        let near = CandleMark {
            high: 4.0,
            low: 1.0,
            open: 2.0,
            close: 3.0,
            ..mark(0, 0, 1, 140.0)
        };
        let f = candled(vec![near, mark(0, 1, 1, 150.0)]);
        let sr = [candle_series()];
        let h = at(&f, &sr, 141.0, 15.0, HitMode::Grouped);
        assert_eq!((idx(&h), h.anchor_px), (vec![(0, 0)], Some(140.0)));
    }

    #[test]
    fn solo_hits_a_candle_anywhere_from_high_to_low() {
        // high is at py 20, low at 100, close at 50
        let f = candled(vec![mark(0, 0, 1, 90.0), mark(0, 1, 1, 160.0)]);
        let sr = [candle_series()];
        assert_eq!(idx(&at(&f, &sr, 158.0, 95.0, HitMode::Solo)), [(0, 1)]);
        assert_eq!(idx(&at(&f, &sr, 92.0, 25.0, HitMode::Solo)), [(0, 0)]);
    }

    #[test]
    fn a_merged_candle_reports_its_first_row_and_count() {
        let f = candled(vec![mark(0, 1, 50, 140.0)]);
        let h = at(&f, &[candle_series()], 141.0, 60.0, HitMode::Solo);
        assert_eq!(h.hits[0].index, 1);
        assert_eq!(h.hits[0].candle.map(|c| c.rows), Some(50));
    }

    #[test]
    fn a_hidden_or_undrawn_candle_is_not_hit() {
        let mut hidden = candle_series();
        hidden.visible = false;
        let f = candled(vec![mark(0, 1, 1, 140.0)]);
        assert!(
            at(&f, &[hidden], 141.0, 60.0, HitMode::Grouped)
                .hits
                .is_empty()
        );
        let none = candled(Vec::new());
        assert!(
            at(&none, &[candle_series()], 141.0, 60.0, HitMode::Grouped)
                .hits
                .is_empty()
        );
    }

    /// A 4 x 2 grid on a plot 200 x 100 at (40, 10): cells are 50 x 50 px, x positions 0..3.
    fn grid(rows_down: bool, block_cols: u32) -> HitFrame {
        let mut f = frame();
        f.heat = Some(HeatLayout {
            plot: f.plot,
            x: Linear {
                d0: -0.5,
                d1: 3.5,
                r0: 40.0,
                r1: 240.0,
            },
            columns: 4,
            rows: 2,
            rows_down,
            block_cols,
            block_rows: 1,
            cell_w: 50.0,
            cell_h: 50.0,
        });
        f
    }

    const GRID: [f32; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, f32::NAN, 7.0, 8.0];

    fn cells() -> [Series<'static>; 1] {
        [ser(SeriesKind::Heatmap, &[], &GRID)]
    }

    #[test]
    fn a_heatmap_hit_is_the_cell_under_the_pointer() {
        // second column, lower half: row 0 for numbered rows, row 1 for named ones
        for (rows_down, row) in [(false, 0), (true, 1)] {
            let h = at(&grid(rows_down, 1), &cells(), 95.0, 80.0, HitMode::Grouped);
            let col = if rows_down { 0 } else { 1 };
            // the empty cell (row 1, column 1) has no hit
            if rows_down {
                assert!(h.hits.is_empty());
            }
            let px = 40.0 + 50.0 * f64::from(col) + 25.0;
            let h = at(
                &grid(rows_down, 1),
                &cells(),
                px as f32,
                80.0,
                HitMode::Grouped,
            );
            let c = h.hits[0];
            assert_eq!(c.index, row * 4 + col);
            assert_eq!(c.y, f64::from(GRID[(row * 4 + col) as usize]));
            assert_eq!(
                (c.x, c.px, c.py, h.nearest),
                (f64::from(col), px as f32, 85.0, 0)
            );
        }
    }

    #[test]
    fn a_merged_block_reports_mean_min_max_and_count() {
        // blocks of three columns: the second one is partial
        let h = at(&grid(true, 3), &cells(), 60.0, 80.0, HitMode::Solo);
        let c = h.hits[0];
        assert_eq!((c.index, c.y, c.x, c.px), (4, 6.0, 1.0, 115.0));
        assert_eq!(
            c.cell,
            Some(CellHit {
                count: 2,
                min: 5.0,
                max: 7.0
            })
        );
        let last = at(&grid(true, 3), &cells(), 200.0, 80.0, HitMode::Solo).hits[0];
        assert_eq!((last.index, last.y, last.x, last.px), (7, 8.0, 3.0, 215.0));
        assert_eq!(
            h,
            at(&grid(true, 3), &cells(), 60.0, 80.0, HitMode::Grouped)
        );
        assert!(
            at(&grid(true, 3), &cells(), 20.0, 80.0, HitMode::Solo)
                .hits
                .is_empty()
        );
    }

    #[test]
    fn the_overlay_outlines_the_block() {
        let f = grid(true, 3);
        let h = at(&f, &cells(), 200.0, 80.0, HitMode::Grouped);
        let mut b = Builder::new();
        b.reset(300.0, 200.0, 1.0);
        overlay(&f, &h, HitMode::Grouped, &mut b);
        let d = decode(b.finish().bytes).unwrap();
        let [
            Op::ClipRect { .. },
            Op::Polyline { points, .. },
            Op::Restore,
        ] = &d.ops[..]
        else {
            panic!("{:?}", d.ops)
        };
        assert_eq!(
            points,
            &[
                190.0, 60.0, 240.0, 60.0, 240.0, 110.0, 190.0, 110.0, 190.0, 60.0
            ]
        );
    }

    /// A donut at (200, 100), radii 40 and 80, in a plot of 100..300 by 10..190. Values 1, 4, 3
    /// run -90..-45, -45..135 and 135..270 degrees, so the last one crosses 9 o'clock.
    fn donut(hidden: &[&str]) -> HitFrame {
        let mut f = frame();
        f.plot = Rect {
            x: 100.0,
            y: 10.0,
            w: 200.0,
            h: 180.0,
        };
        f.y = Vec::new();
        f.pie = Some(PieLayout {
            plot: f.plot,
            cx: 200.0,
            cy: 100.0,
            r_inner: 40.0,
            r_outer: 80.0,
            slices: crate::layout::pie::slices(&[1.0, 4.0, 3.0], &["a", "b", "c"], hidden),
            legend: None,
            items: Vec::new(),
        });
        f
    }

    /// The point `r` from the donut's centre at `degrees`.
    fn polar(degrees: f64, r: f64) -> (f32, f32) {
        let a = degrees.to_radians();
        ((200.0 + r * a.cos()) as f32, (100.0 + r * a.sin()) as f32)
    }

    fn slice_at(f: &HitFrame, (px, py): (f32, f32), m: HitMode) -> Option<u32> {
        at(f, &[], px, py, m).hits.first().map(|h| h.series)
    }

    #[test]
    fn a_pie_hit_is_the_slice_under_the_pointer() {
        let f = donut(&[]);
        for (degrees, slice) in [
            (-67.5, 0),
            (0.0, 1),
            (100.0, 1),
            (170.0, 2),
            (-170.0, 2),
            (-100.0, 2),
        ] {
            let p = polar(degrees, 60.0);
            assert_eq!(slice_at(&f, p, HitMode::Grouped), Some(slice), "{degrees}");
        }
        let (px, py) = polar(170.0, 60.0);
        let got = at(&f, &[], px, py, HitMode::Grouped);
        let h = got.hits[0];
        assert_eq!(
            (h.series, h.index, h.x, h.y, h.share),
            (2, 2, 2.0, 3.0, Some(0.375))
        );
        // the middle of the slice: 202.5 degrees, halfway across the ring
        let (mx, my) = polar(202.5, 60.0);
        assert!((h.px - mx).abs() < 0.01 && (h.py - my).abs() < 0.01);
        assert_eq!((got.anchor_px, got.nearest), (Some(h.px), 0));
        assert_eq!(at(&f, &[], px, py, HitMode::Solo), got);
    }

    #[test]
    fn a_pie_has_no_hit_off_the_ring() {
        let f = donut(&[]);
        for p in [
            (200.0, 100.0),
            polar(0.0, 39.0),
            polar(0.0, 81.0),
            (50.0, 100.0),
        ] {
            assert_eq!(slice_at(&f, p, HitMode::Grouped), None, "{p:?}");
        }
        assert_eq!(
            slice_at(&donut(&["a", "b", "c"]), polar(0.0, 60.0), HitMode::Grouped),
            None
        );
        // with b hidden, a runs -90..0 and c the rest
        let f = donut(&["b"]);
        assert_eq!(slice_at(&f, polar(-45.0, 60.0), HitMode::Grouped), Some(0));
        assert_eq!(slice_at(&f, polar(45.0, 60.0), HitMode::Grouped), Some(2));
    }

    #[test]
    fn a_pie_overlay_is_a_ring_beyond_the_slice() {
        let f = donut(&[]);
        let (px, py) = polar(0.0, 60.0);
        let hits = at(&f, &[], px, py, HitMode::Grouped);
        let got = ops(&hits, &f, HitMode::Grouped);
        let slice = &f.pie.as_ref().unwrap().slices[1];
        assert_eq!(got.len(), 3, "{got:?}");
        assert!(matches!(got[0], Op::ClipRect { .. }) && matches!(got[2], Op::Restore));
        assert_eq!(
            got[1],
            Op::Arc {
                cx: 200.0,
                cy: 100.0,
                r_inner: 80.0,
                r_outer: 84.0,
                start: slice.start,
                end: slice.end,
                rgba: slice.rgba,
            }
        );
    }
}
