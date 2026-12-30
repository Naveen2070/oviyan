# oviyan-export

Headless SVG export for [Oviyan](https://oviyan.naveenr.in) display lists. It turns finished lists from [`oviyan-core`](https://crates.io/crates/oviyan-core) into one SVG string, with no browser. The output is deterministic and follows the same draw rules as the web player.

```toml
[dependencies]
oviyan-export = "0.1"
```

```rust
use oviyan_export::{svg, Options, Part};

let parts = [Part { list: &chart_bytes, x: 0.0, y: 0.0, clip: None }];
let text = svg(&parts, &Options::default())?;
```

- A `Part` is a display list with a position and an optional clip. You place the parts; a chart with a legend is two lists (chart and legend).
- `Options` sets `font_family` (pass the family the lists were measured with), `id_prefix` (so several SVGs in one page do not collide) and `size`.
- Errors are `ExportError::Decode`, `InvalidOption` and `BadSize`; nothing is produced on error.
- The SVG holds text, not glyph paths, so the viewer's fonts decide the shapes. Font embedding is not included.
- PNG and PDF are behind the `png` and `pdf` features (Rust 1.89): `png(..)` and `pdf(..)` draw the same lists with the fonts of a `FontSet`. PDF text is saved as shapes. See the [export notes](https://github.com/Naveen2070/oviyan/blob/main/docs/svg-export.md#png-and-pdf).

Try it: `cargo run -p oviyan-export --example svg -- --demo legend-grid -o chart.svg` (from the repository).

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

- [SVG export: use, differences from the canvas, limits](https://github.com/Naveen2070/oviyan/blob/main/docs/svg-export.md)
- [ADR 0020](https://github.com/Naveen2070/oviyan/blob/main/docs/adr/0020-svg-export.md)
- Docs site: <https://oviyan.naveenr.in>

## Status

Version 0.x is experimental. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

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
