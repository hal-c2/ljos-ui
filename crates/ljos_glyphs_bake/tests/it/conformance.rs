//! The baked layout against the full engine's, glyph for glyph: the same
//! lines, broken at the same characters, each glyph's pen at the same
//! 1/64 pixel, and the same widths and heights, across sizes, weights,
//! slants, widths, wrap and elide modes.

use ljos_glyphs::{Align, Elide, Params, Wrap, lay_out};
use ljos_text::{ElideMode, LayoutParams, TextEngine, WrapMode};

use super::{key, open, shared, styles, text_style};

const TEXTS: &[&str] = &[
    "",
    "Hello, world",
    "The quick brown fox jumps over the lazy dog.",
    "AVATAR Toyota WAVE, Type LT. To, Yo! fly off",
    "well-known co-operative state-of-the-art -5 x-ray 3-4",
    "Line one\nLine two\n\nafter a blank",
    "ends in a break\n",
    "  spaced   out  words ",
    "Supercalifragilisticexpialidocious and short",
    "caf\u{e9} Stra\u{df}e 1\u{2013}2 non\u{a0}breaking",
    "a",
];

/// Widths in pixels the wrapping and eliding cases are given.
const WIDTHS: &[f64] = &[1.0, 23.0, 40.0, 73.5, 120.0, 200.0, 400.0];

#[derive(Debug, Clone, Copy)]
struct Case {
    width: Option<f64>,
    height: Option<f64>,
    wrap: (Wrap, WrapMode),
    elide: (Elide, ElideMode),
    max_lines: u32,
}

fn cases() -> Vec<Case> {
    let none = Case {
        width: None,
        height: None,
        wrap: (Wrap::None, WrapMode::NoWrap),
        elide: (Elide::None, ElideMode::None),
        max_lines: 0,
    };
    let mut cases = vec![none];
    let wraps = [
        (Wrap::Word, WrapMode::WordWrap),
        (Wrap::Anywhere, WrapMode::WrapAnywhere),
        (Wrap::WordOrAnywhere, WrapMode::Wrap),
    ];
    let elides = [
        (Elide::Right, ElideMode::Right),
        (Elide::Left, ElideMode::Left),
        (Elide::Middle, ElideMode::Middle),
    ];
    for &w in WIDTHS {
        cases.push(Case {
            width: Some(w),
            ..none
        });
        for wrap in wraps {
            cases.push(Case {
                width: Some(w),
                wrap,
                ..none
            });
        }
        for elide in elides {
            cases.push(Case {
                width: Some(w),
                elide,
                ..none
            });
        }
        // Wrapped, then the last line that fits elided.
        cases.push(Case {
            width: Some(w),
            wrap: wraps[2],
            elide: elides[0],
            max_lines: 2,
            ..none
        });
        cases.push(Case {
            width: Some(w),
            height: Some(30.0),
            wrap: wraps[0],
            elide: elides[0],
            ..none
        });
    }
    cases
}

fn px_64(v: f64) -> i32 {
    (v * 64.0).round() as i32
}

/// Everything the two layouts of one text in one style disagree on.
fn compare(
    engine: &mut TextEngine,
    face: &ljos_glyphs::Face<'_>,
    style: &ljos_text::TextStyle,
    text: &str,
    case: Case,
    out: &mut Vec<(String, String)>,
) {
    let full = engine.layout(
        text,
        style,
        &LayoutParams {
            width: case.width,
            height: case.height,
            wrap: case.wrap.1,
            elide: case.elide.1,
            max_lines: case.max_lines,
            ..LayoutParams::default()
        },
    );
    let baked = lay_out(
        face,
        text,
        &Params {
            width_64: case.width.map(px_64),
            height_64: case.height.map(px_64),
            wrap: case.wrap.0,
            elide: case.elide.0,
            max_lines: case.max_lines,
            align: Align::Left,
            ..Params::default()
        },
    );
    let at = format!(
        "{} px {}{} {:?} {case:?}",
        style.pixel_size,
        style.weight,
        if style.italic { " italic" } else { "" },
        text
    );
    let mut differ = |what: &str, full: String, baked: String| {
        if full != baked {
            out.push((
                kind_of(what),
                format!("{at}: {what}: engine {full}, baked {baked}"),
            ));
        }
    };
    for (what, f, b) in [
        ("advance", px_64(full.advance), baked.advance_64),
        (
            "natural width",
            px_64(full.natural_width),
            baked.natural_width_64,
        ),
        (
            "content width",
            px_64(full.content_width),
            baked.content_width_64,
        ),
        (
            "content height",
            px_64(full.content_height),
            baked.content_height_64,
        ),
        (
            "implicit height",
            px_64(full.implicit_height),
            baked.implicit_height_64,
        ),
    ] {
        differ(what, f.to_string(), b.to_string());
    }
    differ(
        "truncated",
        full.truncated.to_string(),
        baked.truncated.to_string(),
    );
    differ(
        "lines",
        full.lines.len().to_string(),
        baked.lines.len().to_string(),
    );
    for (i, (fl, bl)) in full.lines.iter().zip(&baked.lines).enumerate() {
        let pens: Vec<i32> = fl
            .runs
            .iter()
            .flat_map(|r| r.glyphs.glyphs.iter())
            .map(|g| px_64(f64::from(g.x)))
            .collect();
        let baked_pens: Vec<i32> = baked.glyphs[bl.glyphs.clone()]
            .iter()
            .map(|p| p.x_64)
            .collect();
        differ(
            &format!("line {i} pens"),
            format!("{pens:?}"),
            format!("{baked_pens:?}"),
        );
        differ(
            &format!("line {i} bytes"),
            format!("{:?}", fl.range),
            format!("{:?}", bl.bytes),
        );
        for (what, f, b) in [
            ("width", px_64(fl.width), bl.width_64),
            ("top", px_64(fl.top), bl.top_64),
            ("baseline", px_64(fl.baseline), bl.baseline_64),
        ] {
            differ(&format!("line {i} {what}"), f.to_string(), b.to_string());
        }
    }
}

#[test]
fn baked_layout_matches_the_full_engine_glyph_for_glyph() {
    let baked = shared();
    let bake = open(baked);
    let mut engine = TextEngine::new();
    let mut out = Vec::new();
    let mut compared = 0;
    let mut differing = 0;
    for style in styles() {
        let face = bake.find(&key(&style)).expect("each style is baked");
        let ts = text_style(&style);
        for text in TEXTS {
            for case in cases() {
                let before = out.len();
                compare(&mut engine, &face, &ts, text, case, &mut out);
                compared += 1;
                differing += usize::from(out.len() > before);
            }
        }
    }
    // Grouped by what differs, a few of each, so one run shows every kind
    // of disagreement rather than the first kind many times.
    let mut kinds: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    for (kind, message) in &out {
        kinds.entry(kind).or_default().push(message);
    }
    let report: Vec<String> = kinds
        .iter()
        .map(|(kind, messages)| {
            let shown: Vec<&str> = messages.iter().take(4).copied().collect();
            format!("{kind} ({}):\n  {}", messages.len(), shown.join("\n  "))
        })
        .collect();
    // Every difference, for a closer look than the report's few of each.
    if let Some(path) = std::env::var_os("LJOS_GLYPHS_DIFFERENCES") {
        let all: Vec<String> = out.iter().map(|(k, m)| format!("{k}: {m}")).collect();
        std::fs::write(path, all.join("\n")).expect("the differences are written");
    }
    assert!(
        out.is_empty(),
        "{differing} of {compared} layouts differ:\n{}",
        report.join("\n")
    );
}

/// What a difference is about, without the line it is on.
fn kind_of(what: &str) -> String {
    match what.strip_prefix("line ") {
        Some(rest) => rest
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start()
            .to_owned(),
        None => what.to_owned(),
    }
}

#[test]
fn each_face_has_the_full_engines_metrics() {
    let baked = shared();
    let bake = open(baked);
    let mut engine = TextEngine::new();
    for style in styles() {
        let face = bake.find(&key(&style)).expect("each style is baked");
        let m = engine.font_metrics(&text_style(&style));
        assert_eq!(face.ascent_64(), px_64(m.ascent), "{style}");
        assert_eq!(face.descent_64(), px_64(m.descent), "{style}");
        assert_eq!(
            face.line_height(),
            m.height.ceil() as i32,
            "{style}: the line height"
        );
    }
}

#[test]
fn a_character_the_bake_lacks_is_drawn_as_a_visible_replacement_and_counted() {
    let baked = shared();
    let bake = open(baked);
    let style = super::style(12, 400, false);
    let face = bake.find(&key(&style)).expect("the default style is baked");
    // Cyrillic and a CJK ideograph: the bundled font draws the first, but
    // the program never wrote it, so it is not baked; nothing draws the
    // second.
    let text = "ab\u{416}c\u{4e2d}";
    let layout = lay_out(&face, text, &Params::default());
    assert_eq!(layout.missing, 2);
    let glyphs: Vec<u32> = layout.glyphs.iter().map(|p| p.glyph).collect();
    assert_eq!(glyphs.len(), 5, "every character keeps its place");
    assert_eq!(glyphs[2], face.replacement());
    assert_eq!(glyphs[4], face.replacement());
    let replacement = face.glyph(face.replacement());
    assert!(
        replacement.width > 0 && replacement.height > 0 && replacement.advance_64 > 0,
        "the replacement has ink and takes room: {replacement:?}"
    );
    assert!(
        face.mask(face.replacement()).iter().any(|&b| b != 0),
        "the replacement draws ink"
    );
    assert_eq!(
        layout.masks().count(),
        5,
        "each letter and each replacement is drawn"
    );
}
