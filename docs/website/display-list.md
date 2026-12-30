# Display list v0

> Curated overview of Oviyan's binary drawing format. For the complete byte specification and player conformance rules, read [display-list-format.md](https://github.com/Naveen2070/oviyan/blob/main/docs/display-list-format.md) and [web-draw-semantics.md](https://github.com/Naveen2070/oviyan/blob/main/docs/web-draw-semantics.md).

Oviyan's Rust core (`oviyan-core`) never draws pixels. It lays out axes, ticks, downsampled polylines, bars, and legends into a flat, little-endian byte buffer called a **display list**. Web Canvas 2D, headless SVG export, and future native players all replay this same buffer.

## Memory layout

Every list is one contiguous block in logical CSS pixels (`y` pointing down):

1. **Header (48 bytes)** — 12 `u32` words holding the `"OVIY"` magic, `version` (`0`), counts (`n_ops`, `n_floats`, `n_ints`, `text_bytes`), status `flags`, and `f32` logical `width`, `height`, and `dpr`.
2. **Opcodes** — `n_ops` bytes, 4-byte aligned.
3. **Floats** — `4 * n_floats` bytes (all validated finite).
4. **Ints** — `4 * n_ints` bytes (`0xRRGGBBAA` colors, counts, byte offsets, flags).
5. **Text blob** — UTF-8 string bytes referenced by `(text_off, text_len)`, 4-byte aligned.

## The v0 opcodes

Version `0` intentionally freezes a minimal instruction set:

| Opcode      | Code | What it draws                                                                                           |
| ----------- | ---- | ------------------------------------------------------------------------------------------------------- |
| `ClipRect`  | `3`  | Pushes a rectangular clip (`x, y, w, h`).                                                               |
| `Restore`   | `4`  | Pops the latest clip; every list must stay balanced.                                                    |
| `FillRect`  | `10` | Filled rectangle (`x, y, w, h, radius`) used for bars, backgrounds, and legend swatches.                |
| `RectBatch` | `12` | Many rectangles, each with its own colour, used for scatter dots and heatmap cells.                     |
| `Line`      | `20` | Single segment (`x0, y0, x1, y1, stroke_w`) used for axes, ticks, and gridlines.                        |
| `Polyline`  | `27` | Connected path (`stroke_w`, `2 * count` coordinates) for downsampled series lines.                      |
| `Polygon`   | `28` | Filled closed path, used for area fills.                                                                |
| `Text`      | `30` | Label (`x, y, size`, alignment, and text direction flags) referencing the UTF-8 text blob.              |
| `Arc`       | `31` | Filled slice of a ring or disc (`cx, cy, r_inner, r_outer, start, end`), used for pie and donut charts. |

## Safety & validation

- Decoders validate the header length, version, balanced clips, finite floats, and UTF-8 text slices up front.
- A version mismatch, unknown opcode, or corrupt range rejects the entire list cleanly rather than drawing partial output.
- Non-finite `y` values in data become gaps (`HAD_GAPS` flag), never panics.

---

For exact header word offsets, error variants, and player clipping rules, read the [full display list format spec](https://github.com/Naveen2070/oviyan/blob/main/docs/display-list-format.md).
