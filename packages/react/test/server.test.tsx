// On a server there is no window: importing is safe and the component renders an empty sized box.
import { createElement } from "react";
import { renderToString } from "react-dom/server";
import { expect, it } from "vitest";
import { Chart } from "../src/index.ts";

const series = [{ type: "line" as const, y: [1, 2] }];

it("renders an empty element with the chart's size", () => {
  expect(typeof window).toBe("undefined");
  expect(renderToString(createElement(Chart, { series, width: 300, height: 200 }))).toBe(
    '<div style="width:300px;height:200px"></div>',
  );
});

it("passes other element attributes to the element", () => {
  const html = renderToString(
    <Chart series={series} height={10} id="sales" data-testid="chart" aria-label="Sales" />,
  );
  expect(html).toBe('<div id="sales" data-testid="chart" aria-label="Sales" style="height:10px"></div>');
});

it("passes the class and style, with size props winning", () => {
  const html = renderToString(
    createElement(Chart, { series, width: 300, className: "box", style: { width: 10, height: 20 } }),
  );
  expect(html).toBe('<div class="box" style="width:300px;height:20px"></div>');
});

it("takes the hidden-series props without touching the page, and they do not reach the element", () => {
  const html = renderToString(
    createElement(Chart, {
      series: [
        { type: "line" as const, id: "a", y: [1, 2] },
        { type: "line" as const, id: "b", y: [2, 1] },
      ],
      hiddenSeries: ["b"],
      defaultHiddenSeries: ["a"],
      onHiddenSeriesChange: () => {},
      width: 300,
      height: 200,
    }),
  );
  expect(html).toBe('<div style="width:300px;height:200px"></div>');
});
