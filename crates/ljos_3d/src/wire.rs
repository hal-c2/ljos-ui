//! `DebugSettings.wireframeEnabled`: triangles drawn as their edges.
//!
//! Where the device can rasterise a triangle's outline
//! (`POLYGON_MODE_LINE`), the triangles are drawn with the polygon mode
//! set to lines, so culling and the pixels match a filled draw's edges.
//! Where it cannot (WebGL, GLES), each mesh's edges are drawn as a line
//! list: back faces are not culled then, so a closed mesh shows its far
//! edges too (docs/quick3d.md).
//!
//! Either way the fragments are lines', which a device may call front
//! facing whichever side the triangle shows: a line list's always are,
//! and RADV says the same of a triangle outlined. So each vertex drawn
//! carries the other corners of its triangle ([`End`]), from which the
//! vertex stage finds the side the triangle shows, and the edge is shaded
//! as that side is. The vertices are made once per mesh, taken apart from
//! its triangles, as a vertex several triangles share is in each of them.

use std::collections::HashSet;

use crate::mesh::Topology;
use crate::scene::CullMode;

/// The device features the wireframe asks for where the adapter has them.
/// A host that makes its own device for the renderer adds these to what
/// it asks for; without them the edges are drawn as lines.
pub fn wireframe_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::POLYGON_MODE_LINE
}

/// How a mesh is drawn: filled, or as its edges one of the two ways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Wire {
    #[default]
    Off,
    /// Its triangles, rasterised as their outlines ([`triangle_ends`]).
    Polygon,
    /// Its edges as a line list ([`edge_ends`]).
    Edges,
}

impl Wire {
    /// How a mesh of `topology` is drawn when `wireframe` is asked for on
    /// a device that can outline triangles or not (`polygon_lines`).
    /// Lines and points are drawn as they are.
    pub(crate) fn of(wireframe: bool, topology: Topology, polygon_lines: bool) -> Wire {
        if !wireframe || topology != Topology::Triangles {
            Wire::Off
        } else if polygon_lines {
            Wire::Polygon
        } else {
            Wire::Edges
        }
    }

    /// What is drawn of a mesh: its triangles filled, or, for a
    /// wireframe, the vertices made for it. A wireframe whose vertices
    /// could not be made draws nothing: its triangles' own would not say
    /// which side each shows, and read as a line list they would pair up
    /// vertices no edge joins. Nor does one made with no vertices, as
    /// when every triangle folds to a point or a line: there is nothing
    /// in it to bind.
    pub(crate) fn drawn<E>(self, ends: Option<(E, u32)>) -> Option<Drawn<E>> {
        match (self, ends) {
            (Wire::Off, _) => Some(Drawn::Triangles),
            (_, Some((ends, count))) if count > 0 => Some(Drawn::Ends(ends)),
            _ => None,
        }
    }

    /// The vertices a mesh of triangles `indices` is drawn with: an
    /// outline's every triangle, or each edge once.
    pub(crate) fn ends(self, indices: &[u32]) -> Vec<End> {
        match self {
            Wire::Polygon => triangle_ends(indices),
            Wire::Off | Wire::Edges => edge_ends(indices),
        }
    }
}

/// What [`Wire::drawn`] picks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Drawn<E> {
    Triangles,
    Ends(E),
}

/// The primitive state of a draw of `topology`, culled `cull`.
pub(crate) fn primitive(
    topology: Topology,
    wire: Wire,
    cull: CullMode,
    front_face: wgpu::FrontFace,
) -> wgpu::PrimitiveState {
    let cull_mode = match cull {
        CullMode::Back => Some(wgpu::Face::Back),
        CullMode::Front => Some(wgpu::Face::Front),
        CullMode::None => None,
    };
    match wire {
        Wire::Off => wgpu::PrimitiveState {
            topology: topology.wgpu(),
            front_face,
            cull_mode,
            ..Default::default()
        },
        Wire::Polygon => wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face,
            cull_mode,
            polygon_mode: wgpu::PolygonMode::Line,
            ..Default::default()
        },
        // Lines have no face to cull. They have no face to shade by
        // either: every line fragment is front-facing, so a back face's
        // edges are lit as its front's would be, normals unflipped
        // (hal-c2/ljos-ui#1407).
        Wire::Edges => wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            ..Default::default()
        },
    }
}

/// A vertex of a wireframe: the mesh's vertex it is, and the corners
/// after it in its triangle's winding, which give it the side of the
/// triangle turned to the camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct End {
    pub vertex: u32,
    pub next: u32,
    pub after: u32,
}

/// Each edge of the triangles `indices`, once, as the ends of a line list:
/// an edge two triangles share is drawn once, so a blended one is not
/// darker for it, and takes the side of the first triangle that has it.
/// Both ends name the triangle's corners in its winding, from their own
/// place in it, so the two find the same side.
pub(crate) fn edge_ends(indices: &[u32]) -> Vec<End> {
    let mut seen = HashSet::new();
    let mut ends = Vec::new();
    for &[x, y, z] in indices.as_chunks::<3>().0 {
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            if a != b && seen.insert((a.min(b), a.max(b))) {
                ends.extend([
                    End {
                        vertex: a,
                        next: b,
                        after: c,
                    },
                    End {
                        vertex: b,
                        next: c,
                        after: a,
                    },
                ]);
            }
        }
    }
    ends
}

/// Each triangle of `indices`, its corners each naming the two after it,
/// for its outline. One with no area is left out, as the rasteriser
/// would draw nothing of it.
pub(crate) fn triangle_ends(indices: &[u32]) -> Vec<End> {
    let mut ends = Vec::with_capacity(indices.len());
    for &[x, y, z] in indices.as_chunks::<3>().0 {
        if x == y || y == z || z == x {
            continue;
        }
        for (vertex, next, after) in [(x, y, z), (y, z, x), (z, x, y)] {
            ends.push(End {
                vertex,
                next,
                after,
            });
        }
    }
    ends
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wireframe_without_its_vertices_draws_nothing() {
        for wire in [Wire::Polygon, Wire::Edges] {
            assert_eq!(wire.drawn(Some((7, 6))), Some(Drawn::Ends(7)));
            assert_eq!(wire.drawn(None::<(u32, u32)>), None);
        }
        assert_eq!(Wire::Off.drawn(Some((7, 6))), Some(Drawn::Triangles));
        assert_eq!(Wire::Off.drawn(None::<(u32, u32)>), Some(Drawn::Triangles));
    }

    #[test]
    fn an_outline_has_every_triangle_turned_to_each_corner() {
        let ends = triangle_ends(&[0, 1, 2, 0, 2, 3, 4, 4, 5]);
        let corners: Vec<[u32; 3]> = ends.iter().map(|e| [e.vertex, e.next, e.after]).collect();
        assert_eq!(
            corners,
            vec![
                [0, 1, 2],
                [1, 2, 0],
                [2, 0, 1],
                [0, 2, 3],
                [2, 3, 0],
                [3, 0, 2],
            ]
        );
    }

    fn vertices(ends: &[End]) -> Vec<u32> {
        ends.iter().map(|e| e.vertex).collect()
    }

    #[test]
    fn triangles_folded_to_lines_bind_no_vertices() {
        // Every triangle repeats a corner, so the one edge left is drawn
        // once and no outline is; with every corner the same there are no
        // edges either.
        assert_eq!(vertices(&edge_ends(&[1, 1, 2, 2, 1, 1])), vec![1, 2]);
        assert!(triangle_ends(&[1, 1, 2, 2, 1, 1]).is_empty());
        let none = edge_ends(&[3, 3, 3]);
        assert!(none.is_empty());
        let count = none.len() as u32;
        for wire in [Wire::Polygon, Wire::Edges] {
            assert_eq!(wire.drawn(Some(('e', count))), None);
        }
        assert_eq!(Wire::Off.drawn(Some(('e', count))), Some(Drawn::Triangles));
    }

    #[test]
    fn a_shared_edge_is_drawn_once() {
        // Two triangles of a square, sharing the diagonal 0-2.
        let ends = edge_ends(&[0, 1, 2, 0, 2, 3]);
        assert_eq!(vertices(&ends), vec![0, 1, 1, 2, 2, 0, 2, 3, 3, 0]);
    }

    #[test]
    fn both_ends_of_an_edge_name_its_triangle_in_its_winding() {
        let ends = edge_ends(&[0, 1, 2, 0, 2, 3]);
        let corners = |e: &End| [e.vertex, e.next, e.after];
        // A turn of the winding keeps the side, so either end finds it.
        let turns = |t: [u32; 3]| [t, [t[1], t[2], t[0]], [t[2], t[0], t[1]]];
        for pair in ends.as_chunks::<2>().0 {
            let [a, b] = pair.map(|e| corners(&e));
            let first = if turns([0, 1, 2]).contains(&a) {
                [0, 1, 2]
            } else {
                [0, 2, 3]
            };
            assert!(turns(first).contains(&a), "{a:?}");
            assert!(turns(first).contains(&b), "{b:?}");
        }
        // The diagonal is the first triangle's, which has it first.
        assert_eq!(corners(&ends[4]), [2, 0, 1]);
        assert_eq!(corners(&ends[5]), [0, 1, 2]);
    }

    #[test]
    fn a_triangle_with_no_area_has_no_edge_to_itself() {
        assert_eq!(vertices(&edge_ends(&[4, 4, 5])), vec![4, 5]);
    }
}
