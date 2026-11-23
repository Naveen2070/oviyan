//! Perf guard for layout at 5M points. Run in release:
//! `cargo run --release -p oviyan-core --example perf_line`
//! Target: build_line_prevalidated with a pyramid, p50 <= 1.5 ms. build_line (which scans x)
//! is printed for contrast.

use oviyan_core::dl::Builder;
use oviyan_core::downsample::Pyramid;
use oviyan_core::layout::line::{build_line, build_line_prevalidated, LineScratch};
use oviyan_core::layout::ChartConfig;
use oviyan_core::text::FixedWidth;
use std::time::Instant;

const N: usize = 5_000_000;
const RUNS: usize = 30;

fn main() {
    let x: Vec<f64> = (0..N).map(|i| i as f64).collect();
    let y: Vec<f32> = (0..N).map(|i| ((i * 37) % 1009) as f32).collect();
    let pyr = Pyramid::new(&y);
    let cfg = ChartConfig::default();
    let m = FixedWidth::default();
    let (mut b, mut s) = (Builder::new(), LineScratch::default());

    let mut p50 = |name: &str, f: &mut dyn FnMut(&mut LineScratch, &mut Builder)| {
        f(&mut s, &mut b); // warm-up
        let mut t: Vec<f64> = (0..RUNS)
            .map(|_| {
                let t0 = Instant::now();
                f(&mut s, &mut b);
                std::hint::black_box(b.finish().bytes.len());
                t0.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        t.sort_by(f64::total_cmp);
        let p50 = t[RUNS / 2];
        println!(
            "{name:<28} p50 {p50:.3} ms  min {:.3}  max {:.3}",
            t[0],
            t[RUNS - 1]
        );
        p50
    };
    let fast = p50("build_line_prevalidated+pyr", &mut |s, b| {
        build_line_prevalidated(&cfg, &x, &y, Some(&pyr), &m, s, b).unwrap();
    });
    p50("build_line+pyr (validates x)", &mut |s, b| {
        build_line(&cfg, &x, &y, Some(&pyr), &m, s, b).unwrap();
    });
    println!(
        "{N} points, {RUNS} runs; target p50 <= 1.5 ms: {}",
        if fast <= 1.5 { "PASS" } else { "FAIL" }
    );
    if fast > 1.5 {
        std::process::exit(1); // usable as a gate in a script
    }
}
