# Oviyan showcase: plain HTML, JS and CSS

A solar plant operations dashboard built with no framework and no TypeScript, bundled by Vite. All values are
generated sample data from `@oviyan-showcase/shared`; nothing is measured.

## Run it

From the repo root, after `pnpm setup:all` (or once `packages/chart/dist` exists):

```sh
pnpm --filter @oviyan-showcase/vanilla dev      # opens the dev server
pnpm --filter @oviyan-showcase/vanilla build    # writes dist/
pnpm --filter @oviyan-showcase/vanilla preview  # serves dist/
```

## Files

| File              | What it holds                                                              |
| ----------------- | -------------------------------------------------------------------------- |
| `index.html`      | The page shell and the markup of all three views                           |
| `src/main.js`     | Tabs kept in the URL hash; each view is set up when first shown, then kept |
| `src/plant.js`    | Plant monitor                                                              |
| `src/report.js`   | Energy report                                                              |
| `src/explorer.js` | High-rate explorer, loaded with its data only when its tab first opens     |
| `src/common.js`   | Font stack, India time and duration formatting, tooltip options            |

## Oviyan APIs used

`createChart` draws a chart into its element and follows the element's size. Input and the tooltip are separate
entries attached to the returned handle: `attachInteraction(chart, { drag, slider, tooltip })` from
`@oviyan/chart/interact` and `attachHover(chart, () => ({ tooltip }))` from `@oviyan/chart/hover`. Each returns
the function that removes it.

- **Plant monitor:** a time axis with `tz` and `minRange`; three line series on three `yAxis` entries with
  `colorAxisUnits`; a bottom `line` legend with toggling; `setViewport` for the quick ranges, `clearViewport` for
  Reset, `onViewportChange` for the readout; the drag mode is changed by attaching the input again.
- **Energy report:** two bar series and a line on a category axis, the line on a right axis with `min` and `max`;
  controlled `hiddenSeries` with `onHiddenSeriesChange`, kept in step with the checkboxes.
- **High-rate explorer:** three charts of one million points each in one `group`, so they share a window; a solo
  tooltip; a slider on the bottom chart only; `setViewport` on any member moves all three.

Every chart gets `fontFamily` equal to the CSS `--font` stack, so the labels it measures are the ones it draws.
