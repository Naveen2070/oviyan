# Web player draw rules

How the Canvas 2D player (`packages/chart/src/player.ts`) draws a [display list](display-list-format.md). Decision: [ADR 0013](adr/0013-draw-semantics.md). Native players should match.

## Surface

- The backing store is `round(css size * dpr)` device pixels, and the CSS size is set back to `backing / dpr`. Layout receives that CSS size and the same `dpr`, so hairlines stay crisp at fractional ratios.
- Each draw clears the whole backing store (the background stays transparent), applies one `dpr` scale, and leaves no saved canvas state behind.
- A device pixel ratio change triggers a new layout.

## Operations

| Operation  | Rule                                                                                                           |
| ---------- | -------------------------------------------------------------------------------------------------------------- |
| `ClipRect` | save, then clip to the rectangle                                                                               |
| `Restore`  | restore the latest clip; one with no open clip is ignored. Clips left open are closed at the end               |
| `FillRect` | `roundRect` when `radius` > 0, otherwise `fillRect`                                                            |
| `Line`     | butt caps; not drawn when the width is 0                                                                       |
| `Polyline` | round joins; round caps when flag bit 0 is set, otherwise butt; skipped with fewer than 2 points or zero width |
| `Text`     | font `"{size}px {family}"`, the same string used to measure; default family `sans-serif`                       |

- `dash_id` other than 0 draws solid.
- Header flags do not change drawing.
- Colours are written as `#rrggbbaa`.

## Text flags

| Value | Horizontal (`textAlign`) | Vertical (`textBaseline`) | Direction            |
| ----- | ------------------------ | ------------------------- | -------------------- |
| 0     | `left`                   | `top`                     | `inherit` (auto)     |
| 1     | `center`                 | `middle`                  | `ltr`                |
| 2     | `right`                  | `alphabetic` (baseline)   | `rtl`                |
| 3     | `left` (fallback)        | `bottom`                  | `inherit` (fallback) |
