# Oviyan showcase: React

A solar plant operations dashboard built with React 18, TypeScript and Vite, drawn with `@oviyan/react`. All values
are generated sample data from `showcase/shared/data.js`; nothing is measured.

## Run it

From the repository root (after `pnpm setup:all`, or with `packages/chart/dist` and `packages/react/dist` built):

```sh
pnpm --filter @oviyan-showcase/react dev     # dev server, opens the page
pnpm --filter @oviyan-showcase/react build   # type-check, then build into showcase/react/dist
```

## What each view uses

| View                             | Oviyan APIs                                                                                                                                                                                                |
| -------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Plant monitor (`#plant`)         | `Chart` with a time axis (`tz`, `minRange`), three y axes, `colorAxisUnits`, a `line` legend, `interactive`, `drag`, `slider`, grouped `tooltip`; a ref for `setViewport` / `clearViewport`; `useViewport` |
| Energy report (`#report`)        | `Chart` with two bar series and a line on a category axis, a right axis with `min` / `max`, controlled `hiddenSeries` with `onHiddenSeriesChange`                                                          |
| High-rate explorer (`#explorer`) | Three `Chart`s of 1,000,000 points each linked with `group`, solo `tooltip`, `slider` on the bottom one; `useViewport` on that one for the window                                                          |

## Files

- `src/App.tsx`: page shell and tabs. The tab is kept in the URL hash; a view mounts the first time it is shown and is
  then hidden, not unmounted, so its charts keep their data and window.
- `src/PlantView.tsx`, `src/ReportView.tsx`, `src/ExplorerView.tsx`: one view each.
- `src/format.ts`: the font stack, India-time and duration formatting, the tooltip number format.
- `src/Kpi.tsx`: one KPI card.

## Notes

- `series`, `xAxis` and `yAxis` are module constants: the chart compares them by reference, and a new object copies
  the data into the engine again.
- The explorer data (three million samples) is made the first time its tab opens.
- The library pads a chart's box by 30 px for the slider strip, so the bottom explorer chart is 250 px tall to keep the three plots the same height.
- `tsconfig.json` maps `react` to this app's React 18 types, because the workspace link would otherwise give
  `@oviyan/react` its own dev copy of the React 19 types.
