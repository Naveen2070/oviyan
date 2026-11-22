# ADR 0001: Display list v0 design

Status: accepted, 2026-11-22. The format is experimental until v1.0.

## Context

oviyan-core records a chart as a flat, versioned display list that players replay on web, iOS and Android. Design review (seven fresh-context reviewers) found gaps in the original plan; this ADR records the decisions that close them. Source brief: `.internal/plan/concepts_brief_display_list.md`.

## Decisions

1. **Gaps.** The downsampler returns run splits: a `breaks` list of point indices where a new run starts. Non-finite samples are gaps. When there are more than 2 samples per pixel, a pixel column is one unit: any usable sample draws through, and only fully empty columns create breaks. Gaps narrower than a pixel are therefore not rendered, which keeps output at most 2 points per column (4 with M4) for any input. A one-point run is drawn as a zero-length round-cap segment. Empty ops are never emitted.
2. **Buffers.** Reusable `Vec`s owned by the builder or the caller. No lent slices; revisit only if a profile shows the copy.
3. **Plot origin.** `ox, oy` fields on the downsampler's `Window`.
4. **Maths.** `libm` behind one `math` module from day one. The decade exponent is corrected against exact powers of ten. Linux, macOS and WASM all run the goldens.
5. **Version.** `DISPLAY_LIST_VERSION = 0` while experimental. Goldens start with `version 0`.
6. **Memory.** One contiguous arena with a 12-word header (see `docs/display-list-format.md`).
7. **Errors.** `ConfigError` with stable `u32` codes. Bad data is never an error: it becomes gaps or an empty list.
8. **lttb.** Removed from the crate (recoverable from git history).

Also decided:

- **Unknown opcodes and version mismatches reject the whole list.** Readers validate first. The earlier idea that a player can skip unknown opcodes is dropped; it cannot work for opcodes that carry counts.
- **Dependency direction**, bottom to top: `scale`/`ticks`, `downsample`, `dl`, `text`, `layout`, then `ffi`/`export`. `dl` imports none of `scale`, `ticks`, `layout`.
- **One opcode table** (`dl::ops`) drives the builder, decoder and disassembler.
- **No panics.** The release profile uses `panic = "abort"`, so every public function is total, with all caps in `limits.rs`.
- **Goldens** are text dumps with floats rounded to 2 decimals, regenerated only with `UPDATE_GOLDEN=1`.

## Out of scope

The overlay list, the C ABI and display-list export through oviyan-ffi, area and scatter charts, and dash and gradient tables.
