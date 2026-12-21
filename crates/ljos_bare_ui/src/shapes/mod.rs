//! Shapes on a device: `Shape`, `ShapePath`, and `Path` with the elements
//! it is made of, as the desktop's (`ljos_quick/src/shapes/`) are, under
//! the same names in `QtQuick.Shapes`, `QtQuick` and `Ljos.Ui`.
//!
//! The objects hold what QML wrote. A path's outline is worked out by
//! `ljos_render::path` when it is asked for and kept until something it
//! was made from changes ([`path::geometry`]); a Shape hands the outlines
//! to the tile renderer as `DrawOp::Shape`s ([`shape::paint`]), which fills
//! them and strokes them (caps, joins and dashes) itself. A Shape that does
//! not change costs nothing: nothing here runs unless a property it read
//! did change.
//!
//! A path is filled with a colour, with one of the gradients
//! ([`gradient`]), which the tile renderer paints itself, or with the
//! picture of an item whose layer is enabled (`fillItem`), which the scene
//! takes ([`crate::layer`]).
//!
//! Left out, as no program a device runs uses them yet:
//!
//! - `PathAttribute` and `PathPercent`, which only a `PathView` reads;
//! - the pointer's use of `Shape.containsMode` (`contains()` keeps it).

// `module!` expands to `vec![…]`, which a crate without std names itself.
use alloc::vec;

pub mod gradient;
pub mod path;
pub mod shape;
pub mod shape_path;

pub use gradient::{
    ConicalGradient, Gradient, GradientStop, LinearGradient, RadialGradient, ShapeGradient,
};
pub use path::{
    Path, PathAngleArc, PathArc, PathCubic, PathCurve, PathGeometry, PathLine, PathMove,
    PathMultiline, PathPolyline, PathQuad, PathRectangle, PathSvg, geometry,
};
pub use shape::{Shape, paint};
pub use shape_path::ShapePath;

use ljos_engine::Engine;

/// Registers `QtQuick.Shapes`, the path types in `QtQuick` (where Qt keeps
/// them), and all of them under `Ljos.Ui` by Qt's names, as the desktop's
/// `register_shapes` does (docs/DIALECT.md §4.14).
pub fn register_shapes(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick.Shapes" 1.15 => [
        Shape, ShapePath, ShapeGradient, LinearGradient, RadialGradient, ConicalGradient,
    ]));
    // Its own list, merged into the module by the registry.
    engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [
        Gradient, GradientStop, Path, PathMove, PathLine, PathQuad, PathCubic, PathArc, PathAngleArc,
        PathCurve, PathSvg, PathPolyline, PathMultiline, PathRectangle,
    ]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Shape, ShapePath, ShapeGradient, LinearGradient, RadialGradient, ConicalGradient,
        Gradient, GradientStop, Path, PathMove, PathLine, PathQuad, PathCubic, PathArc, PathAngleArc,
        PathCurve, PathSvg, PathPolyline, PathMultiline, PathRectangle,
    ]));
}
