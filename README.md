# Oviyan (ஓவியன்)

Cross-platform chart engine: a shared Rust core emitting a flat, versioned display list, with thin native 2D players on Web, iOS, Android, and React Native, plus headless SVG/PNG/PDF export.

## Repository Structure

```text
oviyan/
├── Cargo.toml                 # Rust workspace root (ready for v0.1)
├── crates/
│   ├── oviyan-core/           # Scales, ticks, downsampling, layout, display list
│   ├── oviyan-ffi/            # C ABI + wasm-bindgen entrypoints
│   └── oviyan-export/         # SVG / PNG / PDF exporter
├── packages/
│   └── bench-v0/              # v0.0 TypeScript + Canvas 2D benchmark spike
├── scripts/
│   └── record-baseline.mjs    # Automated Playwright baseline recorder
├── docs/
│   └── BASELINE.md            # v0.0 exit deliverable
└── pnpm-workspace.yaml
```

## Quickstart (`v0.0` Benchmark)

### Prerequisites
- Node.js 20+ and `pnpm`
- Rust toolchain (`rustup target add wasm32-unknown-unknown` for `v0.1`)
- `adb` (only if running the automated Android benchmark over USB)

### Install Dependencies
```bash
pnpm install
pnpm exec playwright install chromium
```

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

Overlay list, C ABI export, and area, scatter and style (dash, gradient) tables are the next plan. See [`ROADMAP.md`](ROADMAP.md).
