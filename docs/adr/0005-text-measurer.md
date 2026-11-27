# ADR 0005: Text measurer and host callbacks

Status: accepted, 2026-11-23; cache and error details accepted 2026-11-27.

## Context

Layout needs label widths synchronously. Charts must use the host application's own font.

## Decision

- The browser measures with `ctx.measureText` through a JavaScript callback. The core `TextMeasurer` trait does not change.
- A `CachingMeasurer` in `oviyan-ffi`, generic over a closure so native tests can drive it, holds the cache. One font per chart; the key is (size bits, string); at most 4096 entries, cleared when full.
- The cache is also cleared when `document.fonts` finishes loading, the font family changes or the device pixel ratio changes; layout then runs again once.
- A record mode writes one (size, width, string) line per measurement, and a replay mode reads it, so a layout can be reproduced in a Rust test.
- The measurer and the player build the font string with the same `fontCss(font, size)` function.

### Rules for every host callback

These also cover the offset and formatter callbacks of [ADR 0014](0014-time-axis-and-time-zones.md).

- All go through one trampoline: no re-entry into WASM, and results are sanitised (a bad width becomes 0).
- The JavaScript shim catches every exception, so a throw never crosses into Rust.
- A swallowed failure is reported by TypeScript through `onError` with code 1000 `HostCallbackFailed`, at most once per build.
- Each callback is optional and has a core default.

## Rejected

- Two-pass layout: up to twice the work on a cold frame, and tick strings come out of layout.
- A bundled Latin width table: the canvas font would have to match it. It stays a possible later upgrade.
- A cache in JavaScript: every future native player would rewrite it, and Rust tests could not see it.

## Cost accepted

Layout is not pixel-identical across machines, because fonts differ. The earlier goal of identical Latin layout everywhere is dropped for the web player. Golden tests keep using the fixed-width fake.
