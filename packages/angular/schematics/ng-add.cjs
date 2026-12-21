// The Angular CLI does not copy the engine's .wasm file by itself, so a build succeeds and the
// chart stays blank. This adds the files to the application's assets.
const path = require("node:path");

const INPUT = "node_modules/@oviyan/chart/dist/wasm";
const FILE = "oviyan_ffi_bg.wasm";
// both builds of the engine: the scalar file and the SIMD one the loader tries first
const ENTRY = { glob: "oviyan_ffi_bg*.wasm", input: INPUT, output: "wasm" };

/** The application to edit: the named one, or the only one. */
function pick(projects, name) {
  const isApp = (project) => project.extensions.projectType === "application" && project.targets.has("build");
  if (name !== undefined) {
    const project = projects.get(name);
    // a library's builder rejects an assets list; a project that does not state its type is accepted
    if (!project?.targets.has("build") || project.extensions.projectType === "library") {
      throw new Error(`oviyan: angular.json has no application "${name}" with a build target`);
    }
    return project;
  }
  const apps = [...projects].filter(([, project]) => isApp(project));
  if (apps.length === 0) {
    throw new Error(
      "oviyan: angular.json has no application with a build target; if yours does not state its projectType, name it with --project",
    );
  }
  if (apps.length > 1) {
    const names = apps.map(([app]) => app).join(", ");
    throw new Error(`oviyan: there are several applications (${names}); choose one with --project`);
  }
  return apps[0][1];
}

/** One spelling for a folder: forward slashes, no `./`, no doubled or trailing slash. */
const folder = (input) => path.posix.normalize(input.replaceAll("\\", "/")).replace(/\/$/, "");

/** Adds the entry unless an asset already comes from the engine's folder, whatever its output. */
function add(options) {
  const assets = options.assets ?? [];
  const present = assets.some((asset) => typeof asset?.input === "string" && folder(asset.input) === INPUT);
  if (!present) options.assets = [...assets, { ...ENTRY }];
}

exports.ngAdd =
  ({ project } = {}) =>
  (tree) => {
    if (!tree.exists(`/${INPUT}/${FILE}`)) {
      throw new Error(
        "oviyan: @oviyan/chart is not in node_modules next to angular.json; install it and run this again. If your packages are in a parent folder, the Angular CLI cannot copy the file from there: call initInline() from @oviyan/chart/inline before the app starts instead",
      );
    }
    // installed with the Angular CLI, so this package needs no dependency of its own
    const { updateWorkspace } = require("@schematics/angular/utility");
    return updateWorkspace((workspace) => {
      const build = pick(workspace.projects, project).targets.get("build");
      add((build.options ??= {}));
      // a configuration's own list replaces the shared one
      for (const configuration of Object.values(build.configurations ?? {})) {
        if (configuration?.assets) add(configuration);
      }
    });
  };
