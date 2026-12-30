# SVG export

> Curated guide to headless SVG rendering. For exact canvas-vs-SVG edge cases, font subsets, and conformance tests, read [svg-export.md](https://github.com/Naveen2070/oviyan/blob/main/docs/svg-export.md).

`oviyan-export` converts finished v0 display lists into a deterministic `<svg>` string in Rust, without needing a browser or headless Chromium.

## Rust usage

```rust
use oviyan_export::{svg, Options, Part};

let parts = [Part { list: &chart_bytes, x: 0.0, y: 0.0, clip: None }];
let output = svg(&parts, &Options::default())?;
```

- Pass multiple `Part` entries (such as a chart list plus a legend list) with their own `(x, y)` origin and optional `clip`.
- Configure `Options` with `font_family` (matching the measurer used during layout), `id_prefix` (to keep `<clipPath>` IDs unique when inlining multiple SVGs), and `size`.
- Invalid display lists or non-finite sizes return an `ExportError` (`Decode`, `InvalidOption`, or `BadSize`).

## PNG and PDF

Turn on the `png` or `pdf` feature (Rust 1.89). `FontSet` holds the fonts and measures text, so lay charts out with it:

```rust
use oviyan_export::{png, pdf, FontSet, Options};

let fonts = FontSet::new(); // Noto Sans Latin built in; fonts.add(bytes) for other scripts
let image = png(&parts, &Options::default(), &fonts, 2.0)?;
let page = pdf(&parts, &Options::default(), &fonts)?;
```

PDF text is saved as shapes, so it cannot be selected or searched.

## Try the CLI example

```bash
cargo run -p oviyan-export --example svg -- --demo legend-grid --position right -o chart.svg
```

Available demos: `line`, `bar`, `mixed`, `legend-line`, and `legend-grid`.

## Good to know

- **Text stays `<text>`:** Fonts are not embedded or converted to paths, so the viewer needs fonts covering your scripts.
- **Deterministic output:** Numbers are rounded to two decimals, colors emit `#rrggbb` with opacity attributes, and identical inputs always produce byte-identical SVG.
- **Scope:** Export covers the chart and legend display lists (never the interactive hover overlay). In the browser, use `toSvg` from `@oviyan/chart/svg`.

---

Read the [full `docs/svg-export.md`](https://github.com/Naveen2070/oviyan/blob/main/docs/svg-export.md) and [ADR 0020](https://github.com/Naveen2070/oviyan/blob/main/docs/adr/0020-svg-export.md) for conformance details.
