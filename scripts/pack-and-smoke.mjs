// Proves the packages work outside this repo: packs them, copies each example to a temporary
// folder, installs and builds it with npm, then checks in headless Chromium that both charts draw.
// Usage: node scripts/pack-and-smoke.mjs [--keep] [example...]   (build the packages first; see `pack:all`)
// --keep leaves the work folder, with the installed and built apps, in place.
import { execSync, spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const { chromium } = createRequire(path.join(root, "packages/chart/package.json"))("@playwright/test");

const DEV_PORT = 4398;
const SKIP = new Set(["node_modules", "dist", ".next", "out", ".angular", "package-lock.json"]);
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".wasm": "application/wasm",
};
const env = { ...process.env, NEXT_TELEMETRY_DISABLED: "1", NG_CLI_ANALYTICS: "false" };

// a shell, because npm and pnpm are .cmd files on Windows; no command carries outside input
const run = (command, cwd) =>
  execSync(command, { cwd, env, stdio: "pipe", encoding: "utf8", maxBuffer: 64 * 1024 * 1024, timeout: 10 * 60_000 });

function serve(dir) {
  const server = http.createServer((request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    const file = path.resolve(dir, `.${decodeURIComponent(pathname === "/" ? "/index.html" : pathname)}`);
    if (!file.startsWith(dir + path.sep) || !fs.statSync(file, { throwIfNoEntry: false })?.isFile()) {
      response.writeHead(404).end("not found");
      return;
    }
    response.writeHead(200, { "content-type": TYPES[path.extname(file)] ?? "application/octet-stream" });
    fs.createReadStream(file).pipe(response);
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

/** Pixels of the line's colour on the first canvas and of the bars' colour on the second. */
function countColours() {
  const canvases = [...document.querySelectorAll("canvas")];
  const count = (canvas, channel) => {
    if (!canvas?.width || !canvas.height) return 0;
    const data = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
    let n = 0;
    for (let i = 0; i < data.length; i += 4) {
      const others = [0, 1, 2].filter((c) => c !== channel);
      if (data[i + channel] > 200 && others.every((c) => data[i + c] < 80) && data[i + 3] > 100) n++;
    }
    return n;
  };
  return { canvases: canvases.length, red: count(canvases[0], 0), blue: count(canvases[1], 2) };
}

/** Returns what is wrong with one page; empty means it passed. */
async function check(browser, url, inline) {
  const page = await browser.newPage();
  const problems = [];
  let asked = 0;
  let loaded = 0;
  const isWasm = (u) => new URL(u).pathname.endsWith(".wasm");
  page.on("console", (m) => {
    if (m.type() === "error" || (m.type() === "warning" && m.text().startsWith("oviyan:"))) {
      problems.push(`console ${m.type()}: ${m.text()}`);
    }
  });
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("request", (r) => isWasm(r.url()) && asked++);
  page.on("response", (r) => {
    if (r.status() >= 400) problems.push(`${r.status()} ${r.url()}`);
    else if (isWasm(r.url()) && r.status() === 200) loaded++;
  });
  const drawn = (seen) => seen?.red >= 50 && seen.blue >= 50;
  /** Waits for both charts and returns the last pixel counts. */
  const settle = async () => {
    let seen;
    for (const end = Date.now() + 15_000; ; await sleep(200)) {
      // a dev server may reload the page once, which fails the evaluation in flight
      seen = (await page.evaluate(countColours).catch(() => undefined)) ?? seen;
      if (drawn(seen) || Date.now() > end) return seen;
    }
  };
  try {
    await page.goto(url);
    const first = await settle();
    if (!drawn(first)) problems.push(`charts not drawn: ${JSON.stringify(first)}`);
    await sleep(500); // late errors, or a reload that leaves the page blank
    const last = drawn(first) ? await settle() : first;
    if (drawn(first) && !drawn(last)) problems.push(`charts disappeared after drawing: ${JSON.stringify(last)}`);
    if (inline && asked > 0) problems.push("an inline page requested a .wasm file");
    if (!inline && loaded === 0) problems.push("no .wasm file was loaded");
  } catch (error) {
    problems.push(error.message);
  } finally {
    await page.close();
  }
  return problems;
}

/** Whether the URL answers in time. `silent` is the result for a server that accepts but never answers. */
const reachable = (url, silent = false) =>
  fetch(url, { signal: AbortSignal.timeout(5_000) }).then(
    () => true,
    (error) => silent && error.name === "TimeoutError",
  );

/** Starts the example's dev server, checks its first page and stops it. */
async function checkDev(browser, cwd, args) {
  const url = `http://localhost:${DEV_PORT}/`;
  if (await reachable(url, true)) return [`port ${DEV_PORT} is already in use`];
  const child = spawn(process.execPath, args, { cwd, env, stdio: ["ignore", "pipe", "pipe"] });
  const exited = once(child, "exit");
  let output = "";
  for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => (output += d));
  try {
    for (const end = Date.now() + 90_000; !(await reachable(url)); await sleep(500)) {
      if (child.exitCode !== null || Date.now() > end) return [`the dev server did not start\n${output}`];
    }
    const problems = await check(browser, url, false);
    return problems.length ? [...problems, `dev server output:\n${output}`] : [];
  } finally {
    child.kill();
    if (child.exitCode === null) await exited;
  }
}

const examples = path.join(root, "examples");
const args = process.argv.slice(2);
const keep = args.includes("--keep");
const picked = args.filter((a) => a !== "--keep");
const names = picked.length ? picked : fs.readdirSync(examples).sort();
const work = fs.mkdtempSync(path.join(os.tmpdir(), "oviyan-smoke-"));
const tarballs = path.join(work, "tarballs");
for (const name of ["chart", "react", "angular"]) {
  run(`pnpm pack --pack-destination "${tarballs}"`, path.join(root, "packages", name));
}
for (const file of fs.readdirSync(tarballs)) {
  fs.renameSync(path.join(tarballs, file), path.join(tarballs, file.replace(/-\d+\.\d+\.\d+\.tgz$/, ".tgz")));
}

const browser = await chromium.launch();
let failed = false;
const report = (label, problems) => {
  failed ||= problems.length > 0;
  console.log(`${problems.length ? "FAIL" : "ok  "} ${label}`);
  for (const problem of problems) console.log(`       ${problem}`);
};

for (const name of names) {
  const cwd = path.join(work, name);
  try {
    fs.cpSync(path.join(examples, name), cwd, { recursive: true, filter: (f) => !SKIP.has(path.basename(f)) });
    const { smoke } = JSON.parse(fs.readFileSync(path.join(cwd, "package.json"), "utf8"));
    run("npm install --no-audit --no-fund", cwd);
    run("npm run build", cwd);
    const server = await serve(path.join(cwd, smoke.dir));
    try {
      for (const file of smoke.pages) {
        const url = `http://127.0.0.1:${server.address().port}/${file === "index.html" ? "" : file}`;
        report(`${name} ${file}`, await check(browser, url, file.startsWith("inline")));
      }
    } finally {
      server.closeAllConnections();
      server.close();
    }
    if (smoke.dev) report(`${name} dev server`, await checkDev(browser, cwd, smoke.dev));
  } catch (error) {
    const output = `${error.stdout ?? ""}${error.stderr ?? ""}`.trim().split("\n").slice(-40).join("\n");
    report(name, [`${error.message}\n${output}`]);
  }
}

await browser.close();
if (failed || keep) console.log(`The work folder is kept: ${work}`);
else fs.rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
process.exit(failed ? 1 : 0);
