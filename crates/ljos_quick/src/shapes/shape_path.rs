//! `ShapePath`: a `Path` with how it is filled and outlined.
//!
//! [`PathPaint`] is what one comes to when its Shape is painted. Qt's
//! rules, each checked on qml6:
//!
//! - the fill comes first and the outline over it;
//! - a path that is not closed is filled as if it were, and not outlined
//!   along the closing line;
//! - a stroke of no width, or less, is not drawn;
//! - a dash pattern and its offset count in stroke widths, and only
//!   `ShapePath.DashLine` uses them;
//! - `fillGradient` wins over `fillItem`, and `fillItem` over `fillColor`,
//!   whatever its alpha; an item that is not a texture (neither an Image,
//!   a ShaderEffectSource nor an item with a layer) leaves `fillColor`;
//! - a fill item's picture lies from the Shape's origin, one texture pixel
//!   to a pixel, and its edge pixels carry on past it unless a
//!   ShaderEffectSource repeats;
//! - `fillTransform` moves the picture or the gradient into the Shape, and
//!   leaves a plain colour as it is.

use std::sync::Arc;

use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosObject, LogLevel, ObjectId, Value, WriteKind, ljos_impl,
};
use ljos_render::kurbo::{Affine, BezPath, Cap, Join, Stroke};
use ljos_render::{Brush, FillRule, ImageBrush, ShaderTexture};

use super::path::{Path, PathGeometry, geometry};
use crate::enums::EnumTable;
use crate::item::num;
use crate::rectangle::to_rgba;
use crate::shader_effect::Texture;

/// `ShapePath.OddEvenFill`, the default.
pub const ODD_EVEN_FILL: i32 = 0;
/// `ShapePath.WindingFill`.
pub const WINDING_FILL: i32 = 1;

/// `ShapePath.MiterJoin`.
pub const MITER_JOIN: i32 = 0;
/// `ShapePath.BevelJoin`, the default.
pub const BEVEL_JOIN: i32 = 64;
/// `ShapePath.RoundJoin`.
pub const ROUND_JOIN: i32 = 128;

/// `ShapePath.FlatCap`.
pub const FLAT_CAP: i32 = 0;
/// `ShapePath.SquareCap`, the default.
pub const SQUARE_CAP: i32 = 16;
/// `ShapePath.RoundCap`.
pub const ROUND_CAP: i32 = 32;

/// `ShapePath.SolidLine`, the default.
pub const SOLID_LINE: i32 = 1;
/// `ShapePath.DashLine`.
pub const DASH_LINE: i32 = 2;

pub(crate) fn shape_path_enums() -> EnumTable {
    vec![
        (
            "FillRule",
            vec![
                ("OddEvenFill", i64::from(ODD_EVEN_FILL)),
                ("WindingFill", i64::from(WINDING_FILL)),
            ],
        ),
        (
            "JoinStyle",
            vec![
                ("MiterJoin", i64::from(MITER_JOIN)),
                ("BevelJoin", i64::from(BEVEL_JOIN)),
                ("RoundJoin", i64::from(ROUND_JOIN)),
            ],
        ),
        (
            "CapStyle",
            vec![
                ("FlatCap", i64::from(FLAT_CAP)),
                ("SquareCap", i64::from(SQUARE_CAP)),
                ("RoundCap", i64::from(ROUND_CAP)),
            ],
        ),
        (
            "StrokeStyle",
            vec![
                ("SolidLine", i64::from(SOLID_LINE)),
                ("DashLine", i64::from(DASH_LINE)),
            ],
        ),
    ]
}

/// `ShapePath` (QtQuick.Shapes).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Shapes",
    name = "ShapePath",
    extends = Path,
    enums = shape_path_enums
)]
pub struct ShapePath {
    #[ljos(base)]
    pub path: Path,
    #[ljos(notify)]
    pub stroke_color: Color,
    #[ljos(notify)]
    pub stroke_width: f64,
    #[ljos(notify)]
    pub fill_color: Color,
    #[ljos(notify, enumeration = "FillRule")]
    pub fill_rule: i32,
    #[ljos(notify, enumeration = "JoinStyle")]
    pub join_style: i32,
    /// How far a miter join may reach, in stroke widths, as SVG counts it.
    #[ljos(notify)]
    pub miter_limit: i32,
    #[ljos(notify, enumeration = "CapStyle")]
    pub cap_style: i32,
    #[ljos(notify, enumeration = "StrokeStyle")]
    pub stroke_style: i32,
    /// Where in the pattern the stroke starts, in stroke widths.
    #[ljos(notify)]
    pub dash_offset: f64,
    /// Dash, gap, dash, gap, each in stroke widths.
    #[ljos(notify)]
    pub dash_pattern: Vec<Value>,
    /// A `LinearGradient`, `RadialGradient` or `ConicalGradient` to fill
    /// with instead of `fillColor`.
    #[ljos(notify, reset, object = "ShapeGradient")]
    pub fill_gradient: Option<ObjectId>,
    /// An Image, a ShaderEffectSource or an item with a layer whose
    /// picture fills the path instead of `fillColor`. Qt gives it no reset,
    /// unlike `fillGradient`: it is cleared by assigning `null`.
    #[ljos(notify, object = "Item")]
    pub fill_item: Option<ObjectId>,
    /// A `matrix4x4` from the fill's picture or gradient to the Shape; the
    /// identity until one is given.
    #[ljos(notify)]
    pub fill_transform: Value,
}

impl Default for ShapePath {
    fn default() -> Self {
        Self {
            path: Path::default(),
            stroke_color: Color::WHITE,
            stroke_width: 1.0,
            fill_color: Color::WHITE,
            fill_rule: ODD_EVEN_FILL,
            join_style: BEVEL_JOIN,
            miter_limit: 2,
            cap_style: SQUARE_CAP,
            stroke_style: SOLID_LINE,
            dash_offset: 0.0,
            dash_pattern: vec![Value::Real(4.0), Value::Real(2.0)],
            fill_gradient: None,
            fill_item: None,
            fill_transform: Value::Undefined,
        }
    }
}

#[ljos_impl]
impl ShapePath {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        // A matrix is a script value, which a default cannot be.
        let unset = matches!(
            cx.engine.read(obj, ShapePath::FILL_TRANSFORM.index),
            Value::Undefined
        );
        if unset && !cx.engine.is_bound(obj, ShapePath::FILL_TRANSFORM.index) {
            let identity = crate::transform::matrix_value(cx.engine, IDENTITY);
            cx.engine.write(
                obj,
                ShapePath::FILL_TRANSFORM.index,
                identity,
                WriteKind::Host,
            )?;
        }
        // Here and not where the stroke is built: once for each pattern,
        // however often it is painted.
        cx.engine.effect_in(obj, move |e| {
            let dashed = num(e, obj, ShapePath::STROKE_STYLE.index) as i32 == DASH_LINE;
            if dashed && dash_pattern(e, obj).len() % 2 == 1 {
                e.log(
                    LogLevel::Warning,
                    "qml",
                    "QPen::setDashPattern: Pattern not of even length",
                );
            }
        })?;
        Ok(())
    }
}

/// The pattern as it was written, in stroke widths (tracked).
fn dash_pattern(engine: &Engine, obj: ObjectId) -> Vec<f64> {
    match engine.plain(&engine.read(obj, ShapePath::DASH_PATTERN.index)) {
        Value::List(l) => l.iter().map(Value::to_number).collect(),
        _ => Vec::new(),
    }
}

fn color(engine: &Engine, obj: ObjectId, p: ljos_engine::Prop<Color>) -> Color {
    match engine.read(obj, p.index) {
        Value::Color(c) => c,
        _ => Color::TRANSPARENT,
    }
}

/// The dashes of a stroke `width` wide: lengths and where in them the
/// stroke starts, or `None` for a line without gaps.
pub(crate) fn dashes(pattern: &[f64], offset: f64, width: f64) -> Option<(Vec<f64>, f64)> {
    let mut lengths: Vec<f64> = pattern
        .iter()
        .map(|v| {
            if v.is_finite() {
                v.max(0.0) * width
            } else {
                0.0
            }
        })
        .collect();
    // Qt takes a pattern that ends on a dash to have a gap of one after it.
    if lengths.len() % 2 == 1 {
        lengths.push(width);
    }
    let period: f64 = lengths.iter().sum();
    let gaps = lengths.iter().skip(1).step_by(2).any(|gap| *gap > 0.0);
    if !gaps || !period.is_finite() || period <= 0.0 {
        return None;
    }
    let offset = if offset.is_finite() {
        (offset * width).rem_euclid(period)
    } else {
        0.0
    };
    Some((lengths, offset))
}

/// How a `ShapePath` is outlined (tracked), or `None` when it is not.
fn stroke_of(engine: &Engine, obj: ObjectId) -> Option<(Arc<Stroke>, Brush)> {
    let width = num(engine, obj, ShapePath::STROKE_WIDTH.index);
    let ink = color(engine, obj, ShapePath::STROKE_COLOR);
    if !width.is_finite() || width <= 0.0 || ink.a == 0 {
        return None;
    }
    let cap_style = num(engine, obj, ShapePath::CAP_STYLE.index) as i32;
    let cap = match cap_style {
        FLAT_CAP => Cap::Butt,
        ROUND_CAP => Cap::Round,
        _ => Cap::Square,
    };
    let limit = num(engine, obj, ShapePath::MITER_LIMIT.index);
    let join = match num(engine, obj, ShapePath::JOIN_STYLE.index) as i32 {
        // A miter that may not reach at all is a bevel.
        MITER_JOIN if limit >= 1.0 => Join::Miter,
        ROUND_JOIN => Join::Round,
        _ => Join::Bevel,
    };
    let mut stroke = Stroke::new(width)
        .with_join(join)
        .with_caps(cap)
        .with_miter_limit(limit.max(1.0));
    if num(engine, obj, ShapePath::STROKE_STYLE.index) as i32 == DASH_LINE {
        let pattern = dash_pattern(engine, obj);
        let offset = num(engine, obj, ShapePath::DASH_OFFSET.index);
        if let Some((lengths, offset)) = dashes(&pattern, offset, width) {
            // Dashes of no length are nothing unless their caps are.
            if cap_style == FLAT_CAP && lengths.iter().step_by(2).all(|dash| *dash <= 0.0) {
                return None;
            }
            stroke = stroke.with_dashes(offset, lengths);
        }
    }
    Some((Arc::new(stroke), Brush::Solid(to_rgba(ink))))
}

const IDENTITY: [f64; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// What a path is filled with.
#[derive(Clone, Debug)]
pub(crate) enum Fill {
    /// A colour or a gradient.
    Brush(Brush),
    /// An item's picture, which the scene has, moved by `transform`.
    Item { texture: Texture, transform: Affine },
}

/// The fill's transform (tracked): the plane part of its `matrix4x4`, as
/// it maps x and y; the identity when it is not a matrix.
fn fill_transform(engine: &Engine, obj: ObjectId) -> Affine {
    let v = engine.read(obj, ShapePath::FILL_TRANSFORM.index);
    match crate::transform::matrix_of(engine, &v) {
        Some(m) => {
            let a = Affine::new([m[0], m[4], m[1], m[5], m[3], m[7]]);
            if a.as_coeffs().iter().all(|c| c.is_finite()) {
                a
            } else {
                Affine::IDENTITY
            }
        }
        None => Affine::IDENTITY,
    }
}

/// What a `ShapePath` is filled with (tracked), or `None` when it is not.
fn fill_of(engine: &Engine, obj: ObjectId) -> Option<(FillRule, Fill)> {
    let rule = match num(engine, obj, ShapePath::FILL_RULE.index) as i32 {
        WINDING_FILL => FillRule::NonZero,
        _ => FillRule::EvenOdd,
    };
    let transform = fill_transform(engine, obj);
    let gradient = engine
        .read(obj, ShapePath::FILL_GRADIENT.index)
        .as_object()
        .filter(|g| engine.is_alive(*g))
        .and_then(|g| super::gradient::brush(engine, g));
    if let Some(brush) = gradient {
        let brush = match brush {
            Brush::Gradient(g) if transform != Affine::IDENTITY => {
                Brush::Gradient(Arc::new((*g).clone().with_transform(transform)))
            }
            other => other,
        };
        return Some((rule, Fill::Brush(brush)));
    }
    let item = engine.read(obj, ShapePath::FILL_ITEM.index);
    let texture = match item.as_object().filter(|o| engine.is_alive(*o)) {
        Some(_) => crate::shader_effect::texture(engine, &item),
        None => Texture::None,
    };
    if !matches!(texture, Texture::None) {
        return Some((rule, Fill::Item { texture, transform }));
    }
    let ink = color(engine, obj, ShapePath::FILL_COLOR);
    if ink.a == 0 {
        return None;
    }
    Some((rule, Fill::Brush(Brush::Solid(to_rgba(ink)))))
}

impl Fill {
    /// The brush to paint with; `picture` gives what the scene has of a
    /// ShaderEffectSource's or a layer's picture, and `scale` is how many
    /// of its pixels a logical pixel has. `None` while there is no picture.
    pub(crate) fn brush(
        &self,
        picture: impl Fn(&Texture) -> Option<ShaderTexture>,
        scale: f64,
    ) -> Option<Brush> {
        let (texture, transform) = match self {
            Self::Brush(b) => return Some(b.clone()),
            Self::Item { texture, transform } => (texture, *transform),
        };
        // A picture the scene took is as many pixels to a logical one as
        // the window has; an image's are its own.
        // Qt 6.12: lays one texture pixel to a logical pixel at any device
        // pixel ratio, so a layer's picture grows on a denser screen.
        let (texture, per_pixel) = match texture {
            Texture::Image(image, smooth) => {
                (ShaderTexture::new(Some(image.clone()), *smooth), 1.0)
            }
            Texture::None => return None,
            other => (picture(other)?, scale.max(f64::MIN_POSITIVE)),
        };
        let image = texture.image?;
        Some(Brush::Image(Arc::new(ImageBrush {
            image,
            transform: transform * Affine::scale(1.0 / per_pixel),
            repeat: texture.wrap,
            smooth: texture.smooth,
            opacity: 1.0,
        })))
    }

    /// The items whose pictures it needs, and how a layer's is taken.
    pub(crate) fn texture(&self) -> Option<&Texture> {
        match self {
            Self::Item { texture, .. } => Some(texture),
            Self::Brush(_) => None,
        }
    }
}

/// How far the ink of a `ShapePath` is taken to reach beyond its path, for
/// `Shape.boundingRect` (tracked): half the stroke, and for square caps the
/// diagonal of that. Qt counts a width below nothing too, which pulls the
/// rectangle in.
pub(crate) fn margin(engine: &Engine, obj: ObjectId) -> f64 {
    if color(engine, obj, ShapePath::STROKE_COLOR).a == 0 {
        return 0.0;
    }
    let half = num(engine, obj, ShapePath::STROKE_WIDTH.index) / 2.0;
    if num(engine, obj, ShapePath::CAP_STYLE.index) as i32 == SQUARE_CAP {
        half * std::f64::consts::SQRT_2
    } else {
        half
    }
}

/// What one `ShapePath` paints.
#[derive(Clone, Debug)]
pub struct PathPaint {
    pub(crate) path: Arc<BezPath>,
    pub(crate) fill: Option<(FillRule, Fill)>,
    pub(crate) stroke: Option<(Arc<Stroke>, Brush)>,
}

impl PathPaint {
    /// Reads a `ShapePath` (tracked). `None` when nothing of it shows.
    pub(crate) fn read(engine: &Engine, obj: ObjectId) -> Option<Self> {
        let fill = fill_of(engine, obj);
        let stroke = stroke_of(engine, obj);
        if fill.is_none() && stroke.is_none() {
            return None;
        }
        let PathGeometry { path, .. } = &*geometry(engine, obj)?;
        Some(Self {
            path: Arc::clone(path),
            fill,
            stroke,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::dashes;

    #[test]
    fn dashes_count_in_stroke_widths() {
        assert_eq!(dashes(&[4.0, 2.0], 0.0, 4.0), Some((vec![16.0, 8.0], 0.0)));
        assert_eq!(dashes(&[4.0, 2.0], 1.0, 4.0), Some((vec![16.0, 8.0], 4.0)));
    }

    #[test]
    fn an_offset_is_brought_into_the_pattern() {
        assert_eq!(
            dashes(&[4.0, 2.0], -1.0, 4.0),
            Some((vec![16.0, 8.0], 20.0))
        );
        assert_eq!(dashes(&[4.0, 2.0], 7.0, 4.0), Some((vec![16.0, 8.0], 4.0)));
    }

    #[test]
    fn a_pattern_that_ends_on_a_dash_gets_a_gap_of_one() {
        assert_eq!(dashes(&[3.0], 0.0, 4.0), Some((vec![12.0, 4.0], 0.0)));
    }

    #[test]
    fn a_pattern_without_gaps_is_a_solid_line() {
        assert_eq!(dashes(&[], 0.0, 4.0), None);
        assert_eq!(dashes(&[2.0, 0.0], 0.0, 4.0), None);
        assert_eq!(dashes(&[0.0, 0.0], 0.0, 4.0), None);
    }

    #[test]
    fn dashes_of_no_length_keep_their_gaps() {
        assert_eq!(dashes(&[0.0, 2.0], 0.0, 4.0), Some((vec![0.0, 8.0], 0.0)));
    }
}
