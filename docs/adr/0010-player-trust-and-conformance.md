# ADR 0010: Player trust and conformance

Status: accepted, 2026-11-27.

## Context

The TypeScript reader is a second decoder of the format. It must not drift from the Rust one.

## Decision

- In production the reader trusts same-origin bytes: it rejects a wrong version or an unknown opcode as a whole and bounds-checks every read. Full validation is an optional development mode.
- Conformance test, on Node without a browser: the Rust golden harness also writes each list's bytes as `.bin`; the TypeScript reader decodes them and its dump must equal the golden text. Seven goldens are compared this way. `synthetic` is checked by decoding only, because its escaped Tamil text follows the Rust toolchain's Unicode tables.
- The decoder ignores the `epoch` header word. It stays unused until step 4.

## Rejected

Always running the full Rust validation rules in the browser: duplicate code and per-frame cost for bytes produced by our own module.

## Cost accepted

A corrupt list from a mismatched build may be reported less precisely in production. The WASM API version check ([ADR 0004](0004-bridge-and-options-blob.md)) guards against that mismatch.
