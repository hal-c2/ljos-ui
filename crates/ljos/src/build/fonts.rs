//! An application's own font cut down to the glyphs its program draws
//! (docs/research/14-tree-shaking.md S8): what `--subset-font` does to an
//! icon font, which is often hundreds of kilobytes for the dozen icons a
//! program shows.
//!
//! Only TrueType outlines (`glyf`) are cut, and the glyph ids stay as they
//! are: a glyph nothing draws keeps its place with no outline, so every
//! table that names glyphs by id (metrics, kerning, positioning) stays
//! right without being read. The character map is written again with only
//! the characters kept, so a character left out falls back to another
//! face, as it would in a font that never had it. A font whose glyphs the
//! text path may reach by other means than its characters (substitution,
//! colour layers, variations) or whose outlines are not TrueType is kept
//! whole, and the build's report says why.

use std::collections::{BTreeMap, BTreeSet};

use ljos_engine::MapSource;

use super::reach::{self, DynamicKind, Reach};

/// Why a font is kept whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Whole {
    /// A collection of fonts (`.ttc`).
    Collection,
    /// Packed as WOFF or WOFF2: cutting it would mean unpacking it.
    Packed,
    /// Its outlines are PostScript (`CFF `), not TrueType.
    PostScript,
    /// The text path may reach glyphs other than by their characters: by
    /// substitution (`GSUB`, `morx`), as colour layers or pictures (`COLR`,
    /// `CBDT`, `sbix`, `SVG `), or by variation (`fvar`, `gvar`). The
    /// table's tag.
    Reaches(&'static str),
    /// It maps no Unicode character (a symbol font's own encoding).
    NoUnicode,
    /// A table it needs is missing or cut short.
    Damaged,
    /// The program makes a character from its number while it runs
    /// (`String.fromCodePoint`), so any glyph may be drawn.
    Computed,
}

impl Whole {
    /// Why, as a build's report says it.
    pub fn why(self) -> &'static str {
        match self {
            Whole::Collection => "it is a collection",
            Whole::Packed => "it is packed as WOFF",
            Whole::PostScript => "its outlines are PostScript",
            Whole::Reaches("GSUB" | "morx" | "mort") => "it substitutes glyphs",
            Whole::Reaches("fvar" | "gvar") => "it is variable",
            Whole::Reaches(_) => "it has colour glyphs",
            Whole::NoUnicode => "it maps no Unicode characters",
            Whole::Damaged => "it could not be read",
            Whole::Computed => "a character is made from its number while the program runs",
        }
    }
}

/// A font cut down: its bytes, and how many of its glyphs kept an outline.
#[derive(Clone, Debug)]
pub struct Cut {
    pub bytes: Vec<u8>,
    pub kept: usize,
    pub glyphs: usize,
}

/// Tables whose presence means a glyph may be drawn that no character
/// maps to.
const REACHING: [&str; 9] = [
    "GSUB", "morx", "mort", "COLR", "CBDT", "sbix", "SVG ", "fvar", "gvar",
];

/// Tables the cut font leaves out: a signature over the old bytes is no
/// signature over the new.
const DROPPED: [&[u8; 4]; 1] = [b"DSIG"];

/// The flags of a composite glyph's component (OpenType, `glyf`).
const ARG_1_AND_2_ARE_WORDS: u16 = 0x0001;
const WE_HAVE_A_SCALE: u16 = 0x0008;
const MORE_COMPONENTS: u16 = 0x0020;
const WE_HAVE_AN_X_AND_Y_SCALE: u16 = 0x0040;
const WE_HAVE_A_TWO_BY_TWO: u16 = 0x0080;

/// What `head.checkSumAdjustment` is taken from (OpenType, `head`).
const CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// A font table: its tag and its bytes.
type Table<'a> = ([u8; 4], &'a [u8]);

/// The font's tables, by tag, in the order its directory lists them.
fn tables(font: &[u8]) -> Result<Vec<Table<'_>>, Whole> {
    match font.get(..4) {
        Some(b"ttcf") => return Err(Whole::Collection),
        Some(b"wOFF" | b"wOF2") => return Err(Whole::Packed),
        Some(b"OTTO") => return Err(Whole::PostScript),
        Some(b"\0\x01\0\0" | b"true") => {}
        _ => return Err(Whole::Damaged),
    }
    let count = usize::from(u16_at(font, 4).ok_or(Whole::Damaged)?);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let at = 12 + i * 16;
        let tag: [u8; 4] = font
            .get(at..at + 4)
            .and_then(|tag| tag.try_into().ok())
            .ok_or(Whole::Damaged)?;
        let offset = u32_at(font, at + 8).ok_or(Whole::Damaged)? as usize;
        let length = u32_at(font, at + 12).ok_or(Whole::Damaged)? as usize;
        let data = offset
            .checked_add(length)
            .and_then(|end| font.get(offset..end))
            .ok_or(Whole::Damaged)?;
        out.push((tag, data));
    }
    Ok(out)
}

/// `font` with outlines only for the glyphs `characters` map to, the
/// glyphs those are built of and the glyph drawn for a missing character
/// (glyph 0); or why it is kept whole.
pub fn cut(font: &[u8], characters: &BTreeSet<char>) -> Result<Cut, Whole> {
    let tables = tables(font)?;
    let table = |tag: &[u8]| {
        tables
            .iter()
            .find(|(t, _)| t.as_slice() == tag)
            .map(|(_, data)| *data)
    };
    if let Some(&tag) = REACHING.iter().find(|tag| table(tag.as_bytes()).is_some()) {
        return Err(Whole::Reaches(tag));
    }
    if table(b"CFF ").is_some() || table(b"CFF2").is_some() {
        return Err(Whole::PostScript);
    }
    let (Some(head), Some(maxp), Some(loca), Some(glyf), Some(cmap)) = (
        table(b"head"),
        table(b"maxp"),
        table(b"loca"),
        table(b"glyf"),
        table(b"cmap"),
    ) else {
        return Err(Whole::Damaged);
    };
    let glyphs = usize::from(u16_at(maxp, 4).ok_or(Whole::Damaged)?);
    let long = u16_at(head, 50).ok_or(Whole::Damaged)? != 0;
    let offsets: Vec<usize> = (0..=glyphs)
        .map(|g| {
            if long {
                u32_at(loca, g * 4).map(|o| o as usize)
            } else {
                u16_at(loca, g * 2).map(|o| usize::from(o) * 2)
            }
        })
        .collect::<Option<_>>()
        .ok_or(Whole::Damaged)?;
    let outline = |g: usize| -> Result<&[u8], Whole> {
        let (start, end) = (offsets[g], offsets[g + 1]);
        if start > end {
            return Err(Whole::Damaged);
        }
        glyf.get(start..end).ok_or(Whole::Damaged)
    };

    let map = unicode_map(cmap, characters, glyphs)?;
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    // Glyph 0 is what a font draws for a character it does not map.
    let mut todo: Vec<usize> = std::iter::once(0)
        .chain(map.values().map(|&g| usize::from(g)))
        .collect();
    while let Some(g) = todo.pop() {
        if !kept.insert(g) {
            continue;
        }
        for part in components(outline(g)?)? {
            if part < glyphs && !kept.contains(&part) {
                todo.push(part);
            }
        }
    }

    // Each outline starts on four bytes, which suits either form of
    // `loca`: the short form counts in twos.
    let mut new_glyf = Vec::new();
    let mut new_offsets = Vec::with_capacity(glyphs + 1);
    for g in 0..glyphs {
        new_offsets.push(new_glyf.len());
        if kept.contains(&g) {
            new_glyf.extend_from_slice(outline(g)?);
            while new_glyf.len() % 4 != 0 {
                new_glyf.push(0);
            }
        }
    }
    new_offsets.push(new_glyf.len());
    let short = !long && new_glyf.len() / 2 <= usize::from(u16::MAX);
    let mut new_loca = Vec::with_capacity((glyphs + 1) * if short { 2 } else { 4 });
    for offset in &new_offsets {
        if short {
            new_loca.extend_from_slice(&u16::try_from(offset / 2).unwrap_or(0).to_be_bytes());
        } else {
            let offset = u32::try_from(*offset).map_err(|_| Whole::Damaged)?;
            new_loca.extend_from_slice(&offset.to_be_bytes());
        }
    }
    let mut new_head = head.to_vec();
    if new_head.len() < 54 {
        return Err(Whole::Damaged);
    }
    new_head[8..12].copy_from_slice(&[0; 4]);
    new_head[50..52].copy_from_slice(&u16::from(!short).to_be_bytes());

    let mut out: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(tables.len());
    for (tag, data) in &tables {
        if DROPPED.contains(&tag) {
            continue;
        }
        let data = match tag {
            b"glyf" => new_glyf.clone(),
            b"loca" => new_loca.clone(),
            b"head" => new_head.clone(),
            b"cmap" => character_map(&map),
            _ => data.to_vec(),
        };
        out.push((*tag, data));
    }
    let version: [u8; 4] = font[..4].try_into().map_err(|_| Whole::Damaged)?;
    Ok(Cut {
        bytes: write(version, out),
        kept: kept.len(),
        glyphs,
    })
}

/// Of `characters`, those the font's Unicode character maps map, with
/// their glyphs. The full repertoire's map wins over the BMP's, which
/// wins over Unicode's older platform.
fn unicode_map(
    cmap: &[u8],
    characters: &BTreeSet<char>,
    glyphs: usize,
) -> Result<BTreeMap<u32, u16>, Whole> {
    let count = usize::from(u16_at(cmap, 2).ok_or(Whole::Damaged)?);
    let mut subtables: Vec<(u8, usize)> = Vec::new();
    for i in 0..count {
        let at = 4 + i * 8;
        let platform = u16_at(cmap, at).ok_or(Whole::Damaged)?;
        let encoding = u16_at(cmap, at + 2).ok_or(Whole::Damaged)?;
        let offset = u32_at(cmap, at + 4).ok_or(Whole::Damaged)? as usize;
        let rank = match (platform, encoding) {
            (3, 10) => 0,
            (0, 4 | 6) => 1,
            (3, 1) => 2,
            (0, _) => 3,
            _ => continue,
        };
        subtables.push((rank, offset));
    }
    if subtables.is_empty() {
        return Err(Whole::NoUnicode);
    }
    subtables.sort_unstable();
    let mut map = BTreeMap::new();
    for &c in characters {
        let c = u32::from(c);
        for &(_, offset) in &subtables {
            let Some(table) = cmap.get(offset..) else {
                return Err(Whole::Damaged);
            };
            if let Some(g) = glyph_of(table, c).filter(|&g| g != 0 && usize::from(g) < glyphs) {
                map.insert(c, g);
                break;
            }
        }
    }
    Ok(map)
}

/// The glyph a character map subtable maps `c` to, if any.
fn glyph_of(table: &[u8], c: u32) -> Option<u16> {
    match u16_at(table, 0)? {
        0 => {
            let at = 6 + usize::try_from(c).ok().filter(|&c| c < 256)?;
            table.get(at).map(|&g| u16::from(g))
        }
        4 => {
            let c = u16::try_from(c).ok()?;
            let segments = usize::from(u16_at(table, 6)? / 2);
            let ends = 14;
            let starts = ends + segments * 2 + 2;
            let deltas = starts + segments * 2;
            let ranges = deltas + segments * 2;
            for i in 0..segments {
                if u16_at(table, ends + i * 2)? < c {
                    continue;
                }
                let start = u16_at(table, starts + i * 2)?;
                if start > c {
                    return None;
                }
                let delta = u16_at(table, deltas + i * 2)?;
                let range = usize::from(u16_at(table, ranges + i * 2)?);
                if range == 0 {
                    return Some(c.wrapping_add(delta));
                }
                let at = ranges + i * 2 + range + usize::from(c - start) * 2;
                let g = u16_at(table, at)?;
                return (g != 0).then(|| g.wrapping_add(delta));
            }
            None
        }
        6 => {
            let first = u32::from(u16_at(table, 6)?);
            let count = u32::from(u16_at(table, 8)?);
            let index = c.checked_sub(first).filter(|&i| i < count)?;
            u16_at(table, 10 + index as usize * 2)
        }
        format @ (12 | 13) => {
            let groups = u32_at(table, 12)? as usize;
            for i in 0..groups {
                let at = 16 + i * 12;
                let start = u32_at(table, at)?;
                let end = u32_at(table, at + 4)?;
                let glyph = u32_at(table, at + 8)?;
                if (start..=end).contains(&c) {
                    // Format 13 maps a whole run to one glyph (a last
                    // resort font's).
                    let glyph = if format == 12 {
                        glyph.checked_add(c - start)?
                    } else {
                        glyph
                    };
                    return u16::try_from(glyph).ok();
                }
            }
            None
        }
        _ => None,
    }
}

/// The glyphs a composite glyph is built of; none of a simple one.
fn components(outline: &[u8]) -> Result<Vec<usize>, Whole> {
    let mut out = Vec::new();
    // A simple glyph counts its contours; a composite one says -1.
    if outline.is_empty() || u16_at(outline, 0).ok_or(Whole::Damaged)? & 0x8000 == 0 {
        return Ok(out);
    }
    let mut at = 10;
    loop {
        let flags = u16_at(outline, at).ok_or(Whole::Damaged)?;
        out.push(usize::from(u16_at(outline, at + 2).ok_or(Whole::Damaged)?));
        at += 4;
        at += if flags & ARG_1_AND_2_ARE_WORDS != 0 {
            4
        } else {
            2
        };
        at += if flags & WE_HAVE_A_SCALE != 0 {
            2
        } else if flags & WE_HAVE_AN_X_AND_Y_SCALE != 0 {
            4
        } else if flags & WE_HAVE_A_TWO_BY_TWO != 0 {
            8
        } else {
            0
        };
        if flags & MORE_COMPONENTS == 0 {
            return Ok(out);
        }
    }
}

/// A character map of `map` alone: one subtable of format 12, which
/// holds any character, under both Unicode's platform and Windows'
/// full repertoire.
fn character_map(map: &BTreeMap<u32, u16>) -> Vec<u8> {
    let groups = runs(map);
    let length = 16 + groups.len() * 12;
    let mut out = Vec::with_capacity(20 + length);
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&2u16.to_be_bytes());
    // The records are sorted by platform, then encoding; both name the
    // one subtable, which starts after them.
    for (platform, encoding) in [(0u16, 4u16), (3, 10)] {
        out.extend_from_slice(&platform.to_be_bytes());
        out.extend_from_slice(&encoding.to_be_bytes());
        out.extend_from_slice(&20u32.to_be_bytes());
    }
    out.extend_from_slice(&12u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&u32::try_from(length).unwrap_or(u32::MAX).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(
        &u32::try_from(groups.len())
            .unwrap_or(u32::MAX)
            .to_be_bytes(),
    );
    for (start, end, glyph) in groups {
        out.extend_from_slice(&start.to_be_bytes());
        out.extend_from_slice(&end.to_be_bytes());
        out.extend_from_slice(&glyph.to_be_bytes());
    }
    out
}

/// `map` as runs of characters whose glyphs follow on as they do: the
/// first character, the last, and the first's glyph.
fn runs(map: &BTreeMap<u32, u16>) -> Vec<(u32, u32, u32)> {
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for (&c, &g) in map {
        let g = u32::from(g);
        match groups.last_mut() {
            Some((start, end, first)) if *end + 1 == c && *first + (c - *start) == g => *end = c,
            _ => groups.push((c, c, g)),
        }
    }
    groups
}

/// The sum of `data` as big-endian words, the last padded with zeros.
fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, word| {
        let mut padded = [0u8; 4];
        padded[..word.len()].copy_from_slice(word);
        sum.wrapping_add(u32::from_be_bytes(padded))
    })
}

/// A font of `tables` with the outline format `version`: the directory
/// sorted by tag, each table on four bytes, and the checksums the format
/// asks for. `head`'s `checkSumAdjustment` must be zero when handed in.
fn write(version: [u8; 4], mut tables: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    tables.sort_by_key(|table| table.0);
    let count = u16::try_from(tables.len()).unwrap_or(u16::MAX);
    let power = if count == 0 {
        0
    } else {
        15 - count.leading_zeros() as u16
    };
    let search = (1u16 << power) * 16;
    let mut out = Vec::new();
    out.extend_from_slice(&version);
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&search.to_be_bytes());
    out.extend_from_slice(&power.to_be_bytes());
    out.extend_from_slice(&(count * 16).saturating_sub(search).to_be_bytes());
    let mut offset = 12 + tables.len() * 16;
    let mut head = None;
    for (tag, data) in &tables {
        if tag == b"head" {
            head = Some(offset);
        }
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(data).to_be_bytes());
        out.extend_from_slice(&u32::try_from(offset).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    if let Some(head) = head {
        let adjustment = CHECKSUM_MAGIC.wrapping_sub(checksum(&out));
        out[head + 8..head + 12].copy_from_slice(&adjustment.to_be_bytes());
    }
    out
}

/// What a build did to the fonts it was told to cut (`--subset-font`,
/// [`Options::subsetting_font`](super::Options::subsetting_font)).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Fonts {
    /// By key (`fonts/icons.ttf`), each font cut: how many of its glyphs
    /// kept an outline, of how many.
    pub cut: BTreeMap<String, (usize, usize)>,
    /// By key, each font told to be cut that is kept whole, and why.
    pub whole: BTreeMap<String, String>,
}

impl Fonts {
    /// The line a build's report says it in: `subsets no fonts`, or
    /// `subsets fonts/icons.ttf (14 of 2234 glyphs), keeps fonts/emoji.ttf
    /// whole (it has colour glyphs)`.
    pub fn line(&self) -> String {
        let mut said: Vec<String> = self
            .cut
            .iter()
            .map(|(key, (kept, glyphs))| format!("subsets {key} ({kept} of {glyphs} glyphs)"))
            .collect();
        said.extend(
            self.whole
                .iter()
                .map(|(key, why)| format!("keeps {key} whole ({why})")),
        );
        if said.is_empty() {
            "subsets no fonts".to_owned()
        } else {
            said.join(", ")
        }
    }
}

/// The characters a cut font keeps besides those `reach` writes out:
/// printable ASCII, the spaces and signs the locales write numbers and
/// dates with, and an elided text's ellipsis, which the program writes
/// while it runs, and `more` (the texts of the catalogues the pack
/// carries). The text of a data file the program reads (a JSON model of
/// icon code points) is not among them: a font it draws in is not one to
/// name to `--subset-font`.
pub(super) fn kept_characters(
    reach: &Reach,
    more: impl IntoIterator<Item = char>,
) -> BTreeSet<char> {
    reach
        .characters
        .chars()
        .chain(' '..='~')
        .chain(WRITTEN_WHILE_RUNNING)
        .chain(more)
        .collect()
}

/// The no-break and narrow no-break spaces, the minus sign and the
/// direction marks number formatting writes (`ljos_i18n::number`), and
/// the ellipsis of an elided text (`ljos_text::elide`).
const WRITTEN_WHILE_RUNNING: [char; 6] = [
    '\u{a0}', '\u{202f}', '\u{2212}', '\u{200e}', '\u{200f}', '\u{2026}',
];

/// Cuts the fonts `source` carries that one of `patterns` names to the
/// characters `reach` writes out, those of `more` and those every
/// program formats ([`kept_characters`]), and says what it did. A font is
/// kept whole when the program makes a character from its number while
/// it runs: which glyph it draws cannot be read.
pub(super) fn subset(
    source: &mut MapSource,
    patterns: &[String],
    reach: &Reach,
    more: impl IntoIterator<Item = char>,
) -> Fonts {
    let mut fonts = Fonts::default();
    let named: Vec<String> = source
        .resources()
        .map(|(key, _)| key)
        .filter(|key| {
            reach::is_font_file(key) && patterns.iter().any(|pattern| reach::matches(pattern, key))
        })
        .map(str::to_owned)
        .collect();
    if named.is_empty() {
        return fonts;
    }
    if let Some(computed) = reach
        .dynamic
        .iter()
        .find(|dynamic| dynamic.kind == DynamicKind::Glyph)
    {
        let at = if computed.line == 0 {
            computed.file.clone()
        } else {
            format!("{}:{}", computed.file, computed.line)
        };
        for key in named {
            fonts
                .whole
                .insert(key, format!("{} ({at})", Whole::Computed.why()));
        }
        return fonts;
    }
    let characters = kept_characters(reach, more);
    for key in named {
        let Some(bytes) = source.resource(&key).map(|bytes| bytes.to_vec()) else {
            continue;
        };
        match cut(&bytes, &characters) {
            Ok(Cut {
                bytes: smaller,
                kept,
                glyphs,
            }) => {
                // A font whose every glyph is kept is no smaller cut: the
                // file stays as it was written.
                if kept < glyphs {
                    source.insert_resource(key.clone(), smaller);
                }
                fonts.cut.insert(key, (kept, glyphs));
            }
            Err(why) => {
                fonts.whole.insert(key, why.why().to_owned());
            }
        }
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::{DrawSettings, OutlinePen};
    use skrifa::{FontRef, GlyphId, MetadataProvider};

    /// Counts what drawing an outline does.
    #[derive(Default)]
    struct Count(usize);

    impl OutlinePen for Count {
        fn move_to(&mut self, _: f32, _: f32) {
            self.0 += 1;
        }
        fn line_to(&mut self, _: f32, _: f32) {
            self.0 += 1;
        }
        fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
            self.0 += 1;
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
            self.0 += 1;
        }
        fn close(&mut self) {
            self.0 += 1;
        }
    }

    /// How much drawing glyph `g` of `font` does: none for a glyph with no
    /// outline.
    fn drawn(font: &FontRef<'_>, g: u32) -> usize {
        let Some(outline) = font.outline_glyphs().get(GlyphId::new(g)) else {
            return 0;
        };
        let mut pen = Count::default();
        outline
            .draw(
                DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                &mut pen,
            )
            .expect("the outline draws");
        pen.0
    }

    fn be16(out: &mut Vec<u8>, values: &[u16]) {
        for value in values {
            out.extend_from_slice(&value.to_be_bytes());
        }
    }

    /// A triangle from `x`.
    fn triangle(x: u16) -> Vec<u8> {
        let mut out = Vec::new();
        // One contour of three points, its box, no instructions, each
        // point on the curve with both coordinates as words, then the
        // coordinates as steps from the last.
        be16(&mut out, &[1, x, 0, x + 100, 100, 2, 0]);
        out.extend_from_slice(&[1, 1, 1]);
        be16(&mut out, &[x, 100, 0u16.wrapping_sub(50)]);
        be16(&mut out, &[0, 0, 100]);
        out
    }

    /// Glyph `a` with glyph `b` above it.
    fn composite(a: u16, b: u16) -> Vec<u8> {
        const XY_VALUES: u16 = 0x0002;
        let mut out = Vec::new();
        be16(&mut out, &[0xffff, 0, 0, 300, 300]);
        be16(
            &mut out,
            &[ARG_1_AND_2_ARE_WORDS | XY_VALUES | MORE_COMPONENTS, a, 0, 0],
        );
        be16(&mut out, &[ARG_1_AND_2_ARE_WORDS | XY_VALUES, b, 0, 150]);
        out
    }

    /// A font of five glyphs: 0 the missing character's, `A` and `B`
    /// triangles, `C` the two of them, `D` a triangle of its own. The
    /// character map is of format 4 under Windows' BMP, as an older
    /// font's is; `extra` are tables it has besides.
    fn font(extra: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let glyphs = [
            triangle(0),
            triangle(10),
            triangle(20),
            composite(1, 2),
            triangle(30),
        ];
        let mut glyf = Vec::new();
        let mut loca = Vec::new();
        for glyph in &glyphs {
            loca.extend_from_slice(&u32::try_from(glyf.len()).unwrap().to_be_bytes());
            glyf.extend_from_slice(glyph);
            glyf.resize(glyf.len().next_multiple_of(4), 0);
        }
        loca.extend_from_slice(&u32::try_from(glyf.len()).unwrap().to_be_bytes());
        let mut head = vec![0u8; 54];
        head[..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        head[12..16].copy_from_slice(&0x5F0F_3CF5u32.to_be_bytes());
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        head[50..52].copy_from_slice(&1u16.to_be_bytes());
        // Version 1, which a font of TrueType outlines has: its limits
        // are this font's.
        let mut maxp = Vec::new();
        maxp.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        be16(&mut maxp, &[5, 3, 1, 6, 2, 2, 0, 0, 0, 0, 0, 0, 2, 1]);
        let mut hhea = vec![0u8; 36];
        hhea[..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        hhea[34..36].copy_from_slice(&5u16.to_be_bytes());
        let mut hmtx = Vec::new();
        for _ in 0..5 {
            be16(&mut hmtx, &[500, 0]);
        }
        // `A` to `D` are glyphs 1 to 4, then the segment every format 4
        // map ends with.
        let mut cmap = Vec::new();
        be16(&mut cmap, &[0, 1, 3, 1]);
        cmap.extend_from_slice(&12u32.to_be_bytes());
        be16(&mut cmap, &[4, 32, 0, 4, 4, 1, 0]);
        be16(&mut cmap, &[68, 0xffff, 0, 65, 0xffff]);
        be16(&mut cmap, &[1u16.wrapping_sub(65), 1, 0, 0]);
        let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"hhea", hhea),
            (*b"hmtx", hmtx),
            (*b"cmap", cmap),
            (*b"loca", loca),
            (*b"glyf", glyf),
            (*b"DSIG", vec![0, 0, 0, 1, 0, 0, 0, 0]),
        ];
        tables.extend(extra.iter().map(|(tag, data)| (**tag, data.to_vec())));
        write(*b"\0\x01\0\0", tables)
    }

    fn chars(text: &str) -> BTreeSet<char> {
        text.chars().collect()
    }

    #[test]
    fn a_font_cut_to_a_character_keeps_its_glyph_and_those_it_is_built_of() {
        let whole = font(&[]);
        let cut = cut(&whole, &chars("C")).expect("the font is cut");
        assert_eq!((cut.kept, cut.glyphs), (4, 5));
        assert!(cut.bytes.len() < whole.len());

        let font = FontRef::new(&cut.bytes).expect("the cut font reads");
        let map = font.charmap();
        assert_eq!(map.map('C'), Some(GlyphId::new(3)));
        // Glyphs 1 and 2 are drawn as parts of `C`, not for their own
        // characters, which fall back to another face.
        assert_eq!(map.map('A'), None);
        assert_eq!(map.map('D'), None);
        assert!(drawn(&font, 0) > 0, "the missing character's glyph stays");
        assert!(drawn(&font, 3) > 0, "`C` draws its two parts");
        assert_eq!(drawn(&font, 4), 0, "`D` is left out");
    }

    #[test]
    fn a_cut_font_keeps_its_glyph_ids_and_drops_its_signature() {
        let whole = font(&[]);
        let cut = cut(&whole, &chars("D")).expect("the font is cut");
        let font = FontRef::new(&cut.bytes).expect("the cut font reads");
        assert_eq!(font.charmap().map('D'), Some(GlyphId::new(4)));
        assert_eq!(drawn(&font, 1), 0);
        assert!(
            tables(&cut.bytes)
                .unwrap()
                .iter()
                .all(|(tag, _)| tag != b"DSIG")
        );
    }

    #[test]
    fn a_cut_font_sums_to_the_magic_number_as_its_format_asks() {
        let cut = cut(&font(&[]), &chars("AB")).expect("the font is cut");
        assert_eq!(checksum(&cut.bytes), CHECKSUM_MAGIC);
        for (tag, data) in tables(&cut.bytes).unwrap() {
            let mut data = data.to_vec();
            if &tag == b"head" {
                data[8..12].copy_from_slice(&[0; 4]);
            }
            let at = (0..)
                .map(|i| 12 + i * 16)
                .find(|&at| cut.bytes[at..at + 4] == tag)
                .unwrap();
            assert_eq!(u32_at(&cut.bytes, at + 4), Some(checksum(&data)));
        }
    }

    #[test]
    fn a_font_whose_glyphs_are_reached_other_than_by_character_is_kept_whole() {
        let gsub = font(&[(b"GSUB", &[0, 1, 0, 0])]);
        assert!(matches!(
            cut(&gsub, &chars("A")),
            Err(Whole::Reaches("GSUB"))
        ));
        assert_eq!(Whole::Reaches("GSUB").why(), "it substitutes glyphs");
        let colour = include_bytes!("../../../../features/text/fonts/LjosColrTest-Regular.ttf");
        assert_eq!(
            cut(colour, &chars("A")).unwrap_err().why(),
            "it has colour glyphs"
        );
        let woff = include_bytes!("../../../../features/text/fonts/LjosSymbolsTest-Regular.woff");
        assert!(matches!(cut(woff, &chars("A")), Err(Whole::Packed)));
        assert!(matches!(
            cut(b"not a font", &chars("A")),
            Err(Whole::Damaged)
        ));
    }

    #[test]
    fn a_font_with_short_offsets_reads_after_its_cut() {
        let noto = include_bytes!("../../../../features/text/fonts/NotoSerifTest-Regular.ttf");
        let before = FontRef::new(noto).expect("the font reads");
        let (c, g) = before
            .charmap()
            .mappings()
            .find(|(_, g)| *g != GlyphId::NOTDEF)
            .expect("the font maps a character");
        let c = char::from_u32(c).expect("a character");
        let cut = cut(noto, &BTreeSet::from([c])).expect("the font is cut");
        let after = FontRef::new(&cut.bytes).expect("the cut font reads");
        assert_eq!(after.charmap().map(c), Some(g));
        assert_eq!(drawn(&after, g.to_u32()), drawn(&before, g.to_u32()));
    }

    #[test]
    fn a_report_says_what_was_cut_and_what_was_kept_whole() {
        assert_eq!(Fonts::default().line(), "subsets no fonts");
        let fonts = Fonts {
            cut: BTreeMap::from([("fonts/icons.ttf".to_owned(), (14, 2234))]),
            whole: BTreeMap::from([(
                "fonts/emoji.ttf".to_owned(),
                "it has colour glyphs".to_owned(),
            )]),
        };
        assert_eq!(
            fonts.line(),
            "subsets fonts/icons.ttf (14 of 2234 glyphs), keeps fonts/emoji.ttf whole (it has colour glyphs)"
        );
    }
}
