# Web toolchain versions

Pins for the web layer. Each is chosen after checking real releases at the start of its stage; later work refers to this file. A blank pin means not chosen yet.

The Rust toolchain is already pinned in CI (rustc 1.100.0).

## Stage 1a

| Tool | Pin |
| --- | --- |
| Node | 26.13.1 (LTS) |
| pnpm | 12.20.0 in CI |
| TypeScript | 7.0.2 |
| vitest | 5.1.0 |
| Playwright (`@playwright/test`) | 1.65.0 |
| Vite (test harness) | 8.3.8 |
| `@types/node` | 26.6.6 |
| esbuild (size check) | 0.28.2 |
| wasm-pack | 0.15.0 |
| binaryen | bundled with wasm-pack |
| Pixel-probe test font | Inter 400 Latin woff2 from `@fontsource/inter` 5.3.0, OFL-1.1 |

## Stage 1b

| Tool | Pin |
| --- | --- |
| React | |
| `@types/react` | |
| Angular | |
| ng-packagr | |

## Stage 1c

| Tool | Pin |
| --- | --- |
| Vite | |
| webpack | |
| Next.js | |
