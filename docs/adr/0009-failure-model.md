# ADR 0009: Failure model

Status: accepted, 2026-11-27.

## Context

The core never panics, but hosts can still send bad options, and a trapped WASM module affects every chart on the page.

## Decision

- Bad options or data keep the last good frame on screen and call `onError(code, message)` with a message that names the option.
- Only programmer errors throw: no container, a call other than `destroy` on a destroyed handle, or `'sync'` mode without init.
- Nothing throws inside a draw frame.
- A core build error leaves an empty list, so the host swaps in new bytes only on success.
- If the WASM module traps, one catch marks all charts dead and reports it.

## Rejected

- Throwing on bad data: it would break a live dashboard for one bad update.
- Clearing the chart on error: the user loses the last correct picture.

## Cost accepted

A chart can show old data after a failed update; the host must watch `onError`.

## Details

Accepted 2026-11-27: a module that fails to load or traps reports 1001 `ChartEngineCrashed`; an option rejected in TypeScript reports 1002 `InvalidOption`; with no `onError`, errors go to `console.warn`.
