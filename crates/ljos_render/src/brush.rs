//! What every backend makes of a [`Brush`] and a stroke before it draws
//! them, so R, B0 and T agree on the edge cases.

use peniko::kurbo::{self, BezPath, Stroke, StrokeOpts};

use crate::display_list::{Brush, BrushGradient, GradientGeometry, ImageBrush};
use crate::rgba::Rgba;

/// A brush once the gradients that are one colour, or none, are told apart.
pub(crate) enum Resolved<'a> {
    /// Nothing is painted.
    Nothing,
    /// One colour everywhere.
    Solid(Rgba),
    /// A gradient with at least two stops and room to change in.
    Gradient(&'a BrushGradient),
    /// A picture with pixels in it.
    Image(&'a ImageBrush),
}

/// Sort out the brushes that need no gradient. Both backends go through
/// here, so they agree on the edge cases.
pub(crate) fn resolve(brush: &Brush) -> Resolved<'_> {
    let g = match brush {
        Brush::Solid(c) if c.is_transparent() => return Resolved::Nothing,
        Brush::Solid(c) => return Resolved::Solid(*c),
        Brush::Image(_) if brush.is_invisible() => return Resolved::Nothing,
        Brush::Image(i) => return Resolved::Image(i),
        Brush::Gradient(g) => g,
    };
    if g.transform.determinant().abs() <= f64::EPSILON {
        return Resolved::Nothing;
    }
    let (Some(first), Some(last)) = (g.stops.first(), g.stops.last()) else {
        return Resolved::Nothing;
    };
    if g.stops.iter().all(|s| s.color.is_transparent()) {
        return Resolved::Nothing;
    }
    if g.stops.len() == 1 {
        return Resolved::Solid(first.color);
    }
    match g.geometry {
        // No direction: everything lies at the start.
        GradientGeometry::Linear { start, end } if (end - start).hypot2() <= f64::EPSILON => {
            Resolved::Solid(first.color)
        }
        // Two circles that are one circle have nothing between them.
        GradientGeometry::Radial {
            focal,
            focal_radius,
            center,
            radius,
        } if (radius.max(0.0) - focal_radius.max(0.0)).abs() <= 1e-9
            && (center - focal).hypot2() <= 1e-18 =>
        {
            Resolved::Solid(last.color)
        }
        _ => Resolved::Gradient(g),
    }
}

/// The outline of `path` stroked with `stroke`, to be filled non-zero.
pub(crate) fn stroke_outline(path: &BezPath, stroke: &Stroke, tolerance: f64) -> BezPath {
    // A pattern that never advances would never end; such a line is solid.
    let dashes = &stroke.dash_pattern;
    let usable = dashes.iter().all(|d| d.is_finite() && *d >= 0.0)
        && dashes.iter().sum::<f64>() > 1e-9
        && stroke.dash_offset.is_finite();
    let solid;
    let stroke = if dashes.is_empty() || usable {
        stroke
    } else {
        solid = Stroke {
            dash_pattern: Default::default(),
            dash_offset: 0.0,
            ..stroke.clone()
        };
        &solid
    };
    kurbo::stroke(
        path.elements().iter().copied(),
        stroke,
        &StrokeOpts::default(),
        tolerance,
    )
}

/// True when `stroke` draws something.
pub(crate) fn stroke_is_visible(stroke: &Stroke) -> bool {
    stroke.width > 0.0 && stroke.width.is_finite()
}
