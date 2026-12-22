# v0.1.0

First public release of Oviyan: a chart engine with a Rust core, a web chart with React and Angular components, and SVG export.

## Highlights

- Line, bar and mixed charts, up to 32 series and 4 y axes, with zoom and pan, linked charts, tooltip and legend toggling.
- Built for large series: a min/max index, a SIMD build with a scalar fallback, and evenly spaced x that needs no array.
- SVG export with no browser.

## Packages

- npm: `@oviyan/chart`, `@oviyan/react`, `@oviyan/angular`
- crates.io: `oviyan-core`, `oviyan-export`, `oviyan-ffi`

## Before you use it

Versions before 1.0 are experimental: the API and the display-list format may change between minor versions. Known limits are in the [changelog](https://github.com/Naveen2070/oviyan/blob/v0.1.0/CHANGELOG.md), and the docs are at <https://oviyan.naveenr.in>.
