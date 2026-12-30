// `pnpm demo:react`: the React component, to look at by eye.
import { Chart, useViewport, type ChartViewportHandle, type Series } from "@oviyan/react";
import { StrictMode, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  areas,
  dotClouds, load, prices, supply,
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

const xAxis = { categories: months }; // a constant, so it is never copied again

function Demo() {
  const [values, setValues] = useState(randomValues);
  // memoised: a new series object copies the data into the engine again
  const line = useMemo<Series[]>(() => [{ type: "line", y: values }], [values]);
  const handle = useRef<ChartViewportHandle>(null);
  const view = useViewport(handle);
  const bar = useMemo<Series[]>(() => [{ type: "bar", y: values, color: "#2F855A" }], [values]);

  return (
    <main>
      <h1>Oviyan React demo</h1>
      <button onClick={() => setValues(randomValues())}>Change data</button>
      <h2>Line, with width and height props</h2>
      <Chart series={line} width={600} height={260} />
      <h2>Bar, sized by CSS</h2>
      <Chart series={bar} xAxis={xAxis} className="sized" />
      <h2>No height anywhere: 300px, with a console warning</h2>
      <Chart series={line} />
      <h2>Several lines</h2>
      <Chart series={two} width={600} height={220} />
      <h2>Two y axes, coloured by unit</h2>
      <Chart series={volts} yAxis={unitAxes} colorAxisUnits width={600} height={220} />
      <h2>Scrolling legend: below, as one line, and at the right</h2>
      <Chart series={many} width={600} height={260} />
      <Chart series={many} legend={lineLegend} width={600} height={220} />
      <Chart series={many} legend={rightLegend} width={600} height={220} />
      <h2>Click a legend entry to hide or show a series; Shift or Alt shows only that one</h2>
      <Chart series={two} defaultHiddenSeries={startHidden} tooltip={hoverTip} width={600} height={220} />
      <h2>Hover tooltip: grouped, then solo (one row); a tap pins it on a touch screen</h2>
      <Chart series={two} tooltip={hoverTip} width={600} height={220} />
      <Chart series={two} tooltip={soloTip} width={600} height={220} />
      <h2>Time axis in UTC, then in IST through an offset</h2>
      <Chart series={timed} xAxis={utcAxis} width={600} height={220} />
      <Chart series={timed} xAxis={istAxis} width={600} height={220} />
      <h2>Time axis in New York time, across the daylight saving change</h2>
      <Chart series={spring} xAxis={nyAxis} width={600} height={220} />
      <h2>Bars on a value axis: x = 0, 1, 4, 5, 9, so the gaps between bars differ</h2>
      <Chart series={unevenBars} xAxis={valueAxis} width={600} height={220} />
      <h2>Bars you can zoom: 60 bars; try the wheel or a drag (more than 10,000 are not recommended)</h2>
      <Chart series={zoomBars} xAxis={valueAxis} width={600} height={220} interactive tooltip={soloTip} />
      <h2>Bars and a line you can zoom: 60 bars; try the wheel, a drag or a pinch</h2>
      <Chart series={zoomMixed} xAxis={valueAxis} width={600} height={220} interactive tooltip={hoverTip} />
      <h2>Revenue bars with a trend line on a right axis</h2>
      <Chart series={revenue} xAxis={quarterAxis} yAxis={revenueAxes} width={600} height={220} />
      <h2>Two bar series side by side</h2>
      <Chart series={years} xAxis={quarterAxis} width={600} height={220} />
      <h2>Filled areas</h2>
      <Chart series={areas} tooltip={hoverTip} width={600} height={220} />
      <h2>Scatter</h2>
      <Chart series={dotClouds} xAxis={valueAxis} tooltip={hoverTip} width={600} height={260} />
      <h2>Candlesticks with a five-day mean</h2>
      <Chart series={prices} xAxis={valueAxis} tooltip={hoverTip} width={600} height={260} />
      <h2>Heatmap: load by hour and day</h2>
      <Chart series={load} tooltip={hoverTip} width={600} height={260} />
      <h2>Donut: supply by source</h2>
      <Chart series={supply} tooltip={hoverTip} width={600} height={260} />
      <h2>Everything together: bars and a line, zoom, tooltip, slider and legend toggling</h2>
      <Chart series={zoomMixed} xAxis={valueAxis} width={600} height={260} interactive slider tooltip={hoverTip} />
      <h2>Window set by the host</h2>
      <button onClick={() => handle.current?.setViewport(middle)}>Zoom to the middle</button>
      <button onClick={() => handle.current?.clearViewport()}>Reset window</button>
      <p>{view ? `Window ${view.min.toFixed(0)} to ${view.max.toFixed(0)}` : "Whole data"}</p>
      <Chart ref={handle} series={wave} width={600} height={220} interactive slider />
    </main>
  );
}

createRoot(document.getElementById("app")!).render(
  <StrictMode>
    <Demo />
  </StrictMode>,
);
