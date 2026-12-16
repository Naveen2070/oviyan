import { Component, OnDestroy, signal, viewChild } from "@angular/core";
import {
  OviyanChartComponent,
  type Legend,
  type Series,
  type TooltipOptions,
  type ViewportEvent,
  type XAxis,
  type YAxis,
} from "@oviyan/angular";

function buildSolarWeek() {
  const stepMs = 5 * 60_000;
  const n = (7 * 24 * 3_600_000) / stepMs;
  const startMs = Date.UTC(2026, 2, 1, 18, 30);
  const t = new Float64Array(n);
  const power = new Float32Array(n);
  const irradiance = new Float32Array(n);
  const clear = [0.96, 0.92, 0.58, 0.84, 0.97, 0.71, 0.94];
  let seed = 7;

  const nextRand = () => {
    seed = (seed + 0x6d2b79f5) >>> 0;
    let x = Math.imul(seed ^ (seed >>> 15), seed | 1);
    x ^= x + Math.imul(x ^ (x >>> 7), x | 61);
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };

  let cloud = 1;
  for (let i = 0; i < n; i++) {
    const hour = ((i * stepMs) / 3_600_000) % 24;
    const day = Math.floor((i * stepMs) / (24 * 3_600_000));
    const sun = Math.max(0, Math.sin((Math.PI * (hour - 6)) / 12));
    cloud = Math.min(1, Math.max(0.35, cloud + (nextRand() - 0.5) * 0.16));
    const g = 1050 * Math.pow(sun, 1.15) * clear[day % clear.length] * (0.85 + 0.15 * cloud);
    t[i] = startMs + i * stepMs;
    irradiance[i] = g;
    power[i] = Math.max(0, Math.min(980, 840 * (g / 1000)));
  }
  return { t, power, irradiance };
}

const week = buildSolarWeek();
const end = week.t[week.t.length - 1];
const DAY = 86_400_000;

@Component({
  selector: "app-root",
  standalone: true,
  imports: [OviyanChartComponent],
  template: `
    <div class="wrap">
      <div class="head">
        <h3 class="title">Live Angular Demo — Signal-Driven Solar Chart</h3>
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
          [tooltip]="tooltip"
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
    { type: "line", id: "power", name: "AC power", x: week.t, y: week.power, color: "#2C5282" },
    {
      type: "line",
      id: "irradiance",
      name: "Irradiance",
      x: week.t,
      y: week.irradiance,
      color: "#D9621E",
      yAxis: 1,
    },
  ];
  readonly xAxis: XAxis = { type: "time", tz: "Asia/Kolkata", minRange: 30 * 60_000 };
  readonly yAxis: YAxis[] = [{ unit: "kW" }, { unit: "W/m²", side: "right" }];
  readonly legend: Legend = { position: "bottom", layout: "line" };
  readonly tooltip: TooltipOptions = { mode: "grouped" };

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
