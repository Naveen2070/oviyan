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

## Open

- Component props, events and the test setup. Owner, needed before 1b.
