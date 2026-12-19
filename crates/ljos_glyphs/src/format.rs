//! Reading a bake where it lies.
//!
//! [`Bake::open`] checks the whole blob once: every table inside it, every
//! offset and length, code points ascending, pairs ascending, every mask
//! inside its face's masks. After that nothing reads out of bounds, so the
//! lookups below index without checks failing at run time and a device
//! never panics on a bake it accepted.

use core::fmt;

/// The four bytes a bake starts with.
pub const MAGIC: [u8; 4] = *b"LJGB";
/// The version this crate reads and writes.
pub const VERSION: u16 = 1;

pub(crate) const HEADER_LEN: usize = 24;
pub(crate) const FONT_LEN: usize = 28;
pub(crate) const FACE_LEN: usize = 48;
pub(crate) const GLYPH_LEN: usize = 16;
pub(crate) const PAIR_LEN: usize = 6;

pub(crate) const FONT_ITALIC: u16 = 1;
pub(crate) const FACE_A4: u16 = 1;
pub(crate) const FACE_ITALIC: u16 = 2;
pub(crate) const FACE_SLANTED: u16 = 4;

/// Why a blob is not a bake this crate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    /// It does not start with [`MAGIC`].
    #[error("not a glyph bake (no LJGB at its start)")]
    Magic,
    /// It is a bake of another version.
    #[error("glyph bake version {0}, this reads version {VERSION}")]
    Version(u16),
    /// Its length is not the one its header gives.
    #[error("glyph bake is {actual} bytes, its header says {expected}")]
    Length {
        /// From the header.
        expected: u32,
        /// Of the blob.
        actual: usize,
    },
    /// A table or a mask reaches past the blob's end.
    #[error("glyph bake: {0} reaches past the end")]
    Bounds(&'static str),
    /// A table that must be ascending is not, or an index points nowhere.
    #[error("glyph bake: {0} is out of order or points nowhere")]
    Order(&'static str),
    /// A face's size or metric is larger than a layout measures.
    #[error("glyph bake: {0} is out of range")]
    Range(&'static str),
}

/// The largest size, and the largest metric either way, a face may have,
/// in 1/64 pixel (262144 pixels): a layout adds a few of them up, and
/// that never leaves an `i32`.
pub(crate) const LARGEST_METRIC_64: u32 = 1 << 24;

pub(crate) fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

pub(crate) fn i16_at(data: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([data[at], data[at + 1]])
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

pub(crate) fn i32_at(data: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// `count` records of `len` bytes at `off`, as a byte range inside `data`.
fn table(
    data: &[u8],
    off: u32,
    count: u32,
    len: usize,
    what: &'static str,
) -> Result<core::ops::Range<usize>, FormatError> {
    let start = off as usize;
    let end = (count as usize)
        .checked_mul(len)
        .and_then(|n| n.checked_add(start))
        .ok_or(FormatError::Bounds(what))?;
    if end > data.len() {
        return Err(FormatError::Bounds(what));
    }
    Ok(start..end)
}

/// A whole bake: the fonts it was made from and the faces it serves.
#[derive(Clone, Copy)]
pub struct Bake<'a> {
    data: &'a [u8],
    fonts: u16,
    faces: u16,
    fonts_off: usize,
    faces_off: usize,
}

impl fmt::Debug for Bake<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bake")
            .field("bytes", &self.data.len())
            .field("fonts", &self.fonts)
            .field("faces", &self.faces)
            .finish()
    }
}

/// A text style to find a face for: what a program names, with the size
/// in 1/64 pixel. An empty family is the program's default family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StyleKey<'k> {
    /// The family the style names, `""` for the default.
    pub family: &'k str,
    /// 100 to 900.
    pub weight: u16,
    /// Italic asked.
    pub italic: bool,
    /// The pixel size in 1/64 pixel.
    pub size_64: u32,
}

impl<'a> Bake<'a> {
    /// Check `data` and read it as a bake.
    ///
    /// # Errors
    ///
    /// When `data` is not a whole bake of [`VERSION`].
    pub fn open(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.len() < HEADER_LEN || data[..4] != MAGIC {
            return Err(FormatError::Magic);
        }
        let version = u16_at(data, 4);
        if version != VERSION {
            return Err(FormatError::Version(version));
        }
        let expected = u32_at(data, 12);
        if expected as usize != data.len() {
            return Err(FormatError::Length {
                expected,
                actual: data.len(),
            });
        }
        let bake = Self {
            data,
            fonts: u16_at(data, 6),
            faces: u16_at(data, 8),
            fonts_off: u32_at(data, 16) as usize,
            faces_off: u32_at(data, 20) as usize,
        };
        table(
            data,
            bake.fonts_off as u32,
            u32::from(bake.fonts),
            FONT_LEN,
            "font table",
        )?;
        table(
            data,
            bake.faces_off as u32,
            u32::from(bake.faces),
            FACE_LEN,
            "face table",
        )?;
        for i in 0..bake.fonts {
            bake.check_font(i)?;
        }
        for i in 0..bake.faces {
            bake.check_face(i)?;
        }
        Ok(bake)
    }

    fn check_font(&self, i: u16) -> Result<(), FormatError> {
        let at = self.fonts_off + usize::from(i) * FONT_LEN;
        let d = self.data;
        if u16_at(d, at) == 0 {
            return Err(FormatError::Order("units per em"));
        }
        let count = u32_at(d, at + 8);
        let chars = table(d, u32_at(d, at + 12), count, 4, "characters")?;
        let mut last = None;
        for c in chars.step_by(4) {
            let c = u32_at(d, c);
            if char::from_u32(c).is_none() || last.is_some_and(|l| l >= c) {
                return Err(FormatError::Order("characters"));
            }
            last = Some(c);
        }
        table(
            d,
            u32_at(d, at + 24),
            count
                .checked_add(1)
                .ok_or(FormatError::Bounds("advances"))?,
            2,
            "advances",
        )?;
        let pairs = table(
            d,
            u32_at(d, at + 20),
            u32_at(d, at + 16),
            PAIR_LEN,
            "kerning",
        )?;
        let mut last = None;
        for p in pairs.step_by(PAIR_LEN) {
            let key = (u32::from(u16_at(d, p)), u32::from(u16_at(d, p + 2)));
            if key.0 >= count || key.1 >= count || last.is_some_and(|l| l >= key) {
                return Err(FormatError::Order("kerning"));
            }
            last = Some(key);
        }
        Ok(())
    }

    fn check_face(&self, i: u16) -> Result<(), FormatError> {
        let at = self.faces_off + usize::from(i) * FACE_LEN;
        let d = self.data;
        let font = u16_at(d, at);
        if font >= self.fonts {
            return Err(FormatError::Order("face's font"));
        }
        let family = table(
            d,
            u32_at(d, at + 8),
            u32::from(u16_at(d, at + 6)),
            1,
            "family",
        )?;
        if core::str::from_utf8(&d[family]).is_err() {
            return Err(FormatError::Order("family"));
        }
        let chars = u32_at(d, self.fonts_off + usize::from(font) * FONT_LEN + 8);
        let glyphs = table(
            d,
            u32_at(d, at + 32),
            chars.checked_add(1).ok_or(FormatError::Bounds("glyphs"))?,
            GLYPH_LEN,
            "glyphs",
        )?;
        if u32_at(d, at + 12) > LARGEST_METRIC_64 {
            return Err(FormatError::Range("size"));
        }
        for (off, name) in [
            (16, "ascent"),
            (20, "descent"),
            (24, "underline"),
            (28, "line width"),
        ] {
            if i32_at(d, at + off).unsigned_abs() > LARGEST_METRIC_64 {
                return Err(FormatError::Range(name));
            }
        }
        let masks = table(d, u32_at(d, at + 36), u32_at(d, at + 40), 1, "masks")?;
        let a4 = u16_at(d, at + 2) & FACE_A4 != 0;
        for g in glyphs.step_by(GLYPH_LEN) {
            let glyph = Glyph::read(d, g);
            let end = (glyph.mask_off as usize)
                .checked_add(glyph.mask_len(a4))
                .ok_or(FormatError::Bounds("mask"))?;
            if end > masks.len() {
                return Err(FormatError::Bounds("mask"));
            }
        }
        Ok(())
    }

    /// The bytes it was opened over.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.data
    }

    /// How many faces it serves.
    #[must_use]
    pub fn face_count(&self) -> usize {
        usize::from(self.faces)
    }

    /// How many fonts the faces were baked from.
    #[must_use]
    pub fn font_count(&self) -> usize {
        usize::from(self.fonts)
    }

    /// Face `i`, in the order the bake holds them.
    #[must_use]
    pub fn face(&self, i: usize) -> Option<Face<'a>> {
        (i < self.face_count()).then(|| Face::read(self, i))
    }

    /// Every face, in the order the bake holds them.
    pub fn faces(&self) -> impl Iterator<Item = Face<'a>> + '_ {
        (0..self.face_count()).map(|i| Face::read(self, i))
    }

    /// The face baked for exactly `key`.
    #[must_use]
    pub fn find(&self, key: &StyleKey<'_>) -> Option<Face<'a>> {
        self.faces().find(|f| f.key() == *key)
    }

    /// The face closest to `key`: the same family before anything else,
    /// then slant, then the nearest size, then the nearest weight. For a
    /// style the bake did not know, which the build reports; the text is
    /// still shown, in what is closest.
    #[must_use]
    pub fn nearest(&self, key: &StyleKey<'_>) -> Option<Face<'a>> {
        self.faces().min_by_key(|f| {
            (
                f.family() != key.family,
                f.italic() != key.italic,
                f.size_64().abs_diff(key.size_64),
                f.weight().abs_diff(key.weight),
            )
        })
    }
}

/// One baked text style: a family, weight, slant and size at the font that
/// serves it, with the glyphs of every character baked for that font.
#[derive(Clone, Copy)]
pub struct Face<'a> {
    data: &'a [u8],
    // The font's record.
    units_per_em: u16,
    chars: usize,
    char_count: u32,
    pairs: usize,
    pair_count: u32,
    advances: usize,
    // The face's own.
    flags: u16,
    weight: u16,
    family: &'a str,
    size_64: u32,
    ascent_64: i32,
    descent_64: i32,
    underline_64: i32,
    line_width_64: i32,
    glyphs: usize,
    masks: &'a [u8],
}

impl fmt::Debug for Face<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Face")
            .field("family", &self.family)
            .field("weight", &self.weight)
            .field("italic", &self.italic())
            .field("size_64", &self.size_64)
            .field("characters", &self.char_count)
            .field("coverage", &self.coverage())
            .finish_non_exhaustive()
    }
}

impl<'a> Face<'a> {
    fn read(bake: &Bake<'a>, i: usize) -> Self {
        let d = bake.data;
        let at = bake.faces_off + i * FACE_LEN;
        let font = bake.fonts_off + usize::from(u16_at(d, at)) * FONT_LEN;
        let family_off = u32_at(d, at + 8) as usize;
        let family_len = usize::from(u16_at(d, at + 6));
        let masks_off = u32_at(d, at + 36) as usize;
        let masks_len = u32_at(d, at + 40) as usize;
        Self {
            data: d,
            units_per_em: u16_at(d, font),
            char_count: u32_at(d, font + 8),
            chars: u32_at(d, font + 12) as usize,
            pair_count: u32_at(d, font + 16),
            pairs: u32_at(d, font + 20) as usize,
            advances: u32_at(d, font + 24) as usize,
            flags: u16_at(d, at + 2),
            weight: u16_at(d, at + 4),
            // Checked in `Bake::open`.
            family: core::str::from_utf8(&d[family_off..family_off + family_len])
                .unwrap_or_default(),
            size_64: u32_at(d, at + 12),
            ascent_64: i32_at(d, at + 16),
            descent_64: i32_at(d, at + 20),
            underline_64: i32_at(d, at + 24),
            line_width_64: i32_at(d, at + 28),
            glyphs: u32_at(d, at + 32) as usize,
            masks: &d[masks_off..masks_off + masks_len],
        }
    }

    /// The style it was baked for.
    #[must_use]
    pub fn key(&self) -> StyleKey<'a> {
        StyleKey {
            family: self.family,
            weight: self.weight,
            italic: self.italic(),
            size_64: self.size_64,
        }
    }

    /// The family the style named, `""` for the default.
    #[must_use]
    pub fn family(&self) -> &'a str {
        self.family
    }

    /// The weight the style named.
    #[must_use]
    pub fn weight(&self) -> u16 {
        self.weight
    }

    /// Whether the style named italic.
    #[must_use]
    pub fn italic(&self) -> bool {
        self.flags & FACE_ITALIC != 0
    }

    /// Whether the slant was made by skewing an upright font.
    #[must_use]
    pub fn slanted(&self) -> bool {
        self.flags & FACE_SLANTED != 0
    }

    /// The pixel size in 1/64 pixel.
    #[must_use]
    pub fn size_64(&self) -> u32 {
        self.size_64
    }

    /// Above the baseline, in 1/64 pixel.
    #[must_use]
    pub fn ascent_64(&self) -> i32 {
        self.ascent_64
    }

    /// Below the baseline, in 1/64 pixel.
    #[must_use]
    pub fn descent_64(&self) -> i32 {
        self.descent_64
    }

    /// The underline's distance below the baseline, in 1/64 pixel.
    #[must_use]
    pub fn underline_64(&self) -> i32 {
        self.underline_64
    }

    /// The underline's and strike-out's thickness, in 1/64 pixel.
    #[must_use]
    pub fn line_width_64(&self) -> i32 {
        self.line_width_64
    }

    /// A line's height in whole pixels: ascent and descent, rounded up.
    #[must_use]
    pub fn line_height(&self) -> i32 {
        // Each is checked in `Bake::open`; summed wide all the same.
        ((i64::from(self.ascent_64) + i64::from(self.descent_64) + 63).div_euclid(64)) as i32
    }

    /// The form its masks are in.
    #[must_use]
    pub fn coverage(&self) -> Coverage {
        if self.flags & FACE_A4 != 0 {
            Coverage::A4
        } else {
            Coverage::A8
        }
    }

    /// How many characters were baked for its font.
    #[must_use]
    pub fn char_count(&self) -> u32 {
        self.char_count
    }

    /// The `i`th character baked, in code point order.
    #[must_use]
    pub fn char_at(&self, i: u32) -> Option<char> {
        (i < self.char_count)
            .then(|| char::from_u32(u32_at(self.data, self.chars + i as usize * 4)))
            .flatten()
    }

    /// Every character baked for its font, ascending.
    pub fn chars(&self) -> impl Iterator<Item = char> + '_ {
        (0..self.char_count).filter_map(|i| self.char_at(i))
    }

    /// The glyph index of `c`, `None` when it was not baked.
    #[must_use]
    pub fn index(&self, c: char) -> Option<u32> {
        let want = u32::from(c);
        let (mut lo, mut hi) = (0u32, self.char_count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let got = u32_at(self.data, self.chars + mid as usize * 4);
            match got.cmp(&want) {
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
                core::cmp::Ordering::Equal => return Some(mid),
            }
        }
        None
    }

    /// The index of the glyph drawn for a character that was not baked:
    /// the font's own replacement glyph (its `.notdef`).
    #[must_use]
    pub fn replacement(&self) -> u32 {
        self.char_count
    }

    /// Glyph `index`: a character's ([`Self::index`]) or the
    /// [`Self::replacement`]. Past those, the replacement.
    #[must_use]
    pub fn glyph(&self, index: u32) -> Glyph {
        let index = index.min(self.char_count) as usize;
        Glyph::read(self.data, self.glyphs + index * GLYPH_LEN)
    }

    /// Glyph `index`'s advance in font units, before any snapping: what the
    /// full engine's line breaker measures a line by. Past the characters,
    /// the replacement's.
    #[must_use]
    pub fn advance_units(&self, index: u32) -> u16 {
        let index = index.min(self.char_count) as usize;
        u16_at(self.data, self.advances + index * 2)
    }

    /// Kerning between glyphs `left` and `right`, in font units; 0 for a
    /// pair the font does not kern and for the replacement.
    #[must_use]
    pub fn kern_units(&self, left: u32, right: u32) -> i16 {
        if self.pair_count == 0 || left >= self.char_count || right >= self.char_count {
            return 0;
        }
        let want = (left, right);
        let (mut lo, mut hi) = (0u32, self.pair_count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let at = self.pairs + mid as usize * PAIR_LEN;
            let got = (
                u32::from(u16_at(self.data, at)),
                u32::from(u16_at(self.data, at + 2)),
            );
            match got.cmp(&want) {
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
                core::cmp::Ordering::Equal => return i16_at(self.data, at + 4),
            }
        }
        0
    }

    /// `units` font units at this size, in 1/16384 pixel (a 256th of the
    /// 1/64 pixel a layout counts in), rounded: the precision spacing is
    /// summed in before it is rounded to 1/64 pixel, so a kerning pair
    /// comes out as the full engine rounds it.
    #[must_use]
    pub fn units_q(&self, units: i32) -> i64 {
        // A size of `LARGEST_METRIC_64` times every unit an i32 holds
        // fills an i64 already, so the half is added to the remainder, not
        // to the product.
        let num = i64::from(units) * i64::from(self.size_64) * 256;
        let den = i64::from(self.units_per_em);
        num.div_euclid(den) + i64::from(2 * num.rem_euclid(den) >= den)
    }

    /// The coverage of glyph `index` ([`Self::glyph`]), rows from the top.
    /// Taken by index, so a mask is only ever read where this face put it.
    #[must_use]
    pub fn mask(&self, index: u32) -> &'a [u8] {
        let glyph = self.glyph(index);
        let start = glyph.mask_off as usize;
        &self.masks[start..start + glyph.mask_len(self.flags & FACE_A4 != 0)]
    }

    /// Bytes of its masks.
    #[must_use]
    pub fn masks_len(&self) -> usize {
        self.masks.len()
    }
}

/// One glyph of a face: its advance and where its coverage mask sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Glyph {
    /// The advance, already snapped as the full engine snaps it, in 1/64
    /// pixel; what kerning and spacing add comes on top.
    pub advance_64: u16,
    /// The mask's left edge from the pen, in pixels.
    pub left: i16,
    /// The mask's top edge above the baseline, in pixels.
    pub top: i16,
    /// The mask's width in pixels.
    pub width: u16,
    /// The mask's height in pixels.
    pub height: u16,
    /// Where the mask starts in its face's masks.
    pub mask_off: u32,
    /// The right edge of its outline's ink from the pen, in whole pixels
    /// rounded up as the full engine rounds it when it measures how far a
    /// line's last glyph reaches; [`NO_INK`] for a glyph without ink. The
    /// mask's own edge can lie a pixel or two inside it (a slanted face's
    /// outline is measured, not its coverage).
    pub ink_right: i16,
}

/// [`Glyph::ink_right`] of a glyph without ink.
pub const NO_INK: i16 = i16::MIN;

impl Glyph {
    pub(crate) fn read(data: &[u8], at: usize) -> Self {
        Self {
            advance_64: u16_at(data, at),
            left: i16_at(data, at + 2),
            top: i16_at(data, at + 4),
            width: u16_at(data, at + 6),
            height: u16_at(data, at + 8),
            mask_off: u32_at(data, at + 10),
            ink_right: i16_at(data, at + 14),
        }
    }

    /// Bytes of its mask in a face with A4 masks or not.
    #[must_use]
    pub fn mask_len(&self, a4: bool) -> usize {
        Coverage::from_a4(a4).row_len(self.width) * usize::from(self.height)
    }
}

/// How a mask holds coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Coverage {
    /// Four bits a pixel, two pixels a byte, the left one in the high
    /// nibble; a row is ⌈width/2⌉ bytes. Coverage is the nibble × 17.
    A4,
    /// A byte a pixel, 0 for none to 255 for full.
    A8,
}

impl Coverage {
    pub(crate) fn from_a4(a4: bool) -> Self {
        if a4 { Self::A4 } else { Self::A8 }
    }

    /// Bytes in a row `width` pixels wide.
    #[must_use]
    pub fn row_len(self, width: u16) -> usize {
        match self {
            Self::A4 => usize::from(width).div_ceil(2),
            Self::A8 => usize::from(width),
        }
    }
}

/// A glyph's coverage placed for drawing: what a renderer takes.
///
/// `x` and `y` are whole pixels from the layout's top left; the mask covers
/// `width` × `height` pixels from there. A renderer blends its colour into
/// each pixel by [`Mask::at`]'s coverage (0–255), clipping as it does
/// for any rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mask<'a> {
    /// Left edge, in pixels from the layout's left.
    pub x: i32,
    /// Top edge, in pixels from the layout's top.
    pub y: i32,
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// How `data` holds coverage.
    pub coverage: Coverage,
    /// `height` rows of [`Coverage::row_len`] bytes each.
    pub data: &'a [u8],
}

impl Mask<'_> {
    /// The coverage at (`x`, `y`) inside the mask, 0 to 255.
    #[must_use]
    pub fn at(&self, x: u16, y: u16) -> u8 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        let row = usize::from(y) * self.coverage.row_len(self.width);
        match self.coverage {
            Coverage::A8 => self.data[row + usize::from(x)],
            Coverage::A4 => {
                let byte = self.data[row + usize::from(x) / 2];
                let nibble = if x.is_multiple_of(2) {
                    byte >> 4
                } else {
                    byte & 0x0f
                };
                nibble * 17
            }
        }
    }
}
