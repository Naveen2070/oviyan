# Changelog

All notable changes to Oviyan are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions before 1.0 are experimental: the API and the display-list format may change between minor versions.

## [Unreleased]

### Added

- PNG and PDF export in `oviyan-export`, behind the `png` and `pdf` features: `FontSet`, `png` and `pdf`, with a bundled Noto Sans and more fonts added by the caller. PDF text is saved as shapes. `ExportError` has four new cases and is now `non_exhaustive`, and the crate needs Rust 1.89 ([ADR 0025](docs/adr/0025-png-pdf-export.md)).
- Pie and donut charts: `type: 'pie'` with `names` and `innerRadius`, percentage labels with leader lines, small slices gathered into `Other`, a legend entry per slice and a tooltip with value and share. A pie is the only series of its chart (error 24). The wasm API version is 15.
- `Arc` (opcode 31) in the display list, so a list with a pie needs a reader of the same version ([ADR 0024](docs/adr/0024-arc-opcode.md)).
- Heatmap charts: `type: 'heatmap'` with `columns`, `rows` and `colorScale` (sequential or diverging), a colour key and a tooltip per cell. A grid too fine for the plot is merged into blocks of their mean. A heatmap is the only series of its chart (error 23). The wasm API version is 14. On a desktop PC, 700 x 700 cells redraw in about 50 to 130 ms.
- The web player draws a large batch of solid rectangles as one image where the picture is the same to the pixel.
- Candlestick charts: `type: 'candlestick'` with `open`, `high`, `low` and `y` (the close), drawn as candles or, with `style: 'ohlc'`, as OHLC bars. Dense data is merged into one candle per 4 pixels. A candlestick shares a chart with lines only (error 22). The wasm API version is 13.
- Area charts: `type: 'area'`, a line filled down or up to zero. Legend items and hover hits report `kind: 'area'`.
- `Polygon` (opcode 28) in the display list, so a list with an area needs a reader of the same version ([ADR 0022](docs/adr/0022-polygon-opcode.md)).
- Scatter charts: `type: 'scatter'`, a dot at each point with x in any order. On a desktop PC, 1,000,000 points redraw at 30 to 60 frames a second. Above 5,000 drawn dots the dots are square.
- `RectBatch` (opcode 12) in the display list, so a list with scatter needs a reader of the same version ([ADR 0023](docs/adr/0023-rect-batch-opcode.md)).
- `toSvg` in the lazy `@oviyan/chart/svg` entry: the drawn chart and legend as an SVG string, byte for byte as `oviyan-export` writes it.
- `toSvg()` on the React ref and the Angular component; it returns a `Promise`.

## [0.1.0] - 2026-12-23

First public release: the Rust core, the web chart with React and Angular components, and SVG export.

### Added

- **Core (`oviyan-core`)**
  - Display list v0: one little-endian arena with six opcodes (clip, restore, fill rect, line, polyline, text), a builder, a validating decoder and a text disassembler; golden tests that match byte for byte on Linux, macOS, Windows and WASM.
  - Evenly spaced x held as three numbers instead of an array.
  - Scales, deterministic ticks with hairline snapping, and calendar time ticks.
  - A NaN-safe downsampler: a linear scan, an append-able min/max pyramid (the default) and opt-in M4. Non-finite values become gaps. Once the index is built, each frame at 5 million points lays out in about 2 ms on a laptop and 3.5 ms on a phone; building it costs more (see the comparison).
  - Line charts, bar charts and mixed charts: up to 32 series, up to 4 y axes on either side with units, and a category, value or time x axis.
  - A scrolling legend with grapheme-safe labels, and a viewport window for zoom and pan.
  - Hover hit-testing and an overlay display list.
  - `YAxis.labelWidth`, so linked charts can line their plots up.
- **Web chart (`@oviyan/chart`)**
  - `createChart` over WebAssembly and a Canvas 2D player, with `deferred`, `async` and `sync` creation modes; `update`, `destroy` and typed error codes.
  - Time axis in UTC, with a host offset callback or an IANA time zone through `Intl`.
  - Zoom and pan by wheel, drag, drag-box, pinch and keyboard, a range slider, a reset button, limits, and linked charts that share one x window (lazy `@oviyan/chart/interact` entry).
  - Hover tooltip for mouse and touch, with tap-to-pin and long-press follow (lazy `@oviyan/chart/hover` entry).
  - Legend toggling by click and keyboard, with controlled (`hiddenSeries`) and uncontrolled (`defaultHiddenSeries`) modes.
  - Evenly spaced x declared as `x: { start, step }` (or left out), with nothing scanned or copied for x.
  - A SIMD build of the engine, used where the browser supports it, with a scalar fallback.
  - `getLegendItems()`, and exported hover and axis types.
  - `initInline()` (`@oviyan/chart/inline`) for places that cannot ship a `.wasm` file.
  - Size gates in CI for the WASM and every JavaScript entry.
- **React (`@oviyan/react`):** the `Chart` component and the `useViewport` hook, for React 18 and 19.
- **Angular (`@oviyan/angular`):** the standalone `OviyanChartComponent` with RxJS viewport events, and an `ng-add` command that adds the `.wasm` assets (Angular 21 and 22).
- **SVG export (`oviyan-export`):** display list to one deterministic SVG string with no browser, checked against every golden display list.
- **Non-Latin text:** pinned Noto font subsets and fixtures for Tamil, Devanagari, Arabic, Hebrew, Thai, CJK and emoji, with a cmap coverage test and a glyph page in Chromium.
- **Showcase** dashboards (plant monitor, energy report, 1M-point explorer) in plain JavaScript, React and Angular, and example apps for Vite, webpack, Next.js and the Angular CLI, built from packed tarballs.
- **Documentation:** the web API reference, the display-list format, SVG export notes, ADRs 0001 to 0021, benchmark baselines, and the docs and landing site at <https://oviyan.naveenr.in>.

### Known limits

- The display-list format is version 0 and has no compatibility promise until 1.0.
- A chart with more than 10,000 bars is slow to draw and zoom; the chart warns once.
- Linked charts do not measure label widths across the group: set the same `yAxis[].labelWidth` on each chart.
- SVG export writes text, not glyph paths, so the viewer's fonts decide the shapes. PNG and PDF export are not included.
- Hand checks on real phones, and the full browser suite in Firefox and WebKit, were not run for this release.

[0.1.0]: https://github.com/Naveen2070/oviyan/releases/tag/v0.1.0
