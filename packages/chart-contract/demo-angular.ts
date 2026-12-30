// `pnpm demo:angular`: the Angular component, to look at by eye. This page has no Angular build
// step, so the JIT compiler is loaded and the component is declared without decorator syntax.
import "@angular/compiler";
import { Component, computed, signal } from "@angular/core";
import { bootstrapApplication } from "@angular/platform-browser";
import { OviyanChartComponent, type Series } from "@oviyan/angular";
import {
  areas,
  dotClouds,
  load, prices, supply,
  hoverTip,
  istAxis,
  middle,
  quarterAxis,
  revenue,
  revenueAxes,
  nyAxis,
  lineLegend,
  startHidden,
  many,
  months,
  randomValues,
  rightLegend,
  soloTip,
  spring,
  timed,
  two,
  unevenBars,
  zoomBars,
  zoomMixed,
  unitAxes,
  utcAxis,
  valueAxis,
  volts,
  wave,
  years,
} from "./demo-data.ts";

class Demo {
  readonly xAxis = { categories: months }; // a field, so it is never copied again
  // fields too: the template can only read what the class holds
  readonly two = two;
  readonly unevenBars = unevenBars;
  readonly zoomBars = zoomBars;
  readonly zoomMixed = zoomMixed;
  readonly valueAxis = valueAxis;
  readonly hoverTip = hoverTip;
  readonly soloTip = soloTip;
  readonly volts = volts;
  readonly unitAxes = unitAxes;
  readonly many = many;
  readonly lineLegend = lineLegend;
  readonly startHidden = startHidden;
  readonly rightLegend = rightLegend;
  readonly timed = timed;
  readonly utcAxis = utcAxis;
  readonly istAxis = istAxis;
  readonly spring = spring;
  readonly nyAxis = nyAxis;
  readonly wave = wave;
  readonly middle = middle;
  readonly quarterAxis = quarterAxis;
  readonly revenue = revenue;
  readonly revenueAxes = revenueAxes;
  readonly years = years;
  readonly areas = areas;
  readonly dotClouds = dotClouds;
  readonly load = load;
  readonly supply = supply;
  readonly prices = prices;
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
    <h2>Several lines</h2>
    <oviyan-chart [series]="two" [width]="600" [height]="220" />
    <h2>Two y axes, coloured by unit</h2>
    <oviyan-chart [series]="volts" [yAxis]="unitAxes" [colorAxisUnits]="true" [width]="600" [height]="220" />
    <h2>Scrolling legend: below, as one line, and at the right</h2>
    <oviyan-chart [series]="many" [width]="600" [height]="260" />
    <oviyan-chart [series]="many" [legend]="lineLegend" [width]="600" [height]="220" />
    <oviyan-chart [series]="many" [legend]="rightLegend" [width]="600" [height]="220" />
    <h2>Click a legend entry to hide or show a series; Shift or Alt shows only that one</h2>
    <oviyan-chart [series]="two" [defaultHiddenSeries]="startHidden" [tooltip]="hoverTip" [width]="600" [height]="220" />
    <h2>Hover tooltip: grouped, then solo (one row); a tap pins it on a touch screen</h2>
    <oviyan-chart [series]="two" [tooltip]="hoverTip" [width]="600" [height]="220" />
    <oviyan-chart [series]="two" [tooltip]="soloTip" [width]="600" [height]="220" />
    <h2>Time axis in UTC, then in IST through an offset</h2>
    <oviyan-chart [series]="timed" [xAxis]="utcAxis" [width]="600" [height]="220" />
    <oviyan-chart [series]="timed" [xAxis]="istAxis" [width]="600" [height]="220" />
    <h2>Time axis in New York time, across the daylight saving change</h2>
    <oviyan-chart [series]="spring" [xAxis]="nyAxis" [width]="600" [height]="220" />
    <h2>Bars on a value axis: x = 0, 1, 4, 5, 9, so the gaps between bars differ</h2>
    <oviyan-chart [series]="unevenBars" [xAxis]="valueAxis" [width]="600" [height]="220" />
    <h2>Bars you can zoom: 60 bars; try the wheel or a drag (more than 10,000 are not recommended)</h2>
    <oviyan-chart [series]="zoomBars" [xAxis]="valueAxis" [width]="600" [height]="220" [interactive]="true" />
    <h2>Bars and a line you can zoom: 60 bars; try the wheel, a drag or a pinch</h2>
    <oviyan-chart [series]="zoomMixed" [xAxis]="valueAxis" [width]="600" [height]="220" [interactive]="true" [tooltip]="hoverTip" />
    <h2>Revenue bars with a trend line on a right axis</h2>
    <oviyan-chart [series]="revenue" [xAxis]="quarterAxis" [yAxis]="revenueAxes" [width]="600" [height]="220" />
    <h2>Two bar series side by side</h2>
    <oviyan-chart [series]="years" [xAxis]="quarterAxis" [width]="600" [height]="220" />
    <h2>Filled areas</h2>
    <oviyan-chart [series]="areas" [tooltip]="hoverTip" [width]="600" [height]="220" />
    <h2>Scatter</h2>
    <oviyan-chart [series]="dotClouds" [xAxis]="valueAxis" [tooltip]="hoverTip" [width]="600" [height]="260" />
    <h2>Candlesticks with a five-day mean</h2>
    <oviyan-chart [series]="prices" [xAxis]="valueAxis" [tooltip]="hoverTip" [width]="600" [height]="260" />
    <h2>Heatmap: load by hour and day</h2>
    <oviyan-chart [series]="load" [tooltip]="hoverTip" [width]="600" [height]="260" />
    <h2>Donut: supply by source</h2>
    <oviyan-chart [series]="supply" [tooltip]="hoverTip" [width]="600" [height]="260" />
    <h2>Everything together: bars and a line, zoom, tooltip, slider and legend toggling</h2>
    <oviyan-chart [series]="zoomMixed" [xAxis]="valueAxis" [width]="600" [height]="260" [interactive]="true" [slider]="true" [tooltip]="hoverTip" />
    <h2>Window set by the host</h2>
    <button (click)="zoomed.setViewport(middle)">Zoom to the middle</button>
    <button (click)="zoomed.clearViewport()">Reset window</button>
    <oviyan-chart #zoomed [series]="wave" [width]="600" [height]="220" [interactive]="true" [slider]="true" />
  `,
})(Demo);

void bootstrapApplication(Demo);
