//! A font without letters: what it measures, and how tall lines are whose
//! characters are set in another font. The numbers are Qt 6.11's (qml6,
//! offscreen).

use ljos_text::{
    BoxAlign, EditParams, ElideMode, InlineObject, LayoutParams, Ranged, StyleSpan, TextEngine,
    TextStyle, WrapMode,
};

/// The symbol these fonts have.
const SYM: &str = "\u{F8F0}";

fn font(name: &str) -> Vec<u8> {
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../features/text/fonts");
    std::fs::read(format!("{fonts}/{name}")).unwrap()
}

/// An engine with "Ljos Even Test", a line of which is 32 + 8 pixels at 40
/// pixels, and "Ljos Tall Test", 80 + 40, more than any fallback font's.
fn engine() -> TextEngine {
    let mut te = TextEngine::new();
    te.register_font(font("LjosEvenTest-Regular.ttf")).unwrap();
    te.register_font(font("LjosTallTest-Regular.ttf")).unwrap();
    te
}

fn style(family: &str) -> TextStyle {
    TextStyle {
        family: family.into(),
        ..TextStyle::sized(40.0)
    }
}

fn even() -> TextStyle {
    style("Ljos Even Test")
}

fn tall() -> TextStyle {
    style("Ljos Tall Test")
}

#[test]
fn it_is_measured_by_its_own_numbers() {
    let mut te = engine();
    let m = te.font_metrics(&even());
    assert_eq!((m.ascent, m.descent, m.height), (32.0, 8.0, 40.0));
    assert_eq!((m.average_char_width, m.max_char_width), (24.0, 24.0));
    assert_eq!((m.x_height, m.underline_position), (20.0, 4.0));
    assert_eq!(m.line_width, 2.0);
    let m = te.font_metrics(&tall());
    assert_eq!((m.ascent, m.descent, m.line_height), (80.0, 40.0, 120.0));
}

#[test]
fn a_family_nobody_has_is_still_measured_by_the_default_font() {
    let mut te = engine();
    let default = te.font_metrics(&TextStyle::sized(40.0));
    let unknown = te.font_metrics(&style("No Such Family"));
    assert_eq!(unknown.height, default.height);
}

#[test]
fn a_line_is_at_least_as_tall_as_the_font_asked_for() {
    let mut te = engine();
    let none = LayoutParams::default();
    for (style, text, height) in [
        (even(), "", 40.0),
        (even(), SYM, 40.0),
        (even(), "\u{F8F0}\n\n\u{F8F0}", 120.0),
        (tall(), "", 120.0),
        (tall(), "abc", 120.0),
        (tall(), "\u{F8F0}abc", 120.0),
        (tall(), "\u{F8F0}\nabc", 240.0),
    ] {
        let l = te.layout(text, &style, &none);
        assert_eq!(l.content_height, height, "{} {text:?}", style.family);
    }
    assert_eq!(te.layout("abc", &tall(), &none).baseline, 80.0);

    // Letters set in a font taller than the one asked for make the line as
    // tall as that font.
    let letters = te.layout("abc", &TextStyle::sized(40.0), &none);
    let l = te.layout("abc", &even(), &none);
    assert!(letters.content_height > 40.0);
    assert_eq!(l.content_height, letters.content_height);
}

#[test]
fn wrapped_justified_and_elided_lines_are_as_tall() {
    let mut te = engine();
    let narrow = LayoutParams {
        width: Some(120.0),
        ..LayoutParams::default()
    };
    let wrapped = LayoutParams {
        wrap: WrapMode::WordWrap,
        ..narrow
    };
    let l = te.layout("some words of text", &tall(), &wrapped);
    assert!(l.lines.len() > 1);
    assert!(l.lines.iter().all(|line| line.height == 120.0));

    let elided = LayoutParams {
        elide: ElideMode::Right,
        ..narrow
    };
    let l = te.layout("some words of text", &tall(), &elided);
    assert!(l.truncated);
    assert_eq!(l.content_height, 120.0);
}

/// "ab" with the b in `family`.
fn b_in(family: &str) -> StyleSpan {
    StyleSpan {
        family: Some(family.into()),
        ..StyleSpan::of(&TextStyle::sized(40.0), 1..2, 7)
    }
}

#[test]
fn a_part_makes_its_line_as_tall_as_the_font_it_asks_for() {
    let mut te = engine();
    let base = TextStyle::sized(40.0);
    let spans = [b_in("Ljos Tall Test")];
    let ranged = Ranged {
        spans: &spans,
        ..Ranged::NONE
    };
    let none = LayoutParams::default();
    // The span is not on the second line, which stays as low as it was.
    let plain = te.layout("cd", &base, &none).content_height;
    let l = te.layout_ranged("ab\ncd", &base, &ranged, &none);
    let heights: Vec<f64> = l.lines.iter().map(|line| line.height).collect();
    assert_eq!(heights, [120.0, plain]);
    assert_eq!(l.baseline, 80.0);

    // A part with every character it needs changes nothing.
    let spans = [StyleSpan::of(&base, 1..2, 7)];
    let ranged = Ranged {
        spans: &spans,
        ..Ranged::NONE
    };
    let l = te.layout_ranged("ab", &base, &ranged, &none);
    assert_eq!(l.content_height, plain);
}

#[test]
fn an_object_stands_in_a_line_of_the_font_asked_for() {
    let mut te = engine();
    let object = InlineObject {
        id: 9,
        index: 1,
        width: 30.0,
        height: 20.0,
        align: BoxAlign::Baseline,
    };
    let ranged = Ranged {
        objects: &[object],
        ..Ranged::NONE
    };
    let l = te.layout_ranged("xy", &tall(), &ranged, &LayoutParams::default());
    assert_eq!((l.content_height, l.baseline), (120.0, 80.0));
    assert_eq!(l.lines[0].boxes[0].rect.y1, 80.0);
}

#[test]
fn an_editor_and_its_cursor_are_as_tall() {
    let mut te = engine();
    let none = EditParams::default();
    let l = te.edit_layout("", &tall(), &none);
    assert_eq!((l.content_height, l.baseline), (120.0, 80.0));
    let l = te.edit_layout("abc\n", &tall(), &none);
    let lines: Vec<_> = l.lines.iter().map(|x| (x.top, x.height)).collect();
    assert_eq!(lines, [(0.0, 120.0), (120.0, 120.0)]);
    assert_eq!(l.caret(1).height, 120.0);

    let wrapped = EditParams {
        width: Some(120.0),
        wrap: WrapMode::WordWrap,
    };
    let l = te.edit_layout("some words of text", &tall(), &wrapped);
    assert!(l.lines.len() > 1);
    assert!(l.lines.iter().all(|line| line.height == 120.0));

    let spans = [b_in("Ljos Tall Test")];
    let ranged = Ranged {
        spans: &spans,
        ..Ranged::NONE
    };
    let l = te.edit_layout_ranged("ab", &TextStyle::sized(40.0), &ranged, &none);
    assert_eq!((l.content_height, l.baseline), (120.0, 80.0));
}

/// The top of the box and its height.
fn upright(te: &mut TextEngine, text: &str, style: &TextStyle) -> (f64, f64) {
    let b = te.bounds(text, style).bounding;
    (b.y0, b.height())
}

#[test]
fn the_box_of_a_text_is_as_tall_as_the_fonts_it_is_set_in() {
    let mut te = engine();
    assert_eq!(upright(&mut te, SYM, &even()), (-32.0, 40.0));
    assert_eq!(upright(&mut te, SYM, &tall()), (-80.0, 120.0));
    let mixed = "\u{F8F0}abc";
    assert_eq!(upright(&mut te, mixed, &tall()), (-80.0, 120.0));
    // The font asked for does not count where no character is set in it.
    let (top, height) = upright(&mut te, "abc", &tall());
    assert!(top > -80.0 && height < 80.0, "{top} {height}");
}
