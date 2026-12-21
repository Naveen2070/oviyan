// Builds the engine twice and then the chart package: the scalar module (the glue, the types and
// oviyan_ffi_bg.wasm, in packages/chart/src/wasm) and a SIMD module beside it
// (oviyan_ffi_bg.simd.wasm). One glue file serves both, so the build stops if the two differ.
// The loader picks the SIMD file when the browser can run it (packages/chart/src/bridge.ts).
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const out = path.join(root, "packages/chart/src/wasm");
const simdOut = path.join(root, "target/wasm-simd");
const shell = process.platform === "win32"; // wasm-pack and pnpm are .cmd shims there

const pack = (dir, env) =>
  execFileSync("wasm-pack", ["build", "crates/oviyan-ffi", "--release", "--target", "web", "--out-dir", dir], {
    cwd: root,
    stdio: "inherit",
    shell,
    env: { ...process.env, ...env },
  });

pack(path.relative(path.join(root, "crates/oviyan-ffi"), out));
// its own target folder, so switching flags never rebuilds the other flavour's dependencies
pack(path.relative(path.join(root, "crates/oviyan-ffi"), simdOut), {
  RUSTFLAGS: `${process.env.RUSTFLAGS ?? ""} -C target-feature=+simd128`.trim(),
  CARGO_TARGET_DIR: path.join(root, "target/simd"),
});

for (const f of ["oviyan_ffi.js", "oviyan_ffi.d.ts"]) {
  if (!fs.readFileSync(path.join(out, f)).equals(fs.readFileSync(path.join(simdOut, f)))) {
    throw new Error(`build-wasm: ${f} differs between the scalar and the SIMD build; one glue file must serve both`);
  }
}
fs.copyFileSync(path.join(simdOut, "oviyan_ffi_bg.wasm"), path.join(out, "oviyan_ffi_bg.simd.wasm"));

execFileSync("pnpm", ["--filter", "@oviyan/chart", "build"], { cwd: root, stdio: "inherit", shell });
