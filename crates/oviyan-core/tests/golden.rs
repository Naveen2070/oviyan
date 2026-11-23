#[macro_use]
mod common;

use oviyan_core::dl::ops::{HAlign, VAlign, FLAG_CLAMPED};
use oviyan_core::dl::{dump, Builder};
use oviyan_core::downsample::{LineMode, Pyramid};
use oviyan_core::layout::bar::{build_bar, Bars};
use oviyan_core::layout::line::{build_line, LineScratch};
use oviyan_core::layout::ChartConfig;
use oviyan_core::text::FixedWidth;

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
    assert_golden!("synthetic", dump(b.finish().bytes).unwrap());
}

/// Integer-only data so every platform rounds the same.
fn series(n: usize) -> (Vec<f64>, Vec<f32>) {
    (0..n).map(|i| (i as f64, ((i * 37) % 101) as f32)).unzip()
}

fn line_chart(cfg: &ChartConfig, x: &[f64], y: &[f32]) -> String {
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
    dump(b.finish().bytes).unwrap()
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

fn bar_chart(labels: &[&str], values: &[f32]) -> String {
    let mut b = Builder::new();
    build_bar(
        &small(1.0),
        &Bars { labels, values },
        &FixedWidth::default(),
        &mut b,
    )
    .unwrap();
    dump(b.finish().bytes).unwrap()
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
