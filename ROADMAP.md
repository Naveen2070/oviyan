# Roadmap

Release plan and current position for Oviyan. Durations assume one full-time developer. Versions before v1.0 are experimental: the display-list format may change.

## Timeline

| Release | Focus                                 | Est. duration | Validation gate                                                               | State                             |
| ------- | ------------------------------------- | ------------- | ----------------------------------------------------------------------------- | --------------------------------- |
| v0.0    | Benchmark spike                       | 1-2 weeks     | 2D canvas plus downsampling is viable for 1M+ points                          | **Done** (see `docs/BASELINE.md`) |
| v0.1    | Rust core, Web SDK, SVG export        | 8-9 weeks     | Display-list format, text strategy and config API validated with real users   | **Done** (0.1.0 published)        |
| v0.2    | More chart types, PNG/PDF export      | 4-5 weeks     | Display list extends (`Polygon`, `Arc`, `RectBatch`) without breaking changes | In progress                       |
| v0.3    | Native iOS and Android players        | 6-7 weeks     | Cross-platform visual parity, 120 Hz and mid-range mobile performance         | Not started                       |
| v0.4    | React Native (Fabric + JSI), Expo     | 4-5 weeks     | 60 fps scrolling dashboards, no JS-thread work on zoom                        | Not started                       |
| v1.0    | Animation, accessibility, semver lock | 4-5 weeks     | Stable API, accessibility audit, display-list v1 frozen                       | Not started                       |
| v1.x+   | Optional GPU backend (`wgpu`)         | 6+ weeks      | Only if real workloads fail the 2D player benchmarks                          | Deferred                          |

## Display list v0 builder (v0.1, done: 13 of 13 steps, final review done)

| #   | Step                                                                                    | State |
| --- | --------------------------------------------------------------------------------------- | ----- |
| 1   | ADR and format spec (`docs/adr/0001-display-list-v0.md`, `docs/display-list-format.md`) | Done  |
| 2   | Foundations: limits, error codes, libm shim, format version 0                           | Done  |
| 3   | Deterministic ticks, validated scales, hairline snapping                                | Done  |
| 4   | Total, gap-aware scan downsampler                                                       | Done  |
| 5   | NaN-safe min/max pyramid with gap runs, `query`, `visible_minmax`                       | Done  |
| 6   | Wire `oviyan-ffi`, bench harness, performance guard                                     | Done  |
| 7   | Opcode table and display-list builder                                                   | Done  |
| 8   | Decoder and validator                                                                   | Done  |
| 9   | Disassembler and golden-test harness                                                    | Done  |
| 10  | Text measurer trait and fake                                                            | Done  |
| 11  | Line chart layout and goldens                                                           | Done  |
| 12  | Bar chart layout and golden                                                             | Done  |
| 13  | CI and wrap-up                                                                          | Done  |

## Web layer (v0.1)

`createChart` over WASM and a Canvas 2D player, then React and Angular wrappers. See [`docs/web-api.md`](docs/web-api.md) and ADRs 0002 to 0019 in [`docs/adr/`](docs/adr/). Listed in build order; steps 0 to 5 are done.

| Step        | Scope                                                             | State    |
| ----------- | ----------------------------------------------------------------- | -------- |
| 0           | Decision records, API signatures, toolchain file                  | **Done** |
| 1a          | Engine path: bridge, reader, player, measurer, `createChart`      | **Done** |
| 1b          | React and Angular wrappers                                        | **Done** |
| 1c          | Packaging proof: Vite, webpack, Next.js, Angular CLI              | **Done** |
| 2a          | Several line series                                               | **Done** |
| 2b          | Several Y axes (up to 4)                                          | **Done** |
| 2c          | Core-drawn legend                                                 | **Done** |
| 2d          | Time axis (may slip behind steps 3 to 5)                          | **Done** |
| 2e          | Time zones (may slip behind steps 3 to 5)                         | **Done** |
| 3           | Bar unification, zoom and pan (sub-steps below)                   | **Done** |
| 3 gate      | Decision records and name gate (ADR 0017, 0007, 0012, 0014, 0015) | **Done** |
| 3a-1        | One-chart viewport, wasm API 6, handle, events                    | **Done** |
| 3a-2        | Groups, offset cache, frame budget, memory test                   | **Done** |
| 3c-i        | Bars on the numeric x scale                                       | **Done** |
| 3b          | Pointer, keyboard and slider input (lazy entry)                   | **Done** |
| 3c-ii       | Bar zoom                                                          | **Done** |
| Mixed chart | Bars and lines together                                           | **Done** |
| 4           | Overlay, hit-testing, tooltip                                     | **Done** |
| 5           | Legend toggling                                                   | **Done** |

### Step 3 parity checklist

Zoom quality target: at least 7 of these 9 rows shipped, each with one test. Keyboard is a differentiator and is not counted. The comparison with Chart.js, Highcharts and ECharts is the author's reading of their docs and is verified before this list becomes a release criterion.

| Behaviour                                           | Step     | State    |
| --------------------------------------------------- | -------- | -------- |
| Wheel zoom around the cursor                        | 3b       | **Done** |
| Drag pan                                            | 3b       | **Done** |
| Drag-box zoom                                       | 3b       | **Done** |
| Pinch zoom                                          | 3b       | **Done** |
| Reset (button, double-click)                        | 3b       | **Done** |
| Limits (minimum window, maximum window, data edges) | 3a-1     | **Done** |
| Y rescale to the visible window                     | 3a-1     | **Done** |
| Navigator or slider strip                           | 3b, last | **Done** |
| Linked charts                                       | 3a-2     | **Done** |
| Keyboard (not counted)                              | 3b       | **Done** |

## v0.1 exit criteria

- Golden display-list tests (rounded text dumps) pass on Linux, macOS and WASM.
- Web SDK (packaging proven in web layer step 1c) matches or beats the v0.0 baseline and stays within the WASM size budget.
- Non-Latin fixtures (Tamil, Hindi, Arabic RTL, Thai, CJK, emoji) render without split grapheme clusters or missing-glyph boxes. **Done**: core tests of legend name cuts, pinned Noto subsets with a cmap coverage test and a Chromium glyph page (`docs/svg-export.md`).
- SVG export (`oviyan-export`, Rust crate and example; no wasm change). **Done**: [ADR 0020](docs/adr/0020-svg-export.md), [`docs/svg-export.md`](docs/svg-export.md).
- Showcase dashboards in plain JS, React and Angular on sample data (`showcase/`). **Done**: see [`showcase/README.md`](showcase/README.md).
- Linked charts line up their plots: `yAxis[].labelWidth` gives every chart the same label column width. **Done**: [`docs/web-api.md`](docs/web-api.md#y-axes).
- Published to npm and crates.io as `v0.1.0`.

## Not started

Native players (Android first, from Android 10; iOS later), React Native, the export command-line tool, dash and gradient tables. Area, scatter, candlestick, heatmap and pie charts and PNG/PDF export are built and not yet released. The C ABI that native players use is built. A heatmap of hundreds of thousands of cells redraws in about 50 to 130 ms on a desktop PC, over the 16 ms budget; phones are not measured.
