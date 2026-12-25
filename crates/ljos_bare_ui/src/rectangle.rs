//! `Rectangle`: a filled, optionally rounded and bordered box, as the
//! desktop's (`ljos_quick`) is, filled with its `gradient` when it has one
//! ([`crate::rectangle_gradient`]). Ljós's dashed border is left out, which
//! no program a device runs has asked for yet.

use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosObject, LjosType, MetaBuilder, MetaObject, ObjectId,
    PropIndex, Provenance, Value, WriteKind, ljos_impl,
};
use ljos_render::kurbo::{Rect, Size};
use ljos_render::{Border, DisplayListBuilder, DrawOp, Paint, Rgba};
use ljos_runtime::sync::OnceLock;

use crate::item::{Item, is_unset};

/// `Rectangle` as `QtQuick` names it; `Ljos.Ui` has it as [`face`], with
/// `color` called `fill`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "Rectangle", extends = Item)]
pub struct Rectangle {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub color: Color,
    #[ljos(notify)]
    pub radius: f64,
    // Qt 6.11: a corner's radius is final, `radius` is not.
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub top_left_radius: f64,
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub top_right_radius: f64,
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub bottom_left_radius: f64,
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub bottom_right_radius: f64,
    #[ljos(group)]
    pub border: RectangleBorder,
    /// A `Gradient` to fill the rectangle with instead of `color`, or
    /// nothing. Qt has it as a script value without a change signal: it
    /// reads `undefined` until it is assigned, and `null` after `null`.
    #[ljos(reset, write = crate::rectangle_gradient::written)]
    pub gradient: Value,
}

fn all_radius(engine: &Engine, obj: ObjectId, _corner: PropIndex) -> Value {
    engine.read(obj, Rectangle::RADIUS.index)
}

impl Default for Rectangle {
    fn default() -> Self {
        Self {
            item: Item::default(),
            color: Color::WHITE,
            radius: 0.0,
            top_left_radius: 0.0,
            top_right_radius: 0.0,
            bottom_left_radius: 0.0,
            bottom_right_radius: 0.0,
            border: RectangleBorder::default(),
            gradient: Value::Undefined,
        }
    }
}

#[ljos_impl]
impl Rectangle {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        // Each corner with no value of its own reads as `radius`. Bound only
        // when something reads it: painting works it out for itself, so most
        // rectangles never have the bindings.
        for &corner in &CORNERS {
            if is_unset(cx.engine, cx.this, corner) {
                cx.engine.bind_on_read(cx.this, corner, |e, obj, corner| {
                    e.bind(obj, corner, move |e| e.read(obj, Rectangle::RADIUS.index))
                })?;
            }
        }
        // What is not a gradient is refused when it is assigned, as Qt
        // does, and not each time the rectangle is painted: what was given
        // before now, here, and later writes by the property's filter.
        crate::rectangle_gradient::refuse_what_is_none(
            cx.engine,
            cx.this,
            Rectangle::GRADIENT.index,
        );
        Ok(())
    }
}

/// The corners, in the render tree's order (tl, tr, br, bl).
const CORNERS: [PropIndex; 4] = [
    Rectangle::TOP_LEFT_RADIUS.index,
    Rectangle::TOP_RIGHT_RADIUS.index,
    Rectangle::BOTTOM_RIGHT_RADIUS.index,
    Rectangle::BOTTOM_LEFT_RADIUS.index,
];

/// `border` of a `Rectangle`.
#[derive(Debug, LjosObject)]
#[ljos(name = "RectangleBorder", uncreatable)]
pub struct RectangleBorder {
    #[ljos(notify)]
    pub width: f64,
    #[ljos(notify)]
    pub color: Color,
    /// Whether the border is drawn a whole number of pixels wide
    /// ([`Border::aligned_width`]).
    #[ljos(notify, change = alignment_changed)]
    pub pixel_aligned: bool,
}

/// The change hook of `border.pixelAligned`.
///
/// Qt 6.12: turning it off draws the default border, one pixel of black, on
/// a rectangle given no width and no colour, and turning it on again leaves
/// that border. So the width is given its own value, which is what draws a
/// border (see [`paint`]).
fn alignment_changed(cx: &Cx, aligned: PropIndex) {
    let (e, rect) = (cx.engine, cx.this);
    let [width, ..] = border_props();
    if !e.read(rect, aligned).to_boolean() && is_unset(e, rect, width) {
        let _ = e.write(rect, width, e.read(rect, width), WriteKind::Host);
    }
}

impl Default for RectangleBorder {
    fn default() -> Self {
        Self {
            width: 1.0,
            color: Color::BLACK,
            pixel_aligned: true,
        }
    }
}

/// `Ljos.Ui`'s `Rectangle`: the same native under `fill` for `color`, so a
/// file in Ljós's API and a `QtQuick` one make the same objects.
pub fn face() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("Rectangle")
            .module("Ljos.Ui")
            .face(Rectangle::static_meta())
            .rename("color", "fill")
            .build()
    })
}

/// `border.width`, `border.color` and `border.pixelAligned`: leaves of a
/// group, at an index that holds on every type made from it.
fn border_props() -> [PropIndex; 3] {
    static PROPS: OnceLock<[PropIndex; 3]> = OnceLock::new();
    *PROPS.get_or_init(|| {
        let m = Rectangle::static_meta();
        let leaf = |name| {
            m.property_index(name)
                .expect("Rectangle has a border group")
        };
        [
            leaf("border.width"),
            leaf("border.color"),
            leaf("border.pixelAligned"),
        ]
    })
}

/// Engine colour to render colour. An invalid colour paints its channels,
/// black unless an alpha was set, as on the desktop.
pub fn to_rgba(c: Color) -> Rgba {
    let [r, g, b, a] = c.painted().to_rgba_f();
    Rgba::from_straight(r as f32, g as f32, b as f32, a as f32)
}

/// A colour property's value, transparent when it holds none.
pub fn color_of(v: &Value) -> Color {
    match v {
        Value::Color(c) => *c,
        _ => Color::TRANSPARENT,
    }
}

/// Paints `obj`, a `Rectangle`, at `size` (tracked: the scene's content
/// effect for the item calls it).
pub fn paint(engine: &Engine, obj: ObjectId, size: Size, out: &mut DisplayListBuilder) {
    let [border_width, border_color, border_aligned] = border_props();
    let radius = engine.read(obj, Rectangle::RADIUS.index).to_number();
    // Tracked: which branch is drawn hangs on whether a property was ever
    // given, and its first value may equal its default (`antialiasing:
    // false`), which no read of the value would hear.
    let assigned = |p: PropIndex| {
        !matches!(
            engine.provenance_tracked(obj, p),
            Some(Provenance::Default) | None
        )
    };
    let corner = |p: PropIndex| match engine.read_unless_bound_on_read(obj, p) {
        Some(v) if assigned(p) => v.to_number(),
        _ => radius,
    };
    // Qt clamps a radius to half the shorter side.
    let half = size.width.min(size.height) / 2.0;
    let radii = CORNERS.map(|p| corner(p).clamp(0.0, half) as f32);
    let antialiasing = if assigned(Item::ANTIALIASING.index) {
        engine.read(obj, Item::ANTIALIASING.index).to_boolean()
    } else {
        // `radius` counts though every corner is given as 0, as on the
        // desktop.
        radius > 0.0 || radii.iter().any(|r| *r > 0.0)
    };
    // Qt reads `border.width` as 1 by default but draws no border until the
    // author assigns its width or colour.
    let has_border = assigned(border_width) || assigned(border_color);
    let border = if has_border {
        let given = engine.read(obj, border_width).to_number();
        // Read only for a border: a device keeps no value for the others.
        let width = if engine.read(obj, border_aligned).to_boolean() {
            // The scene draws one device pixel to the logical one.
            Border::aligned_width(given, 1.0)
        } else {
            given
        };
        let color = color_of(&engine.read(obj, border_color));
        (width > 0.0 && color.a > 0).then(|| Border {
            width: width as f32,
            paint: Paint::Solid(to_rgba(color)),
        })
    } else {
        None
    };
    let rect = Rect::from_origin_size((0.0, 0.0), size);
    let gradient = engine.read(obj, Rectangle::GRADIENT.index);
    // Over the whole rectangle, border included, as on the desktop.
    let fill = crate::rectangle_gradient::paint(engine, &gradient, rect).unwrap_or_else(|| {
        Paint::Solid(to_rgba(color_of(&engine.read(obj, Rectangle::COLOR.index))))
    });
    if border.is_some() || !fill.is_invisible() {
        out.push(DrawOp::Rect {
            rect,
            radii,
            fill,
            border,
            aa: antialiasing,
        });
    }
}

/// The corner radii `obj`, a `Rectangle`, is drawn with at `size`, for a
/// clip that keeps what is in it inside its corners.
pub fn corner_radii(engine: &Engine, obj: ObjectId, size: Size) -> [f32; 4] {
    let half = size.width.min(size.height) / 2.0;
    CORNERS.map(|p| engine.read(obj, p).to_number().clamp(0.0, half) as f32)
}
