// Gzipped size of the web engine. Fails when a value is above scripts/size-thresholds.json.
// Run `pnpm build:wasm` first.
import { buildSync } from "esbuild";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function sizes() {
  const wasm = fs.readFileSync(path.join(root, "packages/chart/src/wasm/oviyan_ffi_bg.wasm"));
  const simd = fs.readFileSync(path.join(root, "packages/chart/src/wasm/oviyan_ffi_bg.simd.wasm"));
  // everything a page loads as script: the package and the generated glue. The input layer is its
  // own entry, loaded on demand, so it is counted apart; code both share counts with the core.
  const build = (entryPoints) =>
    buildSync({ entryPoints, outdir: "out", bundle: true, splitting: true, minify: true, format: "esm", write: false, logLevel: "error" });
  const src = (f) => path.join(root, "packages/chart/src", f);
  const bundle = build({ core: src("index.ts"), interact: src("interact/index.ts") });
  // the hover entry is built beside the core alone, so what it shares with the core stays counted there
  const hover = build({ core: src("index.ts"), hover: src("hover/index.ts") }).outputFiles.filter((f) => path.basename(f.path) === "hover.js");
  // likewise the internal entry the wrappers import (mount glue), beside the core alone
  const internal = build({ core: src("index.ts"), internal: src("internal.ts") }).outputFiles.filter((f) => path.basename(f.path) === "internal.js");
  // the SVG entry, counted apart like hover
  const svg = build({ core: src("index.ts"), svg: src("svg/index.ts") }).outputFiles.filter((f) => path.basename(f.path) === "svg.js");
  const gz = (files) => gzipSync(Buffer.concat(files.map((f) => f.contents))).length;
  const isInteract = (f) => path.basename(f.path) === "interact.js";
  const files = bundle.outputFiles;
  return {
    wasmGzip: gzipSync(wasm).length,
    wasmSimdGzip: gzipSync(simd).length,
    jsGzip: gz(files.filter((f) => !isInteract(f))),
    interactJsGzip: gz(files.filter(isInteract)),
    hoverJsGzip: gz(hover),
    internalJsGzip: gz(internal),
    svgJsGzip: gz(svg),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const limits = JSON.parse(fs.readFileSync(path.join(root, "scripts/size-thresholds.json"), "utf8"));
  let failed = false;
  for (const [name, bytes] of Object.entries(sizes())) {
    const limit = limits[name];
    const over = limit !== undefined && bytes > limit;
    failed ||= over;
    console.log(`${name}: ${bytes} bytes${limit === undefined ? "" : ` (limit ${limit})${over ? " TOO LARGE" : ""}`}`);
  }
  process.exit(failed ? 1 : 0);
}
