//! Rays against the baked scene's triangles: a bounding volume hierarchy,
//! and Möller and Trumbore's test at its leaves.

pub(crate) type V3 = [f32; 3];

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(crate) fn mul(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

pub(crate) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

pub(crate) fn normalize(a: V3) -> V3 {
    let l = length(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}

/// A triangle of the scene in world space.
#[derive(Clone, Debug)]
pub(crate) struct Tri {
    pub a: V3,
    pub e1: V3,
    pub e2: V3,
    /// Its front's unit normal: counter-clockwise is the front.
    pub normal: V3,
    /// The surface it is part of.
    pub surface: u32,
    /// The mesh UVs at its corners, for the surface's colour map.
    pub uvs: [[f32; 2]; 3],
}

impl Tri {
    pub fn new(p: [V3; 3], surface: u32, uvs: [[f32; 2]; 3]) -> Self {
        let e1 = sub(p[1], p[0]);
        let e2 = sub(p[2], p[0]);
        Tri {
            a: p[0],
            e1,
            e2,
            normal: normalize(cross(e1, e2)),
            surface,
            uvs,
        }
    }

    fn corners(&self) -> [V3; 3] {
        [self.a, add(self.a, self.e1), add(self.a, self.e2)]
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub t: f32,
    pub tri: u32,
    /// The barycentric weights of the second and third corners.
    pub u: f32,
    pub v: f32,
    /// Whether the ray met the triangle's front.
    pub front: bool,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    min: V3,
    max: V3,
    /// A leaf's first triangle in `order`, or an inner node's first child,
    /// the second following it.
    start: u32,
    /// Triangles in a leaf; 0 for an inner node.
    count: u32,
}

pub(crate) struct Bvh {
    pub tris: Vec<Tri>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

const LEAF: usize = 4;

impl Bvh {
    pub fn new(tris: Vec<Tri>) -> Self {
        let centres: Vec<V3> = tris
            .iter()
            .map(|t| {
                let c = t.corners();
                scale(add(add(c[0], c[1]), c[2]), 1.0 / 3.0)
            })
            .collect();
        let mut bvh = Bvh {
            order: (0..tris.len() as u32).collect(),
            tris,
            nodes: Vec::new(),
        };
        bvh.nodes.push(Node {
            min: [0.0; 3],
            max: [0.0; 3],
            start: 0,
            count: 0,
        });
        bvh.build(0, 0, bvh.order.len(), &centres);
        bvh
    }

    fn build(&mut self, node: usize, start: usize, end: usize, centres: &[V3]) {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        let (mut cmin, mut cmax) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &t in &self.order[start..end] {
            for p in self.tris[t as usize].corners() {
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            }
            let c = centres[t as usize];
            for k in 0..3 {
                cmin[k] = cmin[k].min(c[k]);
                cmax[k] = cmax[k].max(c[k]);
            }
        }
        self.nodes[node].min = min;
        self.nodes[node].max = max;
        if end - start <= LEAF {
            self.nodes[node].start = start as u32;
            self.nodes[node].count = (end - start) as u32;
            return;
        }
        let extent = sub(cmax, cmin);
        let axis = if extent[0] >= extent[1] && extent[0] >= extent[2] {
            0
        } else if extent[1] >= extent[2] {
            1
        } else {
            2
        };
        let mid = start + (end - start) / 2;
        self.order[start..end].select_nth_unstable_by(mid - start, |a, b| {
            centres[*a as usize][axis].total_cmp(&centres[*b as usize][axis])
        });
        let left = self.nodes.len();
        let empty = Node {
            min: [0.0; 3],
            max: [0.0; 3],
            start: 0,
            count: 0,
        };
        self.nodes.push(empty);
        self.nodes.push(empty);
        self.nodes[node].start = left as u32;
        self.nodes[node].count = 0;
        self.build(left, start, mid, centres);
        self.build(left + 1, mid, end, centres);
    }

    /// The nearest triangle the ray meets before `far` that `solid` lets
    /// stop it.
    pub fn closest(
        &self,
        origin: V3,
        dir: V3,
        far: f32,
        solid: &dyn Fn(u32) -> bool,
    ) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut limit = far;
        self.walk(origin, dir, &mut |tri| {
            if let Some(h) = intersect(&self.tris[tri as usize], origin, dir, limit)
                && solid(self.tris[tri as usize].surface)
            {
                limit = h.t;
                best = Some(Hit { tri, ..h });
            }
            limit
        });
        best
    }

    /// Whether anything `solid` lets stop it lies on the ray before `far`.
    pub fn blocked(&self, origin: V3, dir: V3, far: f32, solid: &dyn Fn(u32) -> bool) -> bool {
        let mut found = false;
        self.walk(origin, dir, &mut |tri| {
            if intersect(&self.tris[tri as usize], origin, dir, far).is_some()
                && solid(self.tris[tri as usize].surface)
            {
                found = true;
                return -1.0;
            }
            far
        });
        found
    }

    /// Calls `visit` with each triangle in a box the ray passes through
    /// before the distance `visit` last gave back; below 0 stops.
    fn walk(&self, origin: V3, dir: V3, visit: &mut dyn FnMut(u32) -> f32) {
        if self.tris.is_empty() {
            return;
        }
        let inv = dir.map(|d| 1.0 / d);
        let mut limit = f32::MAX;
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = self.nodes[n];
            if !slab(node.min, node.max, origin, inv, limit) {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                    limit = visit(t);
                    if limit < 0.0 {
                        return;
                    }
                }
            } else {
                stack.push(node.start as usize);
                stack.push(node.start as usize + 1);
            }
        }
    }
}

fn slab(min: V3, max: V3, origin: V3, inv: V3, limit: f32) -> bool {
    let (mut near, mut far) = (0.0f32, limit);
    for k in 0..3 {
        let a = (min[k] - origin[k]) * inv[k];
        let b = (max[k] - origin[k]) * inv[k];
        // NaN where the ray lies in the slab's plane: no bound from it.
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if lo.is_nan() || hi.is_nan() {
            continue;
        }
        near = near.max(lo);
        far = far.min(hi);
        if near > far {
            return false;
        }
    }
    true
}

/// Möller and Trumbore: where the ray meets the triangle, either side, past
/// 0 and before `far`.
fn intersect(t: &Tri, origin: V3, dir: V3, far: f32) -> Option<Hit> {
    let p = cross(dir, t.e2);
    let det = dot(t.e1, p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(origin, t.a);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, t.e1);
    let v = dot(dir, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let d = dot(t.e2, q) * inv;
    if d <= 0.0 || d >= far {
        return None;
    }
    Some(Hit {
        t: d,
        tri: 0,
        u,
        v,
        front: det > 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(z: f32, surface: u32) -> [Tri; 2] {
        let uv = [[0.0; 2]; 3];
        [
            Tri::new(
                [[-1.0, -1.0, z], [1.0, -1.0, z], [1.0, 1.0, z]],
                surface,
                uv,
            ),
            Tri::new(
                [[-1.0, -1.0, z], [1.0, 1.0, z], [-1.0, 1.0, z]],
                surface,
                uv,
            ),
        ]
    }

    #[test]
    fn the_nearest_of_many_is_met_and_from_its_side() {
        let mut tris = Vec::new();
        for i in 0..20 {
            tris.extend(quad(i as f32, i));
        }
        let bvh = Bvh::new(tris);
        let all = |_| true;
        let hit = bvh
            .closest([0.2, 0.1, 30.0], [0.0, 0.0, -1.0], f32::MAX, &all)
            .unwrap();
        assert_eq!(bvh.tris[hit.tri as usize].surface, 19);
        assert!((hit.t - 11.0).abs() < 1e-4);
        assert!(hit.front, "counter-clockwise seen from +z is the front");
        let back = bvh
            .closest([0.2, 0.1, -5.0], [0.0, 0.0, 1.0], f32::MAX, &all)
            .unwrap();
        assert_eq!(bvh.tris[back.tri as usize].surface, 0);
        assert!(!back.front);
        // What `solid` lets by does not stop a ray.
        let hit = bvh
            .closest([0.2, 0.1, 30.0], [0.0, 0.0, -1.0], f32::MAX, &|s| s < 10)
            .unwrap();
        assert_eq!(bvh.tris[hit.tri as usize].surface, 9);
        assert!(bvh.blocked([0.0, 0.0, 30.0], [0.0, 0.0, -1.0], 12.0, &all));
        assert!(!bvh.blocked([0.0, 0.0, 30.0], [0.0, 0.0, -1.0], 10.0, &all));
        assert!(!bvh.blocked([5.0, 0.0, 30.0], [0.0, 0.0, -1.0], 100.0, &all));
    }
}
