//! Easing curves, as the desktop's (`ljos_quick::animation::easing`) are:
//! the Penner equations, Qt's `InCurve`, `OutCurve`, `SineCurve` and
//! `CosineCurve`, and a cubic Bezier spline, worked out with `libm` so a
//! device without a floating-point library gives the same numbers. The
//! tests hold them to the values measured on qml6 that the desktop's are
//! held to.

use core::f64::consts::{FRAC_PI_2, PI, TAU};

use alloc::vec;
use alloc::vec::Vec;

use crate::EnumTable;

/// `Easing.Type`, in the documented order.
pub const NAMES: [&str; 46] = [
    "Linear",
    "InQuad",
    "OutQuad",
    "InOutQuad",
    "OutInQuad",
    "InCubic",
    "OutCubic",
    "InOutCubic",
    "OutInCubic",
    "InQuart",
    "OutQuart",
    "InOutQuart",
    "OutInQuart",
    "InQuint",
    "OutQuint",
    "InOutQuint",
    "OutInQuint",
    "InSine",
    "OutSine",
    "InOutSine",
    "OutInSine",
    "InExpo",
    "OutExpo",
    "InOutExpo",
    "OutInExpo",
    "InCirc",
    "OutCirc",
    "InOutCirc",
    "OutInCirc",
    "InElastic",
    "OutElastic",
    "InOutElastic",
    "OutInElastic",
    "InBack",
    "OutBack",
    "InOutBack",
    "OutInBack",
    "InBounce",
    "OutBounce",
    "InOutBounce",
    "OutInBounce",
    "InCurve",
    "OutCurve",
    "SineCurve",
    "CosineCurve",
    "BezierSpline",
];

/// `Easing.BezierSpline`.
pub const BEZIER_SPLINE: i32 = 45;

pub(crate) fn easing_enums() -> EnumTable {
    vec![(
        "Type",
        NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| (*n, i as i64))
            .collect(),
    )]
}

/// One easing curve with its parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// `Easing.Type`.
    pub ty: i32,
    pub amplitude: f64,
    pub overshoot: f64,
    pub period: f64,
    /// `bezierCurve`: `c1x, c1y, c2x, c2y, endx, endy` per segment.
    pub bezier: Vec<f64>,
}

impl Default for Curve {
    fn default() -> Self {
        Curve {
            ty: 0,
            amplitude: 1.0,
            overshoot: 1.70158,
            period: 0.3,
            bezier: Vec::new(),
        }
    }
}

fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

fn sin(x: f64) -> f64 {
    libm::sin(x)
}

impl Curve {
    /// The eased progress at `t` in 0..=1.
    pub fn value(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        let (a, p, s) = (self.amplitude, self.period, self.overshoot);
        let quad = |t: f64| t * t;
        let cubic = |t: f64| t * t * t;
        let quart = |t: f64| t * t * t * t;
        let quint = |t: f64| t * t * t * t * t;
        match self.ty {
            1 => quad(t),
            2 => out(t, quad),
            3 => in_out(t, quad),
            4 => out_in(t, quad),
            5 => cubic(t),
            6 => out(t, cubic),
            7 => in_out(t, cubic),
            8 => out_in(t, cubic),
            9 => quart(t),
            10 => out(t, quart),
            11 => in_out(t, quart),
            12 => out_in(t, quart),
            13 => quint(t),
            14 => out(t, quint),
            15 => in_out(t, quint),
            16 => out_in(t, quint),
            17 => in_sine(t),
            18 => out(t, in_sine),
            19 => in_out(t, in_sine),
            20 => out_in(t, in_sine),
            21 => in_expo(t),
            22 => out_expo(t),
            23 => in_out_expo(t),
            24 => {
                if t < 0.5 {
                    out_expo(2.0 * t) / 2.0
                } else {
                    in_expo(2.0 * t - 1.0) / 2.0 + 0.5
                }
            }
            25 => in_circ(t),
            26 => out(t, in_circ),
            27 => in_out(t, in_circ),
            28 => out_in(t, in_circ),
            29 => in_elastic(t, 0.0, 1.0, a, p),
            30 => out_elastic(t, 1.0, a, p),
            31 => in_out_elastic(t, a, p),
            32 => {
                if t < 0.5 {
                    out_elastic(2.0 * t, 0.5, a, p)
                } else {
                    in_elastic(2.0 * t - 1.0, 0.5, 0.5, a, p)
                }
            }
            33 => in_back(t, s),
            34 => out_back(t, s),
            35 => in_out_back(t, s),
            36 => {
                if t < 0.5 {
                    out_back(2.0 * t, s) / 2.0
                } else {
                    in_back(2.0 * t - 1.0, s) / 2.0 + 0.5
                }
            }
            37 => in_bounce(t, a),
            38 => bounce(t, 1.0, a),
            39 => {
                if t < 0.5 {
                    in_bounce(2.0 * t, a) / 2.0
                } else if t == 1.0 {
                    1.0
                } else {
                    bounce(2.0 * t - 1.0, 1.0, a) / 2.0 + 0.5
                }
            }
            40 => {
                if t < 0.5 {
                    bounce(2.0 * t, 0.5, a)
                } else {
                    1.0 - bounce(2.0 - 2.0 * t, 0.5, a)
                }
            }
            41 => in_curve(t),
            42 => 1.0 - in_curve(1.0 - t),
            43 => (sin(t * TAU - FRAC_PI_2) + 1.0) / 2.0,
            44 => (libm::cos(t * TAU - FRAC_PI_2) + 1.0) / 2.0,
            BEZIER_SPLINE => bezier(&self.bezier, t),
            // Linear, and what is not a curve.
            _ => t,
        }
    }
}

/// The mirrored curve: fast where `f` is slow.
fn out(t: f64, f: impl Fn(f64) -> f64) -> f64 {
    1.0 - f(1.0 - t)
}

/// `f` over the first half, its mirror over the second.
fn in_out(t: f64, f: impl Fn(f64) -> f64) -> f64 {
    if t < 0.5 {
        f(2.0 * t) / 2.0
    } else {
        1.0 - f(2.0 - 2.0 * t) / 2.0
    }
}

/// The mirror over the first half, `f` over the second.
fn out_in(t: f64, f: impl Fn(f64) -> f64) -> f64 {
    if t < 0.5 {
        out(2.0 * t, &f) / 2.0
    } else {
        f(2.0 * t - 1.0) / 2.0 + 0.5
    }
}

fn in_sine(t: f64) -> f64 {
    if t == 1.0 {
        1.0
    } else {
        1.0 - libm::cos(t * FRAC_PI_2)
    }
}

fn in_circ(t: f64) -> f64 {
    1.0 - libm::sqrt((1.0 - t * t).max(0.0))
}

fn in_expo(t: f64) -> f64 {
    if t == 0.0 || t == 1.0 {
        t
    } else {
        pow(2.0, 10.0 * (t - 1.0)) - 0.001
    }
}

fn out_expo(t: f64) -> f64 {
    if t == 1.0 {
        1.0
    } else {
        1.001 * (1.0 - pow(2.0, -10.0 * t))
    }
}

fn in_out_expo(t: f64) -> f64 {
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let t = 2.0 * t;
    if t < 1.0 {
        0.5 * pow(2.0, 10.0 * (t - 1.0)) - 0.0005
    } else {
        0.5 * 1.0005 * (2.0 - pow(2.0, -10.0 * (t - 1.0)))
    }
}

/// The amplitude in use and the phase shift that makes the wave start at
/// the right height.
fn elastic_shape(a: f64, c: f64, p: f64) -> (f64, f64) {
    if a < c.abs() {
        (c, p / 4.0)
    } else {
        (a, p / TAU * libm::asin(c / a))
    }
}

/// A wave that swells from `b` to `b + c`.
fn in_elastic(t: f64, b: f64, c: f64, a: f64, p: f64) -> f64 {
    if t == 0.0 {
        return b;
    }
    if t == 1.0 {
        return b + c;
    }
    let (a, s) = elastic_shape(a, c, p);
    let t = t - 1.0;
    -(a * pow(2.0, 10.0 * t) * sin((t - s) * TAU / p)) + b
}

/// A wave that dies down at `c`.
fn out_elastic(t: f64, c: f64, a: f64, p: f64) -> f64 {
    if t == 0.0 {
        return 0.0;
    }
    if t == 1.0 {
        return c;
    }
    let (a, s) = elastic_shape(a, c, p);
    a * pow(2.0, -10.0 * t) * sin((t - s) * TAU / p) + c
}

fn in_out_elastic(t: f64, a: f64, p: f64) -> f64 {
    if t == 0.0 {
        return 0.0;
    }
    let t = 2.0 * t;
    if t == 2.0 {
        return 1.0;
    }
    let (a, s) = elastic_shape(a, 1.0, p);
    let t = t - 1.0;
    if t < 0.0 {
        -0.5 * (a * pow(2.0, 10.0 * t) * sin((t - s) * TAU / p))
    } else {
        a * pow(2.0, -10.0 * t) * sin((t - s) * TAU / p) * 0.5 + 1.0
    }
}

fn in_back(t: f64, s: f64) -> f64 {
    t * t * ((s + 1.0) * t - s)
}

fn out_back(t: f64, s: f64) -> f64 {
    let t = t - 1.0;
    t * t * ((s + 1.0) * t + s) + 1.0
}

fn in_out_back(t: f64, s: f64) -> f64 {
    let s = s * 1.525;
    let t = 2.0 * t;
    if t < 1.0 {
        0.5 * (t * t * ((s + 1.0) * t - s))
    } else {
        let t = t - 2.0;
        0.5 * (t * t * ((s + 1.0) * t + s) + 2.0)
    }
}

/// A ball dropped on `c`: each bounce is `a` high.
fn bounce(t: f64, c: f64, a: f64) -> f64 {
    const K: f64 = 7.5625;
    if t == 1.0 {
        c
    } else if t < 4.0 / 11.0 {
        c * K * t * t
    } else if t < 8.0 / 11.0 {
        let t = t - 6.0 / 11.0;
        -a * (1.0 - (K * t * t + 0.75)) + c
    } else if t < 10.0 / 11.0 {
        let t = t - 9.0 / 11.0;
        -a * (1.0 - (K * t * t + 0.9375)) + c
    } else {
        let t = t - 21.0 / 22.0;
        -a * (1.0 - (K * t * t + 0.984375)) + c
    }
}

fn in_bounce(t: f64, a: f64) -> f64 {
    1.0 - bounce(1.0 - t, 1.0, a)
}

/// Half a sine wave that blends into the straight line.
fn in_curve(t: f64) -> f64 {
    let sine = (sin(t * PI - FRAC_PI_2) + 1.0) / 2.0;
    let mix = (1.0 - 2.0 * t + 0.3).clamp(0.0, 1.0);
    sine * mix + t * (1.0 - mix)
}

/// The spline's height where its x is `x`. The spline starts at (0, 0);
/// each segment is two control points and an end point. A list that is not
/// whole segments ending at (1, 1) is no curve, and reads as linear.
fn bezier(points: &[f64], x: f64) -> f64 {
    let whole = !points.is_empty() && points.len().is_multiple_of(6);
    if !whole || points[points.len() - 2..] != [1.0, 1.0] {
        return x;
    }
    let mut start = (0.0, 0.0);
    let segments = points.len() / 6;
    for (i, seg) in points.as_chunks::<6>().0.iter().enumerate() {
        let end = (seg[4], seg[5]);
        if x <= end.0 || i + 1 == segments {
            let cubic = |p0: f64, p1: f64, p2: f64, p3: f64, u: f64| {
                let v = 1.0 - u;
                v * v * v * p0 + 3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u * p3
            };
            // x grows with the parameter along a segment of an easing
            // curve, so halving the interval finds it.
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            for _ in 0..60 {
                let mid = (lo + hi) / 2.0;
                if cubic(start.0, seg[0], seg[2], end.0, mid) < x {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return cubic(start.1, seg[1], seg[3], end.1, (lo + hi) / 2.0);
        }
        start = end;
    }
    x
}
