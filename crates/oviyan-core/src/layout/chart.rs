//! One entry point for every chart: routes pure line and pure bar charts to their layouts and
//! everything else to the mixed path.

use super::bar::{BarLayout, Bars, build_bar, group_rect, spread};
use super::candle::{CandleMark, draw_candles};
use super::heatmap::{self, HeatLayout};
use super::legend::{
    ChartLayout, LegendBox, LegendItem, build_chart, build_chart_prevalidated, compose,
    legend_items,
};
use super::line::{
    AxisLayout, BarSet, Frame, Framed, LineScratch, draw_lines, frame, validate_lines,
};
use super::pie::{self, PieLayout};
use super::scatter::draw_scatter;
use super::{ChartConfig, PALETTE, Rect, Series, SeriesKind, validate_view, widen};
use crate::dl::Builder;
use crate::dl::ops::FLAG_HAD_GAPS;
use crate::error::ConfigError;
use crate::limits::{
    MAX_BARS, MAX_LABELS, MAX_NAME_BYTES, MAX_SERIES, MAX_SERIES_LEN, MAX_UNIT_BYTES, MAX_Y_AXES,
    within_point_budget,
};
use crate::scale::Linear;
use crate::text::TextMeasurer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    PureLine,
    PureBar,
    Mixed,
    Heatmap,
    Pie,
}

/// Which layout a chart takes. All series count, hidden ones too.
pub(crate) fn route(cfg: &ChartConfig, series: &[Series], labels: &[&str]) -> Route {
    // first: a heatmap takes none of the other routes' checks
    if series.iter().any(|s| s.kind == SeriesKind::Heatmap) {
        return Route::Heatmap;
    }
    if series.iter().any(|s| s.kind == SeriesKind::Pie) {
        return Route::Pie;
    }
    if series.is_empty() || (labels.is_empty() && series.iter().all(|s| s.kind.is_path())) {
        return Route::PureLine;
    }
    let plain = cfg.y_axes.is_empty() && cfg.legend.is_none() && cfg.x_time.is_none();
    match series {
        [s] if s.kind == SeriesKind::Bar && s.axis == 0 && plain => Route::PureBar,
        _ => Route::Mixed,
    }
}

/// Where a mixed chart's parts ended up (filled by the mixed path).
#[derive(Clone, Debug)]
pub struct MixedLayout {
    pub plot: Rect,
    pub x: Linear,
    pub slot: f64,
    pub axes: Vec<AxisLayout>,
    pub x_ticks: Vec<f64>,
    /// `None` when no legend is asked for or none fits.
    pub legend: Option<LegendBox>,
    pub items: Vec<LegendItem>,
    /// The scatter dots drawn, as (series, index), in draw order.
    pub dots: Vec<(u32, u32)>,
    /// The candles drawn, in draw order.
    pub candles: Vec<CandleMark>,
}

#[derive(Debug)]
pub enum Laid {
    Line(ChartLayout),
    Bar(BarLayout),
    Mixed(MixedLayout),
    Heatmap(HeatLayout),
    Pie(PieLayout),
}

/// The checks that need no data scan (O(series)); the same order as `validate_lines` for a
/// pure line chart.
pub fn validate(cfg: &ChartConfig, series: &[Series], labels: &[&str]) -> Result<(), ConfigError> {
    use ConfigError::*;
    if route(cfg, series, labels) == Route::Heatmap {
        return validate_heatmap(cfg, series, labels);
    }
    if route(cfg, series, labels) == Route::Pie {
        return validate_pie(cfg, series, labels);
    }
    if route(cfg, series, labels) == Route::PureLine {
        return validate_lines(cfg, series);
    }
    validate_view(cfg)?;
    if cfg.y_axes.len() > MAX_Y_AXES {
        return Err(TooManyAxes);
    }
    for a in &cfg.y_axes {
        if a.unit.len() > MAX_UNIT_BYTES {
            return Err(UnitTooLong);
        }
        let reversed = a.min.zip(a.max).is_some_and(|(lo, hi)| lo > hi);
        if reversed || ![a.min, a.max].iter().flatten().all(|v| v.is_finite()) {
            return Err(InvalidDomain);
        }
    }
    if series.len() > MAX_SERIES {
        return Err(TooManySeries);
    }
    // a category axis has one place per name and the lines carry the index as x; otherwise every
    // series has an x per value
    let want = |s: &Series| {
        if labels.is_empty() {
            s.x.len()
        } else {
            labels.len()
        }
    };
    // checked first so that too many names is TooManyItems, not a length mismatch against them
    if labels.len() > MAX_LABELS {
        return Err(TooManyItems);
    }
    for s in series {
        if s.name.len() > MAX_NAME_BYTES {
            return Err(NameTooLong);
        }
        if usize::from(s.axis) >= cfg.y_axes.len().max(1) {
            return Err(InvalidAxisIndex);
        }
        if s.y.len() != want(s) || (s.kind != SeriesKind::Bar && s.x.len() != s.y.len()) {
            return Err(LengthMismatch);
        }
        if s.y.len() > MAX_SERIES_LEN {
            return Err(TooManyItems);
        }
    }
    let candlestick = |s: &Series| s.kind == SeriesKind::Candlestick;
    if series.iter().any(candlestick) {
        use SeriesKind::{Area, Bar, Scatter};
        if series
            .iter()
            .any(|s| matches!(s.kind, Bar | Area | Scatter))
        {
            return Err(CandlestickMix);
        }
        let short = |s: &Series| s.candles.is_none_or(|c| c.data.close().len() != s.y.len());
        if series.iter().any(|s| candlestick(s) && short(s)) {
            return Err(LengthMismatch);
        }
    }
    // grouped bars share one length (and, checked in `build`, one x)
    let mut shown_bars = series
        .iter()
        .filter(|s| s.kind == SeriesKind::Bar && s.visible);
    if let Some(first) = shown_bars.next()
        && shown_bars.any(|s| s.y.len() != first.y.len())
    {
        return Err(LengthMismatch);
    }
    if !within_point_budget(series.iter().map(|s| s.y.len()), cfg.max_points) {
        return Err(TooManyItems);
    }
    Ok(())
}

/// A pie stands alone; its labels are the slice names. `y_axes`, the domains and `visible` are
/// ignored.
fn validate_pie(cfg: &ChartConfig, series: &[Series], names: &[&str]) -> Result<(), ConfigError> {
    use ConfigError::*;
    validate_view(cfg)?;
    let [s] = series else {
        return Err(PieMix);
    };
    if s.name.len() > MAX_NAME_BYTES {
        return Err(NameTooLong);
    }
    if s.y.len() > MAX_SERIES_LEN || !within_point_budget([s.y.len()], cfg.max_points) {
        return Err(TooManyItems);
    }
    let p = s.pie.ok_or(LengthMismatch)?;
    if names.len() > MAX_LABELS {
        return Err(TooManyItems);
    }
    if names.len() != s.y.len() {
        return Err(LengthMismatch);
    }
    if names.iter().any(|n| n.len() > MAX_NAME_BYTES) {
        return Err(NameTooLong);
    }
    if !(0.0..=0.9).contains(&p.inner) {
        return Err(InvalidDomain);
    }
    Ok(())
}

/// A heatmap stands alone. `y_axes`, the domains and `visible` are ignored.
fn validate_heatmap(
    cfg: &ChartConfig,
    series: &[Series],
    labels: &[&str],
) -> Result<(), ConfigError> {
    use ConfigError::*;
    validate_view(cfg)?;
    let [s] = series else {
        return Err(HeatmapMix);
    };
    if s.name.len() > MAX_NAME_BYTES {
        return Err(NameTooLong);
    }
    if s.y.len() > MAX_SERIES_LEN || !within_point_budget([s.y.len()], cfg.max_points) {
        return Err(TooManyItems);
    }
    let h = s.heat.ok_or(LengthMismatch)?;
    if labels.len() > MAX_LABELS || h.row_names.len() > MAX_LABELS {
        return Err(TooManyItems);
    }
    let off = |names: &[&str], n: usize| !names.is_empty() && names.len() != n;
    if off(labels, h.data.columns()) || off(h.row_names, h.data.rows()) {
        return Err(LengthMismatch);
    }
    // both ends of each axis, half a step past the outer centres
    let spans = |first: f64, step: f64, n: usize| {
        let lo = first - step / 2.0;
        let span = step * n as f64;
        step > 0.0 && lo.is_finite() && span.is_finite() && (lo + span).is_finite()
    };
    let c = h.scale;
    let finite = c.center.is_finite() && [c.min, c.max].iter().flatten().all(|v| v.is_finite());
    let reversed = c.min.zip(c.max).is_some_and(|(lo, hi)| lo > hi);
    // named columns are numbered by the layout, so their positions are not read
    let x = labels.is_empty() && !spans(h.x0, h.dx, h.data.columns());
    if x || !spans(h.y0, h.dy, h.data.rows()) || !finite || reversed {
        return Err(InvalidDomain);
    }
    Ok(())
}

/// Lays any chart out into `b` and `legend`. `prevalidated` skips the O(n) x scan of a line
/// chart, under the promise of `build_lines_prevalidated`.
#[allow(clippy::too_many_arguments)]
pub fn build(
    cfg: &ChartConfig,
    series: &[Series],
    labels: &[&str],
    prevalidated: bool,
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
    legend: &mut Builder,
) -> Result<Laid, ConfigError> {
    match route(cfg, series, labels) {
        Route::PureLine => if prevalidated {
            build_chart_prevalidated(cfg, series, measurer, scratch, b, legend)
        } else {
            build_chart(cfg, series, measurer, scratch, b, legend)
        }
        .map(Laid::Line),
        Route::PureBar => {
            b.reset(cfg.width, cfg.height, cfg.dpr);
            legend.reset(0.0, 0.0, cfg.dpr);
            validate(cfg, series, labels)?;
            // route guarantees exactly one series
            let s = series.first().ok_or(ConfigError::LengthMismatch)?;
            let cfg = ChartConfig {
                line_rgba: s.rgba.unwrap_or(PALETTE[0]),
                ..cfg.clone()
            };
            let bars = Bars {
                labels,
                x: s.x.as_slice().ok_or(ConfigError::BarXMismatch)?,
                values: s.y,
            };
            build_bar(&cfg, &bars, measurer, b).map(Laid::Bar)
        }
        Route::Heatmap => {
            b.reset(cfg.width, cfg.height, cfg.dpr);
            legend.reset(0.0, 0.0, cfg.dpr);
            validate(cfg, series, labels)?;
            let h = series.first().and_then(|s| s.heat);
            let h = h.ok_or(ConfigError::LengthMismatch)?;
            Ok(Laid::Heatmap(heatmap::draw(cfg, &h, labels, measurer, b)))
        }
        Route::Pie => {
            b.reset(cfg.width, cfg.height, cfg.dpr);
            legend.reset(0.0, 0.0, cfg.dpr);
            validate(cfg, series, labels)?;
            let s = series.first().ok_or(ConfigError::LengthMismatch)?;
            let p = s.pie.ok_or(ConfigError::LengthMismatch)?;
            pie::draw(cfg, &p, s.y, labels, measurer, b, legend).map(Laid::Pie)
        }
        Route::Mixed => {
            b.reset(cfg.width, cfg.height, cfg.dpr);
            legend.reset(0.0, 0.0, cfg.dpr);
            validate(cfg, series, labels)?;
            let bars = || {
                series
                    .iter()
                    .filter(|s| s.kind == SeriesKind::Bar && s.visible)
            };
            let first = bars().next();
            // a category axis has one place per name; otherwise the bars share the first shown
            // bar's x
            let (x, n) = match (labels.is_empty(), first) {
                (false, _) => (&[][..], labels.len()),
                (true, Some(s)) => (s.x.as_slice().ok_or(ConfigError::BarXMismatch)?, s.y.len()),
                (true, None) => (&[][..], 0),
            };
            if !prevalidated {
                // x of a category bar is never read; the lines carry the index
                for s in series {
                    // scatter x is in any order, and a bad value only skips its point
                    let read =
                        labels.is_empty() || s.kind.is_path() || s.kind == SeriesKind::Candlestick;
                    if s.kind != SeriesKind::Scatter && read {
                        s.x.validate()?;
                    }
                }
            }
            // cheap (one slice compare per extra bar series), so it holds even when prevalidated
            if labels.is_empty() && bars().any(|s| s.x.as_slice() != Some(x)) {
                return Err(ConfigError::BarXMismatch);
            }
            let (at, slot) = spread(labels, x, n, |i| i)?;
            let mut members = Vec::new();
            let mut places = 0;
            for (i, s) in series.iter().enumerate() {
                if s.kind == SeriesKind::Bar {
                    if s.visible {
                        members.push((i, places));
                    }
                    places += 1;
                }
            }
            let set = BarSet {
                at,
                slot,
                labels,
                n: places,
                members,
            };
            // the bars in the window, with room kept for what each line may take (about a
            // bar's worth of the section per pixel column)
            // (the window is widened as the frame widens it, so the count matches what is drawn)
            let in_window = cfg.x_domain.map_or(set.at.len(), |w| {
                let (a, z) = widen(w, f64::MAX);
                set.window(a, z).len()
            });
            // an area takes a fill besides its line, so it counts twice
            let lines: usize = series
                .iter()
                .filter(|s| s.visible)
                .map(|s| match s.kind {
                    SeriesKind::Line => 1,
                    SeriesKind::Area => 2,
                    // bars are counted below; dots take what is left
                    // candles cannot stand beside bars, so they are not counted against them
                    SeriesKind::Bar
                    | SeriesKind::Scatter
                    | SeriesKind::Candlestick
                    | SeriesKind::Heatmap
                    | SeriesKind::Pie => 0,
                })
                .sum();
            let room = MAX_BARS.saturating_sub(lines.saturating_mul(cfg.width as usize));
            if in_window.saturating_mul(set.members.len()) > room {
                return Err(ConfigError::TooManyItems);
            }
            let (mut laid, legend_box, items) =
                compose(cfg, legend_items(cfg, series), measurer, legend, |c| {
                    let f = match frame(c, series, measurer, b, Some(&set))? {
                        Framed::Empty(l) => {
                            return Ok(MixedLayout {
                                plot: l.plot,
                                x: l.x,
                                slot,
                                axes: l.axes,
                                x_ticks: l.x_ticks,
                                // placeholders: `compose` fills the legend and items in below
                                legend: None,
                                items: Vec::new(),
                                dots: Vec::new(),
                                candles: Vec::new(),
                            });
                        }
                        Framed::Ready(f) => f,
                    };
                    draw_bars(series, &set, &f, b);
                    let candles = draw_candles(series, &f, !labels.is_empty(), b);
                    draw_lines(c, series, &f, scratch, b)?;
                    let dots = draw_scatter(series, &f, b);
                    Ok(MixedLayout {
                        plot: f.plot,
                        x: f.x,
                        slot,
                        axes: f.axes,
                        x_ticks: f.x_ticks,
                        legend: None,
                        items: Vec::new(),
                        dots,
                        candles,
                    })
                })?;
            laid.legend = legend_box;
            laid.items = items;
            Ok(Laid::Mixed(laid))
        }
    }
}

/// The bars of every visible bar series, side by side in each slot, clamped to the plot box.
fn draw_bars(series: &[Series], set: &BarSet, f: &Frame, b: &mut Builder) {
    let (l, t) = (f64::from(f.plot.x), f64::from(f.plot.y));
    let (r, bt) = (l + f64::from(f.plot.w), t + f64::from(f.plot.h));
    for &(si, k) in &set.members {
        let Some((s, a)) = series
            .get(si)
            .zip(series.get(si).and_then(|s| f.axes.get(usize::from(s.axis))))
        else {
            continue;
        };
        let zero = a.y.map(0.0);
        let rgba = s.rgba.unwrap_or(PALETTE[si % PALETTE.len()]);
        for &(x, vi) in set.window(f.x0, f.x1) {
            let v = s.y.get(vi).copied().unwrap_or(f32::NAN);
            if !v.is_finite() {
                b.set_flag(FLAG_HAD_GAPS);
                continue;
            }
            let py = a.y.map(f64::from(v));
            let (top, bottom) = (py.min(zero).max(t), py.max(zero).min(bt));
            let (from, to) = group_rect(x, set.slot, k, set.n);
            let (left, right) = (f.x.map(from).max(l), f.x.map(to).min(r));
            if top > bottom || right <= left {
                continue; // wholly outside the plot
            }
            b.fill_rect(
                left as f32,
                top as f32,
                (right - left) as f32,
                (bottom - top) as f32,
                0.0,
                rgba,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Legend, TimeAxis, YAxis};
    use crate::text::FixedWidth;

    fn s<'a>(kind: SeriesKind, x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        Series {
            x: crate::Xs::Slice(x),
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

    const X: [f64; 2] = [0.0, 1.0];
    const Y: [f32; 2] = [1.0, 2.0];

    fn line() -> Series<'static> {
        s(SeriesKind::Line, &X, &Y)
    }
    fn bar() -> Series<'static> {
        s(SeriesKind::Bar, &X, &Y)
    }

    type Run = (Result<Laid, ConfigError>, Vec<u8>, Vec<u8>);

    fn run(cfg: &ChartConfig, series: &[Series], labels: &[&str]) -> Run {
        let (mut b, mut l) = (Builder::new(), Builder::new());
        let r = build(
            cfg,
            series,
            labels,
            false,
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut b,
            &mut l,
        );
        (r, b.finish().bytes.to_vec(), l.finish().bytes.to_vec())
    }

    /// `build_chart`'s bytes for the same inputs.
    fn reference(cfg: &ChartConfig, series: &[Series]) -> (Vec<u8>, Vec<u8>) {
        let (mut b, mut l) = (Builder::new(), Builder::new());
        let m = FixedWidth::default();
        build_chart(cfg, series, &m, &mut LineScratch::default(), &mut b, &mut l).unwrap();
        (b.finish().bytes.to_vec(), l.finish().bytes.to_vec())
    }

    #[test]
    fn route_pure_line() {
        let plain = ChartConfig::default();
        let with = ChartConfig {
            legend: Some(Legend::default()),
            y_axes: vec![YAxis::default()],
            ..Default::default()
        };
        let two = [line(), line()];
        for cfg in [&plain, &with] {
            assert_eq!(route(cfg, &two, &[]), Route::PureLine);
            let (r, bytes, lbytes) = run(cfg, &two, &[]);
            assert!(matches!(r, Ok(Laid::Line(_))));
            assert_eq!((bytes, lbytes), reference(cfg, &two));
        }
    }

    #[test]
    fn route_pure_bar() {
        let cfg = ChartConfig::default();
        let one = [bar()];
        let labels = ["a", "b"];
        assert_eq!(route(&cfg, &one, &labels), Route::PureBar);
        assert_eq!(route(&cfg, &one, &[]), Route::PureBar);
        let (r, bytes, _) = run(&cfg, &one, &labels);
        assert!(matches!(r, Ok(Laid::Bar(_))));
        let mut b = Builder::new();
        let bars = Bars {
            labels: &labels,
            x: &X,
            values: &Y,
        };
        let cfg = ChartConfig {
            line_rgba: PALETTE[0],
            ..cfg
        };
        build_bar(&cfg, &bars, &FixedWidth::default(), &mut b).unwrap();
        assert_eq!(bytes, b.finish().bytes);
    }

    #[test]
    fn route_single_bar_with_option_is_mixed() {
        let one = [bar()];
        let mut with_axis = bar();
        with_axis.axis = 1;
        let cfgs = [
            ChartConfig {
                y_axes: vec![YAxis::default()],
                ..Default::default()
            },
            ChartConfig {
                legend: Some(Legend::default()),
                ..Default::default()
            },
            ChartConfig {
                x_time: Some(TimeAxis::utc()),
                ..Default::default()
            },
        ];
        for cfg in &cfgs {
            assert_eq!(route(cfg, &one, &["a", "b"]), Route::Mixed);
        }
        assert_eq!(
            route(&ChartConfig::default(), &[with_axis], &[]),
            Route::Mixed
        );
    }

    #[test]
    fn route_mixed_kinds() {
        let cfg = ChartConfig::default();
        assert_eq!(route(&cfg, &[bar(), bar()], &[]), Route::Mixed);
        assert_eq!(route(&cfg, &[bar(), line()], &[]), Route::Mixed);
        assert_eq!(route(&cfg, &[line(), line()], &["a", "b"]), Route::Mixed);
        let mut hidden = line();
        hidden.visible = false;
        assert_eq!(route(&cfg, &[bar(), hidden], &[]), Route::Mixed);
    }

    #[test]
    fn zero_series_with_labels_is_empty_chart() {
        let cfg = ChartConfig::default();
        let (r, bytes, lbytes) = run(&cfg, &[], &["a"]);
        assert!(matches!(r, Ok(Laid::Line(_))));
        assert_eq!((bytes, lbytes), reference(&cfg, &[]));
    }

    #[test]
    fn config_error_order_is_kept() {
        let cfg = ChartConfig {
            dpr: 0.0,
            ..Default::default()
        };
        let x = [1.0, 0.0];
        let unsorted = [s(SeriesKind::Line, &x, &Y)];
        let (r, _, _) = run(&cfg, &unsorted, &[]);
        assert_eq!(r.unwrap_err(), ConfigError::InvalidDpr);
        let (r, _, _) = run(&ChartConfig::default(), &unsorted, &[]);
        assert_eq!(r.unwrap_err(), ConfigError::UnsortedX);
    }

    // the mixed path

    use crate::dl::ops::FLAG_DROPPED_OPS;
    use crate::dl::{Op, decode};

    const IDX: [f64; 3] = [0.0, 1.0, 2.0];
    const V: [f32; 3] = [3.0, 5.0, 4.0];
    const NAMES: [&str; 3] = ["a", "b", "c"];

    fn mixed(r: Result<Laid, ConfigError>) -> MixedLayout {
        match r.expect("builds") {
            Laid::Mixed(m) => m,
            other => panic!("not mixed: {other:?}"),
        }
    }

    fn ops(bytes: &[u8]) -> Vec<Op> {
        decode(bytes).expect("decodes").ops
    }

    fn category_chart() -> [Series<'static>; 2] {
        [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Line, &IDX, &V)]
    }

    /// Vertical lines in the grid colour: the x grid of a numeric axis.
    fn vertical_grid(o: &[Op], grid: u32) -> usize {
        o.iter()
            .filter(|o| matches!(o, Op::Line { x0, x1, rgba, .. } if x0 == x1 && *rgba == grid))
            .count()
    }

    #[test]
    fn bars_are_emitted_before_the_clip() {
        let (r, bytes, _) = run(&ChartConfig::default(), &category_chart(), &NAMES);
        mixed(r);
        let o = ops(&bytes);
        let clip = o
            .iter()
            .position(|o| matches!(o, Op::ClipRect { .. }))
            .unwrap();
        let fills: Vec<usize> = (0..o.len())
            .filter(|&i| matches!(o[i], Op::FillRect { .. }))
            .collect();
        assert_eq!(fills.len(), 3);
        assert!(fills.iter().all(|&i| i < clip));
        let poly = o
            .iter()
            .position(|o| matches!(o, Op::Polyline { .. }))
            .unwrap();
        assert!(poly > clip);
    }

    #[test]
    fn single_bar_with_legend_is_drawn_with_legend() {
        let one = [s(SeriesKind::Bar, &IDX, &V)];
        let plain = match run(&ChartConfig::default(), &one, &NAMES).0.unwrap() {
            Laid::Bar(l) => l,
            other => panic!("{other:?}"),
        };
        let cfg = ChartConfig {
            legend: Some(Legend::default()),
            ..Default::default()
        };
        let (r, _, legend) = run(&cfg, &one, &NAMES);
        let m = mixed(r);
        assert!(m.legend.is_some());
        assert!(m.plot.h < plain.plot.h);
        assert!(!ops(&legend).is_empty());
    }

    #[test]
    fn single_bar_axis_has_baseline_on_the_axis() {
        let cfg = ChartConfig {
            y_axes: vec![YAxis::default()],
            ..Default::default()
        };
        let one = [s(SeriesKind::Bar, &X, &Y)];
        let m = mixed(run(&cfg, &one, &[]).0);
        let y = m.axes[0].y;
        assert_eq!((y.d0, y.d1), (0.0, 2.0));
        let bottom = f64::from(m.plot.y) + f64::from(m.plot.h);
        assert!((y.map(0.0) - bottom).abs() < 1e-3);
    }

    #[test]
    fn two_axes_share_rows_and_zero_is_a_tick_row() {
        let cfg = ChartConfig {
            y_axes: vec![
                YAxis::default(),
                YAxis {
                    unit: "%".into(),
                    side: crate::layout::Side::Right,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let hi = [5.0f32, 9.0, 7.0];
        let rate = [0.1f32, 0.4, 0.2];
        let sr = [
            s(SeriesKind::Bar, &IDX, &hi),
            Series {
                axis: 1,
                ..s(SeriesKind::Line, &IDX, &rate)
            },
        ];
        let m = mixed(run(&cfg, &sr, &NAMES).0);
        assert_eq!(m.axes[0].ticks.len(), m.axes[1].ticks.len());
        assert!(m.axes[0].y.d0 <= 0.0);
        assert!(
            m.axes[0].ticks.iter().any(|t| t.abs() < 1e-9),
            "{:?}",
            m.axes[0].ticks
        );
    }

    #[test]
    fn window_without_bars_uses_line_fit() {
        let bx: Vec<f64> = (0..5).map(f64::from).collect();
        let by = [1.0f32; 5];
        let lx: Vec<f64> = (0..=20).map(f64::from).collect();
        let ly: Vec<f32> = (0..=20).map(|i| i as f32).collect();
        let sr = [s(SeriesKind::Bar, &bx, &by), s(SeriesKind::Line, &lx, &ly)];
        let cfg = ChartConfig {
            x_domain: Some((10.0, 20.0)),
            ..Default::default()
        };
        let (r, bytes, _) = run(&cfg, &sr, &[]);
        let m = mixed(r);
        let want = crate::layout::axes::single_domain(Some((10.0, 20.0)), None, None);
        assert_eq!((m.axes[0].y.d0 as f32, m.axes[0].y.d1 as f32), want);
        assert!(ops(&bytes).iter().any(|o| matches!(o, Op::Polyline { .. })));
    }

    #[test]
    fn bars_that_are_all_gaps_leave_the_line_fit_alone() {
        let bx: Vec<f64> = (0..3).map(f64::from).collect();
        let by = [f32::NAN; 3];
        let lx = [0.0, 2.0];
        let ly = [10.0f32, 20.0];
        let sr = [s(SeriesKind::Bar, &bx, &by), s(SeriesKind::Line, &lx, &ly)];
        let m = mixed(run(&ChartConfig::default(), &sr, &[]).0);
        let want = crate::layout::axes::single_domain(Some((10.0, 20.0)), None, None);
        assert_eq!((m.axes[0].y.d0 as f32, m.axes[0].y.d1 as f32), want);
    }

    #[test]
    fn line_wider_than_bars_is_not_padded() {
        let bx: Vec<f64> = (0..5).map(f64::from).collect();
        let by = [1.0f32; 5];
        let lx = [-10.0, 10.0];
        let sr = [s(SeriesKind::Bar, &bx, &by), s(SeriesKind::Line, &lx, &Y)];
        let m = mixed(run(&ChartConfig::default(), &sr, &[]).0);
        assert_eq!((m.x.d0, m.x.d1), (-10.0, 10.0));
    }

    #[test]
    fn category_axis_draws_names_and_no_vertical_grid() {
        let cfg = ChartConfig::default();
        let (r, bytes, _) = run(&cfg, &category_chart(), &NAMES);
        let m = mixed(r);
        assert_eq!((m.x.d0, m.x.d1), (-0.5, 2.5));
        let o = ops(&bytes);
        for n in NAMES {
            assert!(
                o.iter()
                    .any(|o| matches!(o, Op::Text { text, .. } if text == n)),
                "{n}"
            );
        }
        assert!(
            !o.iter()
                .any(|o| matches!(o, Op::Text { text, .. } if text == "0.5"))
        );
        assert_eq!(vertical_grid(&o, cfg.grid_rgba), 0);
        // a value axis has vertical grid lines
        let sr = [s(SeriesKind::Bar, &X, &Y), s(SeriesKind::Line, &X, &Y)];
        let (_, bytes, _) = run(&cfg, &sr, &[]);
        assert!(vertical_grid(&ops(&bytes), cfg.grid_rgba) > 0);
    }

    #[test]
    fn category_bar_chart_with_legend_has_no_vertical_grid() {
        let cfg = ChartConfig {
            legend: Some(Legend::default()),
            ..Default::default()
        };
        let one = [s(SeriesKind::Bar, &IDX, &V)];
        let (r, bytes, _) = run(&cfg, &one, &NAMES);
        mixed(r);
        assert_eq!(vertical_grid(&ops(&bytes), cfg.grid_rgba), 0);
    }

    #[test]
    fn hidden_bar_series_leaves_its_place_empty() {
        let big = [1000.0f32, 1000.0, 1000.0];
        let sr = [
            s(SeriesKind::Bar, &IDX, &V),
            Series {
                visible: false,
                ..s(SeriesKind::Bar, &IDX, &big)
            },
        ];
        let (r, bytes, _) = run(&ChartConfig::default(), &sr, &NAMES);
        let m = mixed(r);
        let fills: Vec<(f32, f32)> = ops(&bytes)
            .iter()
            .filter_map(|o| match o {
                Op::FillRect { x, w, .. } => Some((*x, *w)),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 3);
        // place 0 of 2: left of the slot centre, not centred on it
        let (x, w) = fills[0];
        assert!(f64::from(x + w) <= m.x.map(0.0) + 1e-3);
        // the hidden values do not stretch the axis
        assert_eq!(m.axes[0].y.d1, 5.0);
    }

    // grouped bars and the checks of the mixed route

    fn run_pre(cfg: &ChartConfig, series: &[Series], labels: &[&str], pre: bool) -> Run {
        let (mut b, mut l) = (Builder::new(), Builder::new());
        let r = build(
            cfg,
            series,
            labels,
            pre,
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut b,
            &mut l,
        );
        (r, b.finish().bytes.to_vec(), l.finish().bytes.to_vec())
    }

    fn err(cfg: &ChartConfig, series: &[Series], labels: &[&str]) -> ConfigError {
        run(cfg, series, labels).0.unwrap_err()
    }

    fn fills(bytes: &[u8]) -> Vec<(f32, f32)> {
        ops(bytes)
            .iter()
            .filter_map(|o| match o {
                Op::FillRect { x, w, .. } => Some((*x, *w)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn two_bar_series_with_different_x_values_is_bar_x_mismatch() {
        let (a, b) = ([0.0, 1.0, 2.0], [0.0, 1.0, 3.0]);
        let sr = [s(SeriesKind::Bar, &a, &V), s(SeriesKind::Bar, &b, &V)];
        let e = err(&ChartConfig::default(), &sr, &[]);
        assert_eq!(e, ConfigError::BarXMismatch);
        assert_eq!(e.code(), 21);
        // config errors come first
        let cfg = ChartConfig {
            dpr: 0.0,
            ..Default::default()
        };
        assert_eq!(err(&cfg, &sr, &[]), ConfigError::InvalidDpr);
    }

    #[test]
    fn two_bar_series_with_different_lengths_is_length_mismatch() {
        let sr = [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Bar, &X, &Y)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &[]),
            ConfigError::LengthMismatch
        );
    }

    #[test]
    fn series_with_x_and_y_of_different_lengths_is_length_mismatch() {
        let sr = [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Line, &IDX, &Y)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &[]),
            ConfigError::LengthMismatch
        );
    }

    #[test]
    fn category_chart_line_length_must_equal_labels() {
        let (x4, y4) = ([0.0, 1.0, 2.0, 3.0], [1.0f32, 2.0, 3.0, 4.0]);
        for sr in [
            [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Line, &X, &Y)],
            [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Line, &x4, &y4)],
        ] {
            assert_eq!(
                err(&ChartConfig::default(), &sr, &NAMES),
                ConfigError::LengthMismatch
            );
        }
        // a bar series too
        let sr = [s(SeriesKind::Bar, &X, &Y), s(SeriesKind::Line, &IDX, &V)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &NAMES),
            ConfigError::LengthMismatch
        );
        // a line whose x is shorter than its values would be misdrawn
        let sr = [s(SeriesKind::Line, &X, &V)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &NAMES),
            ConfigError::LengthMismatch
        );
    }

    #[test]
    fn too_many_labels_is_too_many_items() {
        let n = crate::limits::MAX_LABELS + 1;
        let names: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let y = vec![1.0f32; n];
        let sr = [s(SeriesKind::Bar, &x, &y), s(SeriesKind::Line, &x, &y)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &labels),
            ConfigError::TooManyItems
        );
    }

    #[test]
    fn too_many_labels_wins_over_a_length_mismatch() {
        let n = crate::limits::MAX_LABELS + 1;
        let names: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let sr = [s(SeriesKind::Line, &X, &Y)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &labels),
            ConfigError::TooManyItems
        );
    }

    #[test]
    fn point_budget_covers_every_series() {
        let cfg = ChartConfig {
            max_points: 3,
            ..Default::default()
        };
        let sr = [s(SeriesKind::Bar, &X, &Y), s(SeriesKind::Line, &X, &Y)];
        assert_eq!(err(&cfg, &sr, &[]), ConfigError::TooManyItems);
        let cfg = ChartConfig {
            max_points: 4,
            ..Default::default()
        };
        assert!(run(&cfg, &sr, &[]).0.is_ok());
    }

    #[test]
    fn bar_x_mismatch_holds_when_prevalidated() {
        let (a, b) = ([0.0, 1.0, 2.0], [0.0, 1.0, 3.0]);
        let sr = [s(SeriesKind::Bar, &a, &V), s(SeriesKind::Bar, &b, &V)];
        let (mut bl, mut lg) = (Builder::new(), Builder::new());
        let r = build(
            &ChartConfig::default(),
            &sr,
            &[],
            true,
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut bl,
            &mut lg,
        );
        assert_eq!(r.unwrap_err(), ConfigError::BarXMismatch);
    }

    #[test]
    fn prevalidated_skips_the_x_scans() {
        let bad = [1.0, 0.0];
        let sr = [s(SeriesKind::Bar, &bad, &Y), s(SeriesKind::Bar, &bad, &Y)];
        let cfg = ChartConfig::default();
        assert_eq!(
            run_pre(&cfg, &sr, &[], false).0.unwrap_err(),
            ConfigError::UnsortedX
        );
        assert!(run_pre(&cfg, &sr, &[], true).0.is_ok());
        // the shared-x compare is cheap and stays on
        let other = [0.0, 3.0];
        let sr = [s(SeriesKind::Bar, &X, &Y), s(SeriesKind::Bar, &other, &Y)];
        assert_eq!(
            run_pre(&cfg, &sr, &[], false).0.unwrap_err(),
            ConfigError::BarXMismatch
        );
        assert_eq!(
            run_pre(&cfg, &sr, &[], true).0.unwrap_err(),
            ConfigError::BarXMismatch
        );
        // lengths are config, checked either way
        let sr = [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Bar, &X, &Y)];
        assert_eq!(
            run_pre(&cfg, &sr, &[], true).0.unwrap_err(),
            ConfigError::LengthMismatch
        );
    }

    #[test]
    fn unsorted_line_x_is_found_on_a_category_chart() {
        let bad = [1.0, 0.0, 2.0];
        let sr = [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Line, &bad, &V)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &NAMES),
            ConfigError::UnsortedX
        );
    }

    #[test]
    fn grouped_bars_one_nan_keeps_the_other_bar() {
        let b = [3.0f32, f32::NAN, 4.0];
        let sr = [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Bar, &IDX, &b)];
        let (r, bytes, _) = run(&ChartConfig::default(), &sr, &NAMES);
        let m = mixed(r);
        let f = fills(&bytes);
        assert_eq!(f.len(), 5);
        assert_ne!(decode(&bytes).unwrap().header.flags & FLAG_HAD_GAPS, 0);
        let at = |k: usize| m.x.map(group_rect(1.0, 1.0, k, 2).0) as f32;
        assert!(f.iter().any(|p| (p.0 - at(0)).abs() < 1e-3));
        assert!(!f.iter().any(|p| (p.0 - at(1)).abs() < 1e-3));
    }

    #[test]
    fn grouped_bars_are_side_by_side() {
        let sr = [s(SeriesKind::Bar, &IDX, &V), s(SeriesKind::Bar, &IDX, &V)];
        let (r, bytes, _) = run(&ChartConfig::default(), &sr, &NAMES);
        let m = mixed(r);
        let f = fills(&bytes);
        assert_eq!(f.len(), 6);
        let (a, b) = (f[0], f[3]); // position 0 of each series
        assert!((a.0 + a.1 - b.0).abs() < 1e-3);
        let slot_px = (m.x.map(1.0) - m.x.map(0.0)).abs() as f32;
        assert!(((a.1 + b.1) - 0.8 * slot_px).abs() < 1e-3);
    }

    #[test]
    fn too_many_bars_with_lines_is_too_many_items() {
        let n = crate::limits::MAX_BARS - 10;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let y = vec![1.0f32; n];
        // bars across series
        let sr = [s(SeriesKind::Bar, &x, &y), s(SeriesKind::Bar, &x, &y)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &[]),
            ConfigError::TooManyItems
        );
        // room is kept for the line
        let sr = [s(SeriesKind::Bar, &x, &y), s(SeriesKind::Line, &x, &y)];
        assert_eq!(
            err(&ChartConfig::default(), &sr, &[]),
            ConfigError::TooManyItems
        );
        // a window with few bars is fine
        let cfg = ChartConfig {
            x_domain: Some((0.0, 100.0)),
            ..Default::default()
        };
        let (r, bytes, _) = run(&cfg, &sr, &[]);
        mixed(r);
        assert_eq!(decode(&bytes).unwrap().header.flags & FLAG_DROPPED_OPS, 0);
    }

    #[test]
    fn error_16_is_reserved() {
        assert_eq!(ConfigError::BarSeriesUnsupported.code(), 16);
        let cfg = ChartConfig::default();
        let sr = [bar(), line()];
        assert!(run(&cfg, &sr, &[]).0.is_ok());
        assert_eq!(
            validate_lines(&cfg, &sr),
            Err(ConfigError::BarSeriesUnsupported)
        );
        let (mut b, mut l) = (Builder::new(), Builder::new());
        let m = FixedWidth::default();
        let mut sc = LineScratch::default();
        assert_eq!(
            crate::layout::line::build_lines(&cfg, &sr, &m, &mut sc, &mut b).unwrap_err(),
            ConfigError::BarSeriesUnsupported
        );
        assert_eq!(
            build_chart(&cfg, &sr, &m, &mut sc, &mut b, &mut l).unwrap_err(),
            ConfigError::BarSeriesUnsupported
        );
    }

    #[test]
    fn hidden_series_do_not_shift_the_group() {
        let sr = [
            s(SeriesKind::Bar, &IDX, &V),
            Series {
                visible: false,
                ..s(SeriesKind::Bar, &IDX, &V)
            },
            s(SeriesKind::Bar, &IDX, &V),
        ];
        let (r, bytes, _) = run(&ChartConfig::default(), &sr, &NAMES);
        let m = mixed(r);
        let f = fills(&bytes);
        assert_eq!(f.len(), 6);
        let at = |k: usize| m.x.map(group_rect(0.0, 1.0, k, 3).0) as f32;
        assert!((f[0].0 - at(0)).abs() < 1e-3);
        assert!((f[3].0 - at(2)).abs() < 1e-3);
    }

    #[test]
    fn first_bar_series_hidden_still_gives_the_shared_x() {
        let sr = [
            Series {
                visible: false,
                ..s(SeriesKind::Bar, &X, &Y)
            },
            s(SeriesKind::Bar, &IDX, &V),
        ];
        // the hidden series is never drawn, so it may differ
        let (r, bytes, _) = run(&ChartConfig::default(), &sr, &[]);
        mixed(r);
        assert_eq!(fills(&bytes).len(), 3);
    }

    proptest::proptest! {
        /// Any mix of lines and bars with any visibility never panics, and what it writes decodes.
        /// A chart of lines that are all shown is what `build_chart` writes.
        #[test]
        fn any_mask_is_total(
            kinds in proptest::collection::vec(proptest::bool::ANY, 0..6),
            shown in proptest::collection::vec(proptest::bool::ANY, 6),
            all_hidden in proptest::bool::ANY,
            legend in proptest::bool::ANY,
            labelled in proptest::bool::ANY,
        ) {
            let sr: Vec<Series> = kinds
                .iter()
                .zip(&shown)
                .map(|(&bar, &on)| Series {
                    visible: on && !all_hidden,
                    ..s(if bar { SeriesKind::Bar } else { SeriesKind::Line }, &X, &Y)
                })
                .collect();
            let cfg = ChartConfig {
                legend: legend.then(Legend::default),
                ..Default::default()
            };
            let labels: &[&str] = if labelled { &["a", "b"] } else { &[] };
            let (r, b, l) = run(&cfg, &sr, labels);
            if r.is_ok() {
                proptest::prop_assert!(crate::dl::decode(&b).is_ok());
                proptest::prop_assert!(crate::dl::decode(&l).is_ok());
            }
            // shown lines only: the same bytes as the line route on its own
            let lines: Vec<Series> = sr.iter().filter(|s| s.kind == SeriesKind::Line).cloned().collect();
            if !lines.is_empty() && lines.len() == sr.len() && lines.iter().all(|s| s.visible) && !labelled {
                let (r, b, l) = run(&cfg, &lines, &[]);
                proptest::prop_assert!(r.is_ok());
                proptest::prop_assert_eq!((b, l), reference(&cfg, &lines));
            }
        }
    }

    fn area<'a>(y: &'a [f32]) -> Series<'a> {
        s(SeriesKind::Area, &X, y)
    }

    fn drawn_ops(cfg: &ChartConfig, series: &[Series]) -> Vec<crate::dl::Op> {
        let (r, bytes, _) = run(cfg, series, &[]);
        r.unwrap();
        crate::dl::decode(&bytes).unwrap().ops
    }

    /// The plot's top and bottom, and the base y of the first polygon (its last two points).
    fn plot_and_base(ops: &[crate::dl::Op]) -> (f32, f32, f32) {
        use crate::dl::Op;
        let (top, bottom) = ops
            .iter()
            .find_map(|o| match *o {
                Op::ClipRect { y, h, .. } => Some((y, y + h)),
                _ => None,
            })
            .expect("a plot clip");
        let base = ops
            .iter()
            .find_map(|o| match o {
                Op::Polygon { points, .. } => points.last().copied(),
                _ => None,
            })
            .expect("a polygon");
        (top, bottom, base)
    }

    fn shapes(ops: &[crate::dl::Op]) -> Vec<&'static str> {
        use crate::dl::Op;
        ops.iter()
            .filter_map(|o| match o {
                Op::Polygon { .. } => Some("fill"),
                Op::Polyline { .. } => Some("line"),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn area_fill_ends_at_zero() {
        let ops = drawn_ops(&ChartConfig::default(), &[area(&[-5.0, 5.0])]);
        let (top, bottom, base) = plot_and_base(&ops);
        // the data is symmetric about zero, so zero is the middle of the plot
        assert!(
            (base - (top + bottom) / 2.0).abs() < 0.5,
            "{top} {base} {bottom}"
        );
        assert_eq!(shapes(&ops), ["fill", "line"]);
    }

    #[test]
    fn area_fill_uses_a_quarter_of_the_alpha() {
        let ops = drawn_ops(&ChartConfig::default(), &[area(&Y)]);
        let fill = ops.iter().find_map(|o| match o {
            crate::dl::Op::Polygon { rgba, .. } => Some(*rgba),
            _ => None,
        });
        assert_eq!(fill, Some((PALETTE[0] & !0xFF) | 0x3F));
    }

    #[test]
    fn area_above_zero_fills_to_the_bottom_edge() {
        let (_, bottom, base) =
            plot_and_base(&drawn_ops(&ChartConfig::default(), &[area(&[3.0, 4.0])]));
        assert_eq!(base, bottom);
    }

    #[test]
    fn area_below_zero_fills_to_the_top_edge() {
        let (top, _, base) =
            plot_and_base(&drawn_ops(&ChartConfig::default(), &[area(&[-4.0, -3.0])]));
        assert_eq!(base, top);
    }

    #[test]
    fn area_stays_inside_the_plot_with_a_fixed_range() {
        let cfg = ChartConfig {
            y_domain: Some((2.0, 3.0)),
            ..Default::default()
        };
        let ops = drawn_ops(&cfg, &[area(&[1.0, 10.0])]);
        let (_, bottom, base) = plot_and_base(&ops);
        assert_eq!(base, bottom);
        let at = |f: fn(&crate::dl::Op) -> bool| ops.iter().position(f).unwrap();
        let fill = at(|o| matches!(o, crate::dl::Op::Polygon { .. }));
        assert!(at(|o| matches!(o, crate::dl::Op::ClipRect { .. })) < fill);
        assert!(fill < at(|o| matches!(o, crate::dl::Op::Restore)));
    }

    #[test]
    fn each_area_is_filled_then_stroked_and_lines_are_not_filled() {
        let cfg = ChartConfig::default();
        assert_eq!(
            shapes(&drawn_ops(&cfg, &[area(&Y), line()])),
            ["fill", "line", "line"]
        );
        assert_eq!(
            shapes(&drawn_ops(&cfg, &[line(), line()])),
            ["line", "line"]
        );
    }

    #[test]
    fn a_hidden_area_draws_nothing_and_leaves_the_y_range() {
        let cfg = ChartConfig::default();
        let mut tall = area(&[-1000.0, 1000.0]);
        tall.visible = false;
        assert_eq!(drawn_ops(&cfg, &[line(), tall]), drawn_ops(&cfg, &[line()]));
    }

    #[test]
    fn areas_count_twice_in_the_mixed_budget() {
        let n = 300_000;
        let x: Vec<f64> = (0..n).map(f64::from).collect();
        let y = vec![1.0_f32; n as usize];
        let cfg = ChartConfig {
            width: 16_384.0,
            ..Default::default()
        };
        let chart = |kind| {
            let mut all = vec![s(SeriesKind::Bar, &x, &y)];
            all.extend((0..10).map(|_| s(kind, &X, &Y)));
            run(&cfg, &all, &[]).0
        };
        // 524,288 - 10 * 16,384 holds the bars; 524,288 - 20 * 16,384 does not
        assert!(chart(SeriesKind::Line).is_ok());
        assert!(matches!(
            chart(SeriesKind::Area),
            Err(ConfigError::TooManyItems)
        ));
    }

    #[test]
    fn areas_too_big_for_the_list_are_refused_not_half_drawn() {
        let x: Vec<f64> = (0..200_000).map(f64::from).collect();
        let y: Vec<f32> = (0..200_000).map(|i| ((i * 37) % 101) as f32).collect();
        let cfg = ChartConfig {
            width: 16_384.0,
            mode: crate::downsample::LineMode::M4,
            ..Default::default()
        };
        let all: Vec<Series> = (0..17).map(|_| s(SeriesKind::Area, &x, &y)).collect();
        let (r, bytes, _) = run(&cfg, &all, &[]);
        assert!(matches!(r, Err(ConfigError::TooManyItems)));
        assert!(crate::dl::decode(&bytes).unwrap().ops.is_empty());
    }
}
