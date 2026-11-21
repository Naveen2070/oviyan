# Oviyan v0.0 Benchmark Baseline

## Test Devices
- **Desktop:** `<CPU, OS, Browser, Display Hz>`
- **Mobile:** `<Android model, SoC, Chrome version, Display Hz>`

## Results — Isolated (300-frame scripted pan/zoom)

| Points | Device | Downsample p50/p95 (ms) | Draw p50/p95 (ms) | Total p95 (ms) | rAF p95 (ms) | Dropped (>20ms) | 60fps? |
|---|---|---|---|---|---|---|---|
| 100k | Desktop | | | | | | |
| 1M | Desktop | | | | | | |
| 5M | Desktop | | | | | | |
| 100k | Android | | | | | | |
| 1M | Android | | | | | | |
| 5M | Android | | | | | | |

## Results — UI & Device Stress (DOM Stress + 4x CPU)

DOM Stress mounts ~1,800 live dashboard nodes and updates a floating HTML tooltip + KPI counters every frame.

| Points | Device | Downsample p50/p95 (ms) | Draw p50/p95 (ms) | Total p95 (ms) | rAF p95 (ms) | Dropped (>20ms) | 60fps? |
|---|---|---|---|---|---|---|---|
| 100k | Desktop (DOM Stress) | | | | | | |
| 1M | Desktop (DOM Stress) | | | | | | |
| 5M | Desktop (DOM Stress) | | | | | | |
| 100k | Desktop (4x CPU + DOM) | | | | | | |
| 1M | Desktop (4x CPU + DOM) | | | | | | |
| 5M | Desktop (4x CPU + DOM) | | | | | | |
| 100k | Android (DOM Stress) | | | | | | |
| 1M | Android (DOM Stress) | | | | | | |
| 5M | Android (DOM Stress) | | | | | | |

## 20x Sparklines Dashboard Stress Test

| Device | Points per Sparkline | Total p50/p95 (ms) | rAF p95 (ms) | Dropped (>20ms) | 60fps? |
|---|---|---|---|---|---|
| Desktop | 50k | | | | |
| Desktop (DOM Stress) | 50k | | | | |
| Desktop (4x CPU + DOM) | 50k | | | | |
| Android | 50k | | | | |
| Android (DOM Stress) | 50k | | | | |

## Decisions Locked for v0.1
- **GPU backend needed for line charts?** (Yes / No — stay deferred to Phase 6)
- **Confirmed Web WASM gzipped budget:** `<= 250 KB` (adjust if needed)
- **Bottlenecks observed:** (e.g., `ctx.stroke()` cost vs. JS loop cost vs. DOM tooltip reflow)
