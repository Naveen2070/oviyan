import react from "@astrojs/react";
import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://naveen2070.github.io",
  integrations: [
    starlight({
      title: "Oviyan",
      description:
        "Cross-platform chart engine with a shared Rust layout core, versioned display list, and WebAssembly Canvas 2D player.",
      customCss: ["./src/styles/tokens.css", "./src/styles/starlight.css"],
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: "https://github.com/Naveen2070/oviyan",
        },
      ],
      sidebar: [
        {
          label: "Start here",
          items: [
            { label: "Getting started", slug: "getting-started" },
            { label: "Benchmarks", slug: "benchmarks" },
          ],
        },
        {
          label: "Frameworks",
          items: [
            { label: "Vanilla TypeScript", slug: "frameworks/vanilla" },
            { label: "React", slug: "frameworks/react" },
            { label: "Angular", slug: "frameworks/angular" },
          ],
        },
        {
          label: "Guides",
          items: [
            { label: "Zoom, pan & linked charts", slug: "guides/zoom-pan" },
            { label: "Hover tooltips", slug: "guides/tooltips" },
            { label: "Legend & multiple axes", slug: "guides/legend-axes" },
          ],
        },
        {
          label: "Reference",
          items: [
            { label: "Web API", link: "/reference/web-api" },
            { label: "Display list v0", link: "/reference/display-list" },
            { label: "SVG export", link: "/reference/svg-export" },
            { label: "Architecture decisions", link: "/reference/architecture-decisions" },
          ],
        },
      ],
    }),
    react({
      include: ["**/components/react/**", "**/*.tsx"],
    }),
  ],
  vite: {
    optimizeDeps: {
      exclude: ["@oviyan/chart", "@oviyan/react"],
    },
    assetsInclude: ["**/*.wasm"],
  },
});
