// The `ng-add` schematic, run on an in-memory workspace.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { Tree } = require("@angular-devkit/schematics");
const { SchematicTestRunner, UnitTestTree } = require("@angular-devkit/schematics/testing");

const COLLECTION = fileURLToPath(new URL("../schematics/collection.json", import.meta.url));
const WASM = "/node_modules/@oviyan/chart/dist/wasm/oviyan_ffi_bg.wasm";
const INPUT = "node_modules/@oviyan/chart/dist/wasm";
const ENTRY = { glob: "oviyan_ffi_bg*.wasm", input: INPUT, output: "wasm" };

const app = (options = {}, configurations) => ({
  projectType: "application",
  root: "",
  architect: { build: { builder: "@angular/build:application", options, ...(configurations && { configurations }) } },
});
const library = () => ({
  projectType: "library",
  root: "lib",
  architect: { build: { builder: "@angular/build:ng-packagr", options: {} } },
});

/** A workspace holding these projects; `text` edits the file's text, to add what JSON cannot. */
function workspace(projects, { text = (t) => t, wasm = true } = {}) {
  const tree = new UnitTestTree(Tree.empty());
  tree.create("/angular.json", text(JSON.stringify({ version: 1, projects }, null, 2)));
  if (wasm) tree.create(WASM, "");
  return tree;
}

const run = (tree, options = {}) => new SchematicTestRunner("oviyan", COLLECTION).runSchematic("ng-add", options, tree);

/** The parsed workspace, ignoring the comment lines the tests add. */
const read = (tree) => JSON.parse(tree.readText("/angular.json").replace(/^\s*\/\/.*$/gm, ""));
const build = (tree, name) => read(tree).projects[name].architect.build;

test("adds the entry and keeps comments", async () => {
  const comment = "// keep me";
  const tree = workspace(
    { site: app({ assets: ["src/favicon.ico"] }) },
    { text: (t) => t.replace('"projects"', `${comment}\n  "projects"`) },
  );

  const out = await run(tree);

  assert.deepEqual(build(out, "site").options.assets, ["src/favicon.ico", ENTRY]);
  assert.ok(out.readText("/angular.json").includes(comment));
});

test("changes nothing the second time", async () => {
  const first = await run(workspace({ site: app() }));
  const text = first.readText("/angular.json");

  const second = await run(first);

  assert.equal(second.readText("/angular.json"), text);
});

test("leaves a custom output alone", async () => {
  const tree = workspace({ site: app({ assets: [{ ...ENTRY, output: "static" }] }) });
  const text = tree.readText("/angular.json");

  const out = await run(tree);

  assert.equal(out.readText("/angular.json"), text);
});

test("sees the same folder however it is spelled", async () => {
  for (const input of [`./${INPUT}`, `${INPUT}/`, INPUT.replaceAll("/", "\\"), `.//${INPUT}//`]) {
    const tree = workspace({ site: app({ assets: [{ ...ENTRY, input }] }) });
    const text = tree.readText("/angular.json");

    const out = await run(tree);

    assert.equal(out.readText("/angular.json"), text, input);
  }
});

test("adds the entry to a configuration with its own assets", async () => {
  const tree = workspace({ site: app({}, { production: { assets: [] }, development: { optimization: false } }) });

  const { options, configurations } = build(await run(tree), "site");

  assert.deepEqual(options.assets, [ENTRY]);
  assert.deepEqual(configurations.production.assets, [ENTRY]);
  assert.deepEqual(configurations.development, { optimization: false });
});

test("picks the only application", async () => {
  const out = await run(workspace({ lib: library(), site: app() }));

  assert.deepEqual(build(out, "site").options.assets, [ENTRY]);
  assert.deepEqual(build(out, "lib").options, {});
});

test("asks for a project when there are several", async () => {
  await assert.rejects(run(workspace({ a: app(), b: app() })), /a, b.*--project/);
});

test("uses the named project", async () => {
  const out = await run(workspace({ a: app(), b: app() }), { project: "b" });

  assert.deepEqual(build(out, "b").options.assets, [ENTRY]);
  assert.deepEqual(build(out, "a").options, {});
});

test("rejects an unknown project or one without a build target", async () => {
  await assert.rejects(run(workspace({ site: app() }), { project: "nope" }), /nope/);
  const tests = { projectType: "application", root: "e2e", architect: {} };
  await assert.rejects(run(workspace({ site: app(), e2e: tests }), { project: "e2e" }), /e2e/);
});

test("rejects a library named with --project and leaves the file alone", async () => {
  const tree = workspace({ site: app(), lib: library() });
  const text = tree.readText("/angular.json");

  await assert.rejects(run(tree, { project: "lib" }), /no application "lib"/);

  assert.equal(tree.readText("/angular.json"), text);
});

test("accepts a named project that does not say its type", async () => {
  const { projectType, ...untyped } = app();

  const out = await run(workspace({ old: untyped }), { project: "old" });

  assert.deepEqual(build(out, "old").options.assets, [ENTRY]);
});

test("stops when there is no application", async () => {
  await assert.rejects(run(workspace({ lib: library() })), /no application/);
});

test("suggests --project when no project says it is an application", async () => {
  const { projectType, ...untyped } = app();

  await assert.rejects(run(workspace({ old: untyped })), /no application.*--project/);
});

test("stops when the chart package is missing", async () => {
  await assert.rejects(run(workspace({ site: app() }, { wasm: false })), /@oviyan\/chart/);
});

test("names the way out when the package is in a parent folder", async () => {
  // the Angular CLI refuses an asset outside the workspace, so there is no entry to write
  await assert.rejects(run(workspace({ site: app() }, { wasm: false })), /parent folder.*initInline/);
});
