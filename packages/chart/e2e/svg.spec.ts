// toSvg from the built package: the picture parses, loads as an image and carries the legend.
import { expect, test } from "@playwright/test";

const SERVER = "http://127.0.0.1:5190";

test("exports the drawn chart as SVG", async ({ page }) => {
  await page.goto(`${SERVER}/e2e/no-build.html`);
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);

  const out = await page.evaluate(async () => {
    const { createChart } = await import("/dist/index.js" as string);
    const { toSvg } = await import("/dist/svg/index.js" as string);
    const host = document.body.appendChild(document.createElement("div"));
    host.style.cssText = "width:320px;height:180px";
    const chart = createChart(host, {
      series: [{ type: "line", name: "Alpha", y: [1, 5, 3] }, { type: "line", name: "Beta", y: [2, 1, 4] }],
      legend: {},
    });
    const early = toSvg(chart);
    await chart.ready;
    for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame);
    const svg: string = toSvg(chart);
    const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
    const image = new Image();
    image.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
    await image.decode();
    chart.destroy();
    return {
      early,
      late: toSvg(chart),
      errors: doc.querySelectorAll("parsererror").length,
      size: [image.width, image.height],
      lines: doc.querySelectorAll("polyline").length,
      texts: [...doc.querySelectorAll("text")].map((t) => t.textContent),
    };
  });

  expect(out).toMatchObject({ early: null, late: null, errors: 0, size: [320, 180] });
  expect(out.lines).toBeGreaterThanOrEqual(2);
  expect(out.texts).toEqual(expect.arrayContaining(["Alpha", "Beta"]));
});
