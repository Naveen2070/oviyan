//! Perf guard for candlestick layout. Run in release:
//! `cargo run --release -p oviyan-core --example perf_candle` (an optional argument sets the row
//! count). Times `CandleData::new` once, then `chart::build` at 1000 x 600: the whole data and a
//! window of a tenth of it, with and without long runs of gap rows. Fails when a p95 of the 5M
//! default passes 16 ms.

use oviyan_core::Xs;
use oviyan_core::dl::Builder;
use oviyan_core::layout::candle::{CandleData, Candles};
use oviyan_core::layout::chart::build;
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Series, SeriesKind};
use oviyan_core::text::FixedWidth;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const DEFAULT_N: usize = 5_000_000;
const RUNS: usize = 200;

/// Counts the bytes in use, to report what `CandleData` holds.
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call forwards to `System` with the layout it was given.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// A random-looking walk; with `gaps`, every other block of 100,000 rows is NaN.
fn data(n: usize, gaps: bool) -> CandleData {
    let before = LIVE.load(Relaxed);
    let at = |i: usize| 500.0 + (i.wrapping_mul(104_729) % 997) as f32 * 0.1;
    let column = |f: &dyn Fn(usize) -> f32| -> Vec<f32> {
        (0..n)
            .map(|i| {
                if gaps && (i / 100_000) % 2 == 1 {
                    f32::NAN
                } else {
                    f(i)
                }
            })
            .collect()
    };
    let (open, close) = (column(&at), column(&|i| at(i + 1)));
    let high = column(&|i| at(i).max(at(i + 1)) + 1.0);
    let low = column(&|i| at(i).min(at(i + 1)) - 1.0);
    let t0 = Instant::now();
    let d = CandleData::new(open, high, low, close).unwrap();
    println!(
        "CandleData::new ({}) {:.1} ms, holds {:.1} MB",
        if gaps { "gap runs" } else { "no gaps" },
        t0.elapsed().as_secs_f64() * 1e3,
        (LIVE.load(Relaxed) - before) as f64 / 1e6
    );
    d
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(DEFAULT_N);
    let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
    let m = FixedWidth::default();
    let mut worst = 0.0_f64;
    for gaps in [false, true] {
        let d = data(n, gaps);
        let series = [Series {
            x: Xs::Slice(&x),
            y: d.close(),
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Candlestick,
            axis: 0,
            candles: Some(Candles {
                data: &d,
                down_rgba: None,
                ohlc: false,
            }),
            heat: None,
            pie: None,
        }];
        let whole = n as f64;
        for (name, x_domain) in [
            ("whole", None),
            ("tenth", Some((whole * 0.45, whole * 0.55))),
        ] {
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
                "  {name:<6} p50 {:.3} ms  p95 {p95:.3} ms  list {} bytes",
                t[RUNS / 2],
                b.finish().bytes.len()
            );
        }
    }
    println!(
        "{n} rows, {RUNS} runs; target p95 <= 16 ms: {}",
        if worst <= 16.0 { "PASS" } else { "FAIL" }
    );
    if n == DEFAULT_N && worst > 16.0 {
        std::process::exit(1);
    }
}
