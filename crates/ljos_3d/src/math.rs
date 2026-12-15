//! The little linear algebra a scene needs, in Qt Quick 3D's conventions:
//! a right-handed space with Y up, and Euler angles in degrees applied
//! about Z, then X, then Y.
//!
//! Its own rather than a math crate's because the scene needs a dozen
//! operations, and every one of them is checked against what Qt documents.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    pub const ONE: Vec3 = Vec3::new(1.0, 1.0, 1.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }

    pub fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// The zero vector stays zero rather than becoming NaN.
    pub fn normalized(self) -> Vec3 {
        let l = self.length();
        if l > 0.0 { self * (1.0 / l) } else { self }
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    fn mul(self, s: f32) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

/// A unit quaternion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Default for Quat {
    fn default() -> Self {
        Quat::IDENTITY
    }
}

impl Quat {
    pub const IDENTITY: Quat = Quat {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    pub fn from_axis_angle(axis: Vec3, radians: f32) -> Quat {
        let a = axis.normalized();
        let (s, c) = (radians * 0.5).sin_cos();
        Quat {
            x: a.x * s,
            y: a.y * s,
            z: a.z * s,
            w: c,
        }
    }

    /// `Node.eulerRotation`: degrees about X, Y and Z, which Qt documents as
    /// applied in the order Z, X, Y.
    pub fn from_euler_degrees(e: Vec3) -> Quat {
        let rx = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), e.x.to_radians());
        let ry = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), e.y.to_radians());
        let rz = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), e.z.to_radians());
        ry * rx * rz
    }

    /// The `eulerRotation` that gives this rotation: degrees about X, Y
    /// and Z, X within ±90°. Where X is ±90° the Z turn is folded into Y.
    pub fn to_euler_degrees(self) -> Vec3 {
        let Quat { x, y, z, w } = self;
        // The rotation matrix's entries that Y·X·Z leaves simple.
        let m12 = 2.0 * (y * z - w * x);
        let m02 = 2.0 * (x * z + w * y);
        let m22 = 1.0 - 2.0 * (x * x + y * y);
        let m10 = 2.0 * (x * y + w * z);
        let m11 = 1.0 - 2.0 * (x * x + z * z);
        let ax = (-m12).clamp(-1.0, 1.0).asin();
        let (ay, az) = if m12.abs() < 0.999_999 {
            (m02.atan2(m22), m10.atan2(m11))
        } else {
            let m20 = 2.0 * (x * z - w * y);
            let m00 = 1.0 - 2.0 * (y * y + z * z);
            ((-m20).atan2(m00), 0.0)
        };
        Vec3::new(ax.to_degrees(), ay.to_degrees(), az.to_degrees())
    }

    /// The inverse of a unit quaternion: the same turn the other way.
    pub fn conjugate(self) -> Quat {
        Quat {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }

    pub fn rotate(self, v: Vec3) -> Vec3 {
        let u = Vec3::new(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }
}

impl Mul for Quat {
    type Output = Quat;
    fn mul(self, o: Quat) -> Quat {
        Quat {
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        }
    }
}

/// Column-major, as WGSL reads a `mat4x4<f32>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [[f32; 4]; 4]);

impl Default for Mat4 {
    fn default() -> Self {
        Mat4::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    /// Scale, then rotate, then translate: a `Node`'s local transform.
    pub fn from_trs(t: Vec3, r: Quat, s: Vec3) -> Mat4 {
        let x = r.rotate(Vec3::new(s.x, 0.0, 0.0));
        let y = r.rotate(Vec3::new(0.0, s.y, 0.0));
        let z = r.rotate(Vec3::new(0.0, 0.0, s.z));
        Mat4([
            [x.x, x.y, x.z, 0.0],
            [y.x, y.y, y.z, 0.0],
            [z.x, z.y, z.z, 0.0],
            [t.x, t.y, t.z, 1.0],
        ])
    }

    /// A right-handed perspective onto wgpu's clip space, whose depth runs
    /// from 0 at `near` to 1 at `far`. `fov_y` in radians.
    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let f = 1.0 / (fov_y * 0.5).tan();
        let r = far / (near - far);
        Mat4([
            [f / aspect, 0.0, 0.0, 0.0],
            [0.0, f, 0.0, 0.0],
            [0.0, 0.0, r, -1.0],
            [0.0, 0.0, r * near, 0.0],
        ])
    }

    /// A right-handed perspective whose view's edges cross the near plane
    /// at `left`, `right`, `bottom` and `top`, depth 0 at `near` and 1 at
    /// `far`. Edges that meet give a projection that draws nothing, as
    /// does one too narrow for an `f32` to hold.
    pub fn frustum(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
        // In f64, so spans and sums past what an f32 holds, as of edges at
        // 2e38 and 3e38, still give the ratios an f32 does.
        let [left, right, bottom, top, near, far] =
            [left, right, bottom, top, near, far].map(f64::from);
        let (w, h, d) = (right - left, top - bottom, near - far);
        let nothing = Mat4([[0.0; 4]; 4]);
        // Only a span of none is empty: a small frustum is a frustum, its
        // entries ratios of its spans, whatever their size.
        if w == 0.0 || h == 0.0 || d == 0.0 {
            return nothing;
        }
        let r = far / d;
        let m = Mat4(
            [
                [2.0 * near / w, 0.0, 0.0, 0.0],
                [0.0, 2.0 * near / h, 0.0, 0.0],
                [(right + left) / w, (top + bottom) / h, r, -1.0],
                [0.0, 0.0, r * near, 0.0],
            ]
            .map(|c| c.map(|v| v as f32)),
        );
        if m.0.iter().flatten().all(|x| x.is_finite()) {
            m
        } else {
            nothing
        }
    }

    /// A right-handed orthographic projection with depth 0 at `near` and 1
    /// at `far`, `width` by `height` scene units across.
    pub fn orthographic(width: f32, height: f32, near: f32, far: f32) -> Mat4 {
        let r = 1.0 / (near - far);
        Mat4([
            [2.0 / width, 0.0, 0.0, 0.0],
            [0.0, 2.0 / height, 0.0, 0.0],
            [0.0, 0.0, r, 0.0],
            [0.0, 0.0, r * near, 1.0],
        ])
    }

    pub fn translation(&self) -> Vec3 {
        Vec3::new(self.0[3][0], self.0[3][1], self.0[3][2])
    }

    /// Where the local -Z axis points: the way a camera looks and a
    /// directional light shines.
    pub fn forward(&self) -> Vec3 {
        -Vec3::new(self.0[2][0], self.0[2][1], self.0[2][2]).normalized()
    }

    pub fn transform_vector(&self, v: Vec3) -> Vec3 {
        let m = &self.0;
        Vec3::new(
            m[0][0] * v.x + m[1][0] * v.y + m[2][0] * v.z,
            m[0][1] * v.x + m[1][1] * v.y + m[2][1] * v.z,
            m[0][2] * v.x + m[1][2] * v.y + m[2][2] * v.z,
        )
    }

    /// A point through an affine transform: rotated, scaled and moved.
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        self.transform_vector(p) + self.translation()
    }

    /// A point through a projection: its homogeneous coordinates, before
    /// the divide by `w`, which is the caller's to do or refuse.
    pub fn project(&self, p: Vec3) -> [f32; 4] {
        let m = &self.0;
        std::array::from_fn(|r| m[0][r] * p.x + m[1][r] * p.y + m[2][r] * p.z + m[3][r])
    }

    /// The matrix scaled by a power of two, which is exact, to bring its
    /// largest entry to between 1 and 2, and that power, in two halves.
    /// `None` for one with an entry that is not finite or none but zeros.
    fn normalized(&self) -> Option<(Mat4, [f32; 2])> {
        if self.0.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let largest = self.0.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
        if largest == 0.0 {
            return None;
        }
        // In two halves, as 2^k alone overflows for a subnormal largest;
        // the halves are applied one after the other, never multiplied.
        let k = -(largest.log2().floor() as i32);
        let (a, b) = (2f32.powi(k / 2), 2f32.powi(k - k / 2));
        Some((Mat4(self.0.map(|c| c.map(|v| v * a * b))), [a, b]))
    }

    /// The inverse of a projection, whose scale as a whole changes nothing
    /// it draws, up to a scale of its own: that of the matrix brought to a
    /// largest entry near 1, so it is found even where [`Mat4::inverse`]'s
    /// entries would be more than an f32 holds. What it maps to is scaled
    /// by as much, which dividing by its `w` takes away again.
    pub fn inverse_projective(&self) -> Option<Mat4> {
        self.balanced_inverse().map(|(inv, _)| inv)
    }

    /// The inverse of the matrix brought to a largest entry near 1, and
    /// the power of two that took, in halves; or, where that leaves the
    /// determinant too small for an f32, the inverse of the matrix as it
    /// is, scaled by nothing. A projection with planes far out, as at a
    /// near of 1e15, has entries 2^52 apart: brought near 1, the smallest
    /// are near 2^-51, while as it is its determinant is near 4e15.
    fn balanced_inverse(&self) -> Option<(Mat4, [f32; 2])> {
        let (m, scale) = self.normalized()?;
        m.cofactor_inverse()
            .map(|inv| (inv, scale))
            .or_else(|| Some((self.cofactor_inverse()?, [1.0, 1.0])))
    }

    /// `None` for a singular matrix: a node scaled to nothing in some
    /// axis, which draws nothing and lights nothing. Only a determinant of
    /// exactly nothing counts: a projection's is tiny but sound (an
    /// orthographic one 200 pixels wide with a far plane at 10000 has
    /// 2e-8), and so is a node's scaled to a thousandth, or a projection
    /// multiplied through by 2^-35, which draws the same picture.
    ///
    /// The matrix is brought to a largest entry near 1 by a power of two
    /// first, so its determinant, which goes with the fourth power of its
    /// scale, is never too small or too large for an f32 while its
    /// inverse's entries are not; the inverse found is scaled back by the
    /// same power, which is exact. `None` too where they are. One whose
    /// entries lie too far apart for that is inverted as it is.
    pub fn inverse(&self) -> Option<Mat4> {
        let (inv, [a, b]) = self.balanced_inverse()?;
        let inv = Mat4(inv.0.map(|c| c.map(|v| v * a * b)));
        inv.0.iter().flatten().all(|v| v.is_finite()).then_some(inv)
    }

    fn cofactor_inverse(&self) -> Option<Mat4> {
        let m = self.0;
        let a = |c: usize, r: usize| m[c][r];
        let mut inv = [[0.0f32; 4]; 4];
        // Cofactors, written out: a 4×4 inverse is small enough not to
        // need a decomposition.
        let s0 = a(0, 0) * a(1, 1) - a(1, 0) * a(0, 1);
        let s1 = a(0, 0) * a(1, 2) - a(1, 0) * a(0, 2);
        let s2 = a(0, 0) * a(1, 3) - a(1, 0) * a(0, 3);
        let s3 = a(0, 1) * a(1, 2) - a(1, 1) * a(0, 2);
        let s4 = a(0, 1) * a(1, 3) - a(1, 1) * a(0, 3);
        let s5 = a(0, 2) * a(1, 3) - a(1, 2) * a(0, 3);
        let c5 = a(2, 2) * a(3, 3) - a(3, 2) * a(2, 3);
        let c4 = a(2, 1) * a(3, 3) - a(3, 1) * a(2, 3);
        let c3 = a(2, 1) * a(3, 2) - a(3, 1) * a(2, 2);
        let c2 = a(2, 0) * a(3, 3) - a(3, 0) * a(2, 3);
        let c1 = a(2, 0) * a(3, 2) - a(3, 0) * a(2, 2);
        let c0 = a(2, 0) * a(3, 1) - a(3, 0) * a(2, 1);
        let det = s0 * c5 - s1 * c4 + s2 * c3 + s3 * c2 - s4 * c1 + s5 * c0;
        if !det.is_normal() {
            return None;
        }
        let d = 1.0 / det;
        inv[0][0] = (a(1, 1) * c5 - a(1, 2) * c4 + a(1, 3) * c3) * d;
        inv[0][1] = (-a(0, 1) * c5 + a(0, 2) * c4 - a(0, 3) * c3) * d;
        inv[0][2] = (a(3, 1) * s5 - a(3, 2) * s4 + a(3, 3) * s3) * d;
        inv[0][3] = (-a(2, 1) * s5 + a(2, 2) * s4 - a(2, 3) * s3) * d;
        inv[1][0] = (-a(1, 0) * c5 + a(1, 2) * c2 - a(1, 3) * c1) * d;
        inv[1][1] = (a(0, 0) * c5 - a(0, 2) * c2 + a(0, 3) * c1) * d;
        inv[1][2] = (-a(3, 0) * s5 + a(3, 2) * s2 - a(3, 3) * s1) * d;
        inv[1][3] = (a(2, 0) * s5 - a(2, 2) * s2 + a(2, 3) * s1) * d;
        inv[2][0] = (a(1, 0) * c4 - a(1, 1) * c2 + a(1, 3) * c0) * d;
        inv[2][1] = (-a(0, 0) * c4 + a(0, 1) * c2 - a(0, 3) * c0) * d;
        inv[2][2] = (a(3, 0) * s4 - a(3, 1) * s2 + a(3, 3) * s0) * d;
        inv[2][3] = (-a(2, 0) * s4 + a(2, 1) * s2 - a(2, 3) * s0) * d;
        inv[3][0] = (-a(1, 0) * c3 + a(1, 1) * c1 - a(1, 2) * c0) * d;
        inv[3][1] = (a(0, 0) * c3 - a(0, 1) * c1 + a(0, 2) * c0) * d;
        inv[3][2] = (-a(3, 0) * s3 + a(3, 1) * s1 - a(3, 2) * s0) * d;
        inv[3][3] = (a(2, 0) * s3 - a(2, 1) * s1 + a(2, 2) * s0) * d;
        // A normal determinant does not keep every entry in range: one
        // brought near 1 from diag(1792, 1792, 1792, 2^-118) has an entry
        // past f32::MAX, where the matrix as it is inverts.
        inv.iter()
            .flatten()
            .all(|v| v.is_finite())
            .then_some(Mat4(inv))
    }

    /// The matrix that carries normals: the inverse transpose of the upper
    /// 3×3, so a non-uniform scale does not tilt them. Padded to 4×4 for
    /// WGSL's alignment.
    pub fn normal_matrix(&self) -> Mat4 {
        let Some(inv) = self.inverse() else {
            return Mat4::IDENTITY;
        };
        let i = inv.0;
        Mat4([
            [i[0][0], i[1][0], i[2][0], 0.0],
            [i[0][1], i[1][1], i[2][1], 0.0],
            [i[0][2], i[1][2], i[2][2], 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }
}

impl Mul for Mat4 {
    type Output = Mat4;
    fn mul(self, o: Mat4) -> Mat4 {
        let mut r = [[0.0f32; 4]; 4];
        for (c, col) in r.iter_mut().enumerate() {
            for (row, cell) in col.iter_mut().enumerate() {
                *cell = (0..4).map(|k| self.0[k][row] * o.0[c][k]).sum();
            }
        }
        Mat4(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn a_tiny_frustum_still_projects() {
        let m = Mat4::frustum(-1e-8, 1e-8, -1e-8, 1e-8, 1e-8, 1e-6);
        assert!((m.0[0][0] - 1.0).abs() < 1e-5, "{:?}", m.0);
        assert!((m.0[1][1] - 1.0).abs() < 1e-5, "{:?}", m.0);
        assert_eq!(m.0[2][3], -1.0);
    }

    #[test]
    fn a_frustum_with_a_span_of_none_draws_nothing() {
        let nothing = Mat4([[0.0; 4]; 4]);
        assert_eq!(Mat4::frustum(1.0, 1.0, -1.0, 1.0, 1.0, 10.0), nothing);
        assert_eq!(Mat4::frustum(-1.0, 1.0, 2.0, 2.0, 1.0, 10.0), nothing);
        assert_eq!(Mat4::frustum(-1.0, 1.0, -1.0, 1.0, 5.0, 5.0), nothing);
        // So narrow its entries are more than an f32 holds.
        assert_eq!(Mat4::frustum(0.0, 1e-45, -1.0, 1.0, 1e30, 1e31), nothing);
    }

    #[test]
    fn a_frustum_with_edges_past_an_f32_s_span_keeps_its_ratios() {
        // 3e38 - 2e38 and 3e38 + 2e38 are more than an f32 holds, their
        // ratio is not (review on #1421).
        let m = Mat4::frustum(2e38, 3e38, -1.0, 1.0, 1.0, 10.0);
        assert!(m.0.iter().flatten().all(|x| x.is_finite()));
        assert!((m.0[2][0] - 5.0).abs() < 1e-5, "{:?}", m);
        assert!(m.0[0][0] > 0.0);
    }

    #[test]
    fn a_translation_far_from_its_unit_scale_still_inverts() {
        // Entries 2^32 apart cannot both come near 1 by one power of two,
        // so the matrix is inverted as it is (review on #1421).
        let far = 4_294_967_296.0;
        let mut m = Mat4::IDENTITY;
        m.0[3] = [far, -far, far, 1.0];
        let inv = m.inverse().expect("a translation inverts");
        assert_eq!(inv.0[3], [-far, far, -far, 1.0]);
        assert!(m.inverse_projective().is_some());
    }

    #[test]
    fn a_matrix_whose_balanced_inverse_overflows_inverts_as_it_is() {
        // Brought near 1 it is diag(1.75, 1.75, 1.75, 2^-128), whose
        // inverse's last entry is past f32::MAX (review on #1421).
        let tiny = 2f32.powi(-118);
        let mut m = Mat4::IDENTITY;
        for i in 0..3 {
            m.0[i][i] = 1792.0;
        }
        m.0[3][3] = tiny;
        let inv = m.inverse().expect("the true inverse fits");
        assert!(inv.0.iter().flatten().all(|v| v.is_finite()));
        assert!((inv.0[0][0] * 1792.0 - 1.0).abs() < 1e-6);
        assert!((inv.0[3][3] * tiny - 1.0).abs() < 1e-6);
        let p = m.inverse_projective().expect("a projective inverse");
        assert!(p.0.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn yaw_turns_forward_towards_minus_x() {
        // A camera turned 90° about Y (eulerRotation.y: 90) looks along -X,
        // as Qt's right-handed space has it.
        let m = Mat4::from_trs(
            Vec3::ZERO,
            Quat::from_euler_degrees(Vec3::new(0.0, 90.0, 0.0)),
            Vec3::ONE,
        );
        assert!(
            close(m.forward(), Vec3::new(-1.0, 0.0, 0.0)),
            "{:?}",
            m.forward()
        );
    }

    #[test]
    fn euler_angles_come_back_from_the_quaternion() {
        for e in [
            Vec3::new(30.0, 45.0, 10.0),
            Vec3::new(-80.0, 170.0, -120.0),
            Vec3::new(0.0, -90.0, 0.0),
        ] {
            let back = Quat::from_euler_degrees(e).to_euler_degrees();
            assert!(
                (back.x - e.x).abs() < 1e-3
                    && (back.y - e.y).abs() < 1e-3
                    && (back.z - e.z).abs() < 1e-3,
                "{e:?} came back as {back:?}"
            );
        }
    }

    #[test]
    fn euler_order_is_z_then_x_then_y() {
        let q = Quat::from_euler_degrees(Vec3::new(90.0, 90.0, 0.0));
        // X first turns +Y into +Z, Y then turns +Z into +X.
        assert!(close(
            q.rotate(Vec3::new(0.0, 1.0, 0.0)),
            Vec3::new(1.0, 0.0, 0.0)
        ));
    }

    #[test]
    fn a_projection_with_planes_far_out_inverts() {
        // Near 1e15 and far 2e15: brought near 1 as a whole, its smallest
        // entries are near 2^-51.
        let p = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 1e15, 2e15);
        let at = Vec3::new(2e14, -1e14, -1.5e15);
        let [x, y, z, w] = p.project(at);
        for (name, inv) in [
            ("inverse", p.inverse()),
            ("projective", p.inverse_projective()),
        ] {
            let inv = inv.unwrap_or_else(|| panic!("{name}: no inverse"));
            let [bx, by, bz, bw] = inv.project(Vec3::new(x / w, y / w, z / w));
            let back = Vec3::new(bx / bw, by / bw, bz / bw);
            assert!(
                (back - at).length() < 1e-4 * at.length(),
                "{name}: {back:?}"
            );
        }
    }

    #[test]
    fn a_projection_scaled_down_inverts_to_its_inverse_scaled_up() {
        // Qt's rows (1,0,0.5,0; 0,2,0,0; 0,0,-11/9,-2000/9; 0,0,-1,0):
        // its determinant times 2^-140 is less than an f32 holds.
        let proj = Mat4([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 2.0, 0.0, 0.0],
            [0.5, 0.0, -11.0 / 9.0, -1.0],
            [0.0, 0.0, -2000.0 / 9.0, 0.0],
        ]);
        let want = proj.inverse().unwrap();
        for e in [-35, -60, 30] {
            let k = 2f32.powi(e);
            let got = Mat4(proj.0.map(|c| c.map(|v| v * k)))
                .inverse()
                .unwrap_or_else(|| panic!("2^{e}: no inverse"));
            let back = Mat4(got.0.map(|c| c.map(|v| v * k)));
            assert_eq!(back, want, "2^{e}: a power of two scales exactly");
        }
    }

    #[test]
    fn a_matrix_scaled_past_what_its_inverse_can_hold_has_none() {
        let tiny = Mat4(std::array::from_fn(|c| {
            std::array::from_fn(|r| if c == r { 1e-39 } else { 0.0 })
        }));
        assert_eq!(tiny.inverse(), None, "1e39 is more than an f32 holds");
        assert!(tiny.inverse_projective().is_some());
    }

    /// 4e-39 is brought to near 1 by 2^128, which an f32 does not hold
    /// though its inverse, 2.5e38, is held.
    #[test]
    fn a_matrix_scaled_by_more_than_an_f32_holds_still_inverts() {
        let tiny = Mat4(std::array::from_fn(|c| {
            std::array::from_fn(|r| if c == r { 4e-39 } else { 0.0 })
        }));
        let inv = tiny.inverse().expect("2.5e38 is less than f32::MAX");
        for i in 0..4 {
            assert!((inv.0[i][i] * tiny.0[i][i] - 1.0).abs() < 1e-5, "{inv:?}");
        }
    }

    #[test]
    fn a_matrix_with_an_entry_not_a_number_has_no_inverse() {
        let mut m = Mat4::IDENTITY;
        m.0[0][1] = f32::NAN;
        assert!(m.normalized().is_none());
        assert_eq!(m.inverse(), None);
        assert_eq!(m.inverse_projective(), None);
    }

    #[test]
    fn inverse_undoes_a_transform() {
        let m = Mat4::from_trs(
            Vec3::new(10.0, -4.0, 300.0),
            Quat::from_euler_degrees(Vec3::new(30.0, 45.0, 10.0)),
            Vec3::new(2.0, 1.0, 0.5),
        );
        let id = m * m.inverse().unwrap();
        for c in 0..4 {
            for r in 0..4 {
                let want = if c == r { 1.0 } else { 0.0 };
                assert!((id.0[c][r] - want).abs() < 1e-4, "{id:?}");
            }
        }
    }
}
