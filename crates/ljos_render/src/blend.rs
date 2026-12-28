//! Blend modes: how a group of ops is mixed with what lies beneath it.
//!
//! Sources: W3C, *Compositing and Blending Level 1* (§5.8 "Separable blend
//! modes", §5.9 "Non-separable blend modes", §9.1.1 `plus-lighter`, and
//! §5.3 "Simple alpha compositing" with the general formula of §5.1); the
//! public API of `vello_cpu` 0.3 (`RenderContext::push_blend_layer`,
//! `peniko::Mix`, `peniko::Compose`). No other renderer was read.
//!
//! A [`DrawOp::Blend`](crate::DrawOp::Blend) is an isolated group: its ops
//! are drawn into a transparent layer as usual (each over the ones before
//! it), and the layer is then mixed with the backdrop by its mode and laid
//! over it, source-over:
//!
//! ```text
//! co = cs·(1 − αb) + cb·(1 − αs) + αs·αb·B(Cb, Cs)
//! αo = αs + αb − αs·αb
//! ```
//!
//! `cs`, `cb` premultiplied, `Cs`, `Cb` not; `B` is the mode's function. The
//! sum is taken on the colour values as they are stored, gamma encoded, as
//! the specification does for sRGB and as every backend here blends.
//! `plus-lighter` is not a mix but a compositing operator: the sum of both,
//! clamped.

use crate::Rgba;
#[cfg(not(feature = "std"))]
#[allow(unused_imports)] // see `crate::float`
use crate::float::FloatExt;
use crate::peniko;

/// How a group's colours are mixed with the colours beneath it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum BlendMode {
    /// The group's colour, laid over (source-over).
    #[default]
    Normal = 0,
    /// The product: never lighter than either.
    Multiply = 1,
    /// The inverse of the product of the inverses: never darker.
    Screen = 2,
    /// Multiply or screen, by the backdrop: hard light with the two swapped.
    Overlay = 3,
    /// The darker of the two, per channel.
    Darken = 4,
    /// The lighter of the two, per channel.
    Lighten = 5,
    /// Brightens the backdrop to reflect the source.
    ColorDodge = 6,
    /// Darkens the backdrop to reflect the source.
    ColorBurn = 7,
    /// Multiply or screen, by the source.
    HardLight = 8,
    /// Darkens or lightens softly, by the source.
    SoftLight = 9,
    /// The difference of the two, per channel.
    Difference = 10,
    /// As difference, with less contrast.
    Exclusion = 11,
    /// The source's hue, the backdrop's saturation and luminosity.
    Hue = 12,
    /// The source's saturation, the backdrop's hue and luminosity.
    Saturation = 13,
    /// The source's hue and saturation, the backdrop's luminosity.
    Color = 14,
    /// The source's luminosity, the backdrop's hue and saturation.
    Luminosity = 15,
    /// The sum of both, clamped (`plus-lighter`; Lottie's "add").
    PlusLighter = 16,
}

impl BlendMode {
    /// Every mode, in the order of their numbers.
    pub const ALL: [Self; 17] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Darken,
        Self::Lighten,
        Self::ColorDodge,
        Self::ColorBurn,
        Self::HardLight,
        Self::SoftLight,
        Self::Difference,
        Self::Exclusion,
        Self::Hue,
        Self::Saturation,
        Self::Color,
        Self::Luminosity,
        Self::PlusLighter,
    ];

    /// The mode's name in CSS (`mix-blend-mode`).
    pub fn css_name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
            Self::ColorDodge => "color-dodge",
            Self::ColorBurn => "color-burn",
            Self::HardLight => "hard-light",
            Self::SoftLight => "soft-light",
            Self::Difference => "difference",
            Self::Exclusion => "exclusion",
            Self::Hue => "hue",
            Self::Saturation => "saturation",
            Self::Color => "color",
            Self::Luminosity => "luminosity",
            Self::PlusLighter => "plus-lighter",
        }
    }

    /// The mode a CSS name stands for.
    pub fn from_css_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.css_name() == name)
    }

    /// vello_cpu's name for the mode: a mix laid over source-over, but
    /// for `plus-lighter`, which is a compositing operator of its own.
    pub fn peniko(self) -> peniko::BlendMode {
        use peniko::{Compose, Mix};
        let mix = match self {
            Self::Normal | Self::PlusLighter => Mix::Normal,
            Self::Multiply => Mix::Multiply,
            Self::Screen => Mix::Screen,
            Self::Overlay => Mix::Overlay,
            Self::Darken => Mix::Darken,
            Self::Lighten => Mix::Lighten,
            Self::ColorDodge => Mix::ColorDodge,
            Self::ColorBurn => Mix::ColorBurn,
            Self::HardLight => Mix::HardLight,
            Self::SoftLight => Mix::SoftLight,
            Self::Difference => Mix::Difference,
            Self::Exclusion => Mix::Exclusion,
            Self::Hue => Mix::Hue,
            Self::Saturation => Mix::Saturation,
            Self::Color => Mix::Color,
            Self::Luminosity => Mix::Luminosity,
        };
        let compose = if self == Self::PlusLighter {
            Compose::PlusLighter
        } else {
            Compose::SrcOver
        };
        peniko::BlendMode::new(mix, compose)
    }

    /// The number the composite shader ([`BLEND_WGSL`]) knows the mode by.
    pub fn code(self) -> u32 {
        self as u32
    }

    /// `B(Cb, Cs)`: the mixed colour, straight (not premultiplied), each
    /// channel in 0..=1. For [`Self::PlusLighter`], which mixes nothing,
    /// the source.
    pub fn mix(self, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
        let each = |f: fn(f32, f32) -> f32| [f(cb[0], cs[0]), f(cb[1], cs[1]), f(cb[2], cs[2])];
        match self {
            Self::Normal | Self::PlusLighter => cs,
            Self::Multiply => each(|b, s| b * s),
            Self::Screen => each(screen),
            Self::Overlay => each(|b, s| hard_light(s, b)),
            Self::Darken => each(f32::min),
            Self::Lighten => each(f32::max),
            Self::ColorDodge => each(|b, s| {
                if b <= 0.0 {
                    0.0
                } else if s >= 1.0 {
                    1.0
                } else {
                    (b / (1.0 - s)).min(1.0)
                }
            }),
            Self::ColorBurn => each(|b, s| {
                if b >= 1.0 {
                    1.0
                } else if s <= 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - b) / s).min(1.0)
                }
            }),
            Self::HardLight => each(hard_light),
            Self::SoftLight => each(|b, s| {
                if s <= 0.5 {
                    b - (1.0 - 2.0 * s) * b * (1.0 - b)
                } else {
                    let d = if b <= 0.25 {
                        ((16.0 * b - 12.0) * b + 4.0) * b
                    } else {
                        b.sqrt()
                    };
                    b + (2.0 * s - 1.0) * (d - b)
                }
            }),
            Self::Difference => each(|b, s| (b - s).abs()),
            Self::Exclusion => each(|b, s| b + s - 2.0 * b * s),
            Self::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
            Self::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
            Self::Color => set_lum(cs, lum(cb)),
            Self::Luminosity => set_lum(cb, lum(cs)),
        }
    }

    /// `source` laid over `backdrop` by this mode, both premultiplied, as
    /// the module's formula says. The reference the backends are tested
    /// against.
    pub fn composite(self, backdrop: Rgba, source: Rgba) -> Rgba {
        let (ab, a_s) = (backdrop.a, source.a);
        let cb = [backdrop.r, backdrop.g, backdrop.b];
        let cs = [source.r, source.g, source.b];
        if self == Self::PlusLighter {
            let c = |i: usize| (cb[i] + cs[i]).min(1.0);
            return Rgba {
                r: c(0),
                g: c(1),
                b: c(2),
                a: (ab + a_s).min(1.0),
            };
        }
        let straight = |c: [f32; 3], a: f32| {
            if a > 0.0 {
                c.map(|v| (v / a).clamp(0.0, 1.0))
            } else {
                [0.0; 3]
            }
        };
        let mixed = self.mix(straight(cb, ab), straight(cs, a_s));
        let c = |i: usize| cs[i] * (1.0 - ab) + cb[i] * (1.0 - a_s) + a_s * ab * mixed[i];
        Rgba {
            r: c(0),
            g: c(1),
            b: c(2),
            a: a_s + ab - a_s * ab,
        }
    }
}

fn screen(b: f32, s: f32) -> f32 {
    b + s - b * s
}

fn hard_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b * 2.0 * s
    } else {
        screen(b, 2.0 * s - 1.0)
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut c = c;
    if n < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    // The channels in order, by index: the largest takes `s`, the
    // smallest 0, the middle one its share of the way.
    let mut order = [0usize, 1, 2];
    order.sort_by(|&a, &b| c[a].total_cmp(&c[b]));
    let [min, mid, max] = order;
    let mut out = [0.0; 3];
    if c[max] > c[min] {
        out[mid] = (c[mid] - c[min]) * s / (c[max] - c[min]);
        out[max] = s;
    }
    out
}

/// The composite pass of a blend group on a GPU painter (WGSL; a GL
/// painter translates it). See the shader's own header for its bindings.
pub const BLEND_WGSL: &str = include_str!("shaders/blend.wgsl");

/// Bytes in the composite pass's uniform block (`Blend` in [`BLEND_WGSL`]).
pub const BLEND_UNIFORMS_SIZE: usize = 16;

/// The composite pass's uniforms: where the copy of the backdrop starts,
/// in the target's pixels, and the mode.
pub fn blend_uniforms(mode: BlendMode, origin: [u32; 2]) -> [u8; BLEND_UNIFORMS_SIZE] {
    let mut out = [0u8; BLEND_UNIFORMS_SIZE];
    out[0..4].copy_from_slice(&(origin[0] as f32).to_le_bytes());
    out[4..8].copy_from_slice(&(origin[1] as f32).to_le_bytes());
    out[8..12].copy_from_slice(&mode.code().to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Rgba, b: Rgba) -> bool {
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|d| d.abs() < 1e-5)
    }

    #[test]
    fn normal_is_source_over() {
        let b = Rgba::from_straight(0.2, 0.4, 0.8, 1.0);
        let s = Rgba::from_straight(0.8, 0.6, 0.2, 0.5);
        let over = Rgba {
            r: s.r + b.r * (1.0 - s.a),
            g: s.g + b.g * (1.0 - s.a),
            b: s.b + b.b * (1.0 - s.a),
            a: s.a + b.a * (1.0 - s.a),
        };
        assert!(close(BlendMode::Normal.composite(b, s), over));
    }

    #[test]
    fn over_nothing_every_mode_shows_the_source() {
        let s = Rgba::from_straight(0.8, 0.6, 0.2, 0.7);
        for mode in BlendMode::ALL {
            assert!(close(mode.composite(Rgba::TRANSPARENT, s), s), "{mode:?}");
        }
    }

    #[test]
    fn nothing_over_the_backdrop_leaves_it() {
        let b = Rgba::from_straight(0.2, 0.4, 0.8, 0.9);
        for mode in BlendMode::ALL {
            assert!(close(mode.composite(b, Rgba::TRANSPARENT), b), "{mode:?}");
        }
    }

    #[test]
    fn the_worked_examples() {
        let cb = [0.2, 0.4, 0.8];
        let cs = [0.8, 0.6, 0.2];
        let m = |mode: BlendMode| mode.mix(cb, cs).map(|v| (v * 1000.0).round() / 1000.0);
        assert_eq!(m(BlendMode::Multiply), [0.16, 0.24, 0.16]);
        assert_eq!(m(BlendMode::Screen), [0.84, 0.76, 0.84]);
        assert_eq!(m(BlendMode::Darken), [0.2, 0.4, 0.2]);
        assert_eq!(m(BlendMode::Lighten), [0.8, 0.6, 0.8]);
        assert_eq!(m(BlendMode::Difference), [0.6, 0.2, 0.6]);
        assert_eq!(m(BlendMode::Exclusion), [0.68, 0.52, 0.68]);
        // Overlay: backdrop 0.2 ≤ 0.5 multiplies by twice it; 0.8 screens.
        assert_eq!(m(BlendMode::Overlay), [0.32, 0.48, 0.68]);
        // Hard light: the same, decided by the source.
        assert_eq!(m(BlendMode::HardLight), [0.68, 0.52, 0.32]);
        // The luminosity of the result is the backdrop's for colour.
        let c = BlendMode::Color.mix(cb, cs);
        assert!((lum(c) - lum(cb)).abs() < 1e-5);
        let l = BlendMode::Luminosity.mix(cb, cs);
        assert!((lum(l) - lum(cs)).abs() < 1e-5);
    }

    #[test]
    fn names_round_trip() {
        for mode in BlendMode::ALL {
            assert_eq!(BlendMode::from_css_name(mode.css_name()), Some(mode));
        }
    }
}
