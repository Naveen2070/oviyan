use super::*;
use oviyan_core::dl::decode;
use proptest::prelude::*;
use std::ffi::c_void;

/// A tag 2 record: one line series, default colour, no name.
const LINE: [u8; 11] = [2, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0];

unsafe extern "C" fn count(user: *mut c_void, _: *const u8, len: usize, _: f32) -> f32 {
    unsafe { *user.cast::<u32>() += 1 };
    len as f32 * 6.0
}

fn line_chart() -> u64 {
    let h = oviyan_create();
    let (x, y) = ([0.0, 1.0, 2.0], [1.0f32, 3.0, 2.0]);
    unsafe {
        assert_eq!(oviyan_set_options(h, LINE.as_ptr(), LINE.len()), 0);
        assert_eq!(oviyan_add_series(h, x.as_ptr(), y.as_ptr(), 3), 0);
    }
    h
}

fn list(h: u64) -> (*const u8, usize) {
    let mut len = 0;
    let ptr = unsafe { oviyan_display_list(h, &mut len) };
    (ptr, len)
}

#[test]
fn builds_a_line_chart_that_decodes() {
    let h = line_chart();
    assert_eq!(oviyan_build(h, 400.0, 300.0, 2.0), 0);
    let (ptr, len) = list(h);
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    assert!(!decode(bytes).expect("decodes").ops.is_empty());
    oviyan_destroy(h);
}

#[test]
fn the_host_measurer_is_asked() {
    let h = line_chart();
    let mut calls = 0u32;
    unsafe { oviyan_set_measurer(h, Some(count), (&raw mut calls).cast()) };
    assert_eq!(oviyan_build(h, 400.0, 300.0, 1.0), 0);
    assert!(calls > 0);
    oviyan_destroy(h);
}

#[test]
fn a_destroyed_handle_is_refused() {
    let h = line_chart();
    oviyan_destroy(h);
    oviyan_destroy(h);
    assert_eq!(oviyan_build(h, 400.0, 300.0, 1.0), BAD_HANDLE);
    assert_eq!(list(h), (std::ptr::null(), 0));
}

#[test]
fn null_data_and_oversized_lengths_are_refused() {
    let h = oviyan_create();
    let (x, y) = ([0.0], [1.0f32]);
    unsafe {
        assert_eq!(
            oviyan_add_series(h, x.as_ptr(), std::ptr::null(), 1),
            BAD_ARGUMENT
        );
        assert_eq!(
            oviyan_add_series(h, x.as_ptr(), y.as_ptr(), usize::MAX),
            BAD_ARGUMENT
        );
        assert_eq!(oviyan_set_options(h, std::ptr::null(), 4), BAD_ARGUMENT);
    }
    oviyan_destroy(h);
}

#[test]
fn labels_reach_the_chart() {
    let h = oviyan_create();
    let (text, offsets) = (b"ab", [0u32, 1, 2]);
    unsafe {
        assert_eq!(
            oviyan_set_labels(h, text.as_ptr(), 2, offsets.as_ptr(), 3),
            0
        );
        let bad = [0xffu8];
        assert_eq!(
            oviyan_set_labels(h, bad.as_ptr(), 1, offsets.as_ptr(), 3),
            BAD_ARGUMENT
        );
    }
    oviyan_destroy(h);
}

fn record(tag: u16, value: &[u8]) -> Vec<u8> {
    let mut b = tag.to_le_bytes().to_vec();
    b.extend((value.len() as u32).to_le_bytes());
    b.extend_from_slice(value);
    b
}

/// Two lines named "s", with a legend at the bottom.
fn legend_options() -> Vec<u8> {
    let series = record(2, &[0, 0, 0, 0, 0, b's']);
    [series.clone(), series, record(6, &[0; 6])].concat()
}

fn time_options() -> Vec<u8> {
    [&LINE[..], &record(7, &[1])].concat()
}

/// A chart with one series of `kind` (the options' series byte), without data.
fn chart(kind: u8) -> u64 {
    let h = oviyan_create();
    // a candlestick's record also carries its down colour
    let value = [kind, 0, 0, 0, 0, 0, 0, 0, 0];
    let blob = record(2, &value[..if kind == 32 { 9 } else { 5 }]);
    assert_eq!(
        unsafe { oviyan_set_options(h, blob.as_ptr(), blob.len()) },
        0
    );
    h
}

fn add(h: u64, y: &[f32]) {
    let r = unsafe { oviyan_add_series(h, std::ptr::null(), y.as_ptr(), y.len()) };
    assert_eq!(r, 0);
}

fn name_slices(h: u64) {
    let offsets = [0u32, 1, 2];
    let r = unsafe { oviyan_set_labels(h, b"ab".as_ptr(), 2, offsets.as_ptr(), 3) };
    assert_eq!(r, 0);
}

fn build(h: u64) {
    assert_eq!(oviyan_build(h, 400.0, 300.0, 1.0), 0);
}

fn view(h: u64) -> OviyanView {
    let mut v = OviyanView::default();
    assert_eq!(unsafe { oviyan_view(h, &mut v) }, 0);
    v
}

fn hits(h: u64) -> Vec<f64> {
    let n = unsafe { oviyan_hits(h, std::ptr::null_mut(), 0) };
    let mut v = vec![0.0; n];
    unsafe { oviyan_hits(h, v.as_mut_ptr(), n) };
    v
}

#[test]
fn hover_answers_with_hits_and_an_overlay() {
    let h = line_chart();
    build(h);
    let v = view(h);
    oviyan_hit_test(h, v.plot_left + v.plot_width / 2.0, v.plot_top + 5.0, 0);
    assert_eq!(hits(h).len(), 10);
    assert_eq!(oviyan_nearest(h), 0);
    let mut len = 0;
    assert!(!unsafe { oviyan_overlay(h, &mut len) }.is_null());
    assert!(len > 0);
    oviyan_destroy(h);
}

#[test]
fn a_viewport_narrows_the_x_domain() {
    let h = line_chart();
    build(h);
    assert_eq!((view(h).x_min, view(h).x_max), (0.0, 2.0));
    assert_eq!(view(h).y_axis_count, 1);
    assert_eq!(oviyan_set_viewport(h, 0.5, 1.5), 0);
    build(h);
    assert_eq!((view(h).x_min, view(h).x_max), (0.5, 1.5));
    assert_eq!(oviyan_clear_viewport(h), 0);
    build(h);
    assert_eq!(view(h).x_max, 2.0);
    oviyan_destroy(h);
}

#[test]
fn evenly_spaced_series_and_clearing() {
    let h = chart(0);
    let y = [1.0f32, 2.0, 3.0];
    let r = unsafe { oviyan_add_series_regular(h, 10.0, 5.0, y.as_ptr(), 3) };
    assert_eq!(r, 0);
    build(h);
    assert_eq!((view(h).x_min, view(h).x_max), (10.0, 20.0));
    assert_eq!(oviyan_clear_series(h), 0);
    assert_ne!(oviyan_build(h, 400.0, 300.0, 1.0), 0);
    oviyan_destroy(h);
}

#[test]
fn candles_heatmaps_and_pies_build() {
    let candle = chart(32);
    // no categories here, so the candles need their x
    let (x, close) = ([0.0, 1.0], [2.0f32, 3.0]);
    let r = unsafe { oviyan_add_series(candle, x.as_ptr(), close.as_ptr(), 2) };
    assert_eq!(r, 0);
    let (o, hi, lo) = ([1.0f32, 2.0], [4.0f32, 5.0], [0.5f32, 1.0]);
    let r = unsafe { oviyan_set_candles(candle, o.as_ptr(), hi.as_ptr(), lo.as_ptr(), 2) };
    assert_eq!(r, 0);
    build(candle);

    let heat = chart(128);
    add(heat, &[1.0, 2.0, 3.0, 4.0]);
    assert_eq!(
        oviyan_set_heatmap(heat, 2, 0.0, 1.0, 0.0, 1.0, 0, f32::NAN, f32::NAN, 0.0),
        0
    );
    name_slices(heat);
    let offsets = [0u32, 1, 2];
    let r = unsafe { oviyan_set_row_labels(heat, b"cd".as_ptr(), 2, offsets.as_ptr(), 3) };
    assert_eq!(r, 0);
    build(heat);

    let pie = chart(130);
    add(pie, &[3.0, 1.0]);
    name_slices(pie);
    assert_eq!(oviyan_set_pie(pie, 0.5), 0);
    let offsets = [0u32, 1];
    let r = unsafe { oviyan_set_hidden_slices(pie, b"a".as_ptr(), 1, offsets.as_ptr(), 2) };
    assert_eq!(r, 0);
    build(pie);

    for h in [candle, heat, pie] {
        oviyan_destroy(h);
    }
}

#[test]
fn the_legend_can_be_read_and_a_series_hidden() {
    let h = oviyan_create();
    // two named lines and the legend switched on as the web layer sends it
    let blob = legend_options();
    assert_eq!(
        unsafe { oviyan_set_options(h, blob.as_ptr(), blob.len()) },
        0
    );
    for _ in 0..2 {
        add(h, &[1.0, 2.0]);
    }
    name_slices(h);
    build(h);
    let n = unsafe { oviyan_legend_meta(h, std::ptr::null_mut(), 0) };
    assert_eq!(n, 8);
    let mut len = 0;
    assert!(!unsafe { oviyan_legend_list(h, &mut len) }.is_null());
    assert_eq!(
        unsafe { oviyan_legend_box(h, std::ptr::null_mut(), 0) },
        6 + 2 * 4
    );
    let mut name = [0u8; 8];
    let n = unsafe { oviyan_legend_name(h, 0, name.as_mut_ptr(), name.len()) };
    assert_eq!(&name[..n], b"s");
    assert_eq!(unsafe { oviyan_legend_unit(h, 9, name.as_mut_ptr(), 8) }, 0);

    assert_eq!(oviyan_set_hidden(h, 1), 0);
    build(h);
    let mut meta = [0u32; 8];
    unsafe { oviyan_legend_meta(h, meta.as_mut_ptr(), 8) };
    assert_eq!((meta[2], meta[6]), (0, 1));
    oviyan_destroy(h);
}

unsafe extern "C" fn offset(user: *mut c_void, _: f64) -> f64 {
    unsafe { *user.cast::<u32>() += 1 };
    19_800_000.0
}

unsafe extern "C" fn tick(user: *mut c_void, _: f64, _: u8, out: *mut u8, cap: usize) -> usize {
    unsafe {
        *user.cast::<u32>() += 1;
        assert!(cap >= 1);
        out.write(b't');
    }
    1
}

#[test]
fn a_time_axis_asks_the_host_for_offsets_and_labels() {
    let h = oviyan_create();
    let blob = time_options();
    assert_eq!(
        unsafe { oviyan_set_options(h, blob.as_ptr(), blob.len()) },
        0
    );
    let (x, y) = ([0.0, 86_400_000.0], [1.0f32, 2.0]);
    assert_eq!(
        unsafe { oviyan_add_series(h, x.as_ptr(), y.as_ptr(), 2) },
        0
    );
    let (mut offsets, mut ticks) = (0u32, 0u32);
    unsafe {
        assert_eq!(
            oviyan_set_offset(h, Some(offset), (&raw mut offsets).cast()),
            0
        );
        assert_eq!(
            oviyan_set_format_tick(h, Some(tick), (&raw mut ticks).cast()),
            0
        );
    }
    build(h);
    assert!(offsets > 0 && ticks > 0);
    oviyan_destroy(h);
}

proptest! {
    /// Whatever a host sends, in whatever order, the library answers and does not panic.
    #[test]
    fn any_calls_answer(
        blob in proptest::collection::vec(any::<u8>(), 0..64),
        y in proptest::collection::vec(any::<f32>(), 0..16),
        x0 in any::<f64>(),
        x1 in any::<f64>(),
        offsets in proptest::collection::vec(any::<u32>(), 0..6),
        kind in any::<u8>(),
        size in any::<f32>(),
    ) {
        for blob in [&blob[..], &{ let mut b = LINE; b[6] = kind; b }] {
            let h = oviyan_create();
            let (p, n) = (y.as_ptr(), y.len());
            unsafe {
                oviyan_set_options(h, blob.as_ptr(), blob.len());
                oviyan_add_series_regular(h, x0, x1, p, n);
                oviyan_set_candles(h, p, p, p, n);
                oviyan_set_labels(h, b"abcdef".as_ptr(), 6, offsets.as_ptr(), offsets.len());
                oviyan_set_row_labels(h, b"ab".as_ptr(), 2, offsets.as_ptr(), offsets.len());
            }
            oviyan_set_heatmap(h, n as u32 / 2, x0, x1, x0, x1, 1, size, size, size);
            oviyan_set_pie(h, size);
            oviyan_set_viewport(h, x0, x1);
            oviyan_set_hidden(h, u32::from(kind));
            oviyan_build(h, size, size, size);
            oviyan_build(h, 400.0, 300.0, 1.0);
            oviyan_hit_test(h, size, size, kind);
            oviyan_hit_test(h, 200.0, 150.0, kind);
            hits(h);
            oviyan_destroy(h);
        }
    }
}

#[test]
fn more_points_than_a_chart_holds_are_refused_before_copying() {
    let h = oviyan_create();
    let y = vec![0.0f32; 7_000_000];
    let add = || unsafe { oviyan_add_series_regular(h, 0.0, 1.0, y.as_ptr(), y.len()) };
    assert_eq!((add(), add()), (0, 0));
    assert_eq!(add(), oviyan_core::ConfigError::TooManyItems.code());
    assert_eq!(oviyan_destroy(h), 0);
}

#[test]
fn destroy_says_when_it_removed_nothing() {
    let h = line_chart();
    let elsewhere = std::thread::spawn(move || oviyan_destroy(h))
        .join()
        .unwrap();
    assert_eq!(elsewhere, BAD_HANDLE);
    assert_eq!(oviyan_destroy(h), 0);
    assert_eq!(oviyan_destroy(h), BAD_HANDLE);
}

#[test]
fn misaligned_pointers_are_refused() {
    let h = line_chart();
    let words = [0u64; 4];
    let odd = words.as_ptr().cast::<u8>().wrapping_add(1);
    unsafe {
        let r = oviyan_add_series(h, odd.cast(), odd.cast(), 1);
        assert_eq!(r, BAD_ARGUMENT);
        assert_eq!(oviyan_view(h, odd.cast_mut().cast()), BAD_ARGUMENT);
    }
    oviyan_destroy(h);
}

#[test]
fn more_names_than_a_chart_draws_are_refused() {
    let h = oviyan_create();
    let offsets = [0u32; 514];
    let r = unsafe { oviyan_set_labels(h, std::ptr::null(), 0, offsets.as_ptr(), 514) };
    assert_eq!(r, BAD_ARGUMENT);
    oviyan_destroy(h);
}
