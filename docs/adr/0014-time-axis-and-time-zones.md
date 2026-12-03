# ADR 0014: Time axis and time zones

Status: accepted, 2026-12-01. The host seam and labels were accepted 2026-11-25; the contract values below close the open items.

## Context

Time axes need calendar-aware ticks in local time. The core has no time zone database, so the host supplies the offset from UTC.

## Decision

- The time axis arrives in step 2: 2d (UTC and a host offset callback) and 2e (host time zones through `Intl`). Both may slip behind steps 3 to 5.
- **x unit:** epoch milliseconds as `f64`. `xAxis: { type: "time" }` selects the path (options record tag 7, one byte, value 1); linear stays the default. Line charts only.
- **Offsets are solved per tick.** The host supplies `offset(utc_ms)` in milliseconds as `f64`. For each tick boundary the core finds the UTC instant whose local time is that boundary (`local_to_utc`). Answers are clamped to plus or minus 26 hours; NaN becomes 0. At most 512 offset calls per axis per layout; past that the last answer (after cleaning, so 0 after a NaN or a throw) is reused.
- A local time inside a daylight saving gap snaps forward to the first valid instant (bisection to 1 ms). A repeated local time uses its first occurrence. Ticks are kept only inside the window and strictly increasing. Weeks start on Monday.
- Every step uses the offset, so ticks in a half-hour zone land on local hours.
- **Steps**, picked closest to `span / x_ticks` (ties go to the smaller step; a month counts 30.4375 days and a year 365.25 days for the comparison only): seconds 1, 5, 15, 30; minutes 1, 5, 15, 30; hours 1, 3, 6, 12; days 1, 2; week 1; months 1, 3; years 1, 2, 5, 10, 20, 50, 100, then 200, 500, 1000 and on in 1-2-5 steps. If the closest step needs more than 130 boundaries, the next longer one is used. Years align to multiples of the step, 3-month steps start in Jan, Apr, Jul and Oct, and 2-day steps align to an even local day number.
- **Tier codes** (u8, only appended): Year 0, Month 1, Day 2, Hour 3, Minute 4, Second 5. A tick's tier is the largest boundary its own local time sits on.
- **English labels:** Year `2026`; Month `Mar`; Day `Mon 3`; Hour and Minute `10:00` (24 hour); Second `10:00:15`.
- **Host formatter** `formatTick(utcMs, tier)` may replace a label. A throw, a non-string, an empty string or one over 64 bytes falls back to the English label for that tick.
- Host callback rules are in [ADR 0005](0005-text-measurer.md). The offset and formatter callbacks never re-enter the engine.
- No change to the display-list format. The wasm API version goes from 4 to 5.

## Rejected

- A host-supplied transition table: must be rebuilt on every zoom and pan.
- Fixed offsets only at first: changes the API later and fails for daylight saving zones.
- English-only labels (no locales) or host-only labels (breaks goldens).
- Probing both window ends and bisecting for sub-day steps: misses a shift inside the window that moves local hours.

## Cost accepted

A third host callback during layout, with up to 512 calls per axis.

## Not in this step

Two-line labels, locales, per-zoom format strings, sub-second ticks, week numbers, Sunday weeks, a time axis on bars.

## Addendum: time zones from `Intl` (step 2e)

`xAxis.tz` takes an IANA name or `"local"` and becomes the offset callback, in TypeScript only: the core, the display list and the wasm API are unchanged. UTC stays the default. `tz` with `offset`, an unknown zone, or `tz` without a time axis is an `InvalidOption` error, so a typo never draws UTC quietly.

The offset is read by formatting the instant in the zone and rebuilding the local time from its parts (`Intl.DateTimeFormat`, `formatToParts`), exact to the second. Rejected: reading the `longOffset` zone name (needs newer browsers, loses odd historical offsets) and a per-zone transition table (more code and an invalidation story; the upgrade if panning makes per-frame cost matter). Cost: about 18 microseconds per call, cached per second.

Not promised: dates before 1970, whose zone history differs between browsers.

## Addendum: zoom and pan (step 3)

Added 2026-12-03. Zoom and pan recompute the ticks on every frame, which makes the offset cost matter.

- **Minimum span.** A time axis never shows less than 1 second (1000 ms), the finest step above.
- **Offset cache.** The per-second cache inside `offsetFor` is not rebuilt by a viewport change. A data update rebuilds it, which is accepted. At the existing 512-entry cap it evicts the oldest quarter instead of clearing the whole cache.
- **Ladder.** A cold `tz` frame is estimated at about 9 ms per axis (an estimate, not a measurement). Each rung below is built only after the previous one still misses the frame budget on the phone: first a per-zone cache of offset validity intervals, then the per-zone transition table, with a probe spacing of at most about one day.
- Viewport rules are in [ADR 0017](0017-viewport-and-groups.md).
