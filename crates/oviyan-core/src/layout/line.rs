//! Line chart layout.

use super::bar::BAR_PADDING;
use super::{
    ChartConfig, GRID_STROKE, LABEL_GAP, PAD, PALETTE, Rect, SERIES_STROKE, Series, SeriesKind,
    Side, YAxis, inside, plot_box, series_rgba, tick_step, validate_view, widen, y_label_rows,
};
use super::{axes, candle, labels, scatter};
use crate::dl::Builder;
use crate::dl::ops::{FLAG_EMPTY_VIEWPORT, HAlign, VAlign};
use crate::downsample::{Pyramid, Window, query, scan};
use crate::error::ConfigError;
use crate::limits::{
    MAX_NAME_BYTES, MAX_SERIES, MAX_SERIES_LEN, MAX_TICK_LABEL_BYTES, MAX_UNIT_BYTES, MAX_Y_AXES,
    within_point_budget,
};
use crate::scale::{Linear, snap_hairline};
use crate::text::{TextMeasurer, safe_width};
use crate::ticks::{format_fixed, format_tick, nice_ticks, tick_decimals, time_ticks};
use crate::timefmt::{civil, english_label};
use crate::xs::Xs;

/// Reusable downsampling buffers.
#[derive(Default)]
pub struct LineScratch {
    pub out: Vec<f32>,
    pub breaks: Vec<u32>,
}

/// Where one y axis ended up.
#[derive(Clone, Debug)]
pub struct AxisLayout {
    pub y: Linear,
    pub ticks: Vec<f64>,
    /// The x position of the axis line.
    pub line_x: f32,
}

#[derive(Clone, Debug)]
pub struct LineLayout {
    pub plot: Rect,
    pub x: Linear,
    /// The first y axis, as in `axes[0]`.
    pub y: Linear,
    pub x_ticks: Vec<f64>,
    pub y_ticks: Vec<f64>,
    /// One per y axis; empty in an empty layout.
    pub axes: Vec<AxisLayout>,
}

/// Everything [`build_lines`] checks except the O(n) x scan, in a fixed order: view, axis count,
/// each axis (unit, ends), series count, then each series (kind, name, axis, lengths), then the
/// point budget over all of them. O(series), so a caller can refuse a chart before building
/// anything for it.
pub fn validate_lines(cfg: &ChartConfig, series: &[Series]) -> Result<(), ConfigError> {
    use ConfigError::*;
    validate_view(cfg)?;
    if cfg.y_axes.len() > MAX_Y_AXES {
        return Err(TooManyAxes);
    }
    for a in &cfg.y_axes {
        if a.unit.len() > MAX_UNIT_BYTES {
            return Err(UnitTooLong);
        }
        let ends = [a.min, a.max];
        let reversed = a.min.zip(a.max).is_some_and(|(lo, hi)| lo > hi);
        if reversed || !ends.iter().flatten().all(|v| v.is_finite()) {
            return Err(InvalidDomain);
        }
    }
    if series.len() > MAX_SERIES {
        return Err(TooManySeries);
    }
    for s in series {
        if !s.kind.is_path() {
            return Err(BarSeriesUnsupported);
        }
        if s.name.len() > MAX_NAME_BYTES {
            return Err(NameTooLong);
        }
        if usize::from(s.axis) >= cfg.y_axes.len().max(1) {
            return Err(InvalidAxisIndex);
        }
        if s.x.len() != s.y.len() {
            return Err(LengthMismatch);
        }
        if s.x.len() > MAX_SERIES_LEN {
            return Err(TooManyItems);
        }
    }
    if !within_point_budget(series.iter().map(|s| s.y.len()), cfg.max_points) {
        return Err(TooManyItems);
    }
    Ok(())
}

/// `UnsortedX` unless every x is finite and x is non-decreasing. O(n): run it once per data
/// change (or keep the property incrementally on append), not once per frame.
pub fn validate_x(x: &[f64]) -> Result<(), ConfigError> {
    Xs::Slice(x).validate()
}

/// Layout returned with an empty list (zero viewport or no room for a plot).
fn empty_layout(b: &mut Builder) -> LineLayout {
    b.set_flag(FLAG_EMPTY_VIEWPORT);
    let unit = Linear {
        d0: 0.0,
        d1: 1.0,
        r0: 0.0,
        r1: 0.0,
    };
    LineLayout {
        plot: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        x: unit,
        y: unit,
        x_ticks: Vec::new(),
        y_ticks: Vec::new(),
        axes: Vec::new(),
    }
}

/// The one series of [`build_line`], coloured by `cfg.line_rgba`.
fn single<'a>(
    cfg: &ChartConfig,
    x: impl Into<Xs<'a>>,
    y: &'a [f32],
    pyr: Option<&'a Pyramid>,
) -> Series<'a> {
    Series {
        x: x.into(),
        y,
        pyr,
        rgba: Some(cfg.line_rgba),
        name: "",
        visible: true,
        kind: SeriesKind::Line,
        axis: 0,
        candles: None,
    }
}

/// A y axis with its scale chosen and its labels measured, before the plot is placed.
struct Scaled<'a> {
    axis: &'a YAxis,
    domain: (f32, f32),
    ticks: Vec<f64>,
    labels: Vec<(String, f64)>,
    /// The widest of the labels and the unit.
    width: f64,
}

/// [`build_lines`] for one series, coloured by `cfg.line_rgba`. `pyr`, when given and built over
/// `y`, makes the y extent and the downsampling O(log n) per pixel column.
pub fn build_line<'a>(
    cfg: &ChartConfig,
    x: impl Into<Xs<'a>>,
    y: &'a [f32],
    pyr: Option<&'a Pyramid>,
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<LineLayout, ConfigError> {
    build_lines(cfg, &[single(cfg, x, y, pyr)], measurer, scratch, b)
}

/// [`build_line`] without the O(n) x scan; see [`build_lines_prevalidated`].
pub fn build_line_prevalidated<'a>(
    cfg: &ChartConfig,
    x: impl Into<Xs<'a>>,
    y: &'a [f32],
    pyr: Option<&'a Pyramid>,
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<LineLayout, ConfigError> {
    build_lines_prevalidated(cfg, &[single(cfg, x, y, pyr)], measurer, scratch, b)
}

/// Lays out line series on shared axes and records them into `b` (reset first). Invalid config is
/// an error; bad data (non-finite y, empty series) becomes gaps or an axes-only chart. Checks
/// every x with [`validate_x`] (O(n)); per-frame callers that already know x is valid use
/// [`build_lines_prevalidated`].
pub fn build_lines(
    cfg: &ChartConfig,
    series: &[Series],
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<LineLayout, ConfigError> {
    // reset first: an Err leaves an empty valid list, never the previous frame
    b.reset(cfg.width, cfg.height, cfg.dpr);
    validate_lines(cfg, series)?; // before validate_x, so config errors keep priority over UnsortedX
    series.iter().try_for_each(|s| s.x.validate())?;
    build_lines_prevalidated(cfg, series, measurer, scratch, b)
}

/// The bar side of a mixed chart: where the bars sit and which series draw them.
pub(crate) struct BarSet<'a> {
    /// Bar positions as (x, index of the value), in x order; one per distinct x.
    pub at: Vec<(f64, usize)>,
    /// The closest gap between bar x; 1 on a category axis.
    pub slot: f64,
    /// The category names; empty on a value or time axis.
    pub labels: &'a [&'a str],
    /// Every bar series of the chart, hidden ones too: a group has this many places.
    pub n: usize,
    /// The visible bar series as (index in `series`, place in the group).
    pub members: Vec<(usize, usize)>,
}

impl BarSet<'_> {
    /// The positions of the bars with any part of their width inside `x0` to `x1`.
    pub(crate) fn window(&self, x0: f64, x1: f64) -> &[(f64, usize)] {
        let half = self.slot * (1.0 - BAR_PADDING) / 2.0;
        let lo = self.at.partition_point(|p| p.0 + half < x0);
        let hi = self.at.partition_point(|p| p.0 - half <= x1).max(lo);
        self.at.get(lo..hi).unwrap_or_default()
    }
}

/// What [`frame`] settled: the scales, ticks and axes of a chart, already drawn into the builder.
pub(crate) struct Frame {
    pub plot: Rect,
    pub x: Linear,
    pub x0: f64,
    pub x1: f64,
    /// The plot width before narrowing to f32.
    pub plot_w: f64,
    pub x_ticks: Vec<f64>,
    /// The y domain of each axis, in axis order.
    pub domains: Vec<(f32, f32)>,
    pub axes: Vec<AxisLayout>,
}

/// [`frame`] has either drawn the axes or found nothing to draw.
pub(crate) enum Framed {
    /// The layout of an empty chart (no size, or no room for a plot).
    Empty(LineLayout),
    Ready(Frame),
}

/// Everything a line chart does before its series: x domain, y scales and ticks, label
/// measurement, plot box, grid, axes, tick labels and units, recorded into `b` (reset first).
///
/// With `bars` (a mixed chart) the caller has validated the series, the x domain also covers the
/// bars, a bar axis includes 0, and a category axis names the bars instead of ticking numbers.
pub(crate) fn frame(
    cfg: &ChartConfig,
    series: &[Series],
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
    bars: Option<&BarSet>,
) -> Result<Framed, ConfigError> {
    b.reset(cfg.width, cfg.height, cfg.dpr); // an Err leaves an empty list, not a stale chart
    if bars.is_none() {
        validate_lines(cfg, series)?;
    }
    if cfg.width == 0.0 || cfg.height == 0.0 {
        return Ok(Framed::Empty(empty_layout(b)));
    }

    let shown = || series.iter().filter(|s| s.visible);
    // each x is finite and sorted, so its ends are its extent (the filter only matters when the
    // caller of build_lines_prevalidated broke that promise)
    let lines = || shown().filter(|s| s.kind.is_path());
    let ends = lines()
        .filter_map(|s| s.x.first().zip(s.x.last()))
        .filter(|&(a, b)| a.is_finite() && b.is_finite() && a <= b)
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
        .into_iter()
        .chain(scatter::x_extent(series))
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
    // the bars add their outer edges, half a slot past the outer bars (only the bars are padded)
    let ends = match bars {
        Some(bs) if !bs.members.is_empty() || !bs.labels.is_empty() => bs
            .at
            .first()
            .zip(bs.at.last())
            .map(|(f, e)| (f.0 - bs.slot / 2.0, e.0 + bs.slot / 2.0))
            .into_iter()
            .chain(ends)
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d))),
        _ => ends,
    };
    // candles add half a spacing past their first and last rows
    let categories = bars.is_some_and(|bs| !bs.labels.is_empty());
    let ends = shown()
        .filter(|s| s.kind == SeriesKind::Candlestick)
        .filter_map(|s| {
            let pad = candle::spacing(s, categories) / 2.0;
            Some((s.x.first()? - pad, s.x.last()? + pad))
        })
        .filter(|&(a, b)| a.is_finite() && b.is_finite() && a <= b)
        .chain(ends)
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
    let (x0, x1) = widen(cfg.x_domain.or(ends).unwrap_or((0.0, 1.0)), f64::MAX);

    // no axes listed: one left axis, taking the config's y domain
    let implicit;
    let list: &[YAxis] = if cfg.y_axes.is_empty() {
        implicit = [YAxis {
            min: cfg.y_domain.map(|d| d.0),
            max: cfg.y_domain.map(|d| d.1),
            ..Default::default()
        }];
        &implicit
    } else {
        &cfg.y_axes
    };
    // several axes share the grid rows, so each is cut into the same number of equal parts
    let shared = list.len() > 1;

    let font = cfg.font_size;
    let measure = |s: &str| f64::from(safe_width(measurer, s, font));
    let measured = |s: String| {
        let w = measure(&s);
        (s, w)
    };
    let linear = Pyramid::default(); // empty: visible_minmax falls back to a linear pass
    let scaled: Vec<Scaled> = list
        .iter()
        .enumerate()
        .map(|(i, axis)| {
            // with both ends given the data need not be scanned
            let given = axis.min.is_some() && axis.max.is_some();
            let mut extent = if given {
                None
            } else {
                lines()
                    .filter(|s| usize::from(s.axis) == i)
                    .filter_map(|s| {
                        let lo = s.x.count_below(x0, false);
                        let hi = s.x.count_below(x1, true);
                        s.pyr.unwrap_or(&linear).visible_minmax(s.y, lo, hi)
                    })
                    .chain(scatter::y_extent(series, i, x0, x1))
                    .chain(
                        shown()
                            .filter(|s| {
                                s.kind == SeriesKind::Candlestick && usize::from(s.axis) == i
                            })
                            .filter_map(|s| {
                                candle::extent(s, categories, x0, x1, f64::from(cfg.width))
                            }),
                    )
                    .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
            };
            // a finite bar of this axis in the window joins the extent and keeps 0 inside; bars that are
            // all gaps draw nothing, so they leave the fit alone
            let mut bar = false;
            if let Some(bs) = bars.filter(|_| !given) {
                let seen = bs.window(x0, x1);
                for &(si, _) in bs
                    .members
                    .iter()
                    .filter(|m| series.get(m.0).is_some_and(|s| usize::from(s.axis) == i))
                {
                    let ys = series.get(si).map_or(&[][..], |s| s.y);
                    for v in seen.iter().filter_map(|p| ys.get(p.1).copied()) {
                        if v.is_finite() {
                            bar = true;
                            extent = Some(extent.map_or((v, v), |(a, b)| (a.min(v), b.max(v))));
                        }
                    }
                }
            }
            // the window works in f32; the y scale uses the same narrowed domain so ticks
            // match the data
            let domain = match (bar, shared) {
                (true, true) => axes::whole_rows(
                    extent.map(|(a, b)| (a.min(0.0), b.max(0.0))),
                    axis.min,
                    axis.max,
                    cfg.y_ticks,
                ),
                (true, false) => axes::bar_domain(extent, axis.min, axis.max),
                (false, true) => axes::whole_rows(extent, axis.min, axis.max, cfg.y_ticks),
                (false, false) => axes::single_domain(extent, axis.min, axis.max),
            };
            let (d0, d1) = (f64::from(domain.0), f64::from(domain.1));
            let (ticks, labels): (Vec<f64>, Vec<(String, f64)>) = if shared {
                let ticks = axes::row_ticks(domain, cfg.y_ticks);
                let decimals = tick_decimals(d0, tick_step(&ticks, d0, d1));
                let labels = ticks
                    .iter()
                    .map(|&v| measured(format_fixed(v, decimals)))
                    .collect();
                (ticks, labels)
            } else {
                let ticks = nice_ticks(d0, d1, cfg.y_ticks);
                let step = tick_step(&ticks, d0, d1);
                let labels = ticks
                    .iter()
                    .map(|&v| measured(format_tick(v, step)))
                    .collect();
                (ticks, labels)
            };
            let unit = if axis.unit.is_empty() {
                0.0
            } else {
                measure(&axis.unit)
            };
            // `max` skips a NaN, and a negative width is below any label
            let width = labels
                .iter()
                .map(|l| l.1)
                .fold(unit.max(f64::from(axis.label_width)), f64::max);
            Scaled {
                axis,
                domain,
                ticks,
                labels,
                width,
            }
        })
        .collect();

    // a category axis names the bars whose centre is in the window
    let category = bars.filter(|bs| !bs.labels.is_empty());
    let (x_ticks, x_labels): (Vec<f64>, Vec<(String, f64)>) = match (category, &cfg.x_time) {
        (Some(bs), _) => {
            let kept: Vec<&(f64, usize)> =
                bs.at.iter().filter(|p| p.0 >= x0 && p.0 <= x1).collect();
            let labels = kept
                .iter()
                .map(|p| {
                    measured(
                        bs.labels
                            .get(p.1)
                            .map_or_else(String::new, |s| (*s).to_owned()),
                    )
                })
                .collect();
            (kept.iter().map(|p| p.0).collect(), labels)
        }
        (None, None) => {
            let ticks = nice_ticks(x0, x1, cfg.x_ticks);
            let step = tick_step(&ticks, x0, x1);
            let labels = ticks
                .iter()
                .map(|&v| measured(format_tick(v, step)))
                .collect();
            (ticks, labels)
        }
        (None, Some(t)) => {
            let ticks = time_ticks(x0, x1, cfg.x_ticks, &*t.offsets);
            let labels = ticks
                .iter()
                .map(|k| {
                    let host = t.formatter.as_ref().and_then(|f| f.format(k.ms, k.tier));
                    let label = host
                        .filter(|s| !s.is_empty() && s.len() <= MAX_TICK_LABEL_BYTES)
                        .unwrap_or_else(|| english_label(&civil(k.ms + k.offset), k.tier));
                    measured(label)
                })
                .collect();
            (ticks.iter().map(|k| k.ms).collect(), labels)
        }
    };

    // each axis is a column; on each side the first one listed touches the plot
    let (pad, gap) = (f64::from(PAD), f64::from(LABEL_GAP));
    let mut used = [0.0f64; 2];
    // per axis: how far its line is from the plot edge on its side
    let offsets: Vec<f64> = scaled
        .iter()
        .map(|a| {
            let u = &mut used[usize::from(a.axis.side == Side::Right)];
            let offset = if *u > 0.0 { *u + gap } else { 0.0 };
            *u = offset + a.width + gap;
            offset
        })
        .collect();
    let header = if list.iter().any(|a| !a.unit.is_empty()) {
        f64::from(font) * 1.7 + gap
    } else {
        0.0
    };
    let Some((l, t, plot_w, plot_h)) = plot_box(cfg, used[0] + pad, used[1] + pad, pad + header)
    else {
        let mut layout = empty_layout(b);
        // the width is reported even when only the height fails, so a host can tell them apart
        let width = f64::from(cfg.width) - (used[0] + pad) - (used[1] + pad);
        layout.plot.w = width.floor().max(0.0) as f32;
        return Ok(Framed::Empty(layout));
    };
    let (r, bt) = (l + plot_w, t + plot_h);
    let xs = Linear {
        d0: x0,
        d1: x1,
        r0: l,
        r1: r,
    };
    // f64 until emitted: narrowing earlier would move the labels by a rounding step
    let positions: Vec<f64> = scaled
        .iter()
        .zip(&offsets)
        .map(|(a, &offset)| match a.axis.side {
            Side::Left => l - offset,
            Side::Right => r + offset,
        })
        .collect();
    let axes_out: Vec<AxisLayout> = scaled
        .iter()
        .zip(&positions)
        .map(|(a, &x)| AxisLayout {
            y: Linear {
                d0: a.domain.0.into(),
                d1: a.domain.1.into(),
                r0: bt,
                r1: t,
            },
            ticks: a.ticks.clone(),
            line_x: x as f32,
        })
        .collect();
    let plot = Rect {
        x: l as f32,
        y: t as f32,
        w: plot_w as f32,
        h: plot_h as f32,
    };

    let snap = |v: f64| snap_hairline(v as f32, GRID_STROKE, cfg.dpr);
    let (lf, rf, tf, bf) = (l as f32, r as f32, t as f32, bt as f32);
    let ay = snap(bt);
    // the pixel row of each tick of the first axis; shared rows are the same on every axis
    let rows: Vec<f64> = axes_out.first().map_or_else(Vec::new, |first| {
        if shared {
            let n = first.ticks.len().saturating_sub(1).max(1) as f64;
            (0..first.ticks.len())
                .map(|i| bt - plot_h * i as f64 / n)
                .collect()
        } else {
            first.ticks.iter().map(|&v| first.y.map(v)).collect()
        }
    });
    let lines_x: Vec<f32> = positions.iter().map(|&x| snap(x)).collect();
    // a grid line on an axis is skipped: the axis is drawn over it anyway
    for &row in &rows {
        let py = snap(row);
        if py != ay {
            b.line(lf, py, rf, py, GRID_STROKE, cfg.grid_rgba, 0);
        }
    }
    // a category axis has no vertical grid
    for &v in x_ticks.iter().filter(|_| category.is_none()) {
        let px = snap(xs.map(v));
        if !lines_x.contains(&px) {
            b.line(px, tf, px, bf, GRID_STROKE, cfg.grid_rgba, 0);
        }
    }
    for &px in &lines_x {
        b.line(px, tf, px, bf, GRID_STROKE, cfg.axis_rgba, 0);
    }
    b.line(lf, ay, rf, ay, GRID_STROKE, cfg.axis_rgba, 0);

    let vh = f64::from(cfg.height);
    for (i, (a, &x)) in scaled.iter().zip(&positions).enumerate() {
        let (tx, h) = match a.axis.side {
            Side::Left => (x - gap, HAlign::Right),
            Side::Right => (x + gap, HAlign::Left),
        };
        let tx = tx as f32;
        for (row, py) in y_label_rows(&rows, font.into(), vh) {
            let Some((s, _)) = a.labels.get(row) else {
                continue;
            };
            b.text(tx, py as f32, font, cfg.text_rgba, 0, h, VAlign::Middle, s);
        }
        if !a.axis.unit.is_empty() {
            let first = series
                .iter()
                .enumerate()
                .find(|(_, s)| s.visible && usize::from(s.axis) == i);
            let rgba = match first {
                Some((k, s)) if cfg.color_units => series_rgba(s, k),
                _ => cfg.text_rgba,
            };
            b.text(tx, PAD, font, rgba, 0, h, VAlign::Top, &a.axis.unit);
        }
    }
    // label centres are pulled inside the viewport (centred when wider than it), then thinned
    let vw = f64::from(cfg.width);
    let centres: Vec<f64> = x_ticks
        .iter()
        .zip(&x_labels)
        .map(|(&v, (_, w))| inside(xs.map(v), *w, vw))
        .collect();
    let spans: Vec<(f32, f32)> = centres
        .iter()
        .zip(&x_labels)
        .map(|(c, (_, w))| ((c - w / 2.0) as f32, (c + w / 2.0) as f32))
        .collect();
    let keep = labels::thin(&spans, LABEL_GAP);
    let ty = (bt + gap) as f32;
    for ((&c, (s, _)), k) in centres.iter().zip(&x_labels).zip(keep) {
        if k {
            let px = c as f32;
            b.text(
                px,
                ty,
                font,
                cfg.text_rgba,
                0,
                HAlign::Center,
                VAlign::Top,
                s,
            );
        }
    }

    Ok(Framed::Ready(Frame {
        plot,
        x: xs,
        x0,
        x1,
        plot_w,
        x_ticks,
        domains: scaled.iter().map(|a| a.domain).collect(),
        axes: axes_out,
    }))
}

/// [`build_lines`] without the O(n) x scan; every other config and length rule is still checked.
/// The caller guarantees each x is finite and non-decreasing (checked once with [`validate_x`], or
/// maintained incrementally on append). If that guarantee is broken the chart is garbage but
/// safe: the call is total, never panics, and the list stays finite and decodable.
pub fn build_lines_prevalidated(
    cfg: &ChartConfig,
    series: &[Series],
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<LineLayout, ConfigError> {
    let f = match frame(cfg, series, measurer, b, None)? {
        Framed::Empty(layout) => return Ok(layout),
        Framed::Ready(f) => f,
    };
    draw_lines(cfg, series, &f, scratch, b)?;
    let Frame {
        plot,
        x,
        x_ticks,
        axes,
        ..
    } = f;
    let Some(first) = axes.first() else {
        return Ok(empty_layout(b));
    };
    let (y, y_ticks) = (first.y, first.ticks.clone());
    Ok(LineLayout {
        plot,
        x,
        y,
        x_ticks,
        y_ticks,
        axes,
    })
}

/// The visible line series of `series` inside the clip of the plot, after the frame.
pub(crate) fn draw_lines(
    cfg: &ChartConfig,
    series: &[Series],
    f: &Frame,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<(), ConfigError> {
    let Frame {
        plot,
        x0,
        x1,
        plot_w,
        domains,
        ..
    } = f;
    let (plot, x0, x1, plot_w) = (*plot, *x0, *x1, *plot_w);
    // plot is finite (checked above), so the clip is never dropped and Restore balances it
    b.clip_rect(plot.x, plot.y, plot.w, plot.h);
    let (out, breaks) = (&mut scratch.out, &mut scratch.breaks);
    // one buffer: each series is downsampled and recorded before the next one
    let lines = series
        .iter()
        .enumerate()
        .filter(|(_, s)| s.visible && s.kind.is_path());
    for (i, s) in lines {
        // validated: every series names an axis that exists
        let Some(&domain) = domains.get(usize::from(s.axis)) else {
            continue;
        };
        let window = Window {
            x0,
            x1,
            width_px: plot_w as usize, // <= MAX_WIDTH_PX
            height_px: plot.h,
            y_min: domain.0,
            y_max: domain.1,
            ox: plot.x,
            oy: plot.y,
        };
        match s.pyr {
            Some(p) => query(p, s.x, s.y, &window, cfg.mode, out, breaks),
            None => scan(s.x, s.y, &window, cfg.mode, out, breaks),
        };
        let rgba = s.rgba.unwrap_or(PALETTE[i % PALETTE.len()]);
        if s.kind == SeriesKind::Area
            && let Some(a) = f.axes.get(usize::from(s.axis))
        {
            // zero, or the plot edge nearest to it
            let base = a.y.map(0.0).clamp(plot.y.into(), (plot.y + plot.h).into());
            // a quarter of the alpha, so series behind stay visible
            let fill = (rgba & !0xFF) | ((rgba & 0xFF) / 4);
            b.polygon_runs(out, breaks, base as f32, fill);
        }
        b.polyline_runs(out, breaks, SERIES_STROKE, rgba, 0);
    }
    b.restore();
    // a fill and its line may not fit the list; refuse rather than leave series out
    let area = |s: &Series| s.visible && s.kind == SeriesKind::Area;
    if b.dropped() && series.iter().any(area) {
        b.reset(cfg.width, cfg.height, cfg.dpr);
        return Err(ConfigError::TooManyItems);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::ops::{Dir, FLAG_DROPPED_OPS, FLAG_HAD_GAPS, POLY_ROUND_CAPS, text_flags};
    use crate::dl::{Decoded, Op, decode};
    use crate::downsample::LineMode;
    use crate::layout::{PALETTE, SeriesKind};
    use crate::layout::{Side, YAxis};
    use crate::limits::{
        MAX_NAME_BYTES, MAX_SERIES, MAX_TICKS, MAX_TOTAL_POINTS, MAX_UNIT_BYTES, MAX_WIDTH_PX,
        MAX_Y_AXES,
    };
    use crate::text::{FixedWidth, Scaled};
    use proptest::prelude::*;

    fn run_with(
        cfg: &ChartConfig,
        x: &[f64],
        y: &[f32],
        m: &dyn TextMeasurer,
    ) -> Result<(LineLayout, Decoded), ConfigError> {
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let l = build_line(cfg, x, y, None, m, &mut s, &mut b)?;
        Ok((l, decode(b.finish().bytes).expect("layout output decodes")))
    }

    fn run(cfg: &ChartConfig, x: &[f64], y: &[f32]) -> Result<(LineLayout, Decoded), ConfigError> {
        run_with(cfg, x, y, &FixedWidth::default())
    }

    fn count(d: &Decoded, f: fn(&Op) -> bool) -> usize {
        d.ops.iter().filter(|o| f(o)).count()
    }

    fn is_poly(o: &Op) -> bool {
        matches!(o, Op::Polyline { .. })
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

    fn series(n: usize) -> (Vec<f64>, Vec<f32>) {
        (0..n).map(|i| (i as f64, ((i * 37) % 101) as f32)).unzip()
    }

    #[test]
    fn empty_series_draws_axes_only() {
        let (_, d) = run(&ChartConfig::default(), &[], &[]).unwrap();
        assert_eq!(count(&d, is_poly), 0);
        assert!(count(&d, |o| matches!(o, Op::Line { .. })) >= 2);
        let t = texts(&d);
        assert!(t.contains(&"0.0".to_string()), "{t:?}");
        // x labels are the centre/top ones; the last tick on the domain end must keep its label
        let x_flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
        let x_labels: Vec<_> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, flags, x, .. } if *flags == x_flags => Some((text.clone(), *x)),
                _ => None,
            })
            .collect();
        let width = ChartConfig::default().width;
        assert_eq!(
            x_labels.last().map(|l| l.0.as_str()),
            Some("1.0"),
            "{x_labels:?}"
        );
        for (s, x) in &x_labels {
            let half = FixedWidth::default().measure(s, 12.0) / 2.0;
            assert!(x - half >= 0.0 && x + half <= width, "{s} at {x}");
        }
    }

    #[test]
    fn all_nan_series_matches_empty() {
        let cfg = ChartConfig::default();
        let (le, de) = run(&cfg, &[], &[]).unwrap();
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        let (ln, dn) = run(&cfg, &x, &[f32::NAN; 10]).unwrap();
        assert_eq!(count(&dn, is_poly), 0);
        assert_eq!(ln.y_ticks, le.y_ticks);
        assert_eq!((ln.y.d0, ln.y.d1), (le.y.d0, le.y.d1));
        assert_eq!(dn.header.flags, de.header.flags);
    }

    #[test]
    fn single_point_draws_dot() {
        let (_, d) = run(&ChartConfig::default(), &[3.0], &[7.0]).unwrap();
        let polys: Vec<_> = d.ops.iter().filter(|o| is_poly(o)).collect();
        assert_eq!(polys.len(), 1);
        let Op::Polyline { flags, points, .. } = polys[0] else {
            unreachable!()
        };
        assert_eq!(points.len(), 4);
        assert_eq!(*flags, POLY_ROUND_CAPS);
    }

    #[test]
    fn constant_series_has_nondegenerate_domain() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        let (l, d) = run(&ChartConfig::default(), &x, &[5.0; 10]).unwrap();
        assert!(l.y_ticks.len() >= 2, "{:?}", l.y_ticks);
        assert!(l.y.d0 < l.y.d1);
        let p = l.plot;
        for o in &d.ops {
            if let Op::Polyline { points, .. } = o {
                for py in points.iter().skip(1).step_by(2) {
                    assert!(*py >= p.y && *py <= p.y + p.h, "{py}");
                }
            }
        }
    }

    #[test]
    fn large_constant_series_keeps_nondegenerate_f32_domain() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        for v in [1.6e7f32, 1e8, 1.7e9, 1e30] {
            let (l, d) = run(&ChartConfig::default(), &x, &[v; 10]).unwrap();
            assert!(l.y.d0 < l.y.d1, "{v}");
            assert!((l.y.d0 as f32) < (l.y.d1 as f32), "{v}");
            assert!(l.y_ticks.len() >= 2, "{v}: {:?}", l.y_ticks);
            let p = l.plot;
            let mut ys = Vec::new();
            for o in &d.ops {
                if let Op::Polyline { points, .. } = o {
                    ys.extend(points.iter().skip(1).step_by(2).copied());
                }
            }
            assert!(!ys.is_empty(), "{v}");
            for py in &ys {
                assert!(*py >= p.y && *py <= p.y + p.h, "{v}: {py}");
            }
            assert!(ys.iter().any(|&py| py < p.y + p.h), "{v}: on the x axis");
        }
    }

    #[test]
    fn domains_at_the_float_limits_stay_finite() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        for v in [f32::MAX, -f32::MAX] {
            let (l, d) = run(&ChartConfig::default(), &x, &[v; 10]).unwrap();
            assert!(l.y.d0.is_finite() && l.y.d1.is_finite(), "{v}");
            assert!(
                (l.y.d0 as f32).is_finite() && (l.y.d1 as f32).is_finite(),
                "{v}"
            );
            assert!((l.y.d0 as f32) < (l.y.d1 as f32), "{v}");
            assert_eq!(count(&d, is_poly), 1, "{v}");
        }
        for v in [1.7e308, f64::MAX, -f64::MAX] {
            let (l, d) = run(&ChartConfig::default(), &[v, v], &[1.0, 2.0]).unwrap();
            assert!(
                l.x.d0.is_finite() && l.x.d1.is_finite() && l.x.d0 < l.x.d1,
                "{v}"
            );
            assert_eq!(count(&d, is_poly), 1, "{v}");
        }
    }

    #[test]
    fn single_point_at_huge_x_draws_dot() {
        let (l, d) = run(&ChartConfig::default(), &[1e16], &[7.0]).unwrap();
        assert!(l.x.d0 < l.x.d1);
        let polys: Vec<_> = d.ops.iter().filter(|o| is_poly(o)).collect();
        assert_eq!(polys.len(), 1);
        let Op::Polyline { flags, points, .. } = polys[0] else {
            unreachable!()
        };
        assert_eq!(points.len(), 4);
        assert_eq!(*flags, POLY_ROUND_CAPS);
    }

    #[test]
    fn gap_splits_polyline() {
        let x: Vec<f64> = (0..100).map(f64::from).collect();
        let mut y: Vec<f32> = (0..100u16).map(f32::from).collect();
        y[50] = f32::NAN;
        let (_, d) = run(&ChartConfig::default(), &x, &y).unwrap();
        assert_eq!(count(&d, is_poly), 2);
        assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn invalid_config_codes() {
        use ConfigError::*;
        let (x, y) = series(10);
        let err = |cfg: ChartConfig, x: &[f64], y: &[f32]| run(&cfg, x, y).unwrap_err();
        let base = ChartConfig::default;
        for dpr in [f32::NAN, 0.0, -1.0, 17.0] {
            assert_eq!(err(ChartConfig { dpr, ..base() }, &x, &y), InvalidDpr);
        }
        let w = |width| ChartConfig { width, ..base() };
        assert_eq!(err(w(f32::NAN), &x, &y), InvalidViewport);
        assert_eq!(err(w(-1.0), &x, &y), InvalidViewport);
        assert_eq!(err(w(20000.0), &x, &y), ViewportTooLarge);
        let ticks = ChartConfig {
            y_ticks: 65,
            ..base()
        };
        assert_eq!(err(ticks, &x, &y), InvalidTickCount);
        let font = ChartConfig {
            font_size: 0.0,
            ..base()
        };
        assert_eq!(err(font, &x, &y), InvalidFontSize);
        assert_eq!(err(base(), &[1.0, 0.0], &[0.0, 0.0]), UnsortedX);
        assert_eq!(err(base(), &[0.0, f64::NAN], &[0.0, 0.0]), UnsortedX);
        assert_eq!(err(base(), &x, &y[1..]), LengthMismatch);
        let inv = ChartConfig {
            y_domain: Some((2.0, 1.0)),
            ..base()
        };
        assert_eq!(err(inv, &x, &y), InvalidDomain);
        let nan = ChartConfig {
            x_domain: Some((0.0, f64::NAN)),
            ..base()
        };
        assert_eq!(err(nan, &x, &y), InvalidDomain);
    }

    #[test]
    fn error_leaves_an_empty_list_not_the_previous_frame() {
        let (x, y) = series(10);
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        build_line(&ChartConfig::default(), &x, &y, None, &m, &mut s, &mut b).unwrap();
        let bad = ChartConfig {
            dpr: 0.0,
            ..Default::default()
        };
        assert!(build_line(&bad, &x, &y, None, &m, &mut s, &mut b).is_err());
        assert!(decode(b.finish().bytes).unwrap().ops.is_empty());
        assert!(
            build_line(
                &ChartConfig::default(),
                &[1.0, 0.0],
                &y[..2],
                None,
                &m,
                &mut s,
                &mut b
            )
            .is_err()
        );
        assert!(decode(b.finish().bytes).unwrap().ops.is_empty());
    }

    #[test]
    fn viewport_checks_both_dimensions_before_caps() {
        use ConfigError::*;
        let (x, y) = series(10);
        let cfg = |width, height, dpr| ChartConfig {
            width,
            height,
            dpr,
            ..Default::default()
        };
        assert_eq!(
            run(&cfg(20000.0, f32::NAN, 1.0), &x, &y).unwrap_err(),
            InvalidViewport
        );
        assert_eq!(
            run(&cfg(640.0, f32::NAN, 1.0), &x, &y).unwrap_err(),
            InvalidViewport
        );
        assert_eq!(
            run(&cfg(640.0, 20000.0, 1.0), &x, &y).unwrap_err(),
            ViewportTooLarge
        );
        let (_, d) = run(&cfg(640.0, 360.0, 1.5), &x, &y).unwrap();
        assert_eq!(d.header.dpr, 1.5);
        assert_eq!(count(&d, is_poly), 1);
    }

    /// Text ops with the given flags as (x, y, text).
    fn labels_with(d: &Decoded, h: HAlign, v: VAlign) -> Vec<(f32, f32, String)> {
        let want = text_flags(h, v, Dir::Auto);
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text {
                    x, y, flags, text, ..
                } if *flags == want => Some((*x, *y, text.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn y_labels_are_thinned_and_inside_the_viewport() {
        let (x, y) = series(10);
        let cfg = ChartConfig {
            height: 70.0,
            y_ticks: 30,
            ..Default::default()
        };
        let (l, d) = run(&cfg, &x, &y).unwrap();
        assert!(l.y_ticks.len() > 4, "{:?}", l.y_ticks);
        let mut ys: Vec<f32> = labels_with(&d, HAlign::Right, VAlign::Middle)
            .iter()
            .map(|l| l.1)
            .collect();
        assert!(!ys.is_empty() && ys.len() < l.y_ticks.len(), "{ys:?}");
        ys.sort_by(f32::total_cmp);
        let half = cfg.font_size / 2.0;
        for w in ys.windows(2) {
            assert!(w[1] - w[0] >= cfg.font_size + LABEL_GAP, "{ys:?}");
        }
        assert!(
            ys.iter()
                .all(|&v| v - half >= 0.0 && v + half <= cfg.height),
            "{ys:?}"
        );
    }

    #[test]
    fn y_label_thinning_keeps_the_baseline_label() {
        let (x, y) = series(2000);
        for (height, ticks) in [(120.0, 5), (120.0, 30), (70.0, 30)] {
            let cfg = ChartConfig {
                height,
                y_ticks: ticks,
                ..Default::default()
            };
            let (l, d) = run(&cfg, &x, &y).unwrap();
            let shown = labels_with(&d, HAlign::Right, VAlign::Middle);
            assert!(shown.len() < l.y_ticks.len(), "{height}: nothing thinned");
            let step = tick_step(&l.y_ticks, l.y.d0, l.y.d1);
            let lowest = format_tick(l.y_ticks[0], step);
            assert!(
                shown.iter().any(|s| s.2 == lowest),
                "{height}/{ticks}: {lowest} missing from {shown:?}"
            );
        }
    }

    #[test]
    fn no_grid_line_on_top_of_an_axis() {
        let (x, y) = series(20);
        for dpr in [1.0, 1.5, 2.0] {
            let cfg = ChartConfig {
                dpr,
                ..Default::default()
            };
            let (_, d) = run(&cfg, &x, &y).unwrap();
            let ls = lines(&d);
            for (i, a) in ls.iter().enumerate() {
                assert!(
                    !ls[i + 1..].contains(a),
                    "duplicate line {a:?} at dpr {dpr}"
                );
            }
        }
    }

    struct WideLong;
    impl TextMeasurer for WideLong {
        fn measure(&self, s: &str, size: f32) -> f32 {
            if s.len() > 6 {
                10_000.0
            } else {
                FixedWidth::default().measure(s, size)
            }
        }
    }

    #[test]
    fn x_label_wider_than_viewport_is_centred() {
        let cfg = ChartConfig {
            x_domain: Some((1e9, 1e9 + 1.0)),
            ..Default::default()
        };
        let (_, d) = run_with(&cfg, &[1e9], &[1.0], &WideLong).unwrap();
        let xl = labels_with(&d, HAlign::Center, VAlign::Top);
        assert_eq!(xl.len(), 1, "{xl:?}");
        assert_eq!(xl[0].0, cfg.width / 2.0);
    }

    #[test]
    fn zero_viewport_is_empty_list() {
        let (x, y) = series(10);
        for (width, height) in [(0.0, 100.0), (100.0, 0.0), (10.0, 10.0)] {
            let cfg = ChartConfig {
                width,
                height,
                ..Default::default()
            };
            let (_, d) = run(&cfg, &x, &y).unwrap();
            assert_eq!(d.header.flags, FLAG_EMPTY_VIEWPORT, "{width}x{height}");
            assert!(d.ops.is_empty());
        }
    }

    struct NanMeasurer;
    impl TextMeasurer for NanMeasurer {
        fn measure(&self, _: &str, _: f32) -> f32 {
            f32::NAN
        }
    }

    #[test]
    fn perturbed_measurer_never_breaks_layout() {
        let (x, y) = series(50);
        let cfg = ChartConfig::default();
        let ms: [&dyn TextMeasurer; 3] = [
            &Scaled(FixedWidth::default(), 0.9),
            &Scaled(FixedWidth::default(), 1.1),
            &NanMeasurer,
        ];
        for m in ms {
            let (l, d) = run_with(&cfg, &x, &y, m).unwrap();
            assert_eq!(count(&d, is_poly), 1);
            assert!(l.plot.w > 0.0 && l.plot.h > 0.0);
        }
    }

    #[test]
    fn layout_is_deterministic_and_reusable() {
        let (x, y) = series(5000);
        let cfg = ChartConfig {
            mode: LineMode::M4,
            ..Default::default()
        };
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        let pyr = Pyramid::new(&y);
        let l = build_line(&cfg, &x, &y, Some(&pyr), &m, &mut s, &mut b).unwrap();
        // reduction must run, or query just delegates to scan and the comparison below is vacuous
        let cols = l.plot.w as usize;
        assert!(x.len() > 2 * cols, "{} samples, {cols} columns", x.len());
        assert!(s.out.len() / 2 <= 4 * cols);
        let first = b.finish().to_owned();
        build_line(&cfg, &x, &y, Some(&pyr), &m, &mut s, &mut b).unwrap();
        assert_eq!(b.finish().bytes, &first[..]);
        // pyramid and linear scan agree
        build_line(&cfg, &x, &y, None, &m, &mut s, &mut b).unwrap();
        assert_eq!(b.finish().bytes, &first[..]);
    }

    #[test]
    fn validate_x_rejects_unsorted_and_non_finite() {
        assert_eq!(validate_x(&[]), Ok(()));
        assert_eq!(validate_x(&[0.0, 0.0, 1.0]), Ok(()));
        for bad in [
            &[1.0, 0.0][..],
            &[0.0, f64::NAN],
            &[f64::NEG_INFINITY, 0.0],
            &[0.0, f64::INFINITY],
        ] {
            assert_eq!(validate_x(bad), Err(ConfigError::UnsortedX), "{bad:?}");
        }
    }

    #[test]
    fn prevalidated_trusts_x_but_stays_total() {
        let cfg = ChartConfig::default();
        let m = FixedWidth::default();
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let y = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let pyr = Pyramid::new(&y);
        for x in [
            [3.0, 1.0, 2.0, -5.0, 0.0],
            [f64::NAN, 1.0, 2.0, 3.0, f64::NAN],
            [f64::INFINITY, 1.0, f64::NEG_INFINITY, 3.0, 1.7e308],
        ] {
            let r = build_line(&cfg, &x, &y, None, &m, &mut s, &mut b);
            assert_eq!(r.unwrap_err(), ConfigError::UnsortedX, "{x:?}");
            for p in [None, Some(&pyr)] {
                build_line_prevalidated(&cfg, &x, &y, p, &m, &mut s, &mut b).unwrap();
                decode(b.finish().bytes).expect("decodes");
            }
        }
        // every other rule is still checked
        let x = [0.0, 1.0];
        let r = build_line_prevalidated(&cfg, &x, &y, None, &m, &mut s, &mut b);
        assert_eq!(r.unwrap_err(), ConfigError::LengthMismatch);
        let bad = ChartConfig {
            dpr: 0.0,
            ..Default::default()
        };
        let r = build_line_prevalidated(&bad, &x, &y[..2], None, &m, &mut s, &mut b);
        assert_eq!(r.unwrap_err(), ConfigError::InvalidDpr);
        // error order is unchanged: config errors win over UnsortedX
        let r = build_line(&bad, &[1.0, 0.0], &y[..2], None, &m, &mut s, &mut b);
        assert_eq!(r.unwrap_err(), ConfigError::InvalidDpr);
    }

    fn lines(d: &Decoded) -> Vec<[f32; 4]> {
        d.ops
            .iter()
            .filter_map(|o| match *o {
                Op::Line { x0, y0, x1, y1, .. } => Some([x0, y0, x1, y1]),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn dpr_changes_only_snapping() {
        let (x, y) = series(20);
        let cfg = |dpr| ChartConfig {
            width: 320.0,
            height: 180.0,
            dpr,
            ..Default::default()
        };
        let (_, a) = run(&cfg(1.0), &x, &y).unwrap();
        let (_, b) = run(&cfg(2.0), &x, &y).unwrap();
        let kinds = |d: &Decoded| -> Vec<_> { d.ops.iter().map(std::mem::discriminant).collect() };
        assert_eq!(kinds(&a), kinds(&b));
        assert_eq!((a.header.dpr, b.header.dpr), (1.0, 2.0));
        assert_ne!(lines(&a), lines(&b));
        let polys =
            |d: &Decoded| -> Vec<Op> { d.ops.iter().filter(|o| is_poly(o)).cloned().collect() };
        assert_eq!(polys(&a), polys(&b));
    }

    fn plain<'a>(x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        Series {
            x: Xs::Slice(x),
            y,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Line,
            axis: 0,
            candles: None,
        }
    }

    fn run_many(cfg: &ChartConfig, s: &[Series]) -> Result<(LineLayout, Decoded), ConfigError> {
        let (mut b, mut scratch) = (Builder::new(), LineScratch::default());
        let l = build_lines(cfg, s, &FixedWidth::default(), &mut scratch, &mut b)?;
        Ok((l, decode(b.finish().bytes).expect("layout output decodes")))
    }

    fn poly_colours(d: &Decoded) -> Vec<u32> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Polyline { rgba, .. } => Some(*rgba),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn one_series_matches_build_line() {
        let (x, y) = series(50);
        let cfg = ChartConfig {
            line_rgba: 0x123456FF,
            ..Default::default()
        };
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        build_line(&cfg, &x, &y, None, &m, &mut s, &mut b).unwrap();
        let single = b.finish().to_owned();
        let one = Series {
            rgba: Some(0x123456FF),
            ..plain(&x, &y)
        };
        build_lines(&cfg, &[one], &m, &mut s, &mut b).unwrap();
        assert_eq!(b.finish().bytes, &single[..]);
    }

    #[test]
    fn colour_follows_index() {
        let (x, y) = series(10);
        let s = [plain(&x, &y), plain(&[], &[]), plain(&x, &y)];
        let (_, d) = run_many(&ChartConfig::default(), &s).unwrap();
        assert_eq!(poly_colours(&d), [PALETTE[0], PALETTE[2]]);
        assert_eq!(PALETTE[0], ChartConfig::default().line_rgba);
    }

    #[test]
    fn explicit_colour_wins() {
        let (x, y) = series(10);
        let red = Series {
            rgba: Some(0xFF0000FF),
            ..plain(&x, &y)
        };
        let (_, d) = run_many(&ChartConfig::default(), &[plain(&x, &y), red]).unwrap();
        assert_eq!(poly_colours(&d), [PALETTE[0], 0xFF0000FF]);
    }

    #[test]
    fn palette_repeats_after_eight() {
        let (x, y) = series(10);
        let s: Vec<_> = (0..9).map(|_| plain(&x, &y)).collect();
        let (_, d) = run_many(&ChartConfig::default(), &s).unwrap();
        assert_eq!(poly_colours(&d)[8], PALETTE[0]);
    }

    #[test]
    fn domains_are_the_union() {
        let ax: Vec<f64> = (0..=10).map(f64::from).collect();
        let ay: Vec<f32> = (0..=10u8).map(|i| f32::from(i) / 10.0).collect();
        let bx: Vec<f64> = (5..=20).map(f64::from).collect();
        let by: Vec<f32> = (0..16u8).map(|i| if i == 0 { -4.0 } else { 2.0 }).collect();
        let s = [plain(&ax, &ay), plain(&bx, &by)];
        let (l, _) = run_many(&ChartConfig::default(), &s).unwrap();
        assert_eq!((l.x.d0, l.x.d1), (0.0, 20.0));
        assert!((l.y.d0 + 4.3).abs() < 1e-4, "{}", l.y.d0);
        assert!((l.y.d1 - 2.3).abs() < 1e-4, "{}", l.y.d1);
    }

    #[test]
    fn empty_series_leave_the_domain() {
        let (x, y) = series(10);
        let (alone, _) = run_many(&ChartConfig::default(), &[plain(&x, &y)]).unwrap();
        let s = [plain(&[], &[]), plain(&x, &y)];
        let (both, d) = run_many(&ChartConfig::default(), &s).unwrap();
        assert_eq!((alone.x.d0, alone.x.d1), (both.x.d0, both.x.d1));
        assert_eq!((alone.y.d0, alone.y.d1), (both.y.d0, both.y.d1));
        assert_eq!(count(&d, is_poly), 1);
    }

    #[test]
    fn hidden_series_leave_the_domain_and_draw_nothing() {
        let (x, y) = series(10);
        let (alone, _) = run_many(&ChartConfig::default(), &[plain(&x, &y)]).unwrap();
        let hidden = Series {
            visible: false,
            ..plain(&[-50.0, 90.0], &[1000.0, 1000.0])
        };
        let (both, d) = run_many(&ChartConfig::default(), &[plain(&x, &y), hidden]).unwrap();
        assert_eq!((alone.x.d0, alone.x.d1), (both.x.d0, both.x.d1));
        assert_eq!((alone.y.d0, alone.y.d1), (both.y.d0, both.y.d1));
        assert_eq!(count(&d, is_poly), 1);
    }

    #[test]
    fn no_series_draws_axes_only() {
        let (_, d) = run_many(&ChartConfig::default(), &[]).unwrap();
        assert_eq!(count(&d, is_poly), 0);
        assert!(!texts(&d).is_empty());
    }

    #[test]
    fn series_cap() {
        let (x, y) = series(3);
        let many = |n| (0..n).map(|_| plain(&x, &y)).collect::<Vec<_>>();
        assert!(run_many(&ChartConfig::default(), &many(MAX_SERIES)).is_ok());
        let e = run_many(&ChartConfig::default(), &many(MAX_SERIES + 1)).unwrap_err();
        assert_eq!(e, ConfigError::TooManySeries);
    }

    #[test]
    fn name_cap() {
        let (x, y) = series(3);
        let long = "n".repeat(MAX_NAME_BYTES + 1);
        let fits = Series {
            name: &long[..MAX_NAME_BYTES],
            ..plain(&x, &y)
        };
        assert!(run_many(&ChartConfig::default(), &[fits]).is_ok());
        let over = Series {
            name: &long,
            ..plain(&x, &y)
        };
        let e = run_many(&ChartConfig::default(), &[over]).unwrap_err();
        assert_eq!(e, ConfigError::NameTooLong);
    }

    #[test]
    fn bar_kind_is_refused() {
        let (x, y) = series(3);
        let bar = Series {
            kind: SeriesKind::Bar,
            ..plain(&x, &y)
        };
        let e = run_many(&ChartConfig::default(), &[plain(&x, &y), bar]).unwrap_err();
        assert_eq!(e, ConfigError::BarSeriesUnsupported);
    }

    #[test]
    fn second_series_is_validated() {
        let (x, y) = series(3);
        let short = [plain(&x, &y), plain(&x, &y[1..])];
        let e = run_many(&ChartConfig::default(), &short).unwrap_err();
        assert_eq!(e, ConfigError::LengthMismatch);
        let unsorted = [plain(&x, &y), plain(&[1.0, 0.0], &[0.0, 0.0])];
        let e = run_many(&ChartConfig::default(), &unsorted).unwrap_err();
        assert_eq!(e, ConfigError::UnsortedX);
    }

    #[test]
    fn point_budget() {
        let (x, y) = series(3);
        let cfg = |max_points| ChartConfig {
            max_points,
            ..Default::default()
        };
        let two = [plain(&x, &y), plain(&x, &y)];
        assert!(run_many(&cfg(6), &two).is_ok());
        let e = run_many(&cfg(5), &two).unwrap_err();
        assert_eq!(e, ConfigError::TooManyItems);
        // a hidden series is still held in memory
        let hidden = Series {
            visible: false,
            ..plain(&x, &y)
        };
        let e = run_many(&cfg(5), &[plain(&x, &y), hidden]).unwrap_err();
        assert_eq!(e, ConfigError::TooManyItems);
    }

    #[test]
    fn budget_above_the_hard_cap() {
        let cfg = ChartConfig {
            max_points: MAX_TOTAL_POINTS + 1,
            ..Default::default()
        };
        let e = run_many(&cfg, &[]).unwrap_err();
        assert_eq!(e, ConfigError::InvalidPointBudget);
    }

    #[test]
    fn all_series_fit_at_the_widest_view() {
        let (x, y) = series(40_000);
        let cfg = ChartConfig {
            width: MAX_WIDTH_PX as f32,
            ..Default::default()
        };
        let s: Vec<_> = (0..MAX_SERIES).map(|_| plain(&x, &y)).collect();
        let (_, d) = run_many(&cfg, &s).unwrap();
        assert_eq!(count(&d, is_poly), MAX_SERIES);
    }

    /// The fullest list a chart can make: M4 emits four points in every column of every series.
    /// It comes close to `MAX_SECTION_LEN`, so anything that grows the list must keep this passing.
    #[test]
    fn m4_with_every_column_full_still_fits() {
        // eight samples a column, with the extremes strictly between the first and the last
        let wave = [0.5, 1.0, 0.7, 0.0, 0.3, 0.6, 0.4, 0.5];
        let n = 8 * MAX_WIDTH_PX;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let y: Vec<f32> = wave.iter().copied().cycle().take(n).collect();
        let cfg = ChartConfig {
            width: MAX_WIDTH_PX as f32,
            mode: LineMode::M4,
            x_ticks: MAX_TICKS,
            y_ticks: MAX_TICKS,
            y_axes: (0..MAX_Y_AXES)
                .map(|i| YAxis {
                    side: if i % 2 == 0 { Side::Left } else { Side::Right },
                    unit: "u".repeat(MAX_UNIT_BYTES),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let s: Vec<_> = (0..MAX_SERIES)
            .map(|i| on((i % MAX_Y_AXES) as u8, &x, &y))
            .collect();
        let (l, d) = run_many(&cfg, &s).unwrap();
        assert_eq!(d.header.flags & FLAG_DROPPED_OPS, 0);
        assert_eq!(count(&d, is_poly), MAX_SERIES);
        let floats: usize = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Polyline { points, .. } => Some(points.len()),
                _ => None,
            })
            .sum();
        // the worst case really is exercised: over 3.5 points in every column of every series
        let full = l.plot.w as usize * MAX_SERIES * 7;
        assert!(floats > full, "{floats} floats, wanted over {full}");
    }

    fn on<'a>(axis: u8, x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        Series {
            axis,
            ..plain(x, y)
        }
    }

    fn span(lo: f32, hi: f32) -> (Vec<f64>, Vec<f32>) {
        (vec![0.0, 1.0, 2.0], vec![lo, hi, lo])
    }

    fn at(side: Side) -> YAxis {
        YAxis {
            side,
            ..Default::default()
        }
    }

    fn with_axes(y_axes: Vec<YAxis>) -> ChartConfig {
        ChartConfig {
            y_axes,
            ..Default::default()
        }
    }

    /// Text ops as (text, colour, y).
    fn coloured(d: &Decoded) -> Vec<(String, u32, f32)> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, rgba, y, .. } => Some((text.clone(), *rgba, *y)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn one_listed_axis_matches_none() {
        let (x, y) = series(50);
        let bytes = |cfg: ChartConfig| {
            let (mut b, mut s) = (Builder::new(), LineScratch::default());
            build_line(&cfg, &x, &y, None, &FixedWidth::default(), &mut s, &mut b).unwrap();
            b.finish().to_owned()
        };
        assert_eq!(
            bytes(with_axes(vec![YAxis::default()])),
            bytes(ChartConfig::default())
        );
    }

    #[test]
    fn one_axis_with_min() {
        let (x, y) = span(3.0, 9.0);
        let (auto, _) = run(&ChartConfig::default(), &x, &y).unwrap();
        let cfg = with_axes(vec![YAxis {
            min: Some(0.0),
            ..Default::default()
        }]);
        let (l, _) = run(&cfg, &x, &y).unwrap();
        assert_eq!((l.y.d0, l.y.d1), (0.0, auto.y.d1));
    }

    #[test]
    fn label_width_lines_up_plots_with_different_labels() {
        let (narrow, wide) = (span(1.0, 9.0), span(1000.0, 90000.0));
        let left = |lo_hi: &(Vec<f64>, Vec<f32>), label_width: f32| {
            let cfg = with_axes(vec![YAxis {
                label_width,
                ..Default::default()
            }]);
            run(&cfg, &lo_hi.0, &lo_hi.1).unwrap().0.plot.x
        };
        assert_ne!(left(&narrow, 0.0), left(&wide, 0.0));
        assert_eq!(left(&narrow, 60.0), left(&wide, 60.0));
        // a width smaller than the labels changes nothing, and a bad one counts as none
        assert_eq!(left(&wide, 1.0), left(&wide, 0.0));
        for bad in [f32::NAN, -5.0] {
            assert_eq!(left(&narrow, bad), left(&narrow, 0.0), "{bad}");
        }
    }

    #[test]
    fn two_axes_share_rows() {
        let ((ax, ay), (bx, by)) = (span(219.0, 237.0), span(1.0, 7.0));
        let cfg = with_axes(vec![at(Side::Left), at(Side::Right)]);
        let (l, d) = run_many(&cfg, &[on(0, &ax, &ay), on(1, &bx, &by)]).unwrap();
        assert_eq!((l.axes[0].y.d0, l.axes[0].y.d1), (215.0, 240.0));
        assert_eq!((l.axes[1].y.d0, l.axes[1].y.d1), (0.0, 10.0));
        assert_eq!(l.y_ticks, l.axes[0].ticks);
        let left = labels_with(&d, HAlign::Right, VAlign::Middle);
        let right = labels_with(&d, HAlign::Left, VAlign::Middle);
        assert_eq!(left.len(), 6);
        let rows = |v: &[(f32, f32, String)]| v.iter().map(|l| l.1).collect::<Vec<_>>();
        assert_eq!(rows(&left), rows(&right));
        assert!(right.iter().all(|r| r.0 > l.plot.x + l.plot.w), "{right:?}");
        let across = count(&d, |o| {
            matches!(o, Op::Line { y0, y1, rgba, .. }
                if y0 == y1 && *rgba == ChartConfig::default().grid_rgba)
        });
        assert_eq!(across, 5);
    }

    #[test]
    fn series_use_their_axis() {
        let ((ax, ay), (bx, by)) = (span(219.0, 237.0), span(7.0, 7.0));
        let fixed = YAxis {
            side: Side::Right,
            min: Some(0.0),
            max: Some(10.0),
            ..Default::default()
        };
        let cfg = with_axes(vec![at(Side::Left), fixed]);
        let (l, d) = run_many(&cfg, &[on(0, &ax, &ay), on(1, &bx, &by)]).unwrap();
        let want = l.plot.y + 0.3 * l.plot.h;
        let points = d
            .ops
            .iter()
            .find_map(|o| match o {
                Op::Polyline { points, rgba, .. } if *rgba == PALETTE[1] => Some(points),
                _ => None,
            })
            .expect("second series");
        for py in points.iter().skip(1).step_by(2) {
            assert!((py - want).abs() <= 1.0, "{py} wanted {want}");
        }
    }

    #[test]
    fn axes_stack_outward() {
        let (x, y) = span(1.0, 7.0);
        let run = |axes| run_many(&with_axes(axes), &[on(0, &x, &y)]).unwrap().0;
        let one = run(vec![at(Side::Left)]);
        let two = run(vec![at(Side::Left), at(Side::Left)]);
        assert!((two.axes[0].line_x - two.plot.x).abs() < 1.0);
        assert!(two.axes[1].line_x < two.axes[0].line_x);
        assert!(two.plot.w < one.plot.w);
    }

    #[test]
    fn single_right_axis() {
        let (x, y) = span(1.0, 7.0);
        let (l, d) = run(&with_axes(vec![at(Side::Right)]), &x, &y).unwrap();
        let axis = ChartConfig::default().axis_rgba;
        let at_left = count_where(&d, |o| {
            matches!(o, Op::Line { x0, x1, rgba, .. }
                if x0 == x1 && *rgba == axis && (x0 - l.plot.x).abs() <= 1.0)
        });
        assert_eq!(at_left, 0);
        assert!(labels_with(&d, HAlign::Right, VAlign::Middle).is_empty());
        assert!(!labels_with(&d, HAlign::Left, VAlign::Middle).is_empty());
    }

    fn count_where(d: &Decoded, f: impl Fn(&Op) -> bool) -> usize {
        d.ops.iter().filter(|o| f(o)).count()
    }

    #[test]
    fn axis_without_data_shows_0_to_1() {
        let ((ax, ay), (hx, hy)) = (span(219.0, 237.0), span(1000.0, 1000.0));
        let (nx, ny) = (vec![0.0, 1.0], vec![f32::NAN; 2]);
        let cfg = with_axes(vec![at(Side::Left), at(Side::Right)]);
        let hidden = Series {
            visible: false,
            ..on(1, &hx, &hy)
        };
        let all = [on(0, &ax, &ay), on(1, &[], &[]), hidden, on(1, &nx, &ny)];
        let (l, d) = run_many(&cfg, &all).unwrap();
        assert_eq!((l.axes[1].y.d0, l.axes[1].y.d1), (0.0, 1.0));
        let right: Vec<String> = labels_with(&d, HAlign::Left, VAlign::Middle)
            .into_iter()
            .map(|l| l.2)
            .collect();
        assert!(
            right.contains(&"0.0".into()) && right.contains(&"1.0".into()),
            "{right:?}"
        );
    }

    fn unit(side: Side, unit: &str) -> YAxis {
        YAxis {
            side,
            unit: unit.into(),
            ..Default::default()
        }
    }

    #[test]
    fn unit_row_moves_the_plot() {
        let (x, y) = span(1.0, 7.0);
        let (plain_plot, _) =
            run(&with_axes(vec![at(Side::Left), at(Side::Right)]), &x, &y).unwrap();
        assert_eq!(plain_plot.plot.y, 8.0);
        for axes in [
            vec![unit(Side::Left, "V"), at(Side::Right)],
            vec![unit(Side::Left, "V")],
        ] {
            let (l, d) = run(&with_axes(axes), &x, &y).unwrap();
            assert!((l.plot.y - 32.4).abs() < 1e-3, "{}", l.plot.y);
            let v = coloured(&d).into_iter().find(|t| t.0 == "V").expect("unit");
            assert_eq!(v.2, 8.0);
        }
    }

    #[test]
    fn unit_colour() {
        let (x, y) = span(1.0, 7.0);
        let axes = vec![
            unit(Side::Left, "V"),
            unit(Side::Right, "A"),
            unit(Side::Left, "W"),
        ];
        let hidden = Series {
            visible: false,
            ..on(1, &x, &y)
        };
        let all = [hidden, on(1, &x, &y), on(0, &x, &y)];
        let text = ChartConfig::default().text_rgba;
        for color_units in [true, false] {
            let cfg = ChartConfig {
                color_units,
                ..with_axes(axes.clone())
            };
            let (_, d) = run_many(&cfg, &all).unwrap();
            let t = coloured(&d);
            let of = |s: &str| t.iter().find(|t| t.0 == s).expect("unit").1;
            let want = |c| if color_units { c } else { text };
            assert_eq!(of("V"), want(PALETTE[2]));
            assert_eq!(of("A"), want(PALETTE[1]));
            assert_eq!(of("W"), text);
            let numbers = t
                .iter()
                .filter(|t| !["V", "A", "W"].contains(&t.0.as_str()));
            assert!(numbers.into_iter().all(|t| t.1 == text));
        }
    }

    #[test]
    fn equal_parts_labels() {
        let (x, y) = span(1.0, 7.0);
        let fixed = YAxis {
            side: Side::Right,
            min: Some(0.0),
            max: Some(12.0),
            ..Default::default()
        };
        let (_, d) = run(&with_axes(vec![at(Side::Left), fixed]), &x, &y).unwrap();
        let t = texts(&d);
        assert!(
            t.contains(&"2.4".into()) && t.contains(&"12.0".into()),
            "{t:?}"
        );
    }

    #[test]
    fn axis_errors() {
        use ConfigError::*;
        let (x, y) = span(1.0, 7.0);
        let err = |axes: Vec<YAxis>, i: u8| run_many(&with_axes(axes), &[on(i, &x, &y)]).map(drop);
        let many = |n| vec![YAxis::default(); n];
        assert_eq!(err(many(MAX_Y_AXES), 0), Ok(()));
        assert_eq!(err(many(MAX_Y_AXES + 1), 0), Err(TooManyAxes));
        let long = "u".repeat(MAX_UNIT_BYTES + 1);
        assert_eq!(err(vec![unit(Side::Left, &long[1..])], 0), Ok(()));
        assert_eq!(err(vec![unit(Side::Left, &long)], 0), Err(UnitTooLong));
        for (min, max) in [
            (Some(2.0), Some(1.0)),
            (Some(f32::NAN), None),
            (None, Some(f32::INFINITY)),
        ] {
            let bad = YAxis {
                min,
                max,
                ..Default::default()
            };
            assert_eq!(err(vec![bad], 0), Err(InvalidDomain), "{min:?} {max:?}");
        }
        assert_eq!(err(Vec::new(), 1), Err(InvalidAxisIndex));
        assert_eq!(err(many(2), 1), Ok(()));
        assert_eq!(err(many(2), 2), Err(InvalidAxisIndex));
    }

    #[test]
    fn no_room_with_four_axes() {
        let cfg = ChartConfig {
            width: 60.0,
            ..with_axes(vec![
                at(Side::Left),
                at(Side::Right),
                at(Side::Left),
                at(Side::Right),
            ])
        };
        let (_, d) = run_many(&cfg, &[]).unwrap();
        assert_eq!(d.header.flags, FLAG_EMPTY_VIEWPORT);
        assert!(d.ops.is_empty());
    }

    /// The width says whether a chart without a plot is too narrow or only too short.
    #[test]
    fn a_short_chart_still_reports_its_plot_width() {
        let cfg = ChartConfig {
            width: 800.0,
            height: 30.0,
            ..with_axes(vec![at(Side::Left), at(Side::Right)])
        };
        let (l, d) = run_many(&cfg, &[]).unwrap();
        assert_eq!(d.header.flags, FLAG_EMPTY_VIEWPORT);
        assert!(l.plot.w > 600.0, "{}", l.plot.w);
        let narrow = ChartConfig { width: 40.0, ..cfg };
        assert_eq!(run_many(&narrow, &[]).unwrap().0.plot.w, 0.0);
    }

    fn odd_axis() -> impl Strategy<Value = YAxis> {
        (
            any::<bool>(),
            prop::option::of(odd_f32()),
            prop::option::of(odd_f32()),
            0usize..40,
        )
            .prop_map(|(right, min, max, len)| YAxis {
                side: if right { Side::Right } else { Side::Left },
                min,
                max,
                unit: "u".repeat(len),
                label_width: 0.0,
            })
    }

    proptest! {
        #[test]
        fn build_lines_with_axes_is_total(
            width in prop_oneof![Just(640.0f32), 0.0f32..400.0, odd_f32()],
            height in prop_oneof![Just(360.0f32), 0.0f32..200.0],
            y_ticks in 0usize..70,
            color_units in any::<bool>(),
            y_axes in prop::collection::vec(odd_axis(), 0..6),
            ys in prop::collection::vec(any::<f32>(), 0..200),
            picks in prop::collection::vec(0u8..6, 0..4),
        ) {
            let x: Vec<f64> = (0..ys.len()).map(|i| i as f64).collect();
            let all: Vec<_> = picks.iter().map(|&i| on(i, &x, &ys)).collect();
            let cfg = ChartConfig {
                width, height, y_ticks, color_units, y_axes,
                ..Default::default()
            };
            let (mut b, mut s) = (Builder::new(), LineScratch::default());
            if build_lines(&cfg, &all, &FixedWidth::default(), &mut s, &mut b).is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
        }
    }

    fn odd_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            4 => -100.0f32..2000.0,
            1 => any::<f32>(),
            1 => Just(f32::NAN),
            1 => Just(0.0f32),
        ]
    }

    proptest! {
        #[test]
        fn build_line_is_total(
            width in odd_f32(),
            height in odd_f32(),
            dpr in prop_oneof![Just(1.0f32), Just(2.0f32), odd_f32()],
            font_size in prop_oneof![Just(12.0f32), odd_f32()],
            x_ticks in 0usize..70,
            y_ticks in 0usize..70,
            m4 in any::<bool>(),
            ys in prop::collection::vec(prop_oneof![odd_f32(), any::<f32>()], 0..400),
            xraw in prop::collection::vec(any::<f64>(), 0..400),
            sorted in any::<bool>(),
            x_domain in prop::option::of((-1e3f64..1e3, 0.0f64..1e3)),
            y_domain in prop::option::of((odd_f32(), odd_f32())),
            use_pyr in any::<bool>(),
        ) {
            let x: Vec<f64> = if sorted {
                (0..ys.len()).map(|i| (i / 2) as f64 * 0.5).collect()
            } else {
                xraw
            };
            let cfg = ChartConfig {
                width, height, dpr, font_size, x_ticks, y_ticks,
                mode: if m4 { LineMode::M4 } else { LineMode::MinMax },
                x_domain: x_domain.map(|(a, s)| (a, a + s)),
                y_domain,
                ..Default::default()
            };
            let pyr = Pyramid::new(&ys);
            let (mut b, mut s) = (Builder::new(), LineScratch::default());
            let m = FixedWidth::default();
            let p = use_pyr.then_some(&pyr);
            let checked = build_line(&cfg, &x, &ys, p, &m, &mut s, &mut b);
            if checked.is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
            // skipping the x check never panics and never breaks the list
            let trusted = build_line_prevalidated(&cfg, &x, &ys, p, &m, &mut s, &mut b);
            if matches!(checked, Ok(_) | Err(ConfigError::UnsortedX)) {
                prop_assert!(trusted.is_ok(), "{:?}", trusted);
            }
            if trusted.is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
        }
    }

    mod time_axis {
        use super::*;
        use crate::layout::TimeAxis;
        use crate::timefmt::{TickFormatter, Tier, days_from_civil};
        use std::rc::Rc;

        fn iso(y: i64, mo: u32, d: u32, h: u32, mi: u32) -> f64 {
            ((days_from_civil(y, mo, d) * 86_400 + i64::from(h * 3600 + mi * 60)) * 1000) as f64
        }

        fn day() -> (Vec<f64>, Vec<f32>) {
            (
                vec![iso(2026, 1, 1, 0, 0), iso(2026, 1, 2, 0, 0)],
                vec![0.0, 1.0],
            )
        }

        fn time_cfg(axis: TimeAxis) -> ChartConfig {
            ChartConfig {
                x_time: Some(axis),
                ..ChartConfig::default()
            }
        }

        /// The x axis label texts, in drawing order.
        fn x_label_texts(d: &Decoded) -> Vec<String> {
            let flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
            d.ops
                .iter()
                .filter_map(|o| match o {
                    Op::Text { text, flags: f, .. } if *f == flags => Some(text.clone()),
                    _ => None,
                })
                .collect()
        }

        struct Fmt(fn(f64, Tier) -> Option<String>);

        impl TickFormatter for Fmt {
            fn format(&self, utc_ms: f64, tier: Tier) -> Option<String> {
                (self.0)(utc_ms, tier)
            }
        }

        fn with_formatter(f: fn(f64, Tier) -> Option<String>) -> TimeAxis {
            TimeAxis {
                formatter: Some(Rc::new(Fmt(f))),
                ..TimeAxis::utc()
            }
        }

        #[test]
        fn utc_labels_follow_the_calendar() {
            let (x, y) = day();
            let (layout, d) = run(&time_cfg(TimeAxis::utc()), &x, &y).unwrap();
            assert_eq!(
                x_label_texts(&d),
                [
                    "2026", "03:00", "06:00", "09:00", "12:00", "15:00", "18:00", "21:00", "Fri 2"
                ]
            );
            let want: Vec<f64> = [0, 3, 6, 9, 12, 15, 18, 21, 24]
                .iter()
                .map(|h| x[0] + f64::from(*h) * 3_600_000.0)
                .collect();
            assert_eq!(layout.x_ticks, want);
        }

        #[test]
        fn a_host_formatter_replaces_labels_and_bad_answers_fall_back() {
            let (x, y) = day();
            let english = x_label_texts(&run(&time_cfg(TimeAxis::utc()), &x, &y).unwrap().1);
            let drawn = |f: fn(f64, Tier) -> Option<String>| {
                x_label_texts(&run(&time_cfg(with_formatter(f)), &x, &y).unwrap().1)
            };
            assert_eq!(drawn(|_, _| Some(String::new())), english);
            assert_eq!(drawn(|_, _| Some("x".repeat(100))), english);
            assert_eq!(drawn(|_, _| None), english);
            let custom = drawn(|_, _| Some("X".to_string()));
            assert_eq!(custom.len(), english.len());
            assert!(custom.iter().all(|s| s == "X"), "{custom:?}");
        }

        #[test]
        fn a_narrow_chart_thins_labels_without_panicking() {
            let (x, y) = day();
            let cfg = ChartConfig {
                width: 60.0,
                ..time_cfg(TimeAxis::utc())
            };
            let (layout, d) = run(&cfg, &x, &y).unwrap();
            assert!(x_label_texts(&d).len() < layout.x_ticks.len());
        }

        #[test]
        fn zero_width_and_reversed_inputs_do_not_panic() {
            let (x, y) = day();
            let cfg = ChartConfig {
                x_domain: Some((x[0], x[0])),
                ..time_cfg(TimeAxis::utc())
            };
            assert!(run(&cfg, &x, &y).is_ok());
            let rev = [x[1], x[0]];
            let _ = run(&time_cfg(TimeAxis::utc()), &rev, &y);
            let one = [x[0]];
            assert!(run(&time_cfg(TimeAxis::utc()), &one, &[1.0]).is_ok());
        }
    }
}
