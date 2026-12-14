import { Component, computed, signal } from "@angular/core";
import { OviyanChartComponent, type Legend, type Series, type XAxis, type YAxis } from "@oviyan/angular";
import { COLORS, MONTHS, formatNumber, monthlyReport, reportSummary } from "@oviyan-showcase/shared";
import { FONT, tooltip } from "./format";

const report = monthlyReport();
const summary = reportSummary(report);

// Every series has an id: it is its key in hiddenSeries.
const SERIES: (Series & { id: string })[] = [
  { type: "bar", id: "generation", name: "Generation", y: report.generation, color: COLORS.power },
  { type: "bar", id: "target", name: "Target", y: report.target, color: COLORS.target },
  { type: "line", id: "availability", name: "Availability", y: report.availability, color: COLORS.availability, yAxis: 1 },
];
const X_AXIS: XAxis = { type: "category", categories: [...MONTHS] };
const Y_AXIS: YAxis[] = [{ unit: "MWh" }, { unit: "%", side: "right", min: 90, max: 100 }];
const LEGEND: Legend = { position: "bottom", toggle: true };
const TOOLTIP = tooltip("grouped");

const ROWS = MONTHS.map((month, i) => {
  const difference = report.generation[i] - report.target[i];
  return {
    month,
    generation: formatNumber(report.generation[i], 1),
    target: formatNumber(report.target[i], 1),
    difference: (difference > 0 ? "+" : "") + formatNumber(difference, 1),
    good: difference >= 0,
    availability: formatNumber(report.availability[i], 1),
  };
});

@Component({
  selector: "app-report-view",
  imports: [OviyanChartComponent],
  template: `
    <div class="kpis">
      <div class="kpi">
        <div class="kpi-label">Generation, year</div>
        <div class="kpi-value">{{ generation }}<span class="kpi-unit">MWh</span></div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Target, year</div>
        <div class="kpi-value">{{ target }}<span class="kpi-unit">MWh</span></div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Against target</div>
        <div class="kpi-value" [class.is-good]="vsTargetGood" [class.is-bad]="!vsTargetGood">
          {{ vsTarget }}<span class="kpi-unit">%</span>
        </div>
      </div>
      <div class="kpi">
        <div class="kpi-label">Average availability</div>
        <div class="kpi-value">{{ availability }}<span class="kpi-unit">%</span></div>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head">
        <div>
          <h2 class="panel-title">Monthly generation against target</h2>
          <p class="panel-sub">Energy in MWh per month; availability in percent</p>
        </div>
        <div class="controls">
          <!-- The same hidden set as the legend: a click on either one updates both. -->
          @for (item of series; track item.id) {
            <label class="check">
              <input
                #box
                type="checkbox"
                [checked]="!hidden().includes(item.id)"
                [disabled]="lastShown() === item.id"
                (change)="toggle(item.id, box.checked)"
              />
              <span>{{ item.name }}</span>
            </label>
          }
        </div>
      </div>
      <div class="panel-body">
        <!-- Controlled visibility: the chart shows what hiddenSeries says, and reports a viewer's legend click. -->
        <oviyan-chart
          class="chart-box"
          style="--chart-h: 380px"
          role="group"
          aria-label="Monthly generation and target in MWh, with availability in percent"
          [series]="series"
          [xAxis]="xAxis"
          [yAxis]="yAxis"
          [colorAxisUnits]="true"
          [legend]="legend"
          [tooltip]="tooltip"
          [fontFamily]="font"
          [hiddenSeries]="hidden()"
          (hiddenSeriesChange)="hidden.set($event)"
        />
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2 class="panel-title">Monthly data</h2>
      </div>
      <div class="panel-body table-scroll">
        <table class="table">
          <thead>
            <tr>
              <th>Month</th>
              <th class="num">Generation (MWh)</th>
              <th class="num">Target (MWh)</th>
              <th class="num">Difference (MWh)</th>
              <th class="num">Availability (%)</th>
            </tr>
          </thead>
          <tbody>
            @for (row of rows; track row.month) {
              <tr>
                <td>{{ row.month }}</td>
                <td class="num">{{ row.generation }}</td>
                <td class="num">{{ row.target }}</td>
                <td class="num" [class.is-good]="row.good" [class.is-bad]="!row.good">{{ row.difference }}</td>
                <td class="num">{{ row.availability }}</td>
              </tr>
            }
          </tbody>
        </table>
      </div>
    </section>
  `,
})
export class ReportViewComponent {
  protected readonly series = SERIES;
  protected readonly xAxis = X_AXIS;
  protected readonly yAxis = Y_AXIS;
  protected readonly legend = LEGEND;
  protected readonly tooltip = TOOLTIP;
  protected readonly font = FONT;
  protected readonly rows = ROWS;

  protected readonly generation = formatNumber(summary.generationMwh, 1);
  protected readonly target = formatNumber(summary.targetMwh, 1);
  protected readonly vsTargetGood = summary.vsTargetPercent >= 0;
  protected readonly vsTarget = (this.vsTargetGood ? "+" : "") + formatNumber(summary.vsTargetPercent, 1);
  protected readonly availability = formatNumber(summary.avgAvailabilityPercent, 1);

  /** The hidden series ids; the app owns this state. */
  protected readonly hidden = signal<string[]>([]);
  /** The id of the only series still shown, whose checkbox is disabled (a viewer cannot hide the last one). */
  protected readonly lastShown = computed(() => {
    const shown = SERIES.filter((s) => !this.hidden().includes(s.id));
    return shown.length === 1 ? shown[0].id : undefined;
  });

  protected toggle(id: string, shown: boolean): void {
    this.hidden.update((keys) => (shown ? keys.filter((key) => key !== id) : [...keys, id]));
  }
}
