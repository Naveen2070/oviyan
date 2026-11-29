# ADR 0016: Several y axes

Status: accepted 2026-11-29.

## Context

Values with different units and ranges (volts, amperes, degrees) need to be read on one chart with one x axis.

## Decision

- A line chart has up to 4 y axes. Each stands on the left or the right, and each series names one. Without a list there is one left axis, and the display list is byte-identical to the one before this decision.
- On each side the first axis listed touches the plot and later ones stand further out. Each takes a column as wide as its longest label or its unit.
- Units are written upright above their axis. Axes and numbers are grey; on request a unit takes the colour of the first visible series on its axis.
- With one axis, ticks are round values inside the data range plus 5%.
- With two or more, all axes share the same grid rows: each starts on the bottom line and ends on the top line, on a step of 1, 2, 2.5 or 5 times a power of ten. A given `min` or `max` stays exact; with both given the range is cut into equal parts.
- An axis with no visible data shows 0 to 1, unless `min` or `max` is given.
- When the plot gets narrow, every axis is still drawn and the host is warned. The library does not hide axes, rotate the screen or widen its container.
- No display list format change.

## Rejected

- The first axis keeping its own ticks and the others being fitted to its rows: the picture depends on the order, and the code is harder.
- Independent ticks on each axis with grid lines from the first: the other labels float between the lines.
- Hiding axes that do not fit: a line without a readable scale misleads.

## Cost accepted

Rounding to shared rows can leave part of an axis empty, and adding a second axis changes how the first one looks. Several axes take much of a phone screen held upright. Axes scroll away with the plot in a scroll box.

## Values

| Value               | State                                                                |
| ------------------- | -------------------------------------------------------------------- |
| `MAX_Y_AXES`        | 4                                                                    |
| Unit length limit   | 32 bytes of UTF-8                                                    |
| Shared grid rows    | 5 (the core's y tick count)                                          |
| Narrow plot warning | below 120 CSS pixels, with two or more axes, once per chart          |
| `ConfigError` codes | 18 `TooManyAxes`, 19 `InvalidAxisIndex`, 20 `UnitTooLong`            |
| Options blob        | series flag 4 (axis index), tag 4 (one axis), tag 5 (coloured units) |
