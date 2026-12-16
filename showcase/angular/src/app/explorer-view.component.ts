import { Component, computed, signal, viewChild } from "@angular/core";
import { OviyanChartComponent, type Series, type ViewportEvent, type XAxis, type YAxis } from "@oviyan/angular";
import { COLORS, PLANT, formatNumber, highRate } from "@oviyan-showcase/shared";
import { FONT, formatDuration, formatIst, samplesIn, tooltip } from "./format";

const SECOND = 1000;
const DAY = 86_400_000;
/** Shared by the three charts; one reference, so no chart copies its data twice. */
const X_AXIS: XAxis = { type: "time", tz: PLANT.tz };
const TOOLTIP = tooltip("solo");

interface Channel {
  title: string;
  label: string;
  series: Series[];
  yAxis: YAxis[];
}

@Component({
  selector: "app-explorer-view",
  imports: [OviyanChartComponent],
  template: `
    <div class="kpis">
      <div class="kpi">
        <div class="kpi-label">Samples loaded</div>
        <div class="kpi-value">{{ loaded }}</div>
        <div class="kpi-hint">three channels, 1 s steps</div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Span</div>
        <div class="kpi-value">{{ spanDays }}<span class="kpi-unit">days</span></div>
        <div class="kpi-hint">{{ spanDays }} days of 1 s data</div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Visible window</div>
        <div class="kpi-value">{{ duration() }}</div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Visible samples per channel</div>
        <div class="kpi-value">{{ visible() }}</div>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head">
        <div>
          <h2 class="panel-title">Inverter string, three linked channels</h2>
          <p class="panel-sub">Wheel to zoom, drag to pan, double-click to reset. The three charts share one window.</p>
        </div>
        <div class="controls">
          <div class="btn-group" role="group" aria-label="Go to a dropout">
            @for (at of dropouts; track at; let i = $index) {
              <button type="button" class="btn" (click)="focus(at)">Dropout {{ i + 1 }}</button>
            }
          </div>
          <button type="button" class="btn" (click)="chart().clearViewport()">Reset</button>
        </div>
      </div>
      <div class="panel-body">
        <!-- group="explorer" links the charts: a zoom, pan or reset on one moves all three.
             The bottom one also holds the slider, so it is taller by the slider's room. -->
        @for (channel of channels; track channel.title; let last = $last) {
          <div class="readout">{{ channel.title }}</div>
          <oviyan-chart
            class="chart-box"
            style="margin-bottom: 8px"
                        [style.height.px]="last ? 250 : 220"
            role="group"
            [attr.aria-label]="channel.label"
            [series]="channel.series"
            [xAxis]="xAxis"
            [yAxis]="channel.yAxis"
            [legend]="false"
            [tooltip]="tooltip"
            [fontFamily]="font"
            group="explorer"
            [interactive]="true"
            [slider]="last"
            (viewportChange)="last && window.set($event)"
          />
        }
        <div class="readout">Showing {{ from() }} to {{ to() }} IST</div>
      </div>
    </section>
  `,
})
export class ExplorerViewComponent {
  // Three million samples: made when this view is first opened, not when the page loads.
  private readonly data = highRate();
  private readonly start = this.data.t[0];
  private readonly end = this.data.t[this.data.points - 1];

  protected readonly xAxis = X_AXIS;
  protected readonly tooltip = TOOLTIP;
  protected readonly font = FONT;
  protected readonly channels: Channel[] = [
    this.channel("current", "DC current", "A", this.data.current, COLORS.current),
    this.channel("voltage", "DC voltage", "V", this.data.voltage, COLORS.voltage),
    this.channel("temperature", "Inverter temperature", "°C", this.data.temperature, COLORS.inverterTemp),
  ];
  /** The first sample of each dropout in the current channel (see highRate). */
  protected readonly dropouts = [0.18, 0.47, 0.81].map((share) => Math.floor(this.data.points * share));

  protected readonly loaded = formatNumber(3 * this.data.points);
  protected readonly spanDays = formatNumber((this.end - this.start) / DAY, 1);

  /** One member of the group: a set or clear on any member moves all three charts. */
  protected readonly chart = viewChild.required(OviyanChartComponent);
  /** The shared window, tracked from the bottom chart's viewport events. */
  protected readonly window = signal<Pick<ViewportEvent, "min" | "max">>({ min: this.start, max: this.end });
  protected readonly duration = computed(() => formatDuration(this.window().max - this.window().min));
  protected readonly visible = computed(() =>
    formatNumber(samplesIn(this.window().min, this.window().max, this.start, SECOND, this.data.points)),
  );
  protected readonly from = computed(() => formatIst(this.window().min));
  protected readonly to = computed(() => formatIst(this.window().max));

  /** Shows 15 minutes either side of the dropout that starts at sample `at`. */
  protected focus(at: number): void {
    const t = this.data.t[at];
    this.chart().setViewport({ min: t - 15 * 60_000, max: t + 15 * 60_000 });
  }

  private channel(id: string, name: string, unit: string, y: Float32Array, color: string): Channel {
    return {
      title: `${name} (${unit})`,
      label: `${name} in ${unit}, one sample a second`,
      series: [{ type: "line", id, name, x: this.data.t, y, color }],
      yAxis: [{ unit, labelWidth: 48 }], // the same label width on all three charts lines their plots up
    };
  }
}
