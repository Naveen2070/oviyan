import {
  Chart,
  useViewport,
  type ChartViewportHandle,
  type Legend,
  type Series,
  type XAxis,
  type YAxis,
} from "@oviyan/react";
import { useMemo, useRef, useState } from "react";
import { generateSolarWeek, OVIYAN_COLORS } from "../../data/samples";

const week = generateSolarWeek();
const start = week.t[0];
const end = week.t[week.t.length - 1];
const DAY = 86_400_000;

const X_AXIS: XAxis = { type: "time", tz: "Asia/Kolkata", minRange: 30 * 60_000 };
const Y_AXIS: YAxis[] = [
  { unit: "kW" },
  { unit: "W/m²", side: "right" },
  { unit: "°C" },
];
const LEGEND: Legend = { position: "bottom", layout: "line" };

export function ReactChartDemo() {
  const chartRef = useRef<ChartViewportHandle>(null);
  const view = useViewport(chartRef);
  const [drag, setDrag] = useState<"pan" | "zoom">("pan");
  const [mode, setMode] = useState<"grouped" | "solo">("grouped");

  const series = useMemo<Series[]>(
    () => [
      { type: "line", id: "power", name: "AC power", x: week.t, y: week.power, color: OVIYAN_COLORS.power },
      {
        type: "line",
        id: "irradiance",
        name: "Irradiance",
        x: week.t,
        y: week.irradiance,
        color: OVIYAN_COLORS.irradiance,
        yAxis: 1,
      },
      {
        type: "line",
        id: "temp",
        name: "Module temp",
        x: week.t,
        y: week.moduleTemp,
        color: OVIYAN_COLORS.temperature,
        yAxis: 2,
      },
    ],
    [],
  );

  const min = view?.min ?? start;
  const max = view?.max ?? end;
  const spanHours = Math.round((max - min) / 3_600_000);

  return (
    <div className="ov-doc-demo">
      <div className="ov-doc-demo-head">
        <h3 className="ov-doc-demo-title">Live React Demo — 7-Day Solar Plant (3 Y Axes)</h3>
        <span className="ov-doc-demo-badge">@oviyan/react</span>
      </div>
      <div className="ov-doc-chart-stage">
        <Chart
          ref={chartRef}
          className="ov-chart-box"
          series={series}
          xAxis={X_AXIS}
          yAxis={Y_AXIS}
          colorAxisUnits
          legend={LEGEND}
          interactive
          slider
          drag={drag}
          tooltip={{ mode, formatY: (y, s) => `${y.toFixed(1)}${s.unit ? ` ${s.unit}` : ""}` }}
        />
      </div>
      <div className="ov-doc-controls">
        <button
          type="button"
          className={drag === "pan" ? "ov-btn is-active" : "ov-btn"}
          onClick={() => setDrag("pan")}
        >
          Pan
        </button>
        <button
          type="button"
          className={drag === "zoom" ? "ov-btn is-active" : "ov-btn"}
          onClick={() => setDrag("zoom")}
        >
          Zoom box
        </button>
        <button
          type="button"
          className="ov-btn"
          onClick={() => chartRef.current?.setViewport({ min: end - DAY, max: end })}
        >
          Last 24h
        </button>
        <button type="button" className={mode === "grouped" ? "ov-btn is-active" : "ov-btn"} onClick={() => setMode("grouped")}>
          Grouped tooltip
        </button>
        <button type="button" className={mode === "solo" ? "ov-btn is-active" : "ov-btn"} onClick={() => setMode("solo")}>
          Solo tooltip
        </button>
        <button type="button" className="ov-btn" onClick={() => chartRef.current?.clearViewport()}>
          Reset
        </button>
        <span className="ov-readout">
          Visible span: {spanHours}h {view ? `(seq #${view.seq})` : ""}
        </span>
      </div>
    </div>
  );
}
