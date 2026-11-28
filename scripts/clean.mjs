// Removes what can be installed or built again: every node_modules folder and Rust's target folder.
// `pnpm setup:all` brings them back.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** `node_modules` inside each folder of `group`. */
function nested(group) {
  const dir = path.join(root, group);
  if (!fs.existsSync(dir)) return [];
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => path.join(dir, entry.name, "node_modules"));
}

const targets = [path.join(root, "node_modules"), ...nested("packages"), ...nested("examples"), path.join(root, "target")];

let failed = false;
for (const target of targets) {
  if (!fs.existsSync(target)) continue;
  try {
    // links inside node_modules are removed as links; what they point to stays
    fs.rmSync(target, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    console.log(`removed ${path.relative(root, target)}`);
  } catch (error) {
    failed = true;
    console.error(`could not remove ${path.relative(root, target)}: ${error.message}`);
  }
}
process.exit(failed ? 1 : 0);
