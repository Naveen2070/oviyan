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
- The SVG holds text, not glyph paths, so the viewer's fonts decide the shapes. Font embedding, PNG and PDF are not included yet.

Try it: `cargo run -p oviyan-export --example svg -- --demo legend-grid -o chart.svg` (from the repository).

Minimum supported Rust version: 1.88.

## Documentation

- [SVG export: use, differences from the canvas, limits](https://github.com/Naveen2070/oviyan/blob/main/docs/svg-export.md)
- [ADR 0020](https://github.com/Naveen2070/oviyan/blob/main/docs/adr/0020-svg-export.md)
- Docs site: <https://oviyan.naveenr.in>

## Status

Version 0.x is experimental. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## License

MIT OR Apache-2.0
