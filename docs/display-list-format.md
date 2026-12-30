# Display list format, version 0

> **Experimental until v1.0.** Opcodes may change between minor versions. A version mismatch rejects the whole list. Unknown opcodes are never skipped. Any future style table (dash, gradient) is experimental and pre-release and may change.

All integers and floats are little-endian. Coordinates are logical (CSS) pixels, origin top-left, y down; the host applies the device pixel ratio.

## Arena layout

One contiguous block, built by `Builder::finish`:

| Section   | Offset        | Size                       |
| --------- | ------------- | -------------------------- |
| Header    | 0             | 48 bytes (12 `u32` words)  |
| Opcodes   | 48            | `n_ops` bytes, padded to 4 |
| Floats    | after opcodes | `4 * n_floats`             |
| Ints      | after floats  | `4 * n_ints`               |
| Text blob | after ints    | `text_bytes`, padded to 4  |

Total length = `48 + align4(n_ops) + 4*n_floats + 4*n_ints + align4(text_bytes)`. A decoder rejects any other length.

## Header words

`[magic, version, n_ops, n_floats, n_ints, text_bytes, flags, epoch, width, height, dpr, reserved]`

- `magic` = `u32::from_le_bytes(*b"OVIY")`.
- `version` = 0.
- `n_ops` counts opcodes (one byte each). `n_floats` and `n_ints` count elements, not bytes. `text_bytes` counts bytes.
- `epoch` is 0 and unused. The hover overlay is a second, separate list in this same format, built apart from the chart's list; it does not use `epoch` either.
- `width`, `height`, `dpr` are `f32` bit patterns (logical size and pixel ratio, for exporters).
- `reserved` = 0.

Flag bits: `1<<0` EMPTY_VIEWPORT, `1<<1` HAD_GAPS, `1<<2` CLAMPED, `1<<3` TRUNCATED_TICKS, `1<<4` DROPPED_OPS.

## Opcodes

| Opcode    | Value | Floats                               | Ints                                     |
| --------- | ----- | ------------------------------------ | ---------------------------------------- |
| ClipRect  | 3     | x, y, w, h                           | none                                     |
| Restore   | 4     | none                                 | none                                     |
| FillRect  | 10    | x, y, w, h, radius                   | rgba                                     |
| RectBatch | 12    | radius, then `4*count` x,y,w,h       | count (first int), then `count` rgba     |
| Line      | 20    | x0, y0, x1, y1, stroke_w             | rgba, dash_id                            |
| Polyline  | 27    | stroke_w, then `2*count` x,y values  | count (first int), rgba, dash_id, flags  |
| Polygon   | 28    | `2*count` x,y values                 | count (first int), rgba                  |
| Text      | 30    | x, y, size                           | rgba, font_id, text_off, text_len, flags |
| Arc       | 31    | cx, cy, r_inner, r_outer, start, end | rgba                                     |

- Opcode numbers are frozen for v0. v0 emits only these nine.
- `Polyline`, `Polygon` and `RectBatch` are the variable-length opcodes: a `Polyline` consumes `1 + 2*count` floats, a `Polygon` `2*count`, a `RectBatch` `1 + 4*count` floats and `1 + count` ints. `Polyline` flags: bit 0 = round caps. A one-point run is stored as two identical points with round caps.
- `rgba` is `0xRRGGBBAA`. `dash_id` 0 means solid; there is no dash table in v0.
- The builder stores a finite negative `radius`, `stroke_w` or text `size` as 0; a non-finite one drops the op and sets DROPPED_OPS.
- `Text` flags: bits 0-1 horizontal align (0 left, 1 center, 2 right); bits 2-3 vertical align (0 top, 1 middle, 2 baseline, 3 bottom); bits 4-5 direction (0 auto, 1 ltr, 2 rtl).
- `text_off` and `text_len` are byte offsets into the text blob. The blob is UTF-8 and is not NUL-terminated.
- `Restore` pops the most recent `ClipRect`. Nesting is allowed. A list must be balanced.
- Every float in a finished list is finite.

## Reading rules

A reader validates first (version, length, opcode operand counts, clip balance, finite floats, text bounds) and rejects the whole list on any failure. The three cursors (opcode, float, int) must end exactly at the header counts. A reader must reject a list whose `Text` lengths sum to more than `text_bytes`.

- **Text:** the reader rejects invalid UTF-8, and text ranges that are out of bounds or do not start and end on a char boundary.
- **Not checked by v0:** the `reserved` and `epoch` header words and the zero padding bytes after the opcodes and the text blob.
- **Check order:** length >= 48, magic, version, total length. Then per op, in order: known opcode, operand counts, clip balance, finite floats, text. Then end-of-list checks: clip balance, finite header floats (`width`, `height`, `dpr`), cursors.
- **Error assignment:** `Truncated` = body shorter than the length rule, or a section size that overflows; `TrailingBytes` = body longer; `CursorMismatch` = too few operands for an op, a `Polyline`, `Polygon` or `RectBatch` count that runs past the floats or ints, or cursors that do not end at the header counts; `TextOutOfBounds` = a `Text` byte range outside the blob, or `Text` lengths that sum to more than `text_bytes`; `BadUtf8` = the range is not valid UTF-8 (this includes a range that starts or ends inside a character); `BadMagic`, `UnsupportedVersion(v)` and `UnknownOpcode(code)` = the header magic, the version word or an opcode byte is not one this reader knows; `UnbalancedClip` = a `Restore` with no open clip, or a clip still open at the end; `NonFiniteFloat` = any float operand or header size is NaN or infinite.
- **Short polylines:** a `Polyline` with fewer than 2 points is accepted by the reader; players must skip it. The builder never writes one.
- **Rect batches:** each rectangle is drawn like a `FillRect` with the batch's radius and its own colour. The builder never writes an empty one.
- **Polygons:** filled with the nonzero rule, closed from the last point to the first. One with fewer than 3 points is accepted and skipped.
- **Arcs:** a slice of a ring, or of a disc when `r_inner` is 0. Angles are in radians, 0 is +x and they grow clockwise. The builder writes `0 <= r_inner <= r_outer` and `0 <= end - start <= 2π`. A reader checks none of these ranges; a player draws nothing when `r_outer <= 0` or `end <= start`.
- **Out-of-range text flags:** a player falls back to Left for horizontal align 3 and Auto for direction 3; the 2-bit vertical field has no out-of-range value. The disassembler prints the raw number.

## Lifetime

A `ListView` from `Builder::finish` is valid only until the next `reset` or `finish`. Use it from one thread, or double-buffer.
