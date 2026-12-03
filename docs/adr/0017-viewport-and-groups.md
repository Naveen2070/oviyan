# ADR 0017: Viewport and groups

Status: accepted, 2026-12-03.

## Context

A chart shows all of its data. Step 3 lets the host and the user choose the visible part of the x axis, and lets several charts share one window. Step 4 needs a per-chart counter that says when the window changed.

## Decision

- **Viewport.** The visible x window `{ min, max }`, in x units: epoch milliseconds on a time axis, the index on a category axis, the value on a value axis. Y always fits the visible window; an explicit `yAxis.min` or `max` wins; an empty window or one with only gaps uses the existing 0 to 1 rule. Not related to the core's `InvalidViewport`, which is the chart's pixel size.
- **Two layers.** The request is stored as given: per chart, or per group. Each chart derives its own used window from the request, its data and its limits, in TypeScript, and never writes it back. A request equal to the chart's current request is a no-op. Reversed input is swapped; NaN, infinity or a value beyond 1e17 is rejected with code 1002 and the previous request stays. Removing the `viewport` prop keeps the request; `clearViewport()` unsets it.
- **Wire.** `WasmChart.set_viewport(min, max)` and `clear_viewport()`, wasm API 5 to 6, in the same commit as `bridge.ts`. No options blob tag. The window is stored on `WasmChart` outside `Options`, so `set_options` cannot drop it. Wasm receives the used window, never the request. The core stays stateless and does no clamping. A viewport change copies no data and rebuilds no pyramid.
- **Clamp** (`viewport.ts`). Without a request the used window is the whole data extent (`maxRange` limits requests, not the unzoomed view). With one, the width is the requested width limited by `xAxis.maxRange` and the extent, then raised to the minimum width, so the minimum wins. The minimum width is the largest of the floor (5 times the mean point spacing: the extent over all series divided by the longest series' point count minus 1), `xAxis.minRange` and 1000 ms on a time axis. The floor applies only when a set reduces the width; a pan keeps the width; a zoom in never becomes a zoom out. The window then shifts to stay inside the data edges, and never shrinks. An extent narrower than the minimum gives the whole extent. The 5-point guarantee is approximate.
- **Events.** `{ min, max, seq, final }`, at most one per chart per animation frame, reporting the used window. `seq` is a per-chart counter that never resets and rises by one in each frame whose used window changed. A mount emits nothing. In step 3a every event has `final: true`. Feeding events back into the `viewport` prop is unsupported in 3a.
- **Groups.** A web-layer `Map` joins charts by string id (`group`), x only. Each chart fits its own y. A joiner adopts the group's request, else its own `viewport`, else its `defaultViewport`. The last request set wins. The only join check is time against non-time; a failed join reports 1002 and the chart draws standalone. Different `tz` or `offset` values may link, because the request is epoch milliseconds in every zone. The group is deleted when its last member leaves. A leaver keeps a copy of the group's request, never its used window.
- **Reset.** Returns to `defaultViewport` if given, else clears the request; one action for the button, double-click and the Home or 0 key.
- **Input.** Pointer, keyboard, slider and accessibility code lives in the lazy `@oviyan/chart/interact` entry (see ADR 0012). It is off until the host sets `interactive`; `drag` is `"pan"` (default) or `"zoom"`.
- **Bars.** Bar zoom and the numeric bar x scale are in [ADR 0007](0007-x-model-and-axis-types.md). Until bar zoom lands, a bar chart stores the request and draws all bars.
- **Names, confirmed 2026-12-03.** Options: `viewport`, `defaultViewport`, `group`, `interactive`, `drag`, `onViewportChange`, `xAxis.minRange`, `xAxis.maxRange`. Handle: `getViewport`, `setViewport`, `clearViewport`, `subscribe`. React `useViewport`; Angular `viewportChange` and `viewport$`.
- Step 4 defines the display-list epoch word. Step 3 guarantees only `seq`.

## Rejected

- A new options blob tag for the live window: the window changes every frame and `set_options` replaces the whole value.
- The host owning the window through `xAxis.min` and `xAxis.max`: gives no clamp, events or reset.
- The group registry in wasm or the core: needs state and events in a layer that has neither.
- Clamping in wasm: needs new exports to read x and a second boundary crossing per frame.
- An explicit group object instead of a string id: more API for no gain at this size.
- The chart writing its used window back into the request: linked charts would drift and echoes would loop.
- Moving a bitmap during a gesture: blurs text and ticks, and the display list is replay-only.

## Cost accepted

Linked charts can draw slightly different windows, because each applies its own data and limits. A line can clip at the left edge, because the y fit ignores the left-context sample the downsampler adds. Each chart keeps its own series copy.

## Values

| Value                   | State                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Wasm API version        | 6                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Viewport limit          | within plus or minus 1e17                                                                                                                                                                                                                                                                                                                                                                                             |
| Floor                   | 5 times the mean point spacing                                                                                                                                                                                                                                                                                                                                                                                        |
| Time axis minimum width | 1000 ms                                                                                                                                                                                                                                                                                                                                                                                                               |
| Core entry size limit   | 14,000 B gzip (13,715 B measured with linked charts); above it the author decides                                                                                                                                                                                                                                                                                                                                     |
| Frame budget, 1M points | p95 JS time from the start of layout to the end of the replay, 16 ms (one chart, desktop i7-1255U, six linked); 16 ms (one chart, phone I2221); 33 ms (six linked, phone). Measured on the desktop, 2026-12-03: 1.0 ms (one chart) and 2.4 ms (six linked), 1.1 and 2.4 ms with `tz`. Measured on the phone I2221, 2026-12-03: 5.1 ms (one chart) and 6.2 ms (six linked), 6.5 and 7.0 ms with `tz`. Both budgets met |
| Memory test             | six charts at about 1.4M points each; limit set from the first measurement plus 10%. First measurement, desktop Chromium, 2026-12-03: 199.3 MB peak, 193.9 MB with the six charts drawn; limit not set yet                                                                                                                                                                                                            |
| 1002 causes             | invalid request; invalid limit; time chart joining a non-time group, or the reverse                                                                                                                                                                                                                                                                                                                                   |
