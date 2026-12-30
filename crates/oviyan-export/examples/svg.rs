//! Writes a demo chart as an SVG file, or as PNG or PDF when the output ends in `.png` or
//! `.pdf` (features `png` and `pdf`). Those charts are laid out with the export fonts instead of the fake measurer.
//!
//! cargo run -p oviyan-export --example svg -- --demo <name> [--position bottom|left|right]
//!     [--font-family <name>] -o <file.svg>
//!
//! Demos: line, area, scatter, candlestick, heatmap, pie, bar, mixed, legend-line, legend-grid. The widths come from the core's fake
//! `FixedWidth` measurer, so they match no real font; a real consumer lays its lists out with its
//! own measurer and passes the family it used.

use oviyan_core::dl::{Builder, decode};
use oviyan_core::layout::candle::{CandleData, Candles};
use oviyan_core::layout::chart::{Laid, build};
use oviyan_core::layout::heatmap::{ColorScale, Heat, HeatData};
use oviyan_core::layout::legend::LegendBox;
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::pie::Pie;
use oviyan_core::layout::{ChartConfig, Legend, LegendLayout, LegendPosition, Series, SeriesKind};
use oviyan_core::text::{FixedWidth, TextMeasurer};
use oviyan_export::{Options, Part, svg};

/// The width of the scroll arrows of an overflowing legend (the host's `ARROW` in `legend.ts`).
const ARROW: f32 = 20.0;

const MONTHS: [&str; 5] = ["Jan", "Feb", "Mar", "Apr", "May"];
const INDEX: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];
const REVENUE: [f32; 5] = [30.0, 70.0, 50.0, 90.0, 10.0];
const TREND: [f32; 5] = [40.0, 45.0, 60.0, 55.0, 80.0];

fn usage() -> String {
    "usage: svg --demo <line|area|scatter|candlestick|heatmap|pie|bar|mixed|legend-line|legend-grid> [--position bottom|left|right] \
     [--font-family <name>] -o <file.svg>"
        .into()
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let (mut demo, mut position, mut family, mut out) = (None, LegendPosition::Bottom, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(usage);
        match a.as_str() {
            "--demo" => demo = Some(value()?),
            "--position" => {
                position = match value()?.as_str() {
                    "bottom" => LegendPosition::Bottom,
                    "left" => LegendPosition::Left,
                    "right" => LegendPosition::Right,
                    _ => return Err(usage()),
                }
            }
            "--font-family" => family = Some(value()?),
            "-o" => out = Some(value()?),
            _ => return Err(usage()),
        }
    }
    let (demo, out) = (demo.ok_or_else(usage)?, out.ok_or_else(usage)?);
    let mut options = Options::default();
    if let Some(f) = family {
        options.font_family = f;
    }
    let bytes = if out.ends_with(".png") {
        #[cfg(feature = "png")]
        {
            let fonts = oviyan_export::FontSet::new();
            demo_chart(&demo, position, options, &fonts, |parts, options| {
                oviyan_export::png(parts, options, &fonts, 2.0).map_err(|e| e.to_string())
            })?
        }
        #[cfg(not(feature = "png"))]
        return Err("PNG output needs: cargo run --features png".into());
    } else if out.ends_with(".pdf") {
        #[cfg(feature = "pdf")]
        {
            let fonts = oviyan_export::FontSet::new();
            demo_chart(&demo, position, options, &fonts, |parts, options| {
                oviyan_export::pdf(parts, options, &fonts).map_err(|e| e.to_string())
            })?
        }
        #[cfg(not(feature = "pdf"))]
        return Err("PDF output needs: cargo run --features pdf".into());
    } else {
        demo_chart(
            &demo,
            position,
            options,
            &FixedWidth::default(),
            |parts, options| {
                svg(parts, options)
                    .map(String::into_bytes)
                    .map_err(|e| e.to_string())
            },
        )?
    };
    std::fs::write(&out, bytes).map_err(|e| format!("{out}: {e}"))
}

fn demo_chart(
    demo: &str,
    position: LegendPosition,
    mut options: Options,
    measure: &dyn TextMeasurer,
    write: impl Fn(&[Part], &Options) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let x: Vec<f64> = (0..20).map(f64::from).collect();
    let ys: Vec<Vec<f32>> = (0..6)
        .map(|k| {
            (0..20)
                .map(|i| ((i * (37 + k * 11)) % 101) as f32)
                .collect()
        })
        .collect();
    let named = |names: &[&'static str]| -> Vec<Series<'_>> {
        names
            .iter()
            .zip(&ys)
            .map(|(&name, y)| Series {
                x: oviyan_core::Xs::Slice(&x),
                y,
                pyr: None,
                rgba: None,
                name,
                visible: true,
                kind: SeriesKind::Line,
                axis: 0,
                candles: None,
                heat: None,
                pie: None,
            })
            .collect()
    };
    // a made-up walk: each row opens where the one before closed
    let close = &ys[0];
    let open: Vec<f32> = (0..20).map(|i| close[i.max(1) - 1]).collect();
    let high = (0..20).map(|i| open[i].max(close[i]) + 5.0).collect();
    let low = (0..20).map(|i| open[i].min(close[i]) - 5.0).collect();
    let candles = CandleData::new(open.clone(), high, low, close.clone())
        .map_err(|e| format!("candles: {e:?}"))?;
    // a made-up week of hourly load, one row a day
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let load: Vec<f32> = (0..168usize)
        .map(|i| ((i * 37 % 41) + (i % 24) * 3) as f32)
        .collect();
    let week = HeatData::new(load, 24).map_err(|e| format!("heatmap: {e:?}"))?;
    let legend = |layout| {
        Some(Legend {
            position,
            layout,
            ..Default::default()
        })
    };
    let (series, labels, legend): (Vec<Series>, &[&str], Option<Legend>) = match demo {
        "line" => (named(&["Power"]), &[], None),
        "bar" => (vec![bar(&REVENUE)], &MONTHS, None),
        "mixed" => (
            vec![bar(&REVENUE), line(&TREND, "Trend")],
            &MONTHS,
            legend(LegendLayout::Grid),
        ),
        "area" => (
            named(&["Load", "Solar"])
                .into_iter()
                .map(|s| Series {
                    kind: SeriesKind::Area,
                    ..s
                })
                .collect(),
            &[],
            legend(LegendLayout::Grid),
        ),
        "scatter" => (
            named(&["Load", "Solar"])
                .into_iter()
                .map(|s| Series {
                    kind: SeriesKind::Scatter,
                    ..s
                })
                .collect(),
            &[],
            legend(LegendLayout::Grid),
        ),
        "candlestick" => (
            vec![Series {
                x: oviyan_core::Xs::Slice(&x),
                y: candles.close(),
                pyr: None,
                rgba: None,
                name: "Price",
                visible: true,
                kind: SeriesKind::Candlestick,
                axis: 0,
                candles: Some(Candles {
                    data: &candles,
                    down_rgba: None,
                    ohlc: false,
                }),
                heat: None,
                pie: None,
            }],
            &[],
            None,
        ),
        "heatmap" => (
            vec![Series {
                kind: SeriesKind::Heatmap,
                x: oviyan_core::Xs::Slice(&[]),
                y: week.values(),
                heat: Some(Heat {
                    data: &week,
                    x0: 0.0,
                    dx: 1.0,
                    row_names: &DAYS,
                    y0: 0.0,
                    dy: 1.0,
                    scale: ColorScale::default(),
                }),
                pie: None,
                ..line(&TREND, "Load")
            }],
            &[],
            legend(LegendLayout::Grid),
        ),
        "pie" => (
            vec![Series {
                kind: SeriesKind::Pie,
                x: oviyan_core::Xs::Slice(&[]),
                y: &REVENUE,
                pie: Some(Pie {
                    inner: 0.6,
                    hidden: &[],
                }),
                ..line(&TREND, "Revenue")
            }],
            &MONTHS,
            legend(LegendLayout::Grid),
        ),
        "legend-line" => (
            named(&["Phase L1", "Phase L2", "Phase L3"]),
            &[],
            legend(LegendLayout::Line),
        ),
        "legend-grid" => (
            named(&[
                "Phase L1", "Phase L2", "Phase L3", "Neutral", "Earth", "Ground",
            ]),
            &[],
            legend(LegendLayout::Grid),
        ),
        _ => return Err(usage()),
    };
    let cfg = ChartConfig {
        width: 480.0,
        height: 320.0,
        legend,
        ..Default::default()
    };
    let (mut b, mut l, mut scratch) = (Builder::new(), Builder::new(), LineScratch::default());
    let laid = build(
        &cfg,
        &series,
        labels,
        false,
        measure,
        &mut scratch,
        &mut b,
        &mut l,
    )
    .map_err(|e| format!("layout failed: {e:?}"))?;
    let chart = b.finish().to_owned();
    let boxed = match &laid {
        Laid::Line(c) => c.legend,
        Laid::Mixed(m) => m.legend,
        Laid::Pie(p) => p.legend,
        Laid::Bar(_) | Laid::Heatmap(_) => None,
    };
    // the full frame: the chart was laid out in what the legend left
    options.size = Some((cfg.width, cfg.height));
    let Some(lb) = boxed else {
        return write(
            &[Part {
                list: &chart,
                x: 0.0,
                y: 0.0,
                clip: None,
            }],
            &options,
        );
    };
    let list = l.finish().to_owned();
    let chart_size = {
        let h = decode(&chart).map_err(|e| format!("{e:?}"))?.header;
        (h.width, h.height)
    };
    let sideways = position == LegendPosition::Bottom
        && legend.is_some_and(|g| g.layout == LegendLayout::Line);
    let parts = place(&chart, &list, chart_size, lb, position, sideways);
    write(&parts, &options)
}

fn place<'a>(
    chart: &'a [u8],
    list: &'a [u8],
    (cw, ch): (f32, f32),
    lb: LegendBox,
    position: LegendPosition,
    sideways: bool,
) -> [Part<'a>; 2] {
    let (bx, by) = match position {
        LegendPosition::Bottom => (0.0, ch),
        LegendPosition::Right => (cw, 0.0),
        LegendPosition::Left => (0.0, 0.0),
    };
    // where the scroll view starts inside the box: past the arrow strip when the legend overflows
    let overflows = if sideways {
        lb.content_width > lb.view_width
    } else {
        lb.content_height > lb.view_height
    };
    let (vx, vy) = match (overflows, sideways) {
        (true, true) => (ARROW, 0.0),
        (true, false) => (0.0, ARROW),
        _ => (0.0, 0.0),
    };
    let chart_x = if position == LegendPosition::Left {
        lb.width
    } else {
        0.0
    };
    [
        Part {
            list: chart,
            x: chart_x,
            y: 0.0,
            clip: None,
        },
        Part {
            list,
            x: bx + vx,
            y: by + vy,
            clip: Some((lb.view_width, lb.view_height)),
        },
    ]
}

fn bar(v: &'static [f32]) -> Series<'static> {
    Series {
        x: oviyan_core::Xs::Slice(&INDEX),
        y: v,
        pyr: None,
        rgba: None,
        name: "Revenue",
        visible: true,
        kind: SeriesKind::Bar,
        axis: 0,
        candles: None,
        heat: None,
        pie: None,
    }
}

fn line(v: &'static [f32], name: &'static str) -> Series<'static> {
    Series {
        kind: SeriesKind::Line,
        name,
        ..bar(v)
    }
}
