# ADR 0021: A SIMD build beside the scalar one

Status: accepted, 2026-12-21.

## Context

At 5 million points the first frame is the cost of building the min/max index, and that is one pass over the data that compares every sample. Measured in WASM, the scalar build took about 21 ms. A branch-free scalar rewrite was slower (about 25 ms), because the branches predict well on real data. Folding the search for non-finite samples into that pass changed nothing in the scalar build.

With WebAssembly SIMD, a block of 16 samples is four vector loads, a vector min and max, and a mask to find the first sample equal to each. The same pass then takes about 17 ms, and about 11 ms once the non-finite search rides on the all-finite test the vector code already makes. In the benchmark page the first frame at 5 million points fell from about 82 ms to about 57 ms, in step with uPlot on the same machine.

A WebAssembly module that contains a SIMD instruction does not validate in an engine without SIMD, so one file cannot hold both versions.

## Decision

- **Two files, one glue.** `pnpm build:wasm` builds the engine twice: the scalar module, and a second with `-C target-feature=+simd128` into its own target folder, saved as `oviyan_ffi_bg.simd.wasm`. The generated JavaScript glue must be byte for byte the same for both; the build stops if it is not.
- **Loader.** The default way asks `WebAssembly.validate` about a small SIMD module. If the browser runs it, the loader fetches the SIMD file, and if that fails for any reason (missing file, bad bytes) it loads the scalar file. Otherwise it loads the scalar file. A `wasmUrl` is used as given, and the inline entry carries the scalar build only. Each `new URL(...)` names its file as a literal, so bundlers still emit both.
- **One source.** The vector code is `block_minmax` under `cfg(target_feature = "simd128")`, with the scalar function as the fallback for a block holding a non-finite sample and for every other target. A test checks the vector result against the scalar one on ties, signed zeros, NaN and infinities. CI runs the core suite a second time under WASI with `simd128` on.
- **Size.** Both files are gated: scalar 90,780 B and SIMD 90,760 B gzipped.

## Consequences

- The package ships a second 198 KB file, and a host that copies the engine by name must copy both (the Angular setup command now uses `oviyan_ffi_bg*.wasm`). A host that copies only the scalar file still works: the loader falls back to it after one failed request.
- A browser downloads one of the two files, so the download does not grow. SIMD needs Chrome 91, Firefox 89 or Safari 16.4.
- The gain was measured at 5 million points only; smaller series build their index in a fraction of a frame either way.
