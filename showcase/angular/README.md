# Oviyan showcase: Angular

A solar plant operations dashboard built with Angular 22 (standalone components, signals) and the
`OviyanChartComponent` from `@oviyan/angular`. Every value on the page is synthetic sample data from
`showcase/shared/data.js`; nothing is measured.

## Run it

From the repository root, after `pnpm setup:all` (or once the packages are built):

```sh
pnpm --filter @oviyan-showcase/angular dev     # ng serve, opens http://localhost:4200
pnpm --filter @oviyan-showcase/angular build   # production build into showcase/angular/dist
```

## What each view shows

| View               | Oviyan features                                                                                                                                                                                                                          |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Plant monitor      | Time axis in `Asia/Kolkata`, three line series on three y axes, `colorAxisUnits`, a bottom `line` legend with toggling, `interactive`, `drag`, `slider`, grouped `tooltip`, `minRange`, `setViewport`, `clearViewport`, `viewportChange` |
| Energy report      | Bars and a line on a category axis, a second axis with fixed `min`/`max`, controlled `hiddenSeries` with `hiddenSeriesChange` kept in step with checkboxes                                                                               |
| High-rate explorer | Three charts of 1,000,000 points each linked with `group`, solo `tooltip`, `slider` on the bottom chart, `setViewport` to jump to a dropout, the shared window read from `viewportChange`                                                |

## Files

- `src/app/app.component.ts`: the page shell and tabs; the tab is kept in the URL hash. A view is
  created the first time its tab opens and then kept, hidden, so its charts are not rebuilt.
- `src/app/plant-view.component.ts`, `report-view.component.ts`, `explorer-view.component.ts`: one view each.
- `src/app/format.ts`: the font stack every chart is given, India time formatting, the tooltip number format.
- `src/styles.css`: imports `@oviyan-showcase/shared/theme.css`, the look shared by the three showcase apps.

## Notes for Angular apps

- `series`, `xAxis` and `yAxis` are compared by reference, so they are module constants here: a new
  object would copy the data into the engine again.
- The engine's `.wasm` file is copied by the `assets` entry in `angular.json`, the same entry
  `ng generate @oviyan/angular:ng-add` writes.
- `preserveSymlinks` is on in `angular.json` and `tsconfig.json`. In this pnpm workspace
  `@oviyan/angular` is a link to `packages/angular/dist`; without it the compiler follows the link and
  finds the Angular version that package is built with instead of this app's. An app that installs
  the packages from npm does not need it.
- The library pads a chart's box by 30 px for the slider strip, so the bottom explorer chart is 250 px tall to keep the three plots the same height.
