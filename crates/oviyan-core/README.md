# oviyan-core

The engine behind [Oviyan](https://oviyan.naveenr.in): scales, ticks, downsampling and chart layout, written into a flat, versioned **display list** that thin players replay. The core never draws.

- **Downsampling:** a linear scan and an append-able min/max pyramid, with M4 as an option. NaN-safe: non-finite values become gaps. Once the index is built, a frame at 5 million points lays out in about 1 ms.
- **Scales and ticks:** linear, log and band scales; nice ticks and calendar time ticks; hairline snapping.
- **Layout:** line, bar and mixed charts (up to 32 series, up to 4 y axes), a scrolling legend, viewport windows, and hover hit-testing with an overlay list.
- **Display list:** an opcode table, a builder, a validating decoder and a text disassembler. Output is deterministic and tested against golden files on Linux, macOS, Windows and WASM.
- **Total functions:** the public API never panics; bad data becomes gaps and bad configuration returns `ConfigError`. Runtime dependencies are `libm` and `unicode-segmentation` only.

```toml
[dependencies]
oviyan-core = "0.1"
```

Text widths come from a `TextMeasurer` that you implement (the web layer measures with the browser; `FixedWidth` is a test fake). Layout entry points live in `oviyan_core::layout` (`line`, `bar`, `chart`), and `oviyan_core::dl` holds the builder and decoder.

Minimum supported Rust version: 1.88.

## Documentation

- Docs site: <https://oviyan.naveenr.in>
- [Display list format](https://github.com/Naveen2070/oviyan/blob/main/docs/display-list-format.md) and [ADR 0001](https://github.com/Naveen2070/oviyan/blob/main/docs/adr/0001-display-list-v0.md)
- [Benchmarks](https://github.com/Naveen2070/oviyan/blob/main/docs/BASELINE.md)
- Companion crates: [`oviyan-export`](https://crates.io/crates/oviyan-export) (SVG), [`oviyan-ffi`](https://crates.io/crates/oviyan-ffi) (WebAssembly bindings)

## Status

Version 0.x is experimental: the display-list format (version 0) has no compatibility promise until 1.0. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## License

MIT OR Apache-2.0
