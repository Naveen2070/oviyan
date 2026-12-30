//! Worst case of PNG export: a 1000 x 1000 cell heatmap at 1920 x 1080.
//!
//! cargo run --release -p oviyan-export --features png --example perf_raster

use oviyan_core::dl::Builder;
use oviyan_core::layout::chart::build;
use oviyan_core::layout::heatmap::{ColorScale, Heat, HeatData};
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Series, SeriesKind};
use oviyan_export::{FontSet, Options, Part, png};
use std::time::Instant;

fn main() {
    let values: Vec<f32> = (0..1_000_000u32).map(|i| (i * 37 % 1009) as f32).collect();
    let data = HeatData::new(values, 1000).expect("a square grid");
    let series = [Series {
        x: oviyan_core::Xs::Slice(&[]),
        y: data.values(),
        pyr: None,
        rgba: None,
        name: "Load",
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
        width: 1920.0,
        height: 1080.0,
        ..Default::default()
    };
    let fonts = FontSet::new();
    let (mut b, mut l, mut scratch) = (Builder::new(), Builder::new(), LineScratch::default());
    build(
        &cfg,
        &series,
        &[],
        false,
        &fonts,
        &mut scratch,
        &mut b,
        &mut l,
    )
    .expect("layout");
    let list = b.finish().to_owned();
    let part = Part {
        list: &list,
        x: 0.0,
        y: 0.0,
        clip: None,
    };
    let start = Instant::now();
    let out = png(&[part], &Options::default(), &fonts, 1.0).expect("png");
    println!(
        "list {} KB, png {} KB, {} ms",
        list.len() / 1024,
        out.len() / 1024,
        start.elapsed().as_millis()
    );
}
