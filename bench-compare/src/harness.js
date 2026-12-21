// Shared by every page. An adapter is { name, create(el, xs, ys, w, h), setWindow(min, max), destroy() }.
// Data is generated before any timer starts, in the form each library takes best (adapters convert).
export const W = 1000;
export const H = 400;

export function makeData(n) {
  const xs = new Float64Array(n);
  const ys = new Float32Array(n);
  let seed = 12345;
  const rnd = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296);
  for (let i = 0; i < n; i++) {
    xs[i] = i;
    // slow wave + fast wave + noise + rare spikes, so min/max and sampling both matter
    ys[i] = Math.sin(i / (n / 40)) * 50 + Math.sin(i / 97) * 8 + (rnd() - 0.5) * 6 + (rnd() < 0.0005 ? 60 : 0);
  }
  return { xs, ys };
}

const frame = () => new Promise((r) => requestAnimationFrame(r));
const pct = (a, p) => { const s = [...a].sort((x, y) => x - y); return s[Math.min(s.length - 1, Math.floor((s.length * p) / 100))]; };

export async function run(adapter, n, { shot } = {}) {
  const { xs, ys } = makeData(n);
  const el = document.getElementById("chart");
  el.style.cssText = `width:${W}px;height:${H}px`;
  if (adapter.init) await adapter.init(); // loading code (the engine file) is not chart time
  const t0 = performance.now();
  await adapter.create(el, xs, ys, W, H);
  await frame();
  await frame();
  const firstFrameMs = performance.now() - t0;

  let memoryMB = null;
  try {
    if (performance.measureUserAgentSpecificMemory) memoryMB = (await performance.measureUserAgentSpecificMemory()).bytes / 1048576;
  } catch {}

  // 60 pan steps with a window of 10% of the data, then 60 zoom steps from the whole range to 1%
  const steps = [];
  const w = n * 0.1;
  for (let i = 0; i < 60; i++) { const a = ((n - w) * i) / 59; steps.push([a, a + w]); }
  for (let i = 0; i < 60; i++) { const half = (n / 2) * (1 - (0.99 * i) / 59); steps.push([n / 2 - half, n / 2 + half]); }
  const deltas = [];
  const calls = [];
  let last = null;
  for (const [min, max] of steps) {
    await new Promise((res) => requestAnimationFrame((ts) => {
      if (last !== null) deltas.push(ts - last);
      last = ts;
      const c0 = performance.now();
      adapter.setWindow(min, max);
      calls.push(performance.now() - c0);
      res();
    }));
  }
  await frame();
  const d = deltas.slice(4), c = calls.slice(4);
  const out = {
    n, firstFrameMs, memoryMB,
    frameP50: pct(d, 50), frameP95: pct(d, 95), frameMax: Math.max(...d),
    callP50: pct(c, 50), callP95: pct(c, 95),
  };
  if (shot) { adapter.setWindow(0, n); await frame(); await frame(); }
  return out;
}

export function start(adapter) {
  window.__bench = { run: (n, o) => run(adapter, n, o), name: adapter.name };
  window.__ready = true;
}
