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
- `epoch` is 0 until the overlay list exists.
- `width`, `height`, `dpr` are `f32` bit patterns (logical size and pixel ratio, for exporters).
- `reserved` = 0.

Flag bits: `1<<0` EMPTY_VIEWPORT, `1<<1` HAD_GAPS, `1<<2` CLAMPED, `1<<3` TRUNCATED_TICKS, `1<<4` DROPPED_OPS.

## Opcodes

| Opcode   | Value | Floats                              | Ints                                     |
| -------- | ----- | ----------------------------------- | ---------------------------------------- |
| ClipRect | 3     | x, y, w, h                          | none                                     |
| Restore  | 4     | none                                | none                                     |
| FillRect | 10    | x, y, w, h, radius                  | rgba                                     |
| Line     | 20    | x0, y0, x1, y1, stroke_w            | rgba, dash_id                            |
| Polyline | 27    | stroke_w, then `2*count` x,y values | count (first int), rgba, dash_id, flags  |
| Text     | 30    | x, y, size                          | rgba, font_id, text_off, text_len, flags |

- Opcode numbers are frozen for v0. v0 emits only these six.
- `Polyline` is the only variable-length opcode: it consumes `1 + 2*count` floats. Its flags: bit 0 = round caps. A one-point run is stored as two identical points with round caps.
- `rgba` is `0xRRGGBBAA`. `dash_id` 0 means solid; there is no dash table in v0.
- `Text` flags: bits 0-1 horizontal align (0 left, 1 center, 2 right); bits 2-3 vertical align (0 top, 1 middle, 2 baseline, 3 bottom); bits 4-5 direction (0 auto, 1 ltr, 2 rtl).
- `text_off` and `text_len` are byte offsets into the text blob. The blob is UTF-8 and is not NUL-terminated.
- `Restore` pops the most recent `ClipRect`. Nesting is allowed. A list must be balanced.
- Every float in a finished list is finite.

## Reading rules

A reader validates first (version, length, opcode operand counts, clip balance, finite floats, text bounds) and rejects the whole list on any failure. The three cursors (opcode, float, int) must end exactly at the header counts. A reader must reject a list whose `Text` lengths sum to more than `text_bytes`.

## Lifetime

A `ListView` from `Builder::finish` is valid only until the next `reset` or `finish`. Use it from one thread, or double-buffer.
