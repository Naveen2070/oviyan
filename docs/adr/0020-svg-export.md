# ADR 0020: SVG export

Status: accepted, 2026-12-14.

## Context

v0.1 needs a chart as SVG without a browser (reports, email, documentation) and proof that non-Latin text is not split or shown as missing-glyph boxes. The display list already holds everything the player draws, and the header carries `width`, `height` and `dpr` for exporters. `oviyan-export` was an empty scaffold.

## Decision

- **Where.** A Rust crate (`oviyan-export`) with an example binary. No change to the wasm or to any size limit. A browser `toSvg()` was rejected: the wasm has 106 B of headroom. A TypeScript writer was rejected: it would be a third copy of the draw rules.
- **API.** `svg(parts, options) -> Result<String, ExportError>`. A `Part` is a list with a position and an optional clip; the caller places the parts (chart, then legend), because the legend placement rule lives in the DOM host and not in the core. `Options` holds `font_family`, `id_prefix` and `size`. `ExportError` is `Decode`, `InvalidOption` or `BadSize`. `font_id` and `dash_id` are ignored, as in the player.
- **Text.** Text stays text, in the family the caller passes. No embedded fonts and no paths: the file stays small, selectable and searchable. The baseline and alignment differences are listed in `docs/svg-export.md`.
- **Dependencies.** No runtime dependency beyond the core. The SVG is written by hand. `roxmltree` (Rust) checks well-formedness in tests; `subset-font` (npm) cuts the pinned fonts.
- **Non-Latin proof.** Core tests with a hand-written table of allowed cuts per script (independent of the segmenter); a cmap coverage test of pinned Noto subsets, because a missing-glyph box is ink and a pixel check passes on it; a Chromium page that draws each fixture with those fonts alone.
- **Dropped.** The golden dumper's escape-non-ASCII option: it would touch `disasm.rs`, `dump.ts` and several goldens, and the pinned toolchain covers the risk.

## Consequences

- The locked `unicode-segmentation` 1.13.3 and `fit_label` passed every fixture row first time, so no layout, golden or format change came out of this work.
- The export `.svg` goldens depend on the core `.bin` goldens, which are written only under `UPDATE_GOLDEN=1` and are not byte-checked in CI.
- Rust has only the fake `FixedWidth` measurer, so the example's widths match no real font; a consumer lays its lists out with its own measurer.
- The pixel test draws fixtures straight on a canvas with the player's font string, not through `createChart`, because a legend cuts names and its entries are not addressable by the test. The chart path is covered by the Rust cut tests.
- SVG baselines differ from canvas by up to about a quarter em; other viewers may ignore `text-before-edge` and `text-after-edge`.
- Not done: PNG and PDF export, a browser export, text to paths.
