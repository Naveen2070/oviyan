import { Chart, type Series, type XAxis, type YAxis } from "@oviyan/react";
import { COLORS, MONTHS, formatNumber, monthlyReport, reportSummary } from "@oviyan-showcase/shared";
import { useState, type CSSProperties } from "react";
import { FONT, tooltip } from "./format";
import { Kpi } from "./Kpi";

const report = monthlyReport();
const summary = reportSummary(report);

// Two bar series and a line on one category axis; the line has its own axis on the right.
const series = [
  { type: "bar", id: "generation", name: "Generation", color: COLORS.power, y: report.generation },
  { type: "bar", id: "target", name: "Target", color: COLORS.target, y: report.target },
  {
    type: "line",
    id: "availability",
    name: "Availability",
    color: COLORS.availability,
    y: report.availability,
    yAxis: 1,
  },
] satisfies (Series & { id: string; name: string })[];
const xAxis: XAxis = { categories: [...MONTHS] };
const yAxis: YAxis[] = [{ unit: "MWh" }, { unit: "%", side: "right", min: 90, max: 100 }];
const legend = { position: "bottom" } as const;

const sign = (value: number, digits: number) => (value > 0 ? "+" : "") + formatNumber(value, digits);

export function ReportView() {
  // Controlled visibility: the app owns the hidden set. A legend click reports the new set through
  // onHiddenSeriesChange and only takes effect when it comes back in through hiddenSeries.
  const [hidden, setHidden] = useState<string[]>([]);
  const toggle = (id: string) =>
    setHidden((keys) => (keys.includes(id) ? keys.filter((k) => k !== id) : [...keys, id]));
  const lastShown = hidden.length === series.length - 1;

  return (
    <>
      <div className="kpis">
        <Kpi label="Generation, year" value={formatNumber(summary.generationMwh, 1)} unit="MWh" />
        <Kpi label="Target, year" value={formatNumber(summary.targetMwh, 1)} unit="MWh" />
        <Kpi
          label="Against target"
          value={sign(summary.vsTargetPercent, 1)}
          unit="%"
          tone={summary.vsTargetPercent >= 0 ? "is-good" : "is-bad"}
        />
        <Kpi label="Average availability" value={formatNumber(summary.avgAvailabilityPercent, 1)} unit="%" />
      </div>
      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Monthly generation against target</h2>
            <p className="panel-sub">Energy in MWh per month; availability in percent</p>
          </div>
          <div className="controls">
            {series.map(({ id, name }) => {
              const shown = !hidden.includes(id);
              return (
                <label key={id} className="check">
                  {/* the last shown series cannot be hidden, as in the legend */}
                  <input type="checkbox" checked={shown} disabled={shown && lastShown} onChange={() => toggle(id)} />
                  <span>{name}</span>
                </label>
              );
            })}
          </div>
        </div>
        <div className="panel-body">
          <Chart
            className="chart-box"
            style={{ "--chart-h": "380px" } as CSSProperties}
            aria-label="Bar chart of monthly generation against target, with availability as a line"
            series={series}
            xAxis={xAxis}
            yAxis={yAxis}
            colorAxisUnits
            legend={legend}
            hiddenSeries={hidden}
            onHiddenSeriesChange={setHidden}
            tooltip={tooltip("grouped")}
            fontFamily={FONT}
          />
        </div>
      </section>
      <section className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Monthly data</h2>
        </div>
        <div className="panel-body">
          <div className="table-scroll">
            <table className="table">
              <thead>
                <tr>
                  <th>Month</th>
                  <th className="num">Generation (MWh)</th>
                  <th className="num">Target (MWh)</th>
                  <th className="num">Difference (MWh)</th>
                  <th className="num">Availability (%)</th>
                </tr>
              </thead>
              <tbody>
                {report.months.map((month, i) => {
                  const diff = report.generation[i] - report.target[i];
                  return (
                    <tr key={month}>
                      <td>{month}</td>
                      <td className="num">{formatNumber(report.generation[i], 1)}</td>
                      <td className="num">{formatNumber(report.target[i], 1)}</td>
                      <td className={diff >= 0 ? "num is-good" : "num is-bad"}>{sign(diff, 1)}</td>
                      <td className="num">{formatNumber(report.availability[i], 1)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </>
  );
}
