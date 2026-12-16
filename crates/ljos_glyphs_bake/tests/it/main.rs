//! The bake against the full text engine it stands in for.
//!
//! These are Rust tests, not scenarios: what they compare (each glyph's
//! pen position in 1/64 pixel, each line's break, each pixel of two
//! pictures) is below anything a feature step observes. `features/text/
//! baked-glyphs.feature` covers what a program's author sees: the command,
//! its report and its diagnostics.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use ljos_glyphs::{Bake, StyleKey};
use ljos_glyphs_bake::{Baked, Request, Style, bake};

mod conformance;
mod picture;
mod reach;

/// The characters most tests bake: printable ASCII, the ellipsis eliding
/// draws, and a few Latin letters past ASCII.
fn characters() -> BTreeSet<char> {
    (' '..='~')
        .chain(['\u{2026}', '\u{e9}', '\u{df}', '\u{a0}', '\u{2013}'])
        .collect()
}

fn style(px: u32, weight: u16, italic: bool) -> Style {
    Style {
        family: String::new(),
        size_64: px * 64,
        weight,
        italic,
    }
}

/// The styles the conformance and picture tests compare: small and large,
/// regular, bold, italic (which the engine slants itself, since the
/// bundled family has no italic face) and a bold italic.
fn styles() -> Vec<Style> {
    vec![
        style(11, 400, false),
        style(12, 400, false),
        style(14, 400, false),
        style(16, 400, true),
        style(20, 700, false),
        style(24, 400, false),
        style(18, 700, true),
    ]
}

/// One bake of [`characters`] in [`styles`], at four bits a pixel, shared
/// by every test that only reads it.
fn shared() -> &'static Baked {
    static BAKED: OnceLock<Baked> = OnceLock::new();
    BAKED.get_or_init(|| bake_with(ljos_glyphs::Coverage::A4))
}

fn bake_with(coverage: ljos_glyphs::Coverage) -> Baked {
    let request = Request {
        characters: characters(),
        styles: styles().into_iter().collect(),
        coverage,
        ..Request::default()
    };
    bake(&request).expect("the bundled fonts bake")
}

fn key(style: &Style) -> StyleKey<'_> {
    StyleKey {
        family: &style.family,
        weight: style.weight,
        italic: style.italic,
        size_64: style.size_64,
    }
}

fn open(baked: &Baked) -> Bake<'_> {
    Bake::open(&baked.bytes).expect("a bake opens")
}

fn text_style(style: &Style) -> ljos_text::TextStyle {
    ljos_text::TextStyle {
        family: style.family.as_str().into(),
        pixel_size: style.size_64 as f32 / 64.0,
        weight: f32::from(style.weight),
        italic: style.italic,
        ..ljos_text::TextStyle::default()
    }
}
