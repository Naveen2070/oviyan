# ADR 0002: Public options shape

Status: accepted, 2026-11-27.

## Context

The web API hardens once users depend on it. A one-series shape in step 1 would break when step 2 adds several series.

## Decision

- `createChart(container, options)` takes one options object. The TypeScript signatures are in [`docs/web-api.md`](../web-api.md).
- `series` is a list from the first release. Step 1 accepts exactly one entry; step 2 lifts that limit.
- The x axis is described once, in `xAxis`, with category names in `xAxis.categories` (not per series). The default type is `value`; step 1 accepts `category` for bars and `value` otherwise.
- Later steps add only optional fields.
- Options are plain serialisable data. The only function-valued options are the callbacks `onError` and, from step 2d, `formatTick`.
- The package is `0.x` and experimental.

## Rejected

- A single-series shape in step 1 (breaks in step 2).
- Per-series `categories` (does not fit one shared x axis).

## Cost accepted

Step 1 validates a list that may hold only one item.

## Details

A series without `x` uses 0, 1, 2 and so on (accepted 2026-11-27).
