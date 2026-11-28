import { fileURLToPath } from "node:url";

export default {
  mode: "production",
  entry: { index: "./src/index.js", inline: "./src/inline.js" },
  output: { path: fileURLToPath(new URL("dist", import.meta.url)), filename: "[name].js", clean: true },
};
