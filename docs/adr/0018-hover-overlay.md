# ADR 0018: Hover overlay and hit-testing

Status: accepted, 2026-12-04.

## Context

Step 4 shows a tooltip when the user points at a chart. The core owns layout, so it must find what the pointer is on. The display list stays a pure replay format.

## Decision

- **Core finds the hits.** `hit_test(px, py, mode)` runs on the records of the last build and returns the hits and the nearest one. It also builds a second, separate overlay display list: a crosshair, a translucent fill over each hit bar and one round marker per hit, drawn in that order so a marker stays on top of a bar fill. Each `Hit` carries its bar rectangle (`Hit.bar`) so the overlay needs no series. The overlay is built by its own builder, apart from the base list, which is never touched. A marker is a zero-length `Polyline` with round caps ([draw semantics](../web-draw-semantics.md)). No new opcode, no version change.
- **Two modes.** Grouped lists every series with a point within 24 CSS px of the anchor column. Solo returns only the nearest hit, within 40 CSS px. `nearest` is also set in grouped mode.
- **No epoch counter.** JS and wasm are single threaded and the query runs as the last step of the frame, after the base draw, so an answer cannot be stale. The web layer tags the overlay with the viewport `seq` of ADR 0017. The header `epoch` word stays 0 and unused.
- **Host draws the box.** The web layer draws the overlay on a second canvas and shows a replaceable DOM tooltip box. A chart with no `tooltip` option is unchanged and does not load the hover entry.
- **Size rule.** Wasm may grow to 88,000 B gzip; each raise is recorded here with its cost. JS and interact limits are raised only from measured numbers, by the owner. The cut order planned for a limit that could not be met (long-press follow, then solo mode, then the second canvas) was not needed: all of it shipped.
- **Tuned values.** The long-press time (350 ms), the movement slop (8 px) and the reaches (24 px grouped, 40 px solo) are the first values chosen. None changed after the check on a real phone (Chrome on an Android phone, with a real finger).
- **Pan slop.** While a tooltip is set, the interact entry starts a pan only after 8 px, so a tap and a long press are not pans (see the amendment in [ADR 0017](0017-viewport-and-groups.md)).

## Consequences

Sizes at the end of the step and the costs of each raise:

- Wasm limit raised from 85,500 to 88,600 B gzip for the core hit-testing and the FFI. The first build was 89,971 B; replacing `f64::hypot` (which links a software `fma`) saved 1,474 B, and `wasm-opt -Oz` was worse than `-O3`. Final: 88,424 B of 88,600 (a lone bar series now reports its legend item, +41 B).
- Main JS limit raised from 15,000 to 15,500 B gzip (owner, 2026-12-04) for the bridge call, tooltip option checks and control access: 14,892 to 15,193 B (+301 B); the hover, wrapper and mount code did not change it. Final: 15,193 of 15,500.
- Hover entry limit (`hoverJsGzip`) set to 2,650 B and then raised to 3,000 B (owner, 2026-12-04) for long-press follow: 2,510 to 2,812 B (+302 B: touch state machine about 186 B, gesture channel lookup 50 B, context menu and selection suppression 36 B, claim 17 B, scroll block 13 B). The interact entry went from 2,676 to 2,857 B of its 2,867 B limit (gesture channel and the gated pan slop). The `internal` entry has its own gate (`internalJsGzip`, 1,200 B): 1,118 B.
- Accepted costs of touch support: the hover entry registers one non-passive `touchmove` listener for the canvas's life (it only calls `preventDefault` while following), which on Chrome Android makes the canvas a blocking touch region and can add a little latency to a page scroll that starts on the chart. The context menu is blocked for every pointer type while a tooltip is enabled, so desktop right-click "Save image" is lost on such a chart.

Baseline before the work: wasm 85,399 B, JS 14,815 B, interact 2,676 B.

Amendment, 2026-12-11: hiding a series (see [ADR 0019](0019-legend-toggle.md)) needs no new staleness signal. The tooltip's draw hook re-queries after every draw, and a hidden series gets no hit. A toggle does not bump the viewport `seq`. The size limits of the legend toggle are recorded in ADR 0019.
