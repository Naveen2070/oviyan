# ADR 0006: Legend

Status: accepted for behaviour, 2026-11-25. Values for several series accepted 2026-11-28; legend values open (see below).

## Context

Several series need a legend. Native players and export need the same one; some web hosts want their own.

## Decision

- The core draws the legend into the display list. A host can turn it off and build its own from `getLegendItems()`.
- The core builds one item list (name, colour, visible, order) and uses it for both, so they cannot drift.
- It is shown when two or more series are declared (not only visible), or when requested. Default position bottom; `top` and `right` are options.
- With the legend off, output is byte-identical to the existing goldens.
- Colour follows the series index. Hidden series leave the y domain.
- The `visible` flag exists from 2a and 2c without a public setter; `setSeriesVisible` and legend clicks arrive in step 5.

## Rejected

- A DOM-only legend: native players and export would have none.
- All toggling in step 5 including the data field (adds the field late), or a DOM toggle in step 2 (grows step 2).

## Cost accepted

Two renderers, space reserved in layout, and more measurer calls.

## Values

Owner decides.

| Value                                                                   | Needed before | State                                                                                                               |
| ----------------------------------------------------------------------- | ------------- | ------------------------------------------------------------------------------------------------------------------- |
| Default palette (first colour equals today's `line_rgba`, `0x2C5282FF`) | 2a            | `2C5282` `D9621E` `0A9E86` `8C6D00` `E0609A` `1D7A1D` `8A63F2` `C4262E` (alpha `FF`); series `i` uses entry `i % 8` |
| `MAX_SERIES`                                                            | 2a            | 32                                                                                                                  |
| Series name length limit                                                | 2a            | 256 bytes of UTF-8                                                                                                  |
| `MAX_TOTAL_POINTS`, cap on the summed length of all series              | 2a            | 20,000,000, the hard cap; a chart allows 10,000,000 unless the host raises `maxPoints`                              |
| New `ConfigError` codes and numbers (from 14)                           | 2a, 2c        | 2a: 14 `TooManySeries`, 15 `NameTooLong`, 16 `BarSeriesUnsupported`, 17 `InvalidPointBudget`; 2c open               |
| Legend row cap                                                          | 2c            | open                                                                                                                |
| Legend height cap, as a fraction of the viewport                        | 2c            | open                                                                                                                |
| Swatch size, gaps, padding, font size                                   | 2c            | open                                                                                                                |
| Wrap and truncation rule                                                | 2c            | open                                                                                                                |
| `legend` option shape and its blob tag                                  | 2c            | open                                                                                                                |
| `getLegendItems()` item struct                                          | 2c            | open                                                                                                                |
