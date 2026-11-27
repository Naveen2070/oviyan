# Web toolchain versions

Pins for the web layer. Each is chosen after checking real releases at the start of its stage; later work refers to this file. A blank pin means not chosen yet.

The Rust toolchain is already pinned in CI (rustc 1.100.0).

## Stage 1a

| Tool                            | Pin                                                           |
| ------------------------------- | ------------------------------------------------------------- |
| Node                            | 26.13.1 (LTS)                                                 |
| pnpm                            | 12.20.0 in CI                                                 |
| TypeScript                      | 7.0.2                                                         |
| vitest                          | 5.1.0                                                         |
| Playwright (`@playwright/test`) | 1.65.0                                                        |
| Vite (test harness)             | 8.3.8                                                         |
| `@types/node`                   | 26.6.6                                                        |
| esbuild (size check)            | 0.28.2                                                        |
| wasm-pack                       | 0.15.0                                                        |
| binaryen                        | bundled with wasm-pack                                        |
| Pixel-probe test font           | Inter 400 Latin woff2 from `@fontsource/inter` 5.3.0, OFL-1.1 |

## Stage 1b

| Tool                                                                       | Pin                                                                          |
| -------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| React and React DOM                                                        | 19.3.1                                                                       |
| `@types/react` and `@types/react-dom`                                      | 19.3.0                                                                       |
| Angular (`core`, `common`, `compiler`, `compiler-cli`, `platform-browser`) | 21.2.26, the oldest supported major, so the library also works on newer ones |
| ng-packagr                                                                 | 21.2.7                                                                       |
| TypeScript (Angular package only)                                          | 5.9.3                                                                        |
| rxjs                                                                       | 7.8.2                                                                        |
| tslib                                                                      | 2.9.1                                                                        |
| zone.js (contract tests only)                                              | 0.16.3                                                                       |

## Markdown

| Tool              | Pin    |
| ----------------- | ------ |
| Prettier          | 3.10.1 |
| markdownlint-cli2 | 0.24.1 |

## Stage 1c

| Tool    | Pin |
| ------- | --- |
| Vite    |     |
| webpack |     |
| Next.js |     |
