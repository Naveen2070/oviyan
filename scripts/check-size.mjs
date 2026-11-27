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
  // everything a page loads as script: the package and the generated glue
  const bundle = buildSync({
    entryPoints: [path.join(root, "packages/chart/src/index.ts")],
    bundle: true,
    minify: true,
    format: "esm",
    write: false,
    logLevel: "error",
  });
  return { wasmGzip: gzipSync(wasm).length, jsGzip: gzipSync(bundle.outputFiles[0].contents).length };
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
