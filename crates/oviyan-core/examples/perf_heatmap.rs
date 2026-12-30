//! Perf guard for heatmap layout and hover. Run in release:
//! `cargo run --release -p oviyan-core --example perf_heatmap`. Two grids: one merged into blocks
//! (1000 x 1000 cells on 1000 x 600) and one drawn cell by cell (700 x 700 on 1920 x 1080). Times
//! `chart::build`, then `hit_test` plus `overlay`. Fails when a p95 passes 16 ms.

use oviyan_core::Xs;
use oviyan_core::dl::Builder;
use oviyan_core::layout::chart::{Laid, build};
use oviyan_core::layout::heatmap::{ColorScale, Heat, HeatData};
use oviyan_core::layout::hit::{HitFrame, HitMode, hit_test, overlay};
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Series, SeriesKind};
use oviyan_core::text::FixedWidth;
use std::time::Instant;

const RUNS: usize = 200;

/// p50 and p95 in ms of `RUNS` calls of `f`.
fn time(mut f: impl FnMut(usize)) -> (f64, f64) {
    let mut t: Vec<f64> = (0..RUNS)
        .map(|i| {
            let t0 = Instant::now();
            f(i);
            t0.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    t.sort_by(f64::total_cmp);
    (t[RUNS / 2], t[RUNS * 95 / 100])
}

fn main() {
    let m = FixedWidth::default();
    let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
    let mut worst = 0.0_f64;
    for (side, width, height) in [(1000, 1000.0, 600.0), (700, 1920.0, 1080.0)] {
        let values: Vec<f32> = (0..side * side)
            .map(|i: usize| (i.wrapping_mul(104_729) % 997) as f32)
            .collect();
        let data = HeatData::new(values, side).unwrap();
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
                row_names: &[],
                y0: 0.0,
                dy: 1.0,
                scale: ColorScale::default(),
            }),
            pie: None,
        }];
        let cfg = ChartConfig {
            width,
            height,
            ..Default::default()
        };
        let mut laid = None;
        let (p50, p95) = time(|_| {
            laid = Some(build(&cfg, &series, &[], false, &m, &mut s, &mut b, &mut l).unwrap());
            std::hint::black_box(b.finish().bytes.len());
        });
        println!(
            "{side} x {side} on {width} x {height}: build p50 {p50:.3} ms  p95 {p95:.3} ms  list {} bytes",
            b.finish().bytes.len()
        );
        worst = worst.max(p95);

        let Some(Laid::Heatmap(h)) = laid else {
            panic!("not a heatmap layout");
        };
        println!("  block {} x {} cells", h.block_cols, h.block_rows);
        let plot = h.plot;
        let frame = HitFrame {
            plot,
            x: (0.0, side as f64),
            y: vec![(0.0, side as f64)],
            slot: 0.0,
            categories: false,
            dots: Vec::new(),
            candles: Vec::new(),
            heat: Some(h),
            pie: None,
        };
        let mut hits = 0;
        let (p50, p95) = time(|i| {
            // a walk over the plot, so blocks are read from all over the grid
            let (fx, fy) = ((i * 37 % RUNS) as f32, (i * 73 % RUNS) as f32);
            let px = plot.x + fx / RUNS as f32 * plot.w;
            let py = plot.y + fy / RUNS as f32 * plot.h;
            let found = hit_test(&frame, &series, px, py, HitMode::Grouped);
            l.reset(width, height, 1.0);
            overlay(&frame, &found, HitMode::Grouped, &mut l);
            std::hint::black_box(l.finish().bytes.len());
            hits += found.hits.len();
        });
        println!("  hover p50 {p50:.4} ms  p95 {p95:.4} ms  ({hits} hits)");
        worst = worst.max(p95);
    }
    println!(
        "{RUNS} runs; target p95 <= 16 ms: {}",
        if worst <= 16.0 { "PASS" } else { "FAIL" }
    );
    if worst > 16.0 {
        std::process::exit(1);
    }
}
