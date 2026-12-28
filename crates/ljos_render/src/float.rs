//! The `f64` and `f32` functions std has and core does not, from `libm`,
//! for a build without the standard library. A module that calls them
//! imports [`FloatExt`] only then (`#[cfg(not(feature = "std"))]`): with std
//! the inherent methods are the ones called, so a desktop draws what it drew.
//! They are also called in a build without the `std` feature that links std
//! for another crate (a panel's program, on Linux): the import is then
//! unused, which is no mistake.
//!
//! Each is the function std documents for the method. Where std gives no
//! exact answer (`exp`, `atan2`), a device may differ from a desktop in the
//! last bit, which no pixel shows.

#[allow(dead_code)]
pub(crate) trait FloatExt: Sized {
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    fn round(self) -> Self;
    fn sqrt(self) -> Self;
    fn exp(self) -> Self;
    fn atan2(self, other: Self) -> Self;
    fn rem_euclid(self, rhs: Self) -> Self;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
}

macro_rules! float_ext {
    ($t:ty, $floor:ident, $ceil:ident, $round:ident, $sqrt:ident, $exp:ident, $atan2:ident,
     $fabs:ident, $sin:ident, $cos:ident) => {
        impl FloatExt for $t {
            fn floor(self) -> Self {
                libm::$floor(self)
            }
            fn ceil(self) -> Self {
                libm::$ceil(self)
            }
            fn round(self) -> Self {
                libm::$round(self)
            }
            fn sqrt(self) -> Self {
                libm::$sqrt(self)
            }
            fn exp(self) -> Self {
                libm::$exp(self)
            }
            fn atan2(self, other: Self) -> Self {
                libm::$atan2(self, other)
            }
            fn rem_euclid(self, rhs: Self) -> Self {
                let r = self % rhs;
                if r < 0.0 { r + libm::$fabs(rhs) } else { r }
            }
            fn sin(self) -> Self {
                libm::$sin(self)
            }
            fn cos(self) -> Self {
                libm::$cos(self)
            }
        }
    };
}

float_ext!(f64, floor, ceil, round, sqrt, exp, atan2, fabs, sin, cos);
float_ext!(
    f32, floorf, ceilf, roundf, sqrtf, expf, atan2f, fabsf, sinf, cosf
);
