# ADR 0013: Draw semantics

Status: accepted, 2026-11-27.

## Context

The display-list format leaves some drawing choices to the player.

## Decision

- Line joins are `round`. Caps are `butt` unless the polyline's round-caps flag is set.
- The canvas backing store is sized so hairlines stay crisp at fractional device pixel ratios, and layout receives the same ratio the canvas uses.
- A device pixel ratio change triggers a new layout.
- Text is drawn with the same font string the measurer used.
- A polyline with fewer than 2 points is skipped. Horizontal align 3 falls back to left and direction 3 to auto, as in [`display-list-format.md`](../display-list-format.md).

## Rejected

- `miter` joins: huge spikes on min/max data.
- `bevel` joins: also safe, but corners look cut on thick lines.

## Cost accepted

Round joins cost a little more to draw than bevel joins.

## Details

The full rules (backing store, text flags, rectangles, dashes, formats) are in [`web-draw-semantics.md`](../web-draw-semantics.md), accepted 2026-11-27.
