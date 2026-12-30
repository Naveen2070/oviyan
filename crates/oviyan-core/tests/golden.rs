#[macro_use]
mod common;

use oviyan_core::Xs;
use oviyan_core::dl::Builder;
use oviyan_core::dl::ops::{FLAG_CLAMPED, HAlign, VAlign};
use oviyan_core::downsample::{LineMode, Pyramid};
use oviyan_core::layout::bar::{Bars, build_bar};
use oviyan_core::layout::hit::{HitFrame, HitMode, hit_test, overlay};
use oviyan_core::layout::legend::build_chart;
use oviyan_core::layout::line::{LineScratch, build_line, build_lines};
use oviyan_core::layout::{
    ChartConfig, Legend, LegendLayout, LegendPosition, Series, SeriesKind, Side, TimeAxis, YAxis,
    candle::{CandleData, Candles},
};
use oviyan_core::text::FixedWidth;
use std::rc::Rc;

/// One of each op plus a gap split, a single-point run, a set flag, negative zero and non-ASCII
/// text with escapes.
#[test]
fn synthetic() {
    let mut b = Builder::new();
    b.reset(400.0, 300.0, 2.0);
    b.set_flag(FLAG_CLAMPED);
    b.clip_rect(40.0, 10.0, 350.0, 260.0);
    b.fill_rect(40.0, 10.0, 350.0, 260.0, 4.0, 0xF7FAFCFF);
    b.line(40.0, 270.0, 390.0, 270.0, 1.0, 0x4A5568FF, 0);
    let pts = [
        40.0,
        200.0,
        80.0,
        150.5,
        120.0,
        f32::NAN,
        160.0,
        90.25,
        200.0,
        -0.0,
        240.0,
        120.0,
    ];
    b.polyline_runs(&pts, &[5], 1.5, 0x2C5282FF, 0);
    b.text(
        215.0,
        290.0,
        12.0,
        0x1A202CFF,
        1,
        HAlign::Center,
        VAlign::Top,
        "மார்ச்",
    );
    b.text(
        35.0,
        200.0,
        11.0,
        0x1A202CFF,
        0,
        HAlign::Right,
        VAlign::Middle,
        "tab\there \"q\"",
    );
    b.restore();
    assert_golden!("synthetic", b.finish().to_owned());
}

/// Integer-only data so every platform rounds the same.
fn series(n: usize) -> (Vec<f64>, Vec<f32>) {
    (0..n).map(|i| (i as f64, ((i * 37) % 101) as f32)).unzip()
}

fn line_chart(cfg: &ChartConfig, x: &[f64], y: &[f32]) -> Vec<u8> {
    let (mut b, mut s) = (Builder::new(), LineScratch::default());
    let pyr = Pyramid::new(y);
    build_line(
        cfg,
        x,
        y,
        Some(&pyr),
        &FixedWidth::default(),
        &mut s,
        &mut b,
    )
    .unwrap();
    b.finish().to_owned()
}

fn small(dpr: f32) -> ChartConfig {
    ChartConfig {
        width: 320.0,
        height: 180.0,
        dpr,
        ..Default::default()
    }
}

#[test]
fn line_basic() {
    let (x, y) = series(20);
    assert_golden!("line_basic", line_chart(&small(1.0), &x, &y));
}

/// A window of a long series: x_domain narrows the view, y fits the visible points. `libm::sin`
/// is pure Rust, so every platform gets the same values.
#[test]
fn line_zoomed() {
    let x: Vec<f64> = (0..10_000).map(|i| i as f64).collect();
    let y: Vec<f32> = (0..10_000)
        .map(|i| (50.0 + 40.0 * libm::sin(i as f64 / 200.0)) as f32)
        .collect();
    let cfg = ChartConfig {
        width: 640.0,
        height: 360.0,
        x_domain: Some((4500.0, 5500.0)),
        ..Default::default()
    };
    assert_golden!("line_zoomed", line_chart(&cfg, &x, &y));
}

fn time_chart(axis: TimeAxis, x: &[f64], y: &[f32]) -> Vec<u8> {
    let cfg = ChartConfig {
        x_time: Some(axis),
        ..small(1.0)
    };
    line_chart(&cfg, x, y)
}

#[test]
fn time_utc() {
    let x: Vec<f64> = (0..8).map(|i| common::iso(2026, 1, 1 + i, 0, 0)).collect();
    let y = [0.0, 2.0, 1.0, 3.0, 2.0, 4.0, 3.0, 5.0];
    assert_golden!("time_utc", time_chart(TimeAxis::utc(), &x, &y));
}

#[test]
fn time_fixed_ist() {
    let start = common::iso(2026, 5, 31, 18, 30);
    let x: Vec<f64> = (0..7)
        .map(|i| start + f64::from(i) * 6.0 * 3_600_000.0)
        .collect();
    let y = [0.0, 2.0, 1.0, 3.0, 2.0, 4.0, 3.0];
    let axis = TimeAxis {
        offsets: Rc::new(common::IST_TABLE),
        formatter: None,
    };
    assert_golden!("time_fixed_ist", time_chart(axis, &x, &y));
}

#[test]
fn line_gap() {
    let (x, mut y) = series(20);
    y[10] = f32::NAN;
    assert_golden!("line_gap", line_chart(&small(1.0), &x, &y));
}

#[test]
fn line_dpr2() {
    let (x, y) = series(20);
    assert_golden!("line_dpr2", line_chart(&small(2.0), &x, &y));
}

#[test]
fn line_empty() {
    assert_golden!("line_empty", line_chart(&small(1.0), &[], &[]));
}

#[test]
fn line_m4() {
    let (x, y) = series(2000);
    let cfg = ChartConfig {
        width: 220.0,
        height: 120.0,
        mode: LineMode::M4,
        ..Default::default()
    };
    assert_golden!("line_m4", line_chart(&cfg, &x, &y));
}

/// A series without its own colour, so it takes the palette colour of its index.
fn plain<'a>(x: &'a [f64], y: &'a [f32]) -> Series<'a> {
    Series {
        x: oviyan_core::Xs::Slice(x),
        y,
        pyr: None,
        rgba: None,
        name: "",
        visible: true,
        kind: SeriesKind::Line,
        axis: 0,
        candles: None,
        heat: None,
        pie: None,
    }
}

fn lines_chart(series: &[Series]) -> Vec<u8> {
    let (mut b, mut s) = (Builder::new(), LineScratch::default());
    build_lines(&small(1.0), series, &FixedWidth::default(), &mut s, &mut b).unwrap();
    b.finish().to_owned()
}

#[test]
fn line_two_series() {
    let (ax, ay) = (vec![0.0, 500.0, 999.0], vec![10.0, 90.0, 20.0]);
    let (bx, by) = series(1000);
    let out = lines_chart(&[plain(&ax, &ay), plain(&bx, &by)]);
    assert_golden!("line_two_series", out);
}

/// A gap in the first series, a second one over a later x range, and a hidden third whose values
/// must not reach the axes.
#[test]
fn line_two_series_gap() {
    let (ax, mut ay) = series(20);
    ay[10] = f32::NAN;
    let bx: Vec<f64> = (5..25).map(f64::from).collect();
    let by: Vec<f32> = (0..20u16).map(|i| f32::from((i * 13) % 50 + 60)).collect();
    let (cx, cy) = (vec![0.0, 40.0], vec![1000.0, 1000.0]);
    let hidden = Series {
        visible: false,
        ..plain(&cx, &cy)
    };
    let out = lines_chart(&[plain(&ax, &ay), plain(&bx, &by), hidden]);
    assert_golden!("line_two_series_gap", out);
}

/// Four integer series of different ranges, series `i` on axis `i`.
fn axis_data() -> [(Vec<f64>, Vec<f32>); 4] {
    let make = |base: u16, scale: u16| -> (Vec<f64>, Vec<f32>) {
        (0..20u16)
            .map(|i| (f64::from(i), f32::from(base + (i * 7) % 11 * scale)))
            .unzip()
    };
    [make(220, 2), make(1, 1), make(30, 3), make(200, 90)]
}

fn axis(side: Side, unit: &str) -> YAxis {
    YAxis {
        side,
        unit: unit.into(),
        ..Default::default()
    }
}

/// One series on each of `cfg.y_axes`.
fn axes_chart(cfg: &ChartConfig) -> Vec<u8> {
    let data = axis_data();
    let all: Vec<Series> = data
        .iter()
        .take(cfg.y_axes.len())
        .zip(0u8..)
        .map(|((x, y), axis)| Series {
            axis,
            ..plain(x, y)
        })
        .collect();
    let (mut b, mut s) = (Builder::new(), LineScratch::default());
    build_lines(cfg, &all, &FixedWidth::default(), &mut s, &mut b).unwrap();
    b.finish().to_owned()
}

#[test]
fn line_axes_two() {
    let cfg = ChartConfig {
        y_axes: vec![axis(Side::Left, "V"), axis(Side::Right, "A")],
        ..small(1.0)
    };
    assert_golden!("line_axes_two", axes_chart(&cfg));
}

#[test]
fn line_axes_four() {
    let sides = [Side::Left, Side::Right, Side::Left, Side::Right];
    let cfg = ChartConfig {
        width: 480.0,
        y_axes: sides.iter().map(|&s| axis(s, "")).collect(),
        ..small(1.0)
    };
    assert_golden!("line_axes_four", axes_chart(&cfg));
}

#[test]
fn line_axes_ends() {
    let fixed = YAxis {
        min: Some(0.0),
        max: Some(12.0),
        ..axis(Side::Right, "")
    };
    let cfg = ChartConfig {
        y_axes: vec![axis(Side::Left, ""), fixed],
        ..small(1.0)
    };
    assert_golden!("line_axes_ends", axes_chart(&cfg));
}

#[test]
fn line_axes_units() {
    let cfg = ChartConfig {
        y_axes: vec![axis(Side::Left, "V"), axis(Side::Right, "\u{b0}C")],
        color_units: true,
        ..small(1.0)
    };
    assert_golden!("line_axes_units", axes_chart(&cfg));
}

/// The legend's own list for series with these names, series `i` on axis `i` where axes are
/// listed.
fn legend_list(cfg: ChartConfig, legend: Legend, names: &[&str]) -> Vec<u8> {
    legend_list_hidden(cfg, legend, names, &[])
}

/// [`legend_list`] with the series at the indexes in `hidden` not visible.
fn legend_list_hidden(
    cfg: ChartConfig,
    legend: Legend,
    names: &[&str],
    hidden: &[usize],
) -> Vec<u8> {
    let cfg = ChartConfig {
        legend: Some(legend),
        ..cfg
    };
    let (x, y) = series(20);
    let all: Vec<Series> = names
        .iter()
        .zip(0u8..)
        .map(|(&name, i)| Series {
            name,
            axis: if cfg.y_axes.is_empty() { 0 } else { i },
            visible: !hidden.contains(&usize::from(i)),
            ..plain(&x, &y)
        })
        .collect();
    let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
    build_chart(&cfg, &all, &FixedWidth::default(), &mut s, &mut b, &mut l).unwrap();
    l.finish().to_owned()
}

const SIX: [&str; 6] = ["Phase L1", "Phase L2", "Phase L3", "Neutral", "", "Earth"];

#[test]
fn legend_grid() {
    assert_golden!(
        "legend_grid",
        legend_list(small(1.0), Legend::default(), &SIX)
    );
}

#[test]
fn legend_line() {
    let line = Legend {
        layout: LegendLayout::Line,
        ..Default::default()
    };
    assert_golden!("legend_line", legend_list(small(1.0), line, &SIX));
}

#[test]
fn legend_side() {
    let right = Legend {
        position: LegendPosition::Right,
        ..Default::default()
    };
    let out = legend_list(small(1.0), right, &["Supply", "", "Return"]);
    assert_golden!("legend_side", out);
}

#[test]
fn legend_grid_hidden() {
    let out = legend_list_hidden(small(1.0), Legend::default(), &SIX, &[1, 4]);
    assert_golden!("legend_grid_hidden", out);
}

#[test]
fn legend_line_hidden() {
    let line = Legend {
        layout: LegendLayout::Line,
        ..Default::default()
    };
    assert_golden!(
        "legend_line_hidden",
        legend_list_hidden(small(1.0), line, &SIX, &[2])
    );
}

#[test]
fn legend_side_hidden() {
    let right = Legend {
        position: LegendPosition::Right,
        ..Default::default()
    };
    let out = legend_list_hidden(small(1.0), right, &["Supply", "", "Return"], &[0]);
    assert_golden!("legend_side_hidden", out);
}

#[test]
fn legend_units() {
    let cfg = ChartConfig {
        y_axes: vec![axis(Side::Left, "V"), axis(Side::Right, "\u{b0}C")],
        ..small(1.0)
    };
    let left = Legend {
        position: LegendPosition::Left,
        ..Default::default()
    };
    let names = ["Supply", "Temperature of the second motor winding"];
    assert_golden!("legend_units", legend_list(cfg, left, &names));
}

fn bar_chart(labels: &[&str], values: &[f32]) -> Vec<u8> {
    bar_chart_x(labels, &[], values)
}

fn bar_chart_x(labels: &[&str], x: &[f64], values: &[f32]) -> Vec<u8> {
    bar_chart_window(None, labels, x, values)
}

fn bar_chart_window(
    window: Option<(f64, f64)>,
    labels: &[&str],
    x: &[f64],
    values: &[f32],
) -> Vec<u8> {
    let mut b = Builder::new();
    build_bar(
        &ChartConfig {
            x_domain: window,
            ..small(1.0)
        },
        &Bars { labels, x, values },
        &FixedWidth::default(),
        &mut b,
    )
    .unwrap();
    b.finish().to_owned()
}

#[test]
fn bar_basic() {
    let out = bar_chart(&["a", "b", "c", "d", "e"], &[3.0, 7.0, 5.0, 9.0, 1.0]);
    assert_golden!("bar_basic", out);
}

#[test]
fn bar_negative() {
    let out = bar_chart(&["a", "b", "c", "d"], &[-3.0, 4.0, -1.0, 6.0]);
    assert_golden!("bar_negative", out);
}

#[test]
fn bar_numeric() {
    let out = bar_chart_x(&[], &[0.0, 1.0, 4.0, 5.0, 9.0], &[3.0, 7.0, 5.0, 9.0, 1.0]);
    assert_golden!("bar_numeric", out);
}

/// A window of the `bar_numeric` bars: the bar at 4 is out, the one at 5 is cut by the left edge
/// and stops at the plot, the one at 9 is whole, and y fits the two that show.
#[test]
fn bar_zoomed() {
    let out = bar_chart_window(
        Some((4.9, 9.5)),
        &[],
        &[0.0, 1.0, 4.0, 5.0, 9.0],
        &[3.0, 7.0, 5.0, 9.0, 1.0],
    );
    assert_golden!("bar_zoomed", out);
}

// mixed charts: bars drawn first, then the lines, on one frame

fn mixed_chart(cfg: &ChartConfig, series: &[Series], labels: &[&str]) -> Vec<u8> {
    let (mut b, mut l) = (Builder::new(), Builder::new());
    let laid = oviyan_core::layout::chart::build(
        cfg,
        series,
        labels,
        false,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    assert!(matches!(laid, oviyan_core::layout::chart::Laid::Mixed(_)));
    b.finish().to_owned()
}

fn part<'a>(kind: SeriesKind, x: &'a [f64], y: &'a [f32]) -> Series<'a> {
    Series {
        x: oviyan_core::Xs::Slice(x),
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

const REVENUE: [f32; 5] = [30.0, 70.0, 50.0, 90.0, 10.0];
const TREND: [f32; 5] = [40.0, 45.0, 60.0, 55.0, 80.0];
const INDEX: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];
const MONTHS: [&str; 5] = ["Jan", "Feb", "Mar", "Apr", "May"];

/// Revenue bars and a trend line on a category axis.
#[test]
fn mixed_basic() {
    let s = [
        part(SeriesKind::Bar, &INDEX, &REVENUE),
        part(SeriesKind::Line, &INDEX, &TREND),
    ];
    assert_golden!("mixed_basic", mixed_chart(&small(1.0), &s, &MONTHS));
}

/// The same chart in a window: bars 1 to 3 show, bar 0 and 4 are cut or out, y fits what shows.
#[test]
fn mixed_zoomed() {
    let s = [
        part(SeriesKind::Bar, &INDEX, &REVENUE),
        part(SeriesKind::Line, &INDEX, &TREND),
    ];
    let cfg = ChartConfig {
        x_domain: Some((0.7, 3.3)),
        ..small(1.0)
    };
    assert_golden!("mixed_zoomed", mixed_chart(&cfg, &s, &MONTHS));
}

/// Bars on the left axis, a line with its own unit on the right; rows are shared and 0 is a row.
#[test]
fn mixed_two_axes() {
    let rate = [0.1f32, 0.4, 0.2, 0.5, 0.3];
    let s = [
        part(SeriesKind::Bar, &INDEX, &REVENUE),
        Series {
            axis: 1,
            ..part(SeriesKind::Line, &INDEX, &rate)
        },
    ];
    let cfg = ChartConfig {
        y_axes: vec![
            YAxis::default(),
            YAxis {
                unit: "%".into(),
                side: Side::Right,
                ..Default::default()
            },
        ],
        ..small(1.0)
    };
    assert_golden!("mixed_two_axes", mixed_chart(&cfg, &s, &MONTHS));
}

/// Bars on a time axis: three month starts, so the slot is the closest gap (28 days) and every bar
/// sits on its x. (A pair of timestamps one second apart would make the slot one second and the
/// bars invisible: the documented cost of the closest-gap slot.)
#[test]
fn mixed_time() {
    let x = [
        common::iso(2026, 1, 1, 0, 0),
        common::iso(2026, 2, 1, 0, 0),
        common::iso(2026, 3, 1, 0, 0),
    ];
    let y = [4.0f32, 8.0, 6.0];
    let line = [3.0f32, 5.0, 7.0];
    let s = [
        part(SeriesKind::Bar, &x, &y),
        part(SeriesKind::Line, &x, &line),
    ];
    let cfg = ChartConfig {
        x_time: Some(TimeAxis::utc()),
        ..small(1.0)
    };
    assert_golden!("mixed_time", mixed_chart(&cfg, &s, &[]));
}

/// The legend of a chart with bars and a line: a filled bar mark and a thin line mark.
#[test]
fn mixed_legend() {
    assert_golden!("mixed_legend", mixed_legend_list(&[]));
}

/// The same legend with the first bar series hidden: dimmed mark and text, same places.
#[test]
fn mixed_hidden_bar() {
    assert_golden!("mixed_hidden_bar", mixed_legend_list(&[0]));
}

fn mixed_legend_list(hidden: &[usize]) -> Vec<u8> {
    let s = [
        Series {
            name: "Revenue",
            ..part(SeriesKind::Bar, &INDEX, &REVENUE)
        },
        Series {
            name: "Cost",
            ..part(SeriesKind::Bar, &INDEX, &TREND)
        },
        Series {
            name: "Trend",
            ..part(SeriesKind::Line, &INDEX, &TREND)
        },
    ];
    let s: Vec<Series> = s
        .into_iter()
        .enumerate()
        .map(|(i, s)| Series {
            visible: !hidden.contains(&i),
            ..s
        })
        .collect();
    let cfg = ChartConfig {
        legend: Some(Legend::default()),
        ..small(1.0)
    };
    let (mut b, mut l) = (Builder::new(), Builder::new());
    oviyan_core::layout::chart::build(
        &cfg,
        &s,
        &MONTHS,
        false,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    l.finish().to_owned()
}

/// Two bar series on four categories: the bars of one position sit side by side.
#[test]
fn mixed_grouped() {
    let a = [30.0f32, 70.0, 50.0, 90.0];
    let b = [45.0f32, 20.0, 65.0, 35.0];
    let x = [0.0, 1.0, 2.0, 3.0];
    let s = [part(SeriesKind::Bar, &x, &a), part(SeriesKind::Bar, &x, &b)];
    let q = ["Q1", "Q2", "Q3", "Q4"];
    assert_golden!("mixed_grouped", mixed_chart(&small(1.0), &s, &q));
}

// hover overlays: the list a pointer position draws over a chart

fn hover(frame: &HitFrame, s: &[Series], at: (f32, f32), mode: HitMode) -> Vec<u8> {
    let hits = hit_test(frame, s, at.0, at.1, mode);
    let mut b = Builder::new();
    b.reset(320.0, 180.0, 1.0);
    overlay(frame, &hits, mode, &mut b);
    b.finish().to_owned()
}

fn lines_frame(l: &oviyan_core::layout::line::LineLayout) -> HitFrame {
    HitFrame {
        plot: l.plot,
        x: (l.x.d0, l.x.d1),
        y: l.axes.iter().map(|a| (a.y.d0, a.y.d1)).collect(),
        slot: 0.0,
        categories: false,
        dots: Vec::new(),
        candles: Vec::new(),
        heat: None,
        pie: None,
    }
}

fn laid_lines(cfg: &ChartConfig, s: &[Series]) -> HitFrame {
    let mut b = Builder::new();
    let mut scratch = LineScratch::default();
    let l = build_lines(cfg, s, &FixedWidth::default(), &mut scratch, &mut b).unwrap();
    lines_frame(&l)
}

/// Grouped on two lines of different shape: a crosshair, two dots, the nearer one larger.
#[test]
fn hover_line() {
    let (ax, ay) = (vec![0.0, 1.0, 2.0, 3.0], vec![10.0, 40.0, 20.0, 30.0]);
    let by = vec![50.0, 10.0, 60.0, 20.0];
    let s = [plain(&ax, &ay), plain(&ax, &by)];
    let f = laid_lines(&small(1.0), &s);
    let x = f.plot.x + f.plot.w / 3.0; // on x = 1
    assert_golden!(
        "hover_line",
        hover(&f, &s, (x, f.plot.y + f.plot.h / 2.0), HitMode::Grouped)
    );
}

/// Solo on the second of two bar series: one highlighted bar and one dot, no crosshair.
#[test]
fn hover_bar() {
    let other = [20.0f32, 40.0, 30.0, 60.0, 5.0];
    let s = [
        part(SeriesKind::Bar, &INDEX, &REVENUE),
        part(SeriesKind::Bar, &INDEX, &other),
    ];
    let (mut b, mut l) = (Builder::new(), Builder::new());
    let laid = oviyan_core::layout::chart::build(
        &small(1.0),
        &s,
        &MONTHS,
        false,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    let f = mixed_frame(&laid);
    // bar 3 (Apr), right half of its slot, which is bar series 1
    let x = f.plot.x + f.plot.w * (3.5 / 5.0) + f.plot.w / 5.0 * 0.15;
    let y = f.plot.y + f.plot.h / 3.0;
    assert_golden!("hover_bar", hover(&f, &s, (x, y), HitMode::Solo));
}

fn mixed_frame(laid: &oviyan_core::layout::chart::Laid) -> HitFrame {
    let oviyan_core::layout::chart::Laid::Mixed(m) = laid else {
        panic!("not mixed")
    };
    HitFrame {
        plot: m.plot,
        x: (m.x.d0, m.x.d1),
        y: m.axes.iter().map(|a| (a.y.d0, a.y.d1)).collect(),
        slot: m.slot,
        categories: true,
        dots: Vec::new(),
        candles: m.candles.clone(),
        heat: None,
        pie: None,
    }
}

fn mixed_laid(cfg: &ChartConfig, s: &[Series]) -> HitFrame {
    let (mut b, mut l) = (Builder::new(), Builder::new());
    let laid = oviyan_core::layout::chart::build(
        cfg,
        s,
        &MONTHS,
        false,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    mixed_frame(&laid)
}

/// Grouped over a bar and a line: the bar fill, the crosshair on the bar, two dots.
#[test]
fn hover_mixed() {
    let s = [
        part(SeriesKind::Bar, &INDEX, &REVENUE),
        part(SeriesKind::Line, &INDEX, &TREND),
    ];
    let f = mixed_laid(&small(1.0), &s);
    let x = f.plot.x + f.plot.w * 0.5; // bar 2 (Mar)
    assert_golden!(
        "hover_mixed",
        hover(&f, &s, (x, f.plot.y + f.plot.h / 2.0), HitMode::Grouped)
    );
}

/// Two lines on their own axes: each dot is placed on its own y scale.
#[test]
fn hover_two_axes() {
    let cfg = ChartConfig {
        y_axes: vec![axis(Side::Left, "V"), axis(Side::Right, "A")],
        ..small(1.0)
    };
    let data = axis_data();
    let s: Vec<Series> = data
        .iter()
        .take(2)
        .zip(0u8..)
        .map(|((x, y), axis)| Series {
            axis,
            ..plain(x, y)
        })
        .collect();
    let f = laid_lines(&cfg, &s);
    let x = f.plot.x + f.plot.w * 0.5;
    assert_golden!(
        "hover_two_axes",
        hover(&f, &s, (x, f.plot.y + f.plot.h / 2.0), HitMode::Grouped)
    );
}

fn area_chart(ys: &[Vec<f32>]) -> Vec<u8> {
    let x: Vec<f64> = (0..ys[0].len()).map(|i| i as f64).collect();
    let series: Vec<Series> = ys
        .iter()
        .map(|y| Series {
            x: oviyan_core::Xs::Slice(&x),
            y,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Area,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        })
        .collect();
    let (mut b, mut s) = (Builder::new(), LineScratch::default());
    let m = FixedWidth::default();
    build_lines(&small(1.0), &series, &m, &mut s, &mut b).unwrap();
    b.finish().to_owned()
}

/// Two areas that cross zero.
#[test]
fn area_basic() {
    let around = |step: usize| (0..20).map(|i| ((i * step) % 101) as f32 - 50.0).collect();
    assert_golden!("area_basic", area_chart(&[around(37), around(11)]));
}

/// A gap splits the fill; the point left alone by two gaps has a dot and no fill.
#[test]
fn area_gap() {
    let n = f32::NAN;
    let y = vec![1.0, 3.0, n, 4.0, n, 2.0, 5.0];
    assert_golden!("area_gap", area_chart(&[y]));
}

/// Two scatter series with x in no order, and a line over them.
#[test]
fn scatter_basic() {
    let x: Vec<f64> = (0..20).map(|i| f64::from(i * 7 % 20)).collect();
    let around =
        |step: usize| -> Vec<f32> { (0..20).map(|i| ((i * step) % 101) as f32 - 50.0).collect() };
    let (a, b) = (around(37), around(11));
    let line_x = [0.0, 19.0];
    let line_y = [-40.0, 40.0];
    let series = [
        Series {
            x: oviyan_core::Xs::Slice(&x),
            y: &a,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Scatter,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        },
        Series {
            x: oviyan_core::Xs::Slice(&x),
            y: &b,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Scatter,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        },
        Series {
            x: oviyan_core::Xs::Slice(&line_x),
            y: &line_y,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Line,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        },
    ];
    assert_golden!("scatter_basic", mixed_chart(&small(1.0), &series, &[]));
}

#[test]
fn candlestick_basic() {
    // open, high, low, close; the fourth row has no close, so it is a gap
    let rows: [(f32, f32, f32, f32); 6] = [
        (20.0, 26.0, 18.0, 24.0),
        (24.0, 27.0, 21.0, 22.0),
        (22.0, 30.0, 22.0, 29.0),
        (29.0, 31.0, 25.0, f32::NAN),
        (28.0, 29.0, 19.0, 21.0),
        (21.0, 25.0, 20.0, 21.0),
    ];
    let data = CandleData::new(
        rows.iter().map(|r| r.0).collect(),
        rows.iter().map(|r| r.1).collect(),
        rows.iter().map(|r| r.2).collect(),
        rows.iter().map(|r| r.3).collect(),
    )
    .unwrap();
    let x: Vec<f64> = (0..6).map(f64::from).collect();
    let average = [22.0, 23.0, 25.0, 26.0, 24.0, 22.0];
    let series = [
        Series {
            x: Xs::Slice(&x),
            y: data.close(),
            pyr: None,
            rgba: None,
            name: "price",
            visible: true,
            kind: SeriesKind::Candlestick,
            axis: 0,
            candles: Some(Candles {
                data: &data,
                down_rgba: None,
                ohlc: false,
            }),
            heat: None,
            pie: None,
        },
        Series {
            x: Xs::Slice(&x),
            y: &average,
            pyr: None,
            rgba: None,
            name: "average",
            visible: true,
            kind: SeriesKind::Line,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        },
    ];
    assert_golden!("candlestick_basic", mixed_chart(&small(1.0), &series, &[]));
}

#[test]
fn heatmap_basic() {
    use oviyan_core::layout::Legend;
    use oviyan_core::layout::heatmap::{ColorScale, Heat, HeatData};
    // 4 columns x 3 rows; one cell is missing
    let mut values: Vec<f32> = (0..12).map(|i| (i * 7 % 12) as f32).collect();
    values[5] = f32::NAN;
    let data = HeatData::new(values, 4).unwrap();
    let rows = ["Mon", "Tue", "Wed"];
    let series = [Series {
        x: Xs::Slice(&[]),
        y: data.values(),
        pyr: None,
        rgba: None,
        name: "load",
        visible: true,
        kind: SeriesKind::Heatmap,
        axis: 0,
        candles: None,
        heat: Some(Heat {
            data: &data,
            x0: 0.0,
            dx: 1.0,
            row_names: &rows,
            y0: 0.0,
            dy: 1.0,
            scale: ColorScale::default(),
        }),
        pie: None,
    }];
    let cfg = ChartConfig {
        legend: Some(Legend::default()),
        ..small(1.0)
    };
    let (mut b, mut l) = (Builder::new(), Builder::new());
    oviyan_core::layout::chart::build(
        &cfg,
        &series,
        &["00", "06", "12", "18"],
        false,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    assert_golden!("heatmap_basic", b.finish().to_owned());
}

#[test]
fn pie_basic() {
    use oviyan_core::layout::Legend;
    use oviyan_core::layout::pie::Pie;
    // a donut with one slice hidden and two gathered into Other
    let values = [50.0, 40.0, 8.0, 1.0, 1.0];
    let series = [Series {
        x: Xs::Slice(&[]),
        y: &values,
        pyr: None,
        rgba: None,
        name: "supply",
        visible: true,
        kind: SeriesKind::Pie,
        axis: 0,
        candles: None,
        heat: None,
        pie: Some(Pie {
            inner: 0.6,
            hidden: &["Grid"],
        }),
    }];
    let cfg = ChartConfig {
        legend: Some(Legend::default()),
        ..small(1.0)
    };
    let (mut b, mut l) = (Builder::new(), Builder::new());
    oviyan_core::layout::chart::build(
        &cfg,
        &series,
        &["Solar", "Grid", "Diesel", "Wind", "Biogas"],
        false,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    assert_golden!("pie_basic", b.finish().to_owned());
}
