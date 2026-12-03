# ADR 0015: Framework wrapper contract

Status: accepted, 2026-11-27.

## Context

React and Angular support must not become two more implementations of the chart.

## Decision

- A wrapper may only create, forward props to `update`, forward events, expose slots and destroy. Behaviour lives in the framework-neutral package.
- React: a client-only component (`"use client"`), chart created in an effect, safe under StrictMode double mount. Peer range `^18 || ^19`.
- Angular: a standalone component with signals; frame, resize and pointer work outside `NgZone`; creation guarded by `isPlatformBrowser`. Supported majors are checked at the start of 1b.
- One shared contract test runs the same scenarios against both.

## Rejected

Per-framework features: the two would drift.

## Cost accepted

A feature must exist in the neutral package before either wrapper can offer it.

## Details

Accepted 2026-11-27. Usage is in [`web-api.md`](../web-api.md).

- The shared behaviour is one function, `mountChart`, in the neutral package.
- Props: `series`, `xAxis`, `width`, `height`, `fontFamily`; React adds `onError`, `className` and `style`; Angular has the `chartError` output. No ready event or slots yet.
- Changes are detected by reference.
- A component whose element has a width but no height is drawn 300px tall, with one console warning. This differs from `createChart`, which draws nothing (accepted 2026-11-27).
- With no listener, errors still reach the console (Angular always logs, because it cannot tell whether anyone listens).
- Angular peer range `^21 || ^22`, built and tested with 21. React `^18 || ^19`, tested with 19. The untested versions are covered when packaging is proven.
- Both are tested by one scenario list in a real browser, not with TestBed. The Angular harness loads the built library with the JIT compiler.
- The neutral package ships a built `dist`, because the Angular compiler cannot consume its TypeScript source.

## Addendum: handle and viewport (step 3)

Added 2026-12-03, replacing "no handle access" above.

- `Mounted` gains the handle calls `getViewport`, `setViewport`, `clearViewport` and `subscribe`. React exposes them through a ref and the `useViewport` hook; Angular through the `viewportChange` output and the `viewport$` Observable. `rxjs` becomes an Angular peer dependency.
- `KEYS`, the by-value comparison of `viewport` and `defaultViewport` (a new object with equal numbers does not re-apply), and the lazy import of the interact entry all live in `mountChart`, not in the wrappers.
- `onViewportChange` is not a compared key, like `onError`; it is attached once per chart life.
- See [ADR 0017](0017-viewport-and-groups.md).
