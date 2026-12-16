import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { docsLoader } from "@astrojs/starlight/loaders";
import { docsSchema } from "@astrojs/starlight/schema";
import { defineCollection, z } from "astro:content";

const CURATED_DOCS_ROOT = fileURLToPath(new URL("../../docs/website/", import.meta.url));

export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
  reference: defineCollection({
    loader: {
      name: "oviyan-curated-web-docs",
      load: async ({ store, renderMarkdown, parseData, generateDigest }) => {
        store.clear();
        const entries = await fs.readdir(CURATED_DOCS_ROOT, { withFileTypes: true });
        const files = entries
          .filter((entry) => entry.isFile() && entry.name.endsWith(".md"))
          .map((entry) => entry.name)
          .sort();

        for (const file of files) {
          const abs = path.join(CURATED_DOCS_ROOT, file);
          const raw = await fs.readFile(abs, "utf8");
          const headingMatch = raw.match(/^#\s+(.+?)\r?\n/);
          const title = headingMatch ? headingMatch[1].trim() : file.replace(/\.md$/i, "");
          const body = headingMatch ? raw.slice(headingMatch[0].length) : raw;
          const id = file.replace(/\.md$/i, "");

          const data = await parseData({
            id,
            data: {
              title,
              sourcePath: `docs/website/${file}`,
            },
            filePath: abs,
          });
          const rendered = await renderMarkdown(body, {
            fileURL: pathToFileURL(abs),
          });
          store.set({
            id,
            data,
            body,
            digest: generateDigest(raw),
            rendered,
          });
        }
      },
    },
    schema: z.object({
      title: z.string(),
      sourcePath: z.string(),
    }),
  }),
};
