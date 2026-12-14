//! Masks and track mattes: a layer's shapes, cut by outlines (see
//! [`crate::cut`]).
//!
//! A mask is an outline in the layer's own coordinates; the masks of a
//! layer join in order (add, subtract, intersect…), each at its opacity.
//! A track matte is another layer's picture: the layer shows where that
//! picture is opaque (alpha) or light (luma), or, inverted, where it is not.
//!
//! What lets a picture through applies to it once, as a whole: shapes that
//! may overlap are cut together (see [`crate::cut::Cutter::cut_stack`]), so one
//! hidden under another stays hidden however faint both become. A layer's
//! or a group's opacity fades its picture the same way ([`faded`]).
//!
//! Where a gradient of a matte shows, what the matte lets through runs as
//! that gradient does: the layer is drawn there with a gradient brush of
//! the same geometry, each stop the layer's colour at what the matte lets
//! through at that stop.

use std::sync::Arc;

use ljos::item::kurbo::{self, Affine, Join, Rect, Shape as _, StrokeOpts};
use ljos::item::{BlendMode, Brush, BrushGradient, FillRule, GradientStop, Rgba, ShapeStyle};

use crate::cut::{Cutter, Outline, Shown, Through, nested};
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

/// The gradients a cut's amounts may run along, by the index `through`
/// names them by.
type Ramps<'a> = [Option<&'a BrushGradient>];

/// `ops` (bottom first) cut by `cutter`, each stack of them that may
/// overlap as one picture.
fn cut_ops(
    ops: &[Op],
    cutter: &Cutter,
    through: &mut Through<'_>,
    ramps: &Ramps<'_>,
    out: &mut Vec<Op>,
) {
    for stack in stacks(ops) {
        cut_one(ops, &stack, cutter, through, ramps, out);
    }
}

/// The ops of one `stack` cut by `cutter` together.
fn cut_one(
    ops: &[Op],
    stack: &[usize],
    cutter: &Cutter,
    through: &mut Through<'_>,
    ramps: &Ramps<'_>,
    out: &mut Vec<Op>,
) {
    let regions: Vec<Outline> = stack.iter().map(|&i| region(&ops[i])).collect();
    let shapes: Vec<(&Outline, f64)> = regions
        .iter()
        .zip(stack)
        .map(|(r, &i)| (r, least_alpha(&ops[i].brush)))
        .collect();
    for (&i, pieces) in stack.iter().zip(cutter.cut_stack(&shapes, through)) {
        let brush = &ops[i].brush;
        let pieces = match uniform_alpha(brush) {
            Some(alpha) => nested(pieces, alpha),
            None => pieces,
        };
        for (shown, path) in pieces {
            let brush = match shown {
                Shown::Flat(amount) => brush.with_opacity(amount as f32),
                Shown::Ramp(g, amounts) => along(brush, ramps.get(g).copied().flatten(), &amounts),
            };
            if brush.is_invisible() {
                continue;
            }
            out.push(Op {
                path: Arc::new(path),
                style: ShapeStyle::Fill(FillRule::NonZero),
                brush,
                // A shape cut stays in the blend groups it was drawn in.
                groups: ops[i].groups.clone(),
            });
        }
    }
}

/// `brush` let through by `amounts`, one at each stop of `gradient`: a
/// solid colour becomes that gradient in the colour, each stop as much of
/// it as is let through there. What shows is as the gradient runs, so it is
/// exact between the stops too. Any other brush is let through by the
/// amounts' mean.
fn along(brush: &Brush, gradient: Option<&BrushGradient>, amounts: &[f64]) -> Brush {
    match (brush, gradient) {
        (Brush::Solid(c), Some(g)) if g.stops.len() == amounts.len() => {
            Brush::Gradient(Arc::new(BrushGradient {
                geometry: g.geometry,
                stops: g
                    .stops
                    .iter()
                    .zip(amounts)
                    .map(|(stop, &a)| GradientStop {
                        offset: stop.offset,
                        color: c.with_opacity(a as f32),
                    })
                    .collect(),
                spread: g.spread,
                transform: g.transform,
            }))
        }
        _ => {
            let mean = amounts.iter().sum::<f64>() / amounts.len().max(1) as f64;
            brush.with_opacity(mean as f32)
        }
    }
}

/// The alpha `brush` paints with everywhere, if it is one.
fn uniform_alpha(brush: &Brush) -> Option<f64> {
    match brush {
        Brush::Solid(c) => Some(f64::from(c.a)),
        Brush::Gradient(g) => {
            let first = g.stops.first()?.color.a;
            g.stops
                .iter()
                .all(|stop| (stop.color.a - first).abs() < 1e-6)
                .then_some(f64::from(first))
        }
        Brush::Image(_) => None,
    }
}

/// `ops` (bottom first), a layer's or a group's picture, faded by
/// `opacity` as a whole.
pub(crate) fn faded(ops: Vec<Op>, opacity: f64, out: &mut Vec<Op>) {
    if opacity >= 1.0 {
        out.extend(ops);
        return;
    }
    if opacity.is_nan() || opacity <= 0.0 {
        return;
    }
    let cutter = Cutter::new(&[]);
    for stack in stacks(&ops) {
        if let [i] = stack[..] {
            // Alone, it fades as it is, a stroke still a stroke.
            let op = &ops[i];
            let brush = op.brush.with_opacity(opacity as f32);
            if !brush.is_invisible() {
                out.push(Op {
                    path: op.path.clone(),
                    style: op.style.clone(),
                    brush,
                    groups: op.groups.clone(),
                });
            }
            continue;
        }
        cut_one(
            &ops,
            &stack,
            &cutter,
            &mut |_, values| {
                values.push(opacity);
                None
            },
            &[],
            out,
        );
    }
}

/// The least alpha `brush` paints with anywhere: how much of what is under
/// it it surely hides. A picture's own pixels are not looked at, so it is
/// taken to hide nothing, and what is under it is drawn as it was.
fn least_alpha(brush: &Brush) -> f64 {
    match brush {
        Brush::Solid(c) => f64::from(c.a),
        Brush::Gradient(g) if !g.stops.is_empty() => g
            .stops
            .iter()
            .map(|stop| f64::from(stop.color.a))
            .fold(1.0, f64::min),
        Brush::Gradient(_) | Brush::Image(_) => 0.0,
    }
}

/// Where `op` may paint, or more.
fn reach(op: &Op) -> Rect {
    let bounds = op.path.bounding_box();
    match &op.style {
        ShapeStyle::Fill(_) => bounds,
        ShapeStyle::Stroke(stroke) => {
            // A miter reaches out by up to its limit, a square cap by the
            // half width times the square root of two.
            let out = stroke.width.abs() / 2.0 * stroke.miter_limit.max(std::f64::consts::SQRT_2);
            bounds.inflate(out, out)
        }
    }
}

/// `ops` split into stacks, each bottom first, such that the ops of two
/// stacks never overlap: those whose reaches touch, and those touching
/// them, are one stack.
fn stacks(ops: &[Op]) -> Vec<Vec<usize>> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let reaches: Vec<Rect> = ops.iter().map(reach).collect();
    let mut parent: Vec<usize> = (0..ops.len()).collect();
    let mut order: Vec<usize> = (0..ops.len()).collect();
    order.sort_by(|&a, &b| reaches[a].x0.total_cmp(&reaches[b].x0));
    // Those whose reach still runs on past the left side of the next.
    let mut running: Vec<usize> = Vec::new();
    for &i in &order {
        let r = reaches[i];
        running.retain(|&j| reaches[j].x1 >= r.x0);
        for &j in &running {
            let q = reaches[j];
            if q.y0 <= r.y1 && r.y0 <= q.y1 {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                parent[a.max(b)] = a.min(b);
            }
        }
        running.push(i);
    }
    let mut stacks: Vec<Vec<usize>> = Vec::new();
    let mut at: Vec<Option<usize>> = vec![None; ops.len()];
    for i in 0..ops.len() {
        let r = root(&mut parent, i);
        match at[r] {
            Some(k) => stacks[k].push(i),
            None => {
                at[r] = Some(stacks.len());
                stacks.push(vec![i]);
            }
        }
    }
    stacks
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

/// `ops`, a layer's content drawn through `world`, cut by its `masks` and
/// faded by `opacity`, the layer's.
pub(crate) fn masked(
    ops: Vec<Op>,
    masks: &[Mask],
    t: f64,
    world: Affine,
    opacity: f64,
    out: &mut Vec<Op>,
) {
    let mut outlines = Vec::new();
    let mut parts = Vec::new();
    for mask in masks.iter().filter(|m| m.mode != MaskMode::None) {
        let outline = mask.path.at(t);
        if !outline.closed {
            // After Effects leaves an open mask out of what the layer
            // shows (it is there for effects and strokes to follow), and
            // lottie-web draws it as an empty outline.
            continue;
        }
        let path = bez_path(&outline);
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
        // Only masks whose mode is none, or open ones: they cut nothing.
        faded(ops, opacity, out);
        return;
    };
    // Masks that take away start from the whole layer, the others from
    // nothing.
    let start = match first.mode {
        MaskMode::Subtract | MaskMode::Intersect | MaskMode::Darken => 1.0,
        _ => 0.0,
    };
    let mut through = |inside: &[bool], values: &mut Vec<f64>| {
        let kept = parts.iter().fold(start, |c: f64, p| {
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
        });
        values.push(kept * opacity);
        None
    };
    cut_ops(&ops, &Cutter::new(&outlines), &mut through, &[], out);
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
    let flat: Vec<Rgba> = matte.iter().map(|op| color(&op.brush)).collect();
    let ramps: Vec<Option<&BrushGradient>> = matte
        .iter()
        .map(|op| match &op.brush {
            Brush::Gradient(g) if g.stops.len() >= 2 => Some(&**g),
            _ => None,
        })
        .collect();
    let luma = matches!(mode, MatteMode::Luma | MatteMode::LumaInverted);
    // What the matte lets through where it is `inside`, the shape `ramp`
    // painting `instead`.
    let value = |inside: &[bool], ramp: Option<(usize, Rgba)>| {
        // The matte's own pixel there: its shapes laid over each other,
        // each blend group mixed in by its mode.
        let colour = |k: usize| match ramp {
            Some((at, instead)) if at == k => instead,
            _ => flat[k],
        };
        let c = laid(matte, 0, inside, 0, &colour);
        let (r, g, b, a) = (
            f64::from(c.r),
            f64::from(c.g),
            f64::from(c.b),
            f64::from(c.a),
        );
        // Luma counts light as Rec. 709 does, on the premultiplied colour,
        // so a transparent matte lets nothing through either way.
        let v = if luma {
            0.2126 * r + 0.7152 * g + 0.0722 * b
        } else {
            a
        };
        if inverted { 1.0 - v } else { v }
    };
    let mut through = |inside: &[bool], values: &mut Vec<f64>| {
        // Where a gradient shows, the matte's pixel is affine in its
        // colour, and so is what it lets through: that at each of its stops
        // is what a gradient brush needs to run as it does. Under it, any
        // other gradient is taken at its stops' mean.
        let top = (0..matte.len())
            .rev()
            .find(|&k| inside[k] && ramps[k].is_some());
        match top.and_then(|k| ramps[k].map(|g| (k, g))) {
            Some((k, g)) => {
                values.extend(
                    g.stops
                        .iter()
                        .map(|stop| value(inside, Some((k, stop.color)))),
                );
                Some(k)
            }
            None => {
                values.push(value(inside, None));
                None
            }
        }
    };
    cut_ops(&ops, &Cutter::new(&outlines), &mut through, &ramps, out);
}

/// The matte's ops laid over each other where `inside` says each covers
/// the pixel, nested as `render::paint_ops` nests blend groups: a group's
/// ops are laid over nothing, and what they make is mixed with what lies
/// beneath by the group's mode. `ops` start at index `at` of the matte,
/// whose op `k` paints `colour(k)` there.
fn laid(
    ops: &[Op],
    at: usize,
    inside: &[bool],
    depth: usize,
    colour: &dyn Fn(usize) -> Rgba,
) -> Rgba {
    let mut c = Rgba::TRANSPARENT;
    let mut i = 0;
    while let Some(op) = ops.get(i) {
        let Some(group) = op.groups.get(depth) else {
            if inside[at + i] {
                c = BlendMode::Normal.composite(c, colour(at + i));
            }
            i += 1;
            continue;
        };
        let n = ops[i..]
            .iter()
            .take_while(|o| o.groups.get(depth) == Some(group))
            .count();
        let layer = laid(&ops[i..i + n], at + i, inside, depth + 1, colour);
        c = group.mode.composite(c, layer);
        i += n;
    }
    c
}

/// One premultiplied colour for what `brush` paints: a gradient's stops
/// averaged where another gradient over it is what a cut runs along.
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

#[cfg(test)]
mod tests {
    use ljos::item::kurbo::Point;
    use ljos::item::{GradientGeometry, Spread};

    use super::*;

    fn fill(rect: Rect, color: Rgba) -> Op {
        Op {
            path: Arc::new(rect.to_path(1e-3)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(color),
            groups: Vec::new(),
        }
    }

    /// The area of the ops whose brush `keep` picks.
    fn area(ops: &[Op], keep: impl Fn(&Brush) -> bool) -> f64 {
        ops.iter()
            .filter(|op| keep(&op.brush))
            .map(|op| op.path.area().abs())
            .sum()
    }

    /// A red square half covered by a white one, both opaque: what lets
    /// half of them through shows each at half, and none of the red under
    /// the white.
    fn shows_the_pair_at_half_once(out: &[Op]) {
        for op in out {
            let Brush::Solid(c) = op.brush else {
                panic!("a solid brush, not {:?}", op.brush);
            };
            assert!((c.a - 0.5).abs() < 0.01, "{c:?}");
        }
        let red = area(out, |b| matches!(b, Brush::Solid(c) if c.g < 0.01));
        let white = area(out, |b| matches!(b, Brush::Solid(c) if c.g > 0.4));
        assert!((red - 50.0).abs() < 1e-6, "red {red}");
        assert!((white - 50.0).abs() < 1e-6, "white {white}");
    }

    fn pair() -> Vec<Op> {
        vec![
            fill(
                Rect::new(0.0, 0.0, 10.0, 10.0),
                Rgba::from_straight(1.0, 0.0, 0.0, 1.0),
            ),
            fill(
                Rect::new(5.0, 0.0, 10.0, 10.0),
                Rgba::from_straight(1.0, 1.0, 1.0, 1.0),
            ),
        ]
    }

    #[test]
    fn a_half_matte_lets_overlapping_fills_through_once() {
        let matte = [fill(
            Rect::new(-1.0, -1.0, 11.0, 11.0),
            Rgba::from_straight(1.0, 1.0, 1.0, 0.5),
        )];
        let mut out = Vec::new();
        matted(pair(), &matte, MatteMode::Alpha, &mut out);
        shows_the_pair_at_half_once(&out);
    }

    #[test]
    fn half_opacity_fades_overlapping_fills_once() {
        let mut out = Vec::new();
        faded(pair(), 0.5, &mut out);
        shows_the_pair_at_half_once(&out);
    }

    #[test]
    fn a_gradient_matte_lets_through_as_it_runs() {
        // White on the left to black on the right, as a luma matte: the
        // red square comes out as the same ramp in red, not at the grey
        // the stops average to.
        let ramp = BrushGradient::new(
            GradientGeometry::Linear {
                start: Point::new(0.0, 0.0),
                end: Point::new(100.0, 0.0),
            },
            vec![
                GradientStop {
                    offset: 0.0,
                    color: Rgba::from_straight(1.0, 1.0, 1.0, 1.0),
                },
                GradientStop {
                    offset: 1.0,
                    color: Rgba::from_straight(0.0, 0.0, 0.0, 1.0),
                },
            ],
            Spread::Pad,
        );
        let matte = [Op {
            path: Arc::new(Rect::new(0.0, 0.0, 100.0, 10.0).to_path(1e-3)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Gradient(Arc::new(ramp.clone())),
            groups: Vec::new(),
        }];
        let red = Rgba::from_straight(1.0, 0.0, 0.0, 1.0);
        let mut out = Vec::new();
        matted(
            vec![fill(Rect::new(0.0, 0.0, 100.0, 10.0), red)],
            &matte,
            MatteMode::Luma,
            &mut out,
        );
        assert!((area(&out, |_| true) - 1000.0).abs() < 1e-6);
        for op in &out {
            let Brush::Gradient(g) = &op.brush else {
                panic!("a gradient brush, not {:?}", op.brush);
            };
            assert_eq!(g.geometry, ramp.geometry);
            assert_eq!(g.stops.len(), 2);
            assert_eq!(g.stops[0].color, red);
            assert!(g.stops[1].color.a < 0.01, "{:?}", g.stops[1]);
        }
    }

    /// A luma matte sees its source as drawn: a grey multiplied over a
    /// grey is darker than either, not the top grey alone.
    #[test]
    fn a_luma_matte_mixes_its_sources_blend_groups() {
        let grey = |groups| Op {
            groups,
            ..fill(
                Rect::new(0.0, 0.0, 10.0, 10.0),
                Rgba::from_premul(0.5, 0.5, 0.5, 1.0),
            )
        };
        let multiply = crate::render::BlendGroup {
            mode: BlendMode::Multiply,
            id: 0,
        };
        let matte = [grey(Vec::new()), grey(vec![multiply])];
        let white = Rgba::from_premul(1.0, 1.0, 1.0, 1.0);
        let mut out = Vec::new();
        matted(
            vec![fill(Rect::new(0.0, 0.0, 10.0, 10.0), white)],
            &matte,
            MatteMode::Luma,
            &mut out,
        );
        assert!((area(&out, |_| true) - 100.0).abs() < 1e-6);
        for op in &out {
            let Brush::Solid(c) = op.brush else {
                panic!("a colour, not {:?}", op.brush)
            };
            assert!((c.a - 0.25).abs() < 1e-3, "{c:?}");
        }
    }
}
