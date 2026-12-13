//! Cutting a shape by other shapes: how masks and track mattes are drawn.
//!
//! The display list has no clip to a path and no layer drawn aside, and
//! this crate draws through the display list alone, so a mask or a matte
//! changes the geometry instead. Every outline is flattened to straight
//! edges, and the plane is cut into horizontal bands at every end and every
//! crossing of an edge. Inside a band the edges run side by side without
//! crossing, so between two neighbours each outline holds the whole span or
//! none of it, and what the cutting outlines let through there is one
//! number. The shape comes out as the trapezoids it keeps, one path for
//! each amount they are let through by: exact wherever every cutting
//! outline lets through one amount, as a mask always does and a matte drawn
//! in flat colours does.

use std::collections::BTreeMap;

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

    pub(crate) fn is_empty(&self) -> bool {
        self.edges.is_empty()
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
    pub(crate) fn cut(
        &self,
        shape: &Outline,
        through: &mut dyn FnMut(&[bool]) -> f64,
    ) -> Vec<(f64, BezPath)> {
        if shape.is_empty() {
            return Vec::new();
        }
        let rules: Vec<bool> = std::iter::once(shape.even_odd)
            .chain(self.rules.iter().copied())
            .collect();
        let (top, bottom, right) = shape.edges.iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
            |(t, b, r), e| (t.min(e.y0), b.max(e.y1), r.max(e.x0).max(e.x1)),
        );
        // Only the shape's rows matter, and only what lies left of its
        // right side: the winding of a span counts the edges before it.
        let near = |e: &Edge| e.y1 > top && e.y0 < bottom && e.x0.min(e.x1) <= right;
        let mut shape_edges = shape.edges.clone();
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
        band_cut(&edges, &rules, &ys, through)
    }
}

/// Where the edges of `sorted` (by upper end) cross each other.
fn crossings_among(sorted: &[Edge], ys: &mut Vec<f64>) {
    for (i, a) in sorted.iter().enumerate() {
        for b in sorted[i + 1..].iter().take_while(|b| b.y0 < a.y1) {
            ys.extend(crossing(a, b));
        }
    }
}

/// The trapezoids of the bands between `ys` that `edges` (by upper end)
/// leave to the shape, gathered by how much `through` lets through.
fn band_cut(
    edges: &[Edge],
    rules: &[bool],
    ys: &[f64],
    through: &mut dyn FnMut(&[bool]) -> f64,
) -> Vec<(f64, BezPath)> {
    let mut kept: BTreeMap<u8, BezPath> = BTreeMap::new();
    let mut active: Vec<usize> = Vec::new();
    let mut next = 0;
    let mut row: Vec<(f64, f64, usize)> = Vec::new();
    let mut winding = vec![0i32; rules.len()];
    let mut inside = vec![false; rules.len() - 1];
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
        // The span left open: its left side and how much it lets through.
        let mut open: Option<(f64, f64, u8)> = None;
        for &(xa, xb, k) in &row {
            let e = &edges[k];
            winding[e.owner] += e.winding;
            let holds = |o: usize| {
                if rules[o] {
                    winding[o] % 2 != 0
                } else {
                    winding[o] != 0
                }
            };
            let amount = if holds(0) {
                for (o, flag) in inside.iter_mut().enumerate() {
                    *flag = holds(o + 1);
                }
                level(through(&inside))
            } else {
                0
            };
            if open.is_some_and(|(_, _, a)| a == amount) {
                continue;
            }
            if let Some((la, lb, a)) = open.take()
                && a > 0
                && (la < xa || lb < xb)
            {
                let path = kept.entry(a).or_default();
                path.move_to((la, ya));
                path.line_to((xa, ya));
                path.line_to((xb, yb));
                path.line_to((lb, yb));
                path.close_path();
            }
            open = Some((xa, xb, amount));
        }
    }
    kept.into_iter()
        .map(|(a, path)| (f64::from(a) / 255.0, path))
        .collect()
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
