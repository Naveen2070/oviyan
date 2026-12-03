import { isPlatformBrowser } from "@angular/common";
import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  effect,
  ElementRef,
  inject,
  input,
  NgZone,
  output,
  PLATFORM_ID,
} from "@angular/core";
import type { Legend, Series, ViewportEvent, ViewportRange, XAxis, YAxis } from "@oviyan/chart";
import { mountChart, type ComponentOptions, type Mounted } from "@oviyan/chart/internal";
import { Subject, type Observable } from "rxjs";

export interface ChartError {
  code: number;
  message: string;
}

/**
 * An Oviyan chart. It fills its element: give it `[width]` and `[height]`, or size it with CSS.
 * With no height from either, it is drawn 300px tall and warns on the console.
 * Keep `series`, `xAxis` and `yAxis` stable (a signal or a field): a new object copies the data
 * again. `legend` is compared by its values. `viewport` and `defaultViewport` are compared by value.
 * The window is read and set through `getViewport`, `setViewport`, `clearViewport`, `subscribe`,
 * the `viewportChange` output and the `viewport$` Observable.
 */
@Component({
  selector: "oviyan-chart",
  template: "",
  changeDetection: ChangeDetectionStrategy.OnPush,
  styles: ":host { display: block }",
  host: {
    "[style.width.px]": "width() ?? null",
    "[style.height.px]": "height() ?? null",
  },
})
export class OviyanChartComponent {
  readonly series = input.required<Series[]>();
  readonly xAxis = input<XAxis>();
  /** Line charts only: 1 to 4 y axes, one left axis when unset. */
  readonly yAxis = input<YAxis[]>();
  /** Writes each y axis unit in its axis's first series colour. */
  readonly colorAxisUnits = input<boolean>();
  /** Line charts only: shown for two or more series unless `false`. */
  readonly legend = input<boolean | Legend>();
  readonly width = input<number>();
  readonly height = input<number>();
  readonly fontFamily = input<string>();
  /** Points allowed over all series: 10,000,000 unless set, at most 20,000,000. */
  readonly maxPoints = input<number>();
  /** The visible x window the chart should draw, in x units; the chart derives what it draws from it. */
  readonly viewport = input<ViewportRange>();
  /** Where a reset goes. */
  readonly defaultViewport = input<ViewportRange>();
  /** Charts with the same id share one x window. */
  readonly group = input<string>();
  /** Turn on wheel, drag, pinch and key input. */
  readonly interactive = input<boolean>();
  /** What a plain mouse drag does: pan (default) or draw a zoom box. */
  readonly drag = input<"pan" | "zoom">();
  /** A slider strip under the chart. */
  readonly slider = input<boolean>();
  readonly chartError = output<ChartError>();
  /** The window the chart draws, after it changed. */
  readonly viewportChange = output<ViewportEvent>();
  private readonly events = new Subject<ViewportEvent>();
  /** The same events as `viewportChange`: hot, with no replay. */
  readonly viewport$: Observable<ViewportEvent> = this.events.asObservable();
  /** A call made before the chart is mounted, applied when it is. */
  private pending: ViewportRange | null | undefined;

  private chart: Mounted | undefined;
  private readonly element = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly zone = inject(NgZone);

  constructor() {
    // reading every input here makes the effect run again when any of them changes
    effect(() => {
      const options = this.options();
      this.zone.runOutsideAngular(() => this.chart?.set(options));
    });
    inject(DestroyRef).onDestroy(() => this.chart?.destroy());
    if (!isPlatformBrowser(inject(PLATFORM_ID))) return; // a server renders only the sized element
    // after change detection, so an error raised while mounting cannot change a checked template
    afterNextRender(() => {
      // frames, resize observers and listeners must not trigger change detection
      this.zone.runOutsideAngular(() => {
        const chart = mountChart(this.element.nativeElement, this.options());
        this.chart = chart;
        if (this.pending) chart.setViewport(this.pending);
        else if (this.pending === null) chart.clearViewport();
        this.pending = undefined;
      });
    });
  }

  /** The window the chart draws, with the `seq` of the last change. */
  getViewport(): { min: number; max: number; seq: number } {
    return this.chart?.getViewport() ?? { min: 0, max: 1, seq: 0 };
  }

  setViewport(viewport: ViewportRange): void {
    if (this.chart) this.chart.setViewport(viewport);
    else this.pending = viewport;
  }

  clearViewport(): void {
    if (this.chart) this.chart.clearViewport();
    else this.pending = null;
  }

  /** Returns the unsubscribe function. */
  subscribe(fn: (event: ViewportEvent) => void): () => void {
    const subscription = this.events.subscribe(fn);
    return () => subscription.unsubscribe();
  }

  private options(): ComponentOptions {
    return {
      series: this.series(),
      xAxis: this.xAxis(),
      yAxis: this.yAxis(),
      colorAxisUnits: this.colorAxisUnits(),
      legend: this.legend(),
      width: this.width(),
      height: this.height(),
      fontFamily: this.fontFamily(),
      maxPoints: this.maxPoints(),
      viewport: this.viewport(),
      defaultViewport: this.defaultViewport(),
      group: this.group(),
      interactive: this.interactive(),
      drag: this.drag(),
      slider: this.slider(),
      onViewportChange: this.announce,
      onError: this.report,
    };
  }

  private readonly announce = (event: ViewportEvent): void => {
    this.zone.run(() => {
      this.viewportChange.emit(event);
      this.events.next(event);
    });
  };

  // it cannot tell whether anyone listens to chartError, so it always logs as well
  private readonly report = (code: number, message: string): void => {
    console.warn(`oviyan: ${message}`);
    this.zone.run(() => this.chartError.emit({ code, message }));
  };
}
