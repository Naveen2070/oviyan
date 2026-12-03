# ADR 0012: Packaging

Status: accepted, 2026-11-25.

## Context

A packaging failure and an engine failure look alike, and bundlers load WASM differently.

## Decision

- One `--target web` WASM build with explicit async init, `new URL(..., import.meta.url)` loading and a `wasmUrl` override, plus an inline (base64) entry as the zero-config fallback.
- ESM only, with `exports`, `files`, `sideEffects: false` and `peerDependencies`.
- Layout: `packages/chart`, `packages/react`, `packages/angular` (built with ng-packagr) and `examples/`. The benchmark page becomes a consumer.
- Versions are lock-step across the packages and the WASM build.
- The release output is packed tarballs (`pnpm pack`). Publishing to npm is not scheduled.
- Step 1c passes only when Vite with React, webpack, Next.js and the Angular CLI each build and render from the tarballs. Examples are not workspace members.
- Size and timing are measured at the end of 1a; thresholds are set from those numbers before 1b and then fail CI.
- **Interact entry (step 3, 2026-12-03).** Pointer, keyboard, slider and accessibility code ships as a second entry, `@oviyan/chart/interact`, exported at `./interact` and loaded lazily by both components, so charts that do not turn input on do not pay for it. It has its own size threshold in `scripts/size-thresholds.json`, set from its first measurement. The viewport state, clamp, group registry and event hook stay in the core entry, which keeps its 13,000 B gzip limit; if it would exceed it, the author decides. See [ADR 0017](0017-viewport-and-groups.md).

## Rejected

- `--target bundler`: needs extra webpack and Next.js configuration.
- A Vite-only gate: leaves three toolchains unproven.
- Budgets set before measuring: they would be guesses.

## Cost accepted

Four example applications to maintain.
