//! `Ljos.Ui`: the items of Ljós's own API (docs/DIALECT.md), in the slice
//! the first phase has.
//!
//! A type Ljós renames, or whose members it renames, is a *face* of the
//! native type ([`MetaBuilder::face`]): the same native, made, painted and
//! taking input the same, under the new names. A type it keeps as it is is
//! the same description, exported from this module too. So a file in the
//! Ljós API and the Qt file it was lowered from make the same objects, and
//! what a scene does with an item it does with both.
//!
//! The faces stand in until the native types are renamed themselves and
//! `QtQuick` is described in terms of these, by the compat layer
//! (docs/adr/0004-compat-lowering-before-the-ir.md).

use std::sync::OnceLock;

use ljos_engine::{
    Engine, LjosObject, LjosType, MetaBuilder, MetaObject, MetaRef, PropertyFlags, TypeTag, Value,
    Version,
};

use crate::animation::{
    AnimationController, Animator, OpacityAnimator, RotationAnimator, ScaleAnimator,
    UniformAnimator, XAnimator, YAnimator,
};
use crate::backdrop::{BackdropEffect, BackdropGroup};
use crate::canvas::Canvas;
use crate::effects::MultiEffect;
use crate::enter_key::EnterKey;
use crate::flipable::Flipable;
use crate::font_enums::FontEnums;
use crate::handlers::PointerDevice;
use crate::rectangular_shadow::RectangularShadow;
use crate::shader_effect::{Capture, ShaderItem};
use crate::shapes::{
    ConicalGradient, LinearGradient, Path, PathAngleArc, PathArc, PathAttribute, PathCubic,
    PathCurve, PathLine, PathMove, PathMultiline, PathPercent, PathPolyline, PathQuad,
    PathRectangle, PathSvg, RadialGradient, Shape, ShapeGradient, ShapePath,
};
use crate::sprites::{Sprite, SpriteSequence};
use crate::text_input::{TextDocument, TextSelection};
use crate::transform::{Matrix4x4, PlanarTransform, Rotation, Scale, Shear, Translate};
use crate::{
    Accessible, AnchorAnimation, AnchorChanges, AnimatedImage, Animation, Behavior, BorderImage,
    ColorAnimation, DoubleValidator, Drag, DragEvent, DragHandler, DropArea, Easing, Flickable,
    FontInfo, FontLoader, FontMetrics, FrameAnimation, GestureEvent, Gradient, GradientStop,
    GridView, HoverHandler, Image, IntValidator, Item, ItemGrabResult, LayoutMirroring, ListView,
    Loader, MouseArea, MouseEvent, MultiPointTouchArea, NumberAnimation, PaintedItem, Palette,
    ParallelAnimation, ParentAnimation, ParentChange, PathView, PauseAnimation, PinchArea,
    PinchHandler, PointHandler, PropertyAction, PropertyAnimation, PropertyChanges, Rectangle,
    RegularExpressionValidator, Repeater, RotationAnimation, SafeArea, ScriptAction,
    SequentialAnimation, SmoothedAnimation, SpringAnimation, State, StateChangeScript, StateGroup,
    SystemPalette, TableView, TapHandler, Text, TextEdit, TextInput, TextMetrics, TouchPoint,
    Transition, TreeView, Vector3dAnimation, ViewSection, ViewTransition, WheelEventObject,
    WheelHandler, focus, keys,
};

/// The module's name, as a file imports it.
pub const MODULE: &str = "Ljos.Ui";

/// `Rectangle`, with `color` called `fill`: what is inside the outline,
/// beside the `border` around it, where a `color` of `Text` is the glyphs'.
fn rectangle() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("Rectangle")
            .module(MODULE)
            .face(Rectangle::static_meta())
            .rename("color", "fill")
            .build()
    })
}

/// `Text`, with its alignment, wrapping and format called `align`, `wrap`
/// and `format`; `elide` keeps its name, and so does `color`, which is the
/// glyphs' (docs/DIALECT.md §4.13). Its font is the one font value, whose
/// pixel size is also `size`.
fn text() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("Text")
            .module(MODULE)
            .face(Text::static_meta())
            .rename("horizontalAlignment", "align")
            .rename("wrapMode", "wrap")
            .rename("textFormat", "format")
            .build()
    })
}

/// `MouseArea`, called `PointerArea`: it takes a pen and a finger as it
/// takes a mouse, and the old name says only the one.
fn pointer_area() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("PointerArea")
            .module(MODULE)
            .face(MouseArea::static_meta())
            .build()
    })
}

/// What the views have of `ItemView`, with `add` and `remove` called
/// `enter` and `exit`: the passages of a delegate into the view and out of
/// it, as `Repeater` has them (docs/DIALECT.md §4.15), where `add` reads
/// as a method of a list. It is no type a file names.
fn item_view() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("ItemView")
            .module(MODULE)
            .face(crate::views::ItemView::static_meta())
            .rename("add", "enter")
            .rename("remove", "exit")
            .build()
    })
}

/// `ListView`, over [`item_view`].
fn list_view() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("ListView")
            .module(MODULE)
            .face(ListView::static_meta())
            .face_over(MetaRef::Static(item_view()))
            .rename("add", "enter")
            .rename("remove", "exit")
            .build()
    })
}

/// `GridView`, over [`item_view`], as [`list_view`] is.
fn grid_view() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("GridView")
            .module(MODULE)
            .face(GridView::static_meta())
            .face_over(MetaRef::Static(item_view()))
            .rename("add", "enter")
            .rename("remove", "exit")
            .build()
    })
}

/// What a pointer handler accepts is what a gesture takes: the buttons,
/// modifiers, devices and kinds of pointer it answers, named as a pointer
/// event names what it carries (docs/DIALECT.md §4.7).
const GESTURE_RENAMES: [(&str, &str); 4] = [
    ("acceptedButtons", "buttons"),
    ("acceptedModifiers", "modifiers"),
    ("acceptedDevices", "devices"),
    ("acceptedPointerTypes", "pointerTypes"),
];

/// A gesture: a pointer handler under Ljós's names, for what it accepts (a
/// `WheelHandler` accepts no buttons), and for a handler that has grab
/// permissions, `takeOver`.
fn gesture(name: &str, of: &'static MetaObject) -> MetaObject {
    let face = GESTURE_RENAMES
        .iter()
        .filter(|(old, _)| of.property_index(old).is_some())
        .fold(
            MetaBuilder::new(name).module(MODULE).face(of),
            |face, (old, new)| face.rename(old, new),
        );
    if of.property_index("grabPermissions").is_none() {
        return face.build();
    }
    // A face cannot leave `grabPermissions` out, so `takeOver` is a view
    // of it rather than storage of its own.
    face.field(
        "takeOver",
        TypeTag::Bool,
        PropertyFlags::empty(),
        false,
        |o| Value::Bool(grab_permissions(o).is_some_and(|p| *p == take_over::ON)),
        |o, v| {
            let on = v.to_boolean();
            if let Some(p) = grab_permissions_mut(o) {
                *p = if on { take_over::ON } else { take_over::OFF };
            }
            Ok(())
        },
    )
    .build()
}

/// What `takeOver` stands for in a handler's grab permissions: true is
/// taking over from anything and approving nothing, as a handler whose
/// `grabPermissions` is `CanTakeOverFromAnything` alone is; false is the
/// handler's default (docs/DIALECT.md §4.7).
mod take_over {
    use crate::handlers::grab_permission as g;
    pub(super) const ON: i32 = g::CAN_TAKE_OVER_FROM_ANYTHING;
    pub(super) const OFF: i32 = g::DEFAULT;
}

/// The grab permissions of the handler `o`, which a `TapHandler` keeps
/// itself and every other handler that has them as a `PointerHandler`.
fn grab_permissions(o: &dyn LjosObject) -> Option<&i32> {
    match ljos_engine::downcast_chain::<TapHandler>(o) {
        Some(tap) => Some(&tap.grab_permissions),
        None => {
            ljos_engine::downcast_chain::<crate::PointerHandler>(o).map(|h| &h.grab_permissions)
        }
    }
}

fn grab_permissions_mut(o: &mut dyn LjosObject) -> Option<&mut i32> {
    if ljos_engine::downcast_chain::<TapHandler>(o).is_some() {
        return ljos_engine::downcast_chain_mut::<TapHandler>(o).map(|t| &mut t.grab_permissions);
    }
    ljos_engine::downcast_chain_mut::<crate::PointerHandler>(o).map(|h| &mut h.grab_permissions)
}

/// `TapHandler`, called `Tap`: a gesture is a child of the item it acts on,
/// and says what it recognises.
fn tap() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| gesture("Tap", TapHandler::static_meta()))
}

/// `HoverHandler`, called `Hover`.
fn hover() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| gesture("Hover", HoverHandler::static_meta()))
}

/// `Loader`, with `sourceComponent` called `component`: what it shows is a
/// component, named as a type (`component: Page`) or written in place. A
/// file named by a string, `source`, is Qt's, kept because a face cannot
/// leave a member out.
fn loader() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("Loader")
            .module(MODULE)
            .face(Loader::static_meta())
            .rename("sourceComponent", "component")
            .build()
    })
}

/// `DragHandler`, called `Drag`: it moves its target as the pointer drags.
fn drag() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| gesture("Drag", DragHandler::static_meta()))
}

/// `PointHandler`, called `Pointer`: the one pointer that is on the item,
/// pressed or not.
fn pointer() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| gesture("Pointer", PointHandler::static_meta()))
}

/// `PinchHandler`, called `Pinch`: two fingers or more that scale,
/// rotate and move its target.
fn pinch() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| gesture("Pinch", PinchHandler::static_meta()))
}

/// `WheelHandler`, called `Wheel`.
fn wheel() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| gesture("Wheel", WheelHandler::static_meta()))
}

/// Qt's attached `Drag`, called `DragSource`: what carries data to a
/// `DropArea`, where `Drag` is the gesture that moves an item.
fn drag_source() -> &'static MetaObject {
    static META: OnceLock<MetaObject> = OnceLock::new();
    META.get_or_init(|| {
        MetaBuilder::new("DragSource")
            .module(MODULE)
            .face(Drag::static_meta())
            .build()
    })
}

/// The types of `Ljos.Ui` every program has. The others are registered
/// with the part whose code they are (`crate::registration`), so that a
/// program in Ljós's API that names no shape links no shape's code, as one
/// in Qt's does not.
pub(crate) fn register(engine: &Engine) {
    // The types it keeps: what a file names by them is what `QtQuick` has.
    // What arranges children is `Ljos.Layout`'s (ljos_layout.rs). A view
    // attaches to a delegate what Qt's does (`ListView.isCurrentItem`).
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Item, State, PropertyChanges, FontEnums, Repeater, PointerDevice,
        Gradient, GradientStop,
    ]));
    // What else a state holds, as Qt's (docs/DIALECT.md §4.9): an
    // `AnchorChanges` for an item whose parent does not arrange it, a
    // `ParentChange`, a `StateChangeScript`, and a `StateGroup` for states
    // that are no item's.
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        StateGroup, AnchorChanges, ParentChange, StateChangeScript,
    ]));
    // What says the one thing it says in Qt Quick, under the same name
    // (docs/DIALECT.md §4.14, "none" in its Lowering column). `Window` is
    // attached only here; `ljos_controls` gives the one that is a root,
    // and `Screen` with it. `KeyNavigation` is kept as it is (§4.7), and
    // so are an item's transforms. The attached `LayoutMirroring` is how
    // a file mirrors its anchors and reads that it does, and `EnterKey` how
    // a text input names the key that ends a line. A `FocusScope` is
    // Qt's explicit scope, while whether every root is one is still open
    // (§18); `StandardKey` names the platform's keys for a `Shortcut`.
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Image, focus::Window,
        TextMetrics, FontMetrics,
        keys::Keys, keys::KeyEventObject, keys::Shortcut, Accessible,
        keys::KeyNavigation, Rotation, Scale, Translate,
        LayoutMirroring, focus::FocusScope, keys::StandardKey, EnterKey,
    ]));
    // More of what says in Qt Quick the one thing it says in Ljós, under
    // the same name (docs/DIALECT.md §4.14): the attached `SafeArea`, which
    // says how far an item reaches into what the window's edges cover;
    // the images that are framed or animated; what `fontInfo` gives; an
    // item's `Shear`, its `Matrix4x4` and the `PlanarTransform` that makes
    // the matrices of the planar ones; the `Vector3dAnimation`; and what
    // `grabToImage` gives.
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        SafeArea, BorderImage, AnimatedImage, FontInfo, Shear, Matrix4x4, Vector3dAnimation,
        ItemGrabResult,
    ]));
    // What nothing makes and a file names all the same: a handler's
    // parameter (`function press(mouse: MouseEvent)`), and the base a
    // program's own painted type has, for a property that takes any.
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        MouseEvent, WheelEventObject, PaintedItem,
    ]));
    engine.register_singleton::<PlanarTransform>(MODULE, Version::new(1, 0));
    // Qt's animations, as they are (docs/DIALECT.md §4.9, M1): a `Behavior`,
    // a `Transition` and what they run, and the `ViewTransition` a view or
    // an arrangement tells its transition which child it moves with. An animation's `property` names a
    // member of what it moves by the name that object has, so in a file of
    // Ljós's API it is `fill` on a `Rectangle`; the compat pass renames it.
    // `AnchorAnimation` and `ParentAnimation` move what an `AnchorChanges`
    // and a `ParentChange` change. The Animators are here too, rather than
    // rewritten to a `NumberAnimation`: they move the picture and write the
    // property once, at the end, which a script reads. An
    // `AnimationController` is the only way to put an animation at a point
    // of its run by hand, which no animation says of itself.
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Animation, PropertyAnimation, NumberAnimation, ColorAnimation, RotationAnimation,
        SmoothedAnimation, SpringAnimation, SequentialAnimation, ParallelAnimation,
        PauseAnimation, ScriptAction, PropertyAction, Behavior, Transition, ViewTransition,
        Easing, FrameAnimation, AnchorAnimation, ParentAnimation, Animator, OpacityAnimator,
        XAnimator, YAnimator, ScaleAnimator, RotationAnimator, UniformAnimator,
        AnimationController,
    ]));
    // Qt's `PinchArea`, as it is, beside the `Pinch` gesture
    // (docs/DIALECT.md §4.14). Its grouped `pinch` is a member, not a
    // type, so it does not take the gesture's name.
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [PinchArea]));
    faces(engine, &[rectangle, text, pointer_area, loader]);
    for meta in enums() {
        engine.register_type(MODULE, Version::new(1, 0), MetaRef::Static(meta));
    }
}

/// Qt's shapes, as they are (docs/DIALECT.md §4.14): `QtQuick.Shapes`'
/// types and the elements of a `Path` (which Qt has in `QtQuick`).
pub(crate) fn register_shapes(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Shape, ShapePath, ShapeGradient, LinearGradient, RadialGradient, ConicalGradient,
        Path, PathMove, PathLine, PathQuad, PathCubic, PathArc, PathAngleArc,
        PathCurve, PathSvg, PathPolyline, PathMultiline, PathRectangle,
        PathAttribute, PathPercent,
    ]));
}

/// A `Flickable`, and the views: `PathView`, `TableView` and `TreeView` are
/// views as Qt's are, with what they attach to a delegate, and a list's
/// `section` is a `ViewSection`, whose criteria a file names through it.
pub(crate) fn register_views(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Flickable, PathView, TableView, TreeView, ViewSection,
    ]));
    faces(engine, &[list_view, grid_view]);
}

/// The text fields, their validators, and what a `TextEdit`'s
/// `textDocument` and `cursorSelection` give.
pub(crate) fn register_text_input(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        TextInput, TextEdit, IntValidator, DoubleValidator, RegularExpressionValidator,
        TextDocument, TextSelection,
    ]));
}

/// Qt's `Flipable`, as it is: an item with a front and a back.
pub(crate) fn register_flipable(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Flipable]));
}

/// Qt's `Sprite` and `SpriteSequence`, as they are: an animation of the
/// frames of an image, and the sprites it goes between.
pub(crate) fn register_sprites(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Sprite, SpriteSequence]));
}

/// Qt's `MultiPointTouchArea` and its `TouchPoint`s, as they are, until
/// the gestures take a finger each (docs/DIALECT.md §4.14).
pub(crate) fn register_multi_touch(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        MultiPointTouchArea, TouchPoint, GestureEvent,
    ]));
}

/// A `Canvas` is kept as it is (§4.7).
pub(crate) fn register_canvas(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Canvas]));
}

/// Qt's `QtQuick.Effects` (`RectangularShadow`, `MultiEffect`) are items
/// and visuals, so they are this module's, not one of their own, and so
/// are Ljós's `BackdropEffect` and `BackdropGroup` beside them.
pub(crate) fn register_effects(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        RectangularShadow, MultiEffect, BackdropEffect, BackdropGroup,
    ]));
}

/// Qt's `VectorImage`, as it is (docs/DIALECT.md §4.14): an SVG or Lottie
/// file drawn as shapes.
pub(crate) fn register_vector_image(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [crate::VectorImage]));
}

/// A shader file is a type of its own (`import "ripple.wgsl" as Ripple`):
/// what it makes is a `ShaderItem`, whose properties are the shader's
/// uniforms and whose `state` says whether it compiled, which is what a
/// file reads to put something else in its place. A `Capture` is the
/// picture a shader reads of an item. Qt's `ShaderEffect`,
/// `ShaderEffectSource` and `GridMesh` stay in `QtQuick`.
pub(crate) fn register_shader_effect(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [ShaderItem, Capture]));
}

/// The gestures, and what carries data to a `DropArea`.
pub(crate) fn register_handlers(engine: &Engine) {
    faces(
        engine,
        &[tap, hover, drag, pointer, pinch, wheel, drag_source],
    );
}

/// A `FontLoader` is kept as it is: it adds a font a file names by its
/// family, as Qt's does. So is a `SystemPalette`, the platform's colours,
/// and a `Palette`, the colours a file gives an item whole.
pub(crate) fn register_fonts(engine: &Engine) {
    engine.register_module(
        ljos_engine::module!("Ljos.Ui" 1.0 => [FontLoader, SystemPalette, Palette]),
    );
}

/// A `DropArea`, and the `DragEvent` its signals give.
pub(crate) fn register_drop_area(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [DropArea, DragEvent]));
}

fn faces(engine: &Engine, faces: &[fn() -> &'static MetaObject]) {
    for face in faces {
        engine.register_type(MODULE, Version::new(1, 0), MetaRef::Static(face()));
    }
}

/// The enums of Qt's `Qt` namespace, each a type of its own with Qt's
/// numbers (docs/DIALECT.md §4.3.1): `Align.Left`, `Key.Digit0`,
/// `Permission.Status.Granted`. Nothing makes one; a file reads its keys.
fn enums() -> &'static [MetaObject] {
    static METAS: OnceLock<Vec<MetaObject>> = OnceLock::new();
    METAS.get_or_init(|| {
        ljos_engine::ljos_enums::ljos_enums()
            .iter()
            .map(|e| {
                let keys: Vec<(&str, i64)> =
                    e.keys.iter().map(|k| (k.name.as_str(), k.value)).collect();
                let meta = MetaBuilder::new(e.type_name()).module(MODULE).uncreatable();
                if e.flags {
                    meta.flags(e.enum_name(), &keys)
                } else {
                    meta.enumeration(e.enum_name(), &keys)
                }
                .build()
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        let engine = Engine::new();
        crate::register(&engine);
        engine
    }

    #[test]
    fn a_face_is_the_type_it_faces_under_its_new_names() {
        let engine = engine();
        let face = engine.lookup_type(MODULE, "Rectangle").expect("registered");
        let native = Rectangle::static_meta();
        assert!(face.inherits(native));
        assert!(MetaRef::ptr_eq(
            face.face_of().expect("a face"),
            &MetaRef::Static(native)
        ));
        // The same property at the same index, so a native handle is one.
        assert_eq!(face.property_index("fill"), native.property_index("color"));
        assert_eq!(face.property_index("color"), None);
        assert!(face.signal_index("fillChanged").is_some());
        assert_eq!(face.signal_index("colorChanged"), None);
        // The rest is the native's.
        assert_eq!(
            face.property_index("radius"),
            native.property_index("radius")
        );
        assert!(
            face.prototype()
                .is_some_and(|p| p.inherits(Item::static_meta()))
        );
        assert_eq!(face.own_properties().len(), native.own_properties().len());
    }

    /// `takeOver` is the handler's grab permissions seen as one boolean:
    /// true is Qt's `CanTakeOverFromAnything` alone, false the handler's
    /// default (docs/DIALECT.md §4.7). A `Wheel` has no grab permissions,
    /// so no `takeOver`.
    #[test]
    fn a_gestures_take_over_is_its_handlers_grab_permissions() {
        use crate::handlers::{PointerHandler, grab_permission as g};
        use ljos_engine::{Value, WriteKind};
        let engine = engine();
        for name in ["Tap", "Hover", "Drag", "Pointer"] {
            let face = engine.lookup_type(MODULE, name).expect("registered");
            let take_over = face.property_index("takeOver").expect(name);
            let perms = face.property_index("grabPermissions").expect(name);
            let gesture = engine.create_by_name(MODULE, name, None).expect(name);
            let read = |p| engine.read(gesture, p);
            assert_eq!(read(take_over), Value::Bool(false), "{name}");
            assert_eq!(read(perms).to_number() as i32, g::DEFAULT, "{name}");
            engine
                .write(gesture, take_over, Value::Bool(true), WriteKind::Imperative)
                .expect(name);
            assert_eq!(
                read(perms).to_number() as i32,
                g::CAN_TAKE_OVER_FROM_ANYTHING
            );
            assert_eq!(read(take_over), Value::Bool(true), "{name}");
            engine
                .write(
                    gesture,
                    take_over,
                    Value::Bool(false),
                    WriteKind::Imperative,
                )
                .expect(name);
            assert_eq!(read(perms).to_number() as i32, g::DEFAULT, "{name}");
        }
        let wheel = engine.lookup_type(MODULE, "Wheel").expect("registered");
        assert_eq!(wheel.property_index("takeOver"), None);
        // Qt's handlers keep Qt's names only.
        assert_eq!(
            PointerHandler::static_meta().property_index("takeOver"),
            None
        );
    }

    #[test]
    fn a_renamed_type_is_found_by_its_new_name_only() {
        let engine = engine();
        let area = engine
            .lookup_type(MODULE, "PointerArea")
            .expect("registered");
        assert!(area.inherits(MouseArea::static_meta()));
        assert!(engine.lookup_type(MODULE, "MouseArea").is_none());
        assert!(engine.lookup_type("QtQuick", "MouseArea").is_some());
    }

    #[test]
    fn the_shapes_are_qts_as_they_are() {
        let engine = engine();
        for (name, meta) in [
            ("Shape", Shape::static_meta()),
            ("ShapePath", ShapePath::static_meta()),
            ("PathSvg", PathSvg::static_meta()),
            ("LinearGradient", LinearGradient::static_meta()),
            ("GradientStop", GradientStop::static_meta()),
        ] {
            let found = engine.lookup_type(MODULE, name).expect(name);
            assert!(MetaRef::ptr_eq(&found, &MetaRef::Static(meta)), "{name}");
        }
    }

    #[test]
    fn a_gesture_takes_what_its_handler_accepts() {
        let engine = engine();
        let gestures = [
            ("Tap", TapHandler::static_meta()),
            ("Hover", HoverHandler::static_meta()),
            ("Drag", DragHandler::static_meta()),
            ("Pointer", PointHandler::static_meta()),
            ("Pinch", PinchHandler::static_meta()),
            ("Wheel", WheelHandler::static_meta()),
        ];
        for (name, native) in gestures {
            let gesture = engine.lookup_type(MODULE, name).expect("registered");
            assert!(gesture.inherits(native), "{name}");
            for (old, new) in GESTURE_RENAMES {
                assert_eq!(
                    gesture.property_index(new),
                    native.property_index(old),
                    "{name}.{new}"
                );
                assert_eq!(gesture.property_index(old), None, "{name}.{old}");
            }
            assert!(engine.lookup_type(MODULE, &native.name).is_none(), "{name}");
        }
        let tap = engine.lookup_type(MODULE, "Tap").expect("registered");
        assert!(tap.signal_index("buttonsChanged").is_some());
        // A wheel takes no buttons, as its handler takes none.
        let wheel = engine.lookup_type(MODULE, "Wheel").expect("registered");
        assert!(wheel.property_index("modifiers").is_some());
        assert_eq!(wheel.property_index("buttons"), None);
    }

    /// `DragSource.active` and the `Drag.active` of the same item are one
    /// attached object, which a drag in the scene reads.
    #[test]
    fn a_drag_source_is_what_qt_s_drag_attaches() {
        let engine = engine();
        let source = engine
            .lookup_type(MODULE, "DragSource")
            .expect("registered");
        assert!(
            engine
                .lookup_type(MODULE, "Drag")
                .is_some_and(|d| d.inherits(DragHandler::static_meta()))
        );
        let item = engine
            .create(MetaRef::Static(Item::static_meta()), None)
            .expect("an item");
        let by_face = engine.attached_object(item, &source).expect("attached");
        let by_qt = engine
            .attached_object(item, &MetaRef::Static(Drag::static_meta()))
            .expect("attached");
        assert_eq!(by_face, by_qt);
        assert_eq!(crate::drag_attached(&engine, item), Some(by_face));
    }

    #[test]
    fn a_face_that_renames_what_a_base_declares_has_the_base_s_members_as_its_own() {
        let engine = engine();
        let hover = engine.lookup_type(MODULE, "Hover").expect("registered");
        let native = HoverHandler::static_meta();
        assert!(hover.inherits(native));
        assert!(hover.inherits(crate::PointerHandler::static_meta()));
        assert_eq!(
            hover.property_index("devices"),
            native.property_index("acceptedDevices")
        );
        assert_eq!(hover.property_index("acceptedDevices"), None);
        // `devices` is declared by PointerHandler, so the face describes
        // PointerHandler's members as its own and builds on what it does.
        let own = |name: &str| hover.own_properties().iter().any(|p| p.name == name);
        assert!(own("devices") && own("hovered") && own("enabled"));
        assert!(!own("acceptedDevices"));
        let prototype = hover.prototype().expect("a prototype");
        assert!(!prototype.inherits(crate::PointerHandler::static_meta()));
        // And `takeOver`, its grab permissions seen as one boolean.
        assert_eq!(
            hover.own_properties().len(),
            native.own_properties().len()
                + crate::PointerHandler::static_meta().own_properties().len()
                + 1
        );
    }

    #[test]
    fn a_loader_s_source_component_is_its_component() {
        let engine = engine();
        let face = engine.lookup_type(MODULE, "Loader").expect("registered");
        let native = Loader::static_meta();
        assert_eq!(
            face.property_index("component"),
            native.property_index("sourceComponent")
        );
        assert_eq!(face.property_index("sourceComponent"), None);
        assert!(face.signal_index("componentChanged").is_some());
        // A file named by a string stays, for `setSource`.
        assert_eq!(
            face.property_index("source"),
            native.property_index("source")
        );
    }

    #[test]
    fn a_kept_type_is_the_same_description() {
        let engine = engine();
        let item = engine.lookup_type(MODULE, "Item").expect("registered");
        assert!(MetaRef::ptr_eq(
            &item,
            &MetaRef::Static(Item::static_meta())
        ));
    }

    #[test]
    fn the_views_and_models_are_qt_s_own() {
        let engine = engine();
        for (module, name, native) in [
            (MODULE, "Repeater", Repeater::static_meta()),
            (
                "Ljos.Models",
                "ListModel",
                ljos_engine::ListModel::static_meta(),
            ),
            (
                "Ljos.Models",
                "ListElement",
                ljos_engine::ListElement::static_meta(),
            ),
            (
                "Ljos.Models",
                "Instantiator",
                ljos_engine::Instantiator::static_meta(),
            ),
        ] {
            let ty = engine.lookup_type(module, name).expect(name);
            assert!(MetaRef::ptr_eq(&ty, &MetaRef::Static(native)), "{name}");
        }
        // A model is not an item, and a view not a model.
        assert!(engine.lookup_type("Ljos.Models", "ListView").is_none());
    }

    #[test]
    fn the_animations_are_qt_s_own() {
        let engine = engine();
        for (name, native) in [
            ("Behavior", Behavior::static_meta()),
            ("Transition", Transition::static_meta()),
            ("NumberAnimation", NumberAnimation::static_meta()),
            ("ColorAnimation", ColorAnimation::static_meta()),
            ("PropertyAnimation", PropertyAnimation::static_meta()),
            ("RotationAnimation", RotationAnimation::static_meta()),
            ("SequentialAnimation", SequentialAnimation::static_meta()),
            ("ParallelAnimation", ParallelAnimation::static_meta()),
            ("PauseAnimation", PauseAnimation::static_meta()),
            ("ScriptAction", ScriptAction::static_meta()),
            ("PropertyAction", PropertyAction::static_meta()),
            // What a view or an arrangement tells the transition it runs:
            // without it a `Transition` of Ljos.Ui could not ask which
            // child it moves, or to where.
            ("ViewTransition", ViewTransition::static_meta()),
            // What moves what a state re-anchors or reparents.
            ("AnchorAnimation", AnchorAnimation::static_meta()),
            ("ParentAnimation", ParentAnimation::static_meta()),
            // What moves the picture and writes the property at the end.
            ("Animator", Animator::static_meta()),
            ("OpacityAnimator", OpacityAnimator::static_meta()),
            ("XAnimator", XAnimator::static_meta()),
            ("YAnimator", YAnimator::static_meta()),
            ("ScaleAnimator", ScaleAnimator::static_meta()),
            ("RotationAnimator", RotationAnimator::static_meta()),
            ("UniformAnimator", UniformAnimator::static_meta()),
            // What drives an animation by hand.
            ("AnimationController", AnimationController::static_meta()),
        ] {
            let ty = engine.lookup_type(MODULE, name).expect(name);
            assert!(MetaRef::ptr_eq(&ty, &MetaRef::Static(native)), "{name}");
        }
    }

    #[test]
    fn grid_view_calls_its_passages_enter_and_exit() {
        let engine = engine();
        let face = engine.lookup_type(MODULE, "GridView").expect("registered");
        let native = GridView::static_meta();
        assert!(face.inherits(native));
        assert_eq!(face.property_index("enter"), native.property_index("add"));
        assert_eq!(face.property_index("exit"), native.property_index("remove"));
        assert_eq!(face.property_index("add"), None);
        assert_eq!(
            face.property_index("cellWidth"),
            native.property_index("cellWidth")
        );
    }

    #[test]
    fn what_ljos_ui_keeps_of_qt_quick_is_qt_quick_s() {
        let engine = engine();
        for (name, native) in [
            ("PathView", PathView::static_meta()),
            ("TableView", TableView::static_meta()),
            ("TreeView", TreeView::static_meta()),
            ("Canvas", Canvas::static_meta()),
            ("KeyNavigation", keys::KeyNavigation::static_meta()),
            ("Rotation", Rotation::static_meta()),
            ("Scale", Scale::static_meta()),
            ("Translate", Translate::static_meta()),
            ("Matrix4x4", Matrix4x4::static_meta()),
            ("MouseEvent", MouseEvent::static_meta()),
            ("WheelEvent", WheelEventObject::static_meta()),
            ("DragEvent", DragEvent::static_meta()),
            ("PaintedItem", PaintedItem::static_meta()),
            ("Palette", Palette::static_meta()),
            ("LayoutMirroring", LayoutMirroring::static_meta()),
            ("FrameAnimation", FrameAnimation::static_meta()),
            ("FocusScope", focus::FocusScope::static_meta()),
            ("StandardKey", keys::StandardKey::static_meta()),
            ("EnterKey", EnterKey::static_meta()),
        ] {
            let ours = engine.lookup_type(MODULE, name).expect(name);
            let qt = engine.lookup_type("QtQuick", name).expect(name);
            assert!(ours.inherits(native) && qt.inherits(native), "{name}");
        }
        for (name, native) in [
            ("RectangularShadow", RectangularShadow::static_meta()),
            ("MultiEffect", MultiEffect::static_meta()),
            ("BackdropEffect", BackdropEffect::static_meta()),
            ("BackdropGroup", BackdropGroup::static_meta()),
        ] {
            let ours = engine.lookup_type(MODULE, name).expect(name);
            let qt = engine.lookup_type("QtQuick.Effects", name).expect(name);
            assert!(ours.inherits(native) && qt.inherits(native), "{name}");
        }
        // A shader is a file of its own type in Ljós; Qt's items stay
        // QtQuick's alone.
        for (name, native) in [
            ("ShaderItem", ShaderItem::static_meta()),
            ("Capture", Capture::static_meta()),
        ] {
            let ours = engine.lookup_type(MODULE, name).expect(name);
            assert!(ours.inherits(native), "{name}");
            assert!(engine.lookup_type("QtQuick", name).is_none(), "{name}");
        }
        for name in ["ShaderEffect", "ShaderEffectSource", "GridMesh"] {
            assert!(engine.lookup_type(MODULE, name).is_none(), "{name}");
            assert!(engine.lookup_type("QtQuick", name).is_some(), "{name}");
        }
        // The motion a user prefers is an enum of Ljos.Ui beside the
        // contrast, though Qt 6.11's `Qt` has no such enum.
        let motion = engine
            .lookup_type(MODULE, "MotionPreference")
            .expect("MotionPreference");
        assert_eq!(motion.enum_key("None"), Some(0));
        assert_eq!(motion.enum_key("Reduced"), Some(1));
    }

    #[test]
    fn list_view_calls_its_passages_enter_and_exit() {
        let engine = engine();
        let face = engine.lookup_type(MODULE, "ListView").expect("registered");
        let native = ListView::static_meta();
        assert!(face.inherits(native));
        assert_eq!(face.property_index("enter"), native.property_index("add"));
        assert_eq!(face.property_index("exit"), native.property_index("remove"));
        assert_eq!(face.property_index("add"), None);
        assert_eq!(face.property_index("remove"), None);
        assert!(face.signal_index("enterChanged").is_some());
        // What a file reads of the type is the native's.
        assert!(face.enum_key("Horizontal").is_some());
        assert_eq!(face.property_index("key"), native.property_index("key"));
        assert_eq!(
            face.property_index("addDisplaced"),
            native.property_index("addDisplaced")
        );
    }

    #[test]
    fn a_text_s_alignment_wrapping_and_format_are_renamed() {
        let engine = engine();
        let face = engine.lookup_type(MODULE, "Text").expect("registered");
        let native = Text::static_meta();
        // The renames are written once, in `text()`: the face's own members
        // are the native's at the same places, so they are read back here.
        let faced = face.face_of().expect("a face");
        assert_eq!(face.own_properties().len(), faced.own_properties().len());
        let renamed: Vec<_> = face
            .own_properties()
            .iter()
            .zip(faced.own_properties())
            .filter(|(new, old)| new.name != old.name)
            .map(|(new, old)| (old.name.to_string(), new.name.to_string()))
            .collect();
        // What a Text calls its alignment, wrapping and format, as the
        // files lowered for it are written.
        for (old, new) in [
            ("horizontalAlignment", "align"),
            ("wrapMode", "wrap"),
            ("textFormat", "format"),
        ] {
            assert!(
                renamed.contains(&(old.to_string(), new.to_string())),
                "{old} is not {new}: {renamed:?}"
            );
        }
        for (old, new) in &renamed {
            assert_eq!(face.property_index(new), native.property_index(old));
            assert_eq!(face.property_index(old), None, "{old}");
            assert!(face.signal_index(&format!("{new}Changed")).is_some());
        }
        for kept in ["elide", "color", "font", "verticalAlignment"] {
            assert_eq!(face.property_index(kept), native.property_index(kept));
        }
    }
}
