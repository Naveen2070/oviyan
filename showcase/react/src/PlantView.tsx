import { Chart, useViewport, type ChartViewportHandle, type Series, type XAxis, type YAxis } from "@oviyan/react";
import { COLORS, PLANT, formatNumber, solarWeek, weekSummary } from "@oviyan-showcase/shared";
import { useRef, useState, type CSSProperties } from "react";
import { FONT, formatTime, samplesIn, showing, tooltip } from "./format";
import { Kpi } from "./Kpi";

// Module constants: the Chart compares `series`, `xAxis` and `yAxis` by reference, so they are made once.
const week = solarWeek();
const summary = weekSummary(week);
const n = week.t.length;
const start = week.t[0];
const end = week.t[n - 1];
const DAY = 86_400_000;

const series: Series[] = [
  { type: "line", id: "power", name: "AC power", color: COLORS.power, x: week.t, y: week.power },
  {
    type: "line",
    id: "irradiance",
    name: "Irradiance",
    color: COLORS.irradiance,
    x: week.t,
    y: week.irradiance,
    yAxis: 1,
  },
  {
    type: "line",
    id: "temp",
    name: "Module temperature",
    color: COLORS.temperature,
    x: week.t,
    y: week.moduleTemp,
    yAxis: 2,
  },
];
const xAxis: XAxis = { type: "time", tz: PLANT.tz, minRange: 30 * 60_000 };
const yAxis: YAxis[] = [{ unit: "kW" }, { unit: "W/m²", side: "right" }, { unit: "°C" }];
const legend = { position: "bottom", layout: "line" } as const;

/** The quick ranges: each ends at the last sample. */
const RANGES = [
  { label: "24 h", width: DAY },
  { label: "3 days", width: 3 * DAY },
  { label: "7 days", width: end - start },
];

export function PlantView() {
  const chart = useRef<ChartViewportHandle>(null);
  // the window the chart draws, from its viewport events; undefined until the first one
  const view = useViewport(chart);
  const [drag, setDrag] = useState<"pan" | "zoom">("pan");
  const min = view?.min ?? start;
  const max = view?.max ?? end;
  // a quick range is active when the window has its width and ends at the data end (5 min tolerance)
  const tolerance = week.stepMs;
  const isRange = (width: number) => Math.abs(max - min - width) <= tolerance && Math.abs(max - end) <= tolerance;

  return (
    <>
      <div className="kpis">
        <Kpi
          label="Peak power"
          value={formatNumber(summary.peakKw)}
          unit="kW"
          hint={`${formatTime(summary.peakAtMs)} IST`}
        />
        <Kpi label="Energy, 7 days" value={formatNumber(summary.energyKwh / 1000, 1)} unit="MWh" />
        <Kpi
          label="Avg module temperature"
          value={formatNumber(summary.avgModuleTempC, 1)}
          unit="°C"
          hint="while generating"
        />
        <Kpi label="Plant capacity" value={formatNumber(PLANT.capacityKw)} unit="kW" hint="nameplate AC" />
      </div>
      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Power, irradiance and module temperature</h2>
            <p className="panel-sub">5-minute samples, 7 days, India time (UTC+5:30)</p>
          </div>
          <div className="controls">
            <div className="btn-group" role="group" aria-label="Time range">
              {RANGES.map(({ label, width }) => (
                <button
                  key={label}
                  type="button"
                  className={isRange(width) ? "btn is-active" : "btn"}
                  onClick={() => chart.current?.setViewport({ min: end - width, max: end })}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="btn-group" role="group" aria-label="Mouse drag">
              <button type="button" className={drag === "pan" ? "btn is-active" : "btn"} onClick={() => setDrag("pan")}>
                Pan
              </button>
              <button
                type="button"
                className={drag === "zoom" ? "btn is-active" : "btn"}
                onClick={() => setDrag("zoom")}
              >
                Zoom box
              </button>
            </div>
            <button type="button" className="btn" onClick={() => chart.current?.clearViewport()}>
              Reset
            </button>
          </div>
        </div>
        <div className="panel-body">
          <Chart
            ref={chart}
            className="chart-box"
            style={{ "--chart-h": "420px" } as CSSProperties}
            aria-label="Line chart of AC power, irradiance and module temperature over seven days"
            series={series}
            xAxis={xAxis}
            yAxis={yAxis}
            colorAxisUnits
            legend={legend}
            interactive
            slider
            drag={drag}
            tooltip={tooltip("grouped")}
            fontFamily={FONT}
          />
          <div className="readout">
            {showing(min, max)} · {formatNumber(samplesIn(min, max, start, week.stepMs, n))} samples
          </div>
        </div>
      </section>
    </>
  );
}
