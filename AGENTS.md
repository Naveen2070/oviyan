# AGENTS.md: Oviyan project context

Oviyan (ஓவியன்) is a cross-platform chart engine. A shared Rust core computes layout and emits a flat, versioned **display list**; thin native 2D players replay it on web (Canvas 2D), iOS (CoreGraphics) and Android (`Canvas`); headless export (SVG/PNG/PDF) replays the same list. The core never draws. A GPU backend is deferred and gated by benchmarks.

Read this file first. Deeper context is in the files listed under "Where to look".

## Status

Timeline, release scope and current progress are tracked in [`ROADMAP.md`](ROADMAP.md) at the repo root. Keep it up to date when a step or release changes state.

## Folder structure

```
oviyan/
├── AGENTS.md                     this context (CLAUDE.md is a local, gitignored file that imports it)
├── README.md                     public quickstart for the v0.0 benchmark
├── ROADMAP.md                    timeline, release scope, current progress
├── .github/workflows/ci.yml      fmt, clippy, tests (Linux, macOS, Windows), wasm32 check, goldens under WASI
├── Cargo.toml                    Rust workspace (release: opt-level z, lto, panic = "abort")
├── package.json, pnpm-*.yaml     pnpm workspace; scripts: dev, build, bench:desktop, bench:android, build:wasm, bench:engines
├── crates/
│   ├── oviyan-core/              the engine (only runtime dependency: libm; dev: proptest)
│   │   ├── src/  lib.rs  limits.rs  error.rs  math.rs  scale.rs  ticks.rs  text.rs
│   │   │   ├── downsample/{mod,scan,pyramid}.rs    linear scan, min/max pyramid, shared window mapping
│   │   │   ├── dl/{mod,ops,builder,decode,disasm}.rs   display list: opcode table, builder, reader, text dump
│   │   │   └── layout/{mod,labels,line,bar}.rs     chart layout into the builder
│   │   ├── tests/golden.rs, tests/common/mod.rs, tests/golden/*.txt   golden dumps and the assert_golden! macro
│   │   └── examples/perf_line.rs                   5M-point layout perf guard (release)
│   ├── oviyan-ffi/               wasm-bindgen WasmChart and WasmSeries over native modules (series, options, measure, host); C ABI later
│   └── oviyan-export/            SVG/PNG/PDF exporter (empty scaffold)
├── packages/bench-v0/            Vite + TypeScript Canvas 2D benchmark page
│   └── src/  main.ts  engine.ts  downsample.ts  data.ts
├── packages/chart/               @oviyan/chart: the web layer (stage 1a)
│   ├── src/  index.ts  chart.ts  bridge.ts  reader.ts  dump.ts  player.ts  options.ts  errors.ts  measure.ts  host.ts
│   │         (src/wasm/ is generated, gitignored; only bridge.ts imports it)
│   └── test/ (vitest, Node)  e2e/ (Playwright: pixel probes and createChart)
├── scripts/
│   ├── record-baseline.mjs       records a machine's results into docs/baseline-data.json and renders docs/BASELINE.md
│   ├── bench-engines.mjs         headless TS-vs-Rust engine comparison
│   └── bench-sparklines.mjs      headed 20-sparkline comparison
├── docs/
│   ├── BASELINE.md               generated benchmark report (per machine, per engine)
│   ├── baseline-data.json        source data for BASELINE.md
│   ├── display-list-format.md    byte-level format spec (v0, experimental)
│   ├── web-api.md                web layer API, error codes, options blob
│   ├── web-toolchain.md          version pins for the web layer
│   ├── web-draw-semantics.md     how the web player draws a display list
│   └── adr/  0001-display-list-v0.md   decisions for the display list
│             0002 to 0015              decisions for the web layer
└── .internal/                    LOCAL ONLY, gitignored (see below)
```

`.internal/` (not in git, may be missing on a fresh clone):

```
.internal/
├── plan/
│   ├── chart_engine_plan_revised.md          architecture and phases (section 4.1 display list, 4.2 overlay, 4.4 FFI contract)
│   ├── release_based_implementation_plan.md  releases v0.0 to v1.0 with exit criteria
│   └── concepts_brief_display_list.md        EGM design brief: reviewer findings and the 8 resolved decisions
├── exec-plan/2026-11-22-display-list-v0.md   task-by-task implementation plan (follow this)
├── ideas/2026-11-22.md                       measurements, rejected ideas, open issues, next steps
└── *.txt                                     raw benchmark logs (scratch)
```

## Where to look

| Question                                                   | File                                                                                                 |
| ---------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| What are we building and in what order?                    | `.internal/plan/chart_engine_plan_revised.md`, `.internal/plan/release_based_implementation_plan.md` |
| What do I implement next, with exact signatures and tests? | `.internal/exec-plan/2026-11-22-display-list-v0.md`                                                  |
| Why was a design choice made?                              | `docs/adr/0001-display-list-v0.md`, `.internal/plan/concepts_brief_display_list.md`                  |
| Display-list bytes, opcodes, flags, header                 | `docs/display-list-format.md`                                                                        |
| Web API, error codes, options blob                         | `docs/web-api.md`                                                                                    |
| Why was a web layer choice made?                           | `docs/adr/0002-*.md` to `0015-*.md`                                                                  |
| Performance numbers, device specs, GPU decision            | `docs/BASELINE.md`                                                                                   |
| What was tried and rejected, and why                       | `.internal/ideas/2026-11-22.md`                                                                      |
| Numeric caps / error codes                                 | `crates/oviyan-core/src/limits.rs`, `error.rs`                                                       |

## Key decisions and measured facts

- **Rust is for cross-platform consistency, not web speed.** A Rust/WASM port of the O(n) scan was slower than the TS scan on both PC and phone. The speedup comes from the algorithm.
- **Min/max pyramid is the default downsampler** (~1 ms at 5M points vs 4-6 ms for the scan on weak hardware). **M4 is opt-in** (`LineMode::M4`, `?m4` in the bench): its extra vertices dropped 22-33% of frames on a 20-sparkline dashboard; min/max dropped 0-3%.
- **GPU backend stays deferred:** draw cost is <= 0.5 ms everywhere measured.
- **Display list v0:** one little-endian arena, 12-word header, six opcodes (ClipRect, Restore, FillRect, Line, Polyline, Text), logical CSS pixels, y down. Version mismatch or unknown opcode rejects the whole list. Goldens are rounded text dumps. Layout is separate from the builder. Bad data becomes gaps; only invalid config returns `ConfigError`.
- Single-level "mip" scan was rejected (breaks x order or drops edge spikes). `lttb` is being removed from the crate.

## Commands

```
cargo test --workspace                 # all Rust tests
cargo test --release -p oviyan-core    # also run in release (overflow checks off, like production)
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p oviyan-ffi --target wasm32-unknown-unknown    # the cfg(wasm32) bindings
CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime cargo test -p oviyan-core --target wasm32-wasip1 --release
cargo run --release -p oviyan-core --example perf_line       # target: prevalidated p50 <= 1.5 ms at 5M points
UPDATE_GOLDEN=1 cargo test -p oviyan-core --test golden      # regenerate goldens, then read the diff
pnpm install && pnpm exec playwright install chromium
pnpm dev                               # bench page at http://localhost:5173
pnpm build:wasm                        # wasm-pack build of oviyan-ffi into packages/chart/src/wasm
pnpm typecheck                         # tsc in every package (build:wasm first)
pnpm test                              # build:wasm, then every package test
pnpm test:e2e                          # build:wasm, then Playwright at device pixel ratios 1 and 2
pnpm size                              # gzipped WASM and JS against scripts/size-thresholds.json
pnpm bench:desktop                     # headed Chromium, all engines, updates docs/BASELINE.md
pnpm bench:android                     # USB or wireless adb phone, opens Chrome via adb + CDP
node scripts/record-baseline.mjs --render    # rebuild BASELINE.md from baseline-data.json
node scripts/bench-engines.mjs         # headless engine comparison (noisy; compare within one run)
```

Bench page URL options: `?engine=ts|wasm|pyr|tspyr|chart`, `&m4=0`.

## Conventions and gotchas

- **Never panic in oviyan-core.** Release uses `panic = "abort"`, which kills a host app. Public functions are total: no unchecked indexing on input-sized data, checked arithmetic, caps from `limits.rs`. Use `debug_assert` only for internal invariants.
- **Non-finite y values are gaps**, never block min/max.
- **Goldens:** regenerate only with `UPDATE_GOLDEN=1 cargo test -p oviyan-core --test golden`; never hand-edit. CI pins the toolchain (rustc 1.100.0) because `synthetic.txt` escapes Tamil with `str::escape_debug`, which follows the toolchain's Unicode tables; re-check it on a bump.
- **x validation is O(n):** `build_line` checks x every call; per-frame paths use `build_line_prevalidated` with validity kept incrementally (`WasmSeries::x_valid`).
