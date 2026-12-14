import { useEffect, useState, type ComponentType } from "react";
import { ExplorerView } from "./ExplorerView";
import { PlantView } from "./PlantView";
import { ReportView } from "./ReportView";

const TABS: { id: string; label: string; View: ComponentType }[] = [
  { id: "plant", label: "Plant monitor", View: PlantView },
  { id: "report", label: "Energy report", View: ReportView },
  { id: "explorer", label: "High-rate explorer", View: ExplorerView },
];

/** The tab named by the URL hash (`#report`), or the first one. */
function tabFromHash(): string {
  const id = location.hash.slice(1);
  return TABS.some((tab) => tab.id === id) ? id : TABS[0].id;
}

export function App() {
  const [active, setActive] = useState(tabFromHash);
  // Views are mounted the first time they are shown and then kept: a hidden chart keeps its data and
  // window, and redraws at the right size when its box is shown again (the chart follows size changes).
  const [opened, setOpened] = useState(() => new Set([active]));

  useEffect(() => {
    // the hash holds the tab, so a view can be linked and the back button works
    const onHash = () => setActive(tabFromHash());
    addEventListener("hashchange", onHash);
    return () => removeEventListener("hashchange", onHash);
  }, []);

  useEffect(() => {
    setOpened((set) => (set.has(active) ? set : new Set(set).add(active)));
    // on a narrow screen the tab strip scrolls sideways: keep the active tab in sight (also after Back)
    document.getElementById(`tab-${active}`)?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active]);

  return (
    <div className="app">
      <header className="app-header">
        <span className="brand">Oviyan</span>
        <span className="app-title">Solar plant operations dashboard</span>
        <span className="badge">Sample data</span>
      </header>
      <nav className="tabs" role="tablist" aria-label="Views">
        {TABS.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            role="tab"
            id={`tab-${id}`}
            aria-selected={active === id}
            aria-controls={`panel-${id}`}
            className={active === id ? "tab is-active" : "tab"}
            onClick={() => (location.hash = id)}
          >
            {label}
          </button>
        ))}
      </nav>
      {TABS.map(({ id, View }) => (
        <main
          key={id}
          className="view"
          role="tabpanel"
          id={`panel-${id}`}
          aria-labelledby={`tab-${id}`}
          hidden={active !== id}
        >
          {(opened.has(id) || active === id) && <View />}
        </main>
      ))}
      <footer className="app-footer">
        All values are generated sample data (showcase/shared/data.js). Charts are drawn by Oviyan: a Rust core compiled
        to WebAssembly, replayed on Canvas 2D.
      </footer>
    </div>
  );
}
