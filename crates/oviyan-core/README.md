# oviyan-core

The engine behind [Oviyan](https://oviyan.naveenr.in): scales, ticks, downsampling and chart layout, written into a flat, versioned **display list** that thin players replay. The core never draws.

- **Downsampling:** a linear scan and an append-able min/max pyramid, with M4 as an option. NaN-safe: non-finite values become gaps. Once the index is built, a frame at 5 million points lays out in about 2 ms on a laptop and 3.5 ms on a phone.
- **Scales and ticks:** linear, log and band scales; nice ticks and calendar time ticks; hairline snapping.
- **Layout:** line, bar and mixed charts (up to 32 series, up to 4 y axes), a scrolling legend, viewport windows, and hover hit-testing with an overlay list.
- **Display list:** an opcode table, a builder, a validating decoder and a text disassembler. Output is deterministic and tested against golden files on Linux, macOS, Windows and WASM.
- **Total functions:** the public API never panics; bad data becomes gaps and bad configuration returns `ConfigError`. Runtime dependencies are `libm` and `unicode-segmentation` only.

```toml
[dependencies]
oviyan-core = "0.1"
```

Text widths come from a `TextMeasurer` that you implement (the web layer measures with the browser; `FixedWidth` is a test fake). Layout entry points live in `oviyan_core::layout` (`line`, `bar`, `chart`), and `oviyan_core::dl` holds the builder and decoder.

Minimum supported Rust version: 1.88.

## Example: data to SVG

This uses [`oviyan-core`](https://crates.io/crates/oviyan-core) to lay out a chart and [`oviyan-export`](https://crates.io/crates/oviyan-export) to write it.

```toml
[dependencies]
oviyan-core = "0.1"
oviyan-export = "0.1"
```

```rust
use oviyan_core::Xs;
use oviyan_core::dl::Builder;
use oviyan_core::layout::chart::build;
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Series, SeriesKind};
use oviyan_core::text::TextMeasurer;
use oviyan_export::{Options, Part, svg};

/// A rough measurer: every character is 0.6 of the font size wide.
/// Use your font's real widths for exact label placement.
struct Approx;

impl TextMeasurer for Approx {
    fn measure(&self, text: &str, font_size: f32) -> f32 {
        0.6 * font_size * text.chars().count() as f32
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let x = [0.0_f64, 1.0, 2.0, 3.0, 4.0];
    let y = [3.0_f32, 7.0, 5.0, 9.0, 1.0];
    let series = [Series {
        x: Xs::Slice(&x),
        y: &y,
        pyr: None,  // no prebuilt downsampling index
        rgba: None, // palette colour
        name: "Power",
        visible: true,
        kind: SeriesKind::Line,
        axis: 0,
        candles: None,
        heat: None,
        pie: None,
    }];
    let config = ChartConfig {
        width: 480.0,
        height: 320.0,
        ..Default::default()
    };

    // `legend` stays empty here: the config asks for none
    let (mut chart, mut legend) = (Builder::new(), Builder::new());
    build(
        &config,
        &series,
        &[],   // category names; none for a value axis
        false, // x has not been checked before
        &Approx,
        &mut LineScratch::default(),
        &mut chart,
        &mut legend,
    )?;

    let list = chart.finish().to_owned();
    let part = Part {
        list: &list,
        x: 0.0,
        y: 0.0,
        clip: None,
    };
    std::fs::write("chart.svg", svg(&[part], &Options::default())?)?;
    Ok(())
}
```

## Documentation

- Docs site: <https://oviyan.naveenr.in>
- [Display list format](https://github.com/Naveen2070/oviyan/blob/main/docs/display-list-format.md) and [ADR 0001](https://github.com/Naveen2070/oviyan/blob/main/docs/adr/0001-display-list-v0.md)
- [Benchmarks](https://github.com/Naveen2070/oviyan/blob/main/docs/BASELINE.md)
- Companion crates: [`oviyan-export`](https://crates.io/crates/oviyan-export) (SVG), [`oviyan-ffi`](https://crates.io/crates/oviyan-ffi) (WebAssembly bindings)

## Status

Version 0.x is experimental: the display-list format (version 0) has no compatibility promise until 1.0. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## Where Oviyan is going

Oviyan is a cross-platform chart engine at its first release. Line and bar charts on the web are the start.

|             | Today (0.1)                              | Planned                                            |
| ----------- | ---------------------------------------- | -------------------------------------------------- |
| Chart types | Line, bar and mixed                      | Area, scatter and more                             |
| Platforms   | Web: plain TypeScript, React and Angular | Native iOS and Android, then React Native and Expo |
| Export      | SVG, from Rust                           | PNG and PDF                                        |
| Quality     | Zoom, pan, linked charts, tooltips       | Animation, accessibility, a stable API             |

In our December 2026 benchmarks, zoom and pan on a 5 million point line chart kept up with the screen on a laptop and an Android phone ([comparison](https://github.com/Naveen2070/oviyan/blob/main/docs/COMPARISON.md)). We measure again as the engine improves. Planned items are not available yet and can change; see the [roadmap](https://github.com/Naveen2070/oviyan/blob/main/ROADMAP.md).

## License

MIT OR Apache-2.0
