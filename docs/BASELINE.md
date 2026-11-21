# Oviyan v0.0 Benchmark Baseline

## Test Devices
- **Desktop:** `<CPU, OS, Browser, Display Hz>`
- **Mobile:** `<Android model, SoC, Chrome version, Display Hz>`

## Results (300-frame scripted pan/zoom)

| Points | Device | Downsample p50 / p95 (ms) | Canvas Draw p50 / p95 (ms) | Total p95 (ms) | 60fps (<16.6ms)? |
|---|---|---|---|---|---|
| 100k | Desktop | | | | |
| 1M | Desktop | | | | |
| 5M | Desktop | | | | |
| 100k | Android | | | | |
| 1M | Android | | | | |
| 5M | Android | | | | |

## 20x Sparklines Dashboard Stress Test

| Device | Points per Sparkline | Total p50 / p95 (ms) | 60fps (<16.6ms)? |
|---|---|---|---|
| Desktop | 50k | | |
| Android | 50k | | |

## Decisions Locked for v0.1
- **GPU backend needed for line charts?** (Yes / No — stay deferred to Phase 6)
- **Confirmed Web WASM gzipped budget:** `<= 250 KB` (adjust if needed)
- **Bottlenecks observed:** (e.g., `ctx.stroke()` cost vs. JS loop cost)
