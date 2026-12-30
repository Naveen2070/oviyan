//! Perf guard for hover hit-testing. Run in release:
//! `cargo run --release -p oviyan-core --example perf_hit` (an optional argument sets the point
//! count of the single-series case). One 800x400 plot, 1,000 pointers spread over it, `hit_test`
//! plus `overlay` timed together, grouped and solo. Target: p50 under 0.1 ms at 5M points.

use oviyan_core::dl::Builder;
use oviyan_core::layout::hit::{HitFrame, HitMode, hit_test, overlay};
use oviyan_core::layout::{Rect, Series, SeriesKind};
use std::time::Instant;

const DEFAULT_N: usize = 5_000_000;
const POINTERS: usize = 1_000;

fn series<'a>(x: &'a [f64], y: &'a [f32]) -> Series<'a> {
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

/// p50 and p95 in ms of `hit_test` + `overlay` over the pointers.
fn time(frame: &HitFrame, s: &[Series], mode: HitMode) -> (f64, f64, usize) {
    let mut b = Builder::new();
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let (mut t, mut hits) = (Vec::with_capacity(POINTERS), 0);
    for _ in 0..POINTERS {
        let px = (f64::from(frame.plot.x) + rnd() * f64::from(frame.plot.w)) as f32;
        let py = (f64::from(frame.plot.y) + rnd() * f64::from(frame.plot.h)) as f32;
        let t0 = Instant::now();
        let h = hit_test(frame, s, px, py, mode);
        b.reset(800.0, 400.0, 1.0);
        overlay(frame, &h, mode, &mut b);
        std::hint::black_box(b.finish().bytes.len());
        t.push(t0.elapsed().as_secs_f64() * 1e3);
        hits += h.hits.len();
    }
    t.sort_by(f64::total_cmp);
    (t[POINTERS / 2], t[POINTERS * 95 / 100], hits)
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(DEFAULT_N);
    let plot = Rect {
        x: 40.0,
        y: 10.0,
        w: 740.0,
        h: 350.0,
    };
    let mut worst = 0.0f64;
    for (name, count, points) in [("1 series", 1usize, n), ("8 series", 8, n / 5)] {
        let x: Vec<f64> = (0..points).map(|i| i as f64).collect();
        let y: Vec<f32> = (0..points).map(|i| ((i * 37) % 1009) as f32).collect();
        let s: Vec<Series> = (0..count).map(|_| series(&x, &y)).collect();
        let frame = HitFrame {
            plot,
            x: (0.0, points as f64),
            y: vec![(0.0, 1009.0)],
            slot: 0.0,
            categories: false,
            dots: Vec::new(),
            candles: Vec::new(),
            heat: None,
            pie: None,
        };
        for (mode, label) in [(HitMode::Grouped, "grouped"), (HitMode::Solo, "solo")] {
            let (p50, p95, hits) = time(&frame, &s, mode);
            println!(
                "{name} x {points} points, {label:<7} p50 {p50:.4} ms  p95 {p95:.4} ms  ({hits} hits)"
            );
            worst = worst.max(p50);
        }
    }
    println!(
        "worst p50 {worst:.4} ms; target < 0.1 ms: {}",
        if worst < 0.1 { "PASS" } else { "OVER" }
    );
}
