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
