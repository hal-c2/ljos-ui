//! Layout over a small made-up bake whose numbers are easy to follow: at
//! 16 px a letter advances 8 px, a space 4, the ellipsis 16, and A before V
//! kerns 2 px closer. Agreement with the full text engine on real fonts is
//! `ljos_glyphs_bake`'s conformance test.

use ljos_glyphs::write::{FaceIn, FontIn, GlyphIn, WriteError, to_a4, write};
use ljos_glyphs::{
    Align, Bake, Coverage, Elide, FormatError, LineHeight, NO_INK, Params, Spacing, StyleKey, Wrap,
    lay_out,
};

const PX: i32 = 64;

fn chars() -> Vec<char> {
    let mut c: Vec<char> = " -AV".chars().chain('a'..='z').collect();
    c.push('\u{2026}');
    c.sort_unstable();
    c
}

fn units(c: char) -> u16 {
    match c {
        ' ' => 256,
        '\u{2026}' => 1024,
        _ => 512,
    }
}

fn bake(a4: bool) -> Vec<u8> {
    made(a4, |_, _| {}).unwrap()
}

/// The bake with its font and face changed first.
fn made(a4: bool, change: impl FnOnce(&mut FontIn, &mut FaceIn)) -> Result<Vec<u8>, WriteError> {
    let chars = chars();
    let at = |c: char| chars.binary_search(&c).unwrap() as u16;
    let mut advances: Vec<u16> = chars.iter().map(|c| units(*c)).collect();
    advances.push(512);
    let font = FontIn {
        units_per_em: 1024,
        weight: 400,
        italic: false,
        kerning: vec![(at('A'), at('V'), -128)],
        chars: chars.clone(),
        advances,
    };
    let glyph = |c: Option<char>| {
        let adv = c.map_or(512, units);
        let ink = c.is_none_or(|c| c != ' ');
        let (w, h) = if ink { (6u16, 10u16) } else { (0, 0) };
        // A ramp, so packing to four bits shows.
        let coverage = (0..usize::from(w * h))
            .map(|i| (i * 4 % 256) as u8)
            .collect();
        GlyphIn {
            advance_64: (u32::from(adv) * 16 * 64 / 1024) as u16,
            left: 1,
            top: 10,
            width: w,
            height: h,
            coverage,
            ink_right: if ink { 7 } else { NO_INK },
        }
    };
    let mut glyphs: Vec<GlyphIn> = chars.iter().map(|c| glyph(Some(*c))).collect();
    glyphs.push(glyph(None));
    let mut font = font;
    let mut face = FaceIn {
        font: 0,
        family: String::new(),
        weight: 400,
        italic: false,
        slanted: false,
        a4,
        size_64: 16 * 64,
        ascent_64: 12 * 64 + 20,
        descent_64: 3 * 64 + 10,
        underline_64: 2 * 64,
        line_width_64: 64,
        glyphs,
    };
    change(&mut font, &mut face);
    write(&[font], &[face])
}

fn key() -> StyleKey<'static> {
    StyleKey {
        family: "",
        weight: 400,
        italic: false,
        size_64: 16 * 64,
    }
}

fn text_of(l: &ljos_glyphs::Layout<'_>, line: usize) -> String {
    let face = l.face();
    l.glyphs[l.lines[line].glyphs.clone()]
        .iter()
        .map(|g| face.char_at(g.glyph).unwrap_or('?'))
        .collect()
}

fn wide(width_px: i32) -> Params {
    Params {
        width_64: Some(width_px * PX),
        ..Params::default()
    }
}

#[test]
fn a_bake_is_checked_when_it_is_opened() {
    let good = bake(false);
    assert!(Bake::open(&good).is_ok());
    assert_eq!(Bake::open(b"nope").unwrap_err(), FormatError::Magic);
    let mut other = good.clone();
    other[4] = 9;
    assert_eq!(Bake::open(&other).unwrap_err(), FormatError::Version(9));
    assert!(matches!(
        Bake::open(&good[..good.len() - 1]),
        Err(FormatError::Length { .. })
    ));
    // A header that points a table past the end.
    let mut far = good.clone();
    far[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(Bake::open(&far), Err(FormatError::Bounds(_))));
}

#[test]
fn a_face_whose_line_cannot_be_measured_is_not_opened_or_written() {
    // The face's ascent, at 16 bytes into its record, as high as an i32
    // goes: a line's height would overflow.
    let mut tall = bake(false);
    let faces = u32::from_le_bytes(tall[20..24].try_into().unwrap()) as usize;
    tall[faces + 16..faces + 20].copy_from_slice(&i32::MAX.to_le_bytes());
    assert!(Bake::open(&tall).is_err());
    assert!(made(false, |_, face| face.ascent_64 = i32::MAX).is_err());
    assert!(made(false, |_, face| face.descent_64 = i32::MIN).is_err());
}

#[test]
fn a_font_without_units_per_em_is_not_written() {
    assert!(made(false, |font, _| font.units_per_em = 0).is_err());
}

#[test]
fn faces_are_found_by_their_style() {
    let data = bake(false);
    let bake = Bake::open(&data).unwrap();
    assert!(bake.find(&key()).is_some());
    let bold = StyleKey {
        weight: 700,
        ..key()
    };
    assert!(bake.find(&bold).is_none());
    assert_eq!(bake.nearest(&bold).unwrap().key(), key());
}

#[test]
fn advances_kerning_and_spacing() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let l = lay_out(&face, "ab", &Params::default());
    assert_eq!(l.advance_64, 16 * PX);
    assert_eq!(l.glyphs[1].x_64, 8 * PX);
    // A then V: 8 px less 2.
    let l = lay_out(&face, "AV", &Params::default());
    assert_eq!(l.glyphs[1].x_64, 6 * PX);
    assert_eq!(l.advance_64, 14 * PX);
    // Letter spacing after every character, word spacing after spaces.
    let mut p = Params::default();
    p.spacing.letter_64 = 32;
    p.spacing.word_64 = 64;
    let l = lay_out(&face, "a b", &p);
    assert_eq!(
        l.glyphs.iter().map(|g| g.x_64).collect::<Vec<_>>(),
        [0, 8 * PX + 32, 8 * PX + 32 + 4 * PX + 32 + 64]
    );
}

#[test]
fn a_missing_character_shows_as_the_replacement_and_is_counted() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let l = lay_out(&face, "a€b", &Params::default());
    assert_eq!(l.glyphs.len(), 3);
    assert_eq!(l.glyphs[1].glyph, face.replacement());
    assert_eq!(l.missing, 1);
    // It has ink: the replacement is visible.
    assert_eq!(l.masks().count(), 3);
    assert_eq!(l.advance_64, 24 * PX);
}

#[test]
fn words_wrap_and_spaces_hang() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let p = Params {
        wrap: Wrap::Word,
        ..wide(60)
    };
    // "aaa bbb" is 52 px; "aaa bbb ccc" 88.
    let l = lay_out(&face, "aaa bbb ccc", &p);
    assert_eq!(l.line_count(), 2);
    assert_eq!(text_of(&l, 0), "aaa bbb ");
    assert_eq!(l.lines[0].width_64, 52 * PX);
    assert_eq!(l.lines[0].bytes, 0..8);
    assert_eq!(text_of(&l, 1), "ccc");
    assert_eq!(l.lines[1].top_64, 16 * PX);
    // A word wider than the line overflows it.
    let l = lay_out(&face, "aaaaaaaaaa b", &p);
    assert_eq!(text_of(&l, 0), "aaaaaaaaaa ");
    assert_eq!(l.lines[0].width_64, 80 * PX);
    // ...unless it may be cut.
    let p = Params {
        wrap: Wrap::WordOrAnywhere,
        ..wide(60)
    };
    let l = lay_out(&face, "aaaaaaaaaa b", &p);
    assert_eq!(text_of(&l, 0), "aaaaaaa");
    assert_eq!(text_of(&l, 1), "aaa b");
}

#[test]
fn lines_break_after_a_hyphen_but_not_before_a_number() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let p = Params {
        wrap: Wrap::Word,
        ..wide(36)
    };
    let l = lay_out(&face, "aaa-bbb", &p);
    assert_eq!(text_of(&l, 0), "aaa-");
    assert_eq!(text_of(&l, 1), "bbb");
    // No digits in this bake: the replacement stands in, and still no break.
    let l = lay_out(&face, "aaa-123", &p);
    assert_eq!(l.line_count(), 1);
}

#[test]
fn line_breaks_in_the_text_start_lines() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let l = lay_out(&face, "ab\ncd\r\nef", &Params::default());
    assert_eq!(l.line_count(), 3);
    assert_eq!(l.lines[1].bytes, 3..7);
    assert_eq!(text_of(&l, 2), "ef");
    // Kerning stops at a line break.
    let l = lay_out(&face, "A\nV", &Params::default());
    assert_eq!(l.advance_64, 8 * PX);
    // A break that ends the text shows no line but is counted in the
    // height the text wants.
    let l = lay_out(&face, "ab\n", &Params::default());
    assert_eq!(l.line_count(), 1);
    assert_eq!(l.content_height_64, 16 * PX);
    assert_eq!(l.implicit_height_64, 32 * PX);
    // Empty text still has a line.
    let l = lay_out(&face, "", &Params::default());
    assert_eq!(l.line_count(), 1);
    assert_eq!(l.lines[0].width_64, 0);
}

#[test]
fn elides_at_each_side() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let at = |elide| Params { elide, ..wide(40) };
    // The ellipsis is 16 px, so 24 px of letters survive.
    let l = lay_out(&face, "abcdefgh", &at(Elide::Right));
    assert_eq!(text_of(&l, 0), "abc\u{2026}");
    assert!(l.truncated && l.lines[0].elided);
    assert_eq!(
        text_of(&lay_out(&face, "abcdefgh", &at(Elide::Left)), 0),
        "\u{2026}fgh"
    );
    // Both ends alike: three letters would leave them uneven.
    assert_eq!(
        text_of(&lay_out(&face, "abcdefgh", &at(Elide::Middle)), 0),
        "a\u{2026}h"
    );
    // What fits is left alone.
    let l = lay_out(&face, "abcde", &at(Elide::Right));
    assert_eq!(text_of(&l, 0), "abcde");
    assert!(!l.truncated);
    // Not even the ellipsis fits: nothing is shown.
    let l = lay_out(
        &face,
        "abcdefgh",
        &Params {
            elide: Elide::Right,
            ..wide(10)
        },
    );
    assert!(l.glyphs.is_empty());
}

#[test]
fn the_last_line_kept_ends_in_an_ellipsis() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let p = Params {
        wrap: Wrap::Word,
        elide: Elide::Right,
        max_lines: 2,
        ..wide(36)
    };
    let l = lay_out(&face, "aaa bbb ccc ddd", &p);
    assert_eq!(l.line_count(), 2);
    assert_eq!(text_of(&l, 0), "aaa ");
    assert_eq!(text_of(&l, 1), "bb\u{2026}");
    assert!(l.truncated);
    // So does one a height leaves.
    let p = Params {
        max_lines: 0,
        height_64: Some(20 * PX),
        ..p
    };
    let l = lay_out(&face, "aaa bbb ccc", &p);
    assert_eq!(l.line_count(), 1);
    assert_eq!(text_of(&l, 0), "aa\u{2026}");
}

#[test]
fn lines_align_across_the_width() {
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    let at = |align| Params { align, ..wide(40) };
    assert_eq!(
        lay_out(&face, "ab", &at(Align::Right)).lines[0].x_64,
        24 * PX
    );
    assert_eq!(
        lay_out(&face, "ab", &at(Align::Center)).lines[0].x_64,
        12 * PX
    );
    // Without a width, within the widest line.
    let l = lay_out(
        &face,
        "ab\nabcd",
        &Params {
            align: Align::Right,
            ..Params::default()
        },
    );
    assert_eq!(l.lines[0].x_64, 16 * PX);
    assert_eq!(l.lines[1].x_64, 0);
}

#[test]
fn masks_sit_on_the_baseline_in_whole_pixels() {
    for a4 in [false, true] {
        let data = bake(a4);
        let face = Bake::open(&data).unwrap().find(&key()).unwrap();
        let l = lay_out(&face, "a b", &Params::default());
        let masks: Vec<_> = l.masks().collect();
        // The space has no ink.
        assert_eq!(masks.len(), 2);
        // The baseline at 12 + 20/64 px rounds to 12; the top is 10 above.
        assert_eq!((masks[0].x, masks[0].y), (1, 2));
        assert_eq!((masks[1].x, masks[1].y), (13, 2));
        assert_eq!(
            masks[0].coverage,
            if a4 { Coverage::A4 } else { Coverage::A8 }
        );
        for (i, want) in (0..60).map(|i| (i, (i * 4 % 256) as u8)) {
            let got = masks[0].at(i % 6, i / 6);
            let want = if a4 { to_a4(want) * 17 } else { want };
            assert_eq!(got, want, "pixel {i}");
        }
    }
    // A4 holds the same in about half the bytes.
    assert!(bake(true).len() < bake(false).len());
}

#[test]
fn text_too_wide_to_measure_saturates_and_does_not_panic() {
    let data = bake(false);
    let bake = Bake::open(&data).unwrap();
    let face = bake.find(&key()).unwrap();
    // Four letters, each spaced so far that their sum leaves an i32.
    let spaced = Params {
        spacing: Spacing {
            letter_64: 600_000_000,
            word_64: 0,
        },
        ..Params::default()
    };
    let l = lay_out(&face, "aaaa", &spaced);
    assert_eq!(l.advance_64, i32::MAX);
    assert_eq!(l.masks().count(), 4);
    // A pitch as large as an i32 goes, and the ascent below it.
    let far = Params {
        line_height: LineHeight::Fixed(i32::MAX as u32),
        ..Params::default()
    };
    let l = lay_out(&face, "a\nb", &far);
    assert_eq!(l.lines[1].top_64, i32::MAX);
    assert_eq!(l.lines[1].baseline_64, i32::MAX);
    assert_eq!(l.masks().count(), 2);
}

#[test]
fn a_trailing_space_spaced_below_nothing_does_not_hang() {
    let data = bake(false);
    let bake = Bake::open(&data).unwrap();
    let face = bake.find(&key()).unwrap();
    // The 4 px space with 5 px taken off: -1 px.
    let params = Params {
        wrap: Wrap::Word,
        spacing: Spacing {
            letter_64: 0,
            word_64: -5 * PX,
        },
        ..wide(60)
    };
    let l = lay_out(&face, "a ", &params);
    assert_eq!(l.lines.len(), 1);
    assert_eq!(text_of(&l, 0), "a ");
}

#[test]
fn a_width_of_nothing_is_no_width() {
    // As the full engine has it: a width that is not above zero is none,
    // so nothing wraps, elides or aligns against it.
    let data = bake(false);
    let bake = Bake::open(&data).unwrap();
    let face = bake.find(&key()).unwrap();
    for wrap in [Wrap::None, Wrap::Anywhere] {
        let params = Params {
            elide: Elide::Right,
            align: Align::Right,
            wrap,
            ..wide(0)
        };
        let l = lay_out(&face, "ab", &params);
        assert_eq!(l.lines.len(), 1, "{wrap:?}");
        assert_eq!(text_of(&l, 0), "ab", "{wrap:?}");
        assert!(!l.truncated, "{wrap:?}");
        assert_eq!(l.lines[0].x_64, 0, "{wrap:?}");
    }
    // A width narrower than the ellipsis still cuts everything.
    let params = Params {
        elide: Elide::Right,
        ..wide(1)
    };
    let l = lay_out(&face, "ab", &params);
    assert!(l.truncated);
    assert!(l.glyphs.is_empty());
}

/// The bake at the largest size a face is opened at, of a font with one
/// unit to the em, whose A before V kerns as close as an i16 goes: each
/// unit is a 2^24th of a pixel's 64ths.
fn extreme() -> Vec<u8> {
    made(false, |font, face| {
        font.units_per_em = 1;
        font.kerning[0].2 = i16::MIN;
        face.size_64 = 1 << 24;
    })
    .unwrap()
}

#[test]
fn a_pair_kerned_closer_than_an_i32_holds_keeps_its_sign() {
    let data = extreme();
    let face = Bake::open(&data).unwrap().find(&StyleKey {
        size_64: 1 << 24,
        ..key()
    });
    let face = face.unwrap();
    // A's advance and the pair's kerning, -2^39 of 1/64 pixel: as near as
    // an i32 goes is its least, never its most.
    let l = lay_out(&face, "AV", &Params::default());
    assert_eq!(l.glyphs[1].x_64, i32::MIN);
    assert_eq!(l.advance_64, 0);
}

#[test]
fn units_are_scaled_without_overflowing_on_the_way() {
    let data = extreme();
    let face = Bake::open(&data).unwrap().find(&StyleKey {
        size_64: 1 << 24,
        ..key()
    });
    let face = face.unwrap();
    // A unit is 2^32 of a 1/16384 pixel here: the products fit an i64,
    // twice them do not.
    assert_eq!(face.units_q(1 << 30), 1 << 62);
    assert_eq!(face.units_q(i32::MAX), i64::from(i32::MAX) << 32);
    assert_eq!(face.units_q(i32::MIN), i64::MIN);
    assert_eq!(face.units_q(-1), -(1 << 32));
    // Halves round up, as before.
    let data = bake(false);
    let face = Bake::open(&data).unwrap().find(&key()).unwrap();
    // 1 unit at 16 px and 1024 units an em: 256 of 1/16384 pixel.
    assert_eq!(face.units_q(1), 256);
    assert_eq!(face.units_q(-1), -256);
}

#[test]
fn a_face_gives_only_its_own_masks() {
    // The same glyphs, one face at eight bits a pixel and one at four:
    // a glyph's mask is at another place, and of another length, in each.
    let a8 = bake(false);
    let a4 = bake(true);
    let a8 = Bake::open(&a8).unwrap().find(&key()).unwrap();
    let a4 = Bake::open(&a4).unwrap().find(&key()).unwrap();
    let last = a8.replacement();
    assert_eq!(a4.mask(last).len(), 30);
    assert_eq!(a8.mask(last).len(), 60);
}
