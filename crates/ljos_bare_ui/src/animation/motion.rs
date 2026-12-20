//! What reduced motion does to an animated property, as on the desktop
//! (`ljos_quick::animation::motion`, docs/design/motion.md): what slides,
//! grows or turns is at its end at once; a fade or a change of colour
//! moves nothing and tells that something changed, so it stays, at most
//! [`REDUCED_FADE_MAX_MS`] long. So does a number of the program's own
//! that no binding carries into what moves.

use ljos_engine::{Atom, Engine, ObjectId, PropIndex, PropertyAccess, TypeTag};

/// The longest a fade is under reduced motion. The desktop takes it from
/// `ljos_design::limits::motion`, which a device does not link; the two
/// must agree.
pub const REDUCED_FADE_MAX_MS: u32 = 150;

/// What a property's change is to a person who asked for less motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    /// It moves something: a place, a size, a scale, a turn, a scroll.
    Moves,
    /// It fades something or changes its colour.
    Fades,
    /// Neither, as far as its name and type tell.
    Other,
}

/// The properties whose change moves something on the screen.
const MOVES: &[&str] = &[
    "x",
    "y",
    "z",
    "width",
    "height",
    "implicitWidth",
    "implicitHeight",
    "scale",
    "rotation",
    "eulerRotation",
    "pivot",
    "contentX",
    "contentY",
    "originX",
    "originY",
    "position",
    "angle",
    "xScale",
    "yScale",
    "origin",
    "axis",
    "currentIndex",
    "offset",
    "progress",
];

/// What a change of the property `name`, of type `ty`, is.
pub(crate) fn motion_of(name: &str, ty: &TypeTag) -> Motion {
    if name == "opacity" || matches!(ty, TypeTag::Color) {
        Motion::Fades
    } else if MOVES.contains(&name) {
        Motion::Moves
    } else {
        Motion::Other
    }
}

/// Whether reduced motion takes the property `prop` of `obj`, of type
/// `ty`, to its end at once: a native property that does not fade does;
/// one the program declares does when one of the bindings it is carried
/// into is a native place, size, scale or turn. A chain too long to follow
/// is taken as one that moves.
pub(crate) fn jumps(engine: &Engine, obj: ObjectId, prop: PropIndex, ty: &TypeTag) -> bool {
    let Some((name, own)) = named(engine, obj, prop) else {
        return true;
    };
    // Only a native property is told by its name: an own one may be called
    // `opacity` and still be bound into an `x`.
    if !own {
        return motion_of(&name, ty) != Motion::Fades;
    }
    // An alias is judged as what it names.
    let Some(reach) = engine.bound_on(obj, prop) else {
        return true;
    };
    let Some((name, own)) = reach.first().and_then(|&(o, p)| named(engine, o, p)) else {
        return true;
    };
    if !own {
        return motion_of(&name, ty) != Motion::Fades;
    }
    reach[1..].iter().any(|&(o, p)| {
        named(engine, o, p).is_some_and(|(name, own)| !own && MOVES.contains(&&*name))
    })
}

/// The name of `prop` of `obj`, and whether the program declared it.
fn named(engine: &Engine, obj: ObjectId, prop: PropIndex) -> Option<(Atom, bool)> {
    let meta = engine.meta_of(obj)?;
    let p = meta.property(prop)?;
    Some((
        p.name.clone(),
        matches!(p.access, PropertyAccess::Dynamic { .. }),
    ))
}

/// A pass of `micros` that fades, as reduced motion has it.
pub(crate) fn capped_fade(micros: i64) -> i64 {
    micros.min(i64::from(REDUCED_FADE_MAX_MS) * 1000)
}
