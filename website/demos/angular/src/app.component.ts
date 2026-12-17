import { Component, OnDestroy, computed, signal, viewChild } from "@angular/core";
import {
  OviyanChartComponent,
  type Legend,
  type Series,
  type TooltipOptions,
  type ViewportEvent,
  type XAxis,
  type YAxis,
} from "@oviyan/angular";
import { generateSolarWeek, OVIYAN_COLORS } from "../../../src/data/samples";

const week = generateSolarWeek();
const end = week.t[week.t.length - 1];
const DAY = 86_400_000;

@Component({
  selector: "app-root",
  standalone: true,
  imports: [OviyanChartComponent],
  template: `
    <div class="wrap">
      <div class="head">
        <h3 class="title">Live Angular Demo — 7-Day Solar Plant (3 Y Axes)</h3>
        <span class="badge">@oviyan/angular</span>
      </div>
      <div class="stage">
        <oviyan-chart
          [series]="series"
          [xAxis]="xAxis"
          [yAxis]="yAxis"
          [colorAxisUnits]="true"
          [legend]="legend"
          [interactive]="true"
          [slider]="true"
          [drag]="drag()"
          [tooltip]="tooltip()"
          (viewportChange)="onViewport($event)"
        />
      </div>
      <div class="controls">
        <button type="button" class="btn" [class.is-active]="drag() === 'pan'" (click)="drag.set('pan')">
          Pan
        </button>
        <button type="button" class="btn" [class.is-active]="drag() === 'zoom'" (click)="drag.set('zoom')">
          Zoom box
        </button>
        <button type="button" class="btn" (click)="showLast24h()">Last 24h</button>
        <button type="button" class="btn" [class.is-active]="mode() === 'grouped'" (click)="mode.set('grouped')">Grouped tooltip</button>
        <button type="button" class="btn" [class.is-active]="mode() === 'solo'" (click)="mode.set('solo')">Solo tooltip</button>
        <button type="button" class="btn" (click)="reset()">Reset</button>
        <span class="readout">{{ readout() }}</span>
      </div>
    </div>
  `,
})
export class AppComponent implements OnDestroy {
  readonly chart = viewChild.required(OviyanChartComponent);
  readonly drag = signal<"pan" | "zoom">("pan");
  readonly readout = signal("Visible span: 168h");

  readonly series: Series[] = [
    { type: "line", id: "power", name: "AC power", x: week.t, y: week.power, color: OVIYAN_COLORS.power },
    { type: "line", id: "irradiance", name: "Irradiance", x: week.t, y: week.irradiance, color: OVIYAN_COLORS.irradiance, yAxis: 1 },
    { type: "line", id: "temp", name: "Module temp", x: week.t, y: week.moduleTemp, color: OVIYAN_COLORS.temperature, yAxis: 2 },
  ];
  readonly xAxis: XAxis = { type: "time", tz: "Asia/Kolkata", minRange: 30 * 60_000 };
  readonly yAxis: YAxis[] = [{ unit: "kW" }, { unit: "W/m²", side: "right" }, { unit: "°C" }];
  readonly legend: Legend = { position: "bottom", layout: "line" };
  readonly mode = signal<"grouped" | "solo">("grouped");
  readonly tooltip = computed<TooltipOptions>(() => ({
    mode: this.mode(),
    formatY: (y, s) => `${y.toFixed(1)}${s.unit ? ` ${s.unit}` : ""}`,
  }));

  private readonly onMessage = (event: MessageEvent) => {
    if (event.origin === window.location.origin && event.data?.type === "oviyan-theme") {
      document.documentElement.setAttribute("data-theme", event.data.theme === "dark" ? "dark" : "light");
    }
  };

  constructor() {
    window.addEventListener("message", this.onMessage);
  }

  ngOnDestroy(): void {
    window.removeEventListener("message", this.onMessage);
  }

  showLast24h(): void {
    this.chart().setViewport({ min: end - DAY, max: end });
  }

  reset(): void {
    this.chart().clearViewport();
  }

  onViewport(ev: ViewportEvent): void {
    const hours = Math.round((ev.max - ev.min) / 3_600_000);
    this.readout.set(`Visible span: ${hours}h (seq #${ev.seq})`);
  }
}
