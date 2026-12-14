import { Component, computed, signal, viewChild } from "@angular/core";
import {
  OviyanChartComponent,
  type Legend,
  type Series,
  type ViewportEvent,
  type XAxis,
  type YAxis,
} from "@oviyan/angular";
import { COLORS, PLANT, formatNumber, solarWeek, weekSummary } from "@oviyan-showcase/shared";
import { FONT, formatIst, samplesIn, tooltip } from "./format";

const HOUR = 3_600_000;
const week = solarWeek();
const summary = weekSummary(week);
const start = week.t[0];
const end = week.t[week.t.length - 1];

// Chart inputs are compared by reference: constants mean the data is copied into the engine once.
const SERIES: Series[] = [
  { type: "line", id: "power", name: "AC power", x: week.t, y: week.power, color: COLORS.power },
  { type: "line", id: "irradiance", name: "Irradiance", x: week.t, y: week.irradiance, color: COLORS.irradiance, yAxis: 1 },
  { type: "line", id: "temp", name: "Module temperature", x: week.t, y: week.moduleTemp, color: COLORS.temperature, yAxis: 2 },
];
const X_AXIS: XAxis = { type: "time", tz: PLANT.tz, minRange: 30 * 60_000 };
const Y_AXIS: YAxis[] = [{ unit: "kW" }, { unit: "W/m²", side: "right" }, { unit: "°C" }];
const LEGEND: Legend = { position: "bottom", layout: "line" };
const TOOLTIP = tooltip("grouped");

/** The quick ranges: a window of `span` ending at the last sample. */
const RANGES = [
  { label: "24 h", span: 24 * HOUR },
  { label: "3 days", span: 72 * HOUR },
  { label: "7 days", span: end - start },
];

@Component({
  selector: "app-plant-view",
  imports: [OviyanChartComponent],
  template: `
    <div class="kpis">
      <div class="kpi">
        <div class="kpi-label">Peak power</div>
        <div class="kpi-value">{{ peakKw }}<span class="kpi-unit">kW</span></div>
        <div class="kpi-hint">{{ peakAt }} IST</div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Energy, 7 days</div>
        <div class="kpi-value">{{ energyMwh }}<span class="kpi-unit">MWh</span></div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Avg module temperature</div>
        <div class="kpi-value">{{ avgTemp }}<span class="kpi-unit">°C</span></div>
        <div class="kpi-hint">while generating</div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Plant capacity</div>
        <div class="kpi-value">{{ capacity }}<span class="kpi-unit">kW</span></div>
        <div class="kpi-hint">nameplate AC</div>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head">
        <div>
          <h2 class="panel-title">Power, irradiance and module temperature</h2>
          <p class="panel-sub">5-minute samples, 7 days, India time (UTC+5:30)</p>
        </div>
        <div class="controls">
          <div class="btn-group" role="group" aria-label="Time range">
            @for (range of ranges; track range.label) {
              <button type="button" class="btn" [class.is-active]="activeRange() === range" (click)="show(range.span)">
                {{ range.label }}
              </button>
            }
          </div>
          <div class="btn-group" role="group" aria-label="Mouse drag">
            <button type="button" class="btn" [class.is-active]="drag() === 'pan'" (click)="drag.set('pan')">Pan</button>
            <button type="button" class="btn" [class.is-active]="drag() === 'zoom'" (click)="drag.set('zoom')">
              Zoom box
            </button>
          </div>
          <button type="button" class="btn" (click)="chart().clearViewport()">Reset</button>
        </div>
      </div>
      <div class="panel-body">
        <oviyan-chart
          class="chart-box"
          style="--chart-h: 420px"
          role="group"
          aria-label="AC power, irradiance and module temperature over seven days"
          [series]="series"
          [xAxis]="xAxis"
          [yAxis]="yAxis"
          [colorAxisUnits]="true"
          [legend]="legend"
          [interactive]="true"
          [slider]="true"
          [drag]="drag()"
          [tooltip]="tooltip"
          [fontFamily]="font"
          (viewportChange)="window.set($event)"
        />
        <div class="readout">{{ readout() }}</div>
      </div>
    </section>
  `,
})
export class PlantViewComponent {
  protected readonly series = SERIES;
  protected readonly xAxis = X_AXIS;
  protected readonly yAxis = Y_AXIS;
  protected readonly legend = LEGEND;
  protected readonly tooltip = TOOLTIP;
  protected readonly font = FONT;
  protected readonly ranges = RANGES;

  protected readonly peakKw = formatNumber(summary.peakKw);
  protected readonly peakAt = formatIst(summary.peakAtMs);
  protected readonly energyMwh = formatNumber(summary.energyKwh / 1000, 1);
  protected readonly avgTemp = formatNumber(summary.avgModuleTempC, 1);
  protected readonly capacity = formatNumber(PLANT.capacityKw);

  protected readonly chart = viewChild.required(OviyanChartComponent);
  protected readonly drag = signal<"pan" | "zoom">("pan");
  /** The window the chart draws, from its viewport events; the whole week before the first one. */
  protected readonly window = signal<Pick<ViewportEvent, "min" | "max">>({ min: start, max: end });

  /** The quick range whose window is the one drawn: same width, ending at the data end. */
  protected readonly activeRange = computed(() => {
    const { min, max } = this.window();
    const near = (a: number, b: number) => Math.abs(a - b) <= week.stepMs;
    return RANGES.find((range) => near(max, end) && near(max - min, range.span));
  });

  protected readonly readout = computed(() => {
    const { min, max } = this.window();
    const n = samplesIn(min, max, start, week.stepMs, week.t.length);
    return `Showing ${formatIst(min)} to ${formatIst(max)} IST · ${formatNumber(n)} samples`;
  });

  protected show(span: number): void {
    this.chart().setViewport({ min: end - span, max: end });
  }
}
