import { isPlatformBrowser } from "@angular/common";
import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  effect,
  ElementRef,
  inject,
  input,
  NgZone,
  type OnDestroy,
  output,
  PLATFORM_ID,
} from "@angular/core";
import type { HoverEvent, Legend, LegendItem, Series, TooltipOptions, ViewportEvent, ViewportRange, XAxis, YAxis } from "@oviyan/chart";
import { mountChart, type ComponentOptions, type Mounted, type SvgOptions } from "@oviyan/chart/internal";
import { Subject, type Observable } from "rxjs";

export interface ChartError {
  code: number;
  message: string;
}

/**
 * An Oviyan chart. It fills its element: give it `[width]` and `[height]`, or size it with CSS.
 * With no height from either, it is drawn 300px tall and warns on the console.
 * Keep `series`, `xAxis` and `yAxis` stable (a signal or a field): a new object copies the data
 * again. `legend` is compared by its values; `hiddenSeries` and `defaultHiddenSeries` by their keys, in any order. `viewport` and `defaultViewport` are compared by value.
 * The window is read and set through `getViewport`, `setViewport`, `clearViewport`, `subscribe`,
 * the `viewportChange` output and the `viewport$` Observable.
 * `tooltip` turns on the hover tooltip (the `hover` output emits the event, or null on leave).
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
export class OviyanChartComponent implements OnDestroy {
  readonly series = input.required<Series[]>();
  readonly xAxis = input<XAxis>();
  /** 1 to 4 y axes, one left axis when unset. */
  readonly yAxis = input<YAxis[]>();
  /** Writes each y axis unit in its axis's first series colour. */
  readonly colorAxisUnits = input<boolean>();
  /** Shown for two or more series unless `false`. */
  readonly legend = input<boolean | Legend>();
  /** The series keys (`id`, or "#" and the index) the chart hides. While set, only the host changes it: a toggle shows only what this says. */
  readonly hiddenSeries = input<string[]>();
  /** Where the hidden set starts when `hiddenSeries` is not set; only the first value counts. */
  readonly defaultHiddenSeries = input<string[]>();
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
  /** A tooltip, crosshair and markers on hover; `false` or unset for none. An inline object is fine: only `mode` re-attaches. */
  readonly tooltip = input<false | TooltipOptions>();
  /** The hit under the pointer, or `null` when it leaves. */
  readonly hover = output<HoverEvent | null>();
  readonly chartError = output<ChartError>();
  /** The hidden set after a viewer's toggle or solo, never for a change the host made. */
  readonly hiddenSeriesChange = output<string[]>();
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

  // ngOnDestroy runs before the outputs close, so the last onHover(null) still reaches `hover`
  ngOnDestroy(): void {
    this.chart?.destroy();
  }

  /** The window the chart draws, with the `seq` of the last change. */
  getViewport(): { min: number; max: number; seq: number } {
    return this.chart?.getViewport() ?? { min: 0, max: 1, seq: 0 };
  }

  /** The legend items of the last drawn chart; empty before the first draw. */
  getLegendItems(): LegendItem[] {
    return this.chart?.getLegendItems() ?? [];
  }

  /** The drawn chart as SVG; null before the first draw. */
  toSvg(options?: SvgOptions): Promise<string | null> {
    return this.chart?.toSvg(options) ?? Promise.resolve(null);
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
      hiddenSeries: this.hiddenSeries(),
      defaultHiddenSeries: this.defaultHiddenSeries(),
      onHiddenSeriesChange: this.hiddenChanged,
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
      tooltip: this.tooltip(),
      onHover: this.hovered,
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

  private readonly hiddenChanged = (keys: string[]): void => {
    this.zone.run(() => this.hiddenSeriesChange.emit(keys));
  };

  private readonly hovered = (event: HoverEvent | null): void => {
    this.zone.run(() => this.hover.emit(event));
  };

  // it cannot tell whether anyone listens to chartError, so it always logs as well
  private readonly report = (code: number, message: string): void => {
    console.warn(`oviyan: ${message}`);
    this.zone.run(() => this.chartError.emit({ code, message }));
  };
}
