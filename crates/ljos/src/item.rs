//! A visual item of the application's own that paints itself and takes
//! keys, the wheel and focus: a terminal, a chart, a video frame, a
//! syntax-highlighting editor. This module is the supported surface for
//! one, as a `QQuickPaintedItem` subclass needs only the Qt Quick module.
//!
//! The type extends [`Item`] (`extends = Item` with a `#[ljos(base)]`
//! field) and is registered as any native type is. A type that is a
//! `QQuickPaintedItem` in Qt extends [`PaintedItem`] instead and has what
//! Qt's painted item has: what it paints is drawn `contentsScale` times
//! as large, over `fillColor`, and cut off at the item and its
//! `contentsSize`. Its hooks are then registered for it:
//!
//! - [`register_paint_item`]: what it shows. The `read` function reads
//!   the item's properties ([`prop`]) and returns an [`ItemPaint`]; the
//!   read is tracked, so a change of what it read repaints the item. The
//!   item paints into a [`DisplayListBuilder`] in its own coordinates,
//!   with the scene's [`TextEngine`] lent for laying out text.
//! - [`register_key_item`]: what it does with a [`KeyEvent`] while it has
//!   the active focus. [`force_active_focus`] gives it the focus (on a
//!   click, say), as `forceActiveFocus()` does in QML.
//! - [`register_wheel_item`]: what it does with a [`WheelEvent`] over it.
//! - [`register_pointer_item`]: what it does with a press, the moves and
//!   release that follow it, and the pointer coming over it and leaving
//!   ([`PointerItem`], [`PointerEvent`]); [`register_hover_move`] adds the
//!   moves over it with no button held, for an item with parts of its
//!   own under the pointer (cells, a selection) or that reports motion.
//! - [`register_pointer_portal`]: which item it shows elsewhere under a
//!   point (a 3D view's item on a model), for a press to pass on to.
//! - [`register_text_input_client`]: what an input method may do with it
//!   while it has the active focus ([`TextInputClient`]): the text it
//!   commits, what it is composing, and the cursor rectangle its
//!   candidate window is placed by.
//!
//! What the item shows can depend on things the hooks above learn
//! outside of `read`: [`text_style`] and [`with_text_engine`] measure
//! text with the scene's own fonts (a terminal's cell size, which decides
//! its rows and columns before anything paints), and
//! [`device_pixel_ratio`] is the scale of the display its window is on
//! (tracked: a `read` that asks repaints when the window moves to
//! another display). When what it shows changes where no property sees
//! it (a frame decoded, cells a program wrote), [`repaint`] paints it
//! again; it needs no property of its own for that.
//!
//! A picture the item draws is an [`ImageHandle`] made from its pixels
//! ([`ImageHandle::from_straight`]) and drawn with
//! [`DisplayListBuilder::image`]; [`place_image`] fits it to the item as an
//! `Image`'s `fillMode` would ([`ImageFit`], [`ImageAlign`]). A picture
//! at a URL comes from [`load_image`], read and decoded off the UI thread
//! and kept in the cache `Image` uses; the item keeps the handle it gets
//! and asks to be painted again ([`repaint`]).
//!
//! A picture a script took with `Item.grabToImage` is read with
//! [`grabbed_image`], from the [`ItemGrabResult`] or from the `image` or
//! `url` the script hands on, while the scripts keep the result. Its
//! pixels are premultiplied, as every [`ImageHandle`]'s are
//! ([`ImageHandle::pixel`]). Rust takes a picture of an item itself with
//! [`grab`], with no script to ask: its callback gets the pixels after
//! the frame that drew them.
//!
//! A `TextEdit` that colours its text takes a [`Highlighter`] instead:
//! [`set_highlighter`]. What an editor then paints is read back with
//! [`highlights`], and how a stretch of a rich text is set (weight,
//! italics, family, colour, link) with [`char_formats`].
//!
//! A test or a host finds an item and where it is with [`child_items`]
//! (the visual children, in order), [`overlay`] (the item the window's
//! popups are in, which is not a child of the root) and [`map_to_scene`]
//! or [`scene_rect`] (the Rust `mapToItem(null, …)`).
//!
//! ```
//! use std::rc::Rc;
//!
//! use ljos::item::{self, DisplayListBuilder, ItemPaint, Rgba, TextEngine, kurbo};
//! use ljos::prelude::*;
//!
//! #[derive(Debug, Default, LjosObject)]
//! #[ljos(module = "Example", name = "Gauge", extends = Item)]
//! pub struct Gauge {
//!     #[ljos(base)]
//!     pub item: Item,
//!     /// How full, 0 to 1.
//!     #[ljos(notify)]
//!     pub value: f64,
//! }
//!
//! /// What a gauge shows: a bar as long as its value.
//! #[derive(Debug)]
//! struct Bar(f64);
//!
//! impl ItemPaint for Bar {
//!     fn paint(&self, size: kurbo::Size, _: &mut TextEngine, out: &mut DisplayListBuilder) {
//!         let filled = kurbo::Rect::new(0.0, 0.0, size.width * self.0, size.height);
//!         out.fill_rect(filled, Rgba::BLACK);
//!     }
//! }
//!
//! fn read(engine: &Engine, gauge: ObjectId) -> Rc<dyn ItemPaint> {
//!     Rc::new(Bar(item::prop(engine, gauge, Gauge::VALUE)))
//! }
//!
//! pub fn register(engine: &Engine) {
//!     engine.register_module(ljos::module!("Example" 1.0 => [Gauge]));
//!     item::register_paint_item::<Gauge>(engine, read);
//! }
//! # register(&ljos::engine());
//! ```

use std::rc::Rc;

use ljos_engine::{Engine, LjosType, LjosValue, MetaRef, ObjectId, Prop};

pub use ljos_engine::Font;
/// For a module crate that holds properties of other objects as a state does.
pub use ljos_engine::{
    OverrideContent, OverrideId, RestoreMode, TypeTag, Vector2d, Vector4d, WriteKind,
};
/// What [`crate::font_info`] tells of the face a font resolves to.
pub use ljos_quick::FaceInfo;
pub use ljos_quick::LoadError as ImageLoadError;
pub use ljos_quick::focus::{FocusReason, active_focus_item, force_active_focus};
pub use ljos_quick::keys::{KeyItem, key};
pub use ljos_quick::keys::{Surrounding, TextInputClient};
/// The `matrix4x4` value type, for a module crate with a property of it.
pub use ljos_quick::matrix::{Matrix, matrix_of, matrix_value};
/// For a module crate with an item that places objects of the crate by
/// their `parent`, as items are placed (a 3D view and its nodes).
pub use ljos_quick::placed_by_parent;
pub use ljos_quick::text_input::{
    CharFormatSpan, HighlightSpan, Highlighter, char_formats, highlights, set_highlighter,
    set_highlights,
};
/// A touch screen's points, which reach what takes fingers but not the
/// mouse (`MultiPointTouchArea { mouseEnabled: false }`).
pub use ljos_quick::touch::{TouchEvent, TouchPhase};
/// For a module crate with animations of its own (`QtQuick.Timeline`).
pub use ljos_quick::{
    Animation, EasingGroup, NumberAnimation, PropertyAnimation, between, curve_of, easing,
    start_animation, stop_animation,
};
/// Runs with QtQuick's animations but belongs to QtQuick3D: the module
/// crate that has QtQuick3D registers it.
pub use ljos_quick::{FrameAnimation, QuaternionAnimation, frame_time_due, frames_only_while};
/// A picture of an item taken for Rust at its scene's next frame, or why
/// the item cannot give one.
pub use ljos_quick::{GrabRefused, grab};
pub use ljos_quick::{
    HoverMove, MouseButtons, PointerEvent, PointerId, PointerItem, PointerKind, PointerPortal,
    PointerSource, contains_point,
};
pub use ljos_quick::{
    Item, ItemPaint, KeyEvent, KeyKind, Modifiers, PaintedItem, ReadPaint, ScrollPhase, WheelEvent,
    flickable::WheelItem,
};
/// The picture `Item.grabToImage` took, read from the result, or from
/// its `image` or `url` a script hands on, while the result lives.
pub use ljos_quick::{ItemGrabResult, grabbed_image};
/// An item drawn off the screen for another (a 3D texture of it): see
/// [`item_picture`].
pub use ljos_quick::{ItemPicture, PictureArea, item_picture};
/// For a module crate whose objects hold states as items do.
pub use ljos_quick::{attach_stateless, register_state_owner};
/// How a group of drawing mixes with what lies beneath it
/// ([`DisplayListBuilder::blend`]).
pub use ljos_render::BlendMode;
pub use ljos_render::{
    Border, Brush, BrushGradient, Decorations, DisplayList, DisplayListBuilder, DrawOp, FillRule,
    GlyphOutlines, GlyphRun, GradientGeometry, GradientStop, LinearGradient, Paint, PathStyle,
    PositionedGlyph, Rgba, ShapeStyle, Spread, TextAlign, kurbo, peniko,
};
/// Drawing into pixels on the processor, as `Canvas` does: for a painted
/// item whose effect needs its drawing as a picture (a blur, a shadow).
pub use ljos_render::{CanvasPaint, CanvasPainter, DrawState, ImageBrush};
pub use ljos_render::{
    ImageAlign, ImageEncoding, ImageError, ImageFit, ImageHandle, ImagePlacement, painted_size,
    place_image,
};
pub use ljos_render::{ljos_3d, scene3d};
pub use ljos_text::{
    ElideMode, FontMetrics, LayoutParams, Line, LineRun, TextEngine, TextLayout, TextStyle,
    WrapMode,
};

/// Reads a property of `obj` through the handle its type's derive made
/// (`Gauge::VALUE`). Inside a paint item's `read` the read is tracked:
/// the item repaints when the property changes. An object that is gone,
/// or not of the handle's type, reads as `T::default()`, which is what an
/// item that is being destroyed has left to paint.
pub fn prop<T: LjosValue + Default>(engine: &Engine, obj: ObjectId, p: Prop<T>) -> T {
    engine.get(obj, p).unwrap_or_default()
}

/// The visual children of `item`, in order: the last is drawn on top.
pub fn child_items(engine: &Engine, item: ObjectId) -> Vec<ObjectId> {
    ljos_quick::child_items(engine, item)
}

/// The non-visual children of `item` (`Timer`, `TapHandler`, a 3D
/// scene's nodes …), in order; tracked inside a paint item's `read`.
pub fn resources(engine: &Engine, item: ObjectId) -> Vec<ObjectId> {
    ljos_quick::resources(engine, item)
}

/// The overlay of the window `item` is in: the item its open popups (and
/// drawers, and the shade behind a modal one) are children of. It lies
/// above the window's content but is not a child of the root, so a walk
/// from the root does not reach it. `None` until a popup in the window
/// first needs it.
pub fn overlay(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    ljos_quick::layer_of(engine, ljos_quick::layer_top(engine, item))
}

/// Where `point`, in the coordinates of `item`, lies in its window's.
/// Exact under every transform, as `mapToItem(null, point)` in QML.
pub fn map_to_scene(engine: &Engine, item: ObjectId, point: kurbo::Point) -> kurbo::Point {
    ljos_quick::map_to_scene(engine, item, point)
}

/// The rectangle `item` covers in its window's coordinates: the bounds
/// of its four corners mapped by [`map_to_scene`], so a rotated item
/// gives the box around it.
pub fn scene_rect(engine: &Engine, item: ObjectId) -> kurbo::Rect {
    let w = engine.read(item, Item::WIDTH.index).to_number();
    let h = engine.read(item, Item::HEIGHT.index).to_number();
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    let mut points = corners
        .into_iter()
        .map(|(x, y)| map_to_scene(engine, item, kurbo::Point::new(x, y)));
    let first = points.next().unwrap_or_default();
    points.fold(kurbo::Rect::from_points(first, first), |r, p| r.union_pt(p))
}

/// Makes the scene paint items of type `T`, and of the types derived
/// from it, with what `read` returns. A later registration wins.
pub fn register_paint_item<T: LjosType>(engine: &Engine, read: ReadPaint) {
    ljos_quick::register_paint_item(engine, MetaRef::Static(T::static_meta()), read);
}

/// Has the picture at `url` read and decoded, and calls `reply` with it
/// on the UI thread when it is ready, never inside this call. `url` is
/// absolute: a file's ([`crate::prelude::file_url`]), `qrc:`, `data:`,
/// `http(s):` or a resource the host registered. The picture goes
/// through the cache and the decode threads `Image` uses, so one an
/// `Image` shows is not decoded again; it stays cached while the handle
/// is held.
pub fn load_image(
    engine: &Engine,
    url: &str,
    reply: impl FnOnce(&Engine, Result<ImageHandle, ImageLoadError>) + 'static,
) {
    ljos_quick::ImageStore::of(engine).load(engine, url, reply);
}

/// As [`load_image`], for a texture of a 3D scene: a Radiance HDR picture
/// (`.hdr`) loads too, as RGBE pixels of light beyond 1
/// ([`ljos_render::ImageEncoding::Rgbe`]), and other pictures keep their
/// straight alpha ([`ljos_render::ImageEncoding::Straight`]).
pub fn load_texture(
    engine: &Engine,
    url: &str,
    reply: impl FnOnce(&Engine, Result<ImageHandle, ImageLoadError>) + 'static,
) {
    ljos_quick::ImageStore::of(engine).load_texture(engine, url, reply);
}

/// As [`load_texture`], for a face of a 3D cube map, or a KTX file of all
/// six: that one decodes to its faces one under another, +X first.
pub fn load_cube(
    engine: &Engine,
    url: &str,
    reply: impl FnOnce(&Engine, Result<ImageHandle, ImageLoadError>) + 'static,
) {
    ljos_quick::ImageStore::of(engine).load_cube(engine, url, reply);
}

/// As [`load_texture`], for the bytes of an image file an application
/// holds: decoded on the compute pool, with `reply` on the UI thread, never
/// inside this call. The bytes are kept to make the pixels again, and the
/// pixels let go after their upload, when the bytes are fewer.
pub fn decode_texture(
    engine: &Engine,
    bytes: std::sync::Arc<[u8]>,
    reply: impl FnOnce(&Engine, Result<ImageHandle, ImageLoadError>) + 'static,
) {
    let spawned = crate::task::spawn_for(
        engine,
        "bytes given to a texture",
        None,
        move || ljos_quick::decode_texture_bytes(&bytes),
        move |e, got| match got {
            Ok(got) => reply(e, got),
            Err(panic) => e.warn(format!("bytes given to a texture: {panic}")),
        },
    );
    if let Err(full) = spawned {
        engine.warn(format!("bytes given to a texture: {full}"));
    }
}

/// The picture in the bytes of an image file, decoded here and now, as
/// [`load_image`] shows it: premultiplied, the whole picture. For work
/// already off the UI thread (a module's parser on the compute pool), or a
/// picture too small to be worth a trip; others go to [`load_image`].
pub fn decode_image(bytes: &std::sync::Arc<[u8]>) -> Result<ImageHandle, ImageLoadError> {
    ljos_quick::decode_image_bytes(bytes)
}

/// Whether `url` is a `data:` URL, its scheme read in any case, as
/// RFC 3986 says and as an image's `source` reads it.
pub fn is_data_url(url: &str) -> bool {
    ljos_quick::is_data_url(url)
}

/// The bytes a `data:` URL carries, base64 or percent-encoded; an error for
/// a URL that is not one.
pub fn data_url_bytes(url: &str) -> Result<Vec<u8>, ImageLoadError> {
    ljos_quick::data_url_bytes(url)
}

/// The texture at `url` ([`load_texture`]) at once, as an `Image` has a
/// picture at once: when it is cached, or a local file small enough to
/// decode in less than a frame. None for one to [`load_texture`].
pub fn texture_now(engine: &Engine, url: &str) -> Option<Result<ImageHandle, ImageLoadError>> {
    ljos_quick::ImageStore::of(engine).texture_now(url)
}

/// A cube map's face, or KTX file of all six ([`load_cube`]), at once, as
/// [`texture_now`] has a texture. None for one to [`load_cube`].
pub fn cube_now(engine: &Engine, url: &str) -> Option<Result<ImageHandle, ImageLoadError>> {
    ljos_quick::ImageStore::of(engine).cube_now(url)
}

/// Makes key delivery ask items of type `T`, and of the types derived
/// from it, through `hooks` while one has the active focus. Each hook
/// says whether the item took the key; one it did not take goes on to
/// the item's parent, as in Qt.
pub fn register_key_item<T: LjosType>(engine: &Engine, hooks: KeyItem) {
    ljos_quick::keys::register_key_item(engine, MetaRef::Static(T::static_meta()), hooks);
}

/// Makes the scene offer wheel events to items of type `T`, and of the
/// types derived from it, in their own coordinates. One the item does
/// not use goes on to the items beneath.
pub fn register_wheel_item<T: LjosType>(engine: &Engine, hooks: WheelItem) {
    ljos_quick::flickable::register_wheel_item(engine, MetaRef::Static(T::static_meta()), hooks);
}

/// Makes the scene deliver the pointer to items of type `T`, and of the
/// types derived from it, through `hooks`, in their own coordinates. A
/// press the item takes brings it the moves and the release (or cancel)
/// that follow, wherever the pointer goes; one it does not take goes on to
/// the items beneath. A later registration wins.
pub fn register_pointer_item<T: LjosType>(engine: &Engine, hooks: PointerItem) {
    ljos_quick::register_pointer_item(engine, MetaRef::Static(T::static_meta()), hooks);
}

/// Makes items of type `T`, and of the types derived from it, pass a
/// press on to an item they show elsewhere: `find` says which item is
/// shown under a point of one, and at what point of it. A press nothing
/// above it takes goes to that item's tree as a press on the window goes
/// to what is under it, and the moves and the release that follow are
/// mapped the same way while the press is held. Hover is not passed on.
pub fn register_pointer_portal<T: LjosType>(engine: &Engine, find: PointerPortal) {
    ljos_quick::register_pointer_portal(engine, MetaRef::Static(T::static_meta()), find);
}

/// Makes the scene tell a hovered item of type `T` (or of a type derived
/// from it) where the pointer is each time it moves over it with no press
/// the item holds. `T` must also be registered with
/// [`register_pointer_item`]: only such items are hovered.
pub fn register_hover_move<T: LjosType>(engine: &Engine, moved: HoverMove) {
    ljos_quick::register_hover_move(engine, MetaRef::Static(T::static_meta()), moved);
}

/// Makes items of type `T`, and of the types derived from it, what the
/// platform's input method talks to while one has the active focus: it
/// asks `client` for the text around the cursor and the cursor's
/// rectangle, and hands it what it composes and commits. One client
/// serves every item of the type. A later registration wins.
pub fn register_text_input_client<T: LjosType>(engine: &Engine, client: Rc<dyn TextInputClient>) {
    ljos_quick::keys::register_text_input_client(engine, MetaRef::Static(T::static_meta()), client);
}

/// A QML `font` as a `Text` lays it out: its family, pixel size (a point
/// size at the nearest whole pixel, as Qt sets it), weight and style, at
/// the system's text size when the font follows it. Tracked: a binding or
/// a `read` that asks follows the system's text size.
pub fn text_style(engine: &Engine, font: &Font) -> TextStyle {
    ljos_quick::shown_text_style(engine, font)
}

/// Runs `f` with the scene's text engine: the one every `Text` is laid
/// out with, holding the fonts the host chose, so what `f` measures is
/// what the scene draws. For measuring outside `ItemPaint::paint` (a
/// cell size when an item's size or font changes); inside `paint` the
/// engine is lent as its argument, and this returns `None`, as it does
/// when called from inside another `f`.
///
/// Read or write no QML property inside `f`: a binding that runs then
/// may measure text itself.
pub fn with_text_engine<R>(f: impl FnOnce(&mut TextEngine) -> R) -> Option<R> {
    let shared = ljos_quick::text_engine();
    let mut engine = shared.try_borrow_mut().ok()?;
    Some(f(&mut engine))
}

/// How many device pixels make one logical pixel where `item` is shown:
/// Qt's `item->window()->devicePixelRatio()`, QML's
/// `Screen.devicePixelRatio`. The display's of the window the item is in,
/// the primary display's for an item in no window, 1 when no display
/// says. Makes no `Screen` attached object. Tracked: a `read` that asks
/// repaints the item when its window moves to a display of another ratio
/// or the display's ratio changes.
pub fn device_pixel_ratio(engine: &Engine, item: ObjectId) -> f64 {
    ljos_controls::device_pixel_ratio(engine, item)
}

/// Paints `item` again in the next frame, with what its type's `read`
/// returns then: for what it shows that no property holds (a decoded
/// frame, cells a program wrote). Costs nothing for an item that has not
/// been painted yet, or is not a paint item.
pub fn repaint(engine: &Engine, item: ObjectId) {
    ljos_quick::request_repaint(engine, item);
}
