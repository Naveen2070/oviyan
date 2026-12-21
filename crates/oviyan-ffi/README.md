# oviyan-ffi

The WebAssembly bindings of [`oviyan-core`](https://crates.io/crates/oviyan-core), used by the [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart) web layer. Series stay in WASM memory so per-frame calls copy no data in; the engine returns a display list that the JavaScript player replays on a canvas.

**You most likely want [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart), not this crate.** It is published so the engine's source is available and the WASM build can be reproduced; its API follows the web layer and may change with it.

- `WasmChart` and `WasmSeries` (wasm-bindgen), over native, testable modules: `engine`, `series`, `options`, `measure`, `host`, `view`.
- Handles layout, viewport windows, legend rectangles and hover hit-testing, and takes options as one packed bytes blob.
- Build with `wasm-pack` (see the [toolchain pins](https://github.com/Naveen2070/oviyan/blob/main/docs/web-toolchain.md)); a C ABI for native players comes later.

Minimum supported Rust version: 1.88.

## Documentation

- [Web API and the options blob](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md)
- Docs site: <https://oviyan.naveenr.in>

## Status

Version 0.x is experimental. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## License

MIT OR Apache-2.0
