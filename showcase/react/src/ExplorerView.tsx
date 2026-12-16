import { Chart, useViewport, type ChartViewportHandle, type Series, type XAxis, type YAxis } from "@oviyan/react";
import { COLORS, PLANT, formatNumber, highRate } from "@oviyan-showcase/shared";
import { useRef } from "react";
import { FONT, formatDuration, samplesIn, showing, tooltip } from "./format";
import { Kpi } from "./Kpi";

const DAY = 86_400_000;
const AROUND = 15 * 60_000;
const xAxis: XAxis = { type: "time", tz: PLANT.tz };

/**
 * Three million samples: made the first time the view opens, then kept for the page's life
 * (a module cache rather than component state, so StrictMode's double render does not build them twice).
 */
let cache: ReturnType<typeof build> | undefined;
function build() {
  const data = highRate();
  const channel = (id: string, name: string, unit: string, color: string, y: Float32Array) => ({
    id,
    title: `${name} (${unit})`,
    series: [{ type: "line", id, name, color, x: data.t, y }] satisfies Series[],
    yAxis: [{ unit, labelWidth: 48 }] satisfies YAxis[], // the same label width on all three charts lines their plots up
  });
  return {
    data,
    channels: [
      channel("current", "DC current", "A", COLORS.current, data.current),
      channel("voltage", "DC voltage", "V", COLORS.voltage, data.voltage),
      channel("temperature", "Inverter temperature", "°C", COLORS.inverterTemp, data.temperature),
    ],
    // the dropouts in the current channel start at 18 %, 47 % and 81 % of the samples (see highRate)
    dropouts: [0.18, 0.47, 0.81].map((at) => data.t[Math.floor(data.points * at)]),
  };
}

export function ExplorerView() {
  const { data, channels, dropouts } = (cache ??= build());
  const start = data.t[0];
  const end = data.t[data.points - 1];
  // The charts share one window through `group`, so the app follows the events of one of them.
  const bottom = useRef<ChartViewportHandle>(null);
  const view = useViewport(bottom);
  const min = view?.min ?? start;
  const max = view?.max ?? end;

  return (
    <>
      <div className="kpis">
        <Kpi
          label="Samples loaded"
          value={formatNumber(channels.length * data.points)}
          hint="three channels, 1 s steps"
        />
        <Kpi
          label="Span"
          value={formatNumber((end - start) / DAY, 1)}
          unit="days"
          hint={`${formatNumber((end - start) / DAY, 1)} days of 1 s data`}
        />
        <Kpi label="Visible window" value={formatDuration(max - min)} />
        <Kpi label="Visible samples per channel" value={formatNumber(samplesIn(min, max, start, 1000, data.points))} />
      </div>
      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Inverter string, three linked channels</h2>
            <p className="panel-sub">
              Wheel to zoom, drag to pan, double-click to reset. The three charts share one window.
            </p>
          </div>
          <div className="controls">
            <div className="btn-group" role="group" aria-label="Jump to a dropout">
              {dropouts.map((at, i) => (
                <button
                  key={at}
                  type="button"
                  className="btn"
                  onClick={() => bottom.current?.setViewport({ min: at - AROUND, max: at + AROUND })}
                >
                  Dropout {i + 1}
                </button>
              ))}
            </div>
            <button type="button" className="btn" onClick={() => bottom.current?.clearViewport()}>
              Reset
            </button>
          </div>
        </div>
        <div className="panel-body">
          {channels.map(({ id, title, series, yAxis }, i) => {
            const last = i === channels.length - 1;
            return (
              <div key={id} style={{ marginTop: i ? 10 : 0 }}>
                <div className="readout">{title}</div>
                <Chart
                  ref={last ? bottom : undefined}
                  className="chart-box"
                  // the bottom chart is 30 px taller: the library pads the box for the slider strip, so the three plots match
                  style={last ? { height: 250 } : { height: 220 }}
                  aria-label={`Line chart of ${title}, one sample a second`}
                  series={series}
                  xAxis={xAxis}
                  yAxis={yAxis}
                  group="explorer"
                  interactive
                  slider={last}
                  legend={false}
                  tooltip={tooltip("solo")}
                  fontFamily={FONT}
                />
              </div>
            );
          })}
          <div className="readout">{showing(min, max)}</div>
        </div>
      </section>
    </>
  );
}
