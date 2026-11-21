# Oviyan v0.0 Benchmark Baseline

## Test Devices

- **Desktop:** 12th Gen Intel(R) Core(TM) i7-1255U, win32 x64, Chromium 159.0.8154.6
- **Mobile:** `<Android model, SoC, Chrome version, Display Hz>`

## Results — Isolated (300-frame scripted pan/zoom)

| Points | Device  | Downsample p50/p95 (ms) | Draw p50/p95 (ms) | Total p95 (ms) | rAF p95 (ms) | Dropped (>20ms) | 60fps? |
| ------ | ------- | ----------------------- | ----------------- | -------------- | ------------ | --------------- | ------ |
| 100k   | Desktop | 0.20 / 0.60             | 0.10 / 0.20       | 0.70           | 16.90        | 0 / 300 (0.0%)  | Yes    |
| 1M     | Desktop | 0.90 / 1.80             | 0.10 / 0.10       | 1.90           | 16.90        | 0 / 300 (0.0%)  | Yes    |
| 5M     | Desktop | 2.70 / 5.70             | 0.00 / 0.10       | 5.80           | 16.90        | 0 / 300 (0.0%)  | Yes    |
| 100k   | Android |                         |                   |                |              |                 |        |
| 1M     | Android |                         |                   |                |              |                 |        |
| 5M     | Android |                         |                   |                |              |                 |        |

## Results — UI & Device Stress (DOM Stress + 4x CPU)

DOM Stress mounts ~1,800 live dashboard nodes and updates a floating HTML tooltip + KPI counters every frame.

| Points | Device                 | Downsample p50/p95 (ms) | Draw p50/p95 (ms) | Total p95 (ms) | rAF p95 (ms) | Dropped (>20ms)   | 60fps? |
| ------ | ---------------------- | ----------------------- | ----------------- | -------------- | ------------ | ----------------- | ------ |
| 100k   | Desktop (DOM Stress)   | 0.20 / 0.50             | 0.10 / 0.20       | 0.60           | 16.90        | 0 / 300 (0.0%)    | Yes    |
| 1M     | Desktop (DOM Stress)   | 1.00 / 1.90             | 0.10 / 0.10       | 1.90           | 16.80        | 0 / 300 (0.0%)    | Yes    |
| 5M     | Desktop (DOM Stress)   | 2.80 / 6.10             | 0.00 / 0.10       | 6.20           | 16.80        | 0 / 300 (0.0%)    | Yes    |
| 100k   | Desktop (4x CPU + DOM) | 1.00 / 2.10             | 0.20 / 0.50       | 2.30           | 16.80        | 1 / 300 (0.3%)    | Yes    |
| 1M     | Desktop (4x CPU + DOM) | 4.10 / 9.20             | 0.20 / 0.40       | 9.40           | 16.80        | 9 / 300 (3.0%)    | No     |
| 5M     | Desktop (4x CPU + DOM) | 13.70 / 27.10           | 0.20 / 0.40       | 27.30          | 33.40        | 120 / 300 (40.0%) | No     |
| 100k   | Android (DOM Stress)   |                         |                   |                |              |                   |        |
| 1M     | Android (DOM Stress)   |                         |                   |                |              |                   |        |
| 5M     | Android (DOM Stress)   |                         |                   |                |              |                   |        |

## 20x Sparklines Dashboard Stress Test

| Device                 | Points per Sparkline | Total p50/p95 (ms) | rAF p95 (ms) | Dropped (>20ms)   | 60fps? |
| ---------------------- | -------------------- | ------------------ | ------------ | ----------------- | ------ |
| Desktop                | 50k                  | 2.40 / 2.80        | 16.90        | 0 / 300 (0.0%)    | Yes    |
| Desktop (DOM Stress)   | 50k                  | 3.00 / 3.40        | 16.90        | 0 / 300 (0.0%)    | Yes    |
| Desktop (4x CPU + DOM) | 50k                  | 15.50 / 18.50      | 33.40        | 146 / 300 (48.7%) | No     |
| Android                | 50k                  |                    |              |                   |        |
| Android (DOM Stress)   | 50k                  |                    |              |                   |        |

## Decisions Locked for v0.1

- **GPU backend needed for line charts?** (Yes / No — stay deferred to Phase 6)
- **Confirmed Web WASM gzipped budget:** `<= 250 KB` (adjust if needed)
- **Bottlenecks observed:** (e.g., `ctx.stroke()` cost vs. JS loop cost vs. DOM tooltip reflow)
