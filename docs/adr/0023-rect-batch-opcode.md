# ADR 0023: A rectangle batch in the display list

Status: accepted, 2026-12-25.

## Context

A scatter series draws many dots of one size. Each needs only a place and a colour.

## Decision

Opcode 12, `RectBatch`: one corner radius, `count` rectangles and a colour for each. A dot is a square with a radius of half its side. Every reader gets it in the same change, because a reader refuses a whole list on an opcode it does not know.

A `Circle` opcode was rejected: it is one more opcode in every reader and writer, and a heatmap needs rectangles anyway. One `FillRect` per dot was rejected: it costs five floats and one operation a dot against four floats, and the player cannot fill many of them at once.

## Consequences

- A list with a batch needs a reader of the same release.
- The colour is stored once per rectangle, so a series of one colour repeats it.
- Round dots of one colour are filled as one path, so see-through dots that overlap inside it do not add up.
- Above 5,000 dots on a chart the core sends radius 0, and a canvas fills each square on its own: in desktop Chromium that holds one frame at 16,000 dots, where one path of circles took three. See-through square dots that overlap do add up.
