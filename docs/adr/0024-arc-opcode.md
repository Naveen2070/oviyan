# ADR 0024: An arc in the display list

Status: accepted, 2026-12-30.

## Context

Pie and donut charts need filled slices of a disc or a ring. The display list had no curved shape.

## Decision

Opcode 31, `Arc`: a centre, an inner and an outer radius, a start and an end angle and one colour. Every reader gets it in the same change, because a reader refuses a whole list on an opcode it does not know.

Slices as polygons were rejected: the facets show and the list is larger.

## Consequences

- A list with an arc needs a reader of the same release.
- Both SVG writers split a sweep over half a turn into two arcs, because one SVG arc cannot close a circle. They do the same sums and round each point to 32 bits first, so they write the same bytes.
- The Rust writer takes its sine and cosine from the core, as the layout does.
