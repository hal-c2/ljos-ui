//! The shape items that reshape the outlines before them rather than add
//! one: offset path, pucker and bloat, zig-zag, rounded corners and merge
//! paths. Each works in the coordinates of the group it sits in, so a
//! radius or an amount is measured as the file's author saw it, and the
//! shapes of nested groups are brought there first.
//!
//! The vertex walks (pucker and bloat, rounded corners, zig-zag) follow
//! the format's documentation and lottie-web; an offset is the edge of a
//! stroke twice as wide, and a merge is a boolean of the flattened
//! outlines.
//!
//! The merge keeps a boolean of its own rather than the cutter masks and
//! mattes use: that one gives a region back as trapezoid bands, not as an
//! outline, so a stroke after a merge would trace every band's edge.

use std::collections::{HashMap, HashSet};

use ljos::item::kurbo::{
    self, Affine, BezPath, Cap, CubicBez, Join, ParamCurve, ParamCurveArclen, ParamCurveDeriv,
    PathEl, Point, Shape as _, Stroke, StrokeOpts, Vec2,
};

use crate::model::Modifier;
use crate::render::{Piece, TOLERANCE, invert, mean_scale};

/// How far a rounded corner's handles reach towards the corner it
/// replaces, as a share of the way there: a quarter circle's.
const ROUND_CORNER: f64 = 0.5519;

/// The most straight edges a merge cuts against each other. Past this,
/// the shapes are kept as they are rather than spending a frame's time.
const MAX_MERGE_EDGES: usize = 4096;

/// The most points where edges cross that a merge cuts at, and the most
/// edge visits its classification of the cut pieces may take: crossing
/// edges multiply the pieces, so the input's edges alone bound neither.
const MAX_MERGE_CUTS: usize = 1 << 14;
const MAX_MERGE_VISITS: usize = 1 << 27;

/// The most points one zig-zag makes of an outline. A zig-zag reshapes
/// the zig-zag before it, so without a bound on what each makes a chain
/// of them multiplies the points; past it the ridges thin out, down to
/// none, the points themselves still moved.
const MAX_ZIG_ZAG_POINTS: usize = 1 << 16;

/// Applies `modifier` to `pieces`, the shapes before it, in the group
/// whose coordinates `m` maps to the frame's.
/// A merge is not one of them: see [`merge`].
pub(crate) fn apply(modifier: &Modifier, t: f64, m: Affine, pieces: &mut [Piece]) {
    match modifier {
        Modifier::PuckerBloat(amount) => {
            let a = amount.num(t, 0, 0.0) / 100.0;
            if a != 0.0 && a.is_finite() {
                each(pieces, m, |path| by_contour(path, |c| pucker_bloat(c, a)));
            }
        }
        Modifier::RoundCorners(radius) => {
            let r = radius.num(t, 0, 0.0);
            if r > 0.0 && r.is_finite() {
                each(pieces, m, |path| by_contour(path, |c| round_corners(c, r)));
            }
        }
        Modifier::ZigZag { size, ridges, kind } => {
            let s = size.num(t, 0, 0.0);
            let r = ridges.num(t, 0, 0.0).round();
            // The count sizes the path: bounded like a polystar's.
            let r = if r.is_finite() {
                r.clamp(0.0, 1000.0)
            } else {
                0.0
            } as usize;
            let smooth = kind.num(t, 0, 1.0).round() == 2.0;
            if s != 0.0 && s.is_finite() {
                each(pieces, m, |path| {
                    by_contour(path, |c| zig_zag(c, s, r, smooth))
                });
            }
        }
        Modifier::Offset {
            amount,
            join,
            miter,
        } => {
            let a = amount.num(t, 0, 0.0);
            let ml = miter.num(t, 0, 4.0);
            if a != 0.0 && a.is_finite() {
                each(pieces, m, |path| offset(path, a, *join, ml, m));
            }
        }
        Modifier::Merge(_) => {}
    }
}

/// The flattening tolerance in the coordinates `m` maps to the frame's.
fn tolerance_in(m: Affine) -> f64 {
    let scale = mean_scale(m);
    if scale > 0.0 {
        (TOLERANCE / scale).clamp(1e-4, 1e3)
    } else {
        TOLERANCE
    }
}

/// Replaces each piece's path by `f` of it in the group's coordinates.
/// A group drawn flat (a zero scale) shows nothing to reshape.
fn each(pieces: &mut [Piece], m: Affine, mut f: impl FnMut(&BezPath) -> BezPath) {
    let Some(inverse) = invert(m) else {
        return;
    };
    for piece in pieces {
        if piece.path.is_empty() {
            continue;
        }
        let path = if piece.map == m {
            f(&piece.path)
        } else {
            let mut local = piece.path.clone();
            local.apply_affine(inverse * piece.map);
            f(&local)
        };
        piece.path = path;
        piece.map = m;
    }
}

/// One point of an outline with its handles, all three absolute: a handle
/// on its point is no handle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Vertex {
    p: Point,
    i: Point,
    o: Point,
}

impl Vertex {
    fn at(p: Point) -> Self {
        Vertex { p, i: p, o: p }
    }

    fn is_corner(&self) -> bool {
        self.i == self.p && self.o == self.p
    }
}

/// One subpath as the format writes a shape: its vertices, and whether
/// the last joins the first.
#[derive(Clone, Debug, Default, PartialEq)]
struct Contour {
    closed: bool,
    v: Vec<Vertex>,
}

impl Contour {
    fn segment(&self, k: usize) -> CubicBez {
        let (a, b) = (self.v[k], self.v[(k + 1) % self.v.len()]);
        CubicBez::new(a.p, a.o, b.i, b.p)
    }
}

/// The subpaths of `path` as vertices. A closing segment that ends on the
/// first point is the first point's way in, not a point of its own.
fn contours(path: &BezPath) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    let mut open = false;
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                out.push(Contour {
                    closed: false,
                    v: vec![Vertex::at(p)],
                });
                open = true;
            }
            PathEl::LineTo(p) if open => {
                if let Some(c) = out.last_mut() {
                    c.v.push(Vertex::at(p));
                }
            }
            PathEl::QuadTo(q, p) if open => {
                if let Some(c) = out.last_mut()
                    && let Some(last) = c.v.last_mut()
                {
                    let s = last.p;
                    last.o = s + (q - s) * (2.0 / 3.0);
                    c.v.push(Vertex {
                        p,
                        i: p + (q - p) * (2.0 / 3.0),
                        o: p,
                    });
                }
            }
            PathEl::CurveTo(c1, c2, p) if open => {
                if let Some(c) = out.last_mut()
                    && let Some(last) = c.v.last_mut()
                {
                    last.o = c1;
                    c.v.push(Vertex { p, i: c2, o: p });
                }
            }
            PathEl::ClosePath if open => {
                if let Some(c) = out.last_mut() {
                    c.closed = true;
                    if c.v.len() > 1
                        && let (Some(first), Some(last)) = (c.v.first(), c.v.last())
                        && (first.p - last.p).hypot() < 1e-9
                    {
                        let i = last.i;
                        c.v.pop();
                        c.v[0].i = i;
                    }
                }
                open = false;
            }
            _ => {}
        }
    }
    out
}

fn to_path(contours: &[Contour]) -> BezPath {
    let mut path = BezPath::new();
    let seg = |path: &mut BezPath, a: &Vertex, b: &Vertex| {
        if a.o == a.p && b.i == b.p {
            path.line_to(b.p);
        } else {
            path.curve_to(a.o, b.i, b.p);
        }
    };
    for c in contours {
        let Some(first) = c.v.first() else {
            continue;
        };
        path.move_to(first.p);
        for w in c.v.windows(2) {
            seg(&mut path, &w[0], &w[1]);
        }
        if c.closed {
            if let Some(last) = c.v.last()
                && c.v.len() > 1
            {
                seg(&mut path, last, first);
            }
            path.close_path();
        }
    }
    path
}

fn by_contour(path: &BezPath, mut f: impl FnMut(&Contour) -> Contour) -> BezPath {
    let out: Vec<Contour> = contours(path).iter().map(&mut f).collect();
    to_path(&out)
}

/// Pulls the points towards the centre of the outline and pushes their
/// handles away from it as far (a pucker, `a` below 0, the other way):
/// the sides of a bloated square bulge out between corners drawn in.
fn pucker_bloat(c: &Contour, a: f64) -> Contour {
    if c.v.is_empty() {
        return c.clone();
    }
    let sum = c.v.iter().fold(Vec2::ZERO, |s, v| s + v.p.to_vec2());
    let centre = (sum / c.v.len() as f64).to_point();
    let towards = |p: Point, by: f64| p + (centre - p) * by;
    Contour {
        closed: c.closed,
        v: c.v
            .iter()
            .map(|v| Vertex {
                p: towards(v.p, a),
                i: towards(v.i, -a),
                o: towards(v.o, -a),
            })
            .collect(),
    }
}

/// Replaces each sharp corner (a point with no handles) by two points `r`
/// along its sides, at most halfway, joined by a quarter-circle-like
/// curve. An open outline's ends stay.
fn round_corners(c: &Contour, r: f64) -> Contour {
    let n = c.v.len();
    let mut v = Vec::with_capacity(n * 2);
    let towards = |from: Point, to: Point| {
        let d = (to - from).hypot();
        if d > 0.0 {
            from + (to - from) * (r.min(d / 2.0) / d)
        } else {
            from
        }
    };
    for (k, cur) in c.v.iter().enumerate() {
        if !cur.is_corner() || (!c.closed && (k == 0 || k == n - 1)) {
            v.push(*cur);
            continue;
        }
        let prev = c.v[(k + n - 1) % n].p;
        let next = c.v[(k + 1) % n].p;
        let a = towards(cur.p, prev);
        v.push(Vertex {
            p: a,
            i: a,
            o: a + (cur.p - a) * ROUND_CORNER,
        });
        let b = towards(cur.p, next);
        v.push(Vertex {
            p: b,
            i: b + (cur.p - b) * ROUND_CORNER,
            o: b,
        });
    }
    Contour {
        closed: c.closed,
        v,
    }
}

/// How close a zig-zag's even steps come to even, in the outline's units.
const ARCLEN_ACCURACY: f64 = 1e-3;

/// Ridges `size` high along the outline, `ridges` of them in each segment
/// between two points, the points themselves the ridges between: every
/// point is moved across the outline, to one side and then the other.
/// Smooth ridges get handles along the outline half as long as the step
/// between them. An open outline's ends stay where they are, as in
/// ThorVG, but count in the alternation.
fn zig_zag(c: &Contour, size: f64, ridges: usize, smooth: bool) -> Contour {
    let n = c.v.len();
    let segments = if c.closed { n } else { n.saturating_sub(1) };
    if segments == 0 {
        return c.clone();
    }
    let ridges = ridges.min((MAX_ZIG_ZAG_POINTS / segments).saturating_sub(1));
    let parts = (ridges + 1) as f64;
    let chord = |k: usize| (c.v[(k + 1) % n].p - c.v[k].p).hypot();
    let unit = |d: Vec2| {
        let l = d.hypot();
        if l > 0.0 { d / l } else { Vec2::ZERO }
    };
    let mut out = Vec::with_capacity(segments * (ridges + 1) + 1);
    let mut dir = 1.0;
    // Where a ridge point goes: `size` across the outline's direction `d`.
    let ridge = |p: Point, d: Vec2, dir: f64, back: f64, ahead: f64| {
        let d = unit(d);
        let q = p + Vec2::new(-d.y, d.x) * (size * dir);
        if smooth {
            Vertex {
                p: q,
                i: q - d * back,
                o: q + d * ahead,
            }
        } else {
            Vertex::at(q)
        }
    };
    for k in 0..segments {
        let seg = c.segment(k);
        // The segment's first point, moved across the bisector of the
        // directions in and out of it.
        let ahead = tangent(&seg, 0.0);
        let at_end = !c.closed && k == 0;
        if at_end {
            out.push(Vertex::at(c.v[0].p));
        } else {
            let prev = c.segment((k + n - 1) % n);
            let d = unit(tangent(&prev, 1.0)) + unit(ahead);
            let d = if d.hypot() > 1e-9 { d } else { ahead };
            let back = chord((k + n - 1) % n) / (2.0 * parts);
            out.push(ridge(seg.p0, d, dir, back, chord(k) / (2.0 * parts)));
        }
        dir = -dir;
        let h = chord(k) / (2.0 * parts);
        // Even steps along the outline, not along the curve's parameter: a
        // straight side is a cubic with its handles on its ends, and its
        // parameter crowds the ridges towards them.
        let length = seg.arclen(ARCLEN_ACCURACY);
        for j in 1..=ridges {
            let s = seg.inv_arclen(length * j as f64 / parts, ARCLEN_ACCURACY);
            out.push(ridge(seg.eval(s), tangent(&seg, s), dir, h, h));
            dir = -dir;
        }
    }
    if !c.closed
        && let Some(last) = c.v.last()
    {
        out.push(Vertex::at(last.p));
    }
    Contour {
        closed: c.closed,
        v: out,
    }
}

/// The direction of `seg` at `s`, its chord where the curve stands still.
fn tangent(seg: &CubicBez, s: f64) -> Vec2 {
    let d = seg.deriv().eval(s).to_vec2();
    if d.hypot() > 1e-9 { d } else { seg.p3 - seg.p0 }
}

/// Grows each closed subpath by `a` (shrinks it, below 0), its corners
/// joined as `join` says, and an open one into the outline around it. A
/// subpath turning the other way from the largest is a hole in it, which
/// grows the region by shrinking, as lottie-web and ThorVG offset each
/// point along its own outline's normal. `m` maps the path's coordinates
/// to the frame's.
/// A stroke `2|a|` wide covers a band `|a|` either side of the outline, so
/// the shape with that band added is the grown one and the shape less
/// the band the shrunk one. The stroke's own edges cannot stand in: they
/// turn a corner's inner side through the corner itself.
fn offset(path: &BezPath, a: f64, join: u8, miter: f64, m: Affine) -> BezPath {
    let tolerance = tolerance_in(m);
    let join_kind = match join {
        2 => Join::Round,
        3 => Join::Bevel,
        _ => Join::Miter,
    };
    // An open path's ends are where the outline turns round, joined as
    // its corners are: round for a round join, straight across otherwise.
    let cap = if join_kind == Join::Round {
        Cap::Round
    } else {
        Cap::Butt
    };
    let style = Stroke::new(2.0 * a.abs())
        .with_join(join_kind)
        .with_miter_limit(miter.max(1.0))
        .with_caps(cap);
    let subs = subpaths(path);
    let is_closed = |sub: &BezPath| sub.elements().last() == Some(&PathEl::ClosePath);
    let outer = subs
        .iter()
        .filter(|sub| is_closed(sub))
        .map(|sub| sub.area())
        .max_by(|x, y| x.abs().total_cmp(&y.abs()))
        .unwrap_or(0.0)
        .signum();
    let mut out = BezPath::new();
    for sub in subs {
        let closed = is_closed(&sub);
        let a = if closed && sub.area().signum() == -outer {
            -a
        } else {
            a
        };
        let band = kurbo::stroke(sub.iter(), &style, &StrokeOpts::default(), tolerance);
        let edge = if !closed {
            boolean(std::slice::from_ref(&band), 2, m)
        } else {
            boolean(&[sub.clone(), band.clone()], if a > 0.0 { 2 } else { 3 }, m)
        };
        let Some(mut edge) = edge else {
            // Too many edges to cut in a frame: the band filled as it is
            // covers the right region for a grown or open shape.
            if !closed || a > 0.0 {
                out.extend(band.iter());
                if closed {
                    out.extend(sub.iter());
                }
            } else {
                out.extend(sub.iter());
            }
            continue;
        };
        // Keep the way round the shape went, for a trim or a fill that
        // counts windings after it.
        if closed && edge.area().signum() != sub.area().signum() {
            edge = edge.reverse_subpaths();
        }
        out.extend(edge.iter());
    }
    out
}

fn subpaths(path: &BezPath) -> Vec<BezPath> {
    let mut out: Vec<BezPath> = Vec::new();
    for el in path.elements() {
        if let PathEl::MoveTo(_) = el {
            out.push(BezPath::new());
        }
        if let Some(p) = out.last_mut() {
            p.push(*el);
        }
    }
    out
}

/// The one outline a merge makes of `pieces`, the shapes before it, in the
/// group whose coordinates `m` maps to the frame's: 1 keeps every outline,
/// 2 their union, 3 the first less the others, 4 what they all cover, 5
/// what an odd number of them covers. The pieces stay as they are, for
/// the styles before the merge.
pub(crate) fn merge(mode: u8, m: Affine, pieces: &[&Piece]) -> Piece {
    // A flat group has no coordinates of its own: the frame's do.
    let (map, inverse) = match invert(m) {
        Some(inverse) => (m, inverse),
        None => (Affine::IDENTITY, Affine::IDENTITY),
    };
    let operands: Vec<BezPath> = pieces
        .iter()
        .map(|p| {
            let mut path = p.path.clone();
            path.apply_affine(inverse * p.map);
            path
        })
        .collect();
    let path = match mode {
        2..=5 => boolean(&operands, mode, map).unwrap_or_else(|| concat(&operands)),
        _ => concat(&operands),
    };
    Piece {
        path,
        map,
        taken: None,
        painted: false,
    }
}

fn concat(paths: &[BezPath]) -> BezPath {
    let mut out = BezPath::new();
    for p in paths {
        out.extend(p.iter());
    }
    out
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    a: Point,
    b: Point,
}

/// The outline of the region `mode` makes of the operands' non-zero
/// insides, as straight edges: every edge is cut where another crosses
/// it, and kept where the region is on one side of it only, turned so the
/// region is on the same side of every kept edge. `None` when there is
/// too much to cut in a frame.
///
/// The operands are in the coordinates `m` maps to the frame's, and are
/// cut in the frame's: there a side's probes, a fraction of a pixel off
/// it, land inside whatever is drawn at least that wide, however unevenly
/// a group scales.
fn boolean(operands: &[BezPath], mode: u8, m: Affine) -> Option<BezPath> {
    let (to_frame, back) = match invert(m) {
        Some(inverse) => (m, inverse),
        None => (Affine::IDENTITY, Affine::IDENTITY),
    };
    let mut edges = Vec::new();
    // Each operand's edges, which `flat_edges` pushes one after another.
    let mut spans = Vec::with_capacity(operands.len());
    for path in operands {
        let start = edges.len();
        let mut path = path.clone();
        path.apply_affine(to_frame);
        flat_edges(&path, TOLERANCE, &mut edges);
        if edges.len() > MAX_MERGE_EDGES {
            return None;
        }
        spans.push(start..edges.len());
    }
    let pieces = split(&edges)?;
    // Each piece's two probes visit every edge once between them.
    if pieces.len().saturating_mul(2 * edges.len()) > MAX_MERGE_VISITS {
        return None;
    }
    let inside = |q: Point| {
        let count = spans.len();
        let mut ins = spans
            .iter()
            .map(|span| winding(&edges[span.clone()], q) != 0);
        match mode {
            2 => ins.any(|i| i),
            3 => ins.next().unwrap_or(false) && !ins.any(|i| i),
            4 => count > 0 && ins.all(|i| i),
            _ => ins.filter(|&i| i).count() % 2 == 1,
        }
    };
    let eps = TOLERANCE * 0.01;
    let mut kept: Vec<(Point, Point)> = Vec::new();
    for (a, b) in pieces {
        let d = b - a;
        let l = d.hypot();
        if l <= 0.0 {
            continue;
        }
        let mid = a.midpoint(b);
        let across = Vec2::new(-d.y, d.x) * (eps / l);
        match (inside(mid + across), inside(mid - across)) {
            (true, false) => kept.push((a, b)),
            (false, true) => kept.push((b, a)),
            _ => {}
        }
    }
    let mut out = chain(&kept);
    out.apply_affine(back);
    Some(out)
}

/// The straight edges of `path` flattened, each subpath closed.
fn flat_edges(path: &BezPath, tolerance: f64, edges: &mut Vec<Edge>) {
    let mut start: Option<Point> = None;
    let mut last: Option<Point> = None;
    let close = |from: Option<Point>, to: Option<Point>, edges: &mut Vec<Edge>| {
        if let (Some(a), Some(b)) = (from, to)
            && a != b
        {
            edges.push(Edge { a, b });
        }
    };
    kurbo::flatten(path.iter(), tolerance, |el| match el {
        PathEl::MoveTo(p) => {
            close(last, start, edges);
            start = Some(p);
            last = Some(p);
        }
        PathEl::LineTo(p) => {
            close(last, Some(p), edges);
            last = Some(p);
        }
        PathEl::ClosePath => {
            close(last, start, edges);
            last = start;
        }
        _ => {}
    });
    close(last, start, edges);
}

/// How many times `edges`, one operand's, wind round `q`.
fn winding(edges: &[Edge], q: Point) -> i32 {
    let mut w = 0;
    for e in edges {
        let side = (e.b - e.a).cross(q - e.a);
        if e.a.y <= q.y {
            if e.b.y > q.y && side > 0.0 {
                w += 1;
            }
        } else if e.b.y <= q.y && side < 0.0 {
            w -= 1;
        }
    }
    w
}

/// The edges cut at every crossing and at every point of another edge
/// that lies on them, each piece once. `None` past `MAX_MERGE_CUTS`.
fn split(edges: &[Edge]) -> Option<Vec<(Point, Point)>> {
    let mut cuts: Vec<Vec<(f64, Point)>> = vec![Vec::new(); edges.len()];
    let mut made = 0;
    for (i, e) in edges.iter().enumerate() {
        for (j, f) in edges.iter().enumerate().skip(i + 1) {
            if boxes_meet(e, f) {
                made += cross(e, f, &mut cuts, i, j);
            }
        }
        if made > MAX_MERGE_CUTS {
            return None;
        }
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (k, e) in edges.iter().enumerate() {
        let list = &mut cuts[k];
        list.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = e.a;
        for &(_, p) in list.iter().chain(std::iter::once(&(1.0, e.b))) {
            if p == from {
                continue;
            }
            let (ka, kb) = (key(from), key(p));
            let pair = if ka <= kb { (ka, kb) } else { (kb, ka) };
            if seen.insert(pair) {
                out.push((from, p));
            }
            from = p;
        }
    }
    Some(out)
}

fn boxes_meet(e: &Edge, f: &Edge) -> bool {
    e.a.x.min(e.b.x) <= f.a.x.max(f.b.x)
        && f.a.x.min(f.b.x) <= e.a.x.max(e.b.x)
        && e.a.y.min(e.b.y) <= f.a.y.max(f.b.y)
        && f.a.y.min(f.b.y) <= e.a.y.max(e.b.y)
}

/// Records where edges `e` (number `i`) and `f` (`j`) cut each other. A
/// crossing at an end of one is that end itself, so both edges share the
/// very same point. Returns how many cuts it made.
fn cross(e: &Edge, f: &Edge, cuts: &mut [Vec<(f64, Point)>], i: usize, j: usize) -> usize {
    const EPS: f64 = 1e-9;
    let mut made = 0;
    let (r, s) = (e.b - e.a, f.b - f.a);
    let denom = r.cross(s);
    let qp = f.a - e.a;
    let (rl, sl) = (r.hypot(), s.hypot());
    if rl == 0.0 || sl == 0.0 {
        return made;
    }
    if denom.abs() > 1e-12 * rl * sl {
        let t = qp.cross(s) / denom;
        let u = qp.cross(r) / denom;
        if !(-EPS..=1.0 + EPS).contains(&t) || !(-EPS..=1.0 + EPS).contains(&u) {
            return made;
        }
        let p = if u <= EPS {
            f.a
        } else if u >= 1.0 - EPS {
            f.b
        } else if t <= EPS {
            e.a
        } else if t >= 1.0 - EPS {
            e.b
        } else {
            e.a + r * t
        };
        if t > EPS && t < 1.0 - EPS {
            cuts[i].push((t, p));
            made += 1;
        }
        if u > EPS && u < 1.0 - EPS {
            cuts[j].push((u, p));
            made += 1;
        }
        return made;
    }
    // Parallel: where they lie along each other, each is cut at the
    // other's ends.
    if (qp.cross(r) / rl).abs() > 1e-9 * (1.0 + rl) {
        return made;
    }
    for p in [f.a, f.b] {
        let t = (p - e.a).dot(r) / (rl * rl);
        if t > EPS && t < 1.0 - EPS {
            cuts[i].push((t, p));
            made += 1;
        }
    }
    for p in [e.a, e.b] {
        let u = (p - f.a).dot(s) / (sl * sl);
        if u > EPS && u < 1.0 - EPS {
            cuts[j].push((u, p));
            made += 1;
        }
    }
    made
}

fn key(p: Point) -> (i64, i64) {
    ((p.x * 1e7).round() as i64, (p.y * 1e7).round() as i64)
}

/// Strings directed edges into closed loops, end to start.
fn chain(edges: &[(Point, Point)]) -> BezPath {
    let mut from: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, (a, _)) in edges.iter().enumerate() {
        from.entry(key(*a)).or_default().push(k);
    }
    let mut used = vec![false; edges.len()];
    let mut path = BezPath::new();
    for (k, &(start, _)) in edges.iter().enumerate() {
        if used[k] {
            continue;
        }
        path.move_to(start);
        let mut cur = k;
        loop {
            used[cur] = true;
            let end = edges[cur].1;
            if key(end) == key(start) {
                break;
            }
            path.line_to(end);
            let next = from
                .get(&key(end))
                .and_then(|list| list.iter().copied().find(|&n| !used[n]));
            match next {
                Some(n) => cur = n,
                None => break,
            }
        }
        path.close_path();
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos::item::kurbo::Rect;

    fn square(x: f64, y: f64, s: f64) -> BezPath {
        let mut p = BezPath::new();
        p.move_to((x + s, y));
        p.line_to((x + s, y + s));
        p.line_to((x, y + s));
        p.line_to((x, y));
        p.close_path();
        p
    }

    #[test]
    fn a_closing_segment_back_to_the_start_is_not_a_point() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((10.0, 0.0));
        p.curve_to((10.0, 5.0), (5.0, 10.0), (0.0, 0.0));
        p.close_path();
        let c = contours(&p);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].v.len(), 2);
        assert_eq!(c[0].v[0].i, Point::new(5.0, 10.0));
    }

    #[test]
    fn bloat_draws_the_corners_in_and_the_sides_out() {
        let c = &contours(&square(0.0, 0.0, 10.0))[0];
        let out = pucker_bloat(c, 0.5);
        assert_eq!(out.v[0].p, Point::new(7.5, 2.5));
        // The handles leave the corner, away from the centre.
        assert_eq!(out.v[0].o, Point::new(12.5, -2.5));
    }

    #[test]
    fn rounded_corners_go_no_further_than_halfway() {
        let c = &contours(&square(0.0, 0.0, 10.0))[0];
        let out = round_corners(c, 20.0);
        assert_eq!(out.v.len(), 8);
        assert_eq!(out.v[0].p, Point::new(5.0, 0.0));
        assert_eq!(out.v[1].p, Point::new(10.0, 5.0));
    }

    #[test]
    fn rounding_leaves_an_open_outline_s_ends_and_its_curved_points() {
        let open = Contour {
            closed: false,
            v: vec![
                Vertex::at(Point::new(0.0, 0.0)),
                Vertex::at(Point::new(10.0, 0.0)),
                Vertex::at(Point::new(10.0, 10.0)),
            ],
        };
        let points: Vec<Point> = round_corners(&open, 2.0).v.iter().map(|v| v.p).collect();
        let want = [(0.0, 0.0), (8.0, 0.0), (10.0, 2.0), (10.0, 10.0)];
        assert_eq!(points, want.map(Point::from), "{points:?}");
        let curved = Vertex {
            p: Point::new(10.0, 0.0),
            i: Point::new(8.0, -2.0),
            o: Point::new(12.0, 2.0),
        };
        let closed = Contour {
            closed: true,
            v: vec![
                Vertex::at(Point::new(0.0, 0.0)),
                curved,
                Vertex::at(Point::new(10.0, 10.0)),
                Vertex::at(Point::new(0.0, 10.0)),
            ],
        };
        let out = round_corners(&closed, 2.0);
        // Three corners become two points each; the curved point stays.
        assert_eq!(out.v.len(), 7, "{:?}", out.v);
        assert_eq!(out.v[2], curved);
    }

    #[test]
    fn a_rounded_corner_goes_halfway_only_along_its_short_side() {
        let thin = Contour {
            closed: true,
            v: [(0.0, 0.0), (20.0, 0.0), (20.0, 4.0), (0.0, 4.0)]
                .map(|p| Vertex::at(Point::from(p)))
                .to_vec(),
        };
        let out = round_corners(&thin, 5.0);
        // Towards (0, 4), two away: half that side; towards (20, 0), all five.
        assert_eq!(out.v[0].p, Point::new(0.0, 2.0));
        assert_eq!(out.v[1].p, Point::new(5.0, 0.0));
    }

    #[test]
    fn a_smooth_zig_zag_s_handles_run_along_the_outline() {
        let mut p = BezPath::new();
        p.move_to((10.0, 50.0));
        p.line_to((90.0, 50.0));
        let c = &contours(&p)[0];
        let out = zig_zag(c, 20.0, 1, true);
        assert_eq!(out.v.len(), 3, "{:?}", out.v);
        // The ends stay plain points.
        assert!(out.v[0].is_corner() && out.v[2].is_corner(), "{:?}", out.v);
        // The ridge's handles point back and ahead along the line, each a
        // quarter of it: half the step between ridge and end.
        let ridge = out.v[1];
        assert!(ridge.p.distance(Point::new(50.0, 30.0)) < 1e-2, "{ridge:?}");
        assert!(ridge.i.distance(Point::new(30.0, 30.0)) < 1e-2, "{ridge:?}");
        assert!(ridge.o.distance(Point::new(70.0, 30.0)) < 1e-2, "{ridge:?}");
    }

    #[test]
    fn a_zig_zag_line_keeps_its_ends_and_lifts_its_middle() {
        let mut p = BezPath::new();
        p.move_to((10.0, 50.0));
        p.line_to((90.0, 50.0));
        let c = &contours(&p)[0];
        let out = zig_zag(c, 20.0, 1, false);
        let points: Vec<Point> = out.v.iter().map(|v| v.p).collect();
        let want = [(10.0, 50.0), (50.0, 30.0), (90.0, 50.0)];
        assert_eq!(points.len(), want.len(), "{points:?}");
        for (p, w) in points.iter().zip(want) {
            // The ridge is found by arc length, to its accuracy.
            assert!(p.distance(Point::from(w)) < 1e-2, "{points:?}");
        }
    }

    #[test]
    fn a_zig_zag_spaces_its_ridges_evenly_along_a_straight_side() {
        let mut p = BezPath::new();
        p.move_to((10.0, 50.0));
        p.line_to((100.0, 50.0));
        let c = &contours(&p)[0];
        let out = zig_zag(c, 20.0, 2, false);
        let xs: Vec<f64> = out.v.iter().map(|v| v.p.x).collect();
        for (x, want) in xs.iter().zip([10.0, 40.0, 70.0, 100.0]) {
            assert!((x - want).abs() < 1e-2, "{xs:?}");
        }
    }

    #[test]
    fn an_offset_square_grows_by_the_amount() {
        let grown = offset(&square(0.0, 0.0, 10.0), 5.0, 1, 4.0, Affine::IDENTITY);
        let b = grown.bounding_box();
        assert!(
            (b.x0 + 5.0).abs() < 1e-6 && (b.x1 - 15.0).abs() < 1e-6,
            "{b:?}"
        );
        let shrunk = offset(&square(0.0, 0.0, 10.0), -2.0, 1, 4.0, Affine::IDENTITY);
        let b = shrunk.bounding_box();
        assert!(
            (b.x0 - 2.0).abs() < 1e-6 && (b.x1 - 8.0).abs() < 1e-6,
            "{b:?}"
        );
    }

    #[test]
    fn an_offset_grows_the_region_round_a_hole_by_shrinking_the_hole() {
        // A 40-unit square less a 20-unit one, the hole turning the other
        // way, as a subtract merge leaves it.
        let mut ring = square(0.0, 0.0, 40.0);
        ring.extend(square(10.0, 10.0, 20.0).reverse_subpaths().iter());
        let grown = offset(&ring, 2.0, 1, 4.0, Affine::IDENTITY);
        let subs = subpaths(&grown);
        let widths: Vec<f64> = subs.iter().map(|p| p.bounding_box().width()).collect();
        assert_eq!(widths.len(), 2, "{widths:?}");
        assert!((widths[0] - 44.0).abs() < 1e-6, "{widths:?}");
        assert!((widths[1] - 16.0).abs() < 1e-6, "{widths:?}");
        // Still a hole: it turns the other way from the outside.
        assert!(subs[0].area().signum() != subs[1].area().signum());
    }

    #[test]
    fn a_merge_under_a_lopsided_scale_keeps_a_thin_shape() {
        // 0.0002 wide and 100000 high in the group, 2 by 10 pixels in the
        // frame: its sides are probed a fraction of a pixel off them.
        let m = Affine::scale_non_uniform(10000.0, 0.0001);
        let thin = Rect::new(0.0, 0.0, 0.0002, 100000.0).to_path(0.1);
        let far = Rect::new(0.01, 0.0, 0.0102, 100000.0).to_path(0.1);
        let out = boolean(&[thin, far], 2, m).unwrap();
        let area = out.area().abs();
        assert!((area - 2.0 * 0.0002 * 100000.0).abs() < 1e-6, "{area}");
    }

    #[test]
    fn a_merge_that_would_cut_too_many_crossings_gives_up() {
        // 64 strips each way cross 4096 times, so tens of thousands of
        // pieces: kept as they are rather than spend the frame.
        let strip = |k: usize, across: bool| {
            let at = k as f64 * 2.0;
            let r = if across {
                Rect::new(0.0, at, 128.0, at + 1.0)
            } else {
                Rect::new(at, 0.0, at + 1.0, 128.0)
            };
            r.to_path(0.1)
        };
        let ops: Vec<BezPath> = (0..64)
            .flat_map(|k| [strip(k, true), strip(k, false)])
            .collect();
        assert!(boolean(&ops, 5, Affine::IDENTITY).is_none());
    }

    #[test]
    fn zig_zags_after_zig_zags_stay_bounded() {
        let c = &contours(&square(0.0, 0.0, 100.0))[0];
        let once = zig_zag(c, 1.0, 1000, false);
        let twice = zig_zag(&once, 1.0, 1000, false);
        let thrice = zig_zag(&twice, 1.0, 1000, false);
        assert_eq!(once.v.len(), 4 * 1001);
        assert!(twice.v.len() <= MAX_ZIG_ZAG_POINTS, "{}", twice.v.len());
        assert!(thrice.v.len() <= MAX_ZIG_ZAG_POINTS, "{}", thrice.v.len());
    }

    #[test]
    fn a_plain_merge_keeps_every_outline_whole() {
        let piece = |path, map| Piece {
            path,
            map,
            taken: None,
            painted: false,
        };
        let a = piece(square(0.0, 0.0, 10.0), Affine::IDENTITY);
        let b = piece(square(0.0, 0.0, 10.0), Affine::translate((5.0, 5.0)));
        // The group's coordinates are twice the frame's: the outline is in
        // the group's, mapped back by the group.
        let m = Affine::scale(2.0);
        let out = merge(1, m, &[&a, &b]);
        assert_eq!(out.map, m);
        let mut want = square(0.0, 0.0, 5.0);
        want.extend(square(2.5, 2.5, 5.0).iter());
        // Both squares, overlap and all, in order: no union cut from them.
        assert_eq!(out.path.elements(), want.elements());
    }

    #[test]
    fn merging_two_squares_cuts_them_as_asked() {
        let ops = [square(0.0, 0.0, 10.0), square(5.0, 5.0, 10.0)];
        let area = |mode| boolean(&ops, mode, Affine::IDENTITY).unwrap().area().abs();
        assert!((area(2) - 175.0).abs() < 1e-6, "add {}", area(2));
        assert!((area(3) - 75.0).abs() < 1e-6, "subtract {}", area(3));
        assert!((area(4) - 25.0).abs() < 1e-6, "intersect {}", area(4));
        assert!((area(5) - 150.0).abs() < 1e-6, "exclude {}", area(5));
    }
}
