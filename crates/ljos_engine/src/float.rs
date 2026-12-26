//! The `f64` and `f32` functions std has and core does not, from `libm`,
//! for a build without the standard library. A module that calls them
//! imports [`FloatExt`] with [`float_methods!`], and only then
//! (`#[cfg(not(feature = "std"))]`): with std the inherent methods are the
//! ones called.
//!
//! Each is the function std documents for the method, so script and binding
//! arithmetic means the same on a device. Where std gives no exact answer
//! (the transcendental functions, `powi`), a device may differ from a
//! desktop in the last bit, as two desktops' C libraries may.

/// Imports [`FloatExt`] into the module it is called in.
///
/// A build without `std` for a system that has one (the memory gate's) finds
/// std's own methods all the same, which leaves the import unused there. This
/// is the one place that allows it, and only there: on a target with no
/// system (`check:nostd`'s) a module that imports the trait and calls none of
/// its methods is still told so.
macro_rules! float_methods {
    () => {
        #[cfg_attr(not(target_os = "none"), allow(unused_imports))]
        use $crate::float::FloatExt as _;
    };
}
pub(crate) use float_methods;

pub(crate) trait FloatExt: Sized {
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    fn round(self) -> Self;
    fn trunc(self) -> Self;
    fn fract(self) -> Self;
    fn sqrt(self) -> Self;
    fn cbrt(self) -> Self;
    fn powi(self, n: i32) -> Self;
    fn powf(self, n: Self) -> Self;
    fn exp(self) -> Self;
    fn ln(self) -> Self;
    fn log(self, base: Self) -> Self;
    fn log10(self) -> Self;
    fn log2(self) -> Self;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn tan(self) -> Self;
    fn asin(self) -> Self;
    fn acos(self) -> Self;
    fn atan(self) -> Self;
    fn atan2(self, other: Self) -> Self;
    fn hypot(self, other: Self) -> Self;
    fn rem_euclid(self, rhs: Self) -> Self;
    fn mul_add(self, a: Self, b: Self) -> Self;
}

macro_rules! float_ext {
    ($t:ty, $floor:ident, $ceil:ident, $round:ident, $trunc:ident, $sqrt:ident, $cbrt:ident,
     $pow:ident, $exp:ident, $ln:ident, $log10:ident, $log2:ident, $sin:ident, $cos:ident,
     $tan:ident, $asin:ident, $acos:ident, $atan:ident, $atan2:ident, $hypot:ident, $fma:ident,
     $fabs:ident) => {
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
            fn trunc(self) -> Self {
                libm::$trunc(self)
            }
            fn fract(self) -> Self {
                self - libm::$trunc(self)
            }
            fn sqrt(self) -> Self {
                libm::$sqrt(self)
            }
            fn cbrt(self) -> Self {
                libm::$cbrt(self)
            }
            fn powi(self, n: i32) -> Self {
                libm::$pow(self, n as $t)
            }
            fn powf(self, n: Self) -> Self {
                libm::$pow(self, n)
            }
            fn exp(self) -> Self {
                libm::$exp(self)
            }
            fn ln(self) -> Self {
                libm::$ln(self)
            }
            fn log(self, base: Self) -> Self {
                libm::$ln(self) / libm::$ln(base)
            }
            fn log10(self) -> Self {
                libm::$log10(self)
            }
            fn log2(self) -> Self {
                libm::$log2(self)
            }
            fn sin(self) -> Self {
                libm::$sin(self)
            }
            fn cos(self) -> Self {
                libm::$cos(self)
            }
            fn tan(self) -> Self {
                libm::$tan(self)
            }
            fn asin(self) -> Self {
                libm::$asin(self)
            }
            fn acos(self) -> Self {
                libm::$acos(self)
            }
            fn atan(self) -> Self {
                libm::$atan(self)
            }
            fn atan2(self, other: Self) -> Self {
                libm::$atan2(self, other)
            }
            fn hypot(self, other: Self) -> Self {
                libm::$hypot(self, other)
            }
            fn rem_euclid(self, rhs: Self) -> Self {
                let r = self % rhs;
                if r < 0.0 { r + libm::$fabs(rhs) } else { r }
            }
            fn mul_add(self, a: Self, b: Self) -> Self {
                libm::$fma(self, a, b)
            }
        }
    };
}

float_ext!(
    f64, floor, ceil, round, trunc, sqrt, cbrt, pow, exp, log, log10, log2, sin, cos, tan, asin,
    acos, atan, atan2, hypot, fma, fabs
);
float_ext!(
    f32, floorf, ceilf, roundf, truncf, sqrtf, cbrtf, powf, expf, logf, log10f, log2f, sinf, cosf,
    tanf, asinf, acosf, atanf, atan2f, hypotf, fmaf, fabsf
);
