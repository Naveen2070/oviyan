# ADR 0007: X model and axis types

Status: accepted, 2026-11-23; staging revised 2026-11-25; open items closed and staging split 2026-12-03.

## Context

Line and bar layouts use different x models today, which blocks bar zoom and mixed charts.

## Decision

- One numeric x scale serves every chart type, with three axis types: `category`, `value`, `time`.
- A category axis is the same scale with x = 0..n-1, slot width 1, and the category names as labels.
- A bar is centred on its x value; its slot is the closest gap between x values. Lines plot at their x values.
- Bar unification is split in step 3. 3c-i moves bars onto the numeric x scale and regenerates `bar_basic` and `bar_negative`. 3c-ii adds bar zoom. Step 2 leaves bar layout and its two goldens unchanged.
- The mixed chart comes after step 3 and before step 4, so hit-testing is designed with it in view.
- **Signal to the core.** No new tag, setter or API bump. The core reads whether labels were set: labels present means a category axis, none means a value axis whose bar x comes from the series x record. TypeScript sends the categories for a category axis and an empty label set for a value axis.
- **Axis combinations.** A category axis needs `categories` and ignores `x`. A value axis needs finite, sorted `x` and takes no `categories`. A time axis is rejected for bars. Numeric bars carry no labels.
- **Slot.** Computed from all data once per data change, never from the visible window, so zoom does not change bar width in x units. A single bar has slot 1 on both axis types. Tiny gaps get no special rule: the closest gap sets the slot, so one small gap thins every bar at every zoom level. Per-bar widths would remove that cost and are deferred.
- **Duplicate x** keeps the first value and drops the later ones, silently. There is no report channel, so the word "reported" is dropped. **Unsorted x** is code 8. **Several bar series** are rejected, code 16; grouped and stacked bars are not planned.
- **Geometry.** The x domain is `[x_first - slot / 2, x_last + slot / 2]`, or `[-0.5, n - 0.5]` on a category axis. A bar is centred on its x with width `slot * (1 - BAR_PADDING)`; padding sits inside the slot. `BAR_PADDING` stays 0.2 and has no override option. A value axis takes the line chart's x ticks on that domain; a category axis keeps its band scale and label thinning.
- **Bar count.** The cap stays 512 in 3c-i (labels for a category axis, bars for a value axis), code 10 above it; no new code. In 3c-ii the cap is lifted for numeric x, and the chart's point budget is the hard stop, also code 10, as for lines. Above 10,000 bars the web layer calls `console.warn` once per chart.
- **Bar zoom.** The floor uses the mean bar spacing. Y fits the visible bars and includes the baseline 0. Only visible bars are drawn.
- The viewport model is in [ADR 0017](0017-viewport-and-groups.md).

## Rejected

- Categories only, with line points at band centres: cannot zoom or take real x values.
- Numeric-x bars without a shared scale: breaks on unsorted or duplicate x.
- Unification or grouped bars inside step 2: changes every bar inside the riskiest step.
- The mixed chart as the last step: zoom and tooltips might need rework.
- The slot from the visible window: bars would change width while zooming.

## Cost accepted

At the start of 3c-i every bar changes width and position, and `bar_basic` and `bar_negative` are regenerated in one commit that can be reverted alone. Bars no longer touch the plot edges.
