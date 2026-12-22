// The page shell: three tabs, the choice kept in the URL hash. Each view is set up the first time it
// is shown and then kept; a hidden chart has no size, and redraws by itself when shown again.
import "@oviyan-showcase/shared/theme.css";
import { initPlant } from "./plant.js";
import { initReport } from "./report.js";

const views = {
  plant: initPlant,
  report: initReport,
  // three million points: the module, its data and its charts load only when the tab is opened
  explorer: (root) => import("./explorer.js").then((m) => m.initExplorer(root)),
};
const destroyers = {}; // view name -> its destroy function (or a promise of it)

function show(name) {
  if (!Object.hasOwn(views, name)) name = "plant";
  for (const key of Object.keys(views)) {
    const active = key === name;
    const tab = document.getElementById(`tab-${key}`);
    tab.classList.toggle("is-active", active);
    tab.setAttribute("aria-selected", String(active));
    document.getElementById(`view-${key}`).hidden = !active;
  }
  destroyers[name] ??= views[name](document.getElementById(`view-${name}`));
}

for (const key of Object.keys(views)) {
  document.getElementById(`tab-${key}`).addEventListener("click", () => (location.hash = key));
}
addEventListener("hashchange", () => show(location.hash.slice(1)));
show(location.hash.slice(1));

// The charts live as long as the page; free them when it is unloaded for good (not for the back-forward cache).
addEventListener("pagehide", (e) => {
  if (!e.persisted) for (const destroy of Object.values(destroyers)) Promise.resolve(destroy).then((fn) => fn());
});
