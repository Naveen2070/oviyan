// Checks that RELEASE.md, CHANGELOG.md and every published version agree, then prints the release tag.
// RELEASE.md starts with "# vX.Y.Z"; the release workflow uses the rest of it as the GitHub release notes.
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

const tag = read("RELEASE.md").split("\n", 1)[0].match(/^# (v\d+\.\d+\.\d+)\s*$/)?.[1];
if (!tag) throw new Error('RELEASE.md must start with "# vX.Y.Z"');
const version = tag.slice(1);

const found = { "Cargo.toml": read("Cargo.toml").match(/^\[workspace\.package\][^[]*?^version = "([^"]+)"/m)?.[1] };
for (const name of ["chart", "react", "angular"]) {
  const path = `packages/${name}/package.json`;
  found[path] = JSON.parse(read(path)).version;
}
const wrong = Object.entries(found).filter(([, v]) => v !== version);
if (wrong.length) {
  throw new Error(`RELEASE.md says ${tag}, but ${wrong.map(([p, v]) => `${p} says ${v}`).join(", ")}`);
}
if (!read("CHANGELOG.md").includes(`\n## [${version}]`)) throw new Error(`CHANGELOG.md has no section for ${version}`);

console.log(tag);
