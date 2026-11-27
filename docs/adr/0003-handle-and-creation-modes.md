# ADR 0003: Chart handle and creation modes

Status: accepted, 2026-11-27.

## Context

The WASM module loads asynchronously. Hosts differ in who should wait for it.

## Decision

- The handle has `update`, `destroy` and `ready`. `destroy` is idempotent.
- The option `mode?: 'deferred' | 'async' | 'sync'` selects how loading works. The default is `'deferred'`.
  - `'deferred'`: the handle returns at once; calls are queued until `ready` resolves.
  - `'async'`: `createChart` returns a promise of the handle.
  - `'sync'`: the host awaits `initOviyan({ wasmUrl })` first; `createChart` is then fully synchronous and throws a clear error if init was skipped.
- All three share one internal path and one lazily created WASM instance. No top-level `await`.
- TypeScript overloads give each mode its return type. The framework wrappers use `'deferred'`.

## Rejected

A single creation style. Each one fails somewhere: a queue can hide errors, `async` needs cancel flags in wrappers, explicit init breaks zero-config use.

## Cost accepted

Three paths to test, and a return type that depends on `mode`.
