// Bundles one page per library and measures what a user would ship for a plain line chart.
import { build } from "esbuild";
import { gzipSync } from "node:zlib";
import { readFileSync, writeFileSync, mkdirSync, rmSync, statSync, existsSync, copyFileSync } from "node:fs";

const libs = ["uplot", "chartjs", "echarts", "highcharts", "oviyan"];
rmSync("dist", { recursive: true, force: true });
mkdirSync("dist", { recursive: true });

for (const l of libs) {
  await build({
    entryPoints: [`src/adapters/${l}.js`], outfile: `dist/${l}.js`, bundle: true, minify: true, format: "esm",
    external: ["/oviyan/*"], logLevel: "error",
  });
  writeFileSync(`dist/${l}.html`, `<!doctype html><meta charset=utf-8><meta name=viewport content="width=1100"><body style="margin:0"><div id=chart></div><link rel=stylesheet href="/uplot.css"><script type=module src="/${l}.js"></script>`);
}

copyFileSync("node_modules/uplot/dist/uPlot.min.css", "dist/uplot.css");
// size entries: only the library, with the imports a line chart needs
const gz = (b) => gzipSync(b, { level: 9 }).length;
const sizes = {};
const entries = {
  uPlot: `import u from "uplot"; globalThis.x = u;`,
  "Chart.js": `import { Chart, LineController, LineElement, PointElement, LinearScale, Decimation } from "chart.js"; Chart.register(LineController, LineElement, PointElement, LinearScale, Decimation); globalThis.x = Chart;`,
  ECharts: `import * as e from "echarts/core"; import { LineChart } from "echarts/charts"; import { GridComponent, DataZoomInsideComponent } from "echarts/components"; import { CanvasRenderer } from "echarts/renderers"; e.use([LineChart, GridComponent, DataZoomInsideComponent, CanvasRenderer]); globalThis.x = e;`,
  "Highcharts + Boost": `import H from "highcharts"; import "highcharts/modules/boost"; globalThis.x = H;`,
  "Oviyan (core)": `import { createChart, initOviyan } from "/oviyan/index.js"; globalThis.x = [createChart, initOviyan];`,
};
for (const [name, code] of Object.entries(entries)) {
  const r = await build({ stdin: { contents: code, resolveDir: process.cwd() }, bundle: true, minify: true, format: "esm", write: false, external: ["/oviyan/*"], logLevel: "error" });
  const buf = Buffer.from(r.outputFiles[0].contents);
  sizes[name] = { jsGzip: gz(buf), jsMin: buf.length };
}
// uPlot ships a stylesheet
sizes["uPlot"].cssGzip = gz(readFileSync("node_modules/uplot/dist/uPlot.min.css"));

// Oviyan: bundle its real dist entry (the .wasm is a separate file) and measure the engine file
const dist = "../packages/chart/dist";
const o = async (entry) => {
  const r = await build({ entryPoints: [`${dist}/${entry}`], bundle: true, minify: true, format: "esm", write: false, logLevel: "error", loader: { ".wasm": "empty" } });
  return gz(Buffer.from(r.outputFiles[0].contents));
};
const wasm = readFileSync(`${dist}/wasm/oviyan_ffi_bg.wasm`);
sizes["Oviyan (core)"] = { jsGzip: await o("index.js"), wasmGzip: gz(wasm), wasmRaw: wasm.length };
sizes["Oviyan (+ zoom, pan, tooltip)"] = {
  jsGzip: sizes["Oviyan (core)"].jsGzip + (await o("interact/index.js")) + (await o("hover/index.js")),
  wasmGzip: gz(wasm), wasmRaw: wasm.length,
};
writeFileSync("dist/sizes.json", JSON.stringify(sizes, null, 2));
console.table(sizes);
