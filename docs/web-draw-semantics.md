# Web player draw rules

How the Canvas 2D player (`packages/chart/src/player.ts`) draws a [display list](display-list-format.md). Decision: [ADR 0013](adr/0013-draw-semantics.md). Native players should match.

## Surface

- The backing store is `round(css size * dpr)` device pixels, and the CSS size is set back to `backing / dpr`. Layout receives that CSS size and the same `dpr`, so hairlines stay crisp at fractional ratios.
- Each draw clears the whole backing store (the background stays transparent), applies one `dpr` scale, and leaves no saved canvas state behind.
- A device pixel ratio change triggers a new layout.

## Operations

| Operation   | Rule                                                                                                                                                                                                                                                                                                        |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ClipRect`  | save, then clip to the rectangle                                                                                                                                                                                                                                                                            |
| `Restore`   | restore the latest clip; one with no open clip is ignored. Clips left open are closed at the end                                                                                                                                                                                                            |
| `FillRect`  | `roundRect` when `radius` > 0, otherwise `fillRect`                                                                                                                                                                                                                                                         |
| `RectBatch` | each rectangle as a `FillRect`. With a radius, consecutive ones of one colour share one path and one fill; with radius 0, each is its own `fillRect`, except that more than 4,096 opaque ones with every edge on a device pixel are written into one image and drawn with one `drawImage`, the same picture |
| `Line`      | butt caps; not drawn when the width is 0                                                                                                                                                                                                                                                                    |
| `Polyline`  | round joins; round caps when flag bit 0 is set, otherwise butt; skipped with fewer than 2 points or zero width                                                                                                                                                                                              |
| `Polygon`   | the closed path filled with `rgba`, nonzero rule; skipped with fewer than 3 points                                                                                                                                                                                                                          |
| `Text`      | font `"{size}px {family}"`, the same string used to measure; default family `sans-serif`                                                                                                                                                                                                                    |
| `Arc`       | the outer arc clockwise, then the inner arc back (a line to the centre when `r_inner` is 0), closed and filled; skipped when `r_outer <= 0` or `end <= start`                                                                                                                                               |

- `dash_id` other than 0 draws solid.
- A `Polyline` of two equal points with round caps draws a filled circle whose diameter is the stroke width. The overlay uses it for hover markers.
- The hover overlay is a second display list, drawn by the same player on a second canvas stacked above the chart canvas.
- Header flags do not change drawing.
- Colours are written as `#rrggbbaa`.

## Text flags

| Value | Horizontal (`textAlign`) | Vertical (`textBaseline`) | Direction            |
| ----- | ------------------------ | ------------------------- | -------------------- |
| 0     | `left`                   | `top`                     | `inherit` (auto)     |
| 1     | `center`                 | `middle`                  | `ltr`                |
| 2     | `right`                  | `alphabetic` (baseline)   | `rtl`                |
| 3     | `left` (fallback)        | `bottom`                  | `inherit` (fallback) |
