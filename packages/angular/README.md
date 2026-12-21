# @oviyan/angular

Angular component for [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart): line and bar charts for millions of points, drawn on a canvas from a Rust core.

![A plant monitor: three line series on three y axes, a time axis, a legend and a range slider](https://raw.githubusercontent.com/Naveen2070/oviyan/main/docs/images/showcase-plant.png)

## Install

```bash
npm install @oviyan/angular @oviyan/chart
ng generate @oviyan/angular:ng-add    # once, in the folder that holds angular.json
```

Angular 21 or 22 and `rxjs` 7. The Angular CLI does not copy the engine's `.wasm` file by itself; the `ng-add` command adds the one `assets` entry it needs (use `--project <name>` with several applications, `--dry-run` to preview). Where `node_modules` sits above `angular.json`, call `initInline()` from `@oviyan/chart/inline` in `main.ts` instead.

## Use

```ts
import { Component } from "@angular/core";
import { OviyanChartComponent, type Series } from "@oviyan/angular";

@Component({
  selector: "app-sales",
  imports: [OviyanChartComponent],
  template: `<oviyan-chart [series]="series" [width]="600" [height]="300" (chartError)="report($event.message)" />`,
})
export class SalesComponent {
  readonly series: Series[] = [{ type: "line", y: [3, 7, 5, 9, 1] }]; // keep it stable
  report(message: string) {
    console.error(message);
  }
}
```

A standalone component; on a server it renders an empty element with the chart's size. Keep `series`, `xAxis` and `yAxis` in a constant or a signal: a new object copies the data into the engine again.

Outputs: `chartError`, `hiddenSeriesChange`, `viewportChange` and `hover`. The instance also has `getViewport()`, `setViewport()`, `clearViewport()`, `subscribe()` and `viewport$` (an RxJS `Observable`).

## Documentation

- Docs site: <https://oviyan.naveenr.in> ([Angular guide](https://oviyan.naveenr.in/frameworks/angular/))
- [Web API: inputs, outputs and error codes](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md#angular)

## Status

Version 0.x is experimental: the API may change before 1.0. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## License

MIT OR Apache-2.0
