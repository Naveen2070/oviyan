//! What the last line build drew where, for the pointer layer: the plot rectangle and the x and y
//! domains the layout used. Native, so it is tested without a browser.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use oviyan_core::layout::bar::BarLayout;
use oviyan_core::layout::chart::MixedLayout;
use oviyan_core::layout::heatmap::HeatLayout;
use oviyan_core::layout::line::LineLayout;
use oviyan_core::layout::pie::PieLayout;

/// Zero everywhere, with no axes, for a failed build and a zero-size build.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// The plot rectangle in the plot canvas's own frame, in CSS pixels.
    pub plot_left: f32,
    pub plot_top: f32,
    pub plot_width: f32,
    pub plot_height: f32,
    pub x_min: f64,
    pub x_max: f64,
    /// One (min, max) per y axis, in the order of the options.
    pub y: Vec<(f64, f64)>,
}

impl View {
    pub fn of(layout: &LineLayout) -> View {
        // an empty layout (zero size, no room) has no axes, so the axis count is 0 and a reader must
        // not use its domains; its plot width still tells how much room the height left
        View {
            plot_left: layout.plot.x,
            plot_top: layout.plot.y,
            plot_width: layout.plot.w,
            plot_height: layout.plot.h,
            x_min: layout.x.d0,
            x_max: layout.x.d1,
            y: layout.axes.iter().map(|a| (a.y.d0, a.y.d1)).collect(),
        }
    }

    /// A bar chart has one y axis. A zero-size or no-room build leaves a zero-width plot, which
    /// has no axes, as for lines.
    pub fn of_bar(layout: &BarLayout) -> View {
        let drawn = layout.plot.w > 0.0 && layout.plot.h > 0.0;
        View {
            plot_left: layout.plot.x,
            plot_top: layout.plot.y,
            plot_width: layout.plot.w,
            plot_height: layout.plot.h,
            x_min: layout.x.d0,
            x_max: layout.x.d1,
            y: if drawn {
                vec![(layout.y.d0, layout.y.d1)]
            } else {
                Vec::new()
            },
        }
    }

    /// Every y axis of a mixed chart, as for lines; none when the layout is empty.
    pub fn of_mixed(layout: &MixedLayout) -> View {
        View {
            plot_left: layout.plot.x,
            plot_top: layout.plot.y,
            plot_width: layout.plot.w,
            plot_height: layout.plot.h,
            x_min: layout.x.d0,
            x_max: layout.x.d1,
            y: layout.axes.iter().map(|a| (a.y.d0, a.y.d1)).collect(),
        }
    }

    /// No axes at all; the plot is for hover.
    pub fn of_pie(layout: &PieLayout) -> View {
        View {
            plot_left: layout.plot.x,
            plot_top: layout.plot.y,
            plot_width: layout.plot.w,
            plot_height: layout.plot.h,
            x_min: 0.0,
            x_max: 1.0,
            y: Vec::new(),
        }
    }

    /// No y domain, so a host sees nothing to zoom; the plot and x domain are for hover.
    pub fn of_heatmap(layout: &HeatLayout) -> View {
        View {
            plot_left: layout.plot.x,
            plot_top: layout.plot.y,
            plot_width: layout.plot.w,
            plot_height: layout.plot.h,
            x_min: layout.x.d0,
            x_max: layout.x.d1,
            y: Vec::new(),
        }
    }

    pub fn y_axis_count(&self) -> u32 {
        u32::try_from(self.y.len()).unwrap_or(u32::MAX)
    }

    /// 0.0 at or beyond `y_axis_count`.
    pub fn y_min(&self, axis: u32) -> f64 {
        self.y.get(axis as usize).map_or(0.0, |y| y.0)
    }

    pub fn y_max(&self, axis: u32) -> f64 {
        self.y.get(axis as usize).map_or(0.0, |y| y.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oviyan_core::dl::Builder;
    use oviyan_core::layout::bar::{Bars, build_bar};
    use oviyan_core::layout::legend::build_chart;
    use oviyan_core::layout::line::LineScratch;
    use oviyan_core::layout::{ChartConfig, Series, SeriesKind, YAxis};
    use oviyan_core::text::FixedWidth;

    fn layout(cfg: &ChartConfig, axes: &[u8]) -> LineLayout {
        let (x, y) = ([0.0, 1.0, 2.0, 3.0], [1.0f32, 5.0, 2.0, 8.0]);
        let series: Vec<Series> = axes
            .iter()
            .map(|&axis| Series {
                x: oviyan_core::Xs::Slice(&x),
                y: &y,
                pyr: None,
                rgba: None,
                name: "",
                visible: true,
                kind: SeriesKind::Line,
                axis,
                candles: None,
                heat: None,
                pie: None,
            })
            .collect();
        let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
        build_chart(cfg, &series, &FixedWidth::default(), &mut s, &mut b, &mut l)
            .unwrap()
            .lines
    }

    #[test]
    fn reports_the_plot_and_the_domains_the_layout_used() {
        let cfg = ChartConfig::default();
        let l = layout(&cfg, &[0]);
        let v = View::of(&l);
        assert!(v.plot_width > 0.0 && v.plot_height > 0.0);
        assert!(v.plot_left > 0.0 && v.plot_left + v.plot_width <= cfg.width);
        assert!(v.plot_top >= 0.0 && v.plot_top + v.plot_height <= cfg.height);
        assert_eq!((v.x_min, v.x_max), (l.x.d0, l.x.d1));
        assert!(v.x_min <= 0.0 && v.x_max >= 3.0);
        assert_eq!(v.y_axis_count(), 1);
        assert!(v.y_min(0) < v.y_max(0));
    }

    #[test]
    fn follows_the_window_and_every_axis() {
        let cfg = ChartConfig {
            x_domain: Some((1.0, 2.0)),
            y_axes: vec![YAxis::default(), YAxis::default()],
            ..ChartConfig::default()
        };
        let v = View::of(&layout(&cfg, &[0, 1]));
        assert_eq!((v.x_min, v.x_max), (1.0, 2.0));
        assert_eq!(v.y_axis_count(), 2);
        assert_eq!(v.y_min(1), v.y.get(1).unwrap().0);
    }

    #[test]
    fn nothing_is_reported_without_axes_and_past_the_last_axis() {
        assert_eq!(View::default().y_axis_count(), 0);
        let cfg = ChartConfig {
            width: 0.0,
            ..ChartConfig::default()
        };
        let empty = View::of(&layout(&cfg, &[0]));
        assert_eq!((empty.y_axis_count(), empty.plot_width), (0, 0.0));
        let v = View::of(&layout(&ChartConfig::default(), &[0]));
        assert_eq!((v.y_min(5), v.y_max(5)), (0.0, 0.0));
        assert_eq!(
            (View::default().y_min(0), View::default().y_max(0)),
            (0.0, 0.0)
        );
    }

    fn bar_layout(cfg: &ChartConfig) -> BarLayout {
        let bars = Bars {
            labels: &[],
            x: &[0.0, 1.0, 4.0, 5.0, 9.0],
            values: &[3.0, 7.0, 5.0, 9.0, 1.0],
        };
        let mut b = Builder::new();
        build_bar(cfg, &bars, &FixedWidth::default(), &mut b).unwrap()
    }

    #[test]
    fn a_bar_view_reports_the_plot_the_window_and_one_axis() {
        let cfg = ChartConfig {
            x_domain: Some((3.5, 5.5)),
            ..ChartConfig::default()
        };
        let l = bar_layout(&cfg);
        let v = View::of_bar(&l);
        assert_eq!((v.x_min, v.x_max), (3.5, 5.5));
        assert!(v.plot_width > 0.0 && v.plot_height > 0.0 && v.plot_left > 0.0);
        assert_eq!(v.y_axis_count(), 1);
        assert_eq!((v.y_min(0), v.y_max(0)), (l.y.d0, l.y.d1));
        let whole = View::of_bar(&bar_layout(&ChartConfig::default()));
        assert_eq!((whole.x_min, whole.x_max), (-0.5, 9.5));
    }

    #[test]
    fn view_of_mixed_reports_plot_and_domains() {
        use oviyan_core::layout::chart::{Laid, build};
        let cfg = ChartConfig {
            x_domain: Some((0.5, 2.5)),
            y_axes: vec![YAxis::default(), YAxis::default()],
            ..ChartConfig::default()
        };
        let (x, y) = ([0.0, 1.0, 2.0, 3.0], [1.0f32, 5.0, 2.0, 8.0]);
        let mk = |kind, axis| Series {
            x: oviyan_core::Xs::Slice(&x),
            y: &y,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind,
            axis,
            candles: None,
            heat: None,
            pie: None,
        };
        let series = [mk(SeriesKind::Bar, 0), mk(SeriesKind::Line, 1)];
        let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        let Ok(Laid::Mixed(lay)) = build(&cfg, &series, &[], false, &m, &mut s, &mut b, &mut l)
        else {
            panic!("not mixed")
        };
        let v = View::of_mixed(&lay);
        assert_eq!(
            (v.plot_left, v.plot_top, v.plot_width, v.plot_height),
            (lay.plot.x, lay.plot.y, lay.plot.w, lay.plot.h)
        );
        assert_eq!((v.x_min, v.x_max), (0.5, 2.5));
        assert_eq!(v.y_axis_count(), 2);
        for i in 0..2 {
            let y = lay.axes[i as usize].y;
            assert_eq!((v.y_min(i), v.y_max(i)), (y.d0, y.d1));
        }
    }

    #[test]
    fn an_empty_bar_layout_has_no_axes() {
        let cfg = ChartConfig {
            width: 0.0,
            ..ChartConfig::default()
        };
        let v = View::of_bar(&bar_layout(&cfg));
        assert_eq!((v.y_axis_count(), v.plot_width), (0, 0.0));
    }
}
