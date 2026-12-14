//! Cutting a shape by other shapes: how masks and track mattes are drawn.
//!
//! The display list has no clip to a path and no layer drawn aside, and
//! this crate draws through the display list alone, so a mask or a matte
//! changes the geometry instead. Every outline is flattened to straight
//! edges, and the plane is cut into horizontal bands at every end and every
//! crossing of an edge. Inside a band the edges run side by side without
//! crossing, so between two neighbours each outline holds the whole span or
//! none of it, and what the cutting outlines let through there is one
//! number, or, where a gradient shows, one number per stop of it, which a
//! gradient brush then runs between. The shape comes out as the trapezoids
//! it keeps, one path for each amount they are let through by.
//!
//! Shapes that may overlap are cut together as one picture
//! ([`Cutter::cut_stack`]), so what lets them through applies once, to
//! what they make together. A shape's few flat amounts are then laid over
//! each other rather than side by side ([`nested`]), so the edges where
//! they meet leave no seam.

use std::collections::{BTreeMap, HashMap};

use ljos::item::kurbo::{self, BezPath, PathEl, Point};

/// A filled outline as straight edges.
pub(crate) struct Outline {
    edges: Vec<Edge>,
    even_odd: bool,
}

#[derive(Clone, Copy)]
struct Edge {
    /// The upper end (`y0 < y1`; level edges bound no span and are left
    /// out).
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    /// +1 for an edge drawn downwards, -1 upwards.
    winding: i32,
    /// Which outline: 0 is the shape, `i + 1` the `i`th cutting outline.
    owner: usize,
}

impl Edge {
    fn x_at(&self, y: f64) -> f64 {
        // The ends exactly, so neighbouring bands meet at the same points.
        if y <= self.y0 {
            self.x0
        } else if y >= self.y1 {
            self.x1
        } else {
            self.x0 + (self.x1 - self.x0) * (y - self.y0) / (self.y1 - self.y0)
        }
    }
}

impl Outline {
    /// `path` filled even-odd or non-zero, its curves flattened to within
    /// `tolerance`. Every subpath is closed, as a fill closes it.
    pub(crate) fn new(path: &BezPath, even_odd: bool, tolerance: f64) -> Self {
        let mut edges = Vec::new();
        let mut push = |a: Point, b: Point| {
            if a.y == b.y || !(a.is_finite() && b.is_finite()) {
                return;
            }
            let (top, bottom, winding) = if a.y < b.y { (a, b, 1) } else { (b, a, -1) };
            edges.push(Edge {
                x0: top.x,
                y0: top.y,
                x1: bottom.x,
                y1: bottom.y,
                winding,
                owner: 0,
            });
        };
        let (mut start, mut last) = (None::<Point>, None::<Point>);
        kurbo::flatten(path.iter(), tolerance, |el| match el {
            PathEl::MoveTo(p) => {
                if let (Some(s), Some(l)) = (start, last) {
                    push(l, s);
                }
                (start, last) = (Some(p), Some(p));
            }
            PathEl::LineTo(p) => {
                if let Some(l) = last {
                    push(l, p);
                }
                last = Some(p);
            }
            PathEl::ClosePath => {
                if let (Some(s), Some(l)) = (start, last) {
                    push(l, s);
                }
                last = start;
            }
            // Flattening leaves only lines.
            PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
        });
        if let (Some(s), Some(l)) = (start, last) {
            push(l, s);
        }
        Outline { edges, even_odd }
    }
}

/// Cutting outlines made ready to cut many shapes: their edges in order
/// and where they cross each other, found once for every shape a layer
/// draws instead of once for each.
pub(crate) struct Cutter {
    /// Each outline's fill rule, even-odd or not.
    rules: Vec<bool>,
    /// Their edges by upper end, owners counted from 1.
    edges: Vec<Edge>,
    /// The tallest edge, so the edges beside a row are found by search.
    tallest: f64,
    /// Where two of them cross, in order, with the two that do: a shape
    /// that leaves either edge out has no band to split there.
    crossings: Vec<(f64, usize, usize)>,
}

impl Cutter {
    pub(crate) fn new(outlines: &[Outline]) -> Self {
        let mut edges: Vec<Edge> = outlines
            .iter()
            .enumerate()
            .flat_map(|(i, o)| o.edges.iter().map(move |e| Edge { owner: i + 1, ..*e }))
            .collect();
        edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        let mut crossings = Vec::new();
        for (i, a) in edges.iter().enumerate() {
            for (j, b) in edges.iter().enumerate().skip(i + 1) {
                if b.y0 >= a.y1 {
                    break;
                }
                if let Some(y) = crossing(a, b) {
                    crossings.push((y, i, j));
                }
            }
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        Cutter {
            rules: outlines.iter().map(|o| o.even_odd).collect(),
            tallest: edges.iter().map(|e| e.y1 - e.y0).fold(0.0, f64::max),
            edges,
            crossings,
        }
    }

    /// The parts of `shape` the outlines let through, as one path per
    /// amount (`0..=1`, in 255 steps), each to be filled non-zero.
    /// `through` is told which outlines hold a span, one flag per outline
    /// in order, and answers how much of the shape shows there.
    #[cfg(test)]
    pub(crate) fn cut(
        &self,
        shape: &Outline,
        through: &mut dyn FnMut(&[bool]) -> f64,
    ) -> Vec<(f64, BezPath)> {
        let mut through = |inside: &[bool], values: &mut Vec<f64>| {
            values.push(through(inside));
            None
        };
        self.cut_stack(&[(shape, 1.0)], &mut through)
            .pop()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(shown, path)| match shown {
                Shown::Flat(a) => Some((a, path)),
                Shown::Ramp(..) => None,
            })
            .collect()
    }

    /// A stack of shapes (bottom first, each with the least alpha it is
    /// drawn in) cut by the outlines as one picture: the parts of each
    /// shape, one path per amount its brush is to be multiplied by, in 255
    /// steps. `through` is told which outlines hold a span, one flag per
    /// outline in order, and pushes how much of the picture shows there:
    /// one value, or, answering `Some(ramp)`, one for each stop of a
    /// gradient that what shows follows there, which the caller names.
    ///
    /// Where `through` answers `m`, the stack drawn this way shows as the
    /// stack drawn whole and then faded by `m` once: the top shape is
    /// drawn at `m`, each one under it at `m · P / P'`, `P` being what the
    /// shapes above it let through as they are and `P'` as they are
    /// drawn. A shape wholly hidden by opaque shapes drawn whole keeps the
    /// amount it had beside them, so the edges of what hides it leave no
    /// seam; one nearly so (the stack at 98 %, say) is drawn at `m`, as it
    /// is, where that is off by less than the seam a cut would leave along
    /// those edges, two pieces meeting inside a pixel showing less of it
    /// than either. A single shape is drawn at `m`; so is every shape where `m`
    /// is `0` or `1`.
    pub(crate) fn cut_stack(
        &self,
        shapes: &[(&Outline, f64)],
        through: &mut Through<'_>,
    ) -> Vec<Vec<(Shown, BezPath)>> {
        let s = shapes.len();
        // Owners: 0 is no one, the outlines 1..=n, the shapes after them.
        let first_shape = self.rules.len() + 1;
        let mut shape_edges: Vec<Edge> = Vec::new();
        for (k, (shape, _)) in shapes.iter().enumerate() {
            shape_edges.extend(shape.edges.iter().map(|e| Edge {
                owner: first_shape + k,
                ..*e
            }));
        }
        if shape_edges.is_empty() {
            return vec![Vec::new(); s];
        }
        let rules: Vec<bool> = std::iter::once(false)
            .chain(self.rules.iter().copied())
            .chain(shapes.iter().map(|(o, _)| o.even_odd))
            .collect();
        let alphas: Vec<f64> = shapes.iter().map(|(_, a)| a.clamp(0.0, 1.0)).collect();
        let (top, bottom, right) = shape_edges.iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
            |(t, b, r), e| (t.min(e.y0), b.max(e.y1), r.max(e.x0).max(e.x1)),
        );
        // Only the shapes' rows matter, and only what lies left of their
        // right side: the winding of a span counts the edges before it.
        let near = |e: &Edge| e.y1 > top && e.y0 < bottom && e.x0.min(e.x1) <= right;
        shape_edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        let mut ys: Vec<f64> = Vec::new();
        crossings_among(&shape_edges, &mut ys);
        let from = self.edges.partition_point(|e| e.y0 < top - self.tallest);
        let to = self.edges.partition_point(|e| e.y0 < bottom);
        let mut kept = vec![false; self.edges.len()];
        let mut edges: Vec<Edge> = Vec::new();
        for (k, e) in self.edges.iter().enumerate().take(to).skip(from) {
            if near(e) {
                kept[k] = true;
                edges.push(*e);
            }
        }
        for a in &shape_edges {
            let lo = edges.partition_point(|e| e.y0 < a.y0 - self.tallest);
            for b in edges[lo..].iter().take_while(|b| b.y0 < a.y1) {
                ys.extend(crossing(a, b));
            }
        }
        let first = self.crossings.partition_point(|c| c.0 < top);
        ys.extend(
            self.crossings[first..]
                .iter()
                .take_while(|c| c.0 <= bottom)
                .filter(|&&(_, a, b)| kept[a] && kept[b])
                .map(|c| c.0),
        );
        edges.extend(shape_edges);
        edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        ys.extend(edges.iter().flat_map(|e| [e.y0, e.y1]));
        ys.retain(|y| (top..=bottom).contains(y));
        ys.sort_by(f64::total_cmp);
        ys.dedup();

        let mut kept: Vec<BTreeMap<Level, BezPath>> = vec![BTreeMap::new(); s];
        let mut ramps = Ramps::default();
        let mut active: Vec<usize> = Vec::new();
        let mut next = 0;
        let mut row: Vec<(f64, f64, usize)> = Vec::new();
        let mut winding = vec![0i32; rules.len()];
        let mut inside = vec![false; self.rules.len()];
        // Each shape's span left open: its left side and its amount,
        // never 0.
        let mut open: Vec<Option<(f64, f64, Level)>> = vec![None; s];
        // The shapes with a span open, and those holding the span, bottom
        // first: as many as are stacked at one point, so a crossing costs
        // that many, not one per shape.
        let mut lit: Vec<usize> = Vec::new();
        let mut holding: Vec<usize> = Vec::new();
        let mut fresh: Vec<(usize, Level)> = Vec::new();
        let (mut values, mut drawn, mut levels) = (Vec::new(), Vec::new(), Vec::new());
        for band in ys.windows(2) {
            let (ya, yb) = (band[0], band[1]);
            if yb <= ya {
                continue;
            }
            active.retain(|&k| edges[k].y1 > ya);
            while next < edges.len() && edges[next].y0 <= ya {
                if edges[next].y1 > ya {
                    active.push(next);
                }
                next += 1;
            }
            row.clear();
            row.extend(
                active
                    .iter()
                    .map(|&k| (edges[k].x_at(ya), edges[k].x_at(yb), k)),
            );
            // No two cross inside the band, so their middles order them.
            row.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
            winding.fill(0);
            for &k in &lit {
                open[k] = None;
            }
            lit.clear();
            holding.clear();
            for &(xa, xb, e) in &row {
                let e = &edges[e];
                let was = holds(&winding, &rules, e.owner);
                winding[e.owner] += e.winding;
                let now = holds(&winding, &rules, e.owner);
                if e.owner >= first_shape && was != now {
                    let k = e.owner - first_shape;
                    match holding.binary_search(&k) {
                        Ok(i) => {
                            holding.remove(i);
                        }
                        Err(i) => holding.insert(i, k),
                    }
                }
                fresh.clear();
                if !holding.is_empty() {
                    for (o, flag) in inside.iter_mut().enumerate() {
                        *flag = holds(&winding, &rules, o + 1);
                    }
                    values.clear();
                    let ramp = through(&inside, &mut values);
                    if values.is_empty() {
                        values.push(0.0);
                    }
                    for v in &mut values {
                        *v = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
                    }
                    // What the shapes above let through, as they are and
                    // as they are drawn (at each stop of a ramp).
                    let mut as_is = 1.0;
                    drawn.clear();
                    drawn.resize(values.len(), 1.0);
                    for &k in holding.iter().rev() {
                        levels.clear();
                        for (at, (&m, &d)) in values.iter().zip(&drawn).enumerate() {
                            levels.push(if d > 1e-6 {
                                let exact = m * as_is / d;
                                // Cut down to `exact` under what hides it,
                                // the shape leaves a seam along those
                                // shapes' edges up to `m (m - exact) / 4`
                                // deep; drawn at `m`, it shows through by
                                // `m (d - as_is)`. The lesser error wins.
                                if 4.0 * (d - as_is) <= m - exact {
                                    level(m)
                                } else {
                                    level(exact)
                                }
                            } else {
                                open[k].map_or(level(m), |(_, _, l)| ramps.at(l, ramp, at))
                            });
                        }
                        as_is *= 1.0 - alphas[k];
                        for (d, &l) in drawn.iter_mut().zip(&levels) {
                            *d *= 1.0 - alphas[k] * f64::from(l) / 255.0;
                        }
                        let was = open[k].map(|(_, _, l)| l);
                        fresh.push((k, ramps.level(ramp, &levels, was)));
                    }
                }
                let new = |k: usize| {
                    fresh
                        .iter()
                        .find(|f| f.0 == k)
                        .map_or(Level::Flat(0), |f| f.1)
                };
                for &k in lit.iter().chain(fresh.iter().map(|f| &f.0)) {
                    let amount = new(k);
                    if open[k].is_some_and(|(_, _, a)| a == amount) {
                        continue;
                    }
                    if let Some((la, lb, a)) = open[k].take()
                        && (la < xa || lb < xb)
                    {
                        let path = kept[k].entry(a).or_default();
                        path.move_to((la, ya));
                        path.line_to((xa, ya));
                        path.line_to((xb, yb));
                        path.line_to((lb, yb));
                        path.close_path();
                    }
                    if amount != Level::Flat(0) {
                        open[k] = Some((xa, xb, amount));
                    }
                }
                lit.retain(|&k| open[k].is_some());
                for &(k, _) in &fresh {
                    if open[k].is_some() && !lit.contains(&k) {
                        lit.push(k);
                    }
                }
            }
        }
        kept.into_iter()
            .map(|kept| {
                kept.into_iter()
                    .map(|(l, path)| (ramps.shown(l), path))
                    .collect()
            })
            .collect()
    }
}

/// What a cut asks of what lets a picture through: told which outlines
/// hold a span, it pushes how much shows there and names the gradient the
/// amounts are at the stops of, if it pushed one per stop.
pub(crate) type Through<'a> = dyn FnMut(&[bool], &mut Vec<f64>) -> Option<usize> + 'a;

/// How much of a piece shows: one amount, or one per stop of the gradient
/// ramp `through` named, each `0..=1`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shown {
    Flat(f64),
    Ramp(usize, Vec<f64>),
}

/// A span's amount in 255 steps: one, or the ramp's at each stop, by
/// where it is kept in [`Ramps`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Flat(u8),
    Ramp(u32),
}

/// The most ramps one cut keeps: every id a [`Level::Ramp`] can hold.
const MOST_RAMPS: usize = u32::MAX as usize;

/// The ramp amounts one cut has met, each kept once.
#[derive(Default)]
struct Ramps {
    all: Vec<(usize, Box<[u8]>)>,
    known: HashMap<(usize, Box<[u8]>), u32>,
}

impl Ramps {
    /// The level of `levels`, at the stops of `ramp` if there is one;
    /// `was`, the span's last, is looked at first, a ramp running on.
    fn level(&mut self, ramp: Option<usize>, levels: &[u8], was: Option<Level>) -> Level {
        let Some(ramp) = ramp.filter(|_| levels.iter().any(|&l| l != levels[0])) else {
            return Level::Flat(levels.first().copied().unwrap_or(0));
        };
        if let Some(Level::Ramp(id)) = was
            && self.all[id as usize].0 == ramp
            && *self.all[id as usize].1 == *levels
        {
            return Level::Ramp(id);
        }
        self.intern(ramp, levels, MOST_RAMPS)
    }

    /// `levels` at the stops of `ramp`, kept once among at most `most`.
    /// Past that a ramp has no id that names it alone, so it shows at its
    /// greatest amount, as a ramp read at a stop it lacks does.
    fn intern(&mut self, ramp: usize, levels: &[u8], most: usize) -> Level {
        let key = (ramp, Box::<[u8]>::from(levels));
        if let Some(&id) = self.known.get(&key) {
            return Level::Ramp(id);
        }
        let Some(id) = u32::try_from(self.all.len())
            .ok()
            .filter(|_| self.all.len() < most)
        else {
            return Level::Flat(levels.iter().copied().max().unwrap_or(0));
        };
        self.all.push(key.clone());
        self.known.insert(key, id);
        Level::Ramp(id)
    }

    /// What `level` is at stop `at` of `ramp`.
    fn at(&self, level: Level, ramp: Option<usize>, at: usize) -> u8 {
        match level {
            Level::Flat(l) => l,
            Level::Ramp(id) => {
                let (r, levels) = &self.all[id as usize];
                match levels.get(at) {
                    Some(&l) if Some(*r) == ramp => l,
                    _ => levels.iter().copied().max().unwrap_or(0),
                }
            }
        }
    }

    fn shown(&self, level: Level) -> Shown {
        let f = |l: u8| f64::from(l) / 255.0;
        match level {
            Level::Flat(l) => Shown::Flat(f(l)),
            Level::Ramp(id) => {
                let (ramp, levels) = &self.all[id as usize];
                Shown::Ramp(*ramp, levels.iter().map(|&l| f(l)).collect())
            }
        }
    }
}

/// The most flat amounts of one shape [`nested`] lays over each other.
pub(crate) const MOST_NESTED: usize = 8;

/// A shape's pieces (as [`Cutter::cut_stack`] gives them) laid over each
/// other rather than side by side: each flat amount's piece is drawn with
/// every piece of a greater amount, at what takes the amounts under it up
/// to its own. Two pieces side by side each cover part of a pixel on the
/// edge they share and leave it fainter than either, a seam; laid over
/// each other they cover it as one shape does. `alpha` is the alpha the
/// shape's brush paints with everywhere: over itself a brush adds less
/// than its amount where it is translucent. Ramps, a single amount and
/// more than [`MOST_NESTED`] amounts are left as they are.
pub(crate) fn nested(pieces: Vec<(Shown, BezPath)>, alpha: f64) -> Vec<(Shown, BezPath)> {
    let flats = pieces
        .iter()
        .filter(|(shown, _)| matches!(shown, Shown::Flat(_)))
        .count();
    if !(2..=MOST_NESTED).contains(&flats) {
        return pieces;
    }
    let (mut flat, rest): (Vec<_>, Vec<_>) = pieces
        .into_iter()
        .partition(|(shown, _)| matches!(shown, Shown::Flat(_)));
    let amount = |shown: &Shown| match shown {
        Shown::Flat(a) => *a,
        Shown::Ramp(..) => 0.0,
    };
    flat.sort_by(|a, b| amount(&a.0).total_cmp(&amount(&b.0)));
    let mut out = Vec::with_capacity(flat.len() + rest.len());
    let mut under = 0.0;
    for k in 0..flat.len() {
        let a = amount(&flat[k].0);
        // Over `under`, this much more makes `a`: the brush at `x` over
        // itself at `under` paints `x + under - alpha * x * under` of it.
        let room = 1.0 - alpha * under;
        if room <= 1e-9 {
            break;
        }
        let mut path = BezPath::new();
        for (_, piece) in &flat[k..] {
            path.extend(piece.iter());
        }
        out.push((Shown::Flat(((a - under) / room).clamp(0.0, 1.0)), path));
        under = a;
    }
    out.extend(rest);
    out
}

/// Where the edges of `sorted` (by upper end) cross each other.
fn crossings_among(sorted: &[Edge], ys: &mut Vec<f64>) {
    for (i, a) in sorted.iter().enumerate() {
        for b in sorted[i + 1..].iter().take_while(|b| b.y0 < a.y1) {
            ys.extend(crossing(a, b));
        }
    }
}

/// Whether outline `o` holds the span after the edges crossed so far.
fn holds(winding: &[i32], even_odd: &[bool], o: usize) -> bool {
    if even_odd[o] {
        winding[o] % 2 != 0
    } else {
        winding[o] != 0
    }
}

/// `v` in 255 steps.
fn level(v: f64) -> u8 {
    if v.is_nan() {
        0
    } else {
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

/// Where `a` and `b` cross strictly inside the rows they share.
fn crossing(a: &Edge, b: &Edge) -> Option<f64> {
    // Side by side, they cannot cross.
    if a.x0.max(a.x1) < b.x0.min(b.x1) || b.x0.max(b.x1) < a.x0.min(a.x1) {
        return None;
    }
    let (lo, hi) = (a.y0.max(b.y0), a.y1.min(b.y1));
    if hi <= lo {
        return None;
    }
    let (d_lo, d_hi) = (a.x_at(lo) - b.x_at(lo), a.x_at(hi) - b.x_at(hi));
    if d_lo * d_hi >= 0.0 {
        return None;
    }
    let y = lo + (hi - lo) * d_lo / (d_lo - d_hi);
    (y > lo && y < hi).then_some(y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos::item::kurbo::{Circle, Rect, Shape as _};

    fn area(pieces: &[(f64, BezPath)]) -> f64 {
        pieces.iter().map(|(_, p)| p.area().abs()).sum()
    }

    /// `shapes` cut by nothing, `m` of them let through.
    fn stack(shapes: &[(&Outline, f64)], m: f64) -> Vec<Vec<(f64, BezPath)>> {
        let mut through = |_: &[bool], values: &mut Vec<f64>| {
            values.push(m);
            None
        };
        Cutter::new(&[])
            .cut_stack(shapes, &mut through)
            .into_iter()
            .map(|pieces| {
                pieces
                    .into_iter()
                    .map(|(shown, path)| match shown {
                        Shown::Flat(a) => (a, path),
                        Shown::Ramp(..) => panic!("no ramp was named"),
                    })
                    .collect()
            })
            .collect()
    }

    fn outline(shape: impl kurbo::Shape) -> Outline {
        Outline::new(&shape.to_path(1e-3), false, 1e-3)
    }

    #[test]
    fn a_square_cut_by_a_square_keeps_their_overlap() {
        let shape = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let by = [outline(Rect::new(5.0, -5.0, 15.0, 5.0))];
        let pieces = Cutter::new(&by).cut(&shape, &mut |inside| f64::from(u8::from(inside[0])));
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].0, 1.0);
        assert!((area(&pieces) - 25.0).abs() < 1e-9, "{}", area(&pieces));
    }

    #[test]
    fn the_inverse_keeps_the_rest() {
        let shape = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let by = [outline(Circle::new((5.0, 5.0), 3.0))];
        let pieces = Cutter::new(&by).cut(&shape, &mut |inside| f64::from(u8::from(!inside[0])));
        let hole = std::f64::consts::PI * 9.0;
        assert!((area(&pieces) - (100.0 - hole)).abs() < 1e-2);
    }

    #[test]
    fn a_shape_keeps_one_path_per_amount() {
        // Two overlapping discs let a square through at a half each.
        let shape = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let by = [
            outline(Rect::new(0.0, 0.0, 6.0, 10.0)),
            outline(Rect::new(4.0, 0.0, 10.0, 10.0)),
        ];
        let pieces = Cutter::new(&by).cut(&shape, &mut |inside| {
            1.0 - inside
                .iter()
                .fold(1.0, |rest, &i| rest * if i { 0.5 } else { 1.0 })
        });
        let amounts: Vec<f64> = pieces.iter().map(|(a, _)| *a).collect();
        assert_eq!(amounts, [128.0 / 255.0, 191.0 / 255.0]);
        assert!((pieces[0].1.area().abs() - 80.0).abs() < 1e-9);
        assert!((pieces[1].1.area().abs() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn crossing_edges_split_the_band() {
        // A bow tie (two triangles meeting at the middle) cut by nothing
        // keeps both triangles and nothing between them.
        let mut tie = BezPath::new();
        tie.move_to((0.0, 0.0));
        tie.line_to((10.0, 10.0));
        tie.line_to((10.0, 0.0));
        tie.line_to((0.0, 10.0));
        tie.close_path();
        let pieces = Cutter::new(&[]).cut(&Outline::new(&tie, false, 1e-3), &mut |_| 1.0);
        assert!((area(&pieces) - 50.0).abs() < 1e-9, "{}", area(&pieces));
    }

    #[test]
    fn a_faded_stack_hides_what_is_under_its_top() {
        // An opaque square with another over its left half, both let
        // through at a half: the lower one is kept only where the upper
        // one is not, so the left half is the upper one's alone.
        let lower = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let upper = outline(Rect::new(0.0, 0.0, 5.0, 10.0));
        let pieces = stack(&[(&lower, 1.0), (&upper, 1.0)], 0.5);
        assert_eq!(pieces[0].len(), 1);
        assert_eq!(pieces[0][0].0, 128.0 / 255.0);
        assert!(
            (area(&pieces[0]) - 50.0).abs() < 1e-9,
            "{}",
            area(&pieces[0])
        );
        assert!(
            (area(&pieces[1]) - 50.0).abs() < 1e-9,
            "{}",
            area(&pieces[1])
        );
    }

    #[test]
    fn a_stack_under_a_translucent_top_is_drawn_fainter() {
        // Under a half opaque top let through at a half, the lower shape
        // is drawn at 0.5 * 0.5 / (1 - 0.25) = 1/3 where it is covered.
        let lower = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let upper = outline(Rect::new(0.0, 0.0, 5.0, 10.0));
        let pieces = stack(&[(&lower, 1.0), (&upper, 0.5)], 0.5);
        let amounts: Vec<f64> = pieces[0].iter().map(|(a, _)| *a).collect();
        assert_eq!(amounts, [85.0 / 255.0, 128.0 / 255.0]);
    }

    #[test]
    fn a_nearly_opaque_stack_keeps_what_is_under_its_top_whole() {
        // At 98 % the lower square cut away under the upper one would
        // leave a seam along the upper one's edge up to 0.98² / 4 deep,
        // where drawn whole it shows through by only 0.98 · 0.02: it is
        // kept whole, one piece at 0.98.
        let lower = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let upper = outline(Rect::new(0.0, 0.0, 5.0, 10.0));
        let pieces = stack(&[(&lower, 1.0), (&upper, 1.0)], 0.98);
        assert_eq!(pieces[0].len(), 1);
        assert_eq!(pieces[0][0].0, 250.0 / 255.0);
        assert!(
            (area(&pieces[0]) - 100.0).abs() < 1e-9,
            "{}",
            area(&pieces[0])
        );
        // At 80 % either way is off by 0.16 at worst; the cut is kept.
        let pieces = stack(&[(&lower, 1.0), (&upper, 1.0)], 0.79);
        assert!(
            (area(&pieces[0]) - 50.0).abs() < 1e-9,
            "{}",
            area(&pieces[0])
        );
    }

    #[test]
    fn a_stack_let_wholly_through_is_not_cut() {
        // Where everything shows, a hidden shape keeps the amount it has
        // beside what hides it: whole, with no seam along the top's edge.
        let lower = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let upper = outline(Rect::new(0.0, 0.0, 5.0, 10.0));
        let pieces = stack(&[(&lower, 1.0), (&upper, 1.0)], 1.0);
        assert_eq!(pieces[0].len(), 1);
        assert!(
            (area(&pieces[0]) - 100.0).abs() < 1e-9,
            "{}",
            area(&pieces[0])
        );
    }

    #[test]
    fn a_ramp_is_kept_by_its_amount_at_each_stop() {
        // A square let through by a ramp of three stops where an outline
        // holds it, and at a half elsewhere: two pieces, the ramp's with
        // its amounts in 255 steps, and a ramp the same at every stop
        // comes out flat.
        let shape = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let by = [outline(Rect::new(0.0, 0.0, 4.0, 10.0))];
        let mut through = |inside: &[bool], values: &mut Vec<f64>| {
            if inside[0] {
                values.extend([0.0, 0.5, 1.0]);
                Some(7)
            } else {
                values.extend([0.5, 0.5, 0.5]);
                Some(7)
            }
        };
        let pieces = Cutter::new(&by).cut_stack(&[(&shape, 1.0)], &mut through);
        let shown: Vec<&Shown> = pieces[0].iter().map(|(s, _)| s).collect();
        assert_eq!(
            shown,
            [
                &Shown::Flat(128.0 / 255.0),
                &Shown::Ramp(7, vec![0.0, 128.0 / 255.0, 1.0]),
            ]
        );
        assert!((pieces[0][1].1.area().abs() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn a_ramp_past_the_most_kept_shows_at_its_greatest_amount() {
        // With room for one ramp, a second neither takes the first's id
        // nor overruns: it comes out flat at its greatest amount, and the
        // first still reads as itself.
        let mut ramps = Ramps::default();
        let first = ramps.intern(7, &[0, 128, 255], 1);
        let second = ramps.intern(7, &[10, 20, 30], 1);
        assert_eq!(first, Level::Ramp(0));
        assert_eq!(second, Level::Flat(30));
        assert_eq!(ramps.intern(7, &[0, 128, 255], 1), Level::Ramp(0));
        assert_eq!(
            ramps.shown(first),
            Shown::Ramp(7, vec![0.0, 128.0 / 255.0, 1.0])
        );
        assert_eq!(ramps.shown(second), Shown::Flat(30.0 / 255.0));
    }

    #[test]
    fn flat_pieces_are_laid_over_each_other() {
        // A quarter at a half and the rest whole: the whole square at a
        // half, and over it the rest at what takes a half to one.
        let quarter = Rect::new(0.0, 0.0, 5.0, 5.0).to_path(1e-3);
        let mut rest = Rect::new(5.0, 0.0, 10.0, 10.0).to_path(1e-3);
        rest.extend(Rect::new(0.0, 5.0, 5.0, 10.0).to_path(1e-3));
        let out = nested(
            vec![(Shown::Flat(1.0), rest), (Shown::Flat(0.5), quarter)],
            1.0,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].0, Shown::Flat(0.5));
        assert!((out[0].1.area().abs() - 100.0).abs() < 1e-9);
        assert_eq!(out[1].0, Shown::Flat(1.0));
        assert!((out[1].1.area().abs() - 75.0).abs() < 1e-9);
        // Over a half, a half more makes three quarters.
        let halves = || {
            vec![
                (
                    Shown::Flat(0.75),
                    Rect::new(0.0, 0.0, 1.0, 1.0).to_path(1e-3),
                ),
                (
                    Shown::Flat(0.5),
                    Rect::new(1.0, 0.0, 2.0, 1.0).to_path(1e-3),
                ),
            ]
        };
        assert_eq!(nested(halves(), 1.0)[1].0, Shown::Flat(0.5));
        // A brush at a half over itself at a half paints three quarters
        // of a half: a third more takes it to three quarters of it.
        let Shown::Flat(x) = nested(halves(), 0.5)[1].0 else {
            panic!("a flat amount");
        };
        assert!((x - 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn even_odd_leaves_the_hole() {
        let mut ring = Rect::new(0.0, 0.0, 10.0, 10.0).to_path(1e-3);
        ring.extend(Rect::new(2.0, 2.0, 8.0, 8.0).to_path(1e-3));
        let pieces = Cutter::new(&[]).cut(&Outline::new(&ring, true, 1e-3), &mut |_| 1.0);
        assert!((area(&pieces) - 64.0).abs() < 1e-9);
    }

    #[test]
    fn one_cutter_cuts_many_shapes_alike() {
        // A ring (even-odd) and a bow tie cut, once ready, two squares:
        // each the same as by a cutter of its own.
        let mut ring = Rect::new(0.0, 0.0, 10.0, 10.0).to_path(1e-3);
        ring.extend(Rect::new(2.0, 2.0, 8.0, 8.0).to_path(1e-3));
        let mut tie = BezPath::new();
        tie.move_to((0.0, 0.0));
        tie.line_to((10.0, 10.0));
        tie.line_to((10.0, 0.0));
        tie.line_to((0.0, 10.0));
        tie.close_path();
        let by = || {
            [
                Outline::new(&ring, true, 1e-3),
                Outline::new(&tie, false, 1e-3),
            ]
        };
        let both = |inside: &[bool]| f64::from(u8::from(inside[0] && inside[1]));
        let cutter = Cutter::new(&by());
        for square in [
            Rect::new(-1.0, -1.0, 5.0, 5.0),
            Rect::new(4.0, 3.0, 11.0, 12.0),
        ] {
            let shape = outline(square);
            let shared = cutter.cut(&shape, &mut |i| both(i));
            let own = Cutter::new(&by()).cut(&shape, &mut |i| both(i));
            assert!((area(&shared) - area(&own)).abs() < 1e-9);
            assert!(area(&shared) > 0.0);
        }
    }

    #[test]
    fn what_lies_right_of_a_shape_is_left_out_and_what_lies_left_counts() {
        let shape = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        // A square wholly to the right holds none of the shape; one that
        // reaches across it from the left holds the part it covers.
        let by = [
            outline(Rect::new(20.0, 0.0, 30.0, 10.0)),
            outline(Rect::new(-10.0, 0.0, 4.0, 10.0)),
        ];
        let pieces = Cutter::new(&by).cut(&shape, &mut |inside| {
            f64::from(u8::from(inside[0] || inside[1]))
        });
        assert!((area(&pieces) - 40.0).abs() < 1e-9, "{}", area(&pieces));
    }

    #[test]
    fn where_edges_right_of_a_shape_cross_does_not_split_it() {
        // A bow tie wholly right of a square crosses itself halfway down;
        // the square, held by nothing there, stays one band.
        let shape = outline(Rect::new(0.0, 0.0, 10.0, 10.0));
        let mut tie = BezPath::new();
        tie.move_to((20.0, 0.0));
        tie.line_to((30.0, 10.0));
        tie.line_to((30.0, 0.0));
        tie.line_to((20.0, 10.0));
        tie.close_path();
        let pieces = Cutter::new(&[Outline::new(&tie, false, 1e-3)]).cut(&shape, &mut |_| 1.0);
        let bands = pieces
            .iter()
            .flat_map(|(_, p)| p.elements())
            .filter(|el| matches!(el, PathEl::MoveTo(_)))
            .count();
        assert_eq!(bands, 1);
        assert!((area(&pieces) - 100.0).abs() < 1e-9, "{}", area(&pieces));
    }
}
