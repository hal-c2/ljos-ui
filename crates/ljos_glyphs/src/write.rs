//! Building a bake: what the baker hands over, laid out as [`crate::format`]
//! reads it.

use alloc::string::String;
use alloc::vec::Vec;

use crate::format::{
    Coverage, FACE_A4, FACE_ITALIC, FACE_LEN, FACE_SLANTED, FONT_ITALIC, FONT_LEN, HEADER_LEN,
    LARGEST_METRIC_64, MAGIC, VERSION,
};

/// Why a bake could not be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    /// More fonts, faces, characters or bytes than the format counts.
    #[error("too many {0} for a glyph bake")]
    TooMany(&'static str),
    /// A font's characters or kerning pairs are not ascending, or a pair
    /// names a character the font does not have.
    #[error("font {0}: characters or kerning out of order")]
    Order(usize),
    /// A face names a font that is not there, or does not have a glyph for
    /// every character of its font and the replacement.
    #[error("face {0}: its font or its glyphs do not match")]
    Face(usize),
    /// A font's units per em is zero: nothing scales by it.
    #[error("font {0}: its units per em is zero")]
    UnitsPerEm(usize),
    /// A face's size or a metric is larger than a layout measures.
    #[error("face {0}: its size or a metric is out of range")]
    Metrics(usize),
    /// A glyph's coverage is not width × height bytes.
    #[error("face {face}, glyph {glyph}: coverage is not width × height bytes")]
    Coverage {
        /// The face.
        face: usize,
        /// The glyph.
        glyph: usize,
    },
}

/// A font as baked: what all its sizes share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontIn {
    /// Its units per em.
    pub units_per_em: u16,
    /// Its own weight.
    pub weight: u16,
    /// It is an italic font.
    pub italic: bool,
    /// The characters baked for it, ascending.
    pub chars: Vec<char>,
    /// Each character's advance in font units, then the replacement's.
    pub advances: Vec<u16>,
    /// Kerning: (left, right) indexes into `chars`, ascending, and font
    /// units. Only pairs that kern.
    pub kerning: Vec<(u16, u16, i16)>,
}

/// One text style as baked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaceIn {
    /// Its font in the bake's fonts.
    pub font: u16,
    /// The family the style named, `""` for the default.
    pub family: String,
    /// The weight the style named.
    pub weight: u16,
    /// The style named italic.
    pub italic: bool,
    /// The slant was made by skewing an upright font.
    pub slanted: bool,
    /// Store coverage four bits a pixel instead of eight.
    pub a4: bool,
    /// Pixel size in 1/64 pixel.
    pub size_64: u32,
    /// Above the baseline, in 1/64 pixel.
    pub ascent_64: i32,
    /// Below the baseline, in 1/64 pixel.
    pub descent_64: i32,
    /// The underline's distance below the baseline, in 1/64 pixel.
    pub underline_64: i32,
    /// The underline's thickness, in 1/64 pixel.
    pub line_width_64: i32,
    /// A glyph for each character of the font, then the replacement.
    pub glyphs: Vec<GlyphIn>,
}

/// One glyph as baked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlyphIn {
    /// Snapped advance in 1/64 pixel.
    pub advance_64: u16,
    /// The ink's left edge from the pen, in pixels.
    pub left: i16,
    /// The ink's top edge above the baseline, in pixels.
    pub top: i16,
    /// Ink width in pixels.
    pub width: u16,
    /// Ink height in pixels.
    pub height: u16,
    /// Coverage, a byte a pixel, rows from the top; packed to four bits
    /// when its face is A4.
    pub coverage: Vec<u8>,
    /// The ink's right edge from the pen as the full engine measures it, in
    /// pixels, or [`crate::format::NO_INK`] ([`crate::format::Glyph::ink_right`]).
    pub ink_right: i16,
}

/// Eight-bit coverage to four, rounded to the nearest of the 16 levels
/// ([`Coverage::A4`] reads a nibble back as nibble × 17).
#[must_use]
pub fn to_a4(v: u8) -> u8 {
    ((u16::from(v) * 15 + 127) / 255) as u8
}

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn len32(n: usize, what: &'static str) -> Result<u32, WriteError> {
    u32::try_from(n).map_err(|_| WriteError::TooMany(what))
}

fn len16(n: usize, what: &'static str) -> Result<u16, WriteError> {
    u16::try_from(n).map_err(|_| WriteError::TooMany(what))
}

/// The coverage of `glyph` as its face stores it.
fn packed(glyph: &GlyphIn, a4: bool) -> Vec<u8> {
    if !a4 {
        return glyph.coverage.clone();
    }
    let (w, h) = (usize::from(glyph.width), usize::from(glyph.height));
    let row = Coverage::A4.row_len(glyph.width);
    let mut out = alloc::vec![0u8; row * h];
    for y in 0..h {
        for x in 0..w {
            let v = to_a4(glyph.coverage[y * w + x]);
            out[y * row + x / 2] |= if x.is_multiple_of(2) { v << 4 } else { v };
        }
    }
    out
}

/// A bake of `faces` at `fonts`, ready to be read by [`crate::Bake::open`].
///
/// # Errors
///
/// When what is handed over does not hold together ([`WriteError`]).
pub fn write(fonts: &[FontIn], faces: &[FaceIn]) -> Result<Vec<u8>, WriteError> {
    let font_count = len16(fonts.len(), "fonts")?;
    let face_count = len16(faces.len(), "faces")?;
    for (i, font) in fonts.iter().enumerate() {
        if font.units_per_em == 0 {
            return Err(WriteError::UnitsPerEm(i));
        }
        let n = font.chars.len();
        if !font.chars.windows(2).all(|w| w[0] < w[1])
            || font.advances.len() != n + 1
            || !font
                .kerning
                .windows(2)
                .all(|w| (w[0].0, w[0].1) < (w[1].0, w[1].1))
            || font
                .kerning
                .iter()
                .any(|k| usize::from(k.0) >= n || usize::from(k.1) >= n)
        {
            return Err(WriteError::Order(i));
        }
        len16(n, "characters")?;
    }
    for (i, face) in faces.iter().enumerate() {
        let font = fonts
            .get(usize::from(face.font))
            .ok_or(WriteError::Face(i))?;
        if face.glyphs.len() != font.chars.len() + 1 {
            return Err(WriteError::Face(i));
        }
        let metrics = [
            face.ascent_64,
            face.descent_64,
            face.underline_64,
            face.line_width_64,
        ];
        if face.size_64 > LARGEST_METRIC_64
            || metrics.iter().any(|m| m.unsigned_abs() > LARGEST_METRIC_64)
        {
            return Err(WriteError::Metrics(i));
        }
        for (g, glyph) in face.glyphs.iter().enumerate() {
            if glyph.coverage.len() != usize::from(glyph.width) * usize::from(glyph.height) {
                return Err(WriteError::Coverage { face: i, glyph: g });
            }
        }
    }

    // Tables first, then each font's data, then each face's.
    let fonts_off = HEADER_LEN;
    let faces_off = fonts_off + fonts.len() * FONT_LEN;
    let mut tail: Vec<u8> = Vec::new();
    let tail_at = faces_off + faces.len() * FACE_LEN;
    let mut font_table = Vec::with_capacity(fonts.len() * FONT_LEN);
    for font in fonts {
        let chars_off = tail_at + tail.len();
        for c in &font.chars {
            put32(&mut tail, u32::from(*c));
        }
        let pairs_off = tail_at + tail.len();
        for (l, r, units) in &font.kerning {
            put16(&mut tail, *l);
            put16(&mut tail, *r);
            tail.extend_from_slice(&units.to_le_bytes());
        }
        let advances_off = tail_at + tail.len();
        for a in &font.advances {
            put16(&mut tail, *a);
        }
        put16(&mut font_table, font.units_per_em);
        put16(&mut font_table, font.weight);
        put16(&mut font_table, if font.italic { FONT_ITALIC } else { 0 });
        put16(&mut font_table, 0);
        put32(&mut font_table, len32(font.chars.len(), "characters")?);
        put32(&mut font_table, len32(chars_off, "bytes")?);
        put32(&mut font_table, len32(font.kerning.len(), "kerning pairs")?);
        put32(&mut font_table, len32(pairs_off, "bytes")?);
        put32(&mut font_table, len32(advances_off, "bytes")?);
    }
    let mut face_table = Vec::with_capacity(faces.len() * FACE_LEN);
    for face in faces {
        let family_off = tail_at + tail.len();
        tail.extend_from_slice(face.family.as_bytes());
        let glyphs_off = tail_at + tail.len();
        let mut masks: Vec<u8> = Vec::new();
        for glyph in &face.glyphs {
            let mask = packed(glyph, face.a4);
            // Glyphs with the same ink (a letter and its look-alike, or the
            // replacement for several) share one mask.
            let at = find(&masks, &mask).unwrap_or_else(|| {
                masks.extend_from_slice(&mask);
                masks.len() - mask.len()
            });
            put16(&mut tail, glyph.advance_64);
            tail.extend_from_slice(&glyph.left.to_le_bytes());
            tail.extend_from_slice(&glyph.top.to_le_bytes());
            put16(&mut tail, glyph.width);
            put16(&mut tail, glyph.height);
            put32(&mut tail, len32(at, "mask bytes")?);
            tail.extend_from_slice(&glyph.ink_right.to_le_bytes());
        }
        let masks_off = tail_at + tail.len();
        tail.extend_from_slice(&masks);
        let mut flags = 0;
        if face.a4 {
            flags |= FACE_A4;
        }
        if face.italic {
            flags |= FACE_ITALIC;
        }
        if face.slanted {
            flags |= FACE_SLANTED;
        }
        put16(&mut face_table, face.font);
        put16(&mut face_table, flags);
        put16(&mut face_table, face.weight);
        put16(&mut face_table, len16(face.family.len(), "family bytes")?);
        put32(&mut face_table, len32(family_off, "bytes")?);
        put32(&mut face_table, face.size_64);
        for v in [
            face.ascent_64,
            face.descent_64,
            face.underline_64,
            face.line_width_64,
        ] {
            face_table.extend_from_slice(&v.to_le_bytes());
        }
        put32(&mut face_table, len32(glyphs_off, "bytes")?);
        put32(&mut face_table, len32(masks_off, "bytes")?);
        put32(&mut face_table, len32(masks.len(), "mask bytes")?);
        put32(&mut face_table, 0);
    }
    debug_assert_eq!(font_table.len(), fonts.len() * FONT_LEN);
    debug_assert_eq!(face_table.len(), faces.len() * FACE_LEN);
    let total = tail_at + tail.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&MAGIC);
    put16(&mut out, VERSION);
    put16(&mut out, font_count);
    put16(&mut out, face_count);
    put16(&mut out, 0);
    put32(&mut out, len32(total, "bytes")?);
    put32(&mut out, len32(fonts_off, "bytes")?);
    put32(&mut out, len32(faces_off, "bytes")?);
    out.extend_from_slice(&font_table);
    out.extend_from_slice(&face_table);
    out.extend_from_slice(&tail);
    Ok(out)
}

/// Where the bytes of `mask` already are in `masks`, anywhere: a mask is
/// only a range of bytes, so one glyph's may start inside another's. A
/// search over what is written so far, which for the few hundred glyphs
/// of a bake is nothing next to drawing them.
fn find(masks: &[u8], mask: &[u8]) -> Option<usize> {
    if mask.is_empty() {
        return Some(0);
    }
    masks.windows(mask.len()).position(|w| w == mask)
}
