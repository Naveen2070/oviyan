# ADR 0006: Legend

Status: accepted for behaviour, 2026-11-25. Values for several series accepted 2026-11-28. Positions changed and legend values accepted 2026-11-29.

## Context

Several series need a legend. Native players and export need the same one; some web hosts want their own. Many or long names must not squash the plot.

## Decision

- The core draws the legend. A host can turn it off and build its own from `getLegendItems()`.
- The core builds one item list (name, colour, unit, axis, visible) and uses it for both, so they cannot drift.
- It is shown for two or more declared series (not only visible ones), or when requested.
- It stands at the bottom (default), left or right. There is no `top`.
- It has a limited size and scrolls. The core reserves its box, lays the chart out in the rest, and writes the legend into a **second display list** as large as its whole content. The host shows that list in a scroll box of its own platform and draws an arrow button at each end; there is no scrollbar. The display list format does not change.
- A bottom legend is a grid (default) or a single line; a side legend is one column.
- Names are cut between grapheme clusters, found with the `unicode-segmentation` crate, the core's second runtime dependency.
- With the legend off, output is byte-identical to a chart without one. The core's default is off; the web package decides when to ask for it.
- Colour follows the series index. Hidden series leave the y domain and stay in the legend.
- A hidden series stays in the legend with its mark and text drawn at 40% alpha, in the same place. Viewers hide, show or solo a series from the legend; see [ADR 0019](0019-legend-toggle.md). There is no `setSeriesVisible`: the host sets the hidden set with `hiddenSeries`.

## Rejected

- A DOM-only legend: native players and export would have none.
- One display list, redrawn at a scroll offset: every platform would build drag, wheel and momentum scrolling by hand.
- Showing only what fits with a "+12 more" entry, or letting the legend grow: series become unreachable, or the plot is squashed.
- Cutting names between characters: a name in Tamil, Hindi or an emoji sequence would break.
- All toggling in step 5 including the data field (adds the field late), or a DOM toggle in step 2 (grows step 2).

## Cost accepted

Two renderers and two canvases on the web, space reserved in layout, more measurer calls, and the Unicode tables in the engine's size. A chart with two or more series that had no legend now has one and a smaller plot; `legend: false` restores it.

## Not covered yet

More than eight palette colours, `getLegendItems()` on the framework components, and the legend in exported images.

Amendment, 2026-12-04: legends on bar and mixed charts are now drawn. A bar series has a filled 12 x 8 mark, a line keeps 12 x 3, and `getLegendItems()` items carry a `kind`. Error 16 is no longer returned.

## Values

Sizes are CSS pixels and include the two 20 px arrow strips.

| Value                                                                   | State                                                                                                                                                                          |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Default palette (first colour equals the default `line_rgba`, `2C5282`) | `2C5282` `D9621E` `0A9E86` `8C6D00` `E0609A` `1D7A1D` `8A63F2` `C4262E` (alpha `FF`); series `i` uses entry `i % 8`                                                            |
| `MAX_SERIES`                                                            | 32                                                                                                                                                                             |
| Series name length limit                                                | 256 bytes of UTF-8                                                                                                                                                             |
| `MAX_TOTAL_POINTS`, cap on the summed length of all series              | 20,000,000, the hard cap; a chart allows 10,000,000 unless the host raises `maxPoints`                                                                                         |
| New `ConfigError` codes (from 14)                                       | 14 `TooManySeries`, 15 `NameTooLong`, 16 `BarSeriesUnsupported` (reserved since 2026-12-04), 17 `InvalidPointBudget`; the legend adds none                                     |
| Row height                                                              | font size x 1.8, rounded up; between the arrows only whole rows show                                                                                                           |
| Bottom grid height                                                      | 106 by default (three rows), at most 160                                                                                                                                       |
| Side width                                                              | 140 by default, 60 to 220                                                                                                                                                      |
| Share of the chart                                                      | at most half its height (bottom) or 40% of its width (side); no legend when one row does not fit                                                                               |
| Mark, gaps, padding, font                                               | mark 12 x 3, 6 to the text, 12 between columns or line items, 4 left and right; the chart's font size and colour                                                               |
| Columns and truncation                                                  | equal columns as wide as the widest item; an item at most 200 (a side legend: its column), the unit never cut (an item or a side legend widens for it, within the side limits) |
| Unit after the name                                                     | `name (unit)`, with two or more y axes                                                                                                                                         |
| Option shape and blob tag                                               | [`docs/web-api.md`](../web-api.md#legend), tag 6                                                                                                                               |
| `getLegendItems()` item                                                 | `name`, `color`, `unit`, `axis`, `visible`, `kind`, `id`                                                                                                                       |
