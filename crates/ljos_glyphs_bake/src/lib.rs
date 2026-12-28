//! The baker of [`ljos_glyphs`]: what a program reaches, drawn at build
//! time.
//!
//! A [`Request`] names the characters and the text styles to bake. It is
//! made from the program's reach ([`Request::from_reach`]): the characters
//! its strings, translations and formatting write (the build's subsetting
//! rule, `ljos::build::Options::kept_characters`) and the styles its
//! `font` groups write (`Reach::text_styles`). A style set by a value
//! computed while the program runs cannot be baked, and is a
//! [`Diagnostic`] naming the file and line where it is written.
//!
//! [`bake`] then asks the full text engine (`ljos_text`) which glyph of
//! which font draws each character in each style, so a family's fallback,
//! a weight's face and a slant come out as the engine has them, and
//! measures each the way the engine does: the font's advance cut to 1/64
//! pixel through the same fixed-point steps, kerning in font units as the
//! engine's shaper applies it, and the face's ascent, descent and
//! underline from the engine's own metrics. Each glyph's outline is drawn
//! into coverage by a small rasterizer of its own (`raster`), with the
//! slant the engine would synthesize.
//!
//! What it leaves out, it says ([`Report`]): characters no font draws as
//! one glyph (they show as the replacement on the device, and are
//! counted), ligatures the engine would form (the device draws the letters
//! apart), and bold the engine would thicken from a lighter face (the bake
//! draws the face as it is: ship the weight).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ljos_compiler::reach::{DynamicKind, Reach, TextStyle as WrittenStyle};
use ljos_glyphs::write::{FaceIn, FontIn, GlyphIn, WriteError, write};
use ljos_glyphs::{Bake, Coverage, NO_INK};
use ljos_runtime::platform::Platform;
use ljos_text::{LayoutParams, TextEngine, TextStyle};
use skrifa::instance::{LocationRef, NormalizedCoord, Size};
use skrifa::outline::DrawSettings;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};

mod raster;

/// One text style to bake: a family, a weight, a slant and a pixel size.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Style {
    /// The family named, `""` for the program's default.
    pub family: String,
    /// The pixel size in 1/64 pixel; a whole number of pixels, as the
    /// runtime has every font size.
    pub size_64: u32,
    /// 1 to 1000, 400 normal and 700 bold.
    pub weight: u16,
    pub italic: bool,
}

impl Style {
    /// The style text has when its program names none: the default
    /// family at 9 points (12 pixels at the 96 dots an inch of a device
    /// that is not a Mac), normal weight, upright.
    #[must_use]
    pub fn default_style() -> Self {
        let px = Platform::Other
            .pixels(Platform::Other.default_point_size())
            .round();
        Self {
            family: String::new(),
            size_64: px as u32 * 64,
            weight: 400,
            italic: false,
        }
    }

    fn text_style(&self) -> TextStyle {
        TextStyle {
            family: self.family.as_str().into(),
            pixel_size: self.size_64 as f32 / 64.0,
            weight: f32::from(self.weight),
            italic: self.italic,
            ..TextStyle::default()
        }
    }
}

impl fmt::Display for Style {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let family = if self.family.is_empty() {
            "the default family"
        } else {
            &self.family
        };
        write!(
            f,
            "{family} {} px, weight {}{}",
            self.size_64 / 64,
            self.weight,
            if self.italic { ", italic" } else { "" }
        )
    }
}

/// What to bake.
#[derive(Debug, Clone)]
pub struct Request {
    /// The characters, in every style.
    pub characters: BTreeSet<char>,
    pub styles: BTreeSet<Style>,
    /// How many bits of coverage a pixel keeps.
    pub coverage: Coverage,
    /// Font files the program brings, besides the ones the engine bundles.
    pub fonts: Vec<Vec<u8>>,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            characters: BTreeSet::new(),
            styles: BTreeSet::from([Style::default_style()]),
            coverage: Coverage::A4,
            fonts: Vec::new(),
        }
    }
}

/// How serious a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The bake would draw what the program shows wrongly.
    Error,
    /// The bake draws it, though not as the full engine would.
    Warning,
}

/// Something a bake cannot do as asked, and where the program asks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// The file, as the reach names it; none for what has no place.
    pub file: Option<String>,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl Diagnostic {
    fn warning(message: String) -> Self {
        Self {
            severity: Severity::Warning,
            file: None,
            line: 0,
            column: 0,
            message,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        if let Some(file) = &self.file {
            write!(f, "{file}:{}:{}: ", self.line, self.column)?;
        }
        write!(f, "{level}: {}", self.message)
    }
}

/// The largest size, in whole pixels, a bake draws a face at: its masks
/// are at most 65535 pixels a side.
pub const LARGEST_SIZE: u32 = u16::MAX as u32;

/// The pixel size, in 1/64 pixel, a written style draws at: the runtime
/// keeps a pixel size in whole pixels (`font.pixelSize` is an int), turns
/// a point size into pixels and rounds that, and takes the default where
/// neither is above zero. A size larger than a bake draws is an error
/// naming it.
fn size_of(style: &WrittenStyle) -> Result<u32, String> {
    if let Some(px) = style.pixel_size.filter(|&px| px > 0) {
        if px > LARGEST_SIZE {
            return Err(format!("{px} px"));
        }
        return Ok(px * 64);
    }
    if let Some(pt) = style.point_size {
        let px = Platform::Other.pixels(pt.get()).round().max(1.0);
        if px > f64::from(LARGEST_SIZE) {
            return Err(format!("{} pt", pt.get()));
        }
        return Ok(px as u32 * 64);
    }
    Ok(Style::default_style().size_64)
}

impl Request {
    /// What a program reaches: `characters` (the build's kept set: what its
    /// strings, catalogues and formatting write) in the default style and
    /// in every style it writes, and `more` styles named by hand.
    ///
    /// A style a value computed while the program runs sets is an error
    /// naming where it is written, or, when `more` names styles, a
    /// warning: the author has said which to bake.
    #[must_use]
    pub fn from_reach(
        reach: &Reach,
        characters: BTreeSet<char>,
        more: &[Style],
    ) -> (Self, Vec<Diagnostic>) {
        let mut request = Self {
            characters,
            ..Self::default()
        };
        let mut diagnostics = Vec::new();
        for written in &reach.text_styles {
            let size_64 = match size_of(written) {
                Ok(size_64) => size_64,
                Err(size) => {
                    diagnostics.push(Diagnostic::warning(format!(
                        "a font size of {size} is larger than a glyph bake draws \
                         ({LARGEST_SIZE} px at most): it is not baked"
                    )));
                    continue;
                }
            };
            request.styles.insert(Style {
                family: written.family.clone().unwrap_or_default(),
                size_64,
                weight: written.weight,
                italic: written.italic,
            });
        }
        request.styles.extend(more.iter().cloned());
        let severity = if more.is_empty() {
            Severity::Error
        } else {
            Severity::Warning
        };
        for d in &reach.dynamic {
            if d.kind != DynamicKind::TextStyle {
                continue;
            }
            diagnostics.push(Diagnostic {
                severity,
                file: Some(d.file.clone()),
                line: d.line,
                column: d.column,
                message: if more.is_empty() {
                    "a font computed while the program runs: the glyph bake cannot know \
                     its size, weight or family. Write each value out (`big ? 20 : 14`), \
                     or name the styles to bake (`--style 20:700`, or `Device::with_style` \
                     in a build script)"
                        .into()
                } else {
                    "a font computed while the program runs: baked only as the styles \
                     named by hand"
                        .into()
                },
            });
        }
        (request, diagnostics)
    }
}

/// What one face of a bake holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceReport {
    pub style: Style,
    /// The font it is drawn from: its family as the font names it.
    pub font: String,
    pub glyphs: usize,
    /// Its masks as baked, after glyphs with the same ink share one.
    pub mask_bytes: usize,
    /// What its masks would take at four bits a pixel and at eight.
    pub mask_bytes_a4: usize,
    pub mask_bytes_a8: usize,
}

/// What a bake holds and what it left out.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub faces: Vec<FaceReport>,
    /// Bytes of the whole bake, and what it would take at four bits a
    /// pixel and at eight.
    pub bytes: usize,
    pub bytes_a4: usize,
    pub bytes_a8: usize,
    /// Characters asked for that no font draws as one glyph, in some
    /// style: shown as the replacement on the device, and counted.
    pub unbaked: BTreeSet<char>,
    /// Pairs the full engine draws as one glyph and the bake as two.
    pub ligatures: BTreeSet<(char, char)>,
    /// Kerning pairs baked, over every font.
    pub kerning_pairs: usize,
    pub diagnostics: Vec<Diagnostic>,
}

/// A bake and what it holds.
#[derive(Debug, Clone)]
pub struct Baked {
    /// The blob [`ljos_glyphs::Bake::open`] reads.
    pub bytes: Vec<u8>,
    pub report: Report,
}

/// Why nothing could be baked.
#[derive(Debug, thiserror::Error)]
pub enum BakeError {
    /// A font the program brings could not be read.
    #[error("font {index}: {source}")]
    Font {
        index: usize,
        #[source]
        source: ljos_text::FontError,
    },
    /// A font the engine chose could not be read for its outlines.
    #[error("font of {style}: {message}")]
    Outline { style: String, message: String },
    #[error(transparent)]
    Write(#[from] WriteError),
}

/// A font file, as the engine handed it out, and its index in a
/// collection.
#[derive(Clone)]
struct Source {
    data: std::sync::Arc<[u8]>,
    index: u32,
}

impl fmt::Debug for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Source")
            .field("bytes", &self.data.len())
            .field("index", &self.index)
            .finish()
    }
}

impl Source {
    fn font(&self) -> Result<FontRef<'_>, String> {
        FontRef::from_index(&self.data, self.index).map_err(|e| e.to_string())
    }
}

/// The font of a character the engine draws nothing for (a direction
/// mark): it is baked with no ink and no advance.
const NOTHING: usize = usize::MAX;

/// Which glyph the engine draws a character with, in one style.
#[derive(Debug, Clone)]
struct Probe {
    font: usize,
    glyph: u32,
    coords: Vec<i16>,
    embolden: bool,
    skew: f32,
    /// The engine gives it no advance (a direction mark).
    zero: bool,
    /// Its ink's right edge as the engine measures it ([`ink_right`]).
    ink_right: i16,
}

/// The fonts the engine handed out, each once.
#[derive(Debug, Default)]
struct Sources {
    list: Vec<Source>,
    by_address: BTreeMap<(usize, usize, u32), usize>,
}

impl Sources {
    fn add(&mut self, data: &[u8], index: u32) -> usize {
        let key = (data.as_ptr() as usize, data.len(), index);
        *self.by_address.entry(key).or_insert_with(|| {
            self.list.push(Source {
                data: data.into(),
                index,
            });
            self.list.len() - 1
        })
    }
}

/// What the engine draws `c` with in `style`; `None` when it is not one
/// glyph of a font that has it, or one the engine draws as a picture (a
/// colour bitmap or colour layers), which a mask of coverage cannot hold.
fn probe(
    engine: &mut TextEngine,
    sources: &mut Sources,
    c: char,
    style: &TextStyle,
) -> Option<Probe> {
    let layout = engine.layout(&c.to_string(), style, &LayoutParams::default());
    let mut found = None;
    if layout.advance == 0.0
        && layout
            .lines
            .iter()
            .all(|l| l.runs.iter().all(|r| r.glyphs.glyphs.is_empty()))
    {
        return Some(Probe {
            font: NOTHING,
            glyph: 0,
            coords: Vec::new(),
            embolden: false,
            skew: 0.0,
            zero: true,
            ink_right: NO_INK,
        });
    }
    for line in &layout.lines {
        for run in &line.runs {
            for g in &run.glyphs.glyphs {
                if found.is_some() || g.id == 0 || drawn_as_picture(&run.glyphs, g.id) {
                    return None;
                }
                let font = sources.add(run.glyphs.font.data.as_ref(), run.glyphs.font.index);
                found = Some(Probe {
                    font,
                    glyph: g.id,
                    coords: run.glyphs.normalized_coords.clone(),
                    embolden: run.glyphs.embolden,
                    skew: run.glyphs.skew,
                    zero: layout.advance == 0.0,
                    ink_right: ink_right(&run.glyphs, g.id),
                });
            }
        }
    }
    found
}

/// Whether the engine draws `glyph` of `run`'s font in its own colours.
fn drawn_as_picture(run: &ljos_render::GlyphRun, glyph: u32) -> bool {
    let mut one = run.clone();
    one.glyphs.truncate(1);
    let Some(g) = one.glyphs.first_mut() else {
        return false;
    };
    g.id = glyph;
    ljos_render::run_has_color_glyphs(&one)
}

/// The right edge of `glyph`'s ink drawn as `run` draws its glyphs, from
/// the pen, in whole pixels: the outline's edge on a 1/64 pixel grid,
/// rounded up, as the full engine measures how far a line's last glyph
/// reaches past its advance. [`NO_INK`] for a glyph without ink.
fn ink_right(run: &ljos_render::GlyphRun, glyph: u32) -> i16 {
    let mut one = run.clone();
    one.glyphs.truncate(1);
    let Some(g) = one.glyphs.first_mut() else {
        return NO_INK;
    };
    (g.id, g.x, g.y) = (glyph, 0.0, 0.0);
    one.baseline = 0.0;
    // The outline, not the ink smoothing adds, as the engine measures.
    one.smoothing = false;
    ljos_render::glyph_ink_bounds(&one)
        .first()
        .copied()
        .flatten()
        .map_or(NO_INK, |ink| {
            ((ink.x1 * 64.0).round() / 64.0)
                .ceil()
                .clamp(f64::from(i16::MIN + 1), f64::from(i16::MAX)) as i16
        })
}

/// The engine's scale, a 16.16 number of 1/64 pixels per font unit,
/// rounded (`ljos_text`'s `snap.rs`).
fn scale(size: f64, units_per_em: f64) -> f64 {
    (size * 64.0 * 65536.0 / units_per_em).round()
}

/// A font's own advance at a [`scale`], in whole 1/64 pixels: rounded to
/// 16.16 pixels, then cut, as the engine has it.
fn nominal_at(units: f64, scale: f64) -> f64 {
    let linear = (units.round() * scale / 64.0).round();
    (linear / 1024.0).floor()
}

fn location(coords: &[i16]) -> Vec<NormalizedCoord> {
    coords
        .iter()
        .map(|&c| NormalizedCoord::from_bits(c))
        .collect()
}

/// A glyph's advance in its font's units, at its variation.
fn advance_units(font: &FontRef<'_>, glyph: u32, coords: &[NormalizedCoord]) -> f32 {
    font.glyph_metrics(Size::unscaled(), LocationRef::new(coords))
        .advance_width(GlyphId::new(glyph))
        .unwrap_or(0.0)
}

fn units_per_em(font: &FontRef<'_>) -> u16 {
    font.head().map_or(1000, |h| h.units_per_em())
}

/// `glyph` of `source` drawn at `size_64`, slanted by `skew`.
fn draw(
    source: &Source,
    glyph: u32,
    coords: &[i16],
    size_64: u32,
    skew: f32,
) -> Result<raster::Drawn, String> {
    let font = source.font()?;
    let coords = location(coords);
    let Some(outline) = font.outline_glyphs().get(GlyphId::new(glyph)) else {
        return Ok(raster::Drawn::default());
    };
    let mut lines = raster::Lines::new(skew);
    let settings =
        DrawSettings::unhinted(Size::new(size_64 as f32 / 64.0), LocationRef::new(&coords));
    outline
        .draw(settings, &mut lines)
        .map_err(|e| e.to_string())?;
    lines
        .fill()
        .ok_or_else(|| format!("glyph {glyph} is larger than a bake measures"))
}

/// The record of a glyph drawn, refused where its advance or its mask's
/// place does not fit the bake's fields.
fn glyph_in(drawn: raster::Drawn, advance_64: f64, ink_right: i16) -> Result<GlyphIn, String> {
    let large = || "a glyph is larger than a bake measures".to_owned();
    Ok(GlyphIn {
        advance_64: (0.0..=f64::from(u16::MAX))
            .contains(&advance_64)
            .then_some(advance_64 as u16)
            .ok_or_else(|| {
                format!("an advance of {advance_64}/64 px is larger than a bake holds")
            })?,
        ink_right,
        left: i16::try_from(drawn.left).map_err(|_| large())?,
        top: i16::try_from(drawn.top).map_err(|_| large())?,
        width: u16::try_from(drawn.width).map_err(|_| large())?,
        height: u16::try_from(drawn.height).map_err(|_| large())?,
        coverage: drawn.coverage,
    })
}

/// What the shaper does with every two characters of a face.
struct Kerning {
    /// The indices of two characters and the kerning between them in
    /// font units, for every pair it moves apart or together.
    pairs: Vec<(u16, u16, i16)>,
    /// The pairs it draws as one glyph, which a baked layout cannot.
    ligatures: Vec<(char, char)>,
}

/// Kerning between every two of `chars` (all drawn by `source` with no
/// variation), in font units, as the engine's shaper applies it; and the
/// pairs it draws as one glyph.
fn kerning(source: &Source, chars: &[(char, u32)]) -> Result<Kerning, String> {
    let face =
        harfrust::FontRef::from_index(&source.data, source.index).map_err(|e| format!("{e:?}"))?;
    let font = source.font()?;
    let data = harfrust::ShaperData::new(&face);
    let shaper = data.shaper(&face).build();
    let plan = harfrust::ShapePlan::new(
        &shaper,
        harfrust::Direction::LeftToRight,
        Some(harfrust::script::LATIN),
        None,
        &[],
    );
    let mut pairs = Vec::new();
    let mut ligatures = Vec::new();
    let mut buffer = harfrust::UnicodeBuffer::new();
    for (li, &(left, left_glyph)) in chars.iter().enumerate() {
        let own = advance_units(&font, left_glyph, &[]).round() as i32;
        for (ri, &(right, right_glyph)) in chars.iter().enumerate() {
            buffer.clear();
            buffer.add(left, 0);
            buffer.add(right, 1);
            buffer.set_direction(harfrust::Direction::LeftToRight);
            buffer.set_script(harfrust::script::LATIN);
            let options = harfrust::ShapeOptions::new()
                .plan(Some(&plan))
                .features(&[]);
            let output = shaper.shape(buffer, options);
            let infos = output.glyph_infos();
            let at = output.glyph_positions();
            if infos.len() != 2
                || infos[0].glyph_id != left_glyph
                || infos[1].glyph_id != right_glyph
            {
                if infos.len() == 1 {
                    ligatures.push((left, right));
                }
            } else {
                let kern = at[0].x_advance - own;
                if kern != 0 {
                    pairs.push((li as u16, ri as u16, kern.clamp(-32768, 32767) as i16));
                }
            }
            buffer = output.clear();
        }
    }
    Ok(Kerning { pairs, ligatures })
}

/// Characters a layout never looks a glyph up for: it breaks lines at
/// them itself.
fn never_drawn(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Families the engine resolves without having a font of that name.
fn generic(family: &str) -> bool {
    family.is_empty()
        || [
            "sans-serif",
            "serif",
            "monospace",
            "system-ui",
            "sans serif",
        ]
        .iter()
        .any(|g| family.eq_ignore_ascii_case(g))
}

/// Bake `request`.
///
/// # Errors
///
/// When a font the request brings, or one the engine chose, cannot be
/// read, or the bake would not fit its format.
pub fn bake(request: &Request) -> Result<Baked, BakeError> {
    let mut engine = TextEngine::new();
    for (index, bytes) in request.fonts.iter().enumerate() {
        engine
            .register_font(bytes.clone())
            .map_err(|source| BakeError::Font { index, source })?;
    }
    let mut report = Report::default();
    let mut sources = Sources::default();

    // One font record for each family, weight and slant: every size of it
    // shares its characters, advances and kerning.
    let mut groups: BTreeMap<(String, u16, bool), Vec<&Style>> = BTreeMap::new();
    for style in &request.styles {
        groups
            .entry((style.family.clone(), style.weight, style.italic))
            .or_default()
            .push(style);
    }
    let chars: Vec<char> = request
        .characters
        .iter()
        .copied()
        .filter(|&c| !never_drawn(c))
        .collect();

    let mut fonts = Vec::new();
    let mut faces = Vec::new();
    let mut names = Vec::new();
    for ((family, _, _), sizes) in &groups {
        if !generic(family) && !engine.has_family(family) {
            report.diagnostics.push(Diagnostic::warning(format!(
                "no font of the family \"{family}\": its text is baked in the family the \
                 engine falls back to. Bring the font with the program"
            )));
        }
        let first = sizes[0];
        let style = first.text_style();
        let mut baked: Vec<(char, Probe)> = Vec::new();
        for &c in &chars {
            match probe(&mut engine, &mut sources, c, &style) {
                Some(p) => baked.push((c, p)),
                None => {
                    report.unbaked.insert(c);
                }
            }
        }
        // The font that draws the most characters is the group's own: its
        // units are the record's, its .notdef the replacement, and only
        // its pairs kern, as only glyphs of one run kern in the engine.
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        for (_, p) in baked.iter().filter(|(_, p)| p.font != NOTHING) {
            *count.entry(p.font).or_default() += 1;
        }
        let primary = count
            .iter()
            .max_by_key(|&(font, n)| (*n, std::cmp::Reverse(*font)))
            .map(|(font, _)| *font);
        let primary = match primary {
            Some(p) => p,
            None => {
                let p = probe(&mut engine, &mut sources, 'x', &style).ok_or_else(|| {
                    BakeError::Outline {
                        style: first.to_string(),
                        message: "the engine draws no glyph in it".into(),
                    }
                })?;
                p.font
            }
        };
        let outline_error = |message: String| BakeError::Outline {
            style: first.to_string(),
            message,
        };
        // Its own handle: the engine is asked again below, which may add
        // fonts to `sources`.
        let primary_source = sources.list[primary].clone();
        let primary_font = primary_source.font().map_err(outline_error)?;
        let upem = units_per_em(&primary_font);
        let attributes = primary_font.attributes();
        let mut record = FontIn {
            units_per_em: upem,
            weight: attributes.weight.value().round().clamp(1.0, 1000.0) as u16,
            italic: attributes.style != skrifa::attribute::Style::Normal,
            ..FontIn::default()
        };
        for (c, p) in &baked {
            record.chars.push(*c);
            let units = if p.zero || p.font == NOTHING {
                0
            } else {
                let font = sources.list[p.font].font().map_err(outline_error)?;
                let own = advance_units(&font, p.glyph, &location(&p.coords));
                let theirs = units_per_em(&font);
                (f64::from(own) * f64::from(upem) / f64::from(theirs)).round() as u16
            };
            record.advances.push(units);
        }
        record
            .advances
            .push(advance_units(&primary_font, 0, &[]).round() as u16);
        let kernable: Vec<(char, u32)> = baked
            .iter()
            .filter(|(_, p)| p.font == primary && p.coords.is_empty() && !p.zero)
            .map(|(c, p)| (*c, p.glyph))
            .collect();
        let kerned: BTreeMap<char, u16> = kernable
            .iter()
            .filter_map(|(c, _)| record.chars.binary_search(c).ok().map(|i| (*c, i as u16)))
            .collect();
        let Kerning { pairs, ligatures } =
            kerning(&primary_source, &kernable).map_err(outline_error)?;
        // Kerning was found between `kernable`'s indexes: the record's are
        // over every baked character.
        record.kerning = pairs
            .into_iter()
            .map(|(l, r, k)| {
                (
                    kerned[&kernable[l as usize].0],
                    kerned[&kernable[r as usize].0],
                    k,
                )
            })
            .collect();
        record.kerning.sort_unstable();
        report.kerning_pairs += record.kerning.len();
        report.ligatures.extend(ligatures);

        let font_index = fonts.len();
        for size in sizes {
            let style = size.text_style();
            let metrics = engine.font_metrics(&style);
            let to_64 = |v: f64| (v * 64.0).round() as i32;
            let mut face = FaceIn {
                font: font_index as u16,
                family: family.clone(),
                weight: size.weight,
                italic: size.italic,
                slanted: false,
                a4: request.coverage == Coverage::A4,
                size_64: size.size_64,
                ascent_64: to_64(metrics.ascent),
                descent_64: to_64(metrics.descent),
                underline_64: to_64(metrics.underline_position),
                line_width_64: to_64(metrics.line_width),
                glyphs: Vec::with_capacity(baked.len() + 1),
            };
            let px = f64::from(size.size_64) / 64.0;
            let mut emboldened = false;
            for (c, first_probe) in &baked {
                // The engine chooses fonts by style, not size: the probe at
                // the group's first size holds at every one, but its
                // synthesis is checked again.
                let p = if *size == first {
                    first_probe.clone()
                } else {
                    probe(&mut engine, &mut sources, *c, &style)
                        .unwrap_or_else(|| first_probe.clone())
                };
                if first_probe.font == NOTHING {
                    face.glyphs.push(GlyphIn {
                        ink_right: NO_INK,
                        ..GlyphIn::default()
                    });
                    continue;
                }
                emboldened |= p.embolden;
                face.slanted |= p.skew != 0.0;
                let source = &sources.list[first_probe.font];
                let advance_64 = if p.zero {
                    0.0
                } else {
                    let font = source.font().map_err(outline_error)?;
                    let units =
                        advance_units(&font, first_probe.glyph, &location(&first_probe.coords));
                    nominal_at(f64::from(units), scale(px, f64::from(units_per_em(&font))))
                };
                let drawn = draw(
                    source,
                    first_probe.glyph,
                    &first_probe.coords,
                    size.size_64,
                    p.skew,
                )
                .map_err(outline_error)?;
                face.glyphs
                    .push(glyph_in(drawn, advance_64, p.ink_right).map_err(outline_error)?);
            }
            let notdef_units = advance_units(&primary_font, 0, &[]);
            let replacement =
                draw(&primary_source, 0, &[], size.size_64, 0.0).map_err(outline_error)?;
            // The engine never draws it, so its mask's edge is its ink's.
            let edge = if replacement.width == 0 {
                NO_INK
            } else {
                i64::from(replacement.left)
                    .saturating_add(i64::from(replacement.width))
                    .clamp(i64::from(i16::MIN + 1), i64::from(i16::MAX)) as i16
            };
            face.glyphs.push(
                glyph_in(
                    replacement,
                    nominal_at(f64::from(notdef_units), scale(px, f64::from(upem))),
                    edge,
                )
                .map_err(outline_error)?,
            );
            if emboldened {
                report.diagnostics.push(Diagnostic::warning(format!(
                    "{size}: the engine thickens a lighter face for this weight, and the bake \
                     draws that face as it is. Bring a font of the weight"
                )));
            }
            names.push((
                (*size).clone(),
                primary_font
                    .localized_strings(skrifa::string::StringId::FAMILY_NAME)
                    .english_or_first()
                    .map(|s| s.to_string())
                    .unwrap_or_default(),
            ));
            faces.push(face);
        }
        fonts.push(record);
    }

    let bytes = write(&fonts, &faces)?;
    let other = |a4: bool| -> Result<Vec<u8>, WriteError> {
        let faces: Vec<FaceIn> = faces.iter().map(|f| FaceIn { a4, ..f.clone() }).collect();
        write(&fonts, &faces)
    };
    let (a4, a8) = (other(true)?, other(false)?);
    let open =
        |b: &[u8]| Bake::open(b).map(|b| b.faces().map(|f| f.masks_len()).collect::<Vec<_>>());
    let (masks, masks_a4, masks_a8) = (
        open(&bytes).unwrap_or_default(),
        open(&a4).unwrap_or_default(),
        open(&a8).unwrap_or_default(),
    );
    for (i, (style, font)) in names.into_iter().enumerate() {
        report.faces.push(FaceReport {
            style,
            font,
            glyphs: faces[i].glyphs.len(),
            mask_bytes: masks.get(i).copied().unwrap_or(0),
            mask_bytes_a4: masks_a4.get(i).copied().unwrap_or(0),
            mask_bytes_a8: masks_a8.get(i).copied().unwrap_or(0),
        });
    }
    report.bytes = bytes.len();
    report.bytes_a4 = a4.len();
    report.bytes_a8 = a8.len();
    if !report.unbaked.is_empty() {
        let list: String = report
            .unbaked
            .iter()
            .map(|c| format!(" U+{:04X}", u32::from(*c)))
            .collect();
        report.diagnostics.push(Diagnostic::warning(format!(
            "{} characters are drawn by no font as one glyph and show as the replacement:{list}",
            report.unbaked.len()
        )));
    }
    Ok(Baked { bytes, report })
}
