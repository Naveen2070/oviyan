// Angular harness: the built library, linked at run time by the JIT compiler, with zone change
// detection so the zone rules can be checked. `?server` runs as the server platform.
import "zone.js";
import "@angular/compiler";
import {
  Component,
  createComponent,
  NgZone,
  PLATFORM_ID,
  provideZoneChangeDetection,
  type ComponentRef,
} from "@angular/core";
import { createApplication } from "@angular/platform-browser";
import { OviyanChartComponent } from "@oviyan/angular";
import { frames, install, onHidden, onHover, tooltipOf, type OnError, type View } from "./adapter.ts";

declare const Zone: { current: { name: string } };

/** The zone each redraw ran in, and whether each error arrived inside Angular's zone. */
const drawZones: string[] = [];
const errorsInZone: boolean[] = [];
Object.assign(window, { drawZones, errorsInZone });

const server = new URLSearchParams(location.search).has("server");
// ready before the contract is installed, so render() mounts at once, as it does for React
const app = await createApplication({
  providers: [provideZoneChangeDetection(), ...(server ? [{ provide: PLATFORM_ID, useValue: "server" }] : [])],
});
const host = document.getElementById("host")!;
let chart: ComponentRef<OviyanChartComponent> | null = null;
let current: OnError = () => {};
let recording = false;
let watched: View | undefined;
const many: ComponentRef<OviyanChartComponent>[] = [];
const inputs = ["series", "xAxis", "yAxis", "colorAxisUnits", "legend", "hiddenSeries", "defaultHiddenSeries", "width", "height", "maxPoints", "viewport", "defaultViewport", "group", "interactive", "drag", "slider", "tooltip"] as const;

/** An ordinary parent whose template binds the chart's error, starting with invalid options. */
class Parent {
  series: never[] = [];
  lastError = "";
}
Component({
  selector: "x-parent",
  imports: [OviyanChartComponent],
  template: `<oviyan-chart [series]="series" (chartError)="lastError = $event.message" />
    <p>{{ lastError }}</p>`,
})(Parent);

Object.assign(window, {
  async mountParent() {
    const element = host.appendChild(document.createElement("x-parent"));
    const parent = createComponent(Parent, { environmentInjector: app.injector, hostElement: element });
    app.injector.get(NgZone).run(() => {
      app.attachView(parent.hostView);
      app.tick();
    });
    await frames();
  },
});

install({
  async render(props, onError) {
    current = onError;
    if (!chart) {
      const element = host.appendChild(document.createElement("oviyan-chart"));
      chart = createComponent(OviyanChartComponent, { environmentInjector: app.injector, hostElement: element });
      chart.instance.viewport$.subscribe(({ min, max, seq }) => (watched = { min, max, seq }));
      chart.instance.hover.subscribe(onHover);
      chart.instance.hiddenSeriesChange.subscribe(onHidden);
      chart.instance.chartError.subscribe(({ code, message }) => {
        errorsInZone.push(NgZone.isInAngularZone());
        current(code, message);
      });
    }
    for (const name of inputs) chart.setInput(name, name === "tooltip" ? tooltipOf(props.tooltip) : props[name]);
    if (!recording) {
      recording = true;
      // on top of the adapter's counter, which install() has put in place by now
      const clearRect = CanvasRenderingContext2D.prototype.clearRect;
      CanvasRenderingContext2D.prototype.clearRect = function (...args) {
        drawZones.push(Zone.current.name);
        clearRect.apply(this, args);
      };
    }
    const ref = chart;
    app.injector.get(NgZone).run(() => {
      if (!ref.hostView.destroyed) app.attachView(ref.hostView);
      app.tick();
    });
    await frames();
  },
  async renderMany(list, onError) {
    current = onError;
    list.forEach((props, i) => {
      if (!many[i]) {
        const element = document.body.appendChild(document.createElement("oviyan-chart"));
        element.style.cssText = "display: block; width: 160px; height: 90px";
        many[i] = createComponent(OviyanChartComponent, { environmentInjector: app.injector, hostElement: element });
        many[i].instance.chartError.subscribe(({ code, message }) => current(code, message));
        many[i].instance.hiddenSeriesChange.subscribe(onHidden);
      }
      for (const name of inputs) many[i].setInput(name, name === "tooltip" ? tooltipOf(props.tooltip) : props[name]);
    });
    app.injector.get(NgZone).run(() => {
      for (const ref of many) if (!ref.hostView.destroyed) app.attachView(ref.hostView);
      app.tick();
    });
    await frames();
  },
  handles: () => many.map((ref) => ref.instance),
  handle: () => chart!.instance,
  watched: () => watched,
  async unmount() {
    for (const ref of many.splice(0)) {
      ref.location.nativeElement.remove();
      ref.destroy();
    }
    chart?.destroy();
    chart = null;
    watched = undefined;
    host.replaceChildren();
    await frames();
  },
});
