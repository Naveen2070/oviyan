import { defineConfig } from "@playwright/test";

const ORIGIN = "http://127.0.0.1:5189";

export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.ts",
  use: { baseURL: ORIGIN },
  // one project per framework; scenarios.spec.ts runs against each project's page
  projects: [
    { name: "react", metadata: { page: "/react.html", demo: "/demo-react.html" }, testIgnore: "angular-only.spec.ts" },
    { name: "angular", metadata: { page: "/angular.html", demo: "/demo-angular.html" } },
  ],
  webServer: {
    command: "pnpm exec vite --host 127.0.0.1 --port 5189 --strictPort",
    url: `${ORIGIN}/react.html`,
    reuseExistingServer: !process.env.CI,
  },
});
