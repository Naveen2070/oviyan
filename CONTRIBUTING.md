# Contributing

## Prerequisites

- Node.js 20+ and `pnpm`
- Rust 1.88 or newer, with `rustup target add wasm32-unknown-unknown`
- `wasm-pack` (version in [`docs/web-toolchain.md`](docs/web-toolchain.md))
- `adb` (only for the Android benchmark over USB)

## Setup

```bash
pnpm setup:all    # install dependencies and test browsers, then build the engine and every package
pnpm clean:all    # remove every node_modules folder and target/ (setup:all brings them back)
```

The first run needs network access. For the benchmark page alone, `pnpm install` and `pnpm exec playwright install chromium` are enough.

## Checks

```bash
cargo test --workspace                                  # all Rust tests
cargo test --release -p oviyan-core                     # also in release, like production
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
pnpm typecheck && pnpm test                             # web packages (build:wasm first)
pnpm test:e2e                                           # Playwright at device pixel ratios 1 and 2
pnpm test:contract                                      # one browser scenario list against React and Angular
pnpm size                                               # gzipped WASM and JS against scripts/size-thresholds.json
pnpm lint:md                                            # Markdown formatting and rules
pnpm pack:all                                           # pack the packages and build each app in examples/ (needs network)
```

## Goldens

Golden files in `crates/oviyan-core/tests/golden/` are rounded text dumps of display lists. They must be byte-identical on Linux, macOS, Windows and WASM; CI runs all four. Regenerate only when a layout change is intended, then read the diff:

```bash
UPDATE_GOLDEN=1 cargo test -p oviyan-core --test golden
```

CI pins the Rust toolchain to the version the goldens were made with (rustc 1.100.0), because the Tamil text in `synthetic.txt` is escaped with `str::escape_debug`, whose output depends on the toolchain's Unicode tables. Re-check that golden on a toolchain bump.

## Benchmarks

```bash
pnpm dev             # benchmark page at http://localhost:5173
pnpm bench:desktop   # headed Chromium, updates docs/BASELINE.md
pnpm bench:android   # USB phone with debugging on
```

`bench-engines` and `bench-sparklines` are noisy: trust relative results within one run.

## Rules of the code

- Never panic in `oviyan-core`: release builds abort. Public functions are total; use the caps in `limits.rs`.
- Non-finite y values are gaps and never block min/max.
- Wasm and JS sizes have hard limits; a change that grows them needs a new limit with measured numbers.

More context for contributors is in [`AGENTS.md`](AGENTS.md); the plan is in [`ROADMAP.md`](ROADMAP.md).
