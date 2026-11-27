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

## Rejected

- `--target bundler`: needs extra webpack and Next.js configuration.
- A Vite-only gate: leaves three toolchains unproven.
- Budgets set before measuring: they would be guesses.

## Cost accepted

Four example applications to maintain.
