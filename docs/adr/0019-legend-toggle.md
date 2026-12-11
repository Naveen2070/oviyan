# ADR 0019: Legend toggling

Status: accepted, 2026-12-11.

## Context

A chart with several series is hard to read when they overlap or differ a lot in size. A viewer wants to hide a series, show it again, or see one series alone. A host wants to set that view from code. The core already skips a hidden series in layout, the y fit, bar slots and hit-testing, but nothing sets the `visible` flag, and the web layer cannot map a legend click to an item.

## Decision

- **Key.** A series is named by `Series.id`, or `"#" + index` (0-based) when it has none. An explicit id is 1 to 256 UTF-16 code units, may not start with `#`, and may not repeat; otherwise `checkOptions` returns 1002. Names are not keys: they can be empty, duplicated or translated.
- **State.** `hiddenSeries` (a string array) makes the chart controlled. `defaultHiddenSeries` gives an uncontrolled start. `onHiddenSeriesChange(keys)` fires for viewer gestures only, once per real change, never on mount and never for a host change. A controlled chart does not change by itself; a host that ignores the event vetoes the click. Keys that match no series are kept and ignored.
- **Gestures.** Click, tap, Enter and Space toggle. Shift, Alt or Cmd plus click (Ctrl on Windows and Linux) or Shift plus Enter or Space solos a series; a solo on the only visible series shows all. A viewer cannot hide the last visible series (its button gets `aria-disabled`); a host can hide all.
- **Failed un-hide.** If showing a series makes the build fail, the chart reports the error through `onError`, keeps the last good canvas and shows the state of the mask that last built. It does not change the stored or host set and fires no second event. A gesture reads the drawn state, so a second click on the same entry retries. `onError` fires once per distinct failing mask.
- **Wire.** The hidden set is sent as a `u32` mask by `set_hidden(mask)` (32 equals `MAX_SERIES`). It is not in the options blob and not in `add_series`, so a toggle costs one layout with no data upload and no pyramid rebuild. Wasm API 9; the strict equality check means new JavaScript needs the new `.wasm` (error 1001 otherwise).
- **Rectangles.** The core returns one rectangle per legend item (`x, y, width, height`, CSS pixels, in the legend content frame), a `rect` field on `LegendItem`, appended to the `legend_box` vector after its six numbers. No new wasm export. Players find a clicked item the same way on every platform.
- **Hidden look.** A hidden item keeps its place and is drawn with the alpha of its mark and text multiplied by 0.4. Same ops, same count. With nothing hidden, output is byte-identical to before.
- **Legend DOM.** With toggling on, the web layer places one plain `<button aria-pressed>` per rectangle over the legend canvas (one Tab stop each); the canvas becomes `aria-hidden`. Toggling is on by default for a chart with a legend and two or more series; `legend.toggle: false` turns it off.
- **x extent.** While the sent mask is non-zero the web layer sends an explicit x window, so the axis does not rescale when the series that spans it is hidden.
- **Not in this step.** Animation, remembering the choice across loads, group-wide toggling, `setHiddenSeries` and `getHiddenSeries`, and legend toggling in exported images.

## Consequences

- Up to 32 Tab stops on a chart with many series; the legend DOM of existing pages gains buttons (`legend.toggle: false` restores the old legend). Rows are about 22 px high, below the 24 px WCAG 2.2 AA target size; widening them would change every legend golden.
- The stored set and the drawn state can disagree after a failed un-hide until the next successful build.
- **Size.** Gzipped, measured at the end of the work, against the limits in `scripts/size-thresholds.json`: wasm 88,794 B (limit raised from 88,600 to 88,900), main JS 16,422 B (15,277 before the web state and buttons; limit raised from 15,500 to 16,600), internal 1,186 B (limit 1,200, unchanged), interact 2,857 B and hover 2,812 B (unchanged). Each limit was raised only with the author's approval of the measured number, rounded up as in ADR 0018.
- **Final values.** The dimming alpha is 0.4, computed in integers as `(a * 4 + 5) / 10` on the low byte of the colour (255 becomes 0x66). Core layout and hit-testing cost is unchanged: `perf_line` p50 0.064 ms and `perf_hit` worst p50 0.0025 ms at 5M points.
- **Not checked yet.** Shift plus Enter or Space in Firefox and WebKit, and a tap and a swipe over the legend on a phone, are hand checks that have not been run. The swipe case has no automated test.
