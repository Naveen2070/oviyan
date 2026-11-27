import "./style.css";
import { generateSeries, type SeriesData } from "./data";
import { runChartBench } from "./chart-bench";
import { downsample, engineName, initEngine } from "./engine";

const canvas = document.getElementById("chart") as HTMLCanvasElement;
const ctx = canvas.getContext("2d", { alpha: false })!;
const sparkGrid = document.getElementById("sparkline-grid") as HTMLDivElement;

const statDs = document.getElementById("stat-ds")!;
const statDraw = document.getElementById("stat-draw")!;
const statTotal = document.getElementById("stat-total")!;
const statPts = document.getElementById("stat-pts")!;
const statRaf = document.getElementById("stat-raf")!;
const statDropped = document.getElementById("stat-dropped")!;
const btnBench = document.getElementById("btn-bench") as HTMLButtonElement;
const btnSparklines = document.getElementById("btn-sparklines") as HTMLButtonElement;
const btnDomStress = document.getElementById("btn-dom-stress") as HTMLButtonElement;
const btnReset = document.getElementById("btn-reset") as HTMLButtonElement;
const domTooltip = document.getElementById("dom-tooltip") as HTMLDivElement;
const domStressPanel = document.getElementById("dom-stress-panel") as HTMLElement;
const datasetButtons = Array.from(document.querySelectorAll<HTMLButtonElement>("button[data-points]"));

let series: SeriesData = generateSeries(100_000);
let viewX0 = 0;
let viewX1 = series.x.length - 1;
let cssWidth = 800;
let cssHeight = 400;
let dpr = window.devicePixelRatio || 1;
let outBuf = new Float32Array(16384);
let isSparklineMode = false;
let isBenchmarking = false;

const HISTORY = 300;
const dsTimes = new Float64Array(HISTORY);
const drawTimes = new Float64Array(HISTORY);
const totalTimes = new Float64Array(HISTORY);
const rafDeltas = new Float64Array(HISTORY);
let frameCount = 0;
let rafCount = 0;
let droppedFrames = 0;
let isDomStress = false;
let stressCells: HTMLSpanElement[] = [];

function mountDomStress(): void {
  if (stressCells.length > 0) return;
  const frag = document.createDocumentFragment();
  // ~600 rows * 3 elements = ~1,800 live DOM nodes
  for (let i = 0; i < 600; i++) {
    const row = document.createElement("div");
    row.className = "stress-row";
    const label = document.createElement("span");
    label.textContent = `Metric #${i + 1}`;
    const val = document.createElement("span");
    val.textContent = "0.00";
    row.append(label, val);
    frag.appendChild(row);
    if (i < 12) stressCells.push(val); // Top 12 KPIs mutate every frame
  }
  domStressPanel.appendChild(frag);
}

function tickDomStress(frame: number): void {
  if (!isDomStress) return;
  const tx = 20 + ((frame * 7) % Math.max(100, cssWidth - 280));
  const ty = 20 + Math.round(40 * Math.sin(frame * 0.1));
  domTooltip.style.transform = `translate3d(${tx}px, ${ty}px, 0)`;
  domTooltip.textContent = `x=${Math.round(viewX0)}..${Math.round(viewX1)} | f=${frame}`;
  for (let i = 0; i < stressCells.length; i++) {
    stressCells[i].textContent = (100 + Math.sin(frame * 0.05 + i) * 25).toFixed(2);
  }
}

btnDomStress.addEventListener("click", () => {
  if (isBenchmarking) return;
  isDomStress = !isDomStress;
  btnDomStress.textContent = isDomStress ? "DOM Stress: On" : "DOM Stress: Off";
  btnDomStress.classList.toggle("active", isDomStress);
  domTooltip.classList.toggle("hidden", !isDomStress);
  domStressPanel.classList.toggle("hidden", !isDomStress);
  if (isDomStress) mountDomStress();
});

function resetStats(): void {
  frameCount = 0;
  rafCount = 0;
  droppedFrames = 0;
  statDs.textContent = "—";
  statDraw.textContent = "—";
  statTotal.textContent = "—";
  statRaf.textContent = "—";
  statDropped.textContent = "—";
}

function percentile(buf: Float64Array, len: number, p: number): number {
  const slice = Array.from(buf.subarray(0, len)).sort((a, b) => a - b);
  const idx = Math.min(slice.length - 1, Math.floor((p / 100) * slice.length));
  return slice[idx] ?? 0;
}

function updateHud(renderedPoints: number): void {
  const len = Math.min(frameCount, HISTORY);
  if (len === 0) return;

  const ds50 = percentile(dsTimes, len, 50);
  const ds95 = percentile(dsTimes, len, 95);
  const dr50 = percentile(drawTimes, len, 50);
  const dr95 = percentile(drawTimes, len, 95);
  const tot50 = percentile(totalTimes, len, 50);
  const tot95 = percentile(totalTimes, len, 95);
  const tot99 = percentile(totalTimes, len, 99);

  statDs.textContent = `${ds50.toFixed(2)} / ${ds95.toFixed(2)} ms`;
  statDraw.textContent = `${dr50.toFixed(2)} / ${dr95.toFixed(2)} ms`;
  statTotal.textContent = `${tot50.toFixed(2)} / ${tot95.toFixed(2)} / ${tot99.toFixed(2)} ms`;
  statPts.textContent = `${renderedPoints.toLocaleString()} (of ${series.x.length.toLocaleString()})`;
}

function resize(): void {
  dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  cssWidth = Math.max(1, Math.floor(rect.width));
  cssHeight = Math.max(1, Math.floor(rect.height));
  canvas.width = Math.floor(cssWidth * dpr);
  canvas.height = Math.floor(cssHeight * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  const needed = cssWidth * 8 + 16; // M4 emits up to 4 points per column
  if (outBuf.length < needed) {
    outBuf = new Float32Array(needed);
  }
  renderSingle();
}

function renderSingle(): void {
  const t0 = performance.now();
  const ptCount = downsample(series, viewX0, viewX1, cssWidth, cssHeight, outBuf);
  const t1 = performance.now();

  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, cssWidth, cssHeight);

  if (ptCount > 1) {
    ctx.beginPath();
    ctx.moveTo(outBuf[0], outBuf[1]);
    for (let i = 1; i < ptCount; i++) {
      ctx.lineTo(outBuf[i * 2], outBuf[i * 2 + 1]);
    }
    ctx.strokeStyle = "#2c5282";
    ctx.lineWidth = 1.25;
    ctx.stroke();
  }
  const t2 = performance.now();

  const slot = frameCount % HISTORY;
  dsTimes[slot] = t1 - t0;
  drawTimes[slot] = t2 - t1;
  totalTimes[slot] = t2 - t0;
  frameCount++;

  updateHud(ptCount);
}

const sparkCanvases: { canvas: HTMLCanvasElement; ctx: CanvasRenderingContext2D; data: SeriesData }[] = [];

function initSparklines(): void {
  if (sparkCanvases.length > 0) return;
  sparkGrid.innerHTML = "";
  for (let i = 0; i < 20; i++) {
    const c = document.createElement("canvas");
    sparkGrid.appendChild(c);
    const context = c.getContext("2d", { alpha: false })!;
    sparkCanvases.push({ canvas: c, ctx: context, data: generateSeries(50_000) });
  }
}

function renderSparklines(phase: number): void {
  const t0 = performance.now();
  let totalPts = 0;
  let dsAccum = 0;
  let drawAccum = 0;

  for (let i = 0; i < sparkCanvases.length; i++) {
    const item = sparkCanvases[i];
    const rect = item.canvas.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    const targetW = Math.floor(w * dpr);
    const targetH = Math.floor(h * dpr);
    if (item.canvas.width !== targetW || item.canvas.height !== targetH) {
      item.canvas.width = targetW;
      item.canvas.height = targetH;
      item.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }

    const span = item.data.x.length * (0.4 + 0.6 * Math.abs(Math.sin(phase + i * 0.15)));
    const x0 = Math.max(0, (item.data.x.length - span) * 0.5);
    const x1 = x0 + span;

    const a = performance.now();
    const pts = downsample(item.data, x0, x1, w, h, outBuf);
    const b = performance.now();

    item.ctx.fillStyle = "#ffffff";
    item.ctx.fillRect(0, 0, w, h);
    if (pts > 1) {
      item.ctx.beginPath();
      item.ctx.moveTo(outBuf[0], outBuf[1]);
      for (let p = 1; p < pts; p++) {
        item.ctx.lineTo(outBuf[p * 2], outBuf[p * 2 + 1]);
      }
      item.ctx.strokeStyle = "#2c5282";
      item.ctx.lineWidth = 1.25;
      item.ctx.stroke();
    }
    const c = performance.now();

    dsAccum += b - a;
    drawAccum += c - b;
    totalPts += pts;
  }

  const tEnd = performance.now();
  const slot = frameCount % HISTORY;
  dsTimes[slot] = dsAccum;
  drawTimes[slot] = drawAccum;
  totalTimes[slot] = tEnd - t0;
  frameCount++;
  updateHud(totalPts);
}

function runScriptedBenchmark(): void {
  if (isBenchmarking) return;
  isBenchmarking = true;
  btnBench.disabled = true;
  resetStats();

  const totalFrames = 300;
  const maxX = series.x.length - 1;
  let frame = 0;
  let lastRaf = 0;

  const step = (now: number): void => {
    if (lastRaf > 0) {
      const dt = now - lastRaf;
      rafDeltas[rafCount % HISTORY] = dt;
      rafCount++;
      if (dt > 20) droppedFrames++;
    }
    lastRaf = now;

    if (frame >= totalFrames) {
      const rLen = Math.min(rafCount, HISTORY);
      const r50 = percentile(rafDeltas, rLen, 50);
      const r95 = percentile(rafDeltas, rLen, 95);
      const pct = rLen > 0 ? ((droppedFrames / rLen) * 100).toFixed(1) : "0.0";
      statRaf.textContent = `${r50.toFixed(2)} / ${r95.toFixed(2)} ms`;
      statDropped.textContent = `${droppedFrames} / ${rLen} (${pct}%)`;
      isBenchmarking = false;
      btnBench.disabled = false;
      return;
    }

    tickDomStress(frame);

    const t = frame / totalFrames;
    if (isSparklineMode) {
      renderSparklines(t * Math.PI * 2);
    } else {
      const zoom = 1 - 0.92 * Math.sin(t * Math.PI);
      const span = Math.max(200, maxX * zoom);
      const center = maxX * (0.25 + 0.5 * t);
      viewX0 = Math.max(0, center - span * 0.5);
      viewX1 = Math.min(maxX, viewX0 + span);
      renderSingle();
    }

    frame++;
    requestAnimationFrame(step);
  };

  requestAnimationFrame(step);
}

let dragging = false;
let lastX = 0;

canvas.addEventListener("pointerdown", (e) => {
  if (isBenchmarking || isSparklineMode) return;
  dragging = true;
  lastX = e.clientX;
  canvas.setPointerCapture(e.pointerId);
});

canvas.addEventListener("pointermove", (e) => {
  if (!dragging) return;
  const dx = e.clientX - lastX;
  lastX = e.clientX;
  const span = viewX1 - viewX0;
  const shift = -(dx / cssWidth) * span;
  const maxX = series.x.length - 1;
  const nextX0 = Math.max(0, Math.min(maxX - span, viewX0 + shift));
  viewX0 = nextX0;
  viewX1 = nextX0 + span;
  renderSingle();
});

canvas.addEventListener("pointerup", () => {
  dragging = false;
});

canvas.addEventListener(
  "wheel",
  (e) => {
    if (isBenchmarking || isSparklineMode) return;
    e.preventDefault();
    const rect = canvas.getBoundingClientRect();
    const ratio = (e.clientX - rect.left) / cssWidth;
    const span = viewX1 - viewX0;
    const factor = e.deltaY > 0 ? 1.15 : 0.87;
    const maxX = series.x.length - 1;
    const nextSpan = Math.max(50, Math.min(maxX, span * factor));
    const anchor = viewX0 + span * ratio;
    viewX0 = Math.max(0, anchor - nextSpan * ratio);
    viewX1 = Math.min(maxX, viewX0 + nextSpan);
    renderSingle();
  },
  { passive: false }
);

datasetButtons.forEach((btn) => {
  btn.addEventListener("click", () => {
    if (isBenchmarking) return;
    datasetButtons.forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    const count = Number(btn.dataset.points);
    series = generateSeries(count);
    viewX0 = 0;
    viewX1 = series.x.length - 1;
    resetStats();
    if (!isSparklineMode) renderSingle();
  });
});

btnBench.addEventListener("click", runScriptedBenchmark);

btnReset.addEventListener("click", () => {
  viewX0 = 0;
  viewX1 = series.x.length - 1;
  resetStats();
  if (!isSparklineMode) renderSingle();
});

btnSparklines.addEventListener("click", () => {
  if (isBenchmarking) return;
  isSparklineMode = !isSparklineMode;
  btnSparklines.textContent = isSparklineMode ? "Mode: 20x Sparklines" : "Mode: Single Chart";
  canvas.classList.toggle("hidden", isSparklineMode);
  sparkGrid.classList.toggle("hidden", !isSparklineMode);
  resetStats();
  if (isSparklineMode) {
    initSparklines();
    renderSparklines(0);
  } else {
    resize();
  }
});

initEngine().then(() => {
  if (engineName === "chart") return void runChartBench(document.getElementById("stage")!);
  new ResizeObserver(resize).observe(canvas);
  resize();
});
