import react from "@astrojs/react";
import starlight from "@astrojs/starlight";
import starlightLinksValidator from "starlight-links-validator";
import { defineConfig } from "astro/config";

// Untitled code blocks get a title from their language, so every block reads like an editor window
// ("Terminal" for shell blocks, "TypeScript", "Rust"...). A block with its own title="file.ts" keeps it.
const BLOCK_TITLE = {
  bash: "Terminal", sh: "Terminal", shell: "Terminal", zsh: "Terminal", console: "Terminal",
  powershell: "PowerShell", yaml: "YAML", yml: "YAML", json: "JSON", ts: "TypeScript", typescript: "TypeScript",
  tsx: "TSX", js: "JavaScript", html: "HTML", css: "CSS", toml: "TOML", rust: "Rust", text: "Output", txt: "Output",
  plaintext: "Output",
};
const defaultBlockTitle = {
  name: "oviyan-default-block-title",
  hooks: {
    preprocessCode: ({ codeBlock }) => {
      if (codeBlock.props.title) return;
      const lang = codeBlock.language || "text";
      codeBlock.props.title = BLOCK_TITLE[lang] ?? lang.toUpperCase();
    },
  },
};

export default defineConfig({
  devToolbar: { enabled: false },
  site: "https://oviyan.naveenr.in",
  integrations: [
    starlight({
      title: "Oviyan",
      description:
        "Cross-platform chart engine with a shared Rust layout core, versioned display list, and WebAssembly Canvas 2D player.",
      expressiveCode: {
        plugins: [defaultBlockTitle],
        styleOverrides: {
          borderRadius: "0.75rem",
          borderColor: "var(--ov-line-strong)",
          codeFontSize: "0.85rem",
          codePaddingBlock: "0.85rem",
          codePaddingInline: "1rem",
          frames: {
            frameBoxShadowCssValue: false,
            editorTabBarBackground: "var(--ov-surface-alt)",
            editorTabBarBorderBottomColor: "var(--ov-line-strong)",
            editorActiveTabBackground: "var(--ov-well)",
            editorActiveTabForeground: "var(--ov-ink)",
            editorActiveTabIndicatorTopColor: "var(--ov-accent)",
            editorActiveTabIndicatorBottomColor: "transparent",
          },
        },
      },
      // preload both fonts so a page change does not paint in the fallback font and then swap
      head: [
        ...["inter-latin", "jetbrains-mono-latin"].map((f) => ({
          tag: "link",
          attrs: { rel: "preload", as: "font", type: "font/woff2", href: `/fonts/${f}.woff2`, crossorigin: "anonymous" },
        })),
        { tag: "meta", attrs: { property: "og:image", content: "https://oviyan.naveenr.in/og.jpg" } },
        { tag: "meta", attrs: { property: "og:image:width", content: "1200" } },
        { tag: "meta", attrs: { property: "og:image:height", content: "630" } },
        { tag: "meta", attrs: { name: "twitter:image", content: "https://oviyan.naveenr.in/og.jpg" } },
        // Vercel Web Analytics: page views, no cookies. Served by Vercel, so it is a 404 in local dev
        { tag: "script", attrs: { defer: true, src: "/_vercel/insights/script.js" } },
      ],
      // the reference pages are custom pages (src/pages/reference), which the validator cannot see
      plugins: [starlightLinksValidator({ exclude: ["/reference/**"] })],
      customCss: ["./src/styles/tokens.css", "./src/styles/base.css", "./src/styles/starlight.css"],
      components: {
        Header: "./src/components/starlight/Header.astro",
        Sidebar: "./src/components/starlight/Sidebar.astro",
        ThemeSelect: "./src/components/starlight/ThemeSelect.astro",
      },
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
            { label: "All features", slug: "features" },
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
            { label: "Setup & loading", slug: "guides/setup" },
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
