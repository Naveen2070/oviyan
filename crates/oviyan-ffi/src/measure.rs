//! Text measuring for hosts: a cache in front of the host callback, with record and replay so a
//! browser layout can be reproduced in a Rust test.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use crate::host::{sane_width, Guard};
use oviyan_core::text::TextMeasurer;
use std::cell::RefCell;
use std::collections::HashMap;

/// Cached widths per measurer; inserting into a full cache clears it first.
pub(crate) const CACHE_CAP: usize = 4096;

/// (font size bits, string). One measurer serves one font.
type Key = (u32, String);

pub(crate) struct CachingMeasurer<F> {
    raw: RefCell<F>,
    guard: Guard,
    cache: RefCell<HashMap<Key, f32>>,
    record: RefCell<Option<String>>,
}

impl<F: FnMut(&str, f32) -> f32> CachingMeasurer<F> {
    pub fn new(raw: F) -> Self {
        CachingMeasurer {
            raw: RefCell::new(raw),
            guard: Guard::default(),
            cache: RefCell::default(),
            record: RefCell::default(),
        }
    }

    pub fn clear(&self) {
        self.cache.borrow_mut().clear();
    }

    pub fn start_recording(&self) {
        *self.record.borrow_mut() = Some(String::new());
    }

    /// Stops recording and returns the lines `size_bits<TAB>width_bits<TAB>escaped text`.
    pub fn take_recording(&self) -> String {
        self.record.borrow_mut().take().unwrap_or_default()
    }

    /// Asks the host; `None` for a re-entrant call, whose result must not be cached.
    fn ask(&self, text: &str, size: f32) -> Option<f32> {
        self.guard.call(None, || {
            let mut raw = self.raw.try_borrow_mut().ok()?;
            Some(sane_width((*raw)(text, size)))
        })
    }
}

impl<F: FnMut(&str, f32) -> f32> TextMeasurer for CachingMeasurer<F> {
    fn measure(&self, text: &str, size: f32) -> f32 {
        let key = (size.to_bits(), text.to_owned());
        // the cache borrow ends here, so a re-entrant call cannot find it held
        let hit = self.cache.borrow().get(&key).copied();
        let width = match hit {
            Some(w) => w,
            None => {
                let Some(w) = self.ask(text, size) else {
                    return 0.0;
                };
                let mut cache = self.cache.borrow_mut();
                if cache.len() >= CACHE_CAP {
                    cache.clear();
                }
                cache.insert(key, w);
                w
            }
        };
        if let Some(out) = self.record.borrow_mut().as_mut() {
            out.push_str(&format!(
                "{:08x}\t{:08x}\t{}\n",
                size.to_bits(),
                width.to_bits(),
                escape(text)
            ));
        }
        width
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                '\\' => '\\',
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                _ => return None,
            },
            c => c,
        });
    }
    Some(out)
}

/// Answers from a recording; a string that was never recorded measures 0. A native test tool.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct ReplayMeasurer(HashMap<Key, f32>);

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl ReplayMeasurer {
    /// Bad lines are skipped.
    pub fn parse(record: &str) -> Self {
        let entry = |line: &str| {
            let (size, rest) = line.split_once('\t')?;
            let (width, text) = rest.split_once('\t')?;
            let size = u32::from_str_radix(size, 16).ok()?;
            let width = f32::from_bits(u32::from_str_radix(width, 16).ok()?);
            Some(((size, unescape(text)?), sane_width(width)))
        };
        ReplayMeasurer(record.lines().filter_map(entry).collect())
    }
}

impl TextMeasurer for ReplayMeasurer {
    fn measure(&self, text: &str, size: f32) -> f32 {
        let key = (size.to_bits(), text.to_owned());
        self.0.get(&key).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A measurer whose raw width is 5 px per byte, counting raw calls.
    fn counting(calls: &Cell<usize>) -> CachingMeasurer<impl FnMut(&str, f32) -> f32 + '_> {
        CachingMeasurer::new(move |s: &str, _: f32| {
            calls.set(calls.get() + 1);
            5.0 * s.len() as f32
        })
    }

    #[test]
    fn same_key_measures_once() {
        let calls = Cell::new(0);
        let m = counting(&calls);
        assert_eq!(m.measure("a", 12.0), 5.0);
        assert_eq!(m.measure("a", 12.0), 5.0);
        assert_eq!(calls.get(), 1);
        m.measure("a", 13.0);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn full_cache_is_cleared() {
        let calls = Cell::new(0);
        let m = counting(&calls);
        for i in 0..=CACHE_CAP {
            m.measure(&i.to_string(), 12.0);
        }
        m.measure("0", 12.0);
        assert_eq!(calls.get(), CACHE_CAP + 2);
    }

    #[test]
    fn clear_forgets() {
        let calls = Cell::new(0);
        let m = counting(&calls);
        m.measure("a", 12.0);
        m.clear();
        m.measure("a", 12.0);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn bad_widths_become_zero() {
        for (raw, want) in [
            (f32::NAN, 0.0),
            (-1.0, 0.0),
            (f32::INFINITY, 0.0),
            (2e6, 1e6),
        ] {
            let m = CachingMeasurer::new(move |_: &str, _: f32| raw);
            assert_eq!(m.measure("x", 12.0), want, "{raw}");
        }
    }

    #[test]
    fn record_then_replay() {
        let calls = Cell::new(0);
        let m = counting(&calls);
        let texts = ["a\tb\\c\n", "é", "é"];
        m.start_recording();
        let widths: Vec<f32> = texts.iter().map(|t| m.measure(t, 12.0)).collect();
        let record = m.take_recording();
        assert_eq!(
            record.lines().count(),
            3,
            "one line per call, cached or not"
        );
        let replay = ReplayMeasurer::parse(&record);
        for (t, w) in texts.iter().zip(widths) {
            assert_eq!(replay.measure(t, 12.0), w, "{t:?}");
        }
        assert_eq!(replay.measure("unknown", 12.0), 0.0);
        assert_eq!(replay.measure("é", 13.0), 0.0);
        m.measure("after", 12.0);
        assert_eq!(m.take_recording(), "", "recording stopped");
    }

    #[test]
    fn bad_record_lines_are_skipped() {
        let replay = ReplayMeasurer::parse("junk\nzz\t00000000\ta\n41400000\t40a00000\tok\n");
        assert_eq!(replay.measure("ok", 12.0), 5.0);
        assert_eq!(replay.measure("a", 12.0), 0.0);
    }
}
