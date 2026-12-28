//! `Ljos.Ui` on a device with no operating system.
//!
//! The desktop's items (`ljos_quick`) need the standard library; a device
//! links this instead: the same types under the same names, with the same
//! semantics where a program can see them (an item's geometry, its
//! anchors, a rectangle's corners and border), painted through
//! `ljos_render`'s render tree and drawn by its 16-bit tile renderer into a
//! panel one band of lines at a time ([`scene::Scene`]).
//!
//! It holds what the programs a device runs ask for, and grows with them;
//! a type it does not have is refused when the program loads, by name.

#![no_std]

extern crate alloc;

// `module!` expands to `vec![…]`, which a crate without std names itself.
use alloc::vec;
use alloc::vec::Vec;

use ljos_engine::{Engine, LjosObject, LjosType, MetaRef, QtObject, Version};

pub mod anchors;
pub mod animation;
pub mod attached;
pub mod budget;
mod containment;
pub mod effect;
pub mod flow;
pub mod input;
pub mod item;
pub mod layer;
pub mod layout;
mod layout_distribute;
mod layout_place;
pub mod positioner;
pub mod rectangle;
mod rectangle_gradient;
pub mod repeater;
pub mod scene;
pub mod screen;
pub mod shapes;
pub mod text;

pub use budget::{DEFAULT_PICTURE_BYTES, PictureBudget};
pub use effect::{GlowMemory, MultiEffect};
pub use item::Item;
pub use positioner::{Positioner, PositionerAttached};
pub use rectangle::{Rectangle, RectangleBorder};
pub use scene::{Kind, Scene, SceneError};
pub use screen::{Drawn, Screen, ScreenError, fit};

/// The hash maps here: `hashbrown`'s, with the hasher `rustc-hash` has
/// without `std`.
pub(crate) type FxHashMap<K, V> = hashbrown::HashMap<K, V, rustc_hash::FxBuildHasher>;

/// A type's enumerations as `#[ljos(enums = …)]` takes them.
pub(crate) type EnumTable = Vec<(&'static str, Vec<(&'static str, i64)>)>;

/// The keys of one enumeration.
pub(crate) fn keys(list: &[(&'static str, i32)]) -> Vec<(&'static str, i64)> {
    list.iter().map(|&(k, v)| (k, i64::from(v))).collect()
}

/// `Ljos.Core`'s `Object`, a plain object of properties.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Object", extends = QtObject)]
pub struct Object {
    #[ljos(base)]
    object: QtObject,
}

/// Registers the types: `Ljos.Ui`'s under their Ljós names, the same
/// natives under `QtQuick`'s for a file that imports it, and what
/// `Ljos.Core` has without a JS engine.
pub fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [Item, Rectangle]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Item]));
    engine.register_type(
        "Ljos.Ui",
        Version::new(1, 0),
        MetaRef::Static(rectangle::face()),
    );
    engine.register_module(ljos_engine::module!("Ljos.Core" 1.0 => [
        Object,
        ljos_engine::ClockType,
        ljos_engine::InstantType
    ]));
    text::register_text(engine);
    animation::register_animation(engine);
    effect::register_effect(engine);
    shapes::register_shapes(engine);
    layout::register_layout(engine);
    repeater::register_repeater(engine);
    input::register_input(engine);
    attached::register_attached(engine);
    engine.on_destroyed(anchors::destroyed);
    // The one place the lists and `parent` follow the tree, whoever moves
    // an item.
    engine.on_visual_parent_changed(|e, obj, parent| {
        if let Err(err) = item::sync_parent(e, obj, parent) {
            e.log(
                ljos_engine::LogLevel::Warning,
                "qml",
                alloc::format!("cannot follow a reparent: {err}"),
            );
        }
    });
}

/// The painters of the types here, most derived first.
pub fn kinds() -> Vec<Kind> {
    vec![
        Kind {
            meta: text::Text::static_meta(),
            paint: text::paint,
            corners: None,
        },
        Kind {
            meta: Rectangle::static_meta(),
            paint: rectangle::paint,
            corners: Some(rectangle::corner_radii),
        },
        Kind {
            meta: shapes::Shape::static_meta(),
            paint: shapes::paint,
            corners: None,
        },
    ]
}
