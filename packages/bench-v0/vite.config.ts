import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// the benchmark measures the chart's current source, not the last build of its dist folder
const source = (file: string) => fileURLToPath(new URL(`../chart/src/${file}`, import.meta.url));

export default defineConfig({
  resolve: {
    alias: [
      { find: /^@oviyan\/chart$/, replacement: source("index.ts") },
      { find: /^@oviyan\/chart\/internal$/, replacement: source("internal.ts") },
    ],
  },
});
