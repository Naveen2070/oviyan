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

## Angular `ng-add` schematic

| Tool                                                                | Pin     |
| ------------------------------------------------------------------- | ------- |
| `@angular-devkit/schematics` and `@schematics/angular` (tests only) | 21.2.30 |

## Markdown

| Tool              | Pin    |
| ----------------- | ------ |
| Prettier          | 3.10.1 |
| markdownlint-cli2 | 0.24.1 |

## Stage 1c

Pins of the example apps in `examples/`.

| Tool                                                                       | Pin                |
| -------------------------------------------------------------------------- | ------------------ |
| webpack                                                                    | 5.112.2            |
| webpack-cli                                                                | 7.3.1              |
| Vite (example app)                                                         | 8.3.8              |
| `@vitejs/plugin-react`                                                     | 6.3.0              |
| React and React DOM (Vite example)                                         | 18.3.1             |
| `@types/react` and `@types/react-dom` (Vite example)                       | 18.3.31 and 18.3.7 |
| TypeScript (Vite example)                                                  | 7.0.2              |
| Next.js                                                                    | 16.4.6             |
| React and React DOM (Next.js example)                                      | 19.3.1             |
| Angular (`common`, `compiler`, `compiler-cli`, `core`, `platform-browser`) | 22.2.6             |
| `@angular/build` and `@angular/cli`                                        | 22.2.7             |
| TypeScript (Angular example)                                               | 6.0.3              |

The Angular example also uses the rxjs and tslib pins of stage 1b. Only direct dependencies are pinned: the examples have no lockfile.
