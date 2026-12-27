//! The dynamic [`Value`] every property, argument and binding result goes
//! through (ARCHITECTURE.md §6.1), with ECMAScript coercions.
//!
//! # Layout
//!
//! `Value` is 16 bytes: a tag plus an 8-byte payload. Payloads that would
//! not fit inline are shared behind an `Arc` (`Point`, `Size`, `Rect`,
//! `Font`, `Vector4d`, `Quaternion`, `List`, `Map`); they are immutable, so a
//! clone is a reference-count bump and a write builds a new one, which is
//! what QML's value-type write-back does anyway. The two small vectors are
//! single precision and fit beside the tag. Strings are [`Atom`]s (8 bytes, see
//! [`crate::atom`]). `Value` is `Send + Sync` so services can ship values in
//! messages; `Object` and `Js` ids only mean something on the engine's
//! thread.
//!
//! # Equality
//!
//! - [`Value::strict_equals`] is JS `===`: NaN is unequal to itself, `+0`
//!   equals `-0`, `Int` and `Real` compare as numbers, lists, maps and JS
//!   handles compare by identity. Value types (`color`, `point`, `url`, …) compare
//!   by value with their own kind only, so `url === string` is false.
//! - `PartialEq` (`==` in Rust) is the reactive graph's change detection.
//!   It differs from `===` in one place: NaN equals NaN, so writing NaN
//!   twice does not notify twice. `+0`/`-0` are equal, as Qt's `double`
//!   comparison has them.

#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use ljos_runtime::{Platform, pixels_to_points, points_to_pixels};

use crate::atom::Atom;
use crate::family_list::FamilyList;
use crate::ids::ObjectId;
use crate::number::{number_to_string, string_to_number};
use crate::types::{TypeTag, string_to_int, variant_to_int};
use crate::value_types::{IntPoint, Quaternion, Vector2d, Vector3d, Vector4d, font_text, named};

/// A colour with 16 bits per channel, **not premultiplied**.
///
/// QML colours are straight alpha (`Qt.rgba(1, 0, 0, 0.5)` reads back as
/// red at half alpha); premultiplication happens at paint time. Sixteen
/// bits per channel matches QColor's precision, so values set from floats
/// read back the way Qt reads them, and four `u16`s fit `Value`'s payload.
///
/// A colour may also be invalid: one that was never given ([`Color::INVALID`],
/// what a declared `property color` starts as, and what `""` makes). It
/// still has channels, as in Qt (black, opaque, unless an alpha was set on
/// it), so it reads and prints as those, but `valid` is false, it equals no
/// valid colour, and it paints as its channels do, as in qml6.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Color {
    pub r: u16,
    pub g: u16,
    pub b: u16,
    pub a: u16,
    invalid: bool,
    unwritten: Unwritten,
}

/// Whether a declared `color` or `font` property still holds what it
/// started with: qml6 tells any write to it as a change, even of a value
/// equal to it ([`Value::change_equals`]). No part of the value: it equals,
/// and hashes, as if it were not there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unwritten(bool);

impl PartialEq for Unwritten {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Unwritten {}

impl core::hash::Hash for Unwritten {
    fn hash<H: core::hash::Hasher>(&self, _: &mut H) {}
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba16(0, 0, 0, 0);
    /// The colour that was not given.
    pub const INVALID: Color = Color {
        invalid: true,
        ..Color::rgba16(0, 0, 0, 65535)
    };
    /// What a declared `property color` starts as: [`Color::INVALID`], and
    /// equal to it, but any colour written to it is a change.
    pub const UNWRITTEN: Color = Color {
        unwritten: Unwritten(true),
        ..Color::INVALID
    };
    pub const BLACK: Color = Color::from_rgba8(0, 0, 0, 255);
    pub const WHITE: Color = Color::from_rgba8(255, 255, 255, 255);

    /// From 16-bit channels.
    pub const fn rgba16(r: u16, g: u16, b: u16, a: u16) -> Self {
        Color {
            r,
            g,
            b,
            a,
            invalid: false,
            unwritten: Unwritten(false),
        }
    }

    /// False for a colour that was not given ([`Color::INVALID`]).
    pub const fn is_valid(self) -> bool {
        !self.invalid
    }

    /// This colour as one written to a property ([`Color::UNWRITTEN`]).
    pub const fn written(self) -> Self {
        Color {
            unwritten: Unwritten(false),
            ..self
        }
    }

    /// The same channels, invalid: what Qt makes of an invalid colour
    /// given a new alpha.
    pub const fn invalidated(self) -> Self {
        Color {
            invalid: true,
            ..self
        }
    }

    /// The same channels, valid: what an invalid colour paints (black,
    /// unless an alpha was set on it), and what Qt keeps where a property
    /// holds plain channels, as Text's colours do.
    pub const fn painted(self) -> Self {
        Color {
            invalid: false,
            ..self
        }
    }

    /// From 8-bit channels (`#rrggbb`). Each byte is replicated into 16 bits
    /// so 255 maps to 65535.
    pub const fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        const fn w(c: u8) -> u16 {
            (c as u16) * 257
        }
        Color::rgba16(w(r), w(g), w(b), w(a))
    }

    /// From float channels in `0.0..=1.0` (`Qt.rgba`); out-of-range values
    /// are clamped.
    ///
    /// The rounding is done in single precision, as Qt does it, so a number
    /// such as 0.9271 lands on the same sixteen bits as there.
    pub fn from_rgba_f(r: f64, g: f64, b: f64, a: f64) -> Self {
        fn w(c: f64) -> u16 {
            let c = if c.is_nan() { 0.0 } else { c.clamp(0.0, 1.0) };
            (c as f32 * 65535.0).round() as u16
        }
        Color::rgba16(w(r), w(g), w(b), w(a))
    }

    /// The 8-bit channels, rounded.
    pub fn to_rgba8(self) -> [u8; 4] {
        fn n(c: u16) -> u8 {
            ((u32::from(c) * 255 + 32767) / 65535) as u8
        }
        [n(self.r), n(self.g), n(self.b), n(self.a)]
    }

    /// Float channels in `0.0..=1.0`.
    pub fn to_rgba_f(self) -> [f64; 4] {
        let f = |c: u16| f64::from(c) / 65535.0;
        [f(self.r), f(self.g), f(self.b), f(self.a)]
    }

    /// Parses the colour text QML reads (see [`ljos_ir::color::parse`]):
    /// `#rrggbb`, `#aarrggbb` (alpha first, as QML writes it), the other hex
    /// forms, and the CSS/SVG colour keywords.
    pub fn parse(s: &str) -> Option<Color> {
        ljos_ir::color::parse(s).map(|[r, g, b, a]| Color::rgba16(r, g, b, a))
    }
}

/// `Qt.lighter` and `Qt.darker` step for step, for what shades a colour
/// natively as a script would (a style's shades of its palette).
impl Color {
    /// Lighter by `percent` (150 is half as light again); below 100 it is
    /// darker. What does not fit in the value comes off the saturation.
    pub fn lighter(self, percent: f64) -> Color {
        // A NaN is no factor either.
        if percent.is_nan() || percent <= 0.0 || !self.is_valid() {
            return self;
        }
        if percent < 100.0 {
            return self.darker((10000.0 / percent).trunc());
        }
        let [h, mut s, mut v] = self.hsv16();
        v = (v * percent / 100.0).trunc();
        if v > U16 {
            s = (s - (v - U16)).max(0.0);
            v = U16;
        }
        self.with_hsv16(h, s, v)
    }

    /// Darker by `percent` (200 is half the value); below 100 it is lighter.
    pub fn darker(self, percent: f64) -> Color {
        if percent.is_nan() || percent <= 0.0 || !self.is_valid() {
            return self;
        }
        if percent < 100.0 {
            return self.lighter((10000.0 / percent).trunc());
        }
        let [h, s, v] = self.hsv16();
        self.with_hsv16(h, s, (v * 100.0 / percent).trunc())
    }

    /// The hue as a member has it (`hsvHue`, the same as `hslHue`), a turn
    /// being 1 and a grey having -1, with the greatest and the least of the
    /// channels.
    fn hue(self) -> (f64, f64, f64) {
        let [r, g, b] = [self.r, self.g, self.b].map(f64::from);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let hue = if delta == 0.0 {
            -1.0
        } else {
            let mut h = if r == max {
                (g - b) / delta
            } else if g == max {
                2.0 + (b - r) / delta
            } else {
                4.0 + (r - g) / delta
            };
            h *= 60.0;
            if h < 0.0 {
                h += 360.0;
            }
            single((round(h * 100.0) % 36000.0) / 36000.0)
        };
        (hue, max, min)
    }

    /// `hsvHue`, `hsvSaturation` and `hsvValue`: fractions in single
    /// precision, the hue of a grey -1, and all of them 0 for a colour that
    /// was not given. The colour a script holds has the same (`FACE` of
    /// `ljos_js::color`).
    pub fn hsv(self) -> [f64; 3] {
        if !self.is_valid() {
            return [0.0; 3];
        }
        let (hue, max, min) = self.hue();
        let saturation = if max == min {
            0.0
        } else {
            single(round((max - min) / max * U16) / U16)
        };
        [hue, saturation, single(max / U16)]
    }

    /// `hslHue`, `hslSaturation` and `hslLightness`, as [`Color::hsv`] has
    /// the others.
    pub fn hsl(self) -> [f64; 3] {
        if !self.is_valid() {
            return [0.0; 3];
        }
        let (hue, max, min) = self.hue();
        let sum = max + min;
        let saturation = if max == min {
            0.0
        } else {
            let most = if sum <= U16 { sum } else { 2.0 * U16 - sum };
            single(round((max - min) / most * U16) / U16)
        };
        [hue, saturation, single(round(sum / 2.0) / U16)]
    }

    /// The hue in hundredths of a degree (0 for a grey), and the saturation
    /// and value in 16 bits, as the colour's members have them.
    pub fn hsv16(self) -> [f64; 3] {
        let [h, s, v] = self.hsv();
        [
            if h < 0.0 { 0.0 } else { round(h * 36000.0) },
            round(s * U16),
            round(v * U16),
        ]
    }

    /// The colour of a hue, saturation and value as [`Color::hsv16`] gives
    /// them, with this colour's alpha.
    pub fn with_hsv16(self, hue: f64, sat: f64, val: f64) -> Color {
        let h = single(hue / 6000.0);
        let i = h.floor();
        let f = single(h - i);
        let s = single(sat / U16);
        let v = single(val / U16);
        let ch = |x: f64| round(single(single(v * x) * U16));
        let p = ch(single(1.0 - s));
        let q = ch(single(1.0 - single(s * f)));
        let t = ch(single(1.0 - single(s * single(1.0 - f))));
        let a = round(single(f64::from(self.a) / U16) * U16);
        let (r, g, b) = match i as i64 {
            0 => (val, t, p),
            1 => (q, val, p),
            2 => (p, val, t),
            3 => (p, q, val),
            4 => (t, p, val),
            _ => (val, p, q),
        };
        let c16 = |n: f64| n.clamp(0.0, U16) as u16;
        Color::rgba16(c16(r), c16(g), c16(b), c16(a))
    }
}

const U16: f64 = 65535.0;

/// To single precision and back, as `Math.fround`.
fn single(x: f64) -> f64 {
    f64::from(x as f32)
}

/// `Math.round` of a number that is not negative: a half goes up.
fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

impl fmt::Display for Color {
    /// `#rrggbb`, or `#aarrggbb` when not opaque: what QML prints for a
    /// colour converted to a string.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b, a] = self.to_rgba8();
        if a == 255 {
            write!(f, "#{r:02x}{g:02x}{b:02x}")
        } else {
            write!(f, "#{a:02x}{r:02x}{g:02x}{b:02x}")
        }
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.invalid {
            write!(f, "Color(invalid {self})")
        } else {
            write!(f, "Color({self})")
        }
    }
}

/// `point` value type.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// `size` value type.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// `rect` value type.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `font` value type. Unset sizes are `-1`, as in QML.
///
/// The default is the application font, as in Qt: the desktop's when the
/// host read one ([`Font::set_application_font`]), else the platform's
/// default family at its default point size ([`Font::DEFAULT_FAMILY`],
/// [`Font::DEFAULT_POINT_SIZE`]). The fields are what was asked for;
/// [`Font::read_pixel_size`] and [`Font::read_point_size`] are what a
/// script reads, each size in both units.
///
/// This is the value, not a loaded face: `ljos_text` resolves it to a font
/// handle at layout time.
///
/// Two fonts are equal when they name the same families
/// ([`Font::family_list`]) and every other field is equal: a family
/// written alone over a list of one name is the font that names it.
#[derive(Clone, Debug)]
pub struct Font {
    /// The first of the font's families ([`Font::families`]). Writing it
    /// alone leaves the ones after it; [`Font::set_family`] is what QML's
    /// `font.family` does, and makes it the only one. How the font names
    /// its families is [`Font::family_list`].
    pub family: Atom,
    pub point_size: f64,
    pub pixel_size: i32,
    /// CSS-style weight, 100..=900; 400 is normal, 700 bold.
    pub weight: i32,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    pub letter_spacing: f64,
    pub word_spacing: f64,
    /// `Font.MixedCase` (0), `AllUppercase`, `AllLowercase`, `SmallCaps` or
    /// `Capitalize`: the letters the text is drawn in ([`Font::drawn`]).
    pub capitalization: i32,
    /// `Font.PreferDefaultHinting` (0) and the others. Kept; glyphs are
    /// hinted as the rasterizer does it.
    pub hinting_preference: i32,
    /// Ours, not Qt's: whether the text grows with the system's text size
    /// (`Qt.styleHints.accessibility.fontScale`). The sizes above stay as
    /// written either way; the scale is applied where text is laid out.
    pub scale_with_system: bool,
    /// `font.styleName`: kept as written. Faces are picked by weight and
    /// italic, so a style name changes nothing that is drawn.
    pub style_name: Atom,
    /// `font.overline`: a line above the text.
    pub overline: bool,
    /// `font.kerning`, `font.preferShaping`, `font.contextFontMerging` and
    /// `font.preferTypoLineMetrics`: kept and read back. Text is always
    /// kerned and shaped by the text stack, so these change nothing drawn.
    pub kerning: bool,
    pub prefer_shaping: bool,
    pub context_font_merging: bool,
    pub prefer_typo_line_metrics: bool,
    /// The families after the first, `font.features` and
    /// `font.variableAxes` ([`Font::fallback_families`], [`Font::features`],
    /// [`Font::variable_axes`]).
    pub rare: FontRare,
    /// Set on what a declared `property font` starts as ([`Color::UNWRITTEN`]).
    pub unwritten: Unwritten,
}

impl PartialEq for Font {
    fn eq(&self, other: &Self) -> bool {
        // Named in full, so that a field added to the font is compared.
        let Font {
            family: _,
            point_size,
            pixel_size,
            weight,
            italic,
            underline,
            strikeout,
            letter_spacing,
            word_spacing,
            capitalization,
            hinting_preference,
            scale_with_system,
            style_name,
            overline,
            kerning,
            prefer_shaping,
            context_font_merging,
            prefer_typo_line_metrics,
            rare: _,
            unwritten,
        } = self;
        self.same_families_and_maps(other)
            && *point_size == other.point_size
            && *pixel_size == other.pixel_size
            && *weight == other.weight
            && *italic == other.italic
            && *underline == other.underline
            && *strikeout == other.strikeout
            && *letter_spacing == other.letter_spacing
            && *word_spacing == other.word_spacing
            && *capitalization == other.capitalization
            && *hinting_preference == other.hinting_preference
            && *scale_with_system == other.scale_with_system
            && *style_name == other.style_name
            && *overline == other.overline
            && *kerning == other.kerning
            && *prefer_shaping == other.prefer_shaping
            && *context_font_merging == other.context_font_merging
            && *prefer_typo_line_metrics == other.prefer_typo_line_metrics
            && *unwritten == other.unwritten
    }
}

/// What few fonts set, held apart from what every font has: a font that
/// sets none of it keeps one empty pointer, 8 bytes where it would keep 48,
/// and every text, control and font property holds a font. Read and written
/// through [`Font`]'s methods, which keep it empty when nothing in it is
/// set, so two fonts that set none of it are equal.
///
/// It does not compare: what its list of families means depends on
/// [`Font::family`], which may be written alone, so fonts compare through
/// [`Font::fallback_families`].
#[derive(Clone, Debug, Default)]
pub struct FontRare(Option<Arc<Rare>>);

#[derive(Clone, Debug, PartialEq)]
struct Rare {
    /// The families after [`Font::family`], each tried for a character the
    /// ones before it lack (`QFont::setFamilies`).
    fallback_families: Option<Arc<[Atom]>>,
    /// The JS maps as assigned (`Undefined` when never), kept and read
    /// back.
    features: Value,
    variable_axes: Value,
}

impl Rare {
    const NONE: Rare = Rare {
        fallback_families: None,
        features: Value::Undefined,
        variable_axes: Value::Undefined,
    };
}

/// What a host set with [`Font::set_application_font`]: the part of a font
/// a desktop names, which unlike a whole `Font` may be shared by threads.
#[derive(Clone)]
struct ApplicationFont {
    family: Atom,
    fallback_families: Option<Arc<[Atom]>>,
    point_size: f64,
    pixel_size: i32,
    weight: i32,
    italic: bool,
    style_name: Atom,
}

static APPLICATION_FONT: ljos_runtime::sync::Lock<Option<ApplicationFont>> =
    ljos_runtime::sync::Lock::new(None);
/// Whether [`APPLICATION_FONT`] is set: most programs never set it, and
/// every default font would otherwise take the lock.
static APPLICATION_FONT_SET: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

ljos_runtime::local! {
    /// The application font of the engine on this thread
    /// ([`crate::Engine::set_default_font`]), over the process's: what a
    /// font made from now on starts from.
    static ENGINE_FONT: core::cell::RefCell<Option<ApplicationFont>> =
        const { core::cell::RefCell::new(None) };
}

/// The engine's hold on [`ENGINE_FONT`]: an engine that set it takes it
/// back when it goes, so the next engine on the thread starts from the
/// process's font.
#[derive(Default)]
pub(crate) struct EngineFont(core::cell::Cell<bool>);

impl EngineFont {
    pub(crate) fn set(&self, font: Option<&Font>) {
        self.0.set(font.is_some());
        let font = font.map(ApplicationFont::of);
        ENGINE_FONT.with(|f| *f.borrow_mut() = font);
    }
}

impl Drop for EngineFont {
    fn drop(&mut self) {
        if self.0.get() {
            let _ = ENGINE_FONT.try_with(|f| f.borrow_mut().take());
        }
    }
}

impl ApplicationFont {
    fn of(f: &Font) -> Self {
        ApplicationFont {
            family: f.family.clone(),
            fallback_families: f.fallback_families().cloned(),
            point_size: f.point_size,
            pixel_size: f.pixel_size,
            weight: f.weight,
            italic: f.italic,
            style_name: f.style_name.clone(),
        }
    }

    fn lay_on(&self, font: &mut Font) {
        font.set_family_list(FamilyList::from_parts(
            self.family.clone(),
            self.fallback_families.clone(),
        ));
        font.point_size = self.point_size;
        font.pixel_size = self.pixel_size;
        font.weight = self.weight;
        font.italic = self.italic;
        font.style_name = self.style_name.clone();
    }
}

impl Default for Font {
    /// The font a new one starts from: the application font of the engine
    /// on this thread, else the process's ([`Font::process_default`]).
    fn default() -> Self {
        let mut font = Font::fallback();
        let laid = ENGINE_FONT.with(|f| match f.borrow().as_ref() {
            Some(app) => {
                app.lay_on(&mut font);
                true
            }
            None => false,
        });
        if laid {
            return font;
        }
        Font::process_default()
    }
}

impl Font {
    /// The process's application font ([`Font::set_application_font`]), or
    /// [`Font::fallback`] when the host set none: what an engine's starts
    /// from.
    pub fn process_default() -> Self {
        use core::sync::atomic::Ordering;
        let mut font = Font::fallback();
        if APPLICATION_FONT_SET.load(Ordering::Acquire) {
            APPLICATION_FONT.read(|set| {
                if let Some(app) = set {
                    app.lay_on(&mut font);
                }
            });
        }
        font
    }

    /// The application font when no desktop names one: Qt's for the
    /// platform, [`Font::DEFAULT_FAMILY`] at
    /// [`Font::DEFAULT_POINT_SIZE`].
    pub fn fallback() -> Self {
        Font {
            family: Atom::DEFAULT_FONT_FAMILY,
            point_size: Font::DEFAULT_POINT_SIZE,
            pixel_size: -1,
            weight: 400,
            italic: false,
            underline: false,
            strikeout: false,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            capitalization: 0,
            hinting_preference: 0,
            scale_with_system: true,
            style_name: Atom::EMPTY,
            overline: false,
            kerning: true,
            prefer_shaping: true,
            context_font_merging: false,
            prefer_typo_line_metrics: false,
            rare: FontRare::default(),
            unwritten: Unwritten(false),
        }
    }

    /// What a declared `property font` starts as: the default font, but any
    /// font written to it is a change.
    pub(crate) fn unwritten() -> Self {
        Font {
            unwritten: Unwritten(true),
            ..Font::default()
        }
    }

    /// Whether this is what a declared property started as.
    pub(crate) fn is_unwritten(&self) -> bool {
        self.unwritten.0
    }

    /// Makes the family, sizes, weight, italics and style name of `font`
    /// those of every default font from now on (`QGuiApplication::setFont`),
    /// or with `None` [`Font::fallback`]'s again. A host calls it once, with
    /// the desktop's font, before it builds an engine: what was made
    /// before keeps the font it had. It is the process's; to change the
    /// font of a running application, so that the controls follow, use the
    /// engine's (`ljos::set_application_font`).
    pub fn set_application_font(font: Option<&Font>) {
        use core::sync::atomic::Ordering;
        let app = font.map(ApplicationFont::of);
        let set = app.is_some();
        APPLICATION_FONT.write(|held| *held = app);
        APPLICATION_FONT_SET.store(set, Ordering::Release);
    }
}

/// The keys of `Font.Capitalization`, by number.
const CAPITALIZATION: [&str; 5] = [
    "MixedCase",
    "AllUppercase",
    "AllLowercase",
    "SmallCaps",
    "Capitalize",
];
/// The keys of `Font.HintingPreference`, by number.
const HINTING_PREFERENCE: [&str; 4] = [
    "PreferDefaultHinting",
    "PreferNoHinting",
    "PreferVerticalHinting",
    "PreferFullHinting",
];

/// The two ways a colour is given by its hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HueModel {
    /// `hsvHue`, `hsvSaturation`, `hsvValue`.
    Hsv,
    /// `hslHue`, `hslSaturation`, `hslLightness`.
    Hsl,
}

impl HueModel {
    /// The way the member `name` of a colour belongs to, and which of its
    /// three it is.
    fn of_member(name: &str) -> Option<(HueModel, usize)> {
        Some(match name {
            "hsvHue" => (HueModel::Hsv, 0),
            "hsvSaturation" => (HueModel::Hsv, 1),
            "hsvValue" => (HueModel::Hsv, 2),
            "hslHue" => (HueModel::Hsl, 0),
            "hslSaturation" => (HueModel::Hsl, 1),
            "hslLightness" => (HueModel::Hsl, 2),
            _ => return None,
        })
    }
}

/// The three numbers a colour was given its hue by.
type HueParts = (HueModel, [f64; 3]);

/// `c` with the number `at` of `model`'s three set to `n`, the other two and
/// the alpha as they are: the two of `kept` where it has them, else those of
/// the colour itself.
fn with_hue(
    c: Color,
    (model, at): (HueModel, usize),
    n: f64,
    kept: &mut Option<HueParts>,
) -> Value {
    use crate::incubator::tier1::{hsla, hsva};
    let n = single(n);
    // Qt 6.12.1: a part out of range leaves no colour, unlike in `Qt.hsva`,
    // which bounds it. A hue of -1 is the one a grey has.
    let no_hue = at == 0 && n == -1.0;
    if !no_hue && !(0.0..=1.0).contains(&n) {
        *kept = None;
        return Value::Color(Color::INVALID);
    }
    let mut parts = match *kept {
        Some((of, parts)) if of == model => parts,
        _ => match model {
            HueModel::Hsv => c.hsv(),
            HueModel::Hsl => c.hsl(),
        },
    };
    parts[at] = n;
    *kept = Some((model, parts));
    let [hue, saturation, last] = parts;
    let alpha = single(f64::from(c.a) / U16);
    match model {
        HueModel::Hsv => hsva(hue, saturation, last, alpha),
        HueModel::Hsl => hsla(hue, saturation, last, alpha),
    }
}

/// A value that several members are given one after the other
/// (`color { hsvHue: 0.5; hsvSaturation: 1; hsvValue: 1 }`).
///
/// It is [`Value::with_member`] again and again, but for a colour's hue: a
/// black or a grey has none, so the hue given first would be lost by the time
/// the saturation makes it one. Here it is kept until the last is given.
#[derive(Debug, Clone)]
pub struct GivenMembers {
    value: Value,
    hue: Option<HueParts>,
}

impl GivenMembers {
    /// `value`, of which no member has been given yet.
    pub fn new(value: Value) -> Self {
        GivenMembers { value, hue: None }
    }

    /// Gives the member `name` of the value type `ty`. `None`, and nothing
    /// changed, as [`Value::with_member`] gives none.
    pub fn give(&mut self, ty: &TypeTag, name: &str, v: &Value) -> Option<()> {
        self.value = self.value.with_another(ty, name, v, &mut self.hue)?;
        Some(())
    }

    /// The value with what it was given.
    pub fn into_value(self) -> Value {
        self.value
    }
}

// What a member of a value takes of what a file, a binding or an alias gives
// it, in the member's type: `None` where Qt's member takes none of it and
// stays as it is.

fn real(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        _ => TypeTag::Real.coerce(v).ok().map(|n| n.to_number()),
    }
}

// Qt 6.12.1: rounded, where a `property int` cuts the number.
fn int(v: &Value) -> Option<i32> {
    match v {
        Value::Int(n) => Some(*n),
        Value::String(s) => string_to_int(s),
        Value::Real(_) | Value::Bool(_) | Value::Enum(_) => variant_to_int(v.to_number()),
        _ => None,
    }
}

fn flag(v: &Value) -> Option<bool> {
    (!matches!(v, Value::Undefined)).then(|| v.to_boolean())
}

fn text(v: &Value) -> Option<Atom> {
    TypeTag::String.coerce(v).ok().map(|s| s.to_js_string())
}

/// A key of an enum of the font: its name, or a number, of which the font
/// keeps the bits of `mask`.
fn key(v: &Value, names: &[&str], mask: i32) -> Option<i32> {
    match v {
        Value::String(s) => names
            .iter()
            .position(|n| *n == s.as_str())
            .map(|i| i as i32),
        _ => int(v).map(|n| n & mask),
    }
}

/// What `font.features` and `font.variableAxes` take: an object, or a list,
/// which has no names in it.
fn map(v: &Value) -> Option<Value> {
    matches!(v, Value::Js(_) | Value::Map(_) | Value::List(_)).then(|| v.clone())
}

/// The field `name` of a record, `undefined` where it has none. Of two of
/// one name the last is the one an object keeps.
pub(crate) fn field_of(fields: &[(Atom, Value)], name: &str) -> Value {
    let field = fields.iter().rev().find(|(k, _)| k.as_str() == name);
    field.map_or(Value::Undefined, |(_, v)| v.clone())
}

/// What the value type `ty` makes of an object: its empty value with each
/// member the object has, converted as JavaScript does. `member` gives one
/// by its name, for the type it is going to; `undefined` leaves the member
/// as the empty value has it. `None` where an object gives `ty` no members
/// ([`TypeTag::made_of_members`]).
pub(crate) fn of_object(
    ty: &TypeTag,
    member: &mut dyn FnMut(&str, &TypeTag) -> Value,
) -> Option<Value> {
    let mut n = |name: &str, empty: f64| match member(name, &TypeTag::Real) {
        Value::Undefined => empty,
        // A script's function.
        Value::Js(_) => f64::NAN,
        v => real(&v).unwrap_or(empty),
    };
    Some(match ty {
        TypeTag::Point => Value::point(n("x", 0.0), n("y", 0.0)),
        TypeTag::Size => Value::size(n("width", -1.0), n("height", -1.0)),
        TypeTag::Rect => Value::rect(n("x", 0.0), n("y", 0.0), n("width", 0.0), n("height", 0.0)),
        TypeTag::Vector2d => Value::vector2d(n("x", 0.0) as f32, n("y", 0.0) as f32),
        TypeTag::Vector3d => {
            Value::vector3d(n("x", 0.0) as f32, n("y", 0.0) as f32, n("z", 0.0) as f32)
        }
        TypeTag::Vector4d => Value::vector4d(
            n("x", 0.0) as f32,
            n("y", 0.0) as f32,
            n("z", 0.0) as f32,
            n("w", 0.0) as f32,
        ),
        TypeTag::Quaternion => Value::Quaternion(Arc::new(Quaternion {
            scalar: n("scalar", 1.0) as f32,
            x: n("x", 0.0) as f32,
            y: n("y", 0.0) as f32,
            z: n("z", 0.0) as f32,
        })),
        TypeTag::Color => with_members_of(ty, Value::Color(Color::INVALID), member),
        TypeTag::Font => with_members_of(ty, Value::Font(Arc::default()), member),
        _ => return None,
    })
}

/// `empty` with each member that `member` gives, whatever order the object
/// has them in. One the type takes nothing of stays as it is.
// Qt 6.11: they go in in the type's own order, so the hue of a colour wins
// over its `r`, and the `weight` of a font over its `bold`.
fn with_members_of(
    ty: &TypeTag,
    empty: Value,
    member: &mut dyn FnMut(&str, &TypeTag) -> Value,
) -> Value {
    let mut made = GivenMembers::new(empty);
    let is_last = |name: &str| name == "weight";
    let names = || {
        crate::describe::members_of(ty)
            .iter()
            .map(|(name, _)| *name)
    };
    let ordered = names()
        .filter(|n| !is_last(n))
        .chain(names().filter(|n| is_last(n)));
    for name in ordered {
        let of = crate::describe::member_type(ty, name).unwrap_or(TypeTag::Data);
        let v = member(name, &of);
        // Data that is still a script's own is a function, which is no map.
        let refused = matches!((&of, &v), (TypeTag::Data, Value::Js(_)));
        if !refused && !matches!(v, Value::Undefined) {
            let _ = made.give(ty, name, &v);
        }
    }
    made.into_value()
}

impl Font {
    pub const MIXED_CASE: i32 = 0;
    pub const ALL_UPPERCASE: i32 = 1;
    pub const ALL_LOWERCASE: i32 = 2;
    pub const SMALL_CAPS: i32 = 3;
    pub const CAPITALIZE: i32 = 4;

    /// The family of the application font when no desktop names one, as
    /// Qt has it ([`Platform::default_family`]). On macOS it is the system
    /// UI font. Elsewhere it is Sans Serif, a name for the system's
    /// sans-serif face, which the platform's font configuration resolves
    /// when text is laid out (fontconfig on Unix, a bundled face where
    /// there is none).
    pub const DEFAULT_FAMILY: &str = Platform::CURRENT.default_family();
    /// The point size of the application font: 13 pt on macOS (13 px at
    /// its 72 dpi), 9 pt elsewhere (12 px at 96 dpi).
    pub const DEFAULT_POINT_SIZE: f64 = Platform::CURRENT.default_point_size();

    /// `font.pixelSize` as a script reads it: the pixel size asked for, or
    /// the point size in whole pixels (cut, not rounded, as Qt reads it;
    /// 11 pt reads 14), or `-1` when neither is set.
    pub fn read_pixel_size(&self) -> i32 {
        if self.pixel_size > 0 {
            self.pixel_size
        } else if self.point_size > 0.0 {
            points_to_pixels(self.point_size) as i32
        } else {
            -1
        }
    }

    /// `font.pointSize` as a script reads it: a pixel size, which wins over
    /// a point size, in points, else the point size asked for.
    pub fn read_point_size(&self) -> f64 {
        if self.pixel_size > 0 {
            pixels_to_points(f64::from(self.pixel_size))
        } else {
            self.point_size
        }
    }

    /// `text` in the letters `capitalization` asks for: what is laid out
    /// and drawn, while the text itself stays as written. Every character
    /// stays one character of as many UTF-16 units, so positions in the
    /// two are the same: a letter whose capital is several (`ß`) is left
    /// as it is, as Qt leaves it. Small capitals are not drawn; the text is
    /// as written.
    pub fn drawn<'a>(&self, text: &'a str) -> alloc::borrow::Cow<'a, str> {
        fn one(mut to: impl Iterator<Item = char>, from: char) -> char {
            match (to.next(), to.next()) {
                (Some(c), None) if c.len_utf16() == from.len_utf16() => c,
                _ => from,
            }
        }
        let upper = |c: char| one(c.to_uppercase(), c);
        match self.capitalization {
            Self::ALL_UPPERCASE => text.chars().map(upper).collect::<String>().into(),
            Self::ALL_LOWERCASE => text
                .chars()
                .map(|c| one(c.to_lowercase(), c))
                .collect::<String>()
                .into(),
            Self::CAPITALIZE => {
                let mut starts = true;
                text.chars()
                    .map(|c| {
                        let c = if starts { upper(c) } else { c };
                        starts = c.is_whitespace();
                        c
                    })
                    .collect::<String>()
                    .into()
            }
            _ => text.into(),
        }
    }

    /// QML's `font.bold`: heavier than medium (500).
    pub fn bold(&self) -> bool {
        self.weight > 500
    }

    /// The families in the order they are tried (`QFont::families`): the
    /// family, then the fallbacks. Empty when the font names none.
    pub fn families(&self) -> impl Iterator<Item = &Atom> {
        crate::family_list::names_of(&self.family, self.fallback_families())
    }

    /// How the font names its families: one family or a list.
    pub fn family_list(&self) -> FamilyList {
        FamilyList::from_parts(self.family.clone(), self.fallback_families().cloned())
    }

    /// Names the families as `list` does. Every way of naming them comes
    /// through here.
    pub fn set_family_list(&mut self, list: FamilyList) {
        let (first, rest) = list.into_parts();
        self.family = first;
        self.set_fallbacks(rest);
    }

    /// Names one family, which becomes the whole list
    /// (`QFont::setFamily`).
    pub fn set_family(&mut self, family: Atom) {
        self.set_family_list(FamilyList::family(family));
    }

    /// Names the families in the order they are tried
    /// (`QFont::setFamilies`): the first is the family. None leaves the
    /// family empty, which is the default one where text is laid out.
    pub fn set_families(&mut self, families: &[Atom]) {
        self.set_family_list(FamilyList::list(families));
    }

    /// Takes the families of `other`, all of them.
    pub fn set_families_of(&mut self, other: &Font) {
        self.set_family_list(other.family_list());
    }

    /// The families after [`Font::family`], in the order they are tried,
    /// each one name; `None` when the family is the one family
    /// ([`FamilyList::rest`]). An empty list follows a list of one empty
    /// name.
    pub fn fallback_families(&self) -> Option<&Arc<[Atom]>> {
        let rest = self.rare.0.as_ref()?.fallback_families.as_ref()?;
        // The family may have been written alone over a list of one empty
        // name: a name is then the one family, as `set_family` keeps it.
        if rest.is_empty() && !self.family.is_empty() {
            return None;
        }
        Some(rest)
    }

    /// Whether the two name the same families and keep the same
    /// `font.features` and `font.variableAxes`: what of a font is more than
    /// its plain fields, for a comparison that takes those one by one.
    pub(crate) fn same_families_and_maps(&self, other: &Font) -> bool {
        self.family == other.family
            && self.fallback_families() == other.fallback_families()
            && self.features() == other.features()
            && self.variable_axes() == other.variable_axes()
    }

    /// `font.features`: the map as assigned (a script's object or a
    /// record), `Undefined` when never.
    pub fn features(&self) -> &Value {
        self.rare
            .0
            .as_deref()
            .map_or(&Value::Undefined, |r| &r.features)
    }

    /// `font.variableAxes`: the map as assigned (a script's object or a
    /// record), `Undefined` when never.
    pub fn variable_axes(&self) -> &Value {
        self.rare
            .0
            .as_deref()
            .map_or(&Value::Undefined, |r| &r.variable_axes)
    }

    /// Keeps `map` as `font.features`; what is not a map clears it.
    pub fn set_features(&mut self, map: Value) {
        let map = Self::only_map(map);
        self.with_rare(|r| r.features = map);
    }

    /// Keeps `map` as `font.variableAxes`; what is not a map clears it.
    pub fn set_variable_axes(&mut self, map: Value) {
        let map = Self::only_map(map);
        self.with_rare(|r| r.variable_axes = map);
    }

    fn only_map(v: Value) -> Value {
        if matches!(v, Value::Js(_) | Value::Map(_)) {
            v
        } else {
            Value::Undefined
        }
    }

    fn set_fallbacks(&mut self, fallbacks: Option<Arc<[Atom]>>) {
        if fallbacks.is_none() && self.rare.0.is_none() {
            return;
        }
        self.with_rare(|r| r.fallback_families = fallbacks);
    }

    fn with_rare(&mut self, change: impl FnOnce(&mut Rare)) {
        let mut rare = self.rare.0.take().map_or(Rare::NONE, Arc::unwrap_or_clone);
        change(&mut rare);
        self.rare.0 = (rare != Rare::NONE).then(|| Arc::new(rare));
    }
}

/// The strings of a list a script gave, as `QStringList` takes it: each
/// item as text.
fn string_list(v: &Value) -> Vec<Atom> {
    match v {
        Value::List(items) => items.iter().map(Value::to_js_string).collect(),
        Value::Undefined | Value::Null => Vec::new(),
        one => vec![one.to_js_string()],
    }
}

/// A QML enum value. In JS it behaves as its number; the type is kept for
/// printing and for the compiler's type checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct EnumValue {
    /// Registry id of the enum type; 0 when unknown.
    pub ty: u32,
    pub value: i32,
}

impl Value {
    /// What a native enum field holds, as a script reads it. An enum with
    /// no negative key is unsigned, as a C++ compiler makes it: a -1 given
    /// to `Text.wrapMode` reads 4294967295 (Qt 6.11.2). One with a negative
    /// key (`DialogButtonBox.InvalidRole`) is `signed` and reads as it is.
    pub fn of_enum_field(n: i32, signed: bool) -> Value {
        if signed || n >= 0 {
            Value::Int(n)
        } else {
            Value::Real(f64::from(n.cast_unsigned()))
        }
    }
}

/// A JS value owned by the engine's JS host, used by `var` properties
/// holding JS objects and functions. Equality is by reference: two handles
/// taken from one JS object at different times differ, which only costs a
/// spurious change notification.
#[cfg(feature = "js")]
#[derive(Clone, Debug)]
pub struct JsHandle(pub ljos_js::JsRef);

/// Without the `js` feature there is no JS host, so no handle can be made
/// and every match arm for one is never taken.
#[cfg(not(feature = "js"))]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JsHandle(crate::js::NoScriptValue);

#[cfg(feature = "js")]
impl PartialEq for JsHandle {
    fn eq(&self, other: &Self) -> bool {
        ljos_js::JsRef::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(feature = "js")]
impl Eq for JsHandle {}

#[cfg(feature = "js")]
impl core::hash::Hash for JsHandle {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.0.id().hash(state);
    }
}

/// The dynamic value of a QML property, argument or binding result. See the
/// module docs for layout and equality.
#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    /// QML `int` (32-bit, as in Qt).
    Int(i32),
    /// QML `real`/`double`, JS `number`.
    Real(f64),
    String(Atom),
    Color(Color),
    Point(Arc<Point>),
    /// A point of whole numbers: a wheel event's deltas. It compares
    /// equal to the `Point` with the same numbers, as qml6 has
    /// `wheel.angleDelta === Qt.point(0, 120)`, but prints as `QPoint`.
    IntPoint(IntPoint),
    Size(Arc<Size>),
    Rect(Arc<Rect>),
    Font(Arc<Font>),
    Vector2d(Vector2d),
    Vector3d(Vector3d),
    Vector4d(Arc<Vector4d>),
    Quaternion(Arc<Quaternion>),
    /// A URL as written; resolution against the component's base URL
    /// happens where it is used.
    Url(Atom),
    Object(ObjectId),
    List(Arc<Vec<Value>>),
    /// A record made in Rust (`{ path, size }`): a script is given a new
    /// plain object with these fields, in this order, as a [`Value::List`]
    /// gives it a new array. A value going to a data type
    /// ([`TypeTag::Data`]) brings a script's plain object back as one.
    Map(Arc<Vec<(Atom, Value)>>),
    Enum(EnumValue),
    Js(JsHandle),
    /// A value of a type a module brings (value_custom.rs).
    Custom(Arc<crate::value_custom::CustomValue>),
}

const _: () = assert!(core::mem::size_of::<Value>() <= 16);

impl Value {
    /// The member `name` of this value that is not an object
    /// (`pixelSize` of a font, `x` of a point); `None` when it has none.
    pub fn member(&self, name: &str) -> Option<Value> {
        match self {
            // One that is a value with members itself too (`center` of a
            // circle), which the fast paths leave out.
            Value::Custom(c) => c.member(name),
            _ => crate::incubator::tier1::member_of(self, name),
        }
    }

    /// Whether a value of the type `ty` has a member `name` that can be set
    /// ([`Value::with_member`], which also gives `None` where the member
    /// does not take the value).
    pub fn has_member(ty: &TypeTag, name: &str) -> bool {
        match ty {
            TypeTag::Custom(n) => crate::value_custom::find(n)
                .is_some_and(|ty| crate::value_custom::takes_member(ty, name)),
            _ => crate::describe::member_named(ty, name).is_some(),
        }
    }

    /// The one name of the member `name` of the type `ty`, which whatever
    /// tells members apart goes by: `font.size` is Ljós's name for
    /// `font.pixelSize`.
    pub fn member_key<'n>(ty: &TypeTag, name: &'n str) -> &'n str {
        match name {
            "size" if *ty == TypeTag::Font => "pixelSize",
            name => name,
        }
    }

    /// Whether a value of the type `ty` has a member `name`, one that can
    /// only be read (`isValid` of a coordinate) too.
    pub(crate) fn shows_member(ty: &TypeTag, name: &str) -> bool {
        Self::has_member(ty, name) || ty.default_value().member(name).is_some()
    }

    /// Whether a member `name` of the type `ty` takes `v` and stays what it
    /// is: a size of a font that is none.
    pub(crate) fn ignores_member(ty: &TypeTag, name: &str, v: &Value) -> bool {
        // Qt 6.12.1: without a word, where it refuses `undefined` with one.
        *ty == TypeTag::Font
            && match name {
                "pixelSize" | "size" => int(v).is_some_and(|n| n <= 0),
                "pointSize" => real(v).is_some_and(|n| n.is_nan() || n <= 0.0),
                _ => false,
            }
    }

    /// This value of the value type `ty` (`font`, `point`, `size`, `rect`,
    /// a vector, `quaternion`) with its member `name` (`pixelSize`) set to
    /// `v`: what a QML
    /// `font.pixelSize: 24` does. A value of another type starts from the
    /// type's default. `None` when `ty` has no member `name` to set
    /// ([`Value::has_member`]), or the member does not take `v`. A member
    /// that takes it and stays what it was ([`Value::ignores_member`])
    /// gives the value as it is.
    ///
    /// Of several members given together, see [`GivenMembers`].
    pub fn with_member(&self, ty: &TypeTag, name: &str, v: &Value) -> Option<Value> {
        self.with_another(ty, name, v, &mut None)
    }

    /// [`Value::with_member`], where `hue` is what the members given before
    /// this one gave a colour its hue by.
    fn with_another(
        &self,
        ty: &TypeTag,
        name: &str,
        v: &Value,
        hue: &mut Option<HueParts>,
    ) -> Option<Value> {
        match ty {
            TypeTag::Font => {
                let mut f = match self {
                    Value::Font(f) => (**f).clone(),
                    _ => Font::default(),
                };
                match name {
                    "family" => f.set_family(text(v)?),
                    "families" => f.set_families(&string_list(v)),
                    // A font has one size. A pixel size takes its place;
                    // a point size does not, as in Qt, where the pixel size
                    // stays and wins.
                    "pointSize" => {
                        let n = real(v)?;
                        if n > 0.0 && f.pixel_size <= 0 {
                            f.point_size = n;
                        }
                    }
                    // `size` is Ljós's name for the pixel size.
                    "pixelSize" | "size" => {
                        let n = int(v)?;
                        if n > 0 {
                            f.pixel_size = n;
                            f.point_size = -1.0;
                        }
                    }
                    "weight" => f.weight = int(v)?.clamp(1, 1000),
                    "bold" => f.weight = if flag(v)? { 700 } else { 400 },
                    "italic" => f.italic = flag(v)?,
                    "underline" => f.underline = flag(v)?,
                    "strikeout" => f.strikeout = flag(v)?,
                    "letterSpacing" => f.letter_spacing = real(v)?,
                    "wordSpacing" => f.word_spacing = real(v)?,
                    "capitalization" => f.capitalization = key(v, &CAPITALIZATION, 7)?,
                    "hintingPreference" => {
                        f.hinting_preference = key(v, &HINTING_PREFERENCE, 3)?;
                    }
                    "scaleWithSystem" => f.scale_with_system = flag(v)?,
                    "styleName" => f.style_name = text(v)?,
                    "overline" => f.overline = flag(v)?,
                    "kerning" => f.kerning = flag(v)?,
                    "preferShaping" => f.prefer_shaping = flag(v)?,
                    "contextFontMerging" => f.context_font_merging = flag(v)?,
                    "preferTypoLineMetrics" => f.prefer_typo_line_metrics = flag(v)?,
                    "features" => f.set_features(map(v)?),
                    "variableAxes" => f.set_variable_axes(map(v)?),
                    _ => return None,
                }
                Some(Value::Font(Arc::new(f)))
            }
            TypeTag::Point => {
                let mut p = match self {
                    Value::Point(p) => **p,
                    Value::IntPoint(p) => Point {
                        x: f64::from(p.x),
                        y: f64::from(p.y),
                    },
                    _ => Point::default(),
                };
                match name {
                    "x" => p.x = real(v)?,
                    "y" => p.y = real(v)?,
                    _ => return None,
                }
                Some(Value::Point(Arc::new(p)))
            }
            TypeTag::Size => {
                let mut z = match self {
                    Value::Size(z) => **z,
                    _ => Size::default(),
                };
                match name {
                    "width" => z.width = real(v)?,
                    "height" => z.height = real(v)?,
                    _ => return None,
                }
                Some(Value::Size(Arc::new(z)))
            }
            TypeTag::Rect => {
                let mut r = match self {
                    Value::Rect(r) => **r,
                    _ => Rect::default(),
                };
                match name {
                    "x" => r.x = real(v)?,
                    "y" => r.y = real(v)?,
                    "width" => r.width = real(v)?,
                    "height" => r.height = real(v)?,
                    _ => return None,
                }
                Some(Value::Rect(Arc::new(r)))
            }
            TypeTag::Vector2d => {
                let mut p = match self {
                    Value::Vector2d(p) => *p,
                    _ => Vector2d::default(),
                };
                match name {
                    "x" => p.x = real(v)? as f32,
                    "y" => p.y = real(v)? as f32,
                    _ => return None,
                }
                Some(Value::Vector2d(p))
            }
            TypeTag::Vector3d => {
                let mut p = match self {
                    Value::Vector3d(p) => *p,
                    _ => Vector3d::default(),
                };
                match name {
                    "x" => p.x = real(v)? as f32,
                    "y" => p.y = real(v)? as f32,
                    "z" => p.z = real(v)? as f32,
                    _ => return None,
                }
                Some(Value::Vector3d(p))
            }
            TypeTag::Vector4d => {
                let mut p = match self {
                    Value::Vector4d(p) => **p,
                    _ => Vector4d::default(),
                };
                match name {
                    "x" => p.x = real(v)? as f32,
                    "y" => p.y = real(v)? as f32,
                    "z" => p.z = real(v)? as f32,
                    "w" => p.w = real(v)? as f32,
                    _ => return None,
                }
                Some(Value::Vector4d(Arc::new(p)))
            }
            TypeTag::Quaternion => {
                let mut q = match self {
                    Value::Quaternion(q) => **q,
                    _ => Quaternion::default(),
                };
                match name {
                    "scalar" => q.scalar = real(v)? as f32,
                    "x" => q.x = real(v)? as f32,
                    "y" => q.y = real(v)? as f32,
                    "z" => q.z = real(v)? as f32,
                    _ => return None,
                }
                Some(Value::Quaternion(Arc::new(q)))
            }
            // The one channel is rounded as Qt's `setRedF` rounds it; the
            // others keep their sixteen bits. An invalid colour is opaque
            // black first, as in qml6.
            TypeTag::Color => {
                let c = match self {
                    Value::Color(c) if c.is_valid() => *c,
                    _ => Color::INVALID,
                };
                if let Some(part) = HueModel::of_member(name) {
                    return Some(with_hue(c, part, real(v)?, hue));
                }
                let n = real(v)?;
                let c = Color::rgba16(c.r, c.g, c.b, c.a);
                let w = Color::from_rgba_f(n, n, n, n).r;
                let (r, g, b, a) = match name {
                    "r" => (w, c.g, c.b, c.a),
                    "g" => (c.r, w, c.b, c.a),
                    "b" => (c.r, c.g, w, c.a),
                    "a" => (c.r, c.g, c.b, w),
                    _ => return None,
                };
                if name != "a" {
                    *hue = None;
                }
                Some(Value::Color(Color::rgba16(r, g, b, a)))
            }
            TypeTag::Custom(n) => {
                let ty = crate::value_custom::find(n)?;
                let now = match self {
                    Value::Custom(c) if c.is(ty) => (**c).clone(),
                    _ => crate::value_custom::CustomValue::default_of(ty),
                };
                Some(ty.with(&now, name, v)?.into())
            }
            _ => None,
        }
    }

    /// A string value from anything string-like (uninterned).
    pub fn string(s: impl Into<Atom>) -> Self {
        Value::String(s.into())
    }

    pub fn point(x: f64, y: f64) -> Self {
        Value::Point(Arc::new(Point { x, y }))
    }

    pub fn int_point(x: i32, y: i32) -> Self {
        Value::IntPoint(IntPoint { x, y })
    }

    pub fn size(width: f64, height: f64) -> Self {
        Value::Size(Arc::new(Size { width, height }))
    }

    pub fn rect(x: f64, y: f64, width: f64, height: f64) -> Self {
        Value::Rect(Arc::new(Rect {
            x,
            y,
            width,
            height,
        }))
    }

    pub fn vector2d(x: f32, y: f32) -> Self {
        Value::Vector2d(Vector2d { x, y })
    }

    pub fn vector3d(x: f32, y: f32, z: f32) -> Self {
        Value::Vector3d(Vector3d { x, y, z })
    }

    pub fn vector4d(x: f32, y: f32, z: f32, w: f32) -> Self {
        Value::Vector4d(Arc::new(Vector4d { x, y, z, w }))
    }

    pub fn quaternion(scalar: f32, x: f32, y: f32, z: f32) -> Self {
        Value::Quaternion(Arc::new(Quaternion { scalar, x, y, z }))
    }

    pub fn list(items: Vec<Value>) -> Self {
        Value::List(Arc::new(items))
    }

    /// A record of these fields, in this order.
    ///
    /// ```
    /// use ljos_engine::Value;
    ///
    /// let row = Value::map([("path", Value::from("/a")), ("size", Value::Int(3))]);
    /// assert_eq!(row.get("size"), Some(&Value::Int(3)));
    /// ```
    pub fn map<K: Into<Atom>>(fields: impl IntoIterator<Item = (K, Value)>) -> Self {
        Value::Map(Arc::new(
            fields.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        ))
    }

    /// The items, if this is a list.
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    /// The fields, if this is a record ([`Value::Map`]).
    pub fn as_map(&self) -> Option<&[(Atom, Value)]> {
        match self {
            Value::Map(fields) => Some(fields),
            _ => None,
        }
    }

    /// The field `key` of a record; `None` for a record without it and
    /// for any other value.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_map()?
            .iter()
            .find(|(k, _)| k.as_str() == key)
            .map(|(_, v)| v)
    }

    /// A record's fields under the names the engine's readers of a JS
    /// object give; none for any other value.
    pub(crate) fn record_entries(&self) -> Vec<(String, Value)> {
        let fields = self.as_map().unwrap_or_default();
        (fields.iter())
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    /// The field `key` of a record that is something: a script cannot tell
    /// one that is `undefined` from one it does not have either.
    pub(crate) fn record_member(&self, key: &str) -> Option<Value> {
        self.get(key)
            .filter(|v| !matches!(v, Value::Undefined))
            .cloned()
    }

    /// `null` or `undefined`.
    pub fn is_nullish(&self) -> bool {
        matches!(self, Value::Undefined | Value::Null)
    }

    /// The number, if this is a JS number (`Int`, `Real` or `Enum`).
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(f64::from(*i)),
            Value::Real(r) => Some(*r),
            Value::Enum(e) => Some(f64::from(e.value)),
            _ => None,
        }
    }

    /// The object id, if this is an object reference.
    pub fn as_object(&self) -> Option<ObjectId> {
        match self {
            Value::Object(id) => Some(*id),
            _ => None,
        }
    }

    /// The JS `typeof` of the value as the JS host would expose it.
    pub fn type_of(&self) -> &'static str {
        match self {
            Value::Undefined => "undefined",
            Value::Bool(_) => "boolean",
            Value::Int(_) | Value::Real(_) | Value::Enum(_) => "number",
            Value::String(_) => "string",
            // Value types are wrapper objects in QML; urls are objects too.
            Value::Null
            | Value::Color(_)
            | Value::Point(_)
            | Value::IntPoint(_)
            | Value::Size(_)
            | Value::Rect(_)
            | Value::Font(_)
            | Value::Vector2d(_)
            | Value::Vector3d(_)
            | Value::Vector4d(_)
            | Value::Quaternion(_)
            | Value::Url(_)
            | Value::Object(_)
            | Value::List(_)
            | Value::Map(_)
            | Value::Custom(_) => "object",
            // Could be a function; only the JS host knows.
            Value::Js(_) => "object",
        }
    }

    /// ECMAScript `ToBoolean`.
    ///
    /// `undefined`, `null`, `false`, `0`, `-0`, `NaN` and `""` are false.
    /// Objects, lists (even empty), colours and the other value types are
    /// true. A `Url` is false when empty, because an empty url reads as an
    /// empty string in the common `if (image.source)` idiom (to be verified
    /// against Qt by a `@qt-parity` scenario). JS handles are true; the host
    /// overrides that for primitive-wrapping handles if it ever makes them.
    pub fn to_boolean(&self) -> bool {
        match self {
            Value::Undefined | Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(i) => *i != 0,
            Value::Real(r) => !(*r == 0.0 || r.is_nan()),
            Value::Enum(e) => e.value != 0,
            Value::String(s) | Value::Url(s) => !s.is_empty(),
            Value::Color(_)
            | Value::Point(_)
            | Value::Size(_)
            | Value::Rect(_)
            | Value::Font(_)
            | Value::Vector2d(_)
            | Value::Vector3d(_)
            | Value::Vector4d(_)
            | Value::Quaternion(_)
            | Value::Object(_)
            | Value::List(_)
            | Value::Map(_)
            | Value::IntPoint(_)
            | Value::Custom(_)
            | Value::Js(_) => true,
        }
    }

    /// ECMAScript `ToNumber`.
    ///
    /// `undefined` is NaN, `null` is 0, booleans are 0/1, strings follow
    /// `StringToNumber` (`""` and blanks are 0, junk is NaN). A list goes
    /// through `ToPrimitive`, i.e. its joined string (`[]` is 0, `[5]` is 5).
    /// Objects and value types are NaN (their `valueOf` is the object).
    pub fn to_number(&self) -> f64 {
        match self {
            Value::Undefined => f64::NAN,
            Value::Null => 0.0,
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::Int(i) => f64::from(*i),
            Value::Real(r) => *r,
            Value::Enum(e) => f64::from(e.value),
            Value::String(s) | Value::Url(s) => string_to_number(s),
            Value::List(_) => string_to_number(&self.to_js_string()),
            Value::Color(_)
            | Value::Point(_)
            | Value::Size(_)
            | Value::Rect(_)
            | Value::Font(_)
            | Value::Vector2d(_)
            | Value::Vector3d(_)
            | Value::Vector4d(_)
            | Value::Quaternion(_)
            | Value::Object(_)
            | Value::Map(_)
            | Value::IntPoint(_)
            | Value::Custom(_)
            | Value::Js(_) => f64::NAN,
        }
    }

    /// ECMAScript `ToString`, for what the engine can print alone.
    ///
    /// Numbers follow `Number::toString`; lists join their elements with
    /// `,` (`null`/`undefined` elements print empty). Value types print as
    /// QML does (`#rrggbb`, `QPointF(1, 2)`, their numbers as
    /// [`crate::value_types::general`] writes them). Objects print a generic
    /// `[object Object]` here; [`crate::Engine::to_js_string`] prints the
    /// QML type name instead.
    pub fn to_js_string(&self) -> Atom {
        match self {
            Value::Undefined => Atom::intern("undefined"),
            Value::Null => Atom::intern("null"),
            Value::Bool(true) => Atom::intern("true"),
            Value::Bool(false) => Atom::intern("false"),
            Value::Int(i) => Atom::from(i.to_string()),
            Value::Real(r) => Atom::from(number_to_string(*r)),
            Value::Enum(e) => Atom::from(e.value.to_string()),
            Value::String(s) | Value::Url(s) => s.clone(),
            Value::Color(c) => Atom::from(c.to_string()),
            Value::Point(p) => Atom::from(named("QPointF", &[p.x, p.y])),
            Value::IntPoint(p) => Atom::from(format!("QPoint({}, {})", p.x, p.y)),
            Value::Size(s) => Atom::from(named("QSizeF", &[s.width, s.height])),
            Value::Rect(r) => Atom::from(named("QRectF", &[r.x, r.y, r.width, r.height])),
            Value::Font(f) => Atom::from(font_text(f)),
            Value::Vector2d(v) => Atom::from(named("QVector2D", &[v.x.into(), v.y.into()])),
            Value::Vector3d(v) => {
                Atom::from(named("QVector3D", &[v.x.into(), v.y.into(), v.z.into()]))
            }
            Value::Vector4d(v) => Atom::from(named(
                "QVector4D",
                &[v.x.into(), v.y.into(), v.z.into(), v.w.into()],
            )),
            Value::Quaternion(q) => Atom::from(named(
                "QQuaternion",
                &[q.scalar.into(), q.x.into(), q.y.into(), q.z.into()],
            )),
            Value::List(items) => {
                let mut out = String::new();
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if !v.is_nullish() {
                        out.push_str(&v.to_js_string());
                    }
                }
                Atom::from(out)
            }
            Value::Object(_) | Value::Map(_) | Value::Js(_) => Atom::intern("[object Object]"),
            Value::Custom(c) => Atom::from(c.text()),
        }
    }

    /// JS `===`. See the module docs.
    pub fn strict_equals(&self, other: &Value) -> bool {
        if let (Some(a), Some(b)) = (self.as_number(), other.as_number()) {
            return a == b;
        }
        self.same_kind_equals(other)
    }

    /// Whether a property given `other` over `self` is told as changed:
    /// `===`, so NaN given to NaN is a change (qml6), but an invalid colour
    /// or an unwritten font given its like is not.
    pub fn write_equals(&self, other: &Value) -> bool {
        if let (Some(a), Some(b)) = (self.as_number(), other.as_number()) {
            return a == b;
        }
        self.change_equals(other)
    }

    /// Change detection for what is not a property's write: `===` except
    /// that NaN equals NaN.
    pub fn change_equals(&self, other: &Value) -> bool {
        if let (Some(a), Some(b)) = (self.as_number(), other.as_number()) {
            return a == b || (a.is_nan() && b.is_nan());
        }
        if self.unwritten() != other.unwritten() {
            return false;
        }
        // Every empty list shares one allocation, but a new one given is
        // a change all the same (Qt 6.11.2). One worked out to be empty
        // again is not.
        if let (Value::List(a), Value::List(b)) = (self, other)
            && a.is_empty()
            && b.is_empty()
        {
            return crate::list::is_nothing(a) && crate::list::is_nothing(b);
        }
        self.same_kind_equals(other)
    }

    fn unwritten(&self) -> bool {
        match self {
            Value::Color(c) => c.unwritten.0,
            Value::Font(f) => f.unwritten.0,
            _ => false,
        }
    }

    fn same_kind_equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::String(a), Value::String(b)) | (Value::Url(a), Value::Url(b)) => a == b,
            (Value::Color(a), Value::Color(b)) => a == b,
            (Value::Point(a), Value::Point(b)) => Arc::ptr_eq(a, b) || a == b,
            (Value::IntPoint(a), Value::IntPoint(b)) => a == b,
            // qml6: `wheel.angleDelta === Qt.point(0, 120)` is true.
            (Value::IntPoint(a), Value::Point(b)) | (Value::Point(b), Value::IntPoint(a)) => {
                f64::from(a.x) == b.x && f64::from(a.y) == b.y
            }
            (Value::Size(a), Value::Size(b)) => Arc::ptr_eq(a, b) || a == b,
            (Value::Rect(a), Value::Rect(b)) => Arc::ptr_eq(a, b) || a == b,
            (Value::Font(a), Value::Font(b)) => Arc::ptr_eq(a, b) || a == b,
            (Value::Vector2d(a), Value::Vector2d(b)) => a == b,
            (Value::Vector3d(a), Value::Vector3d(b)) => a == b,
            (Value::Vector4d(a), Value::Vector4d(b)) => Arc::ptr_eq(a, b) || a == b,
            (Value::Quaternion(a), Value::Quaternion(b)) => Arc::ptr_eq(a, b) || a == b,
            (Value::Object(a), Value::Object(b)) => a == b,
            // Arrays are references in JS.
            (Value::List(a), Value::List(b)) => Arc::ptr_eq(a, b),
            (Value::Map(a), Value::Map(b)) => Arc::ptr_eq(a, b),
            (Value::Js(a), Value::Js(b)) => a == b,
            (Value::Custom(a), Value::Custom(b)) => Arc::ptr_eq(a, b) || a.same(b),
            _ => false,
        }
    }
}

impl PartialEq for Value {
    /// Change detection; see [`Value::change_equals`].
    fn eq(&self, other: &Self) -> bool {
        self.change_equals(other)
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Undefined => f.write_str("undefined"),
            Value::Null => f.write_str("null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(i) => write!(f, "{i}i"),
            Value::Real(r) => write!(f, "{r:?}"),
            Value::String(s) => write!(f, "{s:?}"),
            Value::Color(c) => write!(f, "{c:?}"),
            Value::Point(p) => write!(f, "{p:?}"),
            Value::IntPoint(p) => write!(f, "{p:?}"),
            Value::Size(s) => write!(f, "{s:?}"),
            Value::Rect(r) => write!(f, "{r:?}"),
            Value::Font(x) => write!(f, "{x:?}"),
            Value::Vector2d(v) => write!(f, "{v:?}"),
            Value::Vector3d(v) => write!(f, "{v:?}"),
            Value::Vector4d(v) => write!(f, "{v:?}"),
            Value::Quaternion(q) => write!(f, "{q:?}"),
            Value::Url(u) => write!(f, "url({u:?})"),
            Value::Object(o) => write!(f, "{o:?}"),
            Value::List(l) => f.debug_list().entries(l.iter()).finish(),
            Value::Map(m) => f
                .debug_map()
                .entries(m.iter().map(|(k, v)| (k.as_str(), v)))
                .finish(),
            Value::Enum(e) => write!(f, "enum({}:{})", e.ty, e.value),
            Value::Js(h) => write!(f, "{h:?}"),
            Value::Custom(c) => write!(f, "{c:?}"),
        }
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v)
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Real(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::String(Atom::new(v))
    }
}

impl From<Atom> for Value {
    fn from(v: Atom) -> Self {
        Value::String(v)
    }
}

impl From<Color> for Value {
    fn from(v: Color) -> Self {
        Value::Color(v)
    }
}

impl From<ObjectId> for Value {
    fn from(v: ObjectId) -> Self {
        Value::Object(v)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What qml6 (6.12.1) makes of a colour of which one member in hue,
    /// saturation and value or lightness is given.
    #[test]
    fn a_colour_given_its_hue_or_another_keeps_the_rest() {
        let color = |argb: u32| {
            let [a, r, g, b] = argb.to_be_bytes();
            Color::from_rgba8(r, g, b, a)
        };
        for (from, member, n, to) in [
            (0xffff_0000, "hsvHue", 0.5, "#00ffff"),
            (0xffff_0000, "hsvSaturation", 0.5, "#ff7f7f"),
            (0x80ff_0000, "hsvValue", 0.5, "#80800000"),
            (0xffff_0000, "hslHue", 0.5, "#00ffff"),
            (0xffff_0000, "hslSaturation", 0.5, "#bf4040"),
            (0xffff_0000, "hslLightness", 0.25, "#800000"),
            (0xff33_6699, "hsvHue", 0.1, "#997033"),
            (0xff33_6699, "hsvHue", 1.0, "#993333"),
            (0xff33_6699, "hsvSaturation", 0.25, "#738699"),
            (0x8033_6699, "hsvValue", 0.9, "#804d99e6"),
            (0xff33_6699, "hslHue", 0.1, "#997033"),
            (0xff33_6699, "hslSaturation", 0.9, "#0a66c2"),
            (0x8033_6699, "hslLightness", 0.7, "#808cb3d9"),
            // A grey has no hue, and takes none by its saturation.
            (0xff80_8080, "hsvHue", 0.5, "#808080"),
            (0xff80_8080, "hsvSaturation", 0.5, "#808080"),
            (0xff80_8080, "hslSaturation", 0.5, "#808080"),
            (0xffff_ffff, "hslSaturation", 0.5, "#ffffff"),
            (0xff00_0000, "hsvValue", 0.5, "#808080"),
            // -1 is what a grey's hue reads, and takes the hue away.
            (0x8033_6699, "hsvHue", -1.0, "#80999999"),
            (0x8033_6699, "hslHue", -1.0, "#80666666"),
        ] {
            let given = Value::Color(color(from))
                .with_member(&TypeTag::Color, member, &Value::Real(n))
                .map(|v| v.to_js_string().to_string());
            assert_eq!(given.as_deref(), Some(to), "{from:08x} {member}: {n}");
        }
    }

    /// The setters of a colour refuse what `Qt.hsva` bounds (6.12.1).
    #[test]
    fn a_colour_given_a_hue_or_another_out_of_range_is_none() {
        let c = Value::Color(Color::from_rgba8(0x33, 0x66, 0x99, 0x80));
        for (member, n) in [
            ("hsvHue", 1.5),
            ("hsvHue", -0.25),
            ("hsvHue", -2.0),
            ("hsvHue", f64::NAN),
            ("hsvSaturation", 1.5),
            ("hsvSaturation", -1.0),
            ("hsvValue", 1.000_000_1),
            ("hslHue", -0.5),
            ("hslSaturation", 2.0),
            ("hslLightness", -1.0),
        ] {
            assert_eq!(
                c.with_member(&TypeTag::Color, member, &Value::Real(n)),
                Some(Value::Color(Color::INVALID)),
                "{member}: {n}"
            );
        }
    }

    /// A colour given its hue before it has a saturation keeps it (qml6
    /// 6.12.1), whatever the order.
    #[test]
    fn members_given_together_keep_the_hue() {
        type Given = &'static [(&'static str, f64)];

        let unset = Color::UNWRITTEN;
        let grey = Color::from_rgba8(128, 128, 128, 255);
        let red = Color::from_rgba8(255, 0, 0, 255);
        let blue = Color::from_rgba8(0x33, 0x66, 0x99, 255);
        let cases: [(Color, Given, &str); 14] = [
            (
                unset,
                &[("hsvHue", 0.5), ("hsvSaturation", 1.0), ("hsvValue", 1.0)],
                "#00ffff",
            ),
            (
                unset,
                &[("hsvValue", 1.0), ("hsvSaturation", 1.0), ("hsvHue", 0.5)],
                "#00ffff",
            ),
            (
                unset,
                &[
                    ("hslHue", 0.5),
                    ("hslSaturation", 1.0),
                    ("hslLightness", 0.5),
                ],
                "#00ffff",
            ),
            (
                unset,
                &[
                    ("hsvHue", 0.5),
                    ("a", 0.5),
                    ("hsvSaturation", 1.0),
                    ("hsvValue", 1.0),
                ],
                "#8000ffff",
            ),
            (unset, &[("hsvHue", 0.5), ("hsvSaturation", 1.0)], "#000000"),
            // A colour that was not given has the hue 0, a black none.
            (
                unset,
                &[("hsvSaturation", 1.0), ("hsvValue", 1.0)],
                "#ff0000",
            ),
            (
                Color::BLACK,
                &[("hsvSaturation", 1.0), ("hsvValue", 1.0)],
                "#ffffff",
            ),
            (grey, &[("hsvHue", 0.5), ("hsvSaturation", 1.0)], "#008080"),
            (grey, &[("hsvSaturation", 1.0), ("hsvHue", 0.5)], "#008080"),
            (grey, &[("hslHue", 0.5), ("hslSaturation", 1.0)], "#01ffff"),
            (red, &[("hsvSaturation", 0.0), ("hsvHue", 0.5)], "#ffffff"),
            (red, &[("hsvHue", 0.5), ("hslLightness", 0.25)], "#008080"),
            (blue, &[("hsvHue", -1.0), ("hsvSaturation", 1.0)], "#999999"),
            // A channel given after is one of the colour as it is then.
            (blue, &[("hsvValue", 0.5), ("r", 1.0)], "#ff5580"),
        ];
        for (from, given, to) in cases {
            let mut color = GivenMembers::new(Value::Color(from));
            for (member, n) in given {
                assert!(
                    color
                        .give(&TypeTag::Color, member, &Value::Real(*n))
                        .is_some()
                );
            }
            assert!(
                color
                    .give(&TypeTag::Color, "nope", &Value::Real(1.0))
                    .is_none()
            );
            let given_color = color.into_value().to_js_string().to_string();
            assert_eq!(given_color, to, "{from} {given:?}");
        }
    }

    #[test]
    fn a_colours_hue_and_the_others_read_as_a_script_reads_them() {
        let blue = Color::from_rgba8(0x20, 0x40, 0x80, 255);
        assert_eq!(
            blue.hsv(),
            [0.6111111044883728, 0.7499961853027344, 0.501960813999176]
        );
        assert_eq!(
            blue.hsl(),
            [0.6111111044883728, 0.6000000238418579, 0.3137255012989044]
        );
        let grey = Color::from_rgba8(128, 128, 128, 255);
        assert_eq!(grey.hsv(), [-1.0, 0.0, 0.501960813999176]);
        assert_eq!(grey.hsl(), [-1.0, 0.0, 0.501960813999176]);
        assert_eq!(Color::INVALID.hsv(), [0.0; 3]);
        assert_eq!(Color::INVALID.hsl(), [0.0; 3]);
    }

    #[test]
    fn the_default_font_is_the_application_font() {
        let f = Font::default();
        assert_eq!(f.family.as_str(), Font::DEFAULT_FAMILY);
        assert_eq!((f.read_point_size(), f.read_pixel_size()), (9.0, 12));
    }

    /// A font given a list of one empty name, then a family written
    /// alone, against the same family set as `font.family` sets it.
    pub(crate) fn a_family_written_over_a_list() -> (Font, Font) {
        let mut written = Font::fallback();
        written.set_families(&[Atom::EMPTY]);
        written.family = "Liberation Mono".into();
        let mut set = Font::fallback();
        set.set_family("Liberation Mono".into());
        (written, set)
    }

    #[test]
    fn a_family_written_alone_over_a_list_of_one_name_is_that_family() {
        let (written, set) = a_family_written_over_a_list();
        assert_eq!(written.family_list(), set.family_list());
        assert_eq!(written.fallback_families(), None);
        assert_eq!(written, set);
        // Whatever the name holds: a family is one name, as in Qt.
        let mut listed = written.clone();
        listed.family = "A, B".into();
        let mut text = set.clone();
        text.set_family("A, B".into());
        assert_eq!(listed, text);
        assert_eq!(listed.family_list(), FamilyList::list(&["A, B".into()]));
    }

    #[test]
    fn a_font_has_one_size_and_reads_it_in_both_units() {
        let font = Value::Font(Arc::default());
        let size = |v: &Value| match v {
            Value::Font(f) => (
                f.point_size,
                f.pixel_size,
                f.read_point_size(),
                f.read_pixel_size(),
            ),
            _ => unreachable!(),
        };
        let px = font
            .with_member(&TypeTag::Font, "pixelSize", &Value::Int(20))
            .unwrap();
        assert_eq!(size(&px), (-1.0, 20, 15.0, 20));
        // A point size does not take a pixel size's place.
        let both = px
            .with_member(&TypeTag::Font, "pointSize", &Value::Real(9.0))
            .unwrap();
        assert_eq!(size(&both), (-1.0, 20, 15.0, 20));
        // Points read as whole pixels, cut: 20 pt is 26.67 px.
        let pt = font
            .with_member(&TypeTag::Font, "pointSize", &Value::Real(20.0))
            .unwrap();
        assert_eq!(size(&pt), (20.0, -1, 20.0, 26));
    }

    #[test]
    fn a_member_takes_what_qt_s_member_takes() {
        let on = |ty: &TypeTag, name: &str, v: &Value| {
            let is = ty.default_value().with_member(ty, name, v)?;
            is.member(name).map(|v| v.to_number())
        };
        let int = |v: &Value| on(&TypeTag::Font, "weight", v);
        for (v, is) in [
            (Value::Real(3.6), 4.0),
            (Value::Real(2.5), 3.0),
            (Value::String("12".into()), 12.0),
            (Value::Bool(true), 1.0),
            (Value::Int(0), 1.0),
            (Value::Int(2000), 1000.0),
        ] {
            assert_eq!(int(&v), Some(is), "{v:?}");
        }
        let point = |v: &Value| on(&TypeTag::Point, "x", v);
        let vector = |v: &Value| on(&TypeTag::Vector3d, "x", v);
        for (v, is) in [
            (Value::Null, 0.0),
            (Value::Real(3.5), 3.5),
            (Value::String("12".into()), 12.0),
            (Value::list(Vec::new()), 0.0),
        ] {
            assert_eq!(point(&v), Some(is), "{v:?}");
            assert_eq!(vector(&v), Some(is), "{v:?}");
            if !matches!(v, Value::Real(_) | Value::String(_)) {
                assert_eq!(int(&v), None, "{v:?}");
            }
        }
        for v in [Value::String("x".into()), Value::Real(f64::NAN)] {
            assert!(point(&v).is_some_and(f64::is_nan), "{v:?}");
            assert_eq!(int(&v), None, "{v:?}");
        }
        for (ty, name) in [
            (TypeTag::Font, "weight"),
            (TypeTag::Font, "bold"),
            (TypeTag::Font, "family"),
            (TypeTag::Font, "capitalization"),
            (TypeTag::Font, "features"),
            (TypeTag::Point, "x"),
            (TypeTag::Size, "width"),
            (TypeTag::Rect, "x"),
            (TypeTag::Vector3d, "x"),
            (TypeTag::Color, "r"),
            (TypeTag::Color, "hsvHue"),
        ] {
            let with = ty.default_value().with_member(&ty, name, &Value::Undefined);
            assert_eq!(with, None, "{name}");
        }
    }

    #[test]
    fn a_font_ignores_a_size_that_is_none() {
        let font = Value::Font(Arc::default())
            .with_member(&TypeTag::Font, "pixelSize", &Value::Int(11))
            .unwrap();
        for v in [Value::Int(0), Value::Int(-3), Value::Real(0.4)] {
            assert!(Value::ignores_member(&TypeTag::Font, "pixelSize", &v));
            let with = font.with_member(&TypeTag::Font, "pixelSize", &v);
            assert_eq!(with.as_ref(), Some(&font), "{v:?}");
        }
        assert!(!Value::ignores_member(
            &TypeTag::Font,
            "pixelSize",
            &Value::Undefined
        ));
    }

    #[test]
    fn a_font_s_size_is_its_pixel_size() {
        let font = Value::Font(Arc::new(Font::default()));
        let sized = font
            .with_member(&TypeTag::Font, "size", &Value::Int(24))
            .unwrap();
        assert_eq!(sized.member("pixelSize"), Some(Value::Int(24)));
        let pixels = font
            .with_member(&TypeTag::Font, "pixelSize", &Value::Int(24))
            .unwrap();
        assert_eq!(pixels.member("size"), Some(Value::Int(24)));
    }
}
