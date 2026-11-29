//! What reduced motion does to an animated property (ARCHITECTURE §14,
//! docs/design/motion.md). It is there to spare people for whom movement
//! on the screen brings on dizziness or nausea (WCAG 2.2 SC 2.3.3): what
//! slides, grows or turns is at its end at once. A fade or a change of
//! colour moves nothing and tells that something changed, so it stays, at
//! most [`REDUCED_FADE_MAX_MS`] long. So does a number of the
//! application's own that no binding carries into what moves: a progress,
//! a mix, a shader's time.
//!
//! The one place that says which property is which, so that the driver,
//! the entrances and exits of popups and pages, and their tests agree.

use ljos_engine::{Atom, Engine, ObjectId, PropIndex, PropertyAccess, TypeTag};

pub(crate) use ljos_design::limits::motion::REDUCED_FADE_MAX_MS;

/// What a property's change is to a person who asked for less motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    /// It moves something: a place, a size, a scale, a turn, a scroll.
    Moves,
    /// It fades something or changes its colour.
    Fades,
    /// Neither, as far as its name and type tell: a property of the
    /// application's own, which is what its bindings make of it
    /// ([`jumps`]), or a native one such as a radius.
    Other,
}

/// The properties whose change moves something on the screen: an item's
/// place and size, its scale and rotation, where a Flickable's content is,
/// how far a Drawer is in, what the Translate, Scale and Rotation
/// transforms hold, and a 3D node's place, turn, scale and pivot.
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
/// `ty`, to its end at once. A native property that does not fade does.
/// One the application declares moves something only through what its
/// bindings carry it into: it does when one of them is a native place,
/// size, scale or turn (an `x: f * 100`), also when another feeds a fade,
/// and otherwise keeps its curve as a fade does, so that a progress or a
/// shader's time still shows its change. A chain too long to follow is
/// taken as one that moves.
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

/// The name of `prop` of `obj`, and whether the application declared it.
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

#[cfg(test)]
mod tests {
    use ljos_engine::TypeTag;

    use super::{Motion, capped_fade, motion_of};

    #[test]
    fn a_place_a_size_a_scale_and_a_turn_move() {
        for name in [
            "x",
            "y",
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
            "position",
            "angle",
            "xScale",
            "yScale",
        ] {
            assert_eq!(motion_of(name, &TypeTag::Real), Motion::Moves, "{name}");
        }
    }

    #[test]
    fn opacity_and_any_colour_fade() {
        assert_eq!(motion_of("opacity", &TypeTag::Real), Motion::Fades);
        assert_eq!(motion_of("color", &TypeTag::Color), Motion::Fades);
        assert_eq!(motion_of("borderTint", &TypeTag::Color), Motion::Fades);
    }

    #[test]
    fn a_number_of_the_applications_own_is_told_by_its_bindings() {
        // Its name says nothing: features/a11y/reduced-motion-own-numbers.feature
        // has what its bindings make of it.
        assert_eq!(motion_of("level", &TypeTag::Real), Motion::Other);
    }

    #[test]
    fn a_fade_is_cut_to_the_limit_and_a_shorter_one_kept() {
        assert_eq!(capped_fade(1_000_000), 150_000);
        assert_eq!(capped_fade(100_000), 100_000);
        assert_eq!(capped_fade(0), 0);
    }
}
