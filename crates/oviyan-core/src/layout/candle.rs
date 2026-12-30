//! Candlesticks and OHLC bars: rectangles in two batches a series (rising, falling). Dense data is
//! merged into one candle per 4 px cell.

use super::line::Frame;
use super::{Series, SeriesKind, series_rgba};
use crate::dl::Builder;
use crate::dl::ops::FLAG_HAD_GAPS;
use crate::downsample::Pyramid;
use crate::error::ConfigError;

/// The width of a merged cell in CSS px: a 3 px body and a 1 px space.
pub const CANDLE_CELL_PX: f32 = 4.0;
/// The default colour of a rising candle (`close >= open`).
pub const CANDLE_UP_RGBA: u32 = 0x0A9E86FF;
/// The default colour of a falling candle.
pub const CANDLE_DOWN_RGBA: u32 = 0xC4262EFF;

/// The body width as a share of the row spacing, and its limits in CSS px.
const BODY_SHARE: f64 = 0.7;
const BODY_PX: (f64, f64) = (1.0, 40.0);
/// Rows read to find the spacing.
const SPACING_ROWS: usize = 257;

/// Open, high, low and close of one series. A gap row (a value not finite, `high < low`, or open or
/// close outside high to low) is NaN in all four.
pub struct CandleData {
    open: Vec<f32>,
    high: Vec<f32>,
    low: Vec<f32>,
    close: Vec<f32>,
    /// Over `high` and over `low`.
    max: Pyramid,
    min: Pyramid,
    has_gaps: bool,
}

impl CandleData {
    pub fn new(
        mut open: Vec<f32>,
        mut high: Vec<f32>,
        mut low: Vec<f32>,
        mut close: Vec<f32>,
    ) -> Result<CandleData, ConfigError> {
        let n = close.len();
        if open.len() != n || high.len() != n || low.len() != n {
            return Err(ConfigError::LengthMismatch);
        }
        let mut has_gaps = false;
        let rows = open.iter_mut().zip(&mut high).zip(&mut low).zip(&mut close);
        for (((o, h), l), c) in rows {
            let valid = [*o, *h, *l, *c].iter().all(|v| v.is_finite())
                && *l <= *h
                && (*l..=*h).contains(o)
                && (*l..=*h).contains(c);
            if !valid {
                (*o, *h, *l, *c) = (f32::NAN, f32::NAN, f32::NAN, f32::NAN);
                has_gaps = true;
            }
        }
        let (max, min) = (Pyramid::new(&high), Pyramid::new(&low));
        Ok(CandleData {
            open,
            high,
            low,
            close,
            max,
            min,
            has_gaps,
        })
    }

    pub fn open(&self) -> &[f32] {
        &self.open
    }

    pub fn high(&self) -> &[f32] {
        &self.high
    }

    pub fn low(&self) -> &[f32] {
        &self.low
    }

    pub fn close(&self) -> &[f32] {
        &self.close
    }
}

/// What a candlestick series has besides its close (`Series::y`).
#[derive(Clone, Copy)]
pub struct Candles<'a> {
    pub data: &'a CandleData,
    /// `None` takes `CANDLE_DOWN_RGBA`.
    pub down_rgba: Option<u32>,
    /// Draws OHLC bars instead of candles.
    pub ohlc: bool,
}

/// One candle that was drawn: a row, or the merged rows of a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CandleMark {
    pub series: u32,
    /// The first valid row.
    pub first: u32,
    /// Rows from the first valid row to the last.
    pub rows: u32,
    pub cx: f32,
    pub open: f32,
    pub high: f32,
    pub low: f32,
    pub close: f32,
}

/// The x distance one row takes: the median positive step over the first rows (the lower middle for
/// an even count); 1 on a category axis, or when there is no step.
pub(crate) fn spacing(s: &Series, categories: bool) -> f64 {
    if categories {
        return 1.0;
    }
    let mut steps: Vec<f64> = (1..s.x.len().min(SPACING_ROWS))
        .filter_map(|i| Some(s.x.get(i)? - s.x.get(i - 1)?))
        .filter(|d| *d > 0.0 && d.is_finite())
        .collect();
    steps.sort_unstable_by(f64::total_cmp);
    steps
        .get(steps.len().saturating_sub(1) / 2)
        .copied()
        .unwrap_or(1.0)
}

/// The rows from `pad` before `x0` to `pad` after `x1`, as `lo..hi`.
fn rows_near(s: &Series, x0: f64, x1: f64, pad: f64) -> (usize, usize) {
    let lo = s.x.count_below(x0 - pad, false);
    let hi = s.x.count_below(x1 + pad, true).min(s.y.len());
    (lo, hi.max(lo))
}

/// The least low and greatest high of the rows that can show in the window; `None` without a valid
/// row. A row past an end counts for half a spacing, but no more than a widest body across a chart
/// `width` px wide, so a spacing far wider than the window adds no rows that are not drawn.
pub(crate) fn extent(
    s: &Series,
    categories: bool,
    x0: f64,
    x1: f64,
    width: f64,
) -> Option<(f32, f32)> {
    let data = s.candles?.data;
    let pad = (spacing(s, categories) / 2.0).min((x1 - x0) * BODY_PX.1 / width);
    let (lo, hi) = rows_near(s, x0, x1, pad);
    let (bottom, _) = data.min.visible_minmax(&data.low, lo, hi)?;
    let (_, top) = data.max.visible_minmax(&data.high, lo, hi)?;
    Some((bottom, top))
}

/// Where the rectangles of one chart go: the plot box, and the two batches of one series.
struct Sheet {
    l: f64,
    t: f64,
    r: f64,
    b: f64,
    up: Vec<[f32; 4]>,
    down: Vec<[f32; 4]>,
}

impl Sheet {
    /// The part of the rectangle inside the plot, if it has one.
    fn push(&mut self, rising: bool, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (x0, x1) = (x0.max(self.l), x1.min(self.r));
        let (y0, y1) = (y0.max(self.t), y1.min(self.b));
        if x1 > x0 && y1 > y0 {
            let batch = if rising { &mut self.up } else { &mut self.down };
            batch.push([x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32]);
        }
    }

    /// One candle at `cx`, its values already in pixels. True when any of it is on the plot.
    #[allow(clippy::too_many_arguments)]
    fn candle(
        &mut self,
        ohlc: bool,
        rising: bool,
        cx: f64,
        body: f64,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
    ) -> bool {
        let before = self.up.len() + self.down.len();
        self.push(rising, cx - 0.5, high, cx + 0.5, low);
        if ohlc {
            let tick = (body / 2.0).max(1.0);
            self.push(rising, cx - tick, open - 0.5, cx, open + 0.5);
            self.push(rising, cx, close - 0.5, cx + tick, close + 0.5);
        } else {
            let (mut top, mut bottom) = (open.min(close), open.max(close));
            if bottom - top < 1.0 {
                let mid = (top + bottom) / 2.0;
                (top, bottom) = (mid - 0.5, mid + 0.5);
            }
            self.push(rising, cx - body / 2.0, top, cx + body / 2.0, bottom);
        }
        self.up.len() + self.down.len() > before
    }
}

/// Two rectangle batches for each visible candlestick series. Returns the candles drawn, in draw
/// order.
pub(crate) fn draw_candles(
    series: &[Series],
    f: &Frame,
    categories: bool,
    b: &mut Builder,
) -> Vec<CandleMark> {
    let mut marks = Vec::new();
    let mut sheet = Sheet {
        l: f64::from(f.plot.x),
        t: f64::from(f.plot.y),
        r: f64::from(f.plot.x + f.plot.w),
        b: f64::from(f.plot.y + f.plot.h),
        up: Vec::new(),
        down: Vec::new(),
    };
    let span = f.x1 - f.x0;
    let px_per_unit = f.plot_w / span;
    for (si, s) in series.iter().enumerate() {
        let (true, SeriesKind::Candlestick, Some(c)) = (s.visible, s.kind, s.candles) else {
            continue;
        };
        let Some(axis) = f.axes.get(usize::from(s.axis)) else {
            continue;
        };
        let data = c.data;
        if data.has_gaps {
            b.set_flag(FLAG_HAD_GAPS);
        }
        let g = spacing(s, categories);
        let (lo, hi) = rows_near(s, f.x0, f.x1, g / 2.0);
        let merge = g * px_per_unit < f64::from(CANDLE_CELL_PX)
            || (hi - lo) as f64 > f.plot_w / f64::from(CANDLE_CELL_PX);
        let y = |v: f32| axis.y.map(f64::from(v));
        let mut draw =
            |sheet: &mut Sheet, cx: f64, body: f64, first: usize, last: usize, high, low| {
                let (Some(&open), Some(&close)) = (data.open.get(first), data.close.get(last))
                else {
                    return;
                };
                let values = (y(open), y(high), y(low), y(close));
                let shown = sheet.candle(
                    c.ohlc,
                    close >= open,
                    cx,
                    body,
                    values.0,
                    values.1,
                    values.2,
                    values.3,
                );
                if shown {
                    marks.push(CandleMark {
                        series: si as u32,
                        first: first as u32,
                        rows: (last - first + 1) as u32,
                        cx: cx as f32,
                        open,
                        high,
                        low,
                        close,
                    });
                }
            };
        if !merge {
            let body = (BODY_SHARE * g * px_per_unit).clamp(BODY_PX.0, BODY_PX.1);
            for i in lo..hi {
                let (Some(x), Some(&high), Some(&low)) =
                    (s.x.get(i), data.high.get(i), data.low.get(i))
                else {
                    continue;
                };
                if high.is_finite() {
                    draw(&mut sheet, f.x.map(x), body, i, i, high, low);
                }
            }
        } else {
            // cells are fixed in data units, so their borders do not move on a pan
            let width = f64::from(CANDLE_CELL_PX) * span / f.plot_w;
            if !(width.is_finite() && width > 0.0) {
                continue;
            }
            // no further than a cell past the window: a wide spacing must not add cells
            let (mut i, hi) = rows_near(s, f.x0, f.x1, (g / 2.0).min(width));
            while i < hi {
                let Some(x) = s.x.get(i) else { break };
                let mut cell = (x / width).floor();
                let below = |c: f64| s.x.count_below((c + 1.0) * width, false);
                let mut end = below(cell).clamp(i + 1, hi);
                // an end cell that the plot edge would cut joins its neighbour, so none overlap
                let mid = |c: f64| f.x.map((c + 0.5) * width);
                if i == 0 && end < hi && x >= f.x0 && mid(cell) < sheet.l + 1.5 {
                    cell += 1.0;
                    end = below(cell).clamp(end, hi);
                }
                if end < hi
                    && hi == s.y.len()
                    && mid(cell + 1.0) > sheet.r - 1.5
                    && s.x.get(hi - 1).is_some_and(|v| v <= f.x1)
                {
                    end = hi;
                }
                let (from, to) = data.max.ends(i, end - 1);
                if let (Some(first), Some(last)) = (from, to)
                    && let Some((_, high)) = data.max.visible_minmax(&data.high, i, end)
                    && let Some((low, _)) = data.min.visible_minmax(&data.low, i, end)
                {
                    let mut cx = f.x.map((cell + 0.5) * width);
                    let inside = s.x.get(first).is_some_and(|v| v >= f.x0)
                        && s.x.get(last).is_some_and(|v| v <= f.x1);
                    // an end candle whose rows are all shown is not cut by the plot edge
                    if inside && sheet.r - sheet.l >= 3.0 {
                        cx = cx.clamp(sheet.l + 1.5, sheet.r - 1.5);
                    }
                    draw(&mut sheet, cx, 3.0, first, last, high, low);
                }
                i = end;
            }
        }
        let up = series_rgba(s, si);
        b.rect_batch(0.0, &sheet.up, up);
        b.rect_batch(0.0, &sheet.down, c.down_rgba.unwrap_or(CANDLE_DOWN_RGBA));
        sheet.up.clear();
        sheet.down.clear();
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::{Builder, Decoded, Op, decode};
    use crate::layout::chart::{Laid, MixedLayout, build};
    use crate::layout::line::{LineScratch, build_lines};
    use crate::layout::{ChartConfig, PALETTE};
    use crate::text::FixedWidth;
    use crate::xs::Xs;

    const X: [f64; 3] = [0.0, 1.0, 2.0];

    /// Rows as (open, high, low, close).
    fn data(rows: &[(f32, f32, f32, f32)]) -> CandleData {
        CandleData::new(
            rows.iter().map(|r| r.0).collect(),
            rows.iter().map(|r| r.1).collect(),
            rows.iter().map(|r| r.2).collect(),
            rows.iter().map(|r| r.3).collect(),
        )
        .unwrap()
    }

    fn three() -> CandleData {
        data(&[
            (2.0, 5.0, 1.0, 4.0),
            (4.0, 6.0, 3.0, 3.5),
            (3.5, 7.0, 3.0, 6.0),
        ])
    }

    fn candles<'a>(x: &'a [f64], d: &'a CandleData) -> Series<'a> {
        Series {
            x: Xs::Slice(x),
            y: d.close(),
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Candlestick,
            axis: 0,
            candles: Some(Candles {
                data: d,
                down_rgba: None,
                ohlc: false,
            }),
            heat: None,
            pie: None,
        }
    }

    fn other<'a>(kind: SeriesKind, x: &'a [f64], y: &'a [f32]) -> Series<'a> {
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

    fn try_run(
        cfg: &ChartConfig,
        series: &[Series],
        labels: &[&str],
    ) -> Result<(MixedLayout, Decoded), ConfigError> {
        let (mut b, mut l) = (Builder::new(), Builder::new());
        let laid = build(
            cfg,
            series,
            labels,
            false,
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut b,
            &mut l,
        )?;
        let Laid::Mixed(m) = laid else {
            panic!("not the mixed route: {laid:?}");
        };
        Ok((m, decode(b.finish().bytes).unwrap()))
    }

    fn run(cfg: &ChartConfig, series: &[Series]) -> (MixedLayout, Decoded) {
        try_run(cfg, series, &[]).unwrap()
    }

    /// The rectangles of one colour.
    fn rects(d: &Decoded, colour: u32) -> Vec<[f32; 4]> {
        d.ops
            .iter()
            .filter_map(|op| match op {
                Op::RectBatch {
                    radius,
                    rects,
                    rgba,
                } if rgba.first() == Some(&colour) => {
                    assert_eq!(*radius, 0.0);
                    Some(rects.clone())
                }
                _ => None,
            })
            .flatten()
            .collect()
    }

    fn all(d: &Decoded) -> Vec<[f32; 4]> {
        [rects(d, CANDLE_UP_RGBA), rects(d, CANDLE_DOWN_RGBA)].concat()
    }

    fn inside(m: &MixedLayout, r: [f32; 4]) -> bool {
        let p = m.plot;
        r[0] >= p.x - 0.01
            && r[1] >= p.y - 0.01
            && r[0] + r[2] <= p.x + p.w + 0.01
            && r[1] + r[3] <= p.y + p.h + 0.01
    }

    fn close_to(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn new_marks_bad_rows() {
        let d = data(&[
            (2.0, 5.0, 1.0, 4.0),
            (f32::NAN, 5.0, 1.0, 4.0),
            (2.0, 1.0, 5.0, 4.0),
            (9.0, 5.0, 1.0, 4.0),
            (2.0, 5.0, 1.0, 0.0),
        ]);
        for i in 1..5 {
            for v in [d.open()[i], d.high()[i], d.low()[i], d.close()[i]] {
                assert!(v.is_nan(), "row {i}");
            }
        }
        assert_eq!(d.open()[0], 2.0);
        let short = CandleData::new(vec![1.0], vec![1.0, 2.0], vec![1.0], vec![1.0]);
        assert_eq!(short.err(), Some(ConfigError::LengthMismatch));
    }

    #[test]
    fn a_candle_is_a_wick_and_a_body() {
        let d = three();
        let (m, list) = run(&ChartConfig::default(), &[candles(&X, &d)]);
        let y = |v: f32| m.axes[0].y.map(v.into()) as f32;
        let (up, down) = (rects(&list, CANDLE_UP_RGBA), rects(&list, CANDLE_DOWN_RGBA));
        // rows 0 and 2 rise, row 1 falls; a wick then a body each
        assert_eq!((up.len(), down.len()), (4, 2));
        let [wick, body] = [up[0], up[1]];
        assert!(close_to(wick[2], 1.0));
        assert!(close_to(wick[1], y(5.0)) && close_to(wick[1] + wick[3], y(1.0)));
        assert!(close_to(body[1], y(4.0)) && close_to(body[1] + body[3], y(2.0)));
        assert!(close_to(body[0] + body[2] / 2.0, wick[0] + 0.5));
        assert!(close_to(down[1][1], y(4.0)) && close_to(down[1][1] + down[1][3], y(3.5)));
        assert_eq!(m.candles.len(), 3);
        assert_eq!(
            (m.candles[1].first, m.candles[1].rows, m.candles[1].close),
            (1, 1, 3.5)
        );
    }

    #[test]
    fn ohlc_is_three_rects() {
        let d = data(&[(2.0, 5.0, 1.0, 4.0)]);
        let mut s = candles(&[0.0], &d);
        s.candles = Some(Candles {
            data: &d,
            down_rgba: None,
            ohlc: true,
        });
        let (m, list) = run(&ChartConfig::default(), &[s]);
        let y = |v: f32| m.axes[0].y.map(v.into()) as f32;
        let r = rects(&list, CANDLE_UP_RGBA);
        assert_eq!(r.len(), 3);
        let [bar, open, close] = [r[0], r[1], r[2]];
        let cx = bar[0] + 0.5;
        assert!(close_to(bar[2], 1.0));
        // half the widest body, 40 px
        assert!(close_to(open[2], 20.0) && close_to(open[3], 1.0));
        assert!(close_to(open[0] + open[2], cx) && close_to(close[0], cx));
        assert!(close_to(open[1] + 0.5, y(2.0)) && close_to(close[1] + 0.5, y(4.0)));
    }

    #[test]
    fn flat_candle_body_is_one_px() {
        let d = data(&[(3.0, 5.0, 1.0, 3.0)]);
        let (m, list) = run(&ChartConfig::default(), &[candles(&[0.0], &d)]);
        let body = rects(&list, CANDLE_UP_RGBA)[1];
        assert!(close_to(body[3], 1.0));
        assert!(close_to(body[1] + 0.5, m.axes[0].y.map(3.0) as f32));
    }

    #[test]
    fn gap_row_draws_nothing_and_leaves_the_y_range() {
        let d = data(&[
            (2.0, 5.0, 1.0, 4.0),
            (900.0, 1000.0, -1000.0, f32::NAN),
            (2.0, 5.0, 1.0, 4.0),
        ]);
        let (m, list) = run(&ChartConfig::default(), &[candles(&X, &d)]);
        assert_eq!(rects(&list, CANDLE_UP_RGBA).len(), 4);
        assert_eq!(m.candles.len(), 2);
        assert!(m.axes[0].y.d1 < 10.0 && m.axes[0].y.d0 > -10.0);
        assert_ne!(list.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn spacing_is_the_median_of_the_first_rows() {
        let x = [0.0, 0.1, 1.1, 2.1, 3.1];
        let d = data(&[(1.0, 2.0, 0.0, 1.0); 5]);
        assert!((spacing(&candles(&x, &d), false) - 1.0).abs() < 1e-9);
        assert_eq!(spacing(&candles(&x, &d), true), 1.0);
    }

    #[test]
    fn one_row_has_spacing_one() {
        let d = data(&[(1.0, 2.0, 0.0, 1.0)]);
        assert_eq!(spacing(&candles(&[7.0], &d), false), 1.0);
        let same = data(&[(1.0, 2.0, 0.0, 1.0); 3]);
        assert_eq!(spacing(&candles(&[7.0; 3], &same), false), 1.0);
    }

    #[test]
    fn width_is_capped_at_40() {
        let d = data(&[(2.0, 5.0, 1.0, 4.0)]);
        let (_, list) = run(&ChartConfig::default(), &[candles(&[0.0], &d)]);
        assert!(close_to(rects(&list, CANDLE_UP_RGBA)[1][2], 40.0));
    }

    fn many(n: usize) -> (Vec<f64>, CandleData) {
        let rows: Vec<(f32, f32, f32, f32)> = (0..n)
            .map(|i| {
                let v = (i % 7) as f32;
                (v, v + 2.0, v - 2.0, v + 1.0)
            })
            .collect();
        ((0..n).map(|i| i as f64).collect(), data(&rows))
    }

    #[test]
    fn end_candles_are_inside_the_plot() {
        for n in [3, 100, 100_000] {
            let (x, d) = many(n);
            let padded = (-0.5, n as f64 - 0.5);
            for x_domain in [None, Some(padded)] {
                let cfg = ChartConfig {
                    x_domain,
                    ..Default::default()
                };
                let (m, list) = run(&cfg, &[candles(&x, &d)]);
                let r = all(&list);
                assert!(r.iter().all(|&r| inside(&m, r)), "n {n}");
                // nothing was cut: the first and last bodies are whole
                let first = m.candles.first().unwrap().cx;
                let last = m.candles.last().unwrap().cx;
                assert!(first - m.plot.x >= 1.49, "n {n}");
                assert!(m.plot.x + m.plot.w - last >= 1.49, "n {n}");
            }
        }
    }

    #[test]
    fn dense_rows_merge_per_cell() {
        let (x, d) = many(100_000);
        let (m, _) = run(&ChartConfig::default(), &[candles(&x, &d)]);
        assert!(m.candles.len() <= (m.plot.w / CANDLE_CELL_PX) as usize + 3);
        assert_eq!(m.candles.iter().map(|c| c.rows).sum::<u32>(), 100_000);
        let c = m.candles[1];
        let rows = c.first as usize..(c.first + c.rows) as usize;
        assert_eq!(c.open, d.open()[rows.start]);
        assert_eq!(c.close, d.close()[rows.end - 1]);
        assert_eq!(c.high, 8.0);
        assert_eq!(c.low, -2.0);
        // few rows, but under 4 px apart on screen
        let few = data(&[(2.0, 5.0, 1.0, 4.0); 3]);
        let cfg = ChartConfig {
            x_domain: Some((-500.0, 500.0)),
            ..Default::default()
        };
        let (m, _) = run(&cfg, &[candles(&X, &few)]);
        assert_eq!(m.candles.len(), 1);
        assert_eq!(m.candles[0].rows, 3);
    }

    #[test]
    fn merged_end_candles_do_not_overlap_their_neighbour() {
        for n in [997, 5_000, 99_991] {
            let (_, d) = many(n);
            let x: Vec<f64> = (0..n).map(|i| 1.69e12 + i as f64 * 86_400_000.0).collect();
            for width in [640.0, 800.0, 803.0] {
                let cfg = ChartConfig {
                    width,
                    ..Default::default()
                };
                let (m, _) = run(&cfg, &[candles(&x, &d)]);
                if m.candles.iter().all(|c| c.rows == 1) {
                    continue;
                }
                for w in m.candles.windows(2) {
                    let gap = w[1].cx - w[0].cx;
                    assert!(gap > CANDLE_CELL_PX - 0.01, "n {n} w {width}: {gap}");
                }
                assert_eq!(m.candles.iter().map(|c| c.rows).sum::<u32>(), n as u32);
            }
        }
    }

    #[test]
    fn rows_far_outside_the_window_leave_the_y_range() {
        // 300 daily rows set a wide spacing, then minute rows: flat around the window, high away
        let x: Vec<f64> = (0..300)
            .map(|i| f64::from(i) * 1440.0)
            .chain((0..3000).map(|i| 432_000.0 + f64::from(i)))
            .collect();
        let rows: Vec<(f32, f32, f32, f32)> = x
            .iter()
            .map(|&v| {
                let p = if (433_480.0..433_620.0).contains(&v) {
                    100.0
                } else {
                    700.0
                };
                (p, p + 1.0, p - 1.0, p)
            })
            .collect();
        let d = data(&rows);
        let cfg = ChartConfig {
            x_domain: Some((433_500.0, 433_600.0)),
            ..Default::default()
        };
        let (m, list) = run(&cfg, &[candles(&x, &d)]);
        let y = m.axes[0].y;
        assert!(y.d0 > 90.0 && y.d1 < 110.0, "{} {}", y.d0, y.d1);
        assert!(!all(&list).is_empty());
    }

    #[test]
    fn a_small_pan_keeps_merged_values() {
        let (x, d) = many(100_000);
        let at = |from: f64| {
            let cfg = ChartConfig {
                x_domain: Some((from, from + 50_000.0)),
                ..Default::default()
            };
            run(&cfg, &[candles(&x, &d)]).0.candles
        };
        let (a, b) = (at(10_000.0), at(10_200.0));
        let kept = a
            .iter()
            .filter(|c| b.iter().any(|o| (o.first, o.rows) == (c.first, c.rows)))
            .count();
        assert!(kept > a.len() - 6, "{kept} of {}", a.len());
    }

    #[test]
    fn a_fixed_range_clips_to_the_plot() {
        let (x, d) = many(100);
        let cfg = ChartConfig {
            x_domain: Some((10.3, 20.7)),
            y_domain: Some((0.0, 4.0)),
            ..Default::default()
        };
        let (m, list) = run(&cfg, &[candles(&x, &d)]);
        let r = all(&list);
        assert!(!r.is_empty() && r.iter().all(|&r| inside(&m, r)));
    }

    #[test]
    fn default_colour_reaches_the_legend() {
        let d = three();
        let cfg = ChartConfig {
            legend: Some(crate::layout::Legend::default()),
            ..Default::default()
        };
        let (m, _) = run(&cfg, &[candles(&X, &d)]);
        assert_eq!(m.items[0].rgba, CANDLE_UP_RGBA);
        let mut s = candles(&X, &d);
        s.rgba = Some(0x112233FF);
        assert_eq!(run(&cfg, &[s]).0.items[0].rgba, 0x112233FF);
    }

    #[test]
    fn works_on_a_category_axis() {
        let d = three();
        let (m, list) = try_run(
            &ChartConfig::default(),
            &[candles(&X, &d)],
            &["mon", "tue", "wed"],
        )
        .unwrap();
        assert_eq!(m.candles.len(), 3);
        assert!(all(&list).iter().all(|&r| inside(&m, r)));
    }

    #[test]
    fn mixes_with_lines_only() {
        let d = three();
        let cfg = ChartConfig::default();
        let line = other(SeriesKind::Line, &X, &[1.0, 2.0, 3.0]);
        let (_, list) = run(&cfg, &[line, candles(&X, &d)]);
        // the line lies on top: its polyline comes after the candles
        let at = |want: fn(&Op) -> bool| list.ops.iter().position(want).unwrap();
        assert!(
            at(|op| matches!(op, Op::RectBatch { .. }))
                < at(|op| matches!(op, Op::Polyline { rgba, .. } if *rgba == PALETTE[0]))
        );
        for kind in [SeriesKind::Bar, SeriesKind::Area, SeriesKind::Scatter] {
            let mut s = other(kind, &X, &[1.0, 2.0, 3.0]);
            for visible in [true, false] {
                s.visible = visible;
                let r = try_run(&cfg, &[s, candles(&X, &d)], &[]);
                assert_eq!(r.err(), Some(ConfigError::CandlestickMix), "{kind:?}");
            }
        }
        let mut none = candles(&X, &d);
        none.candles = None;
        assert_eq!(
            try_run(&cfg, &[none], &[]).err(),
            Some(ConfigError::LengthMismatch)
        );
        let mut short = candles(&X, &d);
        short.y = &d.close()[..2];
        short.x = Xs::Slice(&X[..2]);
        assert_eq!(
            try_run(&cfg, &[short], &[]).err(),
            Some(ConfigError::LengthMismatch)
        );
        let unsorted = [1.0, 0.0, 2.0];
        for labels in [&[][..], &["a", "b", "c"][..]] {
            let r = try_run(&cfg, &[candles(&unsorted, &d)], labels);
            assert_eq!(r.err(), Some(ConfigError::UnsortedX));
        }
        let r = build_lines(
            &cfg,
            &[candles(&X, &d)],
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut Builder::new(),
        );
        assert_eq!(r.err(), Some(ConfigError::BarSeriesUnsupported));
    }
}
