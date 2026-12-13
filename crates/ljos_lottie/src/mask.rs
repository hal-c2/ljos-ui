//! Masks and track mattes: a layer's shapes, cut by outlines (see
//! [`crate::cut`]).
//!
//! A mask is an outline in the layer's own coordinates; the masks of a
//! layer join in order (add, subtract, intersect…), each at its opacity.
//! A track matte is another layer's picture: the layer shows where that
//! picture is opaque (alpha) or light (luma), or, inverted, where it is not.

use std::sync::Arc;

use ljos::item::kurbo::{self, Affine, Join, StrokeOpts};
use ljos::item::{Brush, FillRule, Rgba, ShapeStyle};

use crate::cut::{Cutter, Outline};
use crate::model::{Mask, MaskMode, MatteMode};
use crate::render::{Op, TOLERANCE, bez_path, mean_scale};

/// What a shape covers, its stroke's outline for a stroke.
fn region(op: &Op) -> Outline {
    match &op.style {
        ShapeStyle::Fill(rule) => Outline::new(&op.path, *rule == FillRule::EvenOdd, TOLERANCE),
        ShapeStyle::Stroke(stroke) => {
            let outline = kurbo::stroke(op.path.iter(), stroke, &StrokeOpts::default(), TOLERANCE);
            Outline::new(&outline, false, TOLERANCE)
        }
    }
}

/// `op`'s parts that `cutter` lets through, each as faded as it is let
/// through.
fn cut_op(op: &Op, cutter: &Cutter, through: &mut dyn FnMut(&[bool]) -> f64, out: &mut Vec<Op>) {
    for (amount, path) in cutter.cut(&region(op), through) {
        let brush = op.brush.with_opacity(amount as f32);
        if brush.is_invisible() {
            continue;
        }
        out.push(Op {
            path: Arc::new(path),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush,
        });
    }
}

/// One mask, ready to be told whether it holds a span.
struct Part {
    mode: MaskMode,
    /// Its outline among the cutting outlines.
    at: usize,
    /// The band its expansion adds (`Some(true)`) or takes away
    /// (`Some(false)`), the outline after its own.
    grows: Option<bool>,
    inverted: bool,
    opacity: f64,
}

/// `ops`, a layer's content drawn through `world`, cut by its `masks`.
pub(crate) fn masked(ops: Vec<Op>, masks: &[Mask], t: f64, world: Affine, out: &mut Vec<Op>) {
    let mut outlines = Vec::new();
    let mut parts = Vec::new();
    for mask in masks.iter().filter(|m| m.mode != MaskMode::None) {
        let path = bez_path(&mask.path.at(t));
        let at = outlines.len();
        outlines.push(Outline::new(&(world * path.clone()), false, TOLERANCE));
        let grow = mask.expansion.num(t, 0, 0.0);
        let grows = (grow.abs() > 1e-9).then(|| {
            // The outline moved out (or in) by `grow` everywhere is the
            // mask with (or without) a band of that half width around its
            // edge, rounded at the corners as After Effects grows them.
            // The band is the layer's own, so it scales with the layer:
            // wider where the layer is stretched.
            let band = kurbo::stroke(
                path.iter(),
                &kurbo::Stroke::new(2.0 * grow.abs()).with_join(Join::Round),
                &StrokeOpts::default(),
                TOLERANCE / mean_scale(world).max(1e-9),
            );
            outlines.push(Outline::new(&(world * band), false, TOLERANCE));
            grow > 0.0
        });
        parts.push(Part {
            mode: mask.mode,
            at,
            grows,
            inverted: mask.inverted,
            opacity: (mask.opacity.num(t, 0, 100.0) / 100.0).clamp(0.0, 1.0),
        });
    }
    let Some(first) = parts.first() else {
        // Only masks whose mode is none: they cut nothing.
        out.extend(ops);
        return;
    };
    // Masks that take away start from the whole layer, the others from
    // nothing.
    let start = match first.mode {
        MaskMode::Subtract | MaskMode::Intersect | MaskMode::Darken => 1.0,
        _ => 0.0,
    };
    let mut through = |inside: &[bool]| {
        parts.iter().fold(start, |c: f64, p| {
            let mut hit = inside[p.at];
            if let Some(grows) = p.grows {
                let band = inside[p.at + 1];
                hit = if grows { hit || band } else { hit && !band };
            }
            let m = if hit != p.inverted { p.opacity } else { 0.0 };
            match p.mode {
                MaskMode::Add => c + m * (1.0 - c),
                MaskMode::Subtract => c * (1.0 - m),
                MaskMode::Intersect => c * m,
                MaskMode::Lighten => c.max(m),
                MaskMode::Darken => c.min(m),
                MaskMode::Difference => (c - m).abs(),
                MaskMode::None => c,
            }
        })
    };
    let cutter = Cutter::new(&outlines);
    for op in &ops {
        cut_op(op, &cutter, &mut through, out);
    }
}

/// `ops`, a layer's picture, drawn through `matte`, its matte source's
/// picture (bottom first), by `mode`.
pub(crate) fn matted(ops: Vec<Op>, matte: &[Op], mode: MatteMode, out: &mut Vec<Op>) {
    let inverted = matches!(mode, MatteMode::AlphaInverted | MatteMode::LumaInverted);
    if matte.is_empty() {
        // Nothing to see through: an inverted matte shows everything.
        if inverted {
            out.extend(ops);
        }
        return;
    }
    let outlines: Vec<Outline> = matte.iter().map(region).collect();
    let colors: Vec<Rgba> = matte.iter().map(|op| color(&op.brush)).collect();
    let luma = matches!(mode, MatteMode::Luma | MatteMode::LumaInverted);
    let mut through = |inside: &[bool]| {
        // The matte's own pixel there: its shapes laid over each other.
        let [mut r, mut g, mut b, mut a] = [0.0f64; 4];
        for (c, _) in colors.iter().zip(inside).filter(|(_, i)| **i) {
            let keep = 1.0 - f64::from(c.a);
            r = f64::from(c.r) + r * keep;
            g = f64::from(c.g) + g * keep;
            b = f64::from(c.b) + b * keep;
            a = f64::from(c.a) + a * keep;
        }
        // Luma counts light as Rec. 709 does, on the premultiplied colour,
        // so a transparent matte lets nothing through either way.
        let v = if luma {
            0.2126 * r + 0.7152 * g + 0.0722 * b
        } else {
            a
        };
        if inverted { 1.0 - v } else { v }
    };
    let cutter = Cutter::new(&outlines);
    for op in &ops {
        cut_op(op, &cutter, &mut through, out);
    }
}

/// One premultiplied colour for what `brush` paints: a gradient's stops
/// averaged, which is exact for the flat colours mattes are nearly always
/// drawn in.
fn color(brush: &Brush) -> Rgba {
    match brush {
        Brush::Solid(c) => *c,
        Brush::Gradient(g) if !g.stops.is_empty() => {
            let n = g.stops.len() as f32;
            let sum = g.stops.iter().fold([0.0f32; 4], |s, stop| {
                let c = stop.color;
                [s[0] + c.r, s[1] + c.g, s[2] + c.b, s[3] + c.a]
            });
            Rgba::from_premul(sum[0] / n, sum[1] / n, sum[2] / n, sum[3] / n)
        }
        Brush::Gradient(_) => Rgba::TRANSPARENT,
        Brush::Image(i) => Rgba::from_premul(1.0, 1.0, 1.0, 1.0).with_opacity(i.opacity),
    }
}
