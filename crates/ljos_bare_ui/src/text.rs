//! `Text`, laid out by `ljos_glyphs` over glyphs baked when the program was
//! built, as the desktop's (`ljos_quick`) is laid out by its text engine:
//! the same properties, defaults and numbers, so a label measures and sits
//! the same on both (docs/research/16-small-devices.md, "Baked glyphs").
//!
//! The program hands the bake over once, before it makes its items
//! ([`set_glyphs`]), and draws with [`BakedGlyphs`], which gives the tile
//! renderer each glyph's mask from the same bake. A style the bake does not
//! have is drawn in the nearest one it has; a character it does not have,
//! as the font's replacement glyph.
//!
//! Left out, as no program a device runs uses them or they need what a
//! device does not have:
//!
//! - text that is more than plain: `textFormat` is kept and every text is
//!   read as plain, so `StyledText`, `RichText` and Markdown show their
//!   markup; links (`linkColor`, `hoveredLink`, `linkActivated`,
//!   `linkHovered`, `linkAt`) and `baseUrl` with them;
//! - `fontSizeMode`, `minimumPixelSize` and `minimumPointSize`, which lay
//!   text out at sizes nobody baked;
//! - `lineLaidOut` and `forceLayout()`: text is measured as it changes;
//! - `renderType` and `renderTypeQuality`;
//! - `font.underline`, `font.strikeout` and `font.overline`;
//! - `font.features` (OpenType features such as `tnum`) is kept and not
//!   applied: the bake shapes without them;
//! - right-to-left text: an alignment nobody gave is the left;
//! - `AlignJustify`, which aligns left;
//! - the system's text size (`Font.scaleWithSystem`).

use alloc::borrow::Cow;
use alloc::format;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_engine::{
    Atom, Color, Cx, Engine, EngineError, Font, LjosObject, LjosType, LogLevel, MetaBuilder,
    MetaObject, MetaRef, ObjectId, PropIndex, SignalIndex, Value, Version, WriteKind, ljos_impl,
};
use ljos_glyphs::{
    Align, Bake, Coverage, Elide, Face, FormatError, Layout, LineHeight, Params, Spacing, StyleKey,
    Wrap,
};
use ljos_render::kurbo::{Rect, Size, Vec2};
use ljos_render::peniko::{Blob, FontData};
use ljos_render::{
    Decorations, DisplayListBuilder, GlyphMask, GlyphMasks, GlyphRun, PositionedGlyph,
};
use ljos_runtime::sync::OnceLock;

use crate::item::{Item, is_unset, num, size_follows_implicit};
use crate::rectangle::to_rgba;

/// `Text.horizontalAlignment` and `Text.verticalAlignment`
/// (`Qt.AlignmentFlag`), the desktop's numbers.
pub mod align {
    pub const LEFT: i32 = 0x1;
    pub const RIGHT: i32 = 0x2;
    pub const H_CENTER: i32 = 0x4;
    pub const JUSTIFY: i32 = 0x8;
    pub const TOP: i32 = 0x20;
    pub const BOTTOM: i32 = 0x40;
    pub const V_CENTER: i32 = 0x80;
}

/// `Text.wrapMode`.
pub mod wrap_mode {
    pub const NO_WRAP: i32 = 0;
    pub const WORD_WRAP: i32 = 1;
    pub const WRAP_ANYWHERE: i32 = 3;
    pub const WRAP: i32 = 4;
}

/// `Text.elide`.
pub mod elide {
    pub const LEFT: i32 = 0;
    pub const RIGHT: i32 = 1;
    pub const MIDDLE: i32 = 2;
    pub const NONE: i32 = 3;
}

/// `Text.lineHeightMode`.
pub mod line_height_mode {
    pub const PROPORTIONAL: i32 = 0;
    pub const FIXED: i32 = 1;
}

/// `Text.textFormat`.
pub mod text_format {
    pub const PLAIN_TEXT: i32 = 0;
    pub const RICH_TEXT: i32 = 1;
    pub const AUTO_TEXT: i32 = 2;
    pub const MARKDOWN_TEXT: i32 = 3;
    pub const STYLED_TEXT: i32 = 4;
}

/// `Text` as `QtQuick` names it; `Ljos.Ui` has it as [`face`], with its
/// alignment, wrapping and format called `align`, `wrap` and `format`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Text",
    extends = Item,
    enums = text_enums,
    readonly_inherited(implicit_width, implicit_height)
)]
pub struct Text {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub text: Atom,
    #[ljos(notify)]
    pub color: Color,
    #[ljos(notify)]
    pub font: Font,
    /// `Text.Normal` (0), `Outline`, `Raised` or `Sunken`: a second copy of
    /// the text in `styleColor`, one pixel off, drawn behind it.
    #[ljos(notify, enumeration = "TextStyle")]
    pub style: i32,
    #[ljos(notify)]
    pub style_color: Color,
    /// [`align`] `LEFT`, `RIGHT`, `H_CENTER` or `JUSTIFY`.
    #[ljos(
        notify, enumeration = "HAlignment",
        reset = ljos_engine::Reset::Follow(natural_alignment)
    )]
    pub horizontal_alignment: i32,
    /// `horizontalAlignment` as it is applied.
    #[ljos(notify, readonly, enumeration = "HAlignment")]
    pub effective_horizontal_alignment: i32,
    /// [`align`] `TOP`, `BOTTOM` or `V_CENTER`.
    #[ljos(notify, enumeration = "VAlignment")]
    pub vertical_alignment: i32,
    /// [`wrap_mode`].
    #[ljos(notify, enumeration = "WrapMode")]
    pub wrap_mode: i32,
    /// [`elide`].
    #[ljos(notify, enumeration = "TextElideMode")]
    pub elide: i32,
    /// At most this many lines are shown.
    #[ljos(notify, reset)]
    pub maximum_line_count: i32,
    #[ljos(notify)]
    pub line_height: f64,
    /// [`line_height_mode`].
    #[ljos(notify, enumeration = "LineHeightMode")]
    pub line_height_mode: i32,
    #[ljos(notify, readonly)]
    pub content_width: f64,
    #[ljos(notify, readonly)]
    pub content_height: f64,
    #[ljos(notify, readonly)]
    pub line_count: i32,
    #[ljos(notify, readonly)]
    pub truncated: bool,
    /// [`text_format`]. Kept: every text is read as plain here.
    #[ljos(notify, enumeration = "TextFormat")]
    pub text_format: i32,
    #[ljos(notify, reset)]
    pub padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub left_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub top_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub right_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub bottom_padding: f64,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            // Text is antialiased unless told otherwise, as in Qt.
            item: Item {
                antialiasing: true,
                ..Item::default()
            },
            text: Atom::EMPTY,
            color: Color::BLACK,
            font: Font::default(),
            style: 0,
            style_color: Color::BLACK,
            horizontal_alignment: align::LEFT,
            effective_horizontal_alignment: align::LEFT,
            vertical_alignment: align::TOP,
            wrap_mode: wrap_mode::NO_WRAP,
            elide: elide::NONE,
            // Qt's "no limit".
            maximum_line_count: i32::MAX,
            line_height: 1.0,
            line_height_mode: line_height_mode::PROPORTIONAL,
            content_width: 0.0,
            content_height: 0.0,
            // Empty text is still one line.
            line_count: 1,
            truncated: false,
            text_format: text_format::AUTO_TEXT,
            padding: 0.0,
            left_padding: 0.0,
            top_padding: 0.0,
            right_padding: 0.0,
            bottom_padding: 0.0,
        }
    }
}

#[ljos_impl]
impl Text {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_text(cx.engine, cx.this)?;
        // Qt's text knows its size by the time `Component.onCompleted`
        // runs, and again in the change that moved it: one effect reads the
        // inputs now and on every change after, and writes what they
        // measure.
        let obj = cx.this;
        cx.engine.effect_now_in(obj, move |e| {
            let t = Inputs::read(e, obj);
            if let Err(err) = e.untrack(|| write_measured(e, obj, &t)) {
                e.log(LogLevel::Warning, "qml", format!("Text: {err}"));
            }
        })?;
        Ok(())
    }

    /// `contentWidth` or `contentHeight` moved, or both did: told once,
    /// after both have their new values.
    #[ljos(signal, name = "contentSizeChanged")]
    fn content_size_changed();
}

/// The enums of `Text`, the desktop's keys and numbers.
fn text_enums() -> crate::EnumTable {
    use crate::keys;
    vec![
        (
            "HAlignment",
            keys(&[
                ("AlignLeft", align::LEFT),
                ("AlignRight", align::RIGHT),
                ("AlignHCenter", align::H_CENTER),
                ("AlignJustify", align::JUSTIFY),
            ]),
        ),
        (
            "VAlignment",
            keys(&[
                ("AlignTop", align::TOP),
                ("AlignBottom", align::BOTTOM),
                ("AlignVCenter", align::V_CENTER),
            ]),
        ),
        (
            "TextElideMode",
            keys(&[
                ("ElideLeft", elide::LEFT),
                ("ElideRight", elide::RIGHT),
                ("ElideMiddle", elide::MIDDLE),
                ("ElideNone", elide::NONE),
            ]),
        ),
        (
            "WrapMode",
            keys(&[
                ("NoWrap", wrap_mode::NO_WRAP),
                ("WordWrap", wrap_mode::WORD_WRAP),
                ("WrapAnywhere", wrap_mode::WRAP_ANYWHERE),
                ("WrapAtWordBoundaryOrAnywhere", wrap_mode::WRAP),
                ("Wrap", wrap_mode::WRAP),
            ]),
        ),
        (
            "LineHeightMode",
            keys(&[
                ("ProportionalHeight", line_height_mode::PROPORTIONAL),
                ("FixedHeight", line_height_mode::FIXED),
            ]),
        ),
        (
            "TextStyle",
            keys(&[("Normal", 0), ("Outline", 1), ("Raised", 2), ("Sunken", 3)]),
        ),
        (
            "TextFormat",
            keys(&[
                ("PlainText", text_format::PLAIN_TEXT),
                ("RichText", text_format::RICH_TEXT),
                ("AutoText", text_format::AUTO_TEXT),
                ("MarkdownText", text_format::MARKDOWN_TEXT),
                ("StyledText", text_format::STYLED_TEXT),
            ]),
        ),
    ]
}

/// `Font` (QtQuick): the names of what a font's members hold, `Font.Bold`,
/// `Font.DemiBold`, the desktop's numbers. Nothing is ever made of it.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Font", uncreatable, enums = font_enums)]
pub struct FontEnums {}

fn font_enums() -> crate::EnumTable {
    use crate::keys;
    vec![
        (
            "FontWeight",
            keys(&[
                ("Thin", 100),
                ("ExtraLight", 200),
                ("Light", 300),
                ("Normal", 400),
                ("Medium", 500),
                ("DemiBold", 600),
                ("Bold", 700),
                ("ExtraBold", 800),
                ("Black", 900),
            ]),
        ),
        (
            "Capitalization",
            keys(&[
                ("MixedCase", 0),
                ("AllUppercase", 1),
                ("AllLowercase", 2),
                ("SmallCaps", 3),
                ("Capitalize", 4),
            ]),
        ),
        (
            "HintingPreference",
            keys(&[
                ("PreferDefaultHinting", 0),
                ("PreferNoHinting", 1),
                ("PreferVerticalHinting", 2),
                ("PreferFullHinting", 3),
            ]),
        ),
        (
            "Style",
            keys(&[("StyleNormal", 0), ("StyleItalic", 1), ("StyleOblique", 2)]),
        ),
    ]
}

/// `Ljos.Ui`'s `Text`: the same native with its alignment, wrapping and
/// format called `align`, `wrap` and `format`, as on the desktop.
pub fn face() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("Text")
            .module("Ljos.Ui")
            .face(Text::static_meta())
            .rename("horizontalAlignment", "align")
            .rename("wrapMode", "wrap")
            .rename("textFormat", "format")
            .build()
    })
}

/// Registers `Text` and `Font` under `QtQuick`, and the face and `Font`
/// under `Ljos.Ui`.
pub fn register_text(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [Text]));
    engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [FontEnums]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [FontEnums]));
    engine.register_type("Ljos.Ui", Version::new(1, 0), MetaRef::Static(face()));
}

/// The bake an engine's text is laid out with ([`set_glyphs`]).
#[derive(Default)]
struct Installed(RefCell<Option<Glyphs>>);

/// A bake and, for each of its faces, the font a glyph run names it by.
struct Glyphs {
    bake: Bake<'static>,
    fonts: Vec<FontData>,
}

/// Lays `engine`'s text out with the glyphs baked into `blob` (`ljos
/// glyphs`, or `ljos_glyphs_bake`), read where it lies: a program passes
/// what it included from flash. Called before the items are made; a text
/// made before it measures nothing until its inputs change.
pub fn set_glyphs(engine: &Engine, blob: &'static [u8]) -> Result<(), FormatError> {
    let bake = Bake::open(blob)?;
    // One blob for every face: a face is told apart by its index.
    let data = Blob::new(Arc::new(blob));
    let fonts = (0..bake.face_count())
        .map(|i| FontData::new(data.clone(), i as u32))
        .collect();
    *engine.extension::<Installed>().0.borrow_mut() = Some(Glyphs { bake, fonts });
    Ok(())
}

/// The bake [`set_glyphs`] gave `engine`.
pub fn glyphs(engine: &Engine) -> Option<Bake<'static>> {
    engine
        .extension::<Installed>()
        .0
        .borrow()
        .as_ref()
        .map(|g| g.bake)
}

/// Pixel size a font is set at: `pixelSize` wins over `pointSize`, and a
/// point size is set at the nearest whole pixel size, as on the desktop.
pub fn pixel_size(f: &Font) -> f64 {
    if f.pixel_size > 0 {
        f64::from(f.pixel_size)
    } else if f.point_size > 0.0 {
        libm::round(ljos_runtime::points_to_pixels(f.point_size)).max(1.0)
    } else {
        Font::DEFAULT_POINT_SIZE * ljos_runtime::Platform::CURRENT.logical_dpi() / 72.0
    }
}

/// The face of `bake` that sets text in `f`, and its index: the one baked
/// for it, otherwise the nearest.
pub fn face_for(bake: &Bake<'static>, f: &Font) -> Option<(usize, Face<'static>)> {
    let key = StyleKey {
        family: f.family.as_str(),
        weight: f.weight.clamp(1, 1000) as u16,
        italic: f.italic,
        size_64: libm::round(pixel_size(f) * 64.0) as u32,
    };
    let face = bake.find(&key).or_else(|| bake.nearest(&key))?;
    let index = bake.faces().position(|x| x.key() == face.key())?;
    Some((index, face))
}

fn natural_alignment(_engine: &Engine, _obj: ObjectId, _p: PropIndex) -> Value {
    Value::Int(align::LEFT)
}

fn all_padding(engine: &Engine, obj: ObjectId, _side: PropIndex) -> Value {
    engine.read(obj, Text::PADDING.index)
}

/// A `Text`'s side paddings, in the order [`Inputs`] keeps them.
const SIDES: [PropIndex; 4] = [
    Text::LEFT_PADDING.index,
    Text::TOP_PADDING.index,
    Text::RIGHT_PADDING.index,
    Text::BOTTOM_PADDING.index,
];

/// What completing a `Text` binds: each when something first reads it, as
/// the layout works the same out for itself ([`Inputs::read`]).
fn init_text(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    for side in SIDES {
        if is_unset(engine, obj, side) {
            engine.bind_on_read(obj, side, |e, obj, side| {
                e.bind(obj, side, move |e| e.read(obj, Text::PADDING.index))
            })?;
        }
    }
    // Without layout mirroring the effective alignment is the alignment.
    engine.bind_on_read(
        obj,
        Text::EFFECTIVE_HORIZONTAL_ALIGNMENT.index,
        |e, obj, p| {
            e.bind_initial(obj, p, move |e| {
                e.read(obj, Text::HORIZONTAL_ALIGNMENT.index)
            })
        },
    )
}

/// Everything a Text's layout and paint depend on.
struct Inputs {
    text: Atom,
    color: Color,
    text_style: i32,
    style_color: Color,
    /// The face, and its index in the bake; none without a bake.
    face: Option<(usize, Face<'static>)>,
    h_align: i32,
    v_align: i32,
    /// `[left, top, right, bottom]` padding.
    pad: [f64; 4],
    params: Params,
    /// The item's height when the text is not aligned to the top (it moves
    /// the baseline), otherwise 0 so a height change costs nothing.
    align_height: f64,
}

/// A length in pixels in 1/64 pixel, as `ljos_glyphs` counts.
fn to_64(px: f64) -> i32 {
    libm::round(px * 64.0) as i32
}

fn from_64(v: i32) -> f64 {
    f64::from(v) / 64.0
}

impl Inputs {
    /// Reads the text properties (tracked). The item's size is only read
    /// where it changes the result, so moving or resizing a plain label
    /// does not lay it out again.
    fn read(engine: &Engine, obj: ObjectId) -> Self {
        let [
            h_align,
            v_align,
            wrap_v,
            elide_v,
            line_height,
            max_lines,
            left,
            top_pad,
            right,
            bottom,
            written,
            font,
            color_v,
            style_v,
            style_color_v,
            line_height_mode,
            padding,
        ] = engine.read_values_unless_bound_on_read(
            obj,
            [
                Text::HORIZONTAL_ALIGNMENT.index,
                Text::VERTICAL_ALIGNMENT.index,
                Text::WRAP_MODE.index,
                Text::ELIDE.index,
                Text::LINE_HEIGHT.index,
                Text::MAXIMUM_LINE_COUNT.index,
                Text::LEFT_PADDING.index,
                Text::TOP_PADDING.index,
                Text::RIGHT_PADDING.index,
                Text::BOTTOM_PADDING.index,
                Text::TEXT.index,
                Text::FONT.index,
                Text::COLOR.index,
                Text::STYLE.index,
                Text::STYLE_COLOR.index,
                Text::LINE_HEIGHT_MODE.index,
                Text::PADDING.index,
            ],
        );
        let padding = padding.unwrap_or_default().to_number();
        let side = |v: Option<Value>| v.map_or(padding, |v| v.to_number());
        let pad = [left, top_pad, right, bottom].map(side);
        let written = written.unwrap_or_default().to_js_string();
        let int = |v: Option<Value>| v.unwrap_or_default().to_number() as i32;
        let h_align = h_align.map_or(align::LEFT, |v| v.to_number() as i32);
        let v_align = int(v_align);
        let wrap = match int(wrap_v) {
            wrap_mode::WORD_WRAP => Wrap::Word,
            wrap_mode::WRAP_ANYWHERE => Wrap::Anywhere,
            wrap_mode::WRAP => Wrap::WordOrAnywhere,
            _ => Wrap::None,
        };
        let elide = match int(elide_v) {
            elide::LEFT => Elide::Left,
            elide::RIGHT => Elide::Right,
            elide::MIDDLE => Elide::Middle,
            _ => Elide::None,
        };
        let line_height = line_height.unwrap_or_default().to_number();
        let max_lines = int(max_lines);
        // Qt wraps and elides to a width the item was given, never to the
        // one it took from the text itself. An empty text is one empty
        // line in any room, so its room is not read.
        let own = |horizontal: bool, p| {
            let size = num(engine, obj, p);
            (!size_follows_implicit(engine, obj, horizontal)).then_some(size)
        };
        let constrained = !written.is_empty() && (wrap != Wrap::None || elide != Elide::None);
        let width = if constrained {
            own(true, Item::WIDTH.index).map(|w| (w - pad[0] - pad[2]).max(0.0))
        } else {
            None
        };
        let height = if elide == Elide::Right && width.is_some() {
            own(false, Item::HEIGHT.index).map(|h| (h - pad[1] - pad[3]).max(0.0))
        } else {
            None
        };
        let font = match font {
            Some(Value::Font(f)) => f,
            _ => Arc::new(Font::default()),
        };
        let text = match font.drawn(written.as_str()) {
            Cow::Borrowed(_) => written,
            Cow::Owned(drawn) => Atom::from(drawn.as_str()),
        };
        let face = glyphs_face(engine, &font);
        let color = |v: Option<Value>, or: Color| match v {
            Some(Value::Color(c)) => c,
            _ => or,
        };
        let top = v_align & (align::BOTTOM | align::V_CENTER) == 0;
        Inputs {
            text,
            color: color(color_v, Color::BLACK),
            text_style: int(style_v),
            style_color: color(style_color_v, Color::BLACK),
            face,
            h_align,
            v_align,
            pad,
            params: Params {
                width_64: width.map(to_64),
                height_64: height.map(to_64),
                wrap,
                elide,
                // 0 is "all of them", and what Qt does with a limit of zero
                // or less.
                max_lines: if max_lines == i32::MAX {
                    0
                } else {
                    max_lines.max(0) as u32
                },
                line_height: if int(line_height_mode) == line_height_mode::FIXED {
                    LineHeight::Fixed(to_64(line_height.max(0.0)) as u32)
                } else {
                    LineHeight::Scaled(to_64(line_height.max(0.0)) as u32)
                },
                // Lines are placed in the item by the paint, as on the
                // desktop, which aligns them in the item's own width.
                align: Align::Left,
                spacing: Spacing {
                    letter_64: to_64(font.letter_spacing),
                    word_64: to_64(font.word_spacing),
                },
            },
            align_height: if top {
                0.0
            } else {
                (num(engine, obj, Item::HEIGHT.index) - pad[1] - pad[3]).max(0.0)
            },
        }
    }

    fn layout(&self) -> Option<Layout<'static>> {
        let (_, face) = self.face?;
        Some(ljos_glyphs::layout::layout(
            &face,
            self.text.as_str(),
            &self.params,
        ))
    }
}

fn glyphs_face(engine: &Engine, f: &Font) -> Option<(usize, Face<'static>)> {
    let installed = engine.extension::<Installed>();
    let g = installed.0.borrow();
    face_for(&g.as_ref()?.bake, f)
}

/// What a Text measures, in the properties that say it, in this order.
const MEASURED: [PropIndex; 7] = [
    Item::IMPLICIT_WIDTH.index,
    Item::IMPLICIT_HEIGHT.index,
    Text::CONTENT_WIDTH.index,
    Text::CONTENT_HEIGHT.index,
    Text::LINE_COUNT.index,
    Text::TRUNCATED.index,
    Item::BASELINE_OFFSET.index,
];

/// Lays `t` out and says what that makes each of [`MEASURED`].
fn measured_values(t: &Inputs) -> [Value; 7] {
    let [left, top, right, bottom] = t.pad;
    let (natural, implicit, content_w, content_h, lines, truncated, baseline) = match t.layout() {
        Some(l) => (
            from_64(l.natural_width_64),
            from_64(l.implicit_height_64),
            from_64(l.content_width_64),
            from_64(l.content_height_64),
            l.lines.len().max(1) as i32,
            l.truncated,
            l.lines
                .first()
                .map_or(0.0, |line| from_64(line.baseline_64)),
        ),
        None => (0.0, 0.0, 0.0, 0.0, 1, false, 0.0),
    };
    let shift = vertical_offset(t.v_align, t.align_height, content_h);
    [
        Value::Real(natural + left + right),
        Value::Real(implicit + top + bottom),
        Value::Real(content_w),
        Value::Real(content_h),
        Value::Int(lines),
        Value::Bool(truncated),
        Value::Real(top + baseline + shift),
    ]
}

/// Lays `t` out and writes what it measures on `obj`, telling
/// `contentSizeChanged` once after all are written, as on qml6.
fn write_measured(engine: &Engine, obj: ObjectId, t: &Inputs) -> Result<(), EngineError> {
    let values = measured_values(t);
    let content_was = engine.with(obj, |x: &Text| [x.content_width, x.content_height])?;
    engine.batch(|| -> Result<(), EngineError> {
        for (p, v) in MEASURED.into_iter().zip(values) {
            // A binding the program put on one stays, as the desktop's
            // (features/layouts/implicit-size-binding.feature).
            if !engine.read(obj, p).change_equals(&v) {
                engine.write_internal(obj, p, v, WriteKind::Layout)?;
            }
        }
        Ok(())
    })?;
    let content = engine.with(obj, |x: &Text| [x.content_width, x.content_height])?;
    if content != content_was {
        engine.emit(obj, content_size_changed_signal(), &[])?;
    }
    Ok(())
}

/// `contentSizeChanged` of a Text (and of the types made from it: the
/// signal tables are flattened, so the index is theirs too).
fn content_size_changed_signal() -> SignalIndex {
    static INDEX: OnceLock<SignalIndex> = OnceLock::new();
    *INDEX.get_or_init(|| {
        Text::static_meta()
            .signal_index("contentSizeChanged")
            .expect("declared by Text")
    })
}

/// Where the copies of the text in `styleColor` go for a `Text.style`:
/// `Outline` is one pixel in each direction, `Raised` one pixel down and
/// `Sunken` one pixel up. Painted before the text, so it covers them.
fn style_offsets(text_style: i32) -> &'static [Vec2] {
    const OUTLINE: [Vec2; 4] = [
        Vec2::new(0.0, -1.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(1.0, 0.0),
    ];
    const RAISED: [Vec2; 1] = [Vec2::new(0.0, 1.0)];
    const SUNKEN: [Vec2; 1] = [Vec2::new(0.0, -1.0)];
    match text_style {
        1 => &OUTLINE,
        2 => &RAISED,
        3 => &SUNKEN,
        _ => &[],
    }
}

/// How far down the text starts in an item of `height`.
fn vertical_offset(v_align: i32, height: f64, content_height: f64) -> f64 {
    if v_align & align::BOTTOM != 0 {
        height - content_height
    } else if v_align & align::V_CENTER != 0 {
        (height - content_height) / 2.0
    } else {
        0.0
    }
}

/// Where a line `line_width` wide starts in an item of `width`.
fn horizontal_offset(h_align: i32, width: f64, line_width: f64) -> f64 {
    let free = width - line_width;
    if h_align & align::RIGHT != 0 {
        free
    } else if h_align & align::H_CENTER != 0 {
        free / 2.0
    } else {
        0.0
    }
}

/// Paints `obj`, a `Text`, at `size` (tracked: the scene's content effect
/// for the item calls it): one glyph run a line, in the face's font.
pub fn paint(engine: &Engine, obj: ObjectId, size: Size, out: &mut DisplayListBuilder) {
    let t = Inputs::read(engine, obj);
    if t.text.is_empty() || t.color.a == 0 {
        return;
    }
    let (Some((index, face)), Some(l)) = (t.face, t.layout()) else {
        return;
    };
    let Some(font) = engine
        .extension::<Installed>()
        .0
        .borrow()
        .as_ref()
        .and_then(|g| g.fonts.get(index).cloned())
    else {
        return;
    };
    let [pad_l, pad_t, pad_r, pad_b] = t.pad;
    let avail_w = (size.width - pad_l - pad_r).max(0.0);
    let avail_h = (size.height - pad_t - pad_b).max(0.0);
    let top = pad_t + vertical_offset(t.v_align, avail_h, from_64(l.content_height_64));
    let color = to_rgba(t.color);
    let shadow = to_rgba(t.style_color);
    let em = face.size_64() as f32 / 64.0;
    for line in &l.lines {
        let left = pad_l + horizontal_offset(t.h_align, avail_w, from_64(line.width_64));
        let baseline = from_64(line.baseline_64);
        let mut glyphs = Vec::with_capacity(line.glyphs.len());
        let mut bounds: Option<Rect> = None;
        for p in &l.glyphs[line.glyphs.clone()] {
            let g = face.glyph(p.glyph);
            // A space has no ink: nothing to ask the renderer for.
            if g.width == 0 || g.height == 0 {
                continue;
            }
            let x = from_64(line.x_64 + p.x_64);
            glyphs.push(PositionedGlyph {
                id: p.glyph,
                x: x as f32,
                y: baseline as f32,
            });
            let x0 = x + f64::from(g.left);
            let y0 = baseline - f64::from(g.top);
            let ink = Rect::new(x0, y0, x0 + f64::from(g.width), y0 + f64::from(g.height));
            bounds = Some(bounds.map_or(ink, |b| b.union(ink)));
        }
        let Some(bounds) = bounds else {
            continue;
        };
        // A glyph lands on the whole pixel nearest its pen: half a pixel
        // either way.
        let bounds = bounds.inflate(1.0, 1.0);
        let run = Arc::new(GlyphRun::new(
            font.clone(),
            em,
            glyphs,
            baseline as f32,
            bounds,
        ));
        for by in style_offsets(t.text_style) {
            out.glyphs(
                Arc::clone(&run),
                Vec2::new(left, top) + *by,
                shadow,
                Decorations::default(),
            );
        }
        out.glyphs(run, Vec2::new(left, top), color, Decorations::default());
    }
}

/// The tile renderer's glyphs from a bake: each glyph's baked mask, at the
/// whole pixel nearest its pen, as [`ljos_glyphs::Layout::masks`] places
/// them. Runs whose font is not this bake's have no masks.
pub struct BakedGlyphs {
    bake: Bake<'static>,
    /// One byte a pixel, for an A4 mask: reused, as big as the biggest
    /// glyph drawn.
    scratch: Vec<u8>,
}

impl BakedGlyphs {
    /// Masks from the glyphs baked into `blob`, the blob given to
    /// [`set_glyphs`].
    pub fn new(blob: &'static [u8]) -> Result<Self, FormatError> {
        Ok(Self {
            bake: Bake::open(blob)?,
            scratch: Vec::new(),
        })
    }
}

impl core::fmt::Debug for BakedGlyphs {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("BakedGlyphs")
            .field("faces", &self.bake.face_count())
            .finish_non_exhaustive()
    }
}

impl GlyphMasks for BakedGlyphs {
    fn mask(
        &mut self,
        run: &GlyphRun,
        glyph: u32,
        _size_px: f32,
        phase: [f32; 2],
    ) -> Option<GlyphMask<'_>> {
        if run.font.data.data().as_ptr() != self.bake.bytes().as_ptr() {
            return None;
        }
        let face = self.bake.face(run.font.index as usize)?;
        let g = face.glyph(glyph);
        let data = face.mask(glyph);
        let (w, h) = (usize::from(g.width), usize::from(g.height));
        let coverage: &[u8] = match face.coverage() {
            Coverage::A8 => data.get(..w * h)?,
            Coverage::A4 => {
                let row = Coverage::A4.row_len(g.width);
                self.scratch.clear();
                self.scratch.resize(w * h, 0);
                for y in 0..h {
                    for x in 0..w {
                        let byte = *data.get(y * row + x / 2)?;
                        let nibble = if x % 2 == 0 { byte >> 4 } else { byte & 0x0f };
                        self.scratch[y * w + x] = nibble * 17;
                    }
                }
                &self.scratch
            }
        };
        // The pen on the nearest whole pixel, as a layout's masks are.
        let round = |p: f32| i32::from(p >= 0.5);
        Some(GlyphMask {
            width: u32::from(g.width),
            height: u32::from(g.height),
            left: i32::from(g.left) + round(phase[0]),
            top: round(phase[1]) - i32::from(g.top),
            coverage,
        })
    }
}
