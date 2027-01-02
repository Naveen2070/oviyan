# oviyan-ffi

The WebAssembly bindings of [`oviyan-core`](https://crates.io/crates/oviyan-core), used by the [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart) web layer. Series stay in WASM memory so per-frame calls copy no data in; the engine returns a display list that the JavaScript player replays on a canvas.

**You most likely want [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart), not this crate.** It is published so the engine's source is available and the WASM build can be reproduced; its API follows the web layer and may change with it.

- `WasmChart` and `WasmSeries` (wasm-bindgen), over native, testable modules: `engine`, `series`, `options`, `measure`, `host`, `view`.
- Handles layout, viewport windows, legend rectangles and hover hit-testing, and takes options as one packed bytes blob.
- Build with `wasm-pack` (see the [toolchain pins](https://github.com/Naveen2070/oviyan/blob/main/docs/web-toolchain.md)); `src/capi/` is a C ABI for native players, still experimental.

Minimum supported Rust version: 1.88.

## Documentation

- [Web API and the options blob](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md)
- Docs site: <https://oviyan.naveenr.in>

## Status

Version 0.x is experimental. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## Where Oviyan is going

Oviyan is a cross-platform chart engine at its first release. Line and bar charts on the web are the start.

|             | Today (0.1)                              | Planned                                            |
| ----------- | ---------------------------------------- | -------------------------------------------------- |
| Chart types | Line, bar and mixed                      | Area, scatter and more                             |
| Platforms   | Web: plain TypeScript, React and Angular | Native iOS and Android, then React Native and Expo |
| Export      | SVG, from Rust                           | PNG and PDF                                        |
| Quality     | Zoom, pan, linked charts, tooltips       | Animation, accessibility, a stable API             |

In our December 2026 benchmarks, zoom and pan on a 5 million point line chart kept up with the screen on a laptop and an Android phone ([comparison](https://github.com/Naveen2070/oviyan/blob/main/docs/COMPARISON.md)). We measure again as the engine improves. Planned items are not available yet and can change; see the [roadmap](https://github.com/Naveen2070/oviyan/blob/main/ROADMAP.md).

## License

MIT OR Apache-2.0
