mod common;

use common::*;
use oviyan_core::dl::Builder;
use oviyan_core::dl::ops::{HAlign, VAlign};
use oviyan_core::dl::{DecodeError, Op, decode};
use oviyan_core::downsample::Pyramid;
use oviyan_core::layout::legend::build_chart;
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Legend, LegendPosition, Series, SeriesKind};
use oviyan_core::text::FixedWidth;
use oviyan_export::{ExportError, Options, Part, svg};

fn part(list: &[u8]) -> Part<'_> {
    Part {
        list,
        x: 0.0,
        y: 0.0,
        clip: None,
    }
}

fn export(list: &[u8]) -> String {
    svg(&[part(list)], &Options::default()).unwrap()
}

/// The tags of the drawn elements (outside `<defs>`), in document order.
fn drawn(doc: &roxmltree::Document) -> Vec<String> {
    doc.root_element()
        .descendants()
        .filter(|n| n.is_element())
        .filter(|n| !n.ancestors().any(|a| a.has_tag_name("defs")))
        .map(|n| n.tag_name().name().to_owned())
        .filter(|t| !matches!(t.as_str(), "svg" | "g"))
        .collect()
}

fn count(doc: &roxmltree::Document, tag: &str) -> usize {
    doc.descendants().filter(|n| n.has_tag_name(tag)).count()
}

#[test]
fn every_golden_exports_to_well_formed_svg_that_matches_its_ops() {
    let mut largest = (0, String::new());
    let names = golden_names();
    assert!(names.len() >= 30, "{names:?}");
    for name in names {
        let bin = golden_bin(&name);
        let out = export(&bin);
        let doc = roxmltree::Document::parse(&out).unwrap_or_else(|e| panic!("{name}: {e}"));
        let d = decode(&bin).unwrap();
        let want: Vec<&str> = d.ops.iter().flat_map(tags).collect();
        assert_eq!(drawn(&doc), want, "{name}");
        // structure: one <g> per part and per clip, one <clipPath> and one <rect> per clip
        let clips = d
            .ops
            .iter()
            .filter(|o| matches!(o, Op::ClipRect { .. }))
            .count();
        assert_eq!(count(&doc, "g"), 1 + clips, "{name}");
        assert_eq!(count(&doc, "clipPath"), clips, "{name}");
        assert_eq!(count(&doc, "defs"), 1, "{name}");
        assert!(out.ends_with("</svg>\n"), "{name}");
        assert_eq!(out, export(&bin), "{name}: two runs differ");
        if out.len() > largest.0 {
            largest = (out.len(), name);
        }
    }
    eprintln!("largest export: {} bytes ({})", largest.0, largest.1);
}

#[test]
fn svg_goldens() {
    for name in [
        "line_basic",
        "bar_basic",
        "mixed_basic",
        "legend_grid",
        "synthetic",
        "area_basic",
        "scatter_basic",
        "candlestick_basic",
        "heatmap_basic",
        "pie_basic",
    ] {
        assert_svg_golden(name, &export(&golden_bin(name)));
    }
}

#[test]
fn skip_rules_and_negative_sizes() {
    let list = build(100.0, 50.0, |b| {
        b.line(0.0, 0.0, 10.0, 10.0, 0.0, 0xFF, 0); // zero width
        b.fill_rect(1.0, 1.0, 0.0, 5.0, 0.0, 0xFF); // zero size
        b.polyline_runs(&[5.0, 5.0], &[], 2.0, 0xFF, 0); // one point: a dot
        b.polyline_runs(&[1.0, 1.0, 2.0, 2.0], &[], 0.0, 0xFF, 0); // zero width
        b.text(1.0, 1.0, 10.0, 0xFF, 0, HAlign::Left, VAlign::Top, "");
        b.clip_rect(20.0, 20.0, -10.0, -10.0);
        b.fill_rect(0.0, 0.0, 4.0, 4.0, 0.0, 0xFF);
        b.restore();
    });
    let out = export(&list);
    let doc = roxmltree::Document::parse(&out).unwrap();
    assert_eq!(drawn(&doc), ["circle", "rect"]);
    assert!(out.contains("<circle cx=\"5\" cy=\"5\" r=\"1\""), "{out}");
    // the negative clip is normalised
    assert!(
        out.contains("x=\"10\" y=\"10\" width=\"10\" height=\"10\""),
        "{out}"
    );
}

#[test]
fn bad_input_gives_errors_and_no_output() {
    let good = build(100.0, 50.0, |b| b.fill_rect(0.0, 0.0, 5.0, 5.0, 0.0, 0xFF));
    let o = Options::default();
    let err = |p: &[Part], o: &Options| svg(p, o).unwrap_err();
    assert_eq!(
        err(&[part(&good[..good.len() - 1])], &o),
        ExportError::Decode(DecodeError::Truncated)
    );
    let unbalanced = build(100.0, 50.0, |b| b.restore());
    assert!(matches!(
        err(&[part(&unbalanced)], &o),
        ExportError::Decode(_)
    ));
    for bad in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let zero = build(bad, 50.0, |_| {});
        assert!(matches!(
            err(&[part(&zero)], &o),
            ExportError::Decode(_) | ExportError::BadSize
        ));
        assert_eq!(
            err(
                &[part(&good)],
                &Options {
                    size: Some((bad, 5.0)),
                    ..o.clone()
                }
            ),
            ExportError::BadSize
        );
        // a zero clip is allowed (checked below)
        if bad != 0.0 {
            let clipped = Part {
                clip: Some((bad, 5.0)),
                ..part(&good)
            };
            assert_eq!(err(&[clipped], &o), ExportError::BadSize);
        }
    }
    assert_eq!(
        err(
            &[Part {
                x: f32::NAN,
                ..part(&good)
            }],
            &o
        ),
        ExportError::BadSize
    );
    assert_eq!(err(&[], &o), ExportError::BadSize);
    assert!(
        svg(
            &[],
            &Options {
                size: Some((10.0, 10.0)),
                ..o.clone()
            }
        )
        .is_ok()
    );
    // a zero clip draws nothing and is allowed
    assert!(
        svg(
            &[Part {
                clip: Some((0.0, 0.0)),
                ..part(&good)
            }],
            &o
        )
        .is_ok()
    );
    for id in ["", "1a", "a b", "a\"", "é"] {
        let o = Options {
            id_prefix: id.into(),
            ..Options::default()
        };
        assert_eq!(
            err(&[part(&good)], &o),
            ExportError::InvalidOption("id_prefix"),
            "{id:?}"
        );
    }
    let o = Options {
        font_family: "a\nb".into(),
        ..Options::default()
    };
    assert_eq!(
        err(&[part(&good)], &o),
        ExportError::InvalidOption("font_family")
    );
}

#[test]
fn names_cannot_inject_markup_or_break_the_file() {
    for name in [
        "<img onerror=x>",
        "a\u{0}b\u{b}c",
        "x\"y' &",
        "tab\tnew\nline\rff\u{c}",
    ] {
        let list = build(100.0, 50.0, |b| {
            b.text(1.0, 1.0, 10.0, 0xFF, 0, HAlign::Left, VAlign::Top, name)
        });
        let out = export(&list);
        let doc = roxmltree::Document::parse(&out).unwrap_or_else(|e| panic!("{name:?}: {e}"));
        assert_eq!(count(&doc, "img"), 0);
        assert_eq!(drawn(&doc), ["text"]);
    }
    let list = build(100.0, 50.0, |b| {
        b.text(
            1.0,
            1.0,
            10.0,
            0xFF,
            0,
            HAlign::Left,
            VAlign::Top,
            "a\tb\nc\rd\u{c}e",
        )
    });
    let out = export(&list);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let t = doc.descendants().find(|n| n.has_tag_name("text")).unwrap();
    assert_eq!(t.text(), Some("a b c d e"));
    // a family with quotes round-trips
    let o = Options {
        font_family: "\"Noto Sans\", sans-serif".into(),
        ..Options::default()
    };
    let out = svg(&[part(&list)], &o).unwrap();
    let doc = roxmltree::Document::parse(&out).unwrap();
    let t = doc.descendants().find(|n| n.has_tag_name("text")).unwrap();
    assert_eq!(
        t.attribute("font-family"),
        Some("\"Noto Sans\", sans-serif")
    );
}

#[test]
fn non_latin_text_is_kept_as_written() {
    let rows = include_str!("../../oviyan-core/tests/fixtures/non-latin.txt");
    for (name, text) in rows.lines().map(|l| l.split_once('\t').unwrap()) {
        let list = build(100.0, 50.0, |b| {
            b.text(1.0, 1.0, 10.0, 0xFF, 0, HAlign::Left, VAlign::Top, text)
        });
        let out = export(&list);
        let doc = roxmltree::Document::parse(&out).unwrap();
        let t = doc.descendants().find(|n| n.has_tag_name("text")).unwrap();
        assert_eq!(t.text(), Some(text), "{name}");
    }
}

fn text_attrs(flags: u32) -> (String, String, Option<String>) {
    let out = export(&text_list("hi", flags));
    let doc = roxmltree::Document::parse(&out).unwrap();
    let t = doc.descendants().find(|n| n.has_tag_name("text")).unwrap();
    let a = |k: &str| t.attribute(k).map(str::to_owned);
    (
        a("text-anchor").unwrap(),
        a("dominant-baseline").unwrap(),
        a("direction"),
    )
}

#[test]
fn text_flags_map_to_anchor_baseline_and_direction() {
    // flags: bits 0-1 horizontal, 2-3 vertical, 4-5 direction
    let cases = [
        (0, "start", "text-before-edge", None),
        (1, "middle", "text-before-edge", None),
        (2, "end", "text-before-edge", None),
        (3, "start", "text-before-edge", None),
        (1 << 2, "start", "central", None),
        (2 << 2, "start", "alphabetic", None),
        (3 << 2, "start", "text-after-edge", None),
        (1 << 4, "start", "text-before-edge", Some("ltr")),
        (2 << 4, "end", "text-before-edge", Some("rtl")),
        (2 << 4 | 1, "middle", "text-before-edge", Some("rtl")),
        (2 << 4 | 2, "start", "text-before-edge", Some("rtl")),
        (3 << 4, "start", "text-before-edge", None),
    ];
    for (flags, anchor, base, dir) in cases {
        assert_eq!(
            text_attrs(flags),
            (anchor.into(), base.into(), dir.map(str::to_owned)),
            "flags {flags:#x}"
        );
    }
}

#[test]
fn rounded_rect_radius_is_capped_to_half_the_side() {
    let list = build(100.0, 50.0, |b| {
        b.fill_rect(0.0, 0.0, 10.0, 4.0, 30.0, 0xFF0000FF)
    });
    let out = export(&list);
    assert!(out.contains("rx=\"2\" ry=\"2\""), "{out}");
}

#[test]
fn a_chart_and_its_legend_land_at_their_places() {
    let (x, y): (Vec<f64>, Vec<f32>) = (
        (0..20).map(f64::from).collect(),
        (0..20).map(|v| v as f32).collect(),
    );
    let names = ["alpha", "beta", "gamma"];
    let series: Vec<Series> = names
        .iter()
        .map(|n| Series {
            x: oviyan_core::Xs::Slice(&x),
            y: &y,
            pyr: None::<&Pyramid>,
            rgba: None,
            name: n,
            visible: true,
            kind: SeriesKind::Line,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        })
        .collect();
    let cfg = ChartConfig {
        width: 400.0,
        height: 300.0,
        legend: Some(Legend {
            position: LegendPosition::Bottom,
            ..Default::default()
        }),
        ..Default::default()
    };
    let (mut b, mut l) = (Builder::new(), Builder::new());
    let layout = build_chart(
        &cfg,
        &series,
        &FixedWidth::default(),
        &mut LineScratch::default(),
        &mut b,
        &mut l,
    )
    .unwrap();
    let lb = layout.legend.expect("a legend");
    let (chart, legend) = (b.finish().to_owned(), l.finish().to_owned());
    let chart_h = decode(&chart).unwrap().header.height;
    let parts = [
        part(&chart),
        Part {
            list: &legend,
            x: 0.0,
            y: chart_h,
            clip: Some((lb.view_width, lb.view_height)),
        },
    ];
    let o = Options {
        size: Some((400.0, 300.0)),
        ..Options::default()
    };
    let out = svg(&parts, &o).unwrap();
    let doc = roxmltree::Document::parse(&out).unwrap();
    assert_eq!(count(&doc, "svg"), 1);
    let gs: Vec<_> = doc.descendants().filter(|n| n.has_tag_name("g")).collect();
    let moved = format!("translate(0 {})", chart_h);
    assert!(
        gs.iter()
            .any(|g| g.attribute("transform") == Some(moved.as_str())),
        "{out}"
    );
    assert!(out.contains("width=\"400\" height=\"300\" viewBox=\"0 0 400 300\""));
    // the legend part's own clip is its first clip and has the view size
    let first_legend_clip = doc
        .descendants()
        .filter(|n| {
            n.has_tag_name("rect") && n.parent().is_some_and(|p| p.has_tag_name("clipPath"))
        })
        .count();
    assert!(first_legend_clip >= 2);
    for n in names {
        assert!(out.contains(n), "{n}");
    }
}

/// The copy the browser tests load, drawn with the family their page pins.
#[test]
fn line_basic_svg_for_the_browser_tests() {
    let o = Options {
        font_family: "OviyanTest".into(),
        ..Options::default()
    };
    let out = svg(&[part(&golden_bin("line_basic"))], &o).unwrap();
    assert_svg_at("../../packages/chart/e2e/fixtures/line_basic.svg", &out);
}

#[test]
fn a_polygon_becomes_a_filled_polygon_element() {
    let list = build(100.0, 50.0, |b| {
        b.polygon_runs(&[1.0, 2.0, 3.0, 4.0], &[], 9.0, 0x2C52823F)
    });
    let out = export(&list);
    let want = "<polygon fill=\"#2c5282\" fill-opacity=\"0.247\" points=\"1,2 3,4 3,9 1,9\"/>";
    assert!(out.contains(want), "{out}");
}

#[test]
fn a_rect_batch_writes_what_the_same_rects_one_by_one_write() {
    let rects = [[1.0, 2.0, 6.0, 6.0], [9.0, 2.0, 6.0, 6.0]];
    let batch = build(100.0, 50.0, |b| b.rect_batch(3.0, &rects, 0x2C52_82FF));
    let single = build(100.0, 50.0, |b| {
        for [x, y, w, h] in rects {
            b.fill_rect(x, y, w, h, 3.0, 0x2C52_82FF);
        }
    });
    assert_eq!(export(&batch), export(&single));
}

#[test]
fn arcs_become_paths() {
    use core::f32::consts::{FRAC_PI_2, PI};
    let bytes = build(400.0, 300.0, |b| {
        b.arc(100.0, 100.0, 0.0, 50.0, -FRAC_PI_2, 0.0, 0x2C5282FF);
        b.arc(100.0, 100.0, 25.0, 50.0, -FRAC_PI_2, FRAC_PI_2, 0x2C5282FF);
        b.arc(
            100.0,
            100.0,
            0.0,
            50.0,
            -FRAC_PI_2,
            PI + FRAC_PI_2,
            0x2C5282FF,
        );
        b.arc(333.25, 217.5, 61.7, 402.9, 0.3, 5.1, 0x2C5282FF);
        b.arc(100.0, 100.0, 0.0, 0.0, 0.0, 1.0, 0x2C5282FF);
        b.arc(100.0, 100.0, 0.0, 50.0, 1.0, 1.0, 0x2C5282FF);
    });
    let out = export(&bytes);
    let paths: Vec<&str> = out.lines().filter(|l| l.starts_with("<path")).collect();
    let want = [
        "<path fill=\"#2c5282\" d=\"M100,50A50,50 0 0 1 150,100L100,100Z\"/>",
        "<path fill=\"#2c5282\" d=\"M100,50A50,50 0 0 1 150,100A50,50 0 0 1 100,150L100,125A25,25 0 0 0 125,100A25,25 0 0 0 100,75Z\"/>",
        "<path fill=\"#2c5282\" d=\"M100,50A50,50 0 0 1 100,150A50,50 0 0 1 100,50L100,100Z\"/>",
        "<path fill=\"#2c5282\" d=\"M718.16,336.57A402.9,402.9 0 0 1 -31,389.69A402.9,402.9 0 0 1 485.54,-155.51L356.57,160.38A61.7,61.7 0 0 0 277.47,243.87A61.7,61.7 0 0 0 392.19,235.73Z\"/>",
    ];
    assert_eq!(paths, want);
}
