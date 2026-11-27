# ADR 0004: WASM bridge and options blob

Status: accepted, 2026-11-25; step 1 tags and codes accepted 2026-11-27.

## Context

Today the bridge exposes only the downsampler. Layout needs configuration, data and the finished display list to cross the boundary, and the configuration grows in later steps.

## Decision

- One stateful `WasmChart` per chart. The chart kind is fixed at construction; a kind change builds a new one.
- Options cross as a tagged binary blob of (tag, length, value) records, written by TypeScript and decoded with bounds checks in `oviyan-ffi`. Unknown tags are skipped. Tags are never reused or renumbered. The byte layout is in [`docs/web-api.md`](../web-api.md).
- Data does not go in the blob: typed arrays are copied in; bar labels cross as a joined string plus offsets.
- Width, height and device pixel ratio are arguments of `build`.
- Errors are stable numeric codes. TypeScript turns them into readable messages.
- The display-list pointer is valid only until the next WASM call, so build and replay run in the same task.
- TypeScript compares `version()` (the WASM API version) with its own constant at init. The display-list version is 0 and cannot detect skew.
- The bridge is internal and experimental.

## Rejected

- A fixed-slot `Float64Array`: fails for non-numeric options or when slots run out.
- One setter per option: many calls and partial-state bugs.
- JSON: adds a serializer to the WASM (tens of KB gzipped) and a parse on every change.

## Cost accepted

A hand-written encoder and decoder that must stay in step, guarded by byte fixtures.
