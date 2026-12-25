# ADR 0022: A filled polygon in the display list

Status: accepted, 2026-12-25.

## Context

Area series need the region between a line and a base filled. The display list had no filled shape but the rectangle.

## Decision

Opcode 28, `Polygon`: `count` points and one colour, filled with the nonzero rule. Every reader gets it in the same change, because a reader refuses a whole list on an opcode it does not know.

Thin rectangles side by side were rejected: the top edge steps, and they cost five floats and one operation per column against two floats per point.

## Consequences

- A list with a polygon needs a reader of the same release.
- The builder writes one polygon per run of finite points, so a gap in the data is a gap in the fill.
- The nonzero rule fills both sides of a series that crosses its base, on the canvas and in SVG alike.
