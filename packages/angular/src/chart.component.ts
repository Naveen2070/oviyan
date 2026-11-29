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
import type { Legend, Series, XAxis, YAxis } from "@oviyan/chart";
import { mountChart, type ComponentOptions, type Mounted } from "@oviyan/chart/internal";

export interface ChartError {
  code: number;
  message: string;
}

/**
 * An Oviyan chart. It fills its element: give it `[width]` and `[height]`, or size it with CSS.
 * With no height from either, it is drawn 300px tall and warns on the console.
 * Keep `series`, `xAxis` and `yAxis` stable (a signal or a field): a new object copies the data
 * again. `legend` is compared by its values.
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
  readonly chartError = output<ChartError>();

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
        this.chart = mountChart(this.element.nativeElement, this.options());
      });
    });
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
      onError: this.report,
    };
  }

  // it cannot tell whether anyone listens to chartError, so it always logs as well
  private readonly report = (code: number, message: string): void => {
    console.warn(`oviyan: ${message}`);
    this.zone.run(() => this.chartError.emit({ code, message }));
  };
}
