//! Heatmaps: a grid of values as coloured rectangles in one batch, with a colour key under the
//! chart. Cells under 1 CSS px, or more than a batch holds, are merged into blocks.

use super::labels::{draw_x, time_labels};
use super::legend::fit_label;
use super::{ChartConfig, GRID_STROKE, LABEL_GAP, PAD, Rect, plot_box, tick_step, y_label_rows};
use crate::dl::Builder;
use crate::dl::ops::{FLAG_EMPTY_VIEWPORT, FLAG_HAD_GAPS, HAlign, VAlign};
use crate::error::ConfigError;
use crate::limits::MAX_BARS;
use crate::math;
use crate::scale::{Linear, snap_hairline};
use crate::text::{TextMeasurer, safe_width};
use crate::ticks::{decade_exponent, format_fixed, format_tick, nice_ticks, tick_decimals};

/// The width and height of one swatch of the colour key.
const SWATCH_W: f64 = 24.0;
const SWATCH_H: f64 = 10.0;
/// Between a key label and the swatches.
const KEY_GAP: f64 = 6.0;
const SWATCHES: usize = 5;

/// A grid of values, row by row. Non-finite values are NaN and are not drawn.
pub struct HeatData {
    values: Vec<f32>,
    columns: usize,
    /// The least and greatest finite value.
    range: Option<(f32, f32)>,
    has_gaps: bool,
}

impl HeatData {
    pub fn new(mut values: Vec<f32>, columns: usize) -> Result<HeatData, ConfigError> {
        if columns == 0 || !values.len().is_multiple_of(columns) {
            return Err(ConfigError::LengthMismatch);
        }
        let (mut range, mut has_gaps) = (None, false);
        for v in &mut values {
            if v.is_finite() {
                let (lo, hi) = range.unwrap_or((*v, *v));
                range = Some((lo.min(*v), hi.max(*v)));
            } else {
                (*v, has_gaps) = (f32::NAN, true);
            }
        }
        Ok(HeatData {
            values,
            columns,
            range,
            has_gaps,
        })
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.values.len().checked_div(self.columns).unwrap_or(0)
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }
}

/// What a heatmap series has besides its values.
#[derive(Clone, Copy)]
pub struct Heat<'a> {
    pub data: &'a HeatData,
    /// The centre of the first column and the step to the next. Named columns sit at 0, 1, 2...
    pub x0: f64,
    pub dx: f64,
    /// Empty for numbered rows.
    pub row_names: &'a [&'a str],
    pub y0: f64,
    pub dy: f64,
    pub scale: ColorScale,
}

/// The default ends of a sequential scale.
pub const SEQUENTIAL_RGBA: [u32; 2] = [0xEFF3FFFF, 0x08519CFF];
/// The low end, the centre and the high end of a diverging scale.
pub const DIVERGING_RGBA: [u32; 3] = [0x2166ACFF, 0xF7F7F7FF, 0xB2182BFF];

/// How a value becomes a colour.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColorScale {
    pub diverging: bool,
    /// `None` takes the data's.
    pub min: Option<f32>,
    pub max: Option<f32>,
    /// The value drawn neutral on a diverging scale.
    pub center: f32,
}

impl ColorScale {
    /// The colour of the high end, which stands for the series.
    pub(crate) fn top(&self) -> u32 {
        if self.diverging {
            DIVERGING_RGBA[2]
        } else {
            SEQUENTIAL_RGBA[1]
        }
    }

    /// The colour of `v` between `lo` and `hi`, 0xRRGGBBAA.
    pub fn colour(&self, v: f32, lo: f32, hi: f32) -> u32 {
        if self.diverging {
            let [low, neutral, high] = DIVERGING_RGBA;
            // `clamp` panics on a range that is not one
            if hi <= lo || lo.is_nan() || hi.is_nan() {
                return neutral;
            }
            let v = f64::from(v.clamp(lo, hi));
            let (c, lo, hi) = (f64::from(self.center), f64::from(lo), f64::from(hi));
            // each side of the centre is scaled on its own; a side without width stays neutral
            if v < c && c > lo {
                mix(low, neutral, (v - lo) / (c - lo))
            } else if v > c && hi > c {
                mix(neutral, high, (v - c) / (hi - c))
            } else {
                neutral
            }
        } else {
            let [low, high] = SEQUENTIAL_RGBA;
            let t = if hi > lo {
                (f64::from(v) - f64::from(lo)) / (f64::from(hi) - f64::from(lo))
            } else {
                0.5
            };
            mix(low, high, t)
        }
    }
}

/// Where a heatmap's cells ended up.
#[derive(Clone, Debug)]
pub struct HeatLayout {
    pub plot: Rect,
    /// Column positions to pixels, half a step past the outer centres.
    pub x: Linear,
    pub columns: u32,
    pub rows: u32,
    /// Row 0 is at the top (named rows).
    pub rows_down: bool,
    /// Cells merged into one block; 1 when nothing is merged.
    pub block_cols: u32,
    pub block_rows: u32,
    /// The size of one cell in CSS px.
    pub cell_w: f32,
    pub cell_h: f32,
}

/// `a` to `b` at `t` (clamped to 0..1), each channel on its own.
fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let (a, b) = (
            f64::from((a >> shift) & 0xFF),
            f64::from((b >> shift) & 0xFF),
        );
        // never below 0, so adding a half and cutting is rounding, without the call
        ((a + (b - a) * t + 0.5) as u32) << shift
    };
    channel(24) | channel(16) | channel(8) | channel(0)
}

fn empty_layout(b: &mut Builder) -> HeatLayout {
    b.set_flag(FLAG_EMPTY_VIEWPORT);
    let zero = Linear {
        d0: 0.0,
        d1: 1.0,
        r0: 0.0,
        r1: 0.0,
    };
    HeatLayout {
        plot: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        x: zero,
        columns: 0,
        rows: 0,
        rows_down: false,
        block_cols: 1,
        block_rows: 1,
        cell_w: 0.0,
        cell_h: 0.0,
    }
}

/// The colour key: its five colours, the two end labels and, for a diverging scale whose centre is
/// in the range, the centre's label.
struct Key {
    colours: [u32; SWATCHES],
    low: (String, f64),
    high: (String, f64),
    centre: Option<String>,
}

impl Key {
    fn new(cfg: &ChartConfig, scale: &ColorScale, lo: f32, hi: f32, m: &dyn TextMeasurer) -> Key {
        let step = (f64::from(hi) - f64::from(lo)) / (SWATCHES - 1) as f64;
        let step = if step > 0.0 { step } else { 1.0 };
        // the step's decimals, and up to 3 more when an end or the centre would be rounded away
        let unit = math::pow10(decade_exponent(step));
        let text = |v: f32| format_fixed(v.into(), tick_decimals(v.into(), unit));
        let end = |v: f32| {
            let s = text(v);
            let w = f64::from(safe_width(m, &s, cfg.font_size));
            (s, w)
        };
        let c = scale.center;
        let centred = scale.diverging && (lo..=hi).contains(&c);
        let values: [f32; SWATCHES] = if centred {
            [lo, lo / 2.0 + c / 2.0, c, c / 2.0 + hi / 2.0, hi]
        } else {
            std::array::from_fn(|i| {
                let t = i as f64 / (SWATCHES - 1) as f64;
                (f64::from(lo) * (1.0 - t) + f64::from(hi) * t) as f32
            })
        };
        Key {
            colours: values.map(|v| scale.colour(v, lo, hi)),
            low: end(lo),
            high: end(hi),
            centre: centred.then(|| text(c)),
        }
    }

    fn width(&self) -> f64 {
        SWATCH_W * SWATCHES as f64 + 2.0 * KEY_GAP + self.low.1 + self.high.1
    }

    /// The row of swatches, then the centre label's own line.
    fn height(&self, font: f64) -> f64 {
        let row = (font * 9.0 / 5.0).ceil().max(SWATCH_H);
        row + self.centre.as_ref().map_or(0.0, |_| font * 1.2)
    }

    /// Draws the key with its top at `top`, the swatches centred on `middle` as far as the labels
    /// stay inside the viewport.
    fn draw(&self, cfg: &ChartConfig, middle: f64, top: f64, b: &mut Builder) {
        let font = cfg.font_size;
        let row = (f64::from(font) * 9.0 / 5.0).ceil().max(SWATCH_H);
        let all = SWATCH_W * SWATCHES as f64;
        let least = self.low.1 + KEY_GAP;
        let most = (f64::from(cfg.width) - self.high.1 - KEY_GAP - all).max(least);
        let left = (middle - all / 2.0).clamp(least, most);
        for (i, &rgba) in self.colours.iter().enumerate() {
            b.fill_rect(
                (left + SWATCH_W * i as f64) as f32,
                (top + (row - SWATCH_H) / 2.0) as f32,
                SWATCH_W as f32,
                SWATCH_H as f32,
                0.0,
                rgba,
            );
        }
        let mut text = |x: f64, y: f64, h: HAlign, v: VAlign, s: &str| {
            b.text(x as f32, y as f32, font, cfg.text_rgba, 0, h, v, s);
        };
        let y = top + row / 2.0;
        text(
            left - KEY_GAP,
            y,
            HAlign::Right,
            VAlign::Middle,
            &self.low.0,
        );
        text(
            left + all + KEY_GAP,
            y,
            HAlign::Left,
            VAlign::Middle,
            &self.high.0,
        );
        if let Some(c) = &self.centre {
            text(left + all / 2.0, top + row, HAlign::Center, VAlign::Top, c);
        }
    }
}

/// How many cells one block takes on each axis. Cells are merged only when there are more than
/// `MAX_BARS` or one is under 1 CSS px: the block side is then the smallest whole px at which all
/// blocks fit the limit.
fn block(w: f64, h: f64, columns: usize, rows: usize) -> (usize, usize) {
    let (cw, ch) = (w / columns as f64, h / rows as f64);
    if columns.saturating_mul(rows) <= MAX_BARS && cw >= 1.0 && ch >= 1.0 {
        return (1, 1);
    }
    let mut s = 1.0;
    // ends: at the latest when one block covers the plot
    while (w / s).ceil() * (h / s).ceil() > MAX_BARS as f64 {
        s += 1.0;
    }
    let cells = |cell: f64, n: usize| ((s / cell).ceil() as usize).clamp(1, n);
    (cells(cw, columns), cells(ch, rows))
}

/// Records a heatmap into `b`, which the caller has reset. The config and the grid's lengths,
/// names and positions are already checked (`chart::validate`). `columns` are the column names,
/// empty for numbered ones.
pub(crate) fn draw(
    cfg: &ChartConfig,
    heat: &Heat,
    columns: &[&str],
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
) -> HeatLayout {
    let data = heat.data;
    let (ncols, nrows) = (data.columns(), data.rows());
    if cfg.width == 0.0 || cfg.height == 0.0 || nrows == 0 {
        return empty_layout(b);
    }
    let font = cfg.font_size;
    let (pad, gap) = (f64::from(PAD), f64::from(LABEL_GAP));
    let (vw, vh) = (f64::from(cfg.width), f64::from(cfg.height));
    let span = data.range.map(|(dlo, dhi)| {
        let lo = heat.scale.min.unwrap_or(dlo);
        (lo, heat.scale.max.unwrap_or(dhi).max(lo))
    });
    let key = cfg
        .legend
        .and(span)
        .map(|(lo, hi)| Key::new(cfg, &heat.scale, lo, hi, measurer));

    // row labels: names (cut at a third of the width), or value ticks
    let rows_down = !heat.row_names.is_empty();
    let (y0, y1) = (
        heat.y0 - heat.dy / 2.0,
        heat.y0 - heat.dy / 2.0 + heat.dy * nrows as f64,
    );
    let y_labels: Vec<(f64, String)> = if rows_down {
        let max = vw / 3.0;
        heat.row_names
            .iter()
            .enumerate()
            .map(|(i, s)| (i as f64, fit_label(s, "", max, font, measurer)))
            .collect()
    } else {
        let ticks = nice_ticks(y0, y1, cfg.y_ticks);
        let step = tick_step(&ticks, y0, y1);
        ticks.iter().map(|&v| (v, format_tick(v, step))).collect()
    };
    let widest = y_labels
        .iter()
        .map(|(_, s)| f64::from(safe_width(measurer, s, font)))
        .fold(0.0, f64::max);
    let left = widest + pad + gap;

    // the key takes the bottom; it is left out when it does not fit beside a plot at least as tall
    let fit = |reserved: f64| {
        let shorter = ChartConfig {
            height: (vh - reserved).max(0.0) as f32,
            y_axes: Vec::new(),
            x_time: None,
            ..*cfg
        };
        plot_box(&shorter, left, pad, pad)
    };
    let with_key = key.as_ref().and_then(|k| {
        let tall = k.height(font.into());
        let boxed = fit(tall + gap).filter(|p| k.width() <= vw && p.3 >= tall)?;
        Some((k, boxed))
    });
    let (key, boxed) = match with_key {
        Some((k, boxed)) => (Some(k), Some(boxed)),
        None => (None, fit(0.0)),
    };
    let Some((l, t, w, h)) = boxed else {
        return empty_layout(b);
    };
    let (r, bt) = (l + w, t + h);
    let named = !columns.is_empty();
    let (x0, dx) = if named {
        (0.0, 1.0)
    } else {
        (heat.x0, heat.dx)
    };
    let x = Linear {
        d0: x0 - dx / 2.0,
        d1: x0 - dx / 2.0 + dx * ncols as f64,
        r0: l,
        r1: r,
    };

    let (cw, ch) = (w / ncols as f64, h / nrows as f64);
    let (bc, br) = block(w, h, ncols, nrows);
    let dpr = f64::from(cfg.dpr);
    let snap = |v: f64| (v * dpr).round() / dpr;
    let col_edge = |c: usize| snap(l + cw * c.min(ncols) as f64) as f32;
    // the top and bottom of rows `from..to`
    let row_edges = |from: usize, to: usize| {
        let at = |i: usize| ch * i.min(nrows) as f64;
        if rows_down {
            (snap(t + at(from)) as f32, snap(t + at(to)) as f32)
        } else {
            (snap(bt - at(to)) as f32, snap(bt - at(from)) as f32)
        }
    };
    let across = ncols.div_ceil(bc);
    let most = across.saturating_mul(nrows.div_ceil(br));
    let mut rects: Vec<[f32; 4]> = Vec::with_capacity(most);
    let mut colours: Vec<u32> = Vec::with_capacity(most);
    // the same columns for every row of blocks, so their edges are worked out once
    let edges: Vec<f32> = (0..=across)
        .map(|i| col_edge(i.saturating_mul(bc)))
        .collect();
    // sums of one row of blocks
    let mut sums = vec![(0.0f64, 0u32); across];
    let (lo, hi) = span.unwrap_or_default();
    for (band, rows) in data.values().chunks(ncols.saturating_mul(br)).enumerate() {
        sums.fill((0.0, 0));
        for row in rows.chunks(ncols) {
            for (sum, cells) in sums.iter_mut().zip(row.chunks(bc)) {
                for v in cells.iter().filter(|v| v.is_finite()) {
                    sum.0 += f64::from(*v);
                    sum.1 += 1;
                }
            }
        }
        let first = band * br;
        let (top, bottom) = row_edges(first, first + br);
        for (i, &(sum, n)) in sums.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let (Some(&from), Some(&to)) = (edges.get(i), edges.get(i + 1)) else {
                continue;
            };
            rects.push([from, top, to - from, bottom - top]);
            colours.push(heat.scale.colour((sum / f64::from(n)) as f32, lo, hi));
        }
    }
    if data.has_gaps {
        b.set_flag(FLAG_HAD_GAPS);
    }
    b.rect_batch_colored(0.0, &rects, &colours);

    let line = |v: f64| snap_hairline(v as f32, GRID_STROKE, cfg.dpr);
    let (ax, ay) = (line(l), line(bt));
    b.line(ax, t as f32, ax, bt as f32, GRID_STROKE, cfg.axis_rgba, 0);
    b.line(l as f32, ay, r as f32, ay, GRID_STROKE, cfg.axis_rgba, 0);

    // row labels, thinned from the bottom up
    let rows_y = Linear {
        d0: y0,
        d1: y1,
        r0: bt,
        r1: t,
    };
    let at: Vec<f64> = y_labels
        .iter()
        .map(|&(v, _)| {
            if rows_down {
                t + ch * (v + 0.5)
            } else {
                rows_y.map(v)
            }
        })
        .collect();
    for (i, py) in y_label_rows(&at, font.into(), vh) {
        let Some((_, s)) = y_labels.get(i) else {
            continue;
        };
        b.text(
            (l - gap) as f32,
            py as f32,
            font,
            cfg.text_rgba,
            0,
            HAlign::Right,
            VAlign::Middle,
            s,
        );
    }

    let x_labels: Vec<(f64, String)> = if named {
        columns
            .iter()
            .enumerate()
            .map(|(i, s)| (i as f64, (*s).to_owned()))
            .collect()
    } else if let Some(time) = &cfg.x_time {
        time_labels(time, x.d0, x.d1, cfg.x_ticks)
    } else {
        let ticks = nice_ticks(x.d0, x.d1, cfg.x_ticks);
        let step = tick_step(&ticks, x.d0, x.d1);
        ticks.iter().map(|&v| (v, format_tick(v, step))).collect()
    };
    let x_labels: Vec<(&str, f64)> = x_labels
        .iter()
        .map(|(v, s)| (s.as_str(), x.map(*v)))
        .collect();
    draw_x(cfg, &x_labels, (bt + gap) as f32, measurer, b);

    if let Some(key) = key {
        // below the x labels
        let top = vh - key.height(font.into()) - gap;
        key.draw(cfg, l + w / 2.0, top.max(0.0), b);
    }

    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    HeatLayout {
        plot: Rect {
            x: l as f32,
            y: t as f32,
            w: w as f32,
            h: h as f32,
        },
        x,
        columns: count(ncols),
        rows: count(nrows),
        rows_down,
        block_cols: count(bc),
        block_rows: count(br),
        cell_w: cw as f32,
        cell_h: ch as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::ops::{FLAG_EMPTY_VIEWPORT, FLAG_HAD_GAPS};
    use crate::dl::{Decoded, Op, decode};
    use crate::layout::chart::{Laid, build};
    use crate::layout::line::LineScratch;
    use crate::layout::{Legend, Series, SeriesKind, TimeAxis};
    use crate::limits::{MAX_BARS, MAX_LABELS};
    use crate::text::FixedWidth;
    use crate::xs::Xs;

    fn cfg() -> ChartConfig {
        ChartConfig {
            legend: Some(Legend::default()),
            ..ChartConfig::default()
        }
    }

    fn scale() -> ColorScale {
        ColorScale::default()
    }

    fn heat(data: &HeatData) -> Heat<'_> {
        Heat {
            data,
            x0: 0.0,
            dx: 1.0,
            row_names: &[],
            y0: 0.0,
            dy: 1.0,
            scale: scale(),
        }
    }

    fn series<'a>(h: Heat<'a>) -> Series<'a> {
        Series {
            x: Xs::Slice(&[]),
            y: h.data.values(),
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Heatmap,
            axis: 0,
            candles: None,
            heat: Some(h),
            pie: None,
        }
    }

    fn lay(
        cfg: &ChartConfig,
        series: &[Series],
        labels: &[&str],
    ) -> Result<(HeatLayout, Decoded), ConfigError> {
        let (mut b, mut legend) = (Builder::new(), Builder::new());
        let mut s = LineScratch::default();
        let m = FixedWidth::default();
        let laid = build(cfg, series, labels, false, &m, &mut s, &mut b, &mut legend)?;
        let Laid::Heatmap(l) = laid else {
            panic!("not a heatmap")
        };
        Ok((l, decode(b.finish().bytes).expect("decodes")))
    }

    fn one(cfg: &ChartConfig, h: Heat, labels: &[&str]) -> (HeatLayout, Decoded) {
        lay(cfg, &[series(h)], labels).unwrap()
    }

    /// The cells: the first RectBatch of the list.
    fn cells(d: &Decoded) -> (Vec<[f32; 4]>, Vec<u32>) {
        d.ops
            .iter()
            .find_map(|o| match o {
                Op::RectBatch { rects, rgba, .. } => Some((rects.clone(), rgba.clone())),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn texts(d: &Decoded) -> Vec<String> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    /// The colours of the key's five swatches.
    fn swatches(d: &Decoded) -> Vec<u32> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::FillRect { rgba, .. } => Some(*rgba),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn new_rejects_bad_columns() {
        for (n, columns) in [(4, 0), (5, 2)] {
            let got = HeatData::new(vec![0.0; n], columns);
            assert!(matches!(got, Err(ConfigError::LengthMismatch)));
        }
        let d = HeatData::new(vec![0.0; 6], 3).unwrap();
        assert_eq!((d.columns(), d.rows()), (3, 2));
    }

    #[test]
    fn non_finite_cells_are_not_drawn() {
        let data = HeatData::new(vec![1.0, f32::NAN, f32::INFINITY, 4.0], 2).unwrap();
        let (_, d) = one(&cfg(), heat(&data), &[]);
        assert_eq!(cells(&d).0.len(), 2);
        assert!(d.header.flags & FLAG_HAD_GAPS != 0);
    }

    #[test]
    fn one_rect_per_cell_in_row_order() {
        let data = HeatData::new((0..6).map(|i| i as f32).collect(), 3).unwrap();
        let (l, d) = one(&cfg(), heat(&data), &[]);
        let (r, rgba) = cells(&d);
        assert_eq!((r.len(), rgba.len()), (6, 6));
        assert!((r[0][0] - l.plot.x).abs() <= 1.0);
        assert!((r[2][0] + r[2][2] - (l.plot.x + l.plot.w)).abs() <= 1.0);
        assert!(r[0][0] < r[1][0] && r[1][0] < r[2][0]);
        assert!(r[3][1] < r[0][1], "numbered row 0 is at the bottom");
        let names = ["a", "b"];
        let named = Heat {
            row_names: &names,
            ..heat(&data)
        };
        let (_, d) = one(&cfg(), named, &["x", "y", "z"]);
        let r = cells(&d).0;
        assert!(r[0][1] < r[3][1], "named row 0 is on top");
    }

    #[test]
    fn edges_are_device_pixels() {
        let data = HeatData::new(vec![1.0; 7 * 9], 7).unwrap();
        let two = ChartConfig { dpr: 2.0, ..cfg() };
        let (_, d) = one(&two, heat(&data), &[]);
        let r = cells(&d).0;
        let half = |v: f32| (v * 2.0 - (v * 2.0).round()).abs() < 1e-3;
        assert!(
            r.iter()
                .all(|r| [r[0], r[1], r[0] + r[2], r[1] + r[3]].into_iter().all(half))
        );
        assert!(
            r.windows(2)
                .filter(|w| w[0][1] == w[1][1])
                .all(|w| (w[0][0] + w[0][2] - w[1][0]).abs() < 1e-3)
        );
    }

    #[test]
    fn colours() {
        let s = scale();
        assert_eq!(s.colour(0.0, 0.0, 10.0), 0xEFF3FFFF);
        assert_eq!(s.colour(10.0, 0.0, 10.0), 0x08519CFF);
        assert_eq!(s.colour(5.0, 0.0, 10.0), 0x7CA2CEFF);
        assert_eq!(s.colour(-5.0, 0.0, 10.0), 0xEFF3FFFF);
        assert_eq!(s.colour(50.0, 0.0, 10.0), 0x08519CFF);
        assert_eq!(s.colour(7.0, 7.0, 7.0), 0x7CA2CEFF);
        let d = ColorScale {
            diverging: true,
            ..scale()
        };
        assert_eq!(d.colour(-10.0, -10.0, 30.0), 0x2166ACFF);
        assert_eq!(d.colour(0.0, -10.0, 30.0), 0xF7F7F7FF);
        assert_eq!(d.colour(30.0, -10.0, 30.0), 0xB2182BFF);
        // each side is scaled on its own
        assert_eq!(d.colour(-5.0, -10.0, 30.0), d.colour(-5.0, -10.0, 999.0));
        assert_eq!(d.colour(7.0, 7.0, 7.0), 0xF7F7F7FF);
        // a centre outside the range leaves one side
        assert_eq!(d.colour(20.0, 10.0, 20.0), 0xB2182BFF);
        assert_ne!(d.colour(10.0, 10.0, 20.0), 0xF7F7F7FF);
        // a fixed min above the data max: one colour
        let data = HeatData::new(vec![1.0, 2.0, 3.0, 4.0], 2).unwrap();
        let high = Heat {
            scale: ColorScale {
                min: Some(9.0),
                ..scale()
            },
            ..heat(&data)
        };
        let (_, list) = one(&cfg(), high, &[]);
        assert!(cells(&list).1.iter().all(|&c| c == 0x7CA2CEFF));
    }

    #[test]
    fn grid_within_limit_is_not_merged() {
        let data = HeatData::new(vec![1.0; 700 * 700], 700).unwrap();
        let big = ChartConfig {
            width: 1920.0,
            height: 1080.0,
            ..cfg()
        };
        let (l, d) = one(&big, heat(&data), &[]);
        assert_eq!((l.block_cols, l.block_rows), (1, 1));
        assert_eq!(cells(&d).0.len(), 490_000);
    }

    #[test]
    fn merged_blocks_show_the_mean() {
        // column c holds c, so a block of k columns has the mean of its columns
        let data =
            HeatData::new((0..4000 * 2000).map(|i| (i % 4000) as f32).collect(), 4000).unwrap();
        let big = ChartConfig {
            width: 1920.0,
            height: 1080.0,
            ..cfg()
        };
        let (l, d) = one(&big, heat(&data), &[]);
        let (r, rgba) = cells(&d);
        assert!(r.len() <= MAX_BARS && l.block_cols > 1);
        let mean = (l.block_cols - 1) as f32 / 2.0;
        assert_eq!(rgba[0], scale().colour(mean, 0.0, 3999.0));
        let (right, top) = (l.plot.x + l.plot.w, l.plot.y);
        assert!(
            r.iter()
                .all(|r| r[0] + r[2] <= right + 1.0 && r[1] >= top - 1.0)
        );
        // a block with no finite value is left out
        let mut v = vec![1.0; 2000 * 2000];
        for row in v.chunks_mut(2000).take(10) {
            row[..10].fill(f32::NAN);
        }
        let holes = HeatData::new(v, 2000).unwrap();
        let (l, d) = one(&big, heat(&holes), &[]);
        let all = (2000u32.div_ceil(l.block_cols) * 2000u32.div_ceil(l.block_rows)) as usize;
        let gone = (10 / l.block_cols * (10 / l.block_rows)) as usize;
        assert!(gone > 0);
        assert_eq!(cells(&d).0.len(), all - gone);
    }

    #[test]
    fn key_labels_do_not_round_the_values_away() {
        let labels = |values: Vec<f32>, scale: ColorScale| {
            let key = Key::new(
                &ChartConfig::default(),
                &scale,
                values[0],
                values[1],
                &FixedWidth::default(),
            );
            (key.low.0, key.high.0, key.centre)
        };
        let plain = ColorScale::default();
        let both = |a: &str, b: &str| (a.to_string(), b.to_string(), None);
        assert_eq!(labels(vec![0.4, 0.4], plain), both("0.4", "0.4"));
        assert_eq!(labels(vec![0.98, 0.98], plain), both("0.98", "0.98"));
        assert_eq!(labels(vec![0.6, 99.6], plain), both("0.6", "99.6"));
        assert_eq!(labels(vec![0.0, 11.0], plain), both("0", "11"));
        let split = ColorScale {
            diverging: true,
            center: 0.5,
            ..plain
        };
        assert_eq!(labels(vec![-10.0, 10.0], split).2.as_deref(), Some("0.5"));
    }

    #[test]
    fn colour_never_panics_on_a_range_that_is_not_one() {
        let s = ColorScale {
            diverging: true,
            ..Default::default()
        };
        for (lo, hi) in [(f32::NAN, 1.0), (0.0, f32::NAN), (2.0, 1.0)] {
            assert_eq!(s.colour(0.5, lo, hi), DIVERGING_RGBA[1]);
        }
    }

    #[test]
    fn key_has_five_swatches_and_end_labels() {
        let data = HeatData::new(vec![0.0, 25.0, 50.0, 100.0], 2).unwrap();
        let (_, d) = one(&cfg(), heat(&data), &[]);
        let want: Vec<u32> = [0.0, 25.0, 50.0, 75.0, 100.0]
            .map(|v| scale().colour(v, 0.0, 100.0))
            .to_vec();
        assert_eq!(swatches(&d), want);
        let t = texts(&d);
        assert!(t.contains(&"0".to_string()) && t.contains(&"100".to_string()));

        // diverging: the centre is in the middle and labelled
        let data = HeatData::new(vec![-10.0, 0.0, 10.0, 90.0], 2).unwrap();
        let s = ColorScale {
            diverging: true,
            center: 7.0,
            ..scale()
        };
        let div = Heat {
            scale: s,
            ..heat(&data)
        };
        let (_, d) = one(&cfg(), div, &[]);
        assert_eq!(swatches(&d)[2], 0xF7F7F7FF);
        assert!(texts(&d).contains(&"7".to_string()));
        // a centre outside the range: five even steps and no centre label
        let out = Heat {
            scale: ColorScale { center: 500.0, ..s },
            ..heat(&data)
        };
        let (_, d) = one(&cfg(), out, &[]);
        assert_eq!(swatches(&d).len(), 5);
        assert!(!texts(&d).contains(&"500".to_string()));
    }

    #[test]
    fn no_key_without_values_room_or_legend() {
        let blank = HeatData::new(vec![f32::NAN; 4], 2).unwrap();
        assert!(swatches(&one(&cfg(), heat(&blank), &[]).1).is_empty());
        let data = HeatData::new(vec![1.0; 4], 2).unwrap();
        for (width, height) in [(100.0, 200.0), (300.0, 40.0)] {
            let small = ChartConfig {
                width,
                height,
                ..cfg()
            };
            let (_, d) = one(&small, heat(&data), &[]);
            assert!(swatches(&d).is_empty(), "{width}x{height}");
        }
        let none = ChartConfig {
            legend: None,
            ..cfg()
        };
        let (off, d) = one(&none, heat(&data), &[]);
        assert!(swatches(&d).is_empty());
        assert!(off.plot.h > one(&cfg(), heat(&data), &[]).0.plot.h);
    }

    #[test]
    fn labels() {
        let data = HeatData::new(vec![1.0; 200 * 100], 200).unwrap();
        let cols: Vec<String> = (0..200).map(|i| format!("col{i}")).collect();
        let cols: Vec<&str> = cols.iter().map(String::as_str).collect();
        let rows: Vec<String> = (0..100).map(|i| format!("row{i}")).collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let named = Heat {
            row_names: &rows,
            ..heat(&data)
        };
        let t = texts(&one(&cfg(), named, &cols).1);
        let count = |p: &str| t.iter().filter(|s| s.starts_with(p)).count();
        assert!(count("col") > 1 && count("col") < 20, "{t:?}");
        assert!(count("row") > 1 && count("row") < 40, "{t:?}");

        // numbered columns get value ticks, time columns calendar ticks
        let data = HeatData::new(vec![1.0; 48], 24).unwrap();
        let hours = Heat {
            x0: 0.0,
            dx: 3_600_000.0,
            ..heat(&data)
        };
        let time = ChartConfig {
            x_time: Some(TimeAxis::utc()),
            ..cfg()
        };
        let t = texts(&one(&time, hours, &[]).1);
        assert!(t.iter().any(|s| s.contains(':')), "{t:?}");
        let t = texts(&one(&cfg(), heat(&data), &[]).1);
        assert!(t.contains(&"10".to_string()), "{t:?}");

        let zero = ChartConfig {
            width: 0.0,
            ..cfg()
        };
        let (_, d) = one(&zero, heat(&data), &[]);
        assert!(d.ops.is_empty() && d.header.flags & FLAG_EMPTY_VIEWPORT != 0);
        // no rows: nothing to draw
        let none = HeatData::new(vec![], 3).unwrap();
        assert!(one(&cfg(), heat(&none), &[]).1.ops.is_empty());
    }

    #[test]
    fn checks() {
        use ConfigError::*;
        let data = HeatData::new(vec![1.0; 6], 3).unwrap();
        let err = |s: &[Series], labels: &[&str]| lay(&cfg(), s, labels).map(|_| ()).unwrap_err();
        let with = |h: Heat| err(&[series(h)], &[]);
        let hidden = Series {
            visible: false,
            ..series(heat(&data))
        };
        assert_eq!(err(&[series(heat(&data)), hidden], &[]), HeatmapMix);
        let line = Series {
            kind: SeriesKind::Line,
            heat: None,
            pie: None,
            ..series(heat(&data))
        };
        assert_eq!(err(&[line, series(heat(&data))], &[]), HeatmapMix);
        let bare = Series {
            heat: None,
            pie: None,
            ..series(heat(&data))
        };
        assert_eq!(err(&[bare], &[]), LengthMismatch);
        assert_eq!(err(&[series(heat(&data))], &["a"]), LengthMismatch);
        let one_row = ["a"];
        assert_eq!(
            with(Heat {
                row_names: &one_row,
                ..heat(&data)
            }),
            LengthMismatch
        );
        let many = HeatData::new(vec![1.0; MAX_LABELS + 1], MAX_LABELS + 1).unwrap();
        let names = vec!["a"; MAX_LABELS + 1];
        assert_eq!(err(&[series(heat(&many))], &names), TooManyItems);
        for h in [
            Heat {
                x0: f64::NAN,
                ..heat(&data)
            },
            Heat {
                dx: 0.0,
                ..heat(&data)
            },
            Heat {
                dy: -1.0,
                ..heat(&data)
            },
            Heat {
                y0: f64::INFINITY,
                ..heat(&data)
            },
            Heat {
                dx: f64::MAX,
                ..heat(&data)
            },
        ] {
            assert_eq!(with(h), InvalidDomain);
        }
        for s in [
            ColorScale {
                min: Some(2.0),
                max: Some(1.0),
                ..scale()
            },
            ColorScale {
                min: Some(f32::NAN),
                ..scale()
            },
            ColorScale {
                center: f32::NAN,
                ..scale()
            },
        ] {
            assert_eq!(
                with(Heat {
                    scale: s,
                    ..heat(&data)
                }),
                InvalidDomain
            );
        }
        let long = Series {
            name: &"x".repeat(crate::limits::MAX_NAME_BYTES + 1),
            ..series(heat(&data))
        };
        assert_eq!(err(&[long], &[]), NameTooLong);
    }
}
