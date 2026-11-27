# ADR 0008: Update semantics

Status: accepted, 2026-11-25.

## Context

Hosts change data and options often, sometimes several times per frame.

## Decision

- `update` replaces data and shallow-merges options.
- Several updates in one frame draw once.
- The viewport is kept, except when the x axis type or the series count changes (or a reset is requested). The viewport becomes user-visible with zoom in step 3.
- Streaming `append` is a later, separate method.

## Rejected

A streaming `append` in step 1: not needed to prove the engine path.

## Cost accepted

A small change to large data copies the whole series into WASM again.
