import { defineConfig } from "@playwright/test";

const ORIGIN = "http://127.0.0.1:5188";

export default defineConfig({
  testDir: "./e2e",
  use: { baseURL: ORIGIN },
  projects: [
    { name: "dpr1", use: { deviceScaleFactor: 1 } },
    { name: "dpr2", use: { deviceScaleFactor: 2 } },
  ],
  webServer: [
    {
      command: "pnpm exec vite --host 127.0.0.1 --port 5188 --strictPort",
      url: `${ORIGIN}/e2e/harness.html`,
      reuseExistingServer: !process.env.CI,
    },
    {
      command: "node e2e/static-server.mjs",
      url: "http://127.0.0.1:5190/e2e/no-build.html",
      reuseExistingServer: !process.env.CI,
    },
  ],
});
