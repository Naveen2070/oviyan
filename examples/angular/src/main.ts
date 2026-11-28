import { Component } from "@angular/core";
import { bootstrapApplication } from "@angular/platform-browser";
import { OviyanChartComponent, type Series, type XAxis } from "@oviyan/angular";

@Component({
  selector: "app-root",
  imports: [OviyanChartComponent],
  template: `
    <oviyan-chart [series]="line" [width]="400" [height]="200" />
    <oviyan-chart [series]="bar" [xAxis]="categories" [width]="400" [height]="200" />
  `,
})
class App {
  // fields, so change detection does not copy the data again
  readonly line: Series[] = [{ type: "line", y: [1, 3, 2, 5], color: "#ff0000" }];
  readonly bar: Series[] = [{ type: "bar", y: [1, 3, 2, 5], color: "#0000ff" }];
  readonly categories: XAxis = { categories: ["a", "b", "c", "d"] };
}

bootstrapApplication(App).catch((error: unknown) => console.error(error));
