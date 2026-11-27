import { readFileSync } from "node:fs";

/** A file in the Rust core's golden folder. */
export const golden = (file: string): URL =>
  new URL(`../../../crates/oviyan-core/tests/golden/${file}`, import.meta.url);

/** A private copy of `<name>.bin`, safe to corrupt in a test. */
export const goldenBytes = (name: string): Uint8Array => new Uint8Array(readFileSync(golden(`${name}.bin`)));
