# Oviyan (ஓவியன்)

A chart engine for dashboards that must stay fast with millions of points. A shared Rust core does the layout and writes a flat, versioned **display list**; thin players replay it: Canvas 2D on the web today, with iOS, Android and headless export on the same list. The core never draws.

![A plant monitor: three line series on three y axes, a time axis, a legend and a range slider](docs/images/showcase-plant.png)

## What it does

- **Line and bar charts**, alone or mixed: up to 32 series on shared axes.
- **Large data:** a min/max pyramid downsamples to one pair per pixel column, so laying out 5 million points takes about 1 ms on weak hardware (see [`docs/BASELINE.md`](docs/BASELINE.md)).
- **Up to 4 y axes**, on either side, with units; a **time axis** with calendar ticks and time zones through `Intl`.
- **Legend** that scrolls, with click and keyboard toggling.
- **Zoom and pan** with wheel, drag, pinch, keys and a range slider; **linked charts** that share one x window.
- **Hover tooltip** for mouse and touch.
- **SVG export** from the same display list, with no browser ([`docs/svg-export.md`](docs/svg-export.md)).
- **React and Angular** components over the same chart.

| Energy report                                                   | High-rate explorer                                                                   |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| ![Bars and a line on two axes](docs/images/showcase-report.png) | ![Three linked charts of one million points each](docs/images/showcase-explorer.png) |

All three screens are in [`showcase/`](showcase/), on generated sample data, in plain JavaScript, React and Angular: `pnpm showcase:vanilla`, `pnpm showcase:react`, `pnpm showcase:angular`.

## Status

Version 0.1 is experimental: the display-list format and the API may still change. The plan and what is done are in [`ROADMAP.md`](ROADMAP.md). Native iOS and Android players and React Native come later.

## Packages

| Package           | What it is                                              |
| ----------------- | ------------------------------------------------------- |
| `@oviyan/chart`   | The web chart: `createChart` over WASM and Canvas 2D    |
| `@oviyan/react`   | React component                                         |
| `@oviyan/angular` | Angular component, with an `ng add` command             |
| `oviyan-core`     | Rust: scales, ticks, downsampling, layout, display list |
| `oviyan-export`   | Rust: display list to SVG                               |
| `oviyan-ffi`      | The WebAssembly bindings of the core                    |

```bash
npm install @oviyan/chart        # or @oviyan/react, @oviyan/angular
```

## Quick start

```ts
import { createChart } from "@oviyan/chart";

// the container needs its own size, and should hold only the chart
const chart = createChart(document.getElementById("chart")!, {
  series: [
    { type: "line", name: "input", y: [3, 7, 5, 9, 1] },
    { type: "line", name: "output", y: [2, 6, 6, 7, 3] },
  ],
  onError: (code, message) => console.error(code, message),
});
chart.update({ series: [{ type: "bar", y: [3, 7] }], xAxis: { categories: ["a", "b"] } });
chart.destroy();
```

```tsx
<Chart series={series} width={600} height={300} />
```

```html
<oviyan-chart [series]="series" [width]="600" [height]="300" />
```

The full API, options, error codes and input rules are in [`docs/web-api.md`](docs/web-api.md). The browser needs WebAssembly with bulk memory, sign extension and non-trapping float-to-int conversion (current Chrome, Edge, Firefox and Safari).

Creation modes (`mode` option):

| Mode                   | Behaviour                                                                     |
| ---------------------- | ----------------------------------------------------------------------------- |
| `'deferred'` (default) | Returns a handle at once; it draws when the engine has loaded (`chart.ready`) |
| `'async'`              | `await createChart(...)`                                                      |
| `'sync'`               | `await initOviyan()` once, then `createChart` is synchronous                  |

## Repository structure

```text
oviyan/
├── crates/
│   ├── oviyan-core/           # Scales, ticks, downsampling, layout, display list
│   ├── oviyan-ffi/            # wasm-bindgen entry points (C ABI later)
│   └── oviyan-export/         # SVG exporter (PNG and PDF later)
├── packages/
│   ├── chart/                 # Web layer: createChart over WASM and Canvas 2D
│   ├── react/                 # React component
│   ├── angular/               # Angular component and ng-add schematic
│   ├── chart-contract/        # One browser test list for both components
│   └── bench-v0/              # v0.0 benchmark page
├── showcase/                  # Three dashboards on sample data, in JS, React and Angular
├── examples/                  # Vite + React, Next.js, webpack and Angular apps built from packed tarballs
├── scripts/                   # Packaging check, baseline recorder, size gate
└── docs/                      # API, display-list format, decisions (adr/), benchmark report
```

## Packaging check

`pnpm pack:all` packs the three web packages, copies each app in `examples/` to a temporary folder, installs and builds it with npm, and checks in headless Chromium that a line and a bar chart draw. It needs network access for the install. The apps cannot be installed inside `examples/` itself, because their tarballs only exist in that temporary folder; to keep a built app and look at it, run `node scripts/pack-and-smoke.mjs --keep <name>` once the packages are built.

Most bundlers ship the engine's `.wasm` file by themselves; for the Angular CLI, `ng generate @oviyan/angular:ng-add` adds the one `assets` entry it needs. Where a file cannot be shipped, `initInline()` from `@oviyan/chart/inline` loads the engine from inside the script. See [loading the engine](docs/web-api.md#loading-the-engine).

## Development and the benchmark

### Prerequisites

- Node.js 20+ and `pnpm`
- Rust 1.88 or newer (`rustup target add wasm32-unknown-unknown` for the web packages)
- `wasm-pack` (version in [`docs/web-toolchain.md`](docs/web-toolchain.md)) for the web packages
- `adb` (only if running the automated Android benchmark over USB)

### Install Dependencies

```bash
pnpm setup:all    # install dependencies and test browsers, then build the engine and every package
```

To start again from nothing, `pnpm clean:all` removes every `node_modules` folder and Rust's `target` folder, and `pnpm setup:all` brings them back. The first run needs network access.

For the benchmark alone, `pnpm install` and `pnpm exec playwright install chromium` are enough.

### Run Interactive Benchmark

```bash
# Local desktop
pnpm dev

# Exposed on LAN for manual mobile testing
pnpm dev:host
```

### Auto-Record Baseline into `docs/BASELINE.md`

```bash
# Desktop (headed Chromium for real hardware acceleration & vsync)
pnpm bench:desktop

# USB-connected Android device (requires USB debugging + adb)
pnpm bench:android
```

### Verify Rust Workspace

```bash
cargo check --workspace
```

## Rust core (`oviyan-core`)

What exists today (display list v0, experimental):

- **Downsampling:** linear scan and a min/max pyramid (O(log n) per pixel column, append-able), M4 opt-in, NaN-safe with gap runs.
- **Scales and ticks:** linear, log and band scales, nice and time ticks, hairline snapping.
- **Display list:** `dl` module with an opcode table, builder, validating decoder and a text disassembler. Byte format: [`docs/display-list-format.md`](docs/display-list-format.md), decisions: [`docs/adr/0001-display-list-v0.md`](docs/adr/0001-display-list-v0.md).
- **Layout:** `layout::line::build_line` and `layout::bar::build_bar` turn data and a `ChartConfig` into a display list; text widths come from a `TextMeasurer` (`FixedWidth` is the test fake).

### Tests and goldens

```bash
cargo test --workspace                 # all Rust tests
cargo test --release -p oviyan-core    # also in release, like production
```

Golden files in `crates/oviyan-core/tests/golden/` are rounded text dumps of display lists. They must be byte-identical on Linux, macOS, Windows and WASM (CI runs all four). Regenerate only when a layout change is intended, then read the diff:

```bash
UPDATE_GOLDEN=1 cargo test -p oviyan-core --test golden
```

CI pins the Rust toolchain to the exact version the goldens were made with (rustc 1.100.0): `synthetic.txt` contains Tamil text escaped by `str::escape_debug`, whose output depends on the toolchain's Unicode tables. A toolchain bump must re-check that golden.

### Next

C ABI export, PNG and PDF export, and area, scatter and style (dash, gradient) tables are the next plan. See [`ROADMAP.md`](ROADMAP.md).
