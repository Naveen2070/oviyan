import { Component, DestroyRef, inject, signal } from "@angular/core";
import { ExplorerViewComponent } from "./explorer-view.component";
import { PlantViewComponent } from "./plant-view.component";
import { ReportViewComponent } from "./report-view.component";

type TabId = "plant" | "report" | "explorer";

const TABS: readonly { id: TabId; label: string }[] = [
  { id: "plant", label: "Plant monitor" },
  { id: "report", label: "Energy report" },
  { id: "explorer", label: "High-rate explorer" },
];

/** The tab named by the URL hash, or the first one. */
function tabFromHash(): TabId {
  const id = location.hash.slice(1);
  return TABS.find((tab) => tab.id === id)?.id ?? "plant";
}

@Component({
  selector: "app-root",
  imports: [PlantViewComponent, ReportViewComponent, ExplorerViewComponent],
  template: `
    <div class="app">
      <header class="app-header">
        <span class="brand">Oviyan</span>
        <span class="app-title">Solar plant operations dashboard</span>
        <span class="badge">Sample data</span>
      </header>

      <nav class="tabs" role="tablist" aria-label="Views">
        @for (tab of tabs; track tab.id) {
          <button
            type="button"
            class="tab"
            role="tab"
            [id]="'tab-' + tab.id"
            [attr.aria-controls]="'panel-' + tab.id"
            [attr.aria-selected]="active() === tab.id"
            [class.is-active]="active() === tab.id"
            (click)="select(tab.id)"
          >
            {{ tab.label }}
          </button>
        }
      </nav>

      <!-- A view is created the first time it is shown, then kept and hidden while another tab is active. -->
      <main class="view">
        @if (opened().has("plant")) {
          <app-plant-view role="tabpanel" id="panel-plant" aria-labelledby="tab-plant" [hidden]="active() !== 'plant'" />
        }
        @if (opened().has("report")) {
          <app-report-view role="tabpanel" id="panel-report" aria-labelledby="tab-report" [hidden]="active() !== 'report'" />
        }
        @if (opened().has("explorer")) {
          <app-explorer-view
            role="tabpanel"
            id="panel-explorer"
            aria-labelledby="tab-explorer"
            [hidden]="active() !== 'explorer'"
          />
        }
      </main>

      <footer class="app-footer">
        All values are generated sample data (showcase/shared/data.js). Charts are drawn by Oviyan: a Rust core compiled
        to WebAssembly, replayed on Canvas 2D.
      </footer>
    </div>
  `,
})
export class AppComponent {
  protected readonly tabs = TABS;
  protected readonly active = signal(tabFromHash());
  /** The views shown at least once; they stay in the page. */
  protected readonly opened = signal(new Set<TabId>([this.active()]));

  constructor() {
    // The hash holds the tab, so a view can be linked and the back button moves between tabs.
    const follow = () => {
      const tab = tabFromHash();
      this.active.set(tab);
      this.opened.update((set) => (set.has(tab) ? set : new Set(set).add(tab)));
      // on a narrow screen the tab strip scrolls; keep the active tab in sight
      document.getElementById(`tab-${tab}`)?.scrollIntoView({ block: "nearest", inline: "nearest" });
    };
    addEventListener("hashchange", follow);
    inject(DestroyRef).onDestroy(() => removeEventListener("hashchange", follow));
  }

  protected select(id: TabId): void {
    location.hash = id;
  }
}
