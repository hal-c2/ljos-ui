//! The bake holds what the program reaches and nothing else, and a style
//! it cannot know is a diagnostic naming where it is written.

use std::collections::BTreeSet;

use ljos_compiler::reach::{Dynamic, DynamicKind, PointSize, Reach, TextStyle};
use ljos_glyphs_bake::{Request, Severity, Style, bake};

use super::{key, open};

fn written(px: Option<u32>, pt: Option<u32>, weight: u16, italic: bool) -> TextStyle {
    TextStyle {
        family: None,
        pixel_size: px,
        point_size: pt.and_then(|p| PointSize::new(f64::from(p))),
        weight,
        italic,
    }
}

#[test]
fn the_bake_holds_the_reached_characters_in_the_reached_styles_only() {
    let reach = Reach {
        text_styles: BTreeSet::from([
            written(Some(20), None, 700, false),
            // 10 points at 96 dots an inch: 13.33 px, which the runtime
            // rounds to 13.
            written(None, Some(10), 400, true),
        ]),
        ..Reach::default()
    };
    let characters: BTreeSet<char> = "Hi there\u{2026}".chars().collect();
    let (request, diagnostics) = Request::from_reach(&reach, characters.clone(), &[]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let baked = bake(&request).unwrap();
    let bake = open(&baked);
    let mut keys: Vec<(u32, u16, bool)> = bake
        .faces()
        .map(|f| (f.size_64() / 64, f.weight(), f.italic()))
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![(12, 400, false), (13, 400, true), (20, 700, false)],
        "the default style and the two written ones"
    );
    for face in bake.faces() {
        let held: BTreeSet<char> = face.chars().collect();
        assert_eq!(held, characters, "{:?}", face.key());
    }
}

#[test]
fn a_point_size_is_rounded_once_in_pixels() {
    // 9.3749 points are 12.4999 pixels, which the runtime rounds to 12:
    // the point size rounded first (to 9.375) would draw at 13.
    let mut points = written(None, None, 400, false);
    points.point_size = PointSize::new(9.3749);
    let reach = Reach {
        text_styles: BTreeSet::from([points, written(Some(14), None, 400, false)]),
        ..Reach::default()
    };
    let (request, _) = Request::from_reach(&reach, BTreeSet::from(['a']), &[]);
    let sizes: Vec<u32> = request.styles.iter().map(|s| s.size_64).collect();
    assert_eq!(sizes, vec![12 * 64, 14 * 64]);
}

fn computed(file: &str, line: u32, column: u32) -> Reach {
    Reach {
        dynamic: vec![Dynamic {
            file: file.into(),
            line,
            column,
            kind: DynamicKind::TextStyle,
            keep: Vec::new(),
        }],
        ..Reach::default()
    }
}

#[test]
fn a_computed_style_is_an_error_naming_its_file_and_line() {
    let reach = computed("Clock.qml", 12, 20);
    let (_, diagnostics) = Request::from_reach(&reach, BTreeSet::new(), &[]);
    assert_eq!(diagnostics.len(), 1);
    let d = &diagnostics[0];
    assert_eq!(d.severity, Severity::Error);
    let text = d.to_string();
    assert!(
        text.starts_with("Clock.qml:12:20: error: a font computed while the program runs"),
        "{text}"
    );
    assert!(text.contains("--style 20:700"), "{text}");
}

#[test]
fn naming_styles_by_hand_turns_the_error_into_a_warning() {
    let reach = computed("Clock.qml", 12, 20);
    let by_hand = Style {
        family: String::new(),
        size_64: 30 * 64,
        weight: 700,
        italic: false,
    };
    let (request, diagnostics) = Request::from_reach(
        &reach,
        BTreeSet::from(['1']),
        std::slice::from_ref(&by_hand),
    );
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].severity, Severity::Warning);
    assert!(request.styles.contains(&by_hand));
}

#[test]
fn an_unknown_family_is_a_warning_and_bakes_the_fallback() {
    let style = Style {
        family: "No Such Family".into(),
        size_64: 12 * 64,
        weight: 400,
        italic: false,
    };
    let request = Request {
        characters: BTreeSet::from(['a', 'b']),
        styles: BTreeSet::from([style.clone()]),
        ..Request::default()
    };
    let baked = bake(&request).unwrap();
    assert!(
        baked
            .report
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning && d.message.contains("No Such Family")),
        "{:?}",
        baked.report.diagnostics
    );
    let bake = open(&baked);
    let face = bake.find(&key(&style)).expect("baked under the name asked");
    assert!(face.glyph(face.index('a').unwrap()).width > 0);
}

#[test]
fn a_character_no_font_draws_is_reported() {
    let request = Request {
        characters: BTreeSet::from(['a', '\u{4e2d}']),
        ..Request::default()
    };
    let baked = bake(&request).unwrap();
    assert_eq!(baked.report.unbaked, BTreeSet::from(['\u{4e2d}']));
    let bake = open(&baked);
    let face = bake.faces().next().unwrap();
    assert_eq!(face.index('\u{4e2d}'), None, "left to the replacement");
}

#[test]
fn the_report_sizes_both_coverages() {
    let baked = super::shared();
    let r = &baked.report;
    assert_eq!(r.bytes, baked.bytes.len());
    assert!(r.bytes_a4 < r.bytes_a8);
    for face in &r.faces {
        eprintln!(
            "{} ({}): {} glyphs, masks {} B at A4, {} B at A8",
            face.style, face.font, face.glyphs, face.mask_bytes_a4, face.mask_bytes_a8
        );
    }
    eprintln!(
        "bake {} B at A4, {} B at A8, {} kerning pairs, joined {:?}",
        r.bytes_a4, r.bytes_a8, r.kerning_pairs, r.ligatures
    );
    assert!(r.kerning_pairs > 0, "Liberation Sans kerns AV and To");
}

#[test]
fn a_size_that_draws_nothing_keeps_its_weight_and_slant_at_the_default_size() {
    // A pixel size of none draws at the default size, and the weight
    // written beside it still holds.
    let mut none = written(None, None, 700, true);
    none.pixel_size = Some(0);
    let reach = Reach {
        text_styles: BTreeSet::from([none]),
        ..Reach::default()
    };
    let (request, _) = Request::from_reach(&reach, BTreeSet::from(['a']), &[]);
    let styles: Vec<(u32, u16, bool)> = request
        .styles
        .iter()
        .map(|s| (s.size_64 / 64, s.weight, s.italic))
        .collect();
    assert_eq!(styles, vec![(12, 400, false), (12, 700, true)]);
}

#[test]
fn a_size_larger_than_a_bake_measures_is_said_and_not_baked() {
    // 50000 points are 66667 pixels, past what a face's size holds.
    let reach = Reach {
        text_styles: BTreeSet::from([written(None, Some(50_000), 400, false)]),
        ..Reach::default()
    };
    let (request, diagnostics) = Request::from_reach(&reach, BTreeSet::from(['a']), &[]);
    let sizes: Vec<u32> = request.styles.iter().map(|s| s.size_64 / 64).collect();
    assert_eq!(sizes, vec![12]);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0].message.contains("50000 pt"),
        "{diagnostics:?}"
    );
}
