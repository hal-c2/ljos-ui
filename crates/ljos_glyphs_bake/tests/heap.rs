//! How much heap laying text out from a bake takes at its highest: what a
//! device with a small heap has to leave free for it. A test binary of its
//! own, since it counts every allocation through its global allocator.

use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use ljos_glyphs::{Bake, Elide, Params, StyleKey, Wrap, lay_out};
use ljos_glyphs_bake::{Request, Style, bake};

struct Counting;

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed to `System` unchanged; only counters are
// added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        // SAFETY: as the caller promised.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: as the caller promised.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            let now = NOW.fetch_add(new_size - layout.size(), Ordering::Relaxed) + new_size
                - layout.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        } else {
            NOW.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
        }
        // SAFETY: as the caller promised.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// The most heap `f` holds at once, past what was held before it.
fn high_water<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let base = NOW.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let out = f();
    (out, PEAK.load(Ordering::Relaxed) - base)
}

#[test]
fn laying_out_takes_a_small_bounded_heap() {
    let characters: BTreeSet<char> = (' '..='~').chain(['\u{2026}']).collect();
    let style = Style {
        family: String::new(),
        size_64: 16 * 64,
        weight: 400,
        italic: false,
    };
    let request = Request {
        characters,
        styles: BTreeSet::from([style.clone()]),
        ..Request::default()
    };
    let baked = bake(&request).unwrap();
    let bake = Bake::open(&baked.bytes).unwrap();
    let face = bake
        .find(&StyleKey {
            family: "",
            weight: 400,
            italic: false,
            size_64: 16 * 64,
        })
        .unwrap();

    // A label, a notification wrapped into a card, and a long title
    // elided into one line.
    let label = "12:45";
    let note = "Meeting with the design team moved to 3 pm in room B-204; bring the printed drafts and the new colour samples.";
    let cases = [
        (label, Params::default()),
        (
            note,
            Params {
                width_64: Some(200 * 64),
                wrap: Wrap::WordOrAnywhere,
                max_lines: 4,
                elide: Elide::Right,
                ..Params::default()
            },
        ),
        (
            note,
            Params {
                width_64: Some(180 * 64),
                elide: Elide::Middle,
                ..Params::default()
            },
        ),
    ];
    let mut worst = 0;
    for (text, params) in cases {
        let (layout, peak) = high_water(|| lay_out(&face, text, &params));
        let held = std::mem::size_of_val(layout.glyphs.as_slice())
            + std::mem::size_of_val(layout.lines.as_slice());
        eprintln!(
            "{} chars, {} lines: peak {peak} B, the layout keeps {held} B",
            text.chars().count(),
            layout.lines.len()
        );
        worst = worst.max(peak);
        // The work is linear in the text: a few words of scratch a
        // character, and nothing kept besides the glyphs and lines.
        assert!(
            peak <= 64 * text.len() + 1024,
            "{peak} B for {} bytes of text",
            text.len()
        );
    }
    eprintln!("heap high-water while laying out: {worst} B");
}
