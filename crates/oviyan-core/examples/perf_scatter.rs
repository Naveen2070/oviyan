//! Perf guard for scatter layout. Run in release:
//! `cargo run --release -p oviyan-core --example perf_scatter` (an optional argument sets the point
//! count). Times `chart::build` at 1000 x 600 with x in no order: the whole data, then a window of
//! a tenth of it. Fails when a p95 of the 1M default passes 16 ms.

use oviyan_core::Xs;
use oviyan_core::dl::Builder;
use oviyan_core::layout::chart::build;
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Series, SeriesKind};
use oviyan_core::text::FixedWidth;
use std::time::Instant;

const DEFAULT_N: usize = 1_000_000;
const RUNS: usize = 200;

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(DEFAULT_N);
    // two unrelated scrambles, so the points fill the plot and neighbours in memory are far apart
    let x: Vec<f64> = (0..n)
        .map(|i| (i.wrapping_mul(7919) % 100_003) as f64)
        .collect();
    let y: Vec<f32> = (0..n)
        .map(|i| (i.wrapping_mul(104_729) % 99_991) as f32)
        .collect();
    let series = [Series {
        x: Xs::Slice(&x),
        y: &y,
        pyr: None,
        rgba: None,
        name: "",
        visible: true,
        kind: SeriesKind::Scatter,
        axis: 0,
        candles: None,
        heat: None,
        pie: None,
    }];
    let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
    let m = FixedWidth::default();
    let mut worst = 0.0_f64;
    for (name, x_domain) in [("whole", None), ("tenth", Some((45_000.0, 55_000.0)))] {
        let cfg = ChartConfig {
            width: 1000.0,
            height: 600.0,
            x_domain,
            ..Default::default()
        };
        let mut t: Vec<f64> = (0..RUNS)
            .map(|_| {
                let t0 = Instant::now();
                build(&cfg, &series, &[], true, &m, &mut s, &mut b, &mut l).unwrap();
                std::hint::black_box(b.finish().bytes.len());
                t0.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        t.sort_by(f64::total_cmp);
        let p95 = t[RUNS * 95 / 100];
        worst = worst.max(p95);
        println!(
            "{name:<6} p50 {:.3} ms  p95 {p95:.3} ms  list {} bytes",
            t[RUNS / 2],
            b.finish().bytes.len()
        );
    }
    println!(
        "{n} points, {RUNS} runs; target p95 <= 16 ms: {}",
        if worst <= 16.0 { "PASS" } else { "FAIL" }
    );
    if n == DEFAULT_N && worst > 16.0 {
        std::process::exit(1);
    }
}
