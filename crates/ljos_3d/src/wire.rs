//! `DebugSettings.wireframeEnabled`: triangles drawn as their edges.
//!
//! Where the device can rasterise a triangle's outline
//! (`POLYGON_MODE_LINE`), the triangles are drawn as they are with the
//! polygon mode set to lines, so culling and the pixels match a filled
//! draw's edges. Where it cannot (WebGL, GLES), each mesh's edges are
//! drawn as a line list, made once from its triangles: back faces are
//! not culled then, so a closed mesh shows its far edges too
//! (docs/quick3d.md).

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
    /// Its triangles, rasterised as their outlines.
    Polygon,
    /// Its edges as a line list ([`edge_indices`]).
    Edges,
}

impl Wire {
    /// How a mesh of `topology` is drawn when `wireframe` is asked for on
    /// `device`. Lines and points are drawn as they are.
    pub(crate) fn of(wireframe: bool, topology: Topology, device: &wgpu::Device) -> Wire {
        if !wireframe || topology != Topology::Triangles {
            Wire::Off
        } else if device
            .features()
            .contains(wgpu::Features::POLYGON_MODE_LINE)
        {
            Wire::Polygon
        } else {
            Wire::Edges
        }
    }

    /// Which of a mesh's indices are drawn: its edges and their count,
    /// when they are drawn as a line list and the mesh has some, or its
    /// triangles. A line list with no edges draws nothing, as its
    /// triangles read as lines would pair up vertices no edge joins; nor
    /// does one whose triangles all fold to points or lines, which has an
    /// edge list but nothing in it to bind.
    pub(crate) fn drawn<E>(self, edges: Option<(E, u32)>) -> Option<Drawn<E>> {
        match (self, edges) {
            (Wire::Edges, Some((edges, count))) if count > 0 => Some(Drawn::Edges(edges, count)),
            (Wire::Edges, _) => None,
            _ => Some(Drawn::Triangles),
        }
    }
}

/// The indices [`Wire::drawn`] picks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Drawn<E> {
    Triangles,
    Edges(E, u32),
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

/// Each edge of the triangles `indices`, once, as pairs of indices: an
/// edge two triangles share is drawn once, so a blended one is not
/// darker for it.
pub(crate) fn edge_indices(indices: &[u32]) -> Vec<u32> {
    let mut seen = HashSet::new();
    let mut edges = Vec::new();
    for &[x, y, z] in indices.as_chunks::<3>().0 {
        for (a, b) in [(x, y), (y, z), (z, x)] {
            if a != b && seen.insert((a.min(b), a.max(b))) {
                edges.extend([a, b]);
            }
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_list_without_edges_draws_nothing() {
        assert_eq!(
            Wire::Edges.drawn(Some(('e', 6))),
            Some(Drawn::Edges('e', 6))
        );
        assert_eq!(Wire::Edges.drawn(None::<(char, u32)>), None);
        for wire in [Wire::Off, Wire::Polygon] {
            assert_eq!(wire.drawn(Some(('e', 6))), Some(Drawn::Triangles));
            assert_eq!(wire.drawn(None::<(char, u32)>), Some(Drawn::Triangles));
        }
    }

    #[test]
    fn triangles_folded_to_lines_bind_no_edges() {
        // Every triangle repeats a corner, so the one edge left is drawn
        // once; with every corner the same there are none.
        assert_eq!(edge_indices(&[1, 1, 2, 2, 1, 1]), vec![1, 2]);
        let none = edge_indices(&[3, 3, 3]);
        assert!(none.is_empty());
        let count = none.len() as u32;
        assert_eq!(Wire::Edges.drawn(Some(('e', count))), None);
        assert_eq!(
            Wire::Polygon.drawn(Some(('e', count))),
            Some(Drawn::Triangles)
        );
    }

    #[test]
    fn a_shared_edge_is_drawn_once() {
        // Two triangles of a square, sharing the diagonal 0-2.
        let edges = edge_indices(&[0, 1, 2, 0, 2, 3]);
        assert_eq!(edges, vec![0, 1, 1, 2, 2, 0, 2, 3, 3, 0]);
    }

    #[test]
    fn a_triangle_with_no_area_has_no_edge_to_itself() {
        assert_eq!(edge_indices(&[4, 4, 5]), vec![4, 5]);
    }
}
