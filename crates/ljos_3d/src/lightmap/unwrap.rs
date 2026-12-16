//! A model's mesh laid out flat in its lightmap.
//!
//! Faces that meet and point about the same way are a chart, laid flat on
//! the plane of the face it grew from, at the texels a unit of the world
//! asks for. The charts are packed in rows with room between them, so
//! that filtering one never reads another, and the mesh's vertices are
//! split where charts meet, as each has its own place in the map.

use std::collections::HashMap;

use super::trace::{V3, cross, dot, length, normalize, sub};
use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;

/// Empty texels round each chart.
pub(crate) const PAD: f32 = 2.0;
/// The most grid cells a face is filed under when charts grow: a face
/// wider than that, against faces of about a cell each, is kept apart and
/// looked at whole, so that one big face does not fill the grid.
const MOST_CELLS: u64 = 64;
/// The cosine of the widest turn between a chart's first face and any of
/// its others: under 26 degrees, so that a chart lies flat without folds.
const SAME_WAY: f32 = 0.9;

pub(crate) struct Layout {
    pub width: u32,
    pub height: u32,
    /// The mesh with its vertices split per chart and its lightmap UVs.
    pub mesh: Mesh,
    /// Per triangle of `mesh`, its corners in texels.
    pub corners: Vec<[[f32; 2]; 3]>,
    /// Per triangle of `mesh`, the chart it is in.
    pub charts: Vec<u32>,
}

struct Chart {
    tris: Vec<usize>,
    /// Per corner of each of `tris`, where it lies in the plane, in texels.
    flat: Vec<[[f32; 2]; 3]>,
    min: [f32; 2],
    size: [f32; 2],
    /// Where its least corner goes in the map.
    at: [f32; 2],
}

/// `mesh`, placed by `world`, laid out at `texels_per_unit` texels a world
/// unit in a map no side of which is over `max_side`; none when its charts
/// cannot fit, as each keeps a texel and the room round it however few
/// texels a unit it is given.
pub(crate) fn unwrap(
    mesh: &Mesh,
    world: &Mat4,
    texels_per_unit: f32,
    max_side: u32,
) -> Option<Layout> {
    let world_of = |p: [f32; 3]| {
        let w = world.transform_point(Vec3::new(p[0], p[1], p[2]));
        [w.x, w.y, w.z]
    };
    let positions: Vec<V3> = mesh.positions.iter().map(|p| world_of(*p)).collect();
    let tris: Vec<[u32; 3]> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    let normals: Vec<V3> = tris
        .iter()
        .map(|t| {
            let p = t.map(|i| positions[i as usize]);
            normalize(cross(sub(p[1], p[0]), sub(p[2], p[0])))
        })
        .collect();
    let charts = grow_charts(mesh, &tris, &positions, &normals);

    // Past a few sides' worth of texels across the widest chart, more
    // texels a unit are only made fewer below, if they do not first
    // overflow the floats charts are laid in. The widest chart, not the
    // mesh: charts far apart in the world lie side by side in the map.
    let widest = charts
        .iter()
        .map(|c| {
            let laid = flatten(c, &tris, &positions, &normals, 1.0);
            laid.size[0].max(laid.size[1]) - 2.0 * PAD
        })
        .fold(0.0f32, f32::max);
    let mut density = texels_per_unit.max(1e-6);
    if widest.is_finite() && widest > 0.0 {
        density = density.min(4.0 * max_side as f32 / widest);
    }
    loop {
        let mut laid: Vec<Chart> = charts
            .iter()
            .map(|c| flatten(c, &tris, &positions, &normals, density))
            .collect();
        let (width, height) = pack(&mut laid);
        let side = width.max(height);
        if side <= max_side as f32 {
            return Some(emit(mesh, &tris, laid, width.max(1.0), height.max(1.0)));
        }
        if density < 1e-6 {
            return None;
        }
        // Too big: fewer texels a unit, a little under what would just fit
        // as the room between charts does not shrink.
        density *= (max_side as f32 / side) * 0.95;
    }
}

/// Faces in charts: each grows from the first face left over through the
/// edges it shares with faces that turn little from it and that, laid on
/// the first face's plane, cover none of the chart already there: two
/// faces on one texel would read one light.
fn grow_charts(
    mesh: &Mesh,
    tris: &[[u32; 3]],
    positions: &[V3],
    normals: &[V3],
) -> Vec<Vec<usize>> {
    // The faces laid flat are found by a grid of about a face a cell.
    let edges_total: f32 = tris
        .iter()
        .map(|t| {
            (0..3)
                .map(|k| {
                    length(sub(
                        positions[t[(k + 1) % 3] as usize],
                        positions[t[k] as usize],
                    ))
                })
                .sum::<f32>()
        })
        .sum();
    let cell = (edges_total / (3 * tris.len().max(1)) as f32).max(1e-6);
    let touch = cell * 1e-4;
    // A vertex by where it is, as a mesh repeats one for each normal or UV
    // it has; whole bits, as a shared corner is the same number.
    let mut at: HashMap<[u32; 3], u32> = HashMap::new();
    let place: Vec<u32> = mesh
        .positions
        .iter()
        .map(|p| {
            let n = at.len() as u32;
            *at.entry(p.map(f32::to_bits)).or_insert(n)
        })
        .collect();
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (place[t[k] as usize], place[t[(k + 1) % 3] as usize]);
            edges.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let mut chart_of = vec![usize::MAX; tris.len()];
    let mut charts = Vec::new();
    for seed in 0..tris.len() {
        if chart_of[seed] != usize::MAX {
            continue;
        }
        let id = charts.len();
        let mut members = vec![seed];
        chart_of[seed] = id;
        let axes = plane(normals[seed]);
        // Laid from the seed's first corner, so that a chart far from the
        // world's origin keeps the precision of its floats.
        let origin = positions[tris[seed][0] as usize];
        let mut laid = Laid::new(cell, touch);
        laid.add(lay(tris[seed], positions, origin, axes));
        let mut next = 0;
        while next < members.len() {
            let t = tris[members[next]];
            next += 1;
            for k in 0..3 {
                let (a, b) = (place[t[k] as usize], place[t[(k + 1) % 3] as usize]);
                for &other in &edges[&(a.min(b), a.max(b))] {
                    if chart_of[other] != usize::MAX
                        || dot(normals[other], normals[seed]) <= SAME_WAY
                    {
                        continue;
                    }
                    let flat = lay(tris[other], positions, origin, axes);
                    if laid.covers(&flat) {
                        continue;
                    }
                    laid.add(flat);
                    chart_of[other] = id;
                    members.push(other);
                }
            }
        }
        charts.push(members);
    }
    charts
}

/// A chart's faces laid flat, filed by the grid cells they cover; one
/// that covers more than [`MOST_CELLS`] is kept apart, looked at by every
/// face, so that no face costs more than that many cells.
struct Laid {
    cell: f32,
    touch: f32,
    faces: Vec<[[f32; 2]; 3]>,
    grid: HashMap<(i64, i64), Vec<usize>>,
    big: Vec<usize>,
}

impl Laid {
    fn new(cell: f32, touch: f32) -> Self {
        Self {
            cell,
            touch,
            faces: Vec::new(),
            grid: HashMap::new(),
            big: Vec::new(),
        }
    }

    /// The cells `f`'s bounds cover, when they are no more than
    /// [`MOST_CELLS`].
    fn cells(&self, f: &[[f32; 2]; 3]) -> Option<impl Iterator<Item = (i64, i64)> + use<>> {
        let bound = |k: usize, pick: fn(f32, f32) -> f32, from: f32| {
            // `as` saturates, and a NaN is 0.
            (f.iter().map(|c| c[k]).fold(from, pick) / self.cell).floor() as i64
        };
        let lo = [bound(0, f32::min, f32::MAX), bound(1, f32::min, f32::MAX)];
        let hi = [bound(0, f32::max, f32::MIN), bound(1, f32::max, f32::MIN)];
        let count = (0..2)
            .map(|k| (hi[k].saturating_sub(lo[k]) as u64).saturating_add(1))
            .fold(1u64, u64::saturating_mul);
        (count <= MOST_CELLS)
            .then(|| (lo[1]..=hi[1]).flat_map(move |y| (lo[0]..=hi[0]).map(move |x| (x, y))))
    }

    fn add(&mut self, flat: [[f32; 2]; 3]) {
        let i = self.faces.len();
        self.faces.push(flat);
        match self.cells(&flat) {
            Some(cells) => {
                for c in cells {
                    self.grid.entry(c).or_default().push(i);
                }
            }
            None => self.big.push(i),
        }
    }

    /// Whether `flat` covers any face laid already.
    fn covers(&self, flat: &[[f32; 2]; 3]) -> bool {
        let meets = |i: &usize| overlap(&self.faces[*i], flat, self.touch);
        match self.cells(flat) {
            Some(mut cells) => {
                self.big.iter().any(meets)
                    || cells.any(|c| {
                        self.grid
                            .get(&c)
                            .is_some_and(|there| there.iter().any(meets))
                    })
            }
            None => (0..self.faces.len()).any(|i| meets(&i)),
        }
    }
}

fn flatten(
    members: &[usize],
    tris: &[[u32; 3]],
    positions: &[V3],
    normals: &[V3],
    density: f32,
) -> Chart {
    let (u, v) = plane(normals[members[0]]);
    // From the first corner, as `lay` does, for the precision of a chart
    // far from the world's origin.
    let origin = positions[tris[members[0]][0] as usize];
    let mut min = [f32::MAX; 2];
    let mut max = [f32::MIN; 2];
    let flat: Vec<[[f32; 2]; 3]> = members
        .iter()
        .map(|&t| {
            tris[t].map(|i| {
                let p = sub(positions[i as usize], origin);
                let q = [dot(p, u) * density, dot(p, v) * density];
                for k in 0..2 {
                    min[k] = min[k].min(q[k]);
                    max[k] = max[k].max(q[k]);
                }
                q
            })
        })
        .collect();
    Chart {
        tris: members.to_vec(),
        flat,
        min,
        size: [
            (max[0] - min[0]).ceil().max(1.0) + 2.0 * PAD,
            (max[1] - min[1]).ceil().max(1.0) + 2.0 * PAD,
        ],
        at: [0.0; 2],
    }
}

/// Two ways across the plane facing `n`.
fn plane(n: V3) -> (V3, V3) {
    // Any will do; the one least like the normal.
    let helper = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize(cross(helper, n));
    (u, cross(n, u))
}

/// A face laid on the plane `axes` cross through `origin`, in world units.
fn lay(tri: [u32; 3], positions: &[V3], origin: V3, (u, v): (V3, V3)) -> [[f32; 2]; 3] {
    tri.map(|i| {
        let p = sub(positions[i as usize], origin);
        [dot(p, u), dot(p, v)]
    })
}

/// Whether the insides of two flat faces meet; faces that only touch,
/// within `touch`, do not.
fn overlap(a: &[[f32; 2]; 3], b: &[[f32; 2]; 3], touch: f32) -> bool {
    let span = |t: &[[f32; 2]; 3], n: [f32; 2]| {
        t.iter()
            .map(|c| c[0] * n[0] + c[1] * n[1])
            .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    // Two convex shapes apart have an edge of one that parts them.
    !(a.iter().zip(a.iter().cycle().skip(1)))
        .chain(b.iter().zip(b.iter().cycle().skip(1)))
        .any(|(p, q)| {
            let n = [q[1] - p[1], p[0] - q[0]];
            let room = touch * (n[0] * n[0] + n[1] * n[1]).sqrt();
            let (alo, ahi) = span(a, n);
            let (blo, bhi) = span(b, n);
            ahi <= blo + room || bhi <= alo + room
        })
}

/// Places the charts in rows, tallest first; the map's width and height.
fn pack(charts: &mut [Chart]) -> (f32, f32) {
    let area: f32 = charts.iter().map(|c| c.size[0] * c.size[1]).sum();
    let widest = charts.iter().map(|c| c.size[0]).fold(0.0, f32::max);
    let width = widest.max((area * 1.1).sqrt().ceil());
    let mut order: Vec<usize> = (0..charts.len()).collect();
    order.sort_by(|a, b| charts[*b].size[1].total_cmp(&charts[*a].size[1]));
    let (mut x, mut y, mut row, mut used) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for i in order {
        let c = &mut charts[i];
        if x + c.size[0] > width {
            x = 0.0;
            y += row;
            row = 0.0;
        }
        c.at = [x, y];
        x += c.size[0];
        used = used.max(x);
        row = row.max(c.size[1]);
    }
    // Rows seldom fill the width they were given: the map ends at the
    // widest.
    (used.ceil(), (y + row).ceil())
}

fn emit(mesh: &Mesh, tris: &[[u32; 3]], charts: Vec<Chart>, width: f32, height: f32) -> Layout {
    let mut out = Mesh {
        topology: mesh.topology,
        ..Mesh::default()
    };
    let mut corners = vec![[[0.0; 2]; 3]; tris.len()];
    let mut new_tris = vec![[0u32; 3]; tris.len()];
    let mut chart_of = vec![0u32; tris.len()];
    for (id, chart) in charts.iter().enumerate() {
        // Each chart its own copy of a vertex it uses.
        let mut copies: HashMap<u32, u32> = HashMap::new();
        for (k, &t) in chart.tris.iter().enumerate() {
            chart_of[t] = id as u32;
            for c in 0..3 {
                let texel = [
                    chart.flat[k][c][0] - chart.min[0] + chart.at[0] + PAD,
                    chart.flat[k][c][1] - chart.min[1] + chart.at[1] + PAD,
                ];
                corners[t][c] = texel;
                let old = tris[t][c];
                let new = *copies.entry(old).or_insert_with(|| {
                    let o = old as usize;
                    out.positions.push(mesh.positions[o]);
                    out.normals
                        .push(mesh.normals.get(o).copied().unwrap_or([0.0; 3]));
                    out.uvs.push(mesh.uvs.get(o).copied().unwrap_or([0.0; 2]));
                    if !mesh.uv1.is_empty() {
                        out.uv1.push(mesh.uv1[o]);
                    }
                    if !mesh.colors.is_empty() {
                        out.colors.push(mesh.colors[o]);
                    }
                    out.lightmap_uvs.push([texel[0] / width, texel[1] / height]);
                    out.positions.len() as u32 - 1
                });
                new_tris[t][c] = new;
            }
        }
    }
    out.indices = new_tris.into_iter().flatten().collect();
    Layout {
        width: width as u32,
        height: height as u32,
        mesh: out,
        corners,
        charts: chart_of,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Primitive;

    fn area(t: &[[f32; 2]; 3]) -> f32 {
        let (a, b, c) = (t[0], t[1], t[2]);
        ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) * 0.5
    }

    /// Whether point `p` is inside triangle `t`, away from its edges.
    fn inside(t: &[[f32; 2]; 3], p: [f32; 2]) -> bool {
        let s = area(t).signum();
        (0..3).all(|k| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) * s > 1e-3
        })
    }

    #[test]
    fn a_cube_lies_flat_in_six_charts_that_do_not_overlap() {
        let mesh = Mesh::primitive(Primitive::Cube);
        let layout = unwrap(&mesh, &Mat4::IDENTITY, 0.5, 4096).expect("fits");
        // Six 50-texel faces, each with its room round it.
        assert!(layout.width >= 54 && layout.height >= 54);
        assert!(layout.width * layout.height < 6 * 60 * 60);
        assert_eq!(layout.mesh.indices.len(), mesh.indices.len());
        assert_eq!(layout.mesh.lightmap_uvs.len(), layout.mesh.positions.len());
        // No corner of one triangle inside another.
        for (i, a) in layout.corners.iter().enumerate() {
            assert!(area(a).abs() > 1.0, "triangle {i} is laid out flat");
            for (j, b) in layout.corners.iter().enumerate() {
                if i != j {
                    let centre = [
                        (a[0][0] + a[1][0] + a[2][0]) / 3.0,
                        (a[0][1] + a[1][1] + a[2][1]) / 3.0,
                    ];
                    assert!(!inside(b, centre), "triangles {i} and {j} overlap");
                }
            }
            for c in a {
                assert!(c[0] >= PAD - 1e-3 && c[0] <= layout.width as f32 - PAD + 1e-3);
                assert!(c[1] >= PAD - 1e-3 && c[1] <= layout.height as f32 - PAD + 1e-3);
            }
        }
    }

    #[test]
    fn a_map_too_big_for_the_device_is_made_smaller() {
        let mesh = Mesh::primitive(Primitive::Rectangle);
        let layout = unwrap(&mesh, &Mat4::IDENTITY, 100.0, 256).expect("fits");
        assert!(layout.width <= 256 && layout.height <= 256);
        assert!(layout.width > 128, "it fills what it may: {}", layout.width);
    }

    /// A mesh of `faces`, each three corners of its own.
    fn faces(faces: &[[[f32; 3]; 3]]) -> Mesh {
        Mesh {
            positions: faces.iter().flatten().copied().collect(),
            normals: vec![[0.0, 0.0, 1.0]; faces.len() * 3],
            indices: (0..faces.len() as u32 * 3).collect(),
            ..Mesh::default()
        }
    }

    #[test]
    fn a_face_folded_back_over_its_neighbour_starts_a_chart_of_its_own() {
        // Both face about +Z and share an edge, the second folded over the
        // first: laid on one plane they would cover the same texels.
        let mesh = faces(&[
            [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 4.0, 0.0]],
            [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [1.0, 2.0, 0.5]],
        ]);
        let layout = unwrap(&mesh, &Mat4::IDENTITY, 4.0, 4096).expect("fits");
        assert_ne!(layout.charts[0], layout.charts[1]);
        // Two faces side by side on one plane stay one chart.
        let mesh = faces(&[
            [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 4.0, 0.0]],
            [[4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]],
        ]);
        let layout = unwrap(&mesh, &Mat4::IDENTITY, 4.0, 4096).expect("fits");
        assert_eq!(layout.charts[0], layout.charts[1]);
    }

    #[test]
    fn texels_too_many_to_count_lay_out_a_map_that_still_has_room() {
        let mesh = Mesh::primitive(Primitive::Rectangle);
        let layout = unwrap(&mesh, &Mat4::IDENTITY, 1e38, 256).expect("fits");
        assert!(layout.width <= 256 && layout.height <= 256);
        let a = &layout.corners[0];
        assert!(area(a).abs() > 1000.0, "laid out flat: {a:?}");
    }

    #[test]
    fn charts_far_apart_keep_the_texels_a_unit_asks_for() {
        // Two 100 by 100 squares a million units apart: the map holds the
        // two side by side, not the empty world between them.
        let square = |x: f32| {
            [
                [[x, 0.0, 0.0], [x + 100.0, 0.0, 0.0], [x, 100.0, 0.0]],
                [
                    [x + 100.0, 0.0, 0.0],
                    [x + 100.0, 100.0, 0.0],
                    [x, 100.0, 0.0],
                ],
            ]
        };
        let mesh = faces(&[square(0.0), square(1e6)].concat());
        let layout = unwrap(&mesh, &Mat4::IDENTITY, 0.5, 4096).expect("fits");
        for t in &layout.corners {
            let side = [0, 1].map(|k| {
                t.iter().map(|c| c[k]).fold(f32::MIN, f32::max)
                    - t.iter().map(|c| c[k]).fold(f32::MAX, f32::min)
            });
            assert!((side[0] - 50.0).abs() < 1.0, "{side:?}");
            assert!((side[1] - 50.0).abs() < 1.0, "{side:?}");
        }
    }

    #[test]
    fn a_face_over_many_cells_among_small_ones_is_still_checked() {
        // Many small faces make the grid's cells small; one big face over
        // all of them would cover thousands. It still keeps a small face
        // folded back over it out of its chart.
        let mut list = vec![
            [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [0.0, 1000.0, 0.0]],
            [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [10.0, 5.0, 1.0]],
        ];
        for i in 0..200 {
            let x = 2000.0 + i as f32 * 2.0;
            list.push([[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x, 1.0, 0.0]]);
        }
        let layout = unwrap(&faces(&list), &Mat4::IDENTITY, 0.01, 4096).expect("fits");
        assert_ne!(layout.charts[0], layout.charts[1]);
    }

    #[test]
    fn charts_that_cannot_fit_however_small_lay_out_nothing() {
        // Six charts, each at least a texel and the room round it: more
        // than a side of 8 holds at any density.
        let mesh = Mesh::primitive(Primitive::Cube);
        assert!(unwrap(&mesh, &Mat4::IDENTITY, 0.5, 8).is_none());
    }
}
