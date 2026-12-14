//! One frame of a composition as filled and stroked paths.
//!
//! Everything ends as [`Op`]s, the shapes the display list draws for
//! QtQuick.Shapes and SVG, so a Lottie frame is tessellated, anti-aliased
//! and given its gradients by the same code on every backend.
//!
//! The order follows the format: the first layer of a list is on top, and
//! so is the first item of a shape group. A fill or stroke paints every
//! path before it in its group, those of nested groups included, each
//! group's own transform applied; a trim cuts the paths before it.

use std::cell::Cell;
use std::sync::Arc;

use ljos::item::kurbo::{
    self, Affine, BezPath, Cap, Join, ParamCurve, ParamCurveArclen, PathSeg, Point, Rect,
    Shape as _, Vec2,
};
use ljos::item::{
    BlendMode, Brush, BrushGradient, DisplayListBuilder, FillRule, GradientGeometry, GradientStop,
    ImageBrush, Rgba, ShapeStyle, Spread,
};

use crate::effect;
use crate::mask;
use crate::model::{
    Bez, Composition, DashKind, Gradient, Layer, LayerKind, Modifier, Paint, Position, Prop,
    Repeater, Shape, StrokeStyle, Transform,
};
use crate::modifiers;

/// How deep compositions may hold each other: a file whose assets hold
/// themselves stops here instead of overflowing the stack.
const MAX_DEPTH: usize = 16;

/// How many layers one frame may visit, precomps' layers included.
/// MAX_DEPTH bounds how deep one branch goes; this bounds how many
/// branches there are, so precomps that each hold the next a few times
/// over cost a bounded frame instead of one exponential in their depth.
const LAYER_BUDGET: usize = 10_000;

/// Curve flattening tolerance for the built-in shapes, in composition
/// pixels.
pub(crate) const TOLERANCE: f64 = 0.05;

/// One shape to draw, in the coordinates the frame was asked for.
#[derive(Clone, Debug)]
pub struct Op {
    pub path: Arc<BezPath>,
    pub style: ShapeStyle,
    pub brush: Brush,
    /// The blend groups the shape is drawn in, outermost first: empty for
    /// one laid over what is below it as normal. Ops next to each other
    /// in one group are drawn together ([`paint_ops`]).
    pub groups: Vec<BlendGroup>,
}

/// A layer's or a style's blend mode (`bm`): what it draws is drawn
/// together and mixed with what is below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendGroup {
    pub mode: BlendMode,
    /// Tells apart two groups next to each other, each mixed on its own.
    pub id: u32,
}

/// Draws `ops` into `out`, each run of ops in one blend group as one
/// group of the display list ([`DisplayListBuilder::blend`]).
pub fn paint_ops(ops: &[Op], out: &mut DisplayListBuilder) {
    out.reserve(ops.len());
    put(ops, 0, out);
}

fn put(ops: &[Op], depth: usize, out: &mut DisplayListBuilder) {
    let mut i = 0;
    while let Some(op) = ops.get(i) {
        let Some(group) = op.groups.get(depth) else {
            out.shape(op.path.clone(), op.style.clone(), op.brush.clone());
            i += 1;
            continue;
        };
        let n = ops[i..]
            .iter()
            .take_while(|o| o.groups.get(depth) == Some(group))
            .count();
        let mut inner = DisplayListBuilder::new();
        put(&ops[i..i + n], depth + 1, &mut inner);
        out.blend(group.mode, inner);
        i += n;
    }
}

/// The shapes of `comp` at `frame`, mapped by `view` (composition to
/// item coordinates), bottom first.
pub fn render(comp: &Composition, frame: f64, view: Affine) -> Vec<Op> {
    // The last frame is part of the run, but a layer's out point is
    // exclusive: draw the end just before it, where the layers still are.
    let t = if frame >= comp.out_point {
        comp.out_point - 1e-3
    } else {
        frame
    };
    let mut out = Vec::new();
    let mut budget = Budget {
        left: LAYER_BUDGET,
        cut: 0,
    };
    // What the frame shows, which a blur or a shadow need draw no further
    // than.
    let area = view.transform_rect_bbox(Rect::new(0.0, 0.0, comp.width, comp.height));
    let walk = Walk {
        comp,
        area,
        ids: Cell::new(0),
    };
    // A frame that runs out keeps what it drew before it did.
    let _ = layers(&walk, &comp.layers, t, view, 1.0, 0, &mut budget, &mut out);
    out
}

/// What every layer of one frame shares.
struct Walk<'a> {
    comp: &'a Composition,
    area: Rect,
    /// The next blend group's id.
    ids: Cell<u32>,
}

impl Walk<'_> {
    fn group(&self, mode: BlendMode) -> BlendGroup {
        let id = self.ids.get();
        self.ids.set(id.wrapping_add(1));
        BlendGroup { mode, id }
    }
}

/// The frame's layer budget ran out before all that was asked for was
/// drawn: what was drawn is only part of the picture, so nothing may be
/// seen through it.
struct Spent;

/// What one frame may still visit, and where it stopped short.
struct Budget {
    /// Layers and matte links the frame may still visit (LAYER_BUDGET).
    left: usize,
    /// How many compositions were left out for lying deeper than
    /// MAX_DEPTH. Unlike a spent budget this stops only that branch, so a
    /// picture drawn while it grew is not all there, though the frame goes
    /// on.
    cut: usize,
}

impl Budget {
    fn spend(&mut self) -> Result<(), Spent> {
        self.left = self.left.checked_sub(1).ok_or(Spent)?;
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn layers(
    walk: &Walk<'_>,
    list: &[Layer],
    t: f64,
    m: Affine,
    alpha: f64,
    depth: usize,
    budget: &mut Budget,
    out: &mut Vec<Op>,
) -> Result<(), Spent> {
    if depth > MAX_DEPTH {
        budget.cut += 1;
        return Ok(());
    }
    for (i, layer) in list.iter().enumerate().rev() {
        budget.spend()?;
        // A matte source is seen only through the layer it mattes.
        if layer.hidden || layer.matte_source {
            continue;
        }
        let start = out.len();
        let drawn = draw_matted(walk, list, i, t, m, alpha, depth, budget, out);
        // The layer, its matte, masks and effects applied, is what mixes
        // with the layers below it. A precomp that ran out of budget part
        // way keeps what it drew, so that part mixes by its mode too.
        if layer.blend != BlendMode::Normal && out.len() > start {
            let group = walk.group(layer.blend);
            for op in &mut out[start..] {
                op.groups.insert(0, group);
            }
        }
        drawn?;
    }
    Ok(())
}

/// The layer at `i` of `list`, seen through its track matte if it has one.
/// A matte source with a matte of its own lends the picture that matte
/// leaves (Skia's `skottie-chained-mattes.json`), and so on down the
/// chain. A link whose source is already in the chain (`tp` can name a
/// layer that mattes it back) lends nothing, as a source that is not there
/// does; each link is charged to the frame's layer budget, and a frame
/// that runs out draws nothing more, the layer at `i` included: a matte
/// drawn in part would show the layer where the rest would hide it. For
/// that reason too a source that holds compositions deeper than MAX_DEPTH
/// lends no matte: the layer at `i` is not drawn, though the frame goes on.
#[allow(clippy::too_many_arguments)]
fn draw_matted(
    walk: &Walk<'_>,
    list: &[Layer],
    i: usize,
    t: f64,
    m: Affine,
    alpha: f64,
    depth: usize,
    budget: &mut Budget,
    out: &mut Vec<Op>,
) -> Result<(), Spent> {
    if list[i].matte.is_none() {
        return draw_layer(walk, list, &list[i], t, m, alpha, depth, budget, out);
    }
    // Each link's own picture, from the layer drawn down its chain. A link
    // that draws nothing (or only paint that leaves no pixel) shows
    // nothing whatever its source lends, so the chain is followed only
    // while there is something to see through.
    // Walked in a loop, not by recursion: a valid chain is as long as the
    // list, and the stack is not.
    let mut links: Vec<(usize, Vec<Op>)> = Vec::new();
    let mut at = Some(i);
    while let Some(k) = at {
        let layer = &list[k];
        // The source's own opacity counts, what the layers around both
        // lend counts once, on the layer drawn.
        let a = if links.is_empty() { alpha } else { 1.0 };
        let mut own = Vec::new();
        let cut = budget.cut;
        draw_layer(walk, list, layer, t, m, a, depth, budget, &mut own)?;
        if !links.is_empty() && budget.cut != cut {
            return Ok(());
        }
        let Some(matte) = layer.matte else {
            links.push((k, own));
            break;
        };
        let blank = !shows(&own);
        links.push((k, own));
        if blank {
            break;
        }
        let source = match matte.source {
            Some(ind) => list.iter().position(|l| l.index == Some(ind)),
            None => k.checked_sub(1),
        };
        at = source.filter(|s| !links.iter().any(|(l, _)| l == s));
        if at.is_some() {
            budget.spend()?;
        }
    }
    // The chain's end lends its own picture (or, matted by nothing, what
    // nothing lets through); each link up sees through the one below.
    let mut picture = Vec::new();
    for (k, own) in links.into_iter().rev() {
        let mut next = Vec::new();
        match list[k].matte {
            Some(matte) if shows(&own) => mask::matted(own, &picture, matte.mode, &mut next),
            Some(_) => {}
            None => next = own,
        }
        picture = next;
    }
    out.extend(picture);
    Ok(())
}

/// Whether any of `ops` can leave a pixel: a shape painted with nothing
/// (a fill whose colour has alpha 0, say) still takes its place in the
/// list.
fn shows(ops: &[Op]) -> bool {
    ops.iter().any(|op| !op.brush.is_invisible())
}

/// One layer, its masks applied, whether or not something else is drawn
/// through it.
#[allow(clippy::too_many_arguments)]
fn draw_layer(
    walk: &Walk<'_>,
    list: &[Layer],
    layer: &Layer,
    t: f64,
    m: Affine,
    alpha: f64,
    depth: usize,
    budget: &mut Budget,
    out: &mut Vec<Op>,
) -> Result<(), Spent> {
    if t < layer.in_point || t >= layer.out_point {
        return Ok(());
    }
    // A Transform effect moves what the layer draws inside its own
    // transform; the layers parented to it do not move with it.
    let (fx, fx_alpha) = effect::transform(&layer.effects, t);
    let a = alpha * (layer.transform.opacity.num(t, 0, 100.0) / 100.0) * fx_alpha;
    if a <= 0.0 {
        return Ok(());
    }
    let world = m * layer_matrix(list, layer, t, 0) * fx;
    // The layer's opacity fades its picture as a whole, its masks cut.
    // Out of budget, an unmasked layer still shows what it drew, faded;
    // a masked one shows nothing, as a mask cuts what it is given and a
    // part would show as if it were the whole.
    let start = out.len();
    let mut own = Vec::new();
    let drawn = draw_content(walk, layer, t, world, depth, budget, &mut own);
    if layer.masks.is_empty() {
        mask::faded(own, a, out);
    } else if drawn.is_ok() {
        mask::masked(own, &layer.masks, t, world, a, out);
    }
    drawn?;
    // Effects take the layer as its masks leave it, as After Effects
    // orders them; their controls' keyframes are on the layer's own time,
    // as its transform's are.
    if layer.effects.iter().any(|e| e.enabled) {
        let mut drawn = out.split_off(start);
        let own = match layer.kind {
            LayerKind::Precomp { width, height, .. } if width > 0.0 && height > 0.0 => {
                Some(Rect::new(0.0, 0.0, width, height))
            }
            _ => None,
        };
        effect::apply(&layer.effects, t, world, walk.area, own, &mut drawn);
        out.append(&mut drawn);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_content(
    walk: &Walk<'_>,
    layer: &Layer,
    t: f64,
    world: Affine,
    depth: usize,
    budget: &mut Budget,
    out: &mut Vec<Op>,
) -> Result<(), Spent> {
    let comp = walk.comp;
    match &layer.kind {
        LayerKind::Shapes(shapes) => shape_layer(walk, shapes, t, world, out),
        LayerKind::Precomp { id, remap, .. } => {
            let Some(inner) = comp.assets.get(id) else {
                return Ok(());
            };
            let inner_t = remap.as_ref().map_or_else(
                || inner_time(layer, t),
                |r| remapped(layer, r.num(t, 0, 0.0) * comp.frame_rate),
            );
            return layers(walk, inner, inner_t, world, 1.0, depth + 1, budget, out);
        }
        LayerKind::Solid {
            color,
            width,
            height,
        } => {
            let mut path = Rect::new(0.0, 0.0, *width, *height).to_path(TOLERANCE);
            path.apply_affine(world);
            let [r, g, b, _] = *color;
            out.push(Op {
                path: Arc::new(path),
                style: ShapeStyle::Fill(FillRule::NonZero),
                brush: Brush::Solid(Rgba::from_straight(r as f32, g as f32, b as f32, 1.0)),
                groups: Vec::new(),
            });
        }
        LayerKind::Text(text) => {
            // A glyph that is a composition of its own runs from the
            // text layer's start, as a precomp's layers do. A frame whose
            // budget a glyph spends stops there, as it does for any layer.
            let glyph_t = t - layer.start_time;
            let mut spent = None;
            let mut glyph = |g: &Layer, m: Affine, a: f64, out: &mut Vec<Op>| {
                if spent.is_none() {
                    let one = std::slice::from_ref(g);
                    spent = layers(walk, one, glyph_t, m, a, depth + 1, budget, out).err();
                }
            };
            crate::typeset::draw(comp, text, t, world, 1.0, &mut glyph, out);
            if let Some(spent) = spent {
                return Err(spent);
            }
        }
        LayerKind::Image { id } => {
            let Some(picture) = comp.images.get(id) else {
                return Ok(());
            };
            let Some(image) = picture.image.get() else {
                return Ok(());
            };
            // The layer is the asset's size; pixels of another size are
            // stretched to it, as other players draw them.
            let (iw, ih) = (f64::from(image.width()), f64::from(image.height()));
            let (w, h) = match (picture.width, picture.height) {
                (w, h) if w > 0.0 && h > 0.0 => (w, h),
                _ => (iw, ih),
            };
            if iw <= 0.0 || ih <= 0.0 {
                return Ok(());
            }
            let mut path = Rect::new(0.0, 0.0, w, h).to_path(TOLERANCE);
            path.apply_affine(world);
            out.push(Op {
                path: Arc::new(path),
                style: ShapeStyle::Fill(FillRule::NonZero),
                brush: Brush::Image(Arc::new(ImageBrush {
                    image: image.clone(),
                    transform: world * Affine::scale_non_uniform(w / iw, h / ih),
                    repeat: [false, false],
                    smooth: true,
                    opacity: 1.0,
                })),
                groups: Vec::new(),
            });
        }
        LayerKind::Empty => {}
    }
    Ok(())
}

/// The time a precomposition's own layers are drawn at: its start time
/// and stretch move and scale what is inside it. A layer's own keyframes
/// (and its in and out points) are on the time of the composition it sits
/// in, whatever its start time, as lottie-web and ThorVG read them: in
/// HAL-C2's cat the ball's `st: -1` would otherwise put it a frame ahead.
fn inner_time(layer: &Layer, t: f64) -> f64 {
    (t - layer.start_time) / layer.stretch
}

/// The time a remapped precomposition's own layers are drawn at, `frame`
/// being where its remap (`tm`) points. The remap replaces the start time
/// and the stretch, as lottie-web 5.13.0 reads it (the format's 1.0.1
/// spec would stretch first). A remap that ends exactly on the layer's out
/// point shows the frame before it, as lottie-web does, so the last
/// frame of a remap that runs to the end is not left blank. "Exactly" is
/// up to the rounding of seconds times frame rate, a few units in the last
/// place, so a remap genuinely short of the end keeps its own frame.
fn remapped(layer: &Layer, frame: f64) -> f64 {
    if (frame - layer.out_point).abs() <= layer.out_point.abs().max(1.0) * 8.0 * f64::EPSILON {
        layer.out_point - 1.0
    } else {
        frame
    }
}

/// A layer's transform with its parents', each at its own time. Parents
/// lend their transform only, never their opacity.
fn layer_matrix(list: &[Layer], layer: &Layer, t: f64, depth: usize) -> Affine {
    let own = own_matrix(layer, t);
    let parent = layer
        .parent
        .filter(|_| depth < MAX_DEPTH)
        .and_then(|p| list.iter().find(|l| l.index == Some(p)));
    match parent {
        Some(p) => layer_matrix(list, p, t, depth + 1) * own,
        None => own,
    }
}

/// A layer's own transform at `t`, turned along its path when it orients
/// itself.
fn own_matrix(layer: &Layer, t: f64) -> Affine {
    let turn = if layer.auto_orient {
        heading(&layer.transform.position, t)
    } else {
        0.0
    };
    turned_matrix(&layer.transform, t, turn)
}

fn point(p: &Prop, t: f64) -> Point {
    p.point(t)
}

/// Frames apart of the two points whose line gives an auto-oriented
/// layer's heading.
const HEADING_STEP: f64 = 0.01;

/// The direction a moving position heads in at `t`, in radians: that of the
/// step from it to just after it, or, at and past the last key, from just
/// before the last key to it. While the position stands still between keys
/// it keeps the heading it arrived with, the path's own tangent at the key
/// it stopped on, and before it first moves it already faces the way it
/// will set off, rather than snapping back upright for the length of the
/// stop. Players differ while a layer stands still; this follows the path.
/// Zero for a position that never moves, so a layer turns only once it has
/// a path.
fn heading(position: &Position, t: f64) -> f64 {
    let span = match position {
        Position::Joined(p) => p.span(),
        Position::Split(x, y) => match (x.span(), y.span()) {
            (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
            (a, b) => a.or(b),
        },
    };
    let Some((first, last)) = span else {
        return 0.0;
    };
    let from = t.clamp(first, (last - HEADING_STEP).max(first));
    let step = position_at(position, from + HEADING_STEP) - position_at(position, from);
    if step.hypot2() >= 1e-18 {
        return step.atan2();
    }
    // Standing still: the latest key at or before `from` that the position
    // reached by moving gives the way it was last heading; with none, the
    // first key after it that it leaves by moving gives the way it will go.
    let mut keys: Vec<f64> = match position {
        Position::Joined(p) => p.key_times().collect(),
        Position::Split(x, y) => x.key_times().chain(y.key_times()).collect(),
    };
    keys.sort_by(f64::total_cmp);
    keys.dedup();
    let arrivals = keys
        .iter()
        .rev()
        .filter(|&&k| k <= from && k > first)
        .map(|&k| position_at(position, k) - position_at(position, k - HEADING_STEP));
    let departures = keys
        .iter()
        .filter(|&&k| k > from && k < last)
        .map(|&k| position_at(position, k + HEADING_STEP) - position_at(position, k));
    arrivals
        .chain(departures)
        .find(|way| way.hypot2() >= 1e-18)
        .map_or(0.0, |way| way.atan2())
}

fn position_at(position: &Position, t: f64) -> Point {
    match position {
        Position::Joined(p) => point(p, t),
        Position::Split(x, y) => Point::new(x.num(t, 0, 0.0), y.num(t, 0, 0.0)),
    }
}

/// Position, then rotation, skew and scale about the anchor.
fn matrix(tr: &Transform, t: f64) -> Affine {
    turned_matrix(tr, t, 0.0)
}

/// As [`matrix`], turned by `turn` radians more, and a 3D layer's turns
/// about x and y seen straight on: the picture After Effects' orthographic
/// view gives, with no camera.
fn turned_matrix(tr: &Transform, t: f64, turn: f64) -> Affine {
    let anchor = point(&tr.anchor, t);
    let position = position_at(&tr.position, t);
    let scale = tr.scale.at(t);
    let sx = scale.first().copied().unwrap_or(100.0) / 100.0;
    let sy = scale.get(1).copied().unwrap_or(sx * 100.0) / 100.0;
    let rotation = tr.rotation.num(t, 0, 0.0).to_radians() + turn;
    let skew = skew(tr.skew.num(t, 0, 0.0), tr.skew_axis.num(t, 0, 0.0));
    Affine::translate(position.to_vec2())
        * turns(tr, t, rotation)
        * skew
        * Affine::scale_non_uniform(sx, sy)
        * Affine::translate(-anchor.to_vec2())
}

/// A slant of `degrees` along an axis `axis` degrees from the x axis.
pub(crate) fn skew(degrees: f64, axis: f64) -> Affine {
    if degrees == 0.0 {
        return Affine::IDENTITY;
    }
    // The format turns the shape by the skew axis, slants it across and
    // turns it back (the reverse of what is read here, as kurbo applies
    // the rightmost matrix first). After Effects' picture of
    // `group-skew-axis.json` stretches a square along its 45° axis.
    let axis = axis.to_radians();
    Affine::rotate(-axis) * Affine::skew((-degrees.to_radians()).tan(), 0.0) * Affine::rotate(axis)
}

/// A layer's turns in the plane of the picture: about z alone for a 2D
/// layer; for a 3D one, about z, then y, then x, then its orientation's z,
/// y and x, flattened onto the picture by dropping depth. Angles turn
/// clockwise on the screen, y pointing down.
fn turns(tr: &Transform, t: f64, about_z: f64) -> Affine {
    let rx = tr.rotation_x.num(t, 0, 0.0).to_radians();
    let ry = tr.rotation_y.num(t, 0, 0.0).to_radians();
    let or = tr.orientation.at(t);
    let o = |k: usize| or.get(k).copied().unwrap_or(0.0).to_radians();
    if rx == 0.0 && ry == 0.0 && or.iter().all(|v| *v == 0.0) {
        return Affine::rotate(about_z);
    }
    let m = [
        about_x(o(0)),
        about_y(o(1)),
        about_z_3d(o(2)),
        about_x(rx),
        about_y(ry),
        about_z_3d(about_z),
    ]
    .into_iter()
    .reduce(mul3)
    .unwrap_or(IDENTITY3);
    Affine::new([m[0][0], m[1][0], m[0][1], m[1][1], 0.0, 0.0])
}

type Mat3 = [[f64; 3]; 3];

const IDENTITY3: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn mul3(a: Mat3, b: Mat3) -> Mat3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn about_x(a: f64) -> Mat3 {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn about_y(a: f64) -> Mat3 {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn about_z_3d(a: f64) -> Mat3 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// The transform and opacity a group's `tr` item gives everything in it.
fn group_transform(items: &[Shape], t: f64) -> (Affine, f64) {
    items
        .iter()
        .find_map(|s| match s {
            Shape::Transform(tr) => Some((matrix(tr, t), tr.opacity.num(t, 0, 100.0) / 100.0)),
            _ => None,
        })
        .unwrap_or((Affine::IDENTITY, 1.0))
}

/// A shape layer's contents: every shape is built and cut by the modifiers
/// after it first, then each style paints the shapes before it as they
/// ended up. A modifier reaches the shapes before it in its group and in
/// the groups before it there, whichever of them a style paints, so a trim
/// after a group cuts what the group's own stroke draws. A merge is the
/// exception: its outline is a shape of its own, which the styles after it
/// paint in place of those it merged, and it takes only the shapes no style
/// before it has painted. A shape a style has painted passes it as it is,
/// to the styles after it too: Skia's pictures of
/// `skottie-mergepaths-effect.json` fill the whole star and circle of every
/// mode below their group's own fill, and so where the exclude layer's
/// shapes, painted before its merge, overlap.
fn shape_layer(walk: &Walk<'_>, items: &[Shape], t: f64, m: Affine, out: &mut Vec<Op>) {
    let mut pieces = Vec::new();
    collect(items, t, m, &mut pieces);
    let paths: Vec<Drawn> = pieces
        .into_iter()
        .map(
            |Piece {
                 mut path,
                 map,
                 taken,
                 ..
             }| {
                path.apply_affine(map);
                Drawn { path, taken }
            },
        )
        .collect();
    paint(walk, items, t, m, 1.0, &paths, out);
}

/// The outline `items` draw at `t`, all their shapes in one path: how a
/// glyph of the file's `chars` is read.
pub(crate) fn outline(items: &[Shape], t: f64) -> BezPath {
    let mut pieces = Vec::new();
    collect(items, t, Affine::IDENTITY, &mut pieces);
    let paths: Vec<Drawn> = pieces
        .into_iter()
        .map(
            |Piece {
                 mut path,
                 map,
                 taken,
                 ..
             }| {
                path.apply_affine(map);
                Drawn { path, taken }
            },
        )
        .collect();
    merged(&paths).unwrap_or_default()
}

/// One shape's path in its own coordinates, and what maps them to the
/// frame's.
pub(crate) struct Piece {
    pub(crate) path: BezPath,
    pub(crate) map: Affine,
    /// Once a merge after the shape has taken it into its outline: how
    /// many slots on the merge's own slot is. Modifiers after the merge
    /// leave the shape be.
    pub(crate) taken: Option<usize>,
    /// Once a style after the shape in its group has painted it: a merge
    /// after that leaves the shape out of its outline.
    pub(crate) painted: bool,
}

/// A shape's path in the frame's coordinates, and how many slots on the
/// merge that took it is, if one did: a style past that slot paints the
/// merge's outline instead.
struct Drawn {
    path: BezPath,
    taken: Option<usize>,
}

/// How many shapes `items` hold, those of nested groups included: the
/// slots `collect` gives them, in the same order.
fn shape_count(items: &[Shape], t: f64) -> usize {
    units(items).fold(0, |n, u| n.saturating_add(unit_count(&u, t)))
}

/// How many slots `collect` gives one unit.
fn unit_count(unit: &Unit, t: f64) -> usize {
    match unit {
        Unit::Repeated(prefix, rp) => {
            let (n, per) = repeat_plan(prefix, rp, t);
            n * per
        }
        Unit::Item(Shape::Group(inner)) => shape_count(inner, t),
        Unit::Item(Shape::Modifier(Modifier::Merge(_))) => 1,
        Unit::Item(s) if s.is_geometry() => 1,
        Unit::Item(_) => 0,
    }
}

/// One step of a group's items as `collect` builds them and `paint`
/// paints them: an item, or everything before a repeater, which it draws
/// again for each copy.
#[derive(Clone, Copy)]
enum Unit<'a> {
    Item(&'a Shape),
    /// The items before a repeater, the repeater's own before it among
    /// them: a repeater repeats the copies of one before it.
    Repeated(&'a [Shape], &'a Repeater),
}

/// The units of a group's items: everything up to its last repeater as
/// one, then each item after it. Only the last repeater is split at here;
/// those before it are inside its unit, split at when that is walked, so
/// `collect` and `paint` meet every repeater the same way.
fn units(items: &[Shape]) -> impl DoubleEndedIterator<Item = Unit<'_>> {
    let last = items.iter().rposition(|s| matches!(s, Shape::Repeater(_)));
    let (head, rest) = match last.map(|k| (k, &items[k])) {
        Some((k, Shape::Repeater(rp))) => (Some(Unit::Repeated(&items[..k], rp)), &items[k + 1..]),
        _ => (None, items),
    };
    head.into_iter().chain(rest.iter().map(Unit::Item))
}

/// The most shapes one repeater's copies make. Repeaters repeat the
/// copies of those before them, so each one's copies bounded alone would
/// still multiply; past this, a repeater draws as many copies as fit.
const MAX_REPEATED_SHAPES: usize = 1 << 14;

/// How many copies of `prefix` a repeater draws and how many shapes each
/// holds: none when it draws no copy or they hold no shape, before the
/// shapes are counted or anything is built.
fn repeat_plan(prefix: &[Shape], rp: &Repeater, t: f64) -> (usize, usize) {
    let n = copies(rp, t);
    if n == 0 {
        return (0, 0);
    }
    let per = shape_count(prefix, t);
    if per == 0 {
        return (0, 0);
    }
    (n.min(MAX_REPEATED_SHAPES / per), per)
}

/// How many copies a repeater draws: a fraction of one more is a whole
/// one, as in After Effects. Bounded, as the count sizes allocations.
fn copies(rp: &Repeater, t: f64) -> usize {
    let c = rp.copies.num(t, 0, 1.0).ceil();
    if c.is_finite() && c > 0.0 {
        c.min(1000.0) as usize
    } else {
        0
    }
}

/// Where copy `k` of a repeater's shapes goes: its transform taken
/// `k + offset` times, the position, rotation and scale each counted
/// that often about the anchor rather than compounded, so a repeater
/// that moves and turns lines its copies up rather than spiralling them.
fn copy_matrix(rp: &Repeater, t: f64, k: usize) -> Affine {
    let tr = &rp.transform;
    let offset = rp.offset.num(t, 0, 0.0);
    let steps = k as f64 + offset;
    let anchor = point(&tr.anchor, t).to_vec2();
    let position = match &tr.position {
        Position::Joined(p) => point(p, t).to_vec2(),
        Position::Split(x, y) => Vec2::new(x.num(t, 0, 0.0), y.num(t, 0, 0.0)),
    };
    let scale = tr.scale.at(t);
    let sx = scale.first().copied().unwrap_or(100.0) / 100.0;
    let sy = scale.get(1).copied().unwrap_or(sx * 100.0) / 100.0;
    // Whole steps compound the scale. The offset's fraction scales by as
    // much of one step, 1 + (s - 1)·f, or back by its reciprocal when it
    // is negative, and each copy compounds a whole step on that: so
    // lottie-web's RepeaterModifier, whose copies after a negative
    // fractional offset keep its fraction rather than crossing to the
    // other side of a step.
    let (whole, frac) = (offset.trunc() + k as f64, offset.fract());
    let pow = |s: f64| {
        let p = s.powi(whole.clamp(-2000.0, 2000.0) as i32);
        p * (1.0 + (s - 1.0) * frac.abs()).powf(frac.signum())
    };
    let (sx, sy) = (pow(sx), pow(sy));
    if !(sx.is_finite() && sy.is_finite()) {
        return Affine::scale(0.0);
    }
    let rotation = (tr.rotation.num(t, 0, 0.0) * steps).to_radians();
    Affine::translate(position * steps + anchor)
        * Affine::rotate(rotation)
        * Affine::scale_non_uniform(sx, sy)
        * Affine::translate(-anchor)
}

/// The opacity of copy `k` of `n`: from the start opacity for the first
/// to the end opacity for the last.
fn copy_opacity(rp: &Repeater, t: f64, k: usize, n: usize) -> f64 {
    let so = rp.start_opacity.num(t, 0, 100.0);
    let eo = rp.end_opacity.num(t, 0, 100.0);
    let f = if n > 1 {
        k as f64 / (n - 1) as f64
    } else {
        0.0
    };
    ((so + (eo - so) * f) / 100.0).clamp(0.0, 1.0)
}

/// Builds the shapes of `items` in order, each modifier applied to the
/// shapes before it in its group (nested groups' included) as it comes.
/// Every shape gets its slot, an empty path when it draws nothing, so
/// `paint` finds a group's shapes by counting; a merge's outline gets one
/// too.
fn collect(items: &[Shape], t: f64, m: Affine, pieces: &mut Vec<Piece>) {
    let (own, _) = group_transform(items, t);
    collect_body(items, t, m * own, pieces);
}

/// `collect` for items already in their group's coordinates `m`.
fn collect_body(items: &[Shape], t: f64, m: Affine, pieces: &mut Vec<Piece>) {
    let first = pieces.len();
    for unit in units(items) {
        let item = match unit {
            Unit::Repeated(prefix, rp) => {
                for k in 0..repeat_plan(prefix, rp, t).0 {
                    collect_body(prefix, t, m * copy_matrix(rp, t, k), pieces);
                }
                continue;
            }
            Unit::Item(item) => item,
        };
        match item {
            Shape::Modifier(Modifier::Merge(mode)) => {
                let at = pieces.len();
                let free = |p: &Piece| p.taken.is_none() && !p.painted;
                let live: Vec<&Piece> = pieces[first..].iter().filter(|p| free(p)).collect();
                let outline = modifiers::merge(*mode, m, &live);
                for (k, piece) in pieces[first..].iter_mut().enumerate() {
                    if free(piece) {
                        piece.taken = Some(at - (first + k));
                    }
                }
                pieces.push(outline);
            }
            Shape::Fill { .. } | Shape::Stroke { .. } => {
                for piece in &mut pieces[first..] {
                    piece.painted = true;
                }
            }
            Shape::Modifier(modifier) => untaken(&mut pieces[first..], |live| {
                modifiers::apply(modifier, t, m, live)
            }),
            Shape::Group(inner) => collect(inner, t, m, pieces),
            Shape::Trim {
                start,
                end,
                offset,
                sequential,
            } => untaken(&mut pieces[first..], |live| {
                trim(
                    live,
                    start.num(t, 0, 0.0) / 100.0,
                    end.num(t, 0, 100.0) / 100.0,
                    offset.num(t, 0, 0.0) / 360.0,
                    *sequential,
                    m,
                )
            }),
            s if s.is_geometry() => pieces.push(Piece {
                path: geometry(s, t).unwrap_or_default(),
                map: m,
                taken: None,
                painted: false,
            }),
            _ => {}
        }
    }
}

/// Runs `f` on the pieces no merge has taken, in their order.
fn untaken<R>(pieces: &mut [Piece], f: impl FnOnce(&mut [Piece]) -> R) -> R {
    if pieces.iter().all(|p| p.taken.is_none()) {
        return f(pieces);
    }
    let at: Vec<usize> = (0..pieces.len())
        .filter(|&k| pieces[k].taken.is_none())
        .collect();
    let mut live: Vec<Piece> = at
        .iter()
        .map(|&k| Piece {
            path: std::mem::take(&mut pieces[k].path),
            map: pieces[k].map,
            taken: None,
            painted: pieces[k].painted,
        })
        .collect();
    let out = f(&mut live);
    for (k, piece) in at.into_iter().zip(live) {
        pieces[k] = piece;
    }
    out
}

/// Paints the styles of `items`, whose shapes start at `paths[0]`. The
/// group's opacity, and `alpha` a repeater's copy gives it, fade what it
/// paints as a whole.
fn paint(
    walk: &Walk<'_>,
    items: &[Shape],
    t: f64,
    m: Affine,
    alpha: f64,
    paths: &[Drawn],
    out: &mut Vec<Op>,
) {
    let (own, opacity) = group_transform(items, t);
    let a = alpha * opacity;
    if a >= 1.0 {
        paint_body(walk, items, t, m * own, 1.0, paths, out);
    } else if a > 0.0 {
        let mut inner = Vec::new();
        paint_body(walk, items, t, m * own, 1.0, paths, &mut inner);
        mask::faded(inner, a, out);
    }
}

/// `paint` for items already in their group's coordinates `m`.
fn paint_body(
    walk: &Walk<'_>,
    items: &[Shape],
    t: f64,
    m: Affine,
    alpha: f64,
    paths: &[Drawn],
    out: &mut Vec<Op>,
) {
    if alpha <= 0.0 {
        return;
    }
    let units: Vec<Unit> = units(items).collect();
    let at = starts(&units, t);
    // Bottom first: the last item of a group is the lowest. The items
    // after a repeater are below its copies, and their styles paint every
    // copy's shapes as well as their own.
    for j in (0..units.len()).rev() {
        paint_unit(walk, &units, j, &at, t, m, alpha, paths, out);
    }
}

/// Paints the copies of `prefix`, whose shapes are `paths`, each copy's
/// `shape_count(prefix)` of them after the one before's.
#[allow(clippy::too_many_arguments)]
fn paint_repeated(
    walk: &Walk<'_>,
    prefix: &[Shape],
    rp: &Repeater,
    t: f64,
    m: Affine,
    alpha: f64,
    paths: &[Drawn],
    out: &mut Vec<Op>,
) {
    let (n, per) = repeat_plan(prefix, rp, t);
    if n == 0 {
        return;
    }
    // Above, each copy is drawn over the one before it; below, under it.
    let order: Vec<usize> = if rp.above {
        (0..n).collect()
    } else {
        (0..n).rev().collect()
    };
    let copy: Vec<(Affine, f64)> = (0..n)
        .map(|k| (m * copy_matrix(rp, t, k), alpha * copy_opacity(rp, t, k, n)))
        .collect();
    // Unit by unit, not copy by copy: every copy of an item is drawn before
    // any copy of the item above it. Skia's picture of
    // `skottie-repeater.json` draws a group of stars over a group of
    // circles so, every star whole over every circle. A repeater before
    // this one is a unit of its own, its copies painted as one.
    let units: Vec<Unit> = units(prefix).collect();
    let at = starts(&units, t);
    for j in (0..units.len()).rev() {
        for &k in &order {
            let slots = paths.get(k * per..(k + 1) * per).unwrap_or_default();
            let (cm, a) = copy[k];
            if a > 0.0 {
                paint_unit(walk, &units, j, &at, t, cm, a, slots, out);
            }
        }
    }
}

/// Where each of `units`' shapes start, and where the last ends.
fn starts(units: &[Unit], t: f64) -> Vec<usize> {
    let mut at = Vec::with_capacity(units.len() + 1);
    let mut next = 0;
    at.push(next);
    for unit in units {
        next += unit_count(unit, t);
        at.push(next);
    }
    at
}

/// Paints unit `j` of `units`, whose shapes are `paths[at[j]..at[j + 1]]`;
/// a style paints every path before it.
#[allow(clippy::too_many_arguments)]
fn paint_unit(
    walk: &Walk<'_>,
    units: &[Unit],
    j: usize,
    at: &[usize],
    t: f64,
    m: Affine,
    alpha: f64,
    paths: &[Drawn],
    out: &mut Vec<Op>,
) {
    let own = paths.get(at[j]..at[j + 1]).unwrap_or_default();
    let before = paths.get(..at[j]).unwrap_or(paths);
    let item = match units[j] {
        Unit::Repeated(prefix, rp) => {
            return paint_repeated(walk, prefix, rp, t, m, alpha, own, out);
        }
        Unit::Item(item) => item,
    };
    // A style's own blend mode mixes what it alone paints.
    let groups = |mode: &BlendMode| match mode {
        BlendMode::Normal => Vec::new(),
        mode => vec![walk.group(*mode)],
    };
    match item {
        Shape::Group(inner) => paint(walk, inner, t, m, alpha, own, out),
        Shape::Fill {
            paint,
            opacity,
            even_odd,
            blend,
        } => {
            let Some(path) = merged(before) else {
                return;
            };
            let a = alpha * opacity.num(t, 0, 100.0) / 100.0;
            let Some(brush) = brush(paint, t, m, a) else {
                return;
            };
            let rule = if *even_odd {
                FillRule::EvenOdd
            } else {
                FillRule::NonZero
            };
            out.push(Op {
                path: Arc::new(path),
                style: ShapeStyle::Fill(rule),
                brush,
                groups: groups(blend),
            });
        }
        Shape::Stroke {
            paint,
            opacity,
            style,
            blend,
        } => {
            let Some(path) = merged(before) else {
                return;
            };
            let a = alpha * opacity.num(t, 0, 100.0) / 100.0;
            let Some(brush) = brush(paint, t, m, a) else {
                return;
            };
            if is_similarity(m) {
                let Some(stroke) = stroke(style, t, mean_scale(m)) else {
                    return;
                };
                out.push(Op {
                    path: Arc::new(path),
                    style: ShapeStyle::Stroke(Arc::new(stroke)),
                    brush,
                    groups: groups(blend),
                });
                return;
            }
            // A stroke belongs to its group's space: a skew or an uneven
            // scale there thins and thickens the line by direction, which a
            // line of one width drawn in the frame cannot show. So the
            // outline is made there and filled.
            let (Some(back), Some(stroke)) = (invert(m), stroke(style, t, 1.0)) else {
                return;
            };
            let local = back * path;
            let tolerance = TOLERANCE / largest_scale(m);
            let mut outline = kurbo::stroke(
                local.iter(),
                &stroke,
                &kurbo::StrokeOpts::default(),
                tolerance,
            );
            outline.apply_affine(m);
            out.push(Op {
                path: Arc::new(outline),
                style: ShapeStyle::Fill(FillRule::NonZero),
                brush,
                groups: groups(blend),
            });
        }
        _ => {}
    }
}

/// One path of all of `paths`, or `None` when nothing would show. A path
/// a merge among them took is left to the merge's outline.
fn merged(paths: &[Drawn]) -> Option<BezPath> {
    let n = paths.len();
    let mut it = paths
        .iter()
        .enumerate()
        .filter(|(k, p)| !p.path.is_empty() && p.taken.is_none_or(|d| k + d >= n))
        .map(|(_, p)| &p.path);
    let mut first = it.next()?.clone();
    for p in it {
        first.extend(p.iter());
    }
    Some(first)
}

fn vec2(p: &Prop, t: f64) -> Vec2 {
    let v = p.at(t);
    Vec2::new(
        v.first().copied().unwrap_or(0.0),
        v.get(1).copied().unwrap_or(0.0),
    )
}

fn geometry(shape: &Shape, t: f64) -> Option<BezPath> {
    match shape {
        Shape::Rect {
            position,
            size,
            roundness,
        } => {
            let size = vec2(size, t);
            let rect = Rect::from_center_size(point(position, t), size.to_size());
            let r = roundness
                .num(t, 0, 0.0)
                .min(size.x.abs().min(size.y.abs()) / 2.0);
            Some(rectangle(rect, r))
        }
        Shape::Ellipse { position, size } => {
            let size = vec2(size, t);
            Some(ellipse(point(position, t), size / 2.0))
        }
        Shape::Path(bez) => Some(bez_path(&bez.at(t))),
        Shape::Reversed(inner) => geometry(inner, t).map(|p| p.reverse_subpaths()),
        Shape::Star {
            star,
            points,
            position,
            rotation,
            outer,
            inner,
            outer_roundness,
            inner_roundness,
        } => {
            // A count from the file sizes the path: one too large for any
            // drawing would otherwise allocate without bound.
            let n = points.num(t, 0, 5.0).round();
            let n = if n.is_finite() { n } else { 5.0 }.clamp(2.0, 1000.0) as usize;
            let centre = point(position, t);
            let (ro, ri) = (outer.num(t, 0, 0.0), inner.num(t, 0, 0.0));
            let start = (rotation.num(t, 0, 0.0) - 90.0).to_radians();
            let corners = if *star { 2 * n } else { n };
            let step = std::f64::consts::TAU / corners as f64;
            let (os, is) = (
                outer_roundness.num(t, 0, 0.0) / 100.0,
                inner_roundness.num(t, 0, 0.0) / 100.0,
            );
            // A rounded point's handles lie across its radius, as long as a
            // quarter of the circle's arc from one point to the next.
            let vertices: Vec<(Point, Vec2)> = (0..corners)
                .map(|k| {
                    let inner_point = *star && k % 2 == 1;
                    let (r, round) = if inner_point { (ri, is) } else { (ro, os) };
                    let a = start + step * k as f64;
                    let u = Vec2::new(a.cos(), a.sin());
                    let handle = Vec2::new(-u.y, u.x) * (round * std::f64::consts::TAU * r)
                        / (4.0 * n as f64);
                    (centre + u * r, handle)
                })
                .collect();
            let mut path = BezPath::new();
            for (k, &(p, h)) in vertices.iter().enumerate() {
                if k == 0 {
                    path.move_to(p);
                    continue;
                }
                let (q, g) = vertices[k - 1];
                star_side(&mut path, q, g, p, h);
            }
            // A straight last side is the close itself.
            if let (Some(&(p, h)), Some(&(q, g))) = (vertices.first(), vertices.last())
                && (g != Vec2::ZERO || h != Vec2::ZERO)
            {
                star_side(&mut path, q, g, p, h);
            }
            path.close_path();
            Some(path)
        }
        _ => None,
    }
}

/// One side of a polystar, from `q` to `p`, each with its out handle.
fn star_side(path: &mut BezPath, q: Point, g: Vec2, p: Point, h: Vec2) {
    if g == Vec2::ZERO && h == Vec2::ZERO {
        path.line_to(p);
    } else {
        path.curve_to(q + g, p - h, p);
    }
}

/// How far a cubic's control points sit along the tangent to draw a
/// quarter circle.
const KAPPA: f64 = 4.0 * (std::f64::consts::SQRT_2 - 1.0) / 3.0;

/// An ellipse from its top, clockwise, as the format draws it, so a trim
/// starts where it does in other players.
fn ellipse(c: Point, r: Vec2) -> BezPath {
    let (kx, ky) = (r.x * KAPPA, r.y * KAPPA);
    let top = c + Vec2::new(0.0, -r.y);
    let right = c + Vec2::new(r.x, 0.0);
    let bottom = c + Vec2::new(0.0, r.y);
    let left = c + Vec2::new(-r.x, 0.0);
    let mut path = BezPath::new();
    path.move_to(top);
    path.curve_to(top + (kx, 0.0), right + (0.0, -ky), right);
    path.curve_to(right + (0.0, ky), bottom + (kx, 0.0), bottom);
    path.curve_to(bottom + (-kx, 0.0), left + (0.0, ky), left);
    path.curve_to(left + (0.0, -ky), top + (-kx, 0.0), top);
    path.close_path();
    path
}

/// A rectangle from its top right corner, clockwise, as the format draws
/// it, so a trim starts where it does in other players; a rounded one from
/// just below that corner. The last side is drawn back to the start before
/// the path closes, as [`ellipse`]'s, so a reversed rectangle starts there
/// too.
fn rectangle(rect: Rect, r: f64) -> BezPath {
    let (x0, y0, x1, y1) = (rect.x0, rect.y0, rect.x1, rect.y1);
    let mut path = BezPath::new();
    if r <= 0.0 {
        path.move_to((x1, y0));
        path.line_to((x1, y1));
        path.line_to((x0, y1));
        path.line_to((x0, y0));
        path.line_to((x1, y0));
        path.close_path();
        return path;
    }
    let k = r * (1.0 - KAPPA);
    path.move_to((x1, y0 + r));
    path.line_to((x1, y1 - r));
    path.curve_to((x1, y1 - k), (x1 - k, y1), (x1 - r, y1));
    path.line_to((x0 + r, y1));
    path.curve_to((x0 + k, y1), (x0, y1 - k), (x0, y1 - r));
    path.line_to((x0, y0 + r));
    path.curve_to((x0, y0 + k), (x0 + k, y0), (x0 + r, y0));
    path.line_to((x1 - r, y0));
    path.curve_to((x1 - k, y0), (x1, y0 + k), (x1, y0 + r));
    path.close_path();
    path
}

pub(crate) fn bez_path(b: &Bez) -> BezPath {
    let mut path = BezPath::new();
    let v = &b.vertices;
    let Some(first) = v.first() else {
        return path;
    };
    let pt = |p: [f64; 2]| Point::new(p[0], p[1]);
    let tangent = |list: &[[f64; 2]], k: usize| list.get(k).copied().unwrap_or([0.0, 0.0]);
    let seg = |path: &mut BezPath, a: usize, b_: usize| {
        let (o, i) = (tangent(&b.out_tangents, a), tangent(&b.in_tangents, b_));
        let (pa, pb) = (pt(v[a]), pt(v[b_]));
        if o == [0.0, 0.0] && i == [0.0, 0.0] {
            path.line_to(pb);
        } else {
            path.curve_to(pa + Vec2::new(o[0], o[1]), pb + Vec2::new(i[0], i[1]), pb);
        }
    };
    path.move_to(pt(*first));
    for k in 1..v.len() {
        seg(&mut path, k - 1, k);
    }
    if b.closed && v.len() > 1 {
        seg(&mut path, v.len() - 1, 0);
        path.close_path();
    }
    path
}

/// A colour of the file: components 0 to 1, or 0 to 255 in some files.
pub(crate) fn color(v: &[f64]) -> [f64; 3] {
    let c = |i: usize| v.get(i).copied().unwrap_or(0.0);
    let (r, g, b) = (c(0), c(1), c(2));
    if r > 1.0 || g > 1.0 || b > 1.0 {
        [r / 255.0, g / 255.0, b / 255.0]
    } else {
        [r, g, b]
    }
}

fn brush(paint: &Paint, t: f64, m: Affine, alpha: f64) -> Option<Brush> {
    if alpha <= 0.0 {
        return None;
    }
    match paint {
        Paint::Color(c) => {
            let v = c.at(t);
            let [r, g, b] = color(&v);
            let a = v.get(3).copied().unwrap_or(1.0).min(1.0) * alpha;
            Some(Brush::Solid(Rgba::from_straight(
                r as f32, g as f32, b as f32, a as f32,
            )))
        }
        Paint::Gradient(g) => Some(Brush::Gradient(Arc::new(gradient(g, t, m, alpha)))),
    }
}

fn gradient(g: &Gradient, t: f64, m: Affine, alpha: f64) -> BrushGradient {
    let values = g.colors.at(t);
    let count = g.count.min(values.len() / 4);
    let (colours, opacities) = values.split_at((count * 4).min(values.len()));
    let colour_stops = colours.as_chunks::<4>().0;
    let opacity_stops = opacities.as_chunks::<2>().0;
    // A stop wherever either list has one: an opacity stop between two
    // colour stops would otherwise be lost. Opacities alone give no
    // colours to draw.
    let opacity_offsets = if colour_stops.is_empty() {
        &[][..]
    } else {
        opacity_stops
    };
    let mut offsets: Vec<f64> = colour_stops
        .iter()
        .map(|c| c[0])
        .chain(opacity_offsets.iter().map(|o| o[0]))
        .filter(|o| o.is_finite())
        .collect();
    offsets.sort_by(f64::total_cmp);
    offsets.dedup();
    // Where stops of either list share an offset the gradient changes
    // there at once: both sides are kept, the one before and the one after.
    let mut straight: Vec<(f64, [f64; 3], f64)> = Vec::with_capacity(offsets.len());
    for offset in offsets {
        let (colour_before, colour_after) = sides(colour_stops, offset, [1.0; 3]);
        let ([opacity_before], [opacity_after]) = sides(opacity_stops, offset, [1.0]);
        let offset = offset.clamp(0.0, 1.0);
        straight.push((offset, colour_before, opacity_before));
        if colour_after != colour_before || opacity_after != opacity_before {
            straight.push((offset, colour_after, opacity_after));
        }
    }
    let stop = |(offset, [r, g, b], a): (f64, [f64; 3], f64)| GradientStop {
        offset: offset as f32,
        color: Rgba::from_straight(r as f32, g as f32, b as f32, (a * alpha) as f32),
    };
    let mut stops = Vec::with_capacity(straight.len());
    for (k, &here) in straight.iter().enumerate() {
        stops.push(stop(here));
        // The format mixes colour and opacity apart, as straight colour;
        // the display list mixes premultiplied colour. The two agree while
        // only one of them changes; where both do, stops in between keep
        // the straight mix, or a colour fading out would darken on its way.
        if let Some(&next) = straight.get(k + 1)
            && here.1 != next.1
            && here.2 != next.2
            && next.0 > here.0
        {
            for i in 1..STRAIGHT_STEPS {
                let u = i as f64 / STRAIGHT_STEPS as f64;
                let mix = |a: f64, b: f64| a + (b - a) * u;
                stops.push(stop((
                    mix(here.0, next.0),
                    std::array::from_fn(|c| mix(here.1[c], next.1[c])),
                    mix(here.2, next.2),
                )));
            }
        }
    }
    let start = point(&g.start, t);
    let end = point(&g.end, t);
    let geometry = if g.radial {
        let radius = (end - start).hypot();
        let towards = (g.highlight.num(t, 0, 0.0) / 100.0).clamp(-0.99, 0.99) * radius;
        let angle = g.angle.num(t, 0, 0.0).to_radians() + (end - start).atan2();
        let focal = start + Vec2::new(angle.cos(), angle.sin()) * towards;
        GradientGeometry::Radial {
            focal: m * focal,
            focal_radius: 0.0,
            center: m * start,
            radius: radius * mean_scale(m),
        }
    } else {
        GradientGeometry::Linear {
            start: m * start,
            end: m * end,
        }
    };
    BrushGradient::new(geometry, stops, Spread::Pad)
}

/// Steps between two stops whose colour and opacity both change.
const STRAIGHT_STEPS: usize = 8;

/// The values of `stops` just before and just after `offset`: those of
/// the first and the last stop at it when any sit there, a hard edge
/// when they differ; otherwise the one value `piecewise` gives.
fn sides<const M: usize, const N: usize>(
    stops: &[[f64; M]],
    offset: f64,
    none: [f64; N],
) -> ([f64; N], [f64; N]) {
    let values = |s: &[f64; M]| -> [f64; N] { std::array::from_fn(|k| s[k + 1]) };
    let first = stops.partition_point(|s| s[0] < offset);
    let past = stops.partition_point(|s| s[0] <= offset);
    if past > first {
        (values(&stops[first]), values(&stops[past - 1]))
    } else {
        let v = piecewise(stops, offset, none);
        (v, v)
    }
}

/// The values of `stops` (an offset, then `N` values each) at `offset`:
/// the nearest end's outside them, linear between them, `none` when
/// there are no stops.
fn piecewise<const M: usize, const N: usize>(
    stops: &[[f64; M]],
    offset: f64,
    none: [f64; N],
) -> [f64; N] {
    let values = |s: &[f64; M]| std::array::from_fn(|k| s[k + 1]);
    let i = stops.partition_point(|s| s[0] <= offset);
    match (i.checked_sub(1).map(|j| &stops[j]), stops.get(i)) {
        (None, None) => none,
        (Some(a), None) => values(a),
        (None, Some(b)) => values(b),
        (Some(a), Some(b)) => {
            let u = if b[0] > a[0] {
                (offset - a[0]) / (b[0] - a[0])
            } else {
                0.0
            };
            std::array::from_fn(|k| a[k + 1] + (b[k + 1] - a[k + 1]) * u)
        }
    }
}

/// How much `m` scales lengths, on average over directions.
pub(crate) fn mean_scale(m: Affine) -> f64 {
    m.determinant().abs().sqrt()
}

/// How much `m` scales lengths in the direction it stretches most.
fn largest_scale(m: Affine) -> f64 {
    let [a, b, c, d, _, _] = m.as_coeffs();
    let sum = a * a + b * b + c * c + d * d;
    let det = a * d - b * c;
    ((sum + (sum * sum - 4.0 * det * det).max(0.0).sqrt()) / 2.0).sqrt()
}

/// Whether `m` keeps shapes' angles: a turn, a mirror and one scale for
/// every direction, so a line's width scales by one number.
fn is_similarity(m: Affine) -> bool {
    let [a, b, c, d, _, _] = m.as_coeffs();
    let close = |x: f64, y: f64| (x - y).abs() <= 1e-9 * (a.abs() + b.abs() + c.abs() + d.abs());
    (close(a, d) && close(b, -c)) || (close(a, -d) && close(b, c))
}

/// The stroke of `style` at `t`, its width and dashes scaled by `scale`.
fn stroke(style: &StrokeStyle, t: f64, scale: f64) -> Option<kurbo::Stroke> {
    let width = style.width.num(t, 0, 0.0) * scale;
    if width <= 0.0 {
        return None;
    }
    let cap = match style.cap {
        1 => Cap::Butt,
        3 => Cap::Square,
        _ => Cap::Round,
    };
    let join = match style.join {
        1 => Join::Miter,
        3 => Join::Bevel,
        _ => Join::Round,
    };
    let mut stroke = kurbo::Stroke::new(width)
        .with_caps(cap)
        .with_join(join)
        .with_miter_limit(style.miter);
    let mut offset = 0.0;
    let mut pattern = Vec::new();
    for (kind, v) in &style.dashes {
        let len = v.num(t, 0, 0.0) * scale;
        match kind {
            DashKind::Offset => offset = len,
            DashKind::Dash | DashKind::Gap => pattern.push(len.max(0.0)),
        }
    }
    if pattern.len() % 2 == 1 {
        pattern.extend_from_within(..);
    }
    if pattern.iter().sum::<f64>() > 0.0 {
        stroke = stroke.with_dashes(offset, pattern);
    }
    Some(stroke)
}

/// Accuracy of the lengths a trim measures, in pixels of the frame.
const ARCLEN_ACCURACY: f64 = 1e-2;

/// [`ARCLEN_ACCURACY`] in the coordinates drawn through `map`.
fn accuracy(map: Affine) -> f64 {
    let scale = mean_scale(map);
    if scale > 0.0 {
        (ARCLEN_ACCURACY / scale).clamp(1e-4, 1e3)
    } else {
        ARCLEN_ACCURACY
    }
}

fn length(path: &BezPath, accuracy: f64) -> f64 {
    path.segments().map(|s| s.arclen(accuracy)).sum()
}

/// Cuts `pieces` down to the stretch from `start` to `end` (fractions of
/// their length) moved on by `offset`: each on its own, or all as one
/// long path in their order when `sequential`. A piece cut away entirely
/// is left empty, not removed, so its slot stays where `paint` counts it.
///
/// `map` draws the trim's own group. Lengths are measured in its
/// coordinates: a shape in a nested group is seen through that group's
/// transform, as the trim's other shapes see it, so lengths under groups
/// of different scales add up. Transforms above the trim's group (the
/// layer's, a parent's) scale every piece alike and move no cut. ThorVG
/// measures so too: a sequential trim to 50 % of a 20-long line and the
/// same line under a group scaled 4 times draws the first whole and 30
/// of the second's 80.
fn trim(pieces: &mut [Piece], start: f64, end: f64, offset: f64, sequential: bool, map: Affine) {
    // The ends are cut to the path before the offset moves them, so a
    // start below 0 or an end past 1 never wraps round on its own.
    let (start, end) = (start.clamp(0.0, 1.0), end.clamp(0.0, 1.0));
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };
    if end - start >= 1.0 {
        return;
    }
    if end - start <= 0.0 {
        for piece in pieces {
            piece.path = BezPath::new();
        }
        return;
    }
    let shift = (start + offset).floor();
    let (s, e) = (start + offset - shift, end + offset - shift);
    // Past the end the stretch goes on from the start.
    let both = [(s, e.min(1.0)), (0.0, e - 1.0)];
    let ranges = if e <= 1.0 { &both[..1] } else { &both[..] };
    let acc = accuracy(map);
    // Each piece in the trim's coordinates, with the way back to its own;
    // a piece its group flattens to nothing has neither length nor way back.
    let seen: Vec<Option<(BezPath, Affine)>> = pieces
        .iter()
        .map(|p| {
            let to_trim = invert(map)? * p.map;
            let back = invert(to_trim)?;
            Some((to_trim * &p.path, back))
        })
        .collect();
    let lengths: Vec<f64> = seen
        .iter()
        .map(|s| s.as_ref().map_or(0.0, |(path, _)| length(path, acc)))
        .collect();
    let total: f64 = lengths.iter().sum();
    let mut at = 0.0;
    for ((piece, seen), len) in pieces.iter_mut().zip(seen).zip(lengths) {
        let mut cut = BezPath::new();
        if let Some((path, back)) = seen {
            for (a, b) in ranges {
                let (from, to) = if sequential {
                    ((a * total - at).max(0.0), (b * total - at).min(len))
                } else {
                    (a * len, b * len)
                };
                if to > from {
                    cut.extend(sub_path(&path, from, to, acc));
                }
            }
            cut.apply_affine(back);
        }
        at += len;
        piece.path = cut;
    }
}

/// `m`'s inverse, if it has one.
pub(crate) fn invert(m: Affine) -> Option<Affine> {
    (m.determinant().abs() > f64::EPSILON).then(|| m.inverse())
}

/// The part of `path` from length `from` to length `to`.
fn sub_path(path: &BezPath, from: f64, to: f64, accuracy: f64) -> BezPath {
    let mut out = BezPath::new();
    let mut at = 0.0;
    let mut last: Option<Point> = None;
    for seg in path.segments() {
        let len = seg.arclen(accuracy);
        let (a, b) = (from.max(at), to.min(at + len));
        if b > a && len > 0.0 {
            let t0 = seg.inv_arclen(a - at, accuracy);
            let t1 = seg.inv_arclen(b - at, accuracy);
            let piece = seg.subsegment(t0..t1);
            let p0 = piece.start();
            if last.is_none_or(|l| (l - p0).hypot() > 1e-6) {
                out.move_to(p0);
            }
            match piece {
                PathSeg::Line(l) => out.line_to(l.p1),
                PathSeg::Quad(q) => out.quad_to(q.p1, q.p2),
                PathSeg::Cubic(c) => out.curve_to(c.p1, c.p2, c.p3),
            }
            last = Some(piece.end());
        }
        at += len;
        if at >= to {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos::item::kurbo::PathEl;

    fn elements(path: &BezPath) -> Vec<PathEl> {
        path.elements().to_vec()
    }
    use crate::model::parse;

    fn one_layer(shapes: &str) -> Composition {
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{shapes}]}}]}}"#
        );
        parse(json.as_bytes()).unwrap()
    }

    #[test]
    fn a_repeater_draws_its_copies_one_step_apart_in_order() {
        let rect = r#"{"ty":"rc","p":{"a":0,"k":[15,50]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
               {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}"#;
        let rp = |m: u8, eo: u8| {
            format!(
                r#"{rect},{{"ty":"rp","c":{{"a":0,"k":3}},"o":{{"a":0,"k":0}},"m":{m},
                   "tr":{{"p":{{"a":0,"k":[30,0]}},"so":{{"a":0,"k":100}},"eo":{{"a":0,"k":{eo}}}}}}}"#
            )
        };
        let centres = |m: u8| {
            render(&one_layer(&rp(m, 100)), 0.0, Affine::IDENTITY)
                .iter()
                .map(|op| op.path.bounding_box().center().x)
                .collect::<Vec<_>>()
        };
        // Above: each copy over the one before, so the first is lowest.
        assert_eq!(centres(1), [15.0, 45.0, 75.0]);
        assert_eq!(centres(2), [75.0, 45.0, 15.0]);
        // The copies fade from the start opacity to the end one, where the
        // last is gone.
        let ops = render(&one_layer(&rp(1, 0)), 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 2);
        assert!(matches!(ops[1].brush, Brush::Solid(c) if c.a == 0.5));
    }

    #[test]
    fn a_repeater_draws_every_copy_of_an_item_before_the_item_above_it() {
        // A small red square over a big blue one, repeated twice.
        let c = one_layer(
            r#"{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[10,10]},"s":{"a":0,"k":[4,4]}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}]},
               {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[10,10]},"s":{"a":0,"k":[16,16]}},{"ty":"fl","c":{"a":0,"k":[0,0,1,1]}}]},
               {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0},"m":1,
                "tr":{"p":{"a":0,"k":[10,0]},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let drawn: Vec<(f64, f64)> = ops
            .iter()
            .map(|op| {
                let b = op.path.bounding_box();
                (b.center().x, b.width())
            })
            .collect();
        // Both blue squares, then both red ones: the second copy's blue
        // square does not cover the first copy's red one.
        assert_eq!(
            drawn,
            [(10.0, 16.0), (20.0, 16.0), (10.0, 4.0), (20.0, 4.0)]
        );
    }

    fn near(a: Rect, b: Rect) -> bool {
        [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1]
            .iter()
            .all(|d| d.abs() < 1e-9)
    }

    fn boxes(shapes: &str) -> Vec<Rect> {
        render(&one_layer(shapes), 0.0, Affine::IDENTITY)
            .iter()
            .map(|op| op.path.bounding_box())
            .collect()
    }

    fn assert_boxes(got: &[Rect], want: &[Rect]) {
        assert!(
            got.len() == want.len() && got.iter().zip(want).all(|(g, w)| near(*g, *w)),
            "got {got:?}, want {want:?}"
        );
    }

    #[test]
    fn a_repeater_draws_the_copies_of_a_repeater_before_it() {
        let square =
            r#"{"ty":"rc","p":{"a":0,"k":[10,10]},"s":{"a":0,"k":[4,4]},"r":{"a":0,"k":0}}"#;
        let fill = r#"{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}"#;
        let rp = |x: u8, y: u8| {
            format!(
                r#"{{"ty":"rp","c":{{"a":0,"k":2}},"o":{{"a":0,"k":0}},"m":1,
                   "tr":{{"p":{{"a":0,"k":[{x},{y}]}},"so":{{"a":0,"k":100}},"eo":{{"a":0,"k":100}}}}}}"#
            )
        };
        let (inner, outer) = (rp(10, 0), rp(0, 20));
        // A fill between the repeaters fills both of the inner one's
        // copies, once for each of the outer one's.
        assert_boxes(
            &boxes(&format!("{square},{inner},{fill},{outer}")),
            &[
                Rect::new(8.0, 8.0, 22.0, 12.0),
                Rect::new(8.0, 28.0, 22.0, 32.0),
            ],
        );
        // A fill before both is repeated by each: four squares, the inner
        // copies of the first outer copy first.
        assert_boxes(
            &boxes(&format!("{square},{fill},{inner},{outer}")),
            &[
                Rect::new(8.0, 8.0, 12.0, 12.0),
                Rect::new(18.0, 8.0, 22.0, 12.0),
                Rect::new(8.0, 28.0, 12.0, 32.0),
                Rect::new(18.0, 28.0, 22.0, 32.0),
            ],
        );
    }

    #[test]
    fn stacked_repeaters_draw_no_more_copies_than_fit_a_frame() {
        let rp = |copies: u32| {
            format!(
                r#"{{"ty":"rp","c":{{"a":0,"k":{copies}}},"o":{{"a":0,"k":0}},"m":1,
                   "tr":{{"p":{{"a":0,"k":[0,0]}},"so":{{"a":0,"k":100}},"eo":{{"a":0,"k":100}}}}}}"#
            )
        };
        let square =
            r#"{"ty":"rc","p":{"a":0,"k":[10,10]},"s":{"a":0,"k":[4,4]},"r":{"a":0,"k":0}}"#;
        let fill = r#"{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}"#;
        let thousands = |k: usize| vec![rp(1000); k].join(",");
        // A billion copies asked for: as many as fit are drawn.
        let ops = boxes(&format!("{square},{fill},{}", thousands(3)));
        assert!(
            !ops.is_empty() && ops.len() <= MAX_REPEATED_SHAPES,
            "{}",
            ops.len()
        );
        // A repeater of no copies draws nothing, and the repeaters before
        // it are never counted out.
        assert!(boxes(&format!("{square},{fill},{},{}", thousands(7), rp(0))).is_empty());
    }

    /// A square 8 wide centred at 10, 10, filled and repeated by a
    /// repeater with `copies`, `offset` and the transform fields `tr`.
    fn repeated(copies: f64, offset: f64, tr: &str) -> Vec<Rect> {
        boxes(&format!(
            r#"{{"ty":"rc","p":{{"a":0,"k":[10,10]}},"s":{{"a":0,"k":[8,8]}},"r":{{"a":0,"k":0}}}},
               {{"ty":"fl","c":{{"a":0,"k":[1,1,1,1]}},"o":{{"a":0,"k":100}}}},
               {{"ty":"rp","c":{{"a":0,"k":{copies}}},"o":{{"a":0,"k":{offset}}},"m":1,
                 "tr":{{{tr},"so":{{"a":0,"k":100}},"eo":{{"a":0,"k":100}}}}}}"#
        ))
    }

    /// A square of `width` centred at `x`, 10.
    fn square_at(x: f64, width: f64) -> Rect {
        Rect::from_center_size((x, 10.0), (width, width))
    }

    #[test]
    fn a_fraction_of_a_copy_draws_a_whole_one() {
        assert_boxes(
            &repeated(2.3, 0.0, r#""p":{"a":0,"k":[20,0]}"#),
            &[
                square_at(10.0, 8.0),
                square_at(30.0, 8.0),
                square_at(50.0, 8.0),
            ],
        );
    }

    // lottie-web's RepeaterModifier: the position and rotation move on by
    // the offset and one step a copy; the scale is the step's taken the
    // offset's whole number of times and once a copy, and by the offset's
    // fraction f as 1 + (s - 1)·f, or its reciprocal for a negative f.
    #[test]
    fn a_fractional_offset_moves_the_copies_on_by_part_of_a_step() {
        // Each step halves the square about its centre and moves it 20
        // right; half a step scales it by 0.75 and moves it 10.
        assert_boxes(
            &repeated(
                3.0,
                0.5,
                r#""a":{"a":0,"k":[10,10]},"p":{"a":0,"k":[20,0]},"s":{"a":0,"k":[50,50]}"#,
            ),
            &[
                square_at(20.0, 8.0 * 0.75),
                square_at(40.0, 8.0 * 0.375),
                square_at(60.0, 8.0 * 0.1875),
            ],
        );
    }

    #[test]
    fn a_negative_offset_moves_the_copies_back() {
        // Each step doubles the square: an offset of -1.5 halves it, then
        // takes the half step back, 1 / 1.5; each copy doubles that.
        let first = 0.5 / 1.5;
        assert_boxes(
            &repeated(
                3.0,
                -1.5,
                r#""a":{"a":0,"k":[10,10]},"p":{"a":0,"k":[20,0]},"s":{"a":0,"k":[200,200]}"#,
            ),
            &[
                square_at(-20.0, 8.0 * first),
                square_at(0.0, 8.0 * first * 2.0),
                square_at(20.0, 8.0 * first * 4.0),
            ],
        );
    }

    #[test]
    fn a_repeater_turns_and_scales_each_copy_about_its_anchor() {
        // A quarter turn clockwise and half the size about the origin, a
        // step: the square at 10, 10 goes to -5, 5, then to -2.5, -2.5.
        let got = repeated(3.0, 0.0, r#""r":{"a":0,"k":90},"s":{"a":0,"k":[50,50]}"#);
        let want = [
            square_at(10.0, 8.0),
            Rect::from_center_size((-5.0, 5.0), (4.0, 4.0)),
            Rect::from_center_size((-2.5, -2.5), (2.0, 2.0)),
        ];
        let close = |a: Rect, b: Rect| {
            [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1]
                .iter()
                .all(|d| d.abs() < 1e-6)
        };
        assert!(
            got.len() == 3 && got.iter().zip(want).all(|(g, w)| close(*g, w)),
            "got {got:?}, want {want:?}"
        );
    }

    #[test]
    fn a_fill_paints_the_paths_before_it() {
        let c = one_layer(
            r#"{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].path.bounding_box(),
            Rect::new(40.0, 40.0, 60.0, 60.0)
        );
        assert!(matches!(ops[0].style, ShapeStyle::Fill(FillRule::NonZero)));
    }

    #[test]
    fn the_first_item_of_a_group_is_drawn_last() {
        let c = one_layer(
            r#"{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[10,10]},"s":{"a":0,"k":[4,4]}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}]},
               {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[20,20]},"s":{"a":0,"k":[4,4]}},{"ty":"fl","c":{"a":0,"k":[0,0,1,1]}}]}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[1].path.bounding_box().center(), Point::new(10.0, 10.0));
    }

    #[test]
    fn a_style_after_a_group_paints_its_paths_too() {
        let c = one_layer(
            r#"{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[10,10]},"s":{"a":0,"k":[4,4]}},
                 {"ty":"tr","p":{"a":0,"k":[5,0]}}]},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].path.bounding_box().center(), Point::new(15.0, 10.0));
    }

    #[test]
    fn a_merge_takes_only_the_shapes_no_style_has_painted() {
        let squares = r#"
                 {"ty":"rc","p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
                 {"ty":"rc","p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}}"#;
        let near = |a: Rect, b: Rect| {
            [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1]
                .iter()
                .all(|d| d.abs() < 1e-6)
        };
        let boxes = |shapes: String| -> Vec<Rect> {
            render(&one_layer(&shapes), 0.0, Affine::IDENTITY)
                .iter()
                .map(|op| op.path.bounding_box())
                .collect()
        };
        // A group no style paints: the merge after it takes its squares,
        // and the fill after the merge fills where they overlap.
        let free = boxes(format!(
            r#"{{"ty":"gr","it":[{squares}]}},
               {{"ty":"mm","mm":4}},
               {{"ty":"fl","c":{{"a":0,"k":[1,1,1,1]}}}}"#
        ));
        assert_eq!(free.len(), 1, "{free:?}");
        assert!(near(free[0], Rect::new(40.0, 40.0, 60.0, 60.0)), "{free:?}");
        // The group's stroke has painted them: they pass the merge whole,
        // to the fill after it too.
        let painted = boxes(format!(
            r#"{{"ty":"gr","it":[{squares},
                 {{"ty":"st","c":{{"a":0,"k":[1,0,0,1]}},"o":{{"a":0,"k":100}},"w":{{"a":0,"k":4}}}}]}},
               {{"ty":"mm","mm":4}},
               {{"ty":"fl","c":{{"a":0,"k":[1,1,1,1]}}}}"#
        ));
        assert_eq!(painted.len(), 2, "{painted:?}");
        for b in &painted {
            assert!(near(*b, Rect::new(20.0, 20.0, 80.0, 80.0)), "{painted:?}");
        }
    }

    fn piece(path: BezPath) -> Piece {
        Piece {
            path,
            map: Affine::IDENTITY,
            taken: None,
            painted: false,
        }
    }

    #[test]
    fn trimming_keeps_the_stretch_asked_for() {
        let mut paths = vec![piece({
            let mut p = BezPath::new();
            p.move_to((10.0, 50.0));
            p.line_to((90.0, 50.0));
            p
        })];
        trim(&mut paths, 0.0, 0.5, 0.0, false, Affine::IDENTITY);
        let b = paths[0].path.bounding_box();
        assert!(
            (b.x0 - 10.0).abs() < 1e-6 && (b.x1 - 50.0).abs() < 1e-3,
            "{b:?}"
        );
        let mut wrapped = line(100.0);
        trim(&mut wrapped, 0.0, 0.2, 0.9, false, Affine::IDENTITY);
        assert_eq!(
            elements(&wrapped[0].path)
                .iter()
                .filter(|e| matches!(e, PathEl::MoveTo(_)))
                .count(),
            2
        );
    }

    fn line(len: f64) -> Vec<Piece> {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((len, 0.0));
        vec![piece(p)]
    }

    #[test]
    fn a_trim_outside_the_path_is_cut_to_its_ends() {
        // A start below 0 is the path's start, not a stretch wrapped
        // round from its end.
        let mut paths = line(100.0);
        trim(&mut paths, -0.2, 0.5, 0.0, false, Affine::IDENTITY);
        let moves = elements(&paths[0].path)
            .iter()
            .filter(|e| matches!(e, PathEl::MoveTo(_)))
            .count();
        assert_eq!(moves, 1);
        let b = paths[0].path.bounding_box();
        assert!(b.x0.abs() < 1e-6 && (b.x1 - 50.0).abs() < 1e-3, "{b:?}");
        let mut over = line(100.0);
        trim(&mut over, 0.5, 1.5, 0.0, false, Affine::IDENTITY);
        let b = over[0].path.bounding_box();
        assert!(
            (b.x0 - 50.0).abs() < 1e-3 && (b.x1 - 100.0).abs() < 1e-3,
            "{b:?}"
        );
    }

    #[test]
    fn a_sequential_trim_runs_the_shapes_as_one_path() {
        let mut paths = line(100.0);
        paths.extend(line(100.0));
        trim(&mut paths, 0.25, 0.75, 0.0, true, Affine::IDENTITY);
        let first = paths[0].path.bounding_box();
        let second = paths[1].path.bounding_box();
        assert!(
            (first.x0 - 50.0).abs() < 1e-3 && (first.x1 - 100.0).abs() < 1e-3,
            "{first:?}"
        );
        assert!(
            second.x0.abs() < 1e-3 && (second.x1 - 50.0).abs() < 1e-3,
            "{second:?}"
        );
        // A shape the stretch misses keeps its slot, empty.
        let mut three = line(100.0);
        three.extend(line(100.0));
        three.extend(line(100.0));
        trim(&mut three, 0.0, 0.3, 0.0, true, Affine::IDENTITY);
        assert_eq!(three.len(), 3);
        assert!(three[1].path.is_empty() && three[2].path.is_empty());
    }

    #[test]
    fn a_trim_measures_a_shape_as_its_own_group_sees_it() {
        // Half of a line a group stretches is still half of it.
        let mut paths = line(10.0);
        paths[0].map = Affine::scale_non_uniform(10.0, 1.0);
        trim(&mut paths, 0.0, 0.5, 0.0, false, Affine::IDENTITY);
        let b = paths[0].path.bounding_box();
        assert!((b.x1 - 5.0).abs() < 1e-3, "{b:?}");
        // A group that stretches one leg of a corner more than the other
        // moves where half of it falls: from the corner, the half of the
        // path's own 20, to 25 along the 50 the group makes of it. ThorVG
        // draws the same cut, and its x 65 is 16.25 in the path's own
        // coordinates.
        let mut corner = BezPath::new();
        corner.move_to((10.0, 10.0));
        corner.line_to((20.0, 10.0));
        corner.line_to((20.0, 20.0));
        let mut stretched = vec![Piece {
            path: corner,
            map: Affine::scale_non_uniform(4.0, 1.0),
            taken: None,
            painted: false,
        }];
        trim(&mut stretched, 0.0, 0.5, 0.0, false, Affine::IDENTITY);
        let b = stretched[0].path.bounding_box();
        assert!(
            (b.x1 - 16.25).abs() < 1e-3 && (b.y1 - 10.0).abs() < 1e-6,
            "{b:?}"
        );
        // The layer that draws the trim's group moves no cut.
        let mut layer = line(100.0);
        layer[0].map = Affine::scale(3.0);
        trim(&mut layer, 0.0, 0.3, 0.0, false, Affine::scale(3.0));
        let b = layer[0].path.bounding_box();
        assert!((b.x1 - 30.0).abs() < 1e-3, "{b:?}");
    }

    #[test]
    fn a_sequential_trim_adds_lengths_as_its_group_sees_them() {
        // A 20-long line and one a group scales 4 times are 20 and 80 long
        // to the trim: half of the 100 is the first whole and 30 of the
        // second, which is 7.5 of its own 20. ThorVG draws it so.
        let mut paths = line(20.0);
        paths.extend(line(20.0));
        paths[1].map = Affine::scale(4.0);
        trim(&mut paths, 0.0, 0.5, 0.0, true, Affine::IDENTITY);
        let first = paths[0].path.bounding_box();
        let second = paths[1].path.bounding_box();
        assert!((first.x1 - 20.0).abs() < 1e-3, "{first:?}");
        assert!(
            second.x0.abs() < 1e-3 && (second.x1 - 7.5).abs() < 1e-3,
            "{second:?}"
        );
        // A group that flattens its shape to nothing adds nothing.
        let mut flat = line(20.0);
        flat.extend(line(20.0));
        flat[1].map = Affine::scale_non_uniform(0.0, 1.0);
        trim(&mut flat, 0.0, 0.5, 0.0, true, Affine::IDENTITY);
        let first = flat[0].path.bounding_box();
        assert!((first.x1 - 10.0).abs() < 1e-3, "{first:?}");
        assert!(flat[1].path.is_empty());
    }

    #[test]
    fn a_trim_after_a_group_cuts_what_its_own_stroke_draws() {
        let c = one_layer(
            r#"{"ty":"gr","it":[
                 {"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,50],[90,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
                 {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4}},
                 {"ty":"tr"}]},
               {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":50},"o":{"a":0,"k":0},"m":1}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        let b = ops[0].path.bounding_box();
        assert!(
            (b.x0 - 10.0).abs() < 1e-3 && (b.x1 - 50.0).abs() < 1e-3,
            "{b:?}"
        );
    }

    #[test]
    fn a_trim_after_a_stroke_still_cuts_it() {
        let c = one_layer(
            r#"{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,50],[90,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
               {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4}},
               {"ty":"tm","s":{"a":0,"k":50},"e":{"a":0,"k":100},"o":{"a":0,"k":0},"m":1}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        let b = ops[0].path.bounding_box();
        assert!(
            (b.x0 - 50.0).abs() < 1e-3 && (b.x1 - 90.0).abs() < 1e-3,
            "{b:?}"
        );
    }

    #[test]
    fn a_star_has_at_most_a_thousand_points() {
        let c = one_layer(
            r#"{"ty":"sr","sy":1,"pt":{"a":0,"k":5000},"p":{"a":0,"k":[50,50]},"r":{"a":0,"k":0},
                "or":{"a":0,"k":40},"ir":{"a":0,"k":20}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        // A move, a line to every other corner, and a close.
        assert_eq!(ops[0].path.elements().len(), 2 * 1000 + 1);
    }

    #[test]
    fn an_ellipse_starts_at_its_top_and_goes_clockwise() {
        let c = one_layer(
            r#"{"ty":"el","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,20]}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let els = elements(&ops[0].path);
        assert_eq!(els[0], PathEl::MoveTo(Point::new(50.0, 40.0)));
        let PathEl::CurveTo(_, _, end) = els[1] else {
            panic!("{els:?}")
        };
        assert_eq!(end, Point::new(70.0, 50.0));
    }

    #[test]
    fn a_reversed_ellipse_starts_at_its_top_and_goes_anticlockwise() {
        let c = one_layer(
            r#"{"ty":"el","d":3,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,20]}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let els = elements(&ops[0].path);
        assert_eq!(els[0], PathEl::MoveTo(Point::new(50.0, 40.0)));
        let PathEl::CurveTo(_, _, end) = els[1] else {
            panic!("{els:?}")
        };
        assert_eq!(end, Point::new(30.0, 50.0));
    }

    #[test]
    fn only_direction_three_reverses() {
        for d in [1, 2] {
            let c = one_layer(&format!(
                r#"{{"ty":"el","d":{d},"p":{{"a":0,"k":[50,50]}},"s":{{"a":0,"k":[40,20]}}}},
                   {{"ty":"fl","c":{{"a":0,"k":[1,0,0,1]}}}}"#
            ));
            let ops = render(&c, 0.0, Affine::IDENTITY);
            let PathEl::CurveTo(_, _, end) = elements(&ops[0].path)[1] else {
                panic!("d {d}")
            };
            assert_eq!(end, Point::new(70.0, 50.0), "d {d}");
        }
    }

    #[test]
    fn a_trim_follows_a_reversed_shape() {
        // The first quarter of an ellipse drawn the other way round is
        // its top left, from the top to the left.
        let c = one_layer(
            r#"{"ty":"el","d":3,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]}},
               {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":25},"o":{"a":0,"k":0},"m":1},
               {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":2}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let b = ops[0].path.bounding_box();
        assert!(
            (b.x0 - 30.0).abs() < 0.1 && (b.y0 - 30.0).abs() < 0.1,
            "{b:?}"
        );
        assert!(
            (b.x1 - 50.0).abs() < 0.1 && (b.y1 - 50.0).abs() < 0.1,
            "{b:?}"
        );
    }

    #[test]
    fn a_skew_along_its_axis_stretches_a_square_from_corner_to_corner() {
        // A 40 square skewed 45° along a 45° axis: its top-left corner
        // goes to the top and its bottom-right corner to the bottom.
        let c = one_layer(
            r#"{"ty":"gr","it":[
                 {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
                 {"ty":"fl","c":{"a":0,"k":[1,1,1,1]}},
                 {"ty":"tr","p":{"a":0,"k":[50,50]},"sk":{"a":0,"k":45},"sa":{"a":0,"k":45}}]}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let b = ops[0].path.bounding_box();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(b.y0, 10.0) && near(b.y1, 90.0), "{b:?}");
        assert!(near(b.x0, 30.0) && near(b.x1, 70.0), "{b:?}");
    }

    #[test]
    fn a_skew_with_no_axis_slides_the_top_right() {
        let c = one_layer(
            r#"{"ty":"gr","it":[
                 {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
                 {"ty":"fl","c":{"a":0,"k":[1,1,1,1]}},
                 {"ty":"tr","p":{"a":0,"k":[50,50]},"sk":{"a":0,"k":45},"sa":{"a":0,"k":0}}]}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let top: Vec<Point> = elements(&ops[0].path)
            .iter()
            .filter_map(|e| e.end_point())
            .filter(|p| (p.y - 30.0).abs() < 1e-6)
            .collect();
        assert!(top.iter().all(|p| p.x >= 50.0 - 1e-6), "{top:?}");
    }

    #[test]
    fn an_opacity_stop_between_colour_stops_is_kept() {
        let c = one_layer(
            r#"{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]}},
               {"ty":"gf","t":1,"s":{"a":0,"k":[0,0]},"e":{"a":0,"k":[100,0]},
                "g":{"p":2,"k":{"a":0,"k":[0,1,0,0, 1,0,0,1, 0,1, 0.5,0, 1,1]}}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let Brush::Gradient(g) = &ops[0].brush else {
            panic!("{:?}", ops[0].brush)
        };
        // The file's stops, with the straight mixes between them.
        let kept: Vec<_> = g
            .stops
            .iter()
            .filter(|s| [0.0, 0.5, 1.0].contains(&s.offset))
            .collect();
        assert_eq!(kept.len(), 3, "{:?}", g.stops);
        let mid = kept[1].color;
        assert_eq!(mid.a, 0.0);
        let ends = (kept[0].color, kept[2].color);
        assert!(
            ends.0.r == 1.0 && ends.0.a == 1.0 && ends.1.b == 1.0,
            "{ends:?}"
        );
    }

    fn gradient_stops(colours: &str) -> Vec<GradientStop> {
        let c = one_layer(&format!(
            r#"{{"ty":"rc","p":{{"a":0,"k":[50,50]}},"s":{{"a":0,"k":[100,100]}}}},
               {{"ty":"gf","t":1,"s":{{"a":0,"k":[0,0]}},"e":{{"a":0,"k":[100,0]}},
                "g":{{"p":4,"k":{{"a":0,"k":[{colours}]}}}}}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let Brush::Gradient(g) = &ops[0].brush else {
            panic!("{:?}", ops[0].brush)
        };
        g.stops.to_vec()
    }

    #[test]
    fn a_hard_edge_keeps_both_its_colours() {
        // Two colour stops at one offset are a hard edge: red up to the
        // middle, blue from it.
        let stops = gradient_stops("0,1,0,0, 0.5,1,0,0, 0.5,0,0,1, 1,0,0,1");
        let offsets: Vec<f32> = stops.iter().map(|s| s.offset).collect();
        assert_eq!(offsets, [0.0, 0.5, 0.5, 1.0]);
        assert!(
            stops[1].color.r == 1.0 && stops[1].color.b == 0.0,
            "{stops:?}"
        );
        assert!(
            stops[2].color.r == 0.0 && stops[2].color.b == 1.0,
            "{stops:?}"
        );
    }

    #[test]
    fn a_hard_edge_in_the_opacities_keeps_both() {
        // Opaque up to the middle, clear from it, over one colour.
        let stops =
            gradient_stops("0,1,0,0, 0.25,1,0,0, 0.75,1,0,0, 1,1,0,0, 0,1, 0.5,1, 0.5,0, 1,0");
        let at_half: Vec<f32> = stops
            .iter()
            .filter(|s| s.offset == 0.5)
            .map(|s| s.color.a)
            .collect();
        assert_eq!(at_half, [1.0, 0.0], "{stops:?}");
    }

    #[test]
    fn precomps_that_fan_out_stop_at_the_frame_budget() {
        // Five levels of ten precomps each: a hundred thousand solids,
        // each level well inside MAX_DEPTH.
        let mut assets = vec![
            r##"{"id":"a0","layers":[{"ty":1,"sc":"#ff0000","sw":1,"sh":1,"ip":0,"op":10,"st":0,"ks":{}}]}"##
                .to_owned(),
        ];
        for level in 1..=5 {
            let layer = format!(
                r#"{{"ty":0,"refId":"a{}","ip":0,"op":10,"st":0,"ks":{{}}}}"#,
                level - 1
            );
            let layers = vec![layer; 10].join(",");
            assets.push(format!(r#"{{"id":"a{level}","layers":[{layers}]}}"#));
        }
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":10,"h":10,"assets":[{}],
                "layers":[{{"ty":0,"refId":"a5","ip":0,"op":10,"st":0,"ks":{{}}}}]}}"#,
            assets.join(",")
        );
        let c = parse(json.as_bytes()).unwrap();
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert!(
            !ops.is_empty() && ops.len() <= LAYER_BUDGET,
            "{}",
            ops.len()
        );
    }

    #[test]
    fn a_precomp_cut_short_by_the_budget_still_mixes_by_its_mode() {
        // The fan-out above, its top precomp multiplied: what it drew
        // before the budget ran out is kept, and mixes as the layer does.
        let mut assets = vec![
            r##"{"id":"a0","layers":[{"ty":1,"sc":"#ff0000","sw":1,"sh":1,"ip":0,"op":10,"st":0,"ks":{}}]}"##
                .to_owned(),
        ];
        for level in 1..=5 {
            let layer = format!(
                r#"{{"ty":0,"refId":"a{}","ip":0,"op":10,"st":0,"ks":{{}}}}"#,
                level - 1
            );
            let layers = vec![layer; 10].join(",");
            assets.push(format!(r#"{{"id":"a{level}","layers":[{layers}]}}"#));
        }
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":10,"h":10,"assets":[{}],
                "layers":[{{"ty":0,"refId":"a5","bm":1,"ip":0,"op":10,"st":0,"ks":{{}}}}]}}"#,
            assets.join(",")
        );
        let c = parse(json.as_bytes()).unwrap();
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert!(!ops.is_empty());
        assert!(
            ops.iter()
                .all(|op| op.groups.first().map(|g| g.mode) == Some(BlendMode::Multiply)),
            "{:?}",
            ops.iter().map(|op| &op.groups).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_layer_outside_its_time_is_not_drawn() {
        let json = br##"{"fr":10,"ip":0,"op":20,"w":100,"h":100,"layers":[
            {"ty":1,"sc":"#ff0000","sw":10,"sh":10,"ip":10,"op":20,"st":0,"ks":{}}]}"##;
        let c = parse(json).unwrap();
        assert!(render(&c, 5.0, Affine::IDENTITY).is_empty());
        assert_eq!(render(&c, 15.0, Affine::IDENTITY).len(), 1);
        // The last frame shows what is there just before the end.
        assert_eq!(render(&c, 20.0, Affine::IDENTITY).len(), 1);
    }

    #[test]
    fn a_layers_keyframes_count_in_its_compositions_time() {
        // Opacity rises from frame 10 to 20; the layer starts at 10. The
        // keys are in the composition's time, not counted from the start.
        let json = br##"{"fr":10,"ip":0,"op":30,"w":100,"h":100,"layers":[
            {"ty":1,"sc":"#ff0000","sw":10,"sh":10,"ip":0,"op":30,"st":10,
             "ks":{"o":{"a":1,"k":[{"t":10,"s":[0]},{"t":20,"s":[100]}]}}}]}"##;
        let c = parse(json).unwrap();
        assert!(render(&c, 10.0, Affine::IDENTITY).is_empty());
        assert_eq!(render(&c, 15.0, Affine::IDENTITY).len(), 1);
    }

    #[test]
    fn a_precomps_start_time_moves_what_it_holds_not_its_own_keys() {
        // The solid inside shows for the precomp's first ten frames, which
        // start at frame 10. The precomp layer's own move, from 0 at frame
        // 10 to 50 at frame 20, is keyed in the outer composition's time:
        // at frame 15 it is halfway, where counting from its start would
        // put frame 5, before its first key.
        let json = br##"{"fr":10,"ip":0,"op":30,"w":100,"h":100,
            "assets":[{"id":"p","layers":[
                {"ty":1,"sc":"#ff0000","sw":10,"sh":10,"ip":0,"op":10,"st":0,"ks":{}}]}],
            "layers":[{"ty":0,"refId":"p","ip":0,"op":30,"st":10,
                "ks":{"p":{"a":1,"k":[{"t":10,"s":[0,0]},{"t":20,"s":[50,0]}]}}}]}"##;
        let c = parse(json).unwrap();
        assert!(render(&c, 5.0, Affine::IDENTITY).is_empty());
        let ops = render(&c, 15.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].path.bounding_box(), Rect::new(25.0, 0.0, 35.0, 10.0));
        assert!(render(&c, 22.0, Affine::IDENTITY).is_empty());
    }

    #[test]
    fn a_parent_moves_its_child() {
        let json = br##"{"fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
            {"ty":1,"sc":"#ffffff","sw":10,"sh":10,"ind":2,"parent":1,"ip":0,"op":10,"st":0,"ks":{}},
            {"ty":3,"ind":1,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[30,0]}}}]}"##;
        let c = parse(json).unwrap();
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops[0].path.bounding_box(), Rect::new(30.0, 0.0, 40.0, 10.0));
    }

    /// A solid 10 wide whose x moves from 0 at frame 0 to 100 at frame 10.
    const SLIDING: &str = r#""ks":{"p":{"a":1,"k":[{"t":0,"s":[0,0],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[100,0]}]}}"#;

    #[test]
    fn a_layers_own_keyframes_are_on_its_compositions_time() {
        // The start time moves what a precomposition shows, not the
        // layer's own keyframes: at frame 5 the solid is at x 50 whatever
        // its `st`.
        let json = format!(
            r##"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
                {{"ty":1,"sc":"#ffffff","sw":10,"sh":10,"ip":0,"op":10,"st":-3,"sr":2,{SLIDING}}}]}}"##
        );
        let c = parse(json.as_bytes()).unwrap();
        let ops = render(&c, 5.0, Affine::IDENTITY);
        let b = ops[0].path.bounding_box();
        assert!((b.x0 - 50.0).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn a_precomps_start_time_and_stretch_move_what_is_inside_it() {
        // Inside, the solid is at frame (8 - 2) / 2 = 3, so x 30.
        let json = format!(
            r##"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,
                "assets":[{{"id":"a","layers":[
                    {{"ty":1,"sc":"#ffffff","sw":10,"sh":10,"ip":0,"op":10,"st":0,{SLIDING}}}]}}],
                "layers":[{{"ty":0,"refId":"a","ip":0,"op":10,"st":2,"sr":2,"ks":{{}}}}]}}"##
        );
        let c = parse(json.as_bytes()).unwrap();
        let ops = render(&c, 8.0, Affine::IDENTITY);
        let b = ops[0].path.bounding_box();
        assert!((b.x0 - 30.0).abs() < 1e-6, "{b:?}");
    }

    fn layers_of(layers: &str) -> Composition {
        let json = format!(r#"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{layers}]}}"#);
        parse(json.as_bytes()).unwrap()
    }

    const WHITE_SQUARE: &str = r#"{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}"#;
    const RED_CIRCLE: &str = r#"{"ty":"el","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]}},
        {"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}"#;

    /// How much the ops cover, each counted at its alpha.
    fn coverage(ops: &[Op]) -> f64 {
        ops.iter()
            .map(|op| {
                let Brush::Solid(c) = op.brush else {
                    panic!("a solid brush")
                };
                op.path.area().abs() * f64::from(c.a)
            })
            .sum()
    }

    fn square_mask(mode: &str, extra: &str) -> String {
        format!(
            r#"{{"mode":"{mode}","pt":{{"a":0,"k":{{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}}{extra}}}"#
        )
    }

    #[test]
    fn an_alpha_matte_keeps_the_layer_inside_its_source_and_hides_the_source() {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ind":1,"td":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{RED_CIRCLE}]}},
               {{"ty":4,"ind":2,"tt":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let circle = std::f64::consts::PI * 900.0;
        assert!((coverage(&ops) - circle).abs() < 5.0, "{}", coverage(&ops));
        assert!(ops.iter().all(|op| op.brush == Brush::Solid(Rgba::WHITE)));
        let bounds = Rect::new(19.9, 19.9, 80.1, 80.1);
        assert!(
            ops.iter()
                .all(|op| bounds.contains_rect(op.path.bounding_box()))
        );
    }

    #[test]
    fn an_inverted_matte_keeps_the_layer_outside_its_source() {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ind":1,"td":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{RED_CIRCLE}]}},
               {{"ty":4,"ind":2,"tt":2,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let rest = 10_000.0 - std::f64::consts::PI * 900.0;
        assert!((coverage(&ops) - rest).abs() < 5.0, "{}", coverage(&ops));
    }

    #[test]
    fn a_matted_matte_source_lends_what_its_own_matte_leaves() {
        // The square is seen through the circle, and is itself the source
        // the next square is seen through: both are cut to the circle.
        let c = layers_of(&format!(
            r#"{{"ty":4,"ind":1,"td":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{RED_CIRCLE}]}},
               {{"ty":4,"ind":2,"tt":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}},
               {{"ty":4,"ind":3,"tt":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let circle = std::f64::consts::PI * 900.0;
        assert!(
            (coverage(&ops) - 2.0 * circle).abs() < 10.0,
            "{}",
            coverage(&ops)
        );
    }

    #[test]
    fn mattes_that_name_each_other_lend_nothing() {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ind":1,"tt":1,"tp":2,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}},
               {{"ty":4,"ind":2,"tt":1,"tp":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}}"#
        ));
        assert!(render(&c, 0.0, Affine::IDENTITY).is_empty());
    }

    /// Twenty white squares, each seen through the one above it, under
    /// a first matte source drawing `top`.
    fn long_chain(top: &str) -> Composition {
        let mut layers = vec![format!(
            r#"{{"ty":4,"ind":1,"td":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{top}]}}"#
        )];
        for ind in 2..=21 {
            let td = if ind < 21 { r#""td":1,"# } else { "" };
            layers.push(format!(
                r#"{{"ty":4,"ind":{ind},{td}"tt":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}}"#
            ));
        }
        layers_of(&layers.join(","))
    }

    #[test]
    fn a_long_matte_chain_is_followed_to_its_end() {
        // Longer than MAX_DEPTH: the circle at the far end still cuts the
        // last square, and an empty end hides it.
        let ops = render(&long_chain(RED_CIRCLE), 0.0, Affine::IDENTITY);
        let circle = std::f64::consts::PI * 900.0;
        assert!((coverage(&ops) - circle).abs() < 5.0, "{}", coverage(&ops));
        let ops = render(&long_chain(""), 0.0, Affine::IDENTITY);
        assert!(ops.is_empty(), "{}", coverage(&ops));
    }

    /// A green solid on top; below it `target`, seen through the inverse
    /// of a precomp too big for one frame (a 1 by 1 red solid ten times
    /// over, five levels deep).
    fn under_a_big_inverse(target: &str) -> Vec<Op> {
        let mut assets = vec![
            r##"{"id":"a0","layers":[{"ty":1,"sc":"#ff0000","sw":1,"sh":1,"ip":0,"op":10,"st":0,"ks":{}}]}"##
                .to_owned(),
        ];
        for level in 1..=5 {
            let layer = format!(
                r#"{{"ty":0,"refId":"a{}","ip":0,"op":10,"st":0,"ks":{{}}}}"#,
                level - 1
            );
            let layers = vec![layer; 10].join(",");
            assets.push(format!(r#"{{"id":"a{level}","layers":[{layers}]}}"#));
        }
        let json = format!(
            r##"{{"fr":10,"ip":0,"op":10,"w":10,"h":10,"assets":[{}],"layers":[
                {{"ty":1,"sc":"#00ff00","sw":10,"sh":10,"ip":0,"op":10,"st":0,"ks":{{}}}},
                {{"ty":0,"refId":"a5","td":1,"ip":0,"op":10,"st":0,"ks":{{}}}},
                {target}]}}"##,
            assets.join(",")
        );
        let c = parse(json.as_bytes()).unwrap();
        render(&c, 0.0, Affine::IDENTITY)
    }

    fn only_green(ops: &[Op]) {
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].brush,
            Brush::Solid(Rgba::from_straight(0.0, 1.0, 0.0, 1.0))
        );
    }

    #[test]
    fn a_matted_layer_that_draws_nothing_spends_nothing_on_its_source() {
        // Not yet in its time, the white solid is never seen, so its
        // source is never drawn and the green solid still is.
        only_green(&under_a_big_inverse(
            r##"{"ty":1,"sc":"#ffffff","sw":10,"sh":10,"tt":2,"ip":5,"op":10,"st":0,"ks":{}}"##,
        ));
    }

    #[test]
    fn a_matted_layer_painted_with_nothing_spends_nothing_on_its_source() {
        // In its time, at full opacity, but filled with a colour of alpha
        // 0: its square is in the list, yet leaves no pixel, so its source
        // is not drawn either.
        let clear = WHITE_SQUARE.replace("[1,1,1,1]", "[1,1,1,0]");
        assert_ne!(clear, WHITE_SQUARE);
        only_green(&under_a_big_inverse(&format!(
            r#"{{"ty":4,"tt":2,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{clear}]}}"#
        )));
    }

    #[test]
    fn a_matte_source_cut_short_by_the_budget_shows_nothing_through_it() {
        // The precomp runs out of budget part way: the inverse of what it
        // drew by then would show the white square where the rest of it
        // hides it, so neither the square nor anything after it is drawn.
        let ops = under_a_big_inverse(&format!(
            r#"{{"ty":4,"tt":2,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}}"#
        ));
        assert!(ops.is_empty(), "{}", ops.len());
    }

    #[test]
    fn a_matte_source_deeper_than_the_cap_shows_nothing_through_it() {
        // The red solid that would hide the white one sits one level past
        // MAX_DEPTH: an inverse of what was drawn (nothing) would show all
        // of the white solid, so it is not drawn. The cap stops only that
        // branch, so the green and blue solids around it still are.
        let mut assets = vec![
            r##"{"id":"d0","layers":[{"ty":1,"sc":"#ff0000","sw":10,"sh":10,"ip":0,"op":10,"st":0,"ks":{}}]}"##
                .to_owned(),
        ];
        for level in 1..=MAX_DEPTH {
            assets.push(format!(
                r#"{{"id":"d{level}","layers":[{{"ty":0,"refId":"d{}","ip":0,"op":10,"st":0,"ks":{{}}}}]}}"#,
                level - 1
            ));
        }
        let json = format!(
            r##"{{"fr":10,"ip":0,"op":10,"w":10,"h":10,"assets":[{}],"layers":[
                {{"ty":1,"sc":"#00ff00","sw":5,"sh":10,"ip":0,"op":10,"st":0,"ks":{{}}}},
                {{"ty":0,"refId":"d{MAX_DEPTH}","td":1,"ip":0,"op":10,"st":0,"ks":{{}}}},
                {{"ty":1,"sc":"#ffffff","sw":10,"sh":10,"tt":2,"ip":0,"op":10,"st":0,"ks":{{}}}},
                {{"ty":1,"sc":"#0000ff","sw":10,"sh":10,"ip":0,"op":10,"st":0,"ks":{{}}}}]}}"##,
            assets.join(",")
        );
        let c = parse(json.as_bytes()).unwrap();
        let brushes: Vec<_> = render(&c, 0.0, Affine::IDENTITY)
            .into_iter()
            .map(|op| op.brush)
            .collect();
        assert_eq!(
            brushes,
            [
                Brush::Solid(Rgba::from_straight(0.0, 0.0, 1.0, 1.0)),
                Brush::Solid(Rgba::from_straight(0.0, 1.0, 0.0, 1.0)),
            ]
        );
    }

    #[test]
    fn a_matte_source_just_inside_the_cap_still_hides() {
        // One level shallower the red solid is drawn, and the inverse of
        // it, covering the white solid, hides all of it.
        let mut assets = vec![
            r##"{"id":"d0","layers":[{"ty":1,"sc":"#ff0000","sw":10,"sh":10,"ip":0,"op":10,"st":0,"ks":{}}]}"##
                .to_owned(),
        ];
        for level in 1..MAX_DEPTH {
            assets.push(format!(
                r#"{{"id":"d{level}","layers":[{{"ty":0,"refId":"d{}","ip":0,"op":10,"st":0,"ks":{{}}}}]}}"#,
                level - 1
            ));
        }
        let json = format!(
            r##"{{"fr":10,"ip":0,"op":10,"w":10,"h":10,"assets":[{}],"layers":[
                {{"ty":0,"refId":"d{}","td":1,"ip":0,"op":10,"st":0,"ks":{{}}}},
                {{"ty":1,"sc":"#ffffff","sw":10,"sh":10,"tt":2,"ip":0,"op":10,"st":0,"ks":{{}}}}]}}"##,
            assets.join(","),
            MAX_DEPTH - 1
        );
        let c = parse(json.as_bytes()).unwrap();
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert!(ops.iter().all(|op| op.brush.is_invisible()), "{ops:?}");
    }

    #[test]
    fn a_layers_effects_keep_the_time_of_its_composition() {
        // The Fill turns green at 7. The layer starts at -4, so on its own
        // time frame 4 would already read 8; on the composition's it reads 4.
        let fill = r#"{"ty":21,"en":1,"ef":[{"ty":10,"v":{"a":0,"k":0}},{"ty":7,"v":{"a":0,"k":0}},{"ty":2,"v":{"a":1,"k":[{"t":0,"s":[1,0,0,1],"h":1},{"t":7,"s":[0,1,0,1]}]}},{"ty":7,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}}]}"#;
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":-4,"ks":{{}},"ef":[{fill}],"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let brush = |frame| {
            let ops = render(&c, frame, Affine::IDENTITY);
            assert_eq!(ops.len(), 1);
            ops[0].brush.clone()
        };
        assert_eq!(
            brush(4.0),
            Brush::Solid(Rgba::from_straight(1.0, 0.0, 0.0, 1.0))
        );
        assert_eq!(
            brush(8.0),
            Brush::Solid(Rgba::from_straight(0.0, 1.0, 0.0, 1.0))
        );
    }

    #[test]
    fn a_matte_source_alone_draws_nothing() {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ind":1,"td":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{RED_CIRCLE}]}}"#
        ));
        assert!(render(&c, 0.0, Affine::IDENTITY).is_empty());
    }

    #[test]
    fn tp_names_a_matte_source_below_the_layer() {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ind":1,"tt":1,"tp":2,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{WHITE_SQUARE}]}},
               {{"ty":4,"ind":2,"td":1,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[{RED_CIRCLE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let circle = std::f64::consts::PI * 900.0;
        assert!((coverage(&ops) - circle).abs() < 5.0, "{}", coverage(&ops));
    }

    #[test]
    fn a_subtracted_mask_takes_its_square_away() {
        let mask = square_mask("s", "");
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{}},"masksProperties":[{mask}],"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert!(
            (coverage(&ops) - 8_400.0).abs() < 1e-6,
            "{}",
            coverage(&ops)
        );
    }

    #[test]
    fn a_mask_at_half_opacity_lets_half_through() {
        let mask = square_mask("a", r#","o":{"a":0,"k":50}"#);
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{}},"masksProperties":[{mask}],"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        assert!((coverage(&ops) - 800.0).abs() < 10.0, "{}", coverage(&ops));
    }

    fn mask_at(mode: &str, [x0, y0, x1, y1]: [u32; 4], opacity: u32) -> String {
        format!(
            r#"{{"mode":"{mode}","o":{{"a":0,"k":{opacity}}},"pt":{{"a":0,"k":{{"c":true,"v":[[{x0},{y0}],[{x1},{y0}],[{x1},{y1}],[{x0},{y1}]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}}}}"#
        )
    }

    fn masked_square(masks: &[String]) -> f64 {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{}},"masksProperties":[{}],"shapes":[{WHITE_SQUARE}]}}"#,
            masks.join(",")
        ));
        drawn_coverage(&render(&c, 0.0, Affine::IDENTITY))
    }

    /// What `ops` cover in the 100 square, laid over each other as they
    /// are drawn: a piece drawn over another counts once. Sampled at the
    /// middle of every half unit, so edges on whole units are exact.
    fn drawn_coverage(ops: &[Op]) -> f64 {
        let mut sum = 0.0;
        for i in 0..200 {
            for j in 0..200 {
                let p = Point::new(0.25 + 0.5 * f64::from(i), 0.25 + 0.5 * f64::from(j));
                let clear = ops
                    .iter()
                    .filter(|op| op.path.winding(p) != 0)
                    .fold(1.0, |k, op| {
                        let Brush::Solid(c) = op.brush else {
                            panic!("a solid brush")
                        };
                        k * (1.0 - f64::from(c.a))
                    });
                sum += (1.0 - clear) * 0.25;
            }
        }
        sum
    }

    /// The 40 square from 30 to 70, its closing side (from 30,70 up to
    /// 30,30) bulging left by a curve that adds 480 to its 1,600, with no
    /// `c`: whether it is closed is for its owner to say.
    const BULGING_OUTLINE: &str = r#"{"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[-20,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[-20,0]]}"#;

    #[test]
    fn an_open_mask_cuts_nothing() {
        let open = mask_at("a", [30, 30, 70, 70], 100).replace(r#""c":true"#, r#""c":false"#);
        let seen = masked_square(std::slice::from_ref(&open));
        assert!((seen - 10_000.0).abs() < 1e-6, "{seen}");
        // Beside a closed one, it adds nothing to it.
        let seen = masked_square(&[mask_at("a", [10, 10, 60, 60], 100), open]);
        assert!((seen - 2_500.0).abs() < 1e-6, "{seen}");
    }

    #[test]
    fn an_old_files_mask_is_closed_as_its_cl_says() {
        let mask = |cl: bool| {
            format!(
                r#"{{"mode":"a","cl":{cl},"o":{{"a":0,"k":100}},"pt":{{"a":0,"k":{BULGING_OUTLINE}}}}}"#
            )
        };
        let seen = masked_square(&[mask(true)]);
        assert!((seen - 2_080.0).abs() < 8.0, "closed: {seen}");
        let seen = masked_square(&[mask(false)]);
        assert!((seen - 10_000.0).abs() < 1e-6, "open: {seen}");
    }

    #[test]
    fn an_old_files_path_is_closed_as_its_shape_says() {
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{}},"shapes":[
                {{"ty":"sh","closed":true,"ks":{{"a":0,"k":{BULGING_OUTLINE}}}}},
                {{"ty":"fl","c":{{"a":0,"k":[1,1,1,1]}},"o":{{"a":0,"k":100}}}}]}}"#
        ));
        let seen = drawn_coverage(&render(&c, 0.0, Affine::IDENTITY));
        assert!((seen - 2_080.0).abs() < 8.0, "{seen}");
    }

    #[test]
    fn a_first_mask_of_any_mode_keeps_what_is_inside_it() {
        // Lighten, darken and difference each begin as their own mask (as
        // ThorVG takes the first): a 40 square at half opacity is 800.
        for mode in ["a", "i", "l", "d", "f"] {
            let seen = masked_square(&[mask_at(mode, [30, 30, 70, 70], 50)]);
            assert!((seen - 800.0).abs() < 10.0, "{mode}: {seen}");
        }
        let seen = masked_square(&[mask_at("s", [30, 30, 70, 70], 50)]);
        assert!((seen - (10_000.0 - 800.0)).abs() < 10.0, "s: {seen}");
    }

    #[test]
    fn lighten_darken_and_difference_join_masks_as_they_say() {
        // Two 50 squares overlapping by 20: 2,500 each, 400 shared.
        let first = mask_at("a", [10, 10, 60, 60], 100);
        let second = |mode| mask_at(mode, [40, 40, 90, 90], 50);
        // The lighter of the two: the first whole, the rest of the second
        // at half.
        let seen = masked_square(&[first.clone(), second("l")]);
        assert!((seen - (2_500.0 + 2_100.0 * 0.5)).abs() < 10.0, "l: {seen}");
        // The darker: only where both are, at half.
        let seen = masked_square(&[first.clone(), second("d")]);
        assert!((seen - 400.0 * 0.5).abs() < 10.0, "d: {seen}");
        // The difference: the first's own part whole, the second's own at
        // half, and half where both are.
        let seen = masked_square(&[first, second("f")]);
        let want = 2_100.0 + 2_100.0 * 0.5 + 400.0 * 0.5;
        assert!((seen - want).abs() < 10.0, "f: {seen}");
    }

    #[test]
    fn lighten_and_darken_at_half_differ_from_add_and_intersect() {
        // Both squares at half: where they meet, adding gives 0.75 and
        // intersecting 0.25, lightening and darkening the 0.5 both hold.
        let first = mask_at("a", [10, 10, 60, 60], 50);
        let second = |mode| mask_at(mode, [40, 40, 90, 90], 50);
        let seen = |mode| masked_square(&[first.clone(), second(mode)]);
        let l = seen("l");
        assert!((l - 4_600.0 * 0.5).abs() < 10.0, "l: {l}");
        let a = seen("a");
        assert!((a - (4_200.0 * 0.5 + 400.0 * 0.75)).abs() < 10.0, "a: {a}");
        let d = seen("d");
        assert!((d - 400.0 * 0.5).abs() < 10.0, "d: {d}");
        let i = seen("i");
        assert!((i - 400.0 * 0.25).abs() < 10.0, "i: {i}");
    }

    #[test]
    fn a_mask_grows_in_its_layers_own_units() {
        // Twice as wide and half as tall: the 40 square grown by 10 is 120
        // by 30 in the frame, its corners quarter ellipses.
        let mask = square_mask("a", r#","x":{"a":0,"k":10}"#);
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{"s":{{"a":0,"k":[200,50]}}}},"masksProperties":[{mask}],"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let bounds = ops
            .iter()
            .map(|op| op.path.bounding_box())
            .reduce(|a, b| a.union(b))
            .unwrap();
        assert!(
            (bounds.x0 - 40.0).abs() < 0.1 && (bounds.x1 - 160.0).abs() < 0.1,
            "{bounds:?}"
        );
        assert!(
            (bounds.y0 - 10.0).abs() < 0.1 && (bounds.y1 - 40.0).abs() < 0.1,
            "{bounds:?}"
        );
        let grown = 3_600.0 - (400.0 - std::f64::consts::PI * 100.0);
        assert!((coverage(&ops) - grown).abs() < 5.0, "{}", coverage(&ops));
    }

    #[test]
    fn a_time_remap_is_read_unstretched_and_held_at_its_end() {
        let remap = |keys: &str, sr: f64| {
            let json = format!(
                r##"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,
                    "assets":[{{"id":"a","layers":[
                        {{"ty":1,"sc":"#ffffff","sw":10,"sh":10,"ip":0,"op":10,"st":0,{SLIDING}}}]}}],
                    "layers":[{{"ty":0,"refId":"a","ip":0,"op":10,"st":0,"sr":{sr},"ks":{{}},"tm":{{"a":1,"k":{keys}}}}}]}}"##
            );
            parse(json.as_bytes()).unwrap()
        };
        let x = |c: &Composition, frame| {
            render(c, frame, Affine::IDENTITY)
                .first()
                .map(|op| op.path.bounding_box().x0)
        };
        let linear =
            r#"[{"t":0,"s":[0],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":10,"s":[1]}]"#;
        let held =
            r#"[{"t":0,"s":[0],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":8,"s":[1]}]"#;
        // At 0.5 s the remap shows 0.5 s inside, the stretch aside.
        let at = x(&remap(linear, 2.0), 5.0).unwrap();
        assert!((at - 50.0).abs() < 1e-6, "{at}");
        // Held at 1 s, the layer's end, it shows the moment before.
        let at = x(&remap(held, 1.0), 9.0).unwrap();
        assert!((at - 90.0).abs() < 1e-6, "{at}");
    }

    #[test]
    fn a_remap_reads_its_end_only_up_to_rounding() {
        let c = layers_of(r#"{"ty":4,"ip":0,"op":7,"st":0,"ks":{},"shapes":[]}"#);
        let layer = &c.layers[0];
        // 0.7 s at 10 frames a second is a hair past 7: still the end.
        assert_eq!(remapped(layer, 0.7 * 10.0), 6.0);
        assert_eq!(remapped(layer, 7.0), 6.0);
        // Short of it by more than rounding: its own frame.
        let short = 7.0 - 5e-10;
        assert_eq!(remapped(layer, short), short);
    }

    #[test]
    fn a_grown_mask_reaches_past_its_outline() {
        let mask = square_mask("a", r#","x":{"a":0,"k":10}"#);
        let c = layers_of(&format!(
            r#"{{"ty":4,"ip":0,"op":10,"st":0,"ks":{{}},"masksProperties":[{mask}],"shapes":[{WHITE_SQUARE}]}}"#
        ));
        let ops = render(&c, 0.0, Affine::IDENTITY);
        // The 40 square grown by 10 with round corners: 60 by 60 less the
        // four corners a quarter circle of radius 10 leaves.
        let grown = 3_600.0 - (400.0 - std::f64::consts::PI * 100.0);
        assert!((coverage(&ops) - grown).abs() < 5.0, "{}", coverage(&ops));
    }

    #[test]
    fn a_rectangle_starts_at_its_top_right_and_goes_clockwise() {
        let c = one_layer(
            r#"{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,20]},"r":{"a":0,"k":0}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let ends: Vec<Point> = elements(&ops[0].path)
            .iter()
            .filter_map(PathEl::end_point)
            .collect();
        assert_eq!(
            ends,
            [
                (70.0, 40.0),
                (70.0, 60.0),
                (30.0, 60.0),
                (30.0, 40.0),
                (70.0, 40.0)
            ]
            .map(Point::from)
        );
    }

    #[test]
    fn a_rounded_rectangle_starts_below_its_top_right_corner() {
        let c = one_layer(
            r#"{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,20]},"r":{"a":0,"k":5}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let els = elements(&ops[0].path);
        assert_eq!(els[0], PathEl::MoveTo(Point::new(70.0, 45.0)));
        assert_eq!(els[1], PathEl::LineTo(Point::new(70.0, 55.0)));
        assert_eq!(
            ops[0].path.bounding_box(),
            Rect::new(30.0, 40.0, 70.0, 60.0)
        );
    }

    #[test]
    fn a_reversed_rectangle_still_starts_at_its_top_right() {
        let c = one_layer(
            r#"{"ty":"rc","d":3,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,20]},"r":{"a":0,"k":0}},
               {"ty":"fl","c":{"a":0,"k":[1,0,0,1]}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let els = elements(&ops[0].path);
        assert_eq!(els[0], PathEl::MoveTo(Point::new(70.0, 40.0)));
        assert_eq!(els[1], PathEl::LineTo(Point::new(30.0, 40.0)));
    }

    #[test]
    fn a_colour_fading_out_mixes_as_straight_colour() {
        // Red opaque to blue clear: halfway is half red, half blue, half
        // seen. Mixed premultiplied it would be mostly red.
        let c = one_layer(
            r#"{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]}},
               {"ty":"gf","t":1,"s":{"a":0,"k":[0,0]},"e":{"a":0,"k":[100,0]},
                "g":{"p":2,"k":{"a":0,"k":[0,1,0,0, 1,0,0,1, 0,1, 1,0]}}}"#,
        );
        let ops = render(&c, 0.0, Affine::IDENTITY);
        let Brush::Gradient(g) = &ops[0].brush else {
            panic!("{:?}", ops[0].brush)
        };
        let half = g
            .stops
            .iter()
            .find(|s| s.offset == 0.5)
            .expect("a stop at 0.5");
        let straight = Rgba::from_straight(0.5, 0.0, 0.5, 0.5);
        assert_eq!(half.color, straight);
        assert_eq!(g.stops.len(), STRAIGHT_STEPS + 1);
    }

    #[test]
    fn one_change_at_a_time_needs_no_stops_between() {
        // Colour alone, then opacity alone: premultiplied mixes are right.
        let stops = gradient_stops("0,1,0,0, 0.5,0,0,1, 0.75,0,0,1, 1,0,0,1, 0,1, 0.5,1, 1,0");
        let offsets: Vec<f32> = stops.iter().map(|s| s.offset).collect();
        assert_eq!(offsets, [0.0, 0.5, 0.75, 1.0], "{stops:?}");
    }

    /// A layer drawing a 60 by 10 bar that reaches from its position along
    /// its x axis, so which way it turns shows as well as how far.
    fn layer_with(ks: &str, extra: &str) -> Composition {
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{{"ty":4,"ip":0,"op":10,"st":0{extra},"ks":{ks},
               "shapes":[{{"ty":"rc","p":{{"a":0,"k":[30,0]}},"s":{{"a":0,"k":[60,10]}},"r":{{"a":0,"k":0}}}},
                         {{"ty":"fl","c":{{"a":0,"k":[1,1,1,1]}}}}]}}]}}"#
        );
        parse(json.as_bytes()).unwrap()
    }

    /// Whether the bar of [`layer_with`] points from `(x, y)` the way
    /// `(dx, dy)` goes, one of the four straight ways.
    fn points(c: &Composition, t: f64, (x, y): (f64, f64), (dx, dy): (f64, f64)) -> bool {
        let b = render(c, t, Affine::IDENTITY)[0].path.bounding_box();
        eprintln!("frame {t}: {b:?}");
        let tip = (x + 60.0 * dx, y + 60.0 * dy);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let (x0, x1) = (x.min(tip.0), x.max(tip.0));
        let (y0, y1) = (y.min(tip.1), y.max(tip.1));
        if dx == 0.0 {
            near(b.y0, y0) && near(b.y1, y1) && near(b.width(), 10.0)
        } else {
            near(b.x0, x0) && near(b.x1, x1) && near(b.height(), 10.0)
        }
    }

    #[test]
    fn an_auto_oriented_layer_turns_along_its_path() {
        let ks = r#"{"p":{"a":1,"k":[{"t":0,"s":[50,10],"e":[50,90],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":10,"s":[50,90]}]}}"#;
        let c = layer_with(ks, r#","ao":1"#);
        // Frame 9 is the last it is shown at: `op` 10 is the first it is out.
        for (frame, y) in [(0.0, 10.0), (5.0, 50.0), (9.0, 82.0)] {
            assert!(points(&c, frame, (50.0, y), (0.0, 1.0)), "frame {frame}");
        }
        // Back up the same path it points up, and right to left, left.
        let up = r#"{"p":{"a":1,"k":[{"t":0,"s":[50,90],"e":[50,10],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":10,"s":[50,10]}]}}"#;
        assert!(points(
            &layer_with(up, r#","ao":1"#),
            5.0,
            (50.0, 50.0),
            (0.0, -1.0)
        ));
        let left = r#"{"p":{"a":1,"k":[{"t":0,"s":[90,50],"e":[10,50],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":10,"s":[10,50]}]}}"#;
        assert!(points(
            &layer_with(left, r#","ao":1"#),
            5.0,
            (50.0, 50.0),
            (-1.0, 0.0)
        ));
        // Without `ao` it stays across.
        let c = layer_with(ks, "");
        let b = render(&c, 5.0, Affine::IDENTITY)[0].path.bounding_box();
        assert!((b.width() - 60.0).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn an_auto_oriented_layer_that_stays_put_does_not_turn() {
        let c = layer_with(r#"{"p":{"a":0,"k":[50,50]}}"#, r#","ao":1"#);
        let b = render(&c, 5.0, Affine::IDENTITY)[0].path.bounding_box();
        assert!((b.width() - 60.0).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn an_auto_oriented_layer_that_stops_keeps_its_heading() {
        // Down to 50, 50 by frame 5, then still: at frame 7 the 60 by 10 bar
        // still stands on end, as it did when it arrived.
        let c = layer_with(
            r#"{"p":{"a":1,"k":[{"t":0,"s":[50,10],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":5,"s":[50,50],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[50,50]}]}}"#,
            r#","ao":1"#,
        );
        for t in [7.0, 10.0] {
            assert!(points(&c, t, (50.0, 50.0), (0.0, 1.0)), "{t}");
        }
    }

    #[test]
    fn an_auto_oriented_layer_faces_the_way_it_will_set_off() {
        // Still at 50, 10 until frame 5, then down to 50, 50: from the
        // start the 60 by 10 bar stands on end.
        let c = layer_with(
            r#"{"p":{"a":1,"k":[{"t":0,"s":[50,10],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":5,"s":[50,10],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[50,50]}]}}"#,
            r#","ao":1"#,
        );
        for t in [0.0, 3.0] {
            assert!(points(&c, t, (50.0, 10.0), (0.0, 1.0)), "{t}");
        }
    }

    #[test]
    fn a_stroke_stretched_one_way_is_thicker_that_way() {
        // A 20 by 20 square outlined 4 wide, scaled 300 % across: its
        // sides are 12 wide and its top and bottom 4, so the outline is
        // 60 + 12 across and 20 + 4 down.
        let json = r#"{"fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,
            "ks":{"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[300,100]}},"shapes":[
            {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},
            {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":2,"lj":1,"ml":4}]}]}"#;
        let c = parse(json.as_bytes()).unwrap();
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert!(matches!(ops[0].style, ShapeStyle::Fill(_)));
        let b = ops[0].path.bounding_box();
        assert!(
            (b.width() - 72.0).abs() < 1e-6 && (b.height() - 24.0).abs() < 1e-6,
            "{b:?}"
        );
    }

    #[test]
    fn only_turns_mirrors_and_even_scales_keep_a_stroke_one_width() {
        assert!(is_similarity(
            Affine::rotate(0.5).then_scale(2.0) * Affine::FLIP_X
        ));
        assert!(!is_similarity(Affine::skew(0.3, 0.0)));
        assert!(!is_similarity(Affine::scale_non_uniform(3.0, 1.0)));
    }

    #[test]
    fn a_turn_about_y_narrows_a_layer() {
        let c = layer_with(
            r#"{"p":{"a":0,"k":[50,50]},"ry":{"a":0,"k":60}}"#,
            r#","ddd":1"#,
        );
        let b = render(&c, 0.0, Affine::IDENTITY)[0].path.bounding_box();
        assert!(
            (b.width() - 30.0).abs() < 1e-6 && (b.height() - 10.0).abs() < 1e-6,
            "{b:?}"
        );
    }

    #[test]
    fn a_3d_layer_turns_about_z_before_x() {
        // Stood on end by z, a 60 by 10 bar is 60 tall; x then flattens
        // that to 30. Turned about x first it would be 60 wide.
        let c = layer_with(
            r#"{"p":{"a":0,"k":[50,50]},"rx":{"a":0,"k":60},"rz":{"a":0,"k":90}}"#,
            r#","ddd":1"#,
        );
        let b = render(&c, 0.0, Affine::IDENTITY)[0].path.bounding_box();
        assert!(
            (b.width() - 10.0).abs() < 1e-6 && (b.height() - 30.0).abs() < 1e-6,
            "{b:?}"
        );
    }

    #[test]
    fn an_image_layer_fills_its_asset_size_with_its_picture() {
        // A 2 by 2 picture an asset 40 wide and tall stretches.
        let json = br##"{"fr":10,"ip":0,"op":10,"w":100,"h":100,
            "assets":[{"id":"pic","w":40,"h":40,"e":1,"u":"","p":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEElEQVR42mNgYPj/H4KhDAA/0gf5XBPgQgAAAABJRU5ErkJggg=="}],
            "layers":[{"ty":2,"refId":"pic","ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50]},"a":{"a":0,"k":[20,20]}}}]}"##;
        let c = parse(json).unwrap();
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        assert!(render(&c, 0.0, Affine::IDENTITY).is_empty());
        assert!(c.decode_carried().is_empty());
        let ops = render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].path.bounding_box(),
            Rect::new(30.0, 30.0, 70.0, 70.0)
        );
        let Brush::Image(brush) = &ops[0].brush else {
            panic!("{:?}", ops[0].brush)
        };
        assert_eq!(
            brush.transform * Point::new(2.0, 2.0),
            Point::new(70.0, 70.0)
        );
    }

    #[test]
    fn an_image_the_file_names_waits_for_its_picture() {
        let json = br##"{"fr":10,"ip":0,"op":10,"w":100,"h":100,
            "assets":[{"id":"pic","w":40,"h":40,"u":"images/","p":"a.png"}],
            "layers":[{"ty":2,"refId":"pic","ip":0,"op":10,"st":0,"ks":{}}]}"##;
        let c = parse(json).unwrap();
        assert_eq!(
            c.images["pic"].source,
            crate::model::PictureSource::Beside("images/a.png".to_owned())
        );
        assert!(render(&c, 0.0, Affine::IDENTITY).is_empty());
    }
}
