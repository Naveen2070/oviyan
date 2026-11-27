# ADR 0007: X model and axis types

Status: accepted, 2026-11-23; staging revised 2026-11-25.

## Context

Line and bar layouts use different x models today, which blocks bar zoom and mixed charts.

## Decision

- One numeric x scale serves every chart type, with three axis types: `category`, `value`, `time`.
- A category axis is the same scale with x = 0..n-1, slot width 1, and the category names as labels.
- A bar is centred on its x value; its slot is the closest gap between x values. Lines plot at their x values.
- Bar unification starts step 3, together with bar zoom. Step 2 leaves bar layout and its two goldens unchanged.
- The mixed chart comes after step 3 and before step 4, so hit-testing is designed with it in view.

## Rejected

- Categories only, with line points at band centres: cannot zoom or take real x values.
- Numeric-x bars without a shared scale: breaks on unsorted or duplicate x.
- Unification or grouped bars inside step 2: changes every bar inside the riskiest step.
- The mixed chart as the last step: zoom and tooltips might need rework.

## Cost accepted

At the start of step 3 every bar changes width and position, and `bar_basic` and `bar_negative` are regenerated.

## Open

Owner, needed before step 3.

- Slot rules for a single bar, duplicate x, tiny gaps and unsorted x, and whether the slot comes from the visible window or all data.
- Default padding, the override option, the bar count cap and its error code.
- Whether several bar series are grouped, stacked or rejected.
