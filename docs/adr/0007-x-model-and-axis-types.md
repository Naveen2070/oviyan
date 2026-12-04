# ADR 0007: X model and axis types

Status: accepted, 2026-11-23; staging revised 2026-11-25; open items closed and staging split 2026-12-03; bar zoom closed 2026-12-03.

## Context

Line and bar layouts use different x models today, which blocks bar zoom and mixed charts.

## Decision

- One numeric x scale serves every chart type, with three axis types: `category`, `value`, `time`.
- A category axis is the same scale with x = 0..n-1, slot width 1, and the category names as labels.
- A bar is centred on its x value; its slot is the closest gap between x values. Lines plot at their x values.
- Bar unification is split in step 3. 3c-i moves bars onto the numeric x scale and regenerates `bar_basic` and `bar_negative`. 3c-ii adds bar zoom. Step 2 leaves bar layout and its two goldens unchanged.
- The mixed chart comes after step 3 and before step 4, so hit-testing is designed with it in view.
- **Signal to the core.** No new tag, setter or API bump. The core reads whether labels were set: labels present means a category axis, none means a value axis whose bar x comes from the series x record. TypeScript sends the categories for a category axis and an empty label set for a value axis.
- **Axis combinations.** A category axis needs `categories` and ignores `x`. A value axis needs finite, sorted `x` and takes no `categories`. A time axis is allowed for bars (amended 2026-12-04): a bar is centred on the x the host gives, like a value axis. Numeric bars carry no labels.
- **Slot.** Computed from all data once per data change, never from the visible window, so zoom does not change bar width in x units. A single bar has slot 1 on both axis types. Tiny gaps get no special rule: the closest gap sets the slot, so one small gap thins every bar at every zoom level. Per-bar widths would remove that cost and are deferred.
- **Duplicate x** keeps the first value and drops the later ones, silently. There is no report channel, so the word "reported" is dropped. **Unsorted x** is code 8. **Several bar series** are grouped side by side (amended 2026-12-04; was: rejected with code 16, grouped and stacked bars not planned). Grouped bars need the same x in every bar series: a different length is code 9, the same length with different values is the new code 21. Code 16 is reserved and no longer returned. Stacked bars are deferred.
- **Mixed chart (2026-12-04).** One chart may hold any mix of line series and bar series on one x scale, the existing y axes, the legend, the time axis and the window. A chart of only lines or one plain bar series keeps its output byte for byte. The core has one entry point that routes a chart; the display list does not change. The API rules are written in `docs/web-api.md` when the feature lands.
- **Geometry.** The x domain is `[x_first - slot / 2, x_last + slot / 2]`, or `[-0.5, n - 0.5]` on a category axis. A bar is centred on its x with width `slot * (1 - BAR_PADDING)`; padding sits inside the slot. `BAR_PADDING` stays 0.2 and has no override option. A value axis takes the line chart's x ticks on that domain; a category axis keeps its band scale and label thinning.
- **Bar count.** The cap stayed 512 in 3c-i (labels for a category axis, bars for a value axis), code 10 above it. In 3c-ii it applies to a category axis only. A value axis is limited by `MAX_BARS` (`MAX_SECTION_LEN / 8`, 524,288) on the bars drawn in the window, code 10 again, no new code: a `FillRect` takes 5 floats and 1 int, and the builder would otherwise drop operations silently. Above 10,000 bars the web layer calls `console.warn` once per chart lifetime (not recommended; see BASELINE for the frame time).
- **Bar zoom (3c-ii).** With a window the x domain is the window itself. A bar is visible when any part of its width (`slot * (1 - BAR_PADDING)`) reaches into it, found by binary search on the sorted x. A bar cut by the edge is clamped to the plot box in the core, so no clip operation was added and the display list is unchanged. Y fits the visible finite values with 0 inside; a window with no bar gives the 0 to 1 rule; an explicit `yAxis` range wins. Category labels are drawn for the bars whose centre is in the window. The floor uses the mean bar spacing, so a chart of five bars or fewer cannot be zoomed in. The whole extent of a bar chart on the web side is padded by half a slot (`[-0.5, n - 0.5]` or `[x_first - slot / 2, x_last + slot / 2]`), the domain drawn with no request, so a request equal to the whole extent draws what no request draws and panning to an edge never cuts the outer bar. The slot and the duplicate merge still cost O(n) per build; caching them per data change is the upgrade path if a frame misses its budget.
- The viewport model is in [ADR 0017](0017-viewport-and-groups.md).

## Rejected

- Categories only, with line points at band centres: cannot zoom or take real x values.
- Numeric-x bars without a shared scale: breaks on unsorted or duplicate x.
- Unification or grouped bars inside step 2: changes every bar inside the riskiest step.
- The mixed chart as the last step: zoom and tooltips might need rework.
- The slot from the visible window: bars would change width while zooming.

## Cost accepted

At the start of 3c-i every bar changes width and position, and `bar_basic` and `bar_negative` are regenerated in one commit that can be reverted alone. Bars no longer touch the plot edges.

Mixed chart (2026-12-04): the shared code path must fit in the size limits. Sizes before the work (gzip): wasm 81,155 B, JS 14,631 B, interact 2,676 B; limits 81,993, 15,000 and 2,867. A stub of the mixed path measured wasm 83,620 B. The owner set the ceiling at wasm 85,500 B gzip (+4.3% over the old limit); the limit file is raised to the measured size plus a small margin only when the real path is built. Routing a pure chart through the new entry point must not change its output.
