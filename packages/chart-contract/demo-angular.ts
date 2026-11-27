// `pnpm demo:angular`: the Angular component, to look at by eye. This page has no Angular build
// step, so the JIT compiler is loaded and the component is declared without decorator syntax.
import "@angular/compiler";
import { Component, computed, signal } from "@angular/core";
import { bootstrapApplication } from "@angular/platform-browser";
import { OviyanChartComponent, type Series } from "@oviyan/angular";
import { months, randomValues } from "./demo-data.ts";

class Demo {
  readonly xAxis = { categories: months }; // a field, so it is never copied again
  private readonly values = signal(randomValues());
  // computed: a new series object copies the data into the engine again
  readonly line = computed<Series[]>(() => [{ type: "line", y: this.values() }]);
  readonly bar = computed<Series[]>(() => [{ type: "bar", y: this.values(), color: "#2F855A" }]);

  change(): void {
    this.values.set(randomValues());
  }
}

Component({
  selector: "demo-root",
  imports: [OviyanChartComponent],
  template: `
    <h1>Oviyan Angular demo</h1>
    <button (click)="change()">Change data</button>
    <h2>Line, with width and height inputs</h2>
    <oviyan-chart [series]="line()" [width]="600" [height]="260" />
    <h2>Bar, sized by CSS</h2>
    <oviyan-chart class="sized" [series]="bar()" [xAxis]="xAxis" />
    <h2>No height anywhere: 300px, with a console warning</h2>
    <oviyan-chart [series]="line()" />
  `,
})(Demo);

void bootstrapApplication(Demo);
