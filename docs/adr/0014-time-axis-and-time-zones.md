# ADR 0014: Time axis and time zones

Status: accepted for the host seam and labels, 2026-11-25. Contract values open (see below).

## Context

Time axes need calendar-aware ticks in local time. `ticks::time_ticks` is UTC with fixed steps only, so this is new code. The core has no time zone database.

## Decision

- The time axis arrives in step 2: 2d (UTC and offset tables) and 2e (host time zones through `Intl`). Both may slip behind steps 3 to 5.
- The host supplies `offset(utc_ms)` in milliseconds as `f64`. The core probes both window ends and bisects only where they differ. Results are clamped to about plus or minus 26 hours; NaN becomes 0.
- A local time inside a daylight saving gap snaps forward to the first valid instant. A repeated local time uses its first occurrence. Weeks start on Monday.
- Every sub-day step uses the offset, so ticks in a half-hour zone land on local hours.
- The core has an English label formatter, used by the goldens. A host formatter may replace it.
- Host callback rules are in [ADR 0005](0005-text-measurer.md).
- No change to the display-list format.

## Rejected

- A host-supplied transition table: must be rebuilt on every zoom and pan.
- Fixed offsets only at first: changes the API later and fails for daylight saving zones.
- English-only labels (no locales) or host-only labels (breaks goldens).

## Cost accepted

A third host callback during layout.

## Open

Owner, needed before 2d.

- Tier codes and the host formatter signature.
- Calendar step table and target tick count rule.
- Bisection stop rule and a cap on offset calls per axis.
- Type of the offset callable and its effect on `build_lines` callers.
- x unit confirmation (epoch milliseconds) and the `xAxis` blob tag.
