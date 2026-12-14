//! A layer's effects (`ef`), applied to what the layer drew, one after
//! another in their order.
//!
//! The colour effects (Fill, Tint, Tritone, the two Levels, Black & White,
//! Threshold, Invert, Brightness & Contrast, Hue/Saturation) map colours:
//! those of the ops' brushes, each stop of a gradient and each pixel of a
//! picture, so a layer stays shapes and stays sharp at any scale. Gaussian
//! Blur and Drop Shadow need the layer as pixels: its ops are drawn on the
//! processor by the painter `Canvas` draws with ([`CanvasPainter`]), one
//! pixel to a unit of the coordinates the frame was asked in, then blurred
//! and drawn back as a picture. Transform moves what the layer draws inside
//! the layer's own transform, so the renderer asks for it ([`transform`])
//! before the layer is drawn.
//!
//! The effects lottie-web draws are drawn as lottie-web 5.13.0 draws them:
//! a blurriness is three tenths of a standard deviation and a drop
//! shadow's softness four of them, both scaled as the layer is; a drop
//! shadow's opacity runs to 255, its direction turns clockwise from
//! straight up and it moves by parts of a pixel; Tint and Tritone weigh
//! the channels evenly in linear light. The blur is three box blurs,
//! Kovesi's almost-Gaussian. After Effects writes the effects a player need
//! not know as type 5 with their match name; those are drawn as Skia's
//! Skottie draws them, the one player that does.

use std::sync::Arc;

use ljos::item::kurbo::{Affine, BezPath, Point, Rect, Shape as _, Vec2};
use ljos::item::{
    Brush, BrushGradient, CanvasPaint, CanvasPainter, DrawState, FillRule, ImageBrush, ImageHandle,
    Rgba, ShapeStyle,
};

use crate::model::{Effect, EffectKind, Prop};
use crate::render::{Op, TOLERANCE, color, skew};

/// After Effects' blurriness to a Gaussian's standard deviation, as
/// lottie-web converts it.
const BLUR_TO_SIGMA: f64 = 0.3;

/// A drop shadow's softness to its standard deviation, as lottie-web
/// converts it.
const SOFTNESS_TO_SIGMA: f64 = 0.25;

/// The most pixels one layer is drawn into for a blur or a shadow; a
/// larger layer is drawn without the effect rather than fill the memory.
const MAX_PIXELS: f64 = 4096.0 * 4096.0;

/// The longest side [`CanvasPainter`] draws: it cuts a longer one, so a
/// picture asked longer would not be the size it is indexed as.
const MAX_SIDE: f64 = u16::MAX as f64;

/// How near two of Skottie's numbers are to count as the same.
const NEARLY_ZERO: f32 = 1.0 / 4096.0;

/// Black & White's weights, in After Effects' order, when a file leaves
/// them out: reds, yellows, greens, cyans, blues, magentas.
const BLACK_AND_WHITE: [f64; 6] = [40.0, 60.0, 40.0, 60.0, 20.0, 80.0];

/// Applies `effects` at `t` to `ops`, what a layer whose matrix is
/// `world` drew. `area` is what the frame shows: nothing outside it is
/// drawn into pixels, only what blurs into it. `own` is the layer's own
/// rectangle in its coordinates, where it has one (a precomp's size): a
/// map that makes clear pixels show colours them no further.
pub(crate) fn apply(
    effects: &[Effect],
    t: f64,
    world: Affine,
    area: Rect,
    own: Option<Rect>,
    ops: &mut Vec<Op>,
) {
    for effect in effects.iter().filter(|e| e.enabled) {
        if ops.is_empty() {
            return;
        }
        let c = &effect.controls;
        let map = match effect.kind {
            EffectKind::Fill => {
                let map = ColorMap::Fill {
                    color: rgb(c, 2, t),
                    opacity: num(c, 6, t, 1.0).clamp(0.0, 1.0) as f32,
                };
                // Fill keeps no colour of what it paints, so it maps each
                // brush alike, unless ops mix with each other in a blend
                // mode: then what they make together is filled.
                if !blended(ops) {
                    recolour(ops, &map);
                    continue;
                }
                map
            }
            EffectKind::Tint => ColorMap::Tint {
                black: rgb(c, 0, t),
                white: rgb(c, 1, t),
                amount: (num(c, 2, t, 100.0) / 100.0).clamp(0.0, 1.0) as f32,
            },
            EffectKind::Tritone => ColorMap::Tritone {
                bright: rgb(c, 0, t),
                mid: rgb(c, 1, t),
                dark: rgb(c, 2, t),
                blend: (num(c, 3, t, 0.0) / 100.0).clamp(0.0, 1.0) as f32,
            },
            EffectKind::ProLevels => ColorMap::Levels(pro_levels(c, t)),
            EffectKind::EasyLevels => match easy_levels(c, t) {
                Some(levels) => ColorMap::Levels(levels),
                None => continue,
            },
            EffectKind::BlackAndWhite => ColorMap::BlackAndWhite(std::array::from_fn(|i| {
                (num(c, i, t, BLACK_AND_WHITE[i]) / 100.0) as f32
            })),
            EffectKind::Threshold => ColorMap::Threshold(num(c, 0, t, 0.5) as f32),
            EffectKind::Invert => ColorMap::Invert(num(c, 0, t, 1.0).trunc() as i64),
            EffectKind::BrightnessContrast => ColorMap::BrightnessContrast {
                brightness: num(c, 0, t, 0.0) as f32,
                contrast: num(c, 1, t, 0.0) as f32,
                legacy: num(c, 2, t, 0.0).round() != 0.0,
            },
            EffectKind::HueSaturation => {
                // Only the master controls, as Skottie draws it: a
                // channel range of its own is left undrawn. Skottie
                // truncates the channel, as Easy Levels does.
                if num(c, 0, t, 1.0).trunc() != 1.0 {
                    continue;
                }
                ColorMap::HueSaturation {
                    hue: num(c, 2, t, 0.0) as f32,
                    saturation: num(c, 3, t, 0.0) as f32,
                    lightness: num(c, 4, t, 0.0) as f32,
                }
            }
            EffectKind::GaussianBlur => {
                let sigma = num(c, 0, t, 0.0).max(0.0) * BLUR_TO_SIGMA * x_scale(world);
                // 1 both ways, 2 across only, 3 down only.
                let dimensions = num(c, 1, t, 1.0).round() as i64;
                let (across, down) = (dimensions != 3, dimensions != 2);
                if let Some(op) = blurred(ops, area, sigma, across, down) {
                    *ops = vec![op];
                }
                continue;
            }
            EffectKind::DropShadow => {
                let opacity = (num(c, 1, t, 127.5) / 255.0).clamp(0.0, 1.0);
                let angle = num(c, 2, t, 135.0).to_radians();
                let distance = num(c, 3, t, 5.0);
                let sigma = num(c, 4, t, 0.0).max(0.0) * SOFTNESS_TO_SIGMA * x_scale(world);
                // Clockwise from straight up, turned and scaled as the layer
                // is but not moved.
                let [a, b, cc, d, _, _] = world.as_coeffs();
                let (x, y) = (distance * angle.sin(), -distance * angle.cos());
                let offset = Vec2::new(a * x + cc * y, b * x + d * y);
                // lottie-web writes the colour in whole steps of 255.
                let [r, g, bl] = rgb(c, 0, t).map(|v| (v * 255.0).round() / 255.0);
                let shadow = Shadow {
                    color: Rgba::from_straight(r, g, bl, opacity as f32),
                    offset,
                    sigma,
                };
                if let Some(op) = shadowed(ops, area, shadow) {
                    ops.insert(0, op);
                }
                continue;
            }
            // Drawn by moving the layer: see `transform`.
            EffectKind::Transform => continue,
        };
        recolour_drawn(ops, &map, area, world, own);
    }
}

/// The matrix and the opacity a layer's Transform effects give what it
/// draws, inside the layer's own transform; each moves what those before
/// it moved. As lottie-web reads one: about its anchor, scaled, turned,
/// slanted along an axis a quarter turn past the one written, then moved
/// to its position.
pub(crate) fn transform(effects: &[Effect], t: f64) -> (Affine, f64) {
    effects
        .iter()
        .filter(|e| e.enabled && e.kind == EffectKind::Transform)
        .fold((Affine::IDENTITY, 1.0), |(m, alpha), e| {
            let c = &e.controls;
            let height = num(c, 3, t, 100.0) / 100.0;
            let width = if num(c, 2, t, 1.0) != 0.0 {
                height
            } else {
                num(c, 4, t, 100.0) / 100.0
            };
            let fx = Affine::translate(point(c, 1, t).to_vec2())
                * skew(num(c, 5, t, 0.0), num(c, 6, t, 0.0) + 90.0)
                * Affine::rotate(num(c, 7, t, 0.0).to_radians())
                * Affine::scale_non_uniform(width, height)
                * Affine::translate(-point(c, 0, t).to_vec2());
            let opacity = (num(c, 8, t, 100.0) / 100.0).clamp(0.0, 1.0);
            (fx * m, alpha * opacity)
        })
}

fn num(controls: &[Prop], i: usize, t: f64, or: f64) -> f64 {
    controls.get(i).map_or(or, |p| p.num(t, 0, or))
}

fn point(controls: &[Prop], i: usize, t: f64) -> Point {
    controls.get(i).map_or(Point::ZERO, |p| p.point(t))
}

fn rgb(controls: &[Prop], i: usize, t: f64) -> [f32; 3] {
    let v = controls
        .get(i)
        .map(|p| p.at(t).into_owned())
        .unwrap_or_default();
    color(&v).map(|c| c.clamp(0.0, 1.0) as f32)
}

/// How much `m` stretches its x axis, which a blur is scaled by.
fn x_scale(m: Affine) -> f64 {
    let [a, _, c, ..] = m.as_coeffs();
    a.hypot(c)
}

/// Pro Levels: a curve for each channel, then one for red, green and blue
/// together. lottie-web keeps every curve to its output range, whatever
/// the clip controls say, and draws each through its table of 256 steps.
fn pro_levels(c: &[Prop], t: f64) -> ChannelLevels {
    let at = |i| Levels::read(c, i, t, true, true);
    let mut levels = ChannelLevels {
        rgb: at(3),
        channels: [at(10), at(17), at(24), at(31)],
        tables: None,
    };
    let [r, g, b, a] = levels.channels.map(|l| l.table());
    levels.tables = Some(Box::new([levels.rgb.table(), r, g, b, a]));
    levels
}

/// Easy Levels: one curve, for red, green and blue together (1), red (2),
/// green (3), blue (4) or alpha (5); `None` for any other channel, which
/// Skottie leaves undrawn.
fn easy_levels(c: &[Prop], t: f64) -> Option<ChannelLevels> {
    // 1 clips to the output range, 2 and 3 do not.
    let clip = |i| num(c, i, t, 1.0).trunc() == 1.0;
    let levels = Levels::read(c, 2, t, clip(7), clip(8));
    let mut out = ChannelLevels {
        rgb: Levels::IDENTITY,
        channels: [Levels::IDENTITY; 4],
        tables: None,
    };
    let channel = num(c, 0, t, 1.0).trunc() as i64;
    if !(1..=5).contains(&channel) {
        return None;
    }
    // Each end going where it is, unbent, is no map to Skottie, whatever
    // the ends are: a range of no width is not then a step, nor does a
    // clip cut what lies past them.
    let near = |a: f32, b: f32| (a - b).abs() <= NEARLY_ZERO;
    if near(levels.gamma, 1.0)
        && near(levels.in_black, levels.out_black)
        && near(levels.in_white, levels.out_white)
    {
        return Some(out);
    }
    match channel {
        1 => out.rgb = levels,
        channel => out.channels[(channel - 2) as usize] = levels,
    }
    Some(out)
}

/// One Levels curve: the input range to the output range, bent by gamma.
#[derive(Clone, Copy, Debug)]
struct Levels {
    in_black: f32,
    in_white: f32,
    gamma: f32,
    out_black: f32,
    out_white: f32,
    clip_black: bool,
    clip_white: bool,
}

impl Levels {
    const IDENTITY: Self = Self {
        in_black: 0.0,
        in_white: 1.0,
        gamma: 1.0,
        out_black: 0.0,
        out_white: 1.0,
        clip_black: true,
        clip_white: true,
    };

    /// The curve of the five controls from `at`: input black and white,
    /// gamma, output black and white.
    fn read(c: &[Prop], at: usize, t: f64, clip_black: bool, clip_white: bool) -> Self {
        let n = |i, or| num(c, at + i, t, or) as f32;
        Self {
            in_black: n(0, 0.0),
            in_white: n(1, 1.0),
            gamma: n(2, 1.0),
            out_black: n(3, 0.0),
            out_white: n(4, 1.0),
            clip_black,
            clip_white,
        }
    }

    fn map(&self, v: f32) -> f32 {
        self.curve(f64::from(v), 1.0 / f64::from(self.gamma.max(1e-6))) as f32
    }

    /// lottie-web's table: 256 steps, the i-th where adding 256/255 to
    /// nought i times reaches, over 256. Those sums fall just short of
    /// 1, so a gamma of 0 (a power of infinity, unguarded) takes even a
    /// full channel to the output black.
    ///
    /// A step at or past either end of the input range is that end's
    /// output, as lottie-web takes it, before gamma bends anything: a
    /// gamma of 0 past the input white would otherwise be nought times
    /// infinity.
    fn table(&self) -> [f32; 256] {
        let power = 1.0 / f64::from(self.gamma);
        let [in_black, in_white, out_black, out_white] =
            [self.in_black, self.in_white, self.out_black, self.out_white].map(f64::from);
        let reversed = in_white < in_black;
        let (low, high) = (in_black.min(in_white), in_black.max(in_white));
        let mut at = 0.0f64;
        std::array::from_fn(|_| {
            let v = at / 256.0;
            let out = if v <= low {
                self.clamped(if reversed { out_white } else { out_black })
            } else if v >= high {
                self.clamped(if reversed { out_black } else { out_white })
            } else {
                self.curve(v, power)
            };
            at += 256.0 / 255.0;
            out as f32
        })
    }

    fn curve(&self, v: f64, power: f64) -> f64 {
        let [in_black, in_white, out_black, out_white] =
            [self.in_black, self.in_white, self.out_black, self.out_white].map(f64::from);
        let d = in_white - in_black;
        // An input range of no width is a step where it lies; a reversed
        // one turns the curve round.
        let t = if d.abs() < 1e-6 {
            if v > in_black { 1.0 } else { 0.0 }
        } else {
            ((v - in_black) / d).max(0.0)
        };
        self.clamped(out_black + (out_white - out_black) * t.powf(power))
    }

    /// `out` kept to [0, 1], and to the output range on the sides asked.
    fn clamped(&self, out: f64) -> f64 {
        let [out_black, out_white] = [self.out_black, self.out_white].map(f64::from);
        let rising = out_black <= out_white;
        let mut bounds = [0.0f64, 1.0];
        if self.clip_black {
            bounds[usize::from(!rising)] = out_black.clamp(0.0, 1.0);
        }
        if self.clip_white {
            bounds[usize::from(rising)] = out_white.clamp(0.0, 1.0);
        }
        out.clamp(bounds[0].min(bounds[1]), bounds[0].max(bounds[1]))
    }
}

/// A Levels curve for each channel (red, green, blue, alpha) and then one
/// for red, green and blue together; drawn through `tables` (red, green
/// and blue together, red, green, blue, alpha) where it has them.
#[derive(Clone, Debug)]
struct ChannelLevels {
    rgb: Levels,
    channels: [Levels; 4],
    tables: Option<Box<[[f32; 256]; 5]>>,
}

impl ChannelLevels {
    /// Curve `i` (red, green and blue together, red, green, blue, alpha)
    /// at `v`, read off its table as SVG reads one: between the two
    /// steps `v` lies between.
    fn at(&self, i: usize, v: f32) -> f32 {
        let Some(tables) = &self.tables else {
            let curve = if i == 0 {
                self.rgb
            } else {
                self.channels[i - 1]
            };
            return curve.map(v);
        };
        let table = &tables[i];
        let x = v.clamp(0.0, 1.0) * 255.0;
        let k = (x.floor() as usize).min(254);
        let f = x - k as f32;
        table[k] + (table[k + 1] - table[k]) * f
    }
}

/// What a colour effect does to one colour.
enum ColorMap {
    /// One colour, the layer's coverage scaled by `opacity`.
    Fill {
        color: [f32; 3],
        opacity: f32,
    },
    /// Black to `black`, white to `white`, by grey; `amount` of it over
    /// the colour as it was.
    Tint {
        black: [f32; 3],
        white: [f32; 3],
        amount: f32,
    },
    /// Grey 0 to `dark`, a half to `mid`, 1 to `bright`; `blend` of the
    /// colour as it was over it.
    Tritone {
        bright: [f32; 3],
        mid: [f32; 3],
        dark: [f32; 3],
        blend: f32,
    },
    Levels(ChannelLevels),
    /// A grey for each colour, mixed from the weights of the primary and
    /// secondary hues it lies between: reds, yellows, greens, cyans, blues,
    /// magentas.
    BlackAndWhite([f32; 6]),
    /// White where the luma reaches the level, black below it.
    Threshold(f32),
    /// After Effects' channel to turn round: 1 red, green and blue, 2 to 4
    /// one of them, 6 to 9 hue, lightness and saturation, 11 to 14 YIQ,
    /// 16 alpha.
    Invert(i64),
    BrightnessContrast {
        brightness: f32,
        contrast: f32,
        legacy: bool,
    },
    /// The master hue (degrees), saturation and lightness (-100 to 100).
    HueSaturation {
        hue: f32,
        saturation: f32,
        lightness: f32,
    },
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// BT.709's luma, which Threshold compares.
fn luma([r, g, b]: [f32; 3]) -> f32 {
    (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0)
}

/// The grey lottie-web's Tint and Tritone map: the channels' mean in
/// linear light, back in sRGB.
fn grey(rgb: [f32; 3]) -> f32 {
    to_srgb(rgb.map(to_linear).iter().sum::<f32>() / 3.0).clamp(0.0, 1.0)
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Hue (0 to 1), saturation and lightness.
fn to_hsl([r, g, b]: [f32; 3]) -> [f32; 3] {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= 0.0 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, s, l]
}

fn from_hsl([h, s, l]: [f32; 3]) -> [f32; 3] {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = h.rem_euclid(1.0) * 6.0;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let [r, g, b] = match h as u32 {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m]
}

/// Inverts one of After Effects' channels, as Skottie does.
fn invert(channel: i64, rgb: [f32; 3], a: f32) -> ([f32; 3], f32) {
    let [r, g, b] = rgb;
    match channel {
        1 => ([1.0 - r, 1.0 - g, 1.0 - b], a),
        2 => ([1.0 - r, g, b], a),
        3 => ([r, 1.0 - g, b], a),
        4 => ([r, g, 1.0 - b], a),
        16 => (rgb, 1.0 - a),
        // Hue mirrored about a quarter turn (0.5 - h), as Skottie's is.
        6..=9 => {
            let [h, s, l] = to_hsl(rgb);
            let hsl = match channel {
                6 => [0.5 - h, 1.0 - s, 1.0 - l],
                7 => [0.5 - h, s, l],
                8 => [h, s, 1.0 - l],
                _ => [h, 1.0 - s, l],
            };
            (from_hsl(hsl), a)
        }
        11..=14 => {
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            let i = 0.5959 * r - 0.2746 * g - 0.3213 * b;
            let q = 0.2115 * r - 0.5227 * g + 0.3112 * b;
            let (y, i, q) = match channel {
                11 => (1.0 - y, -i, -q),
                12 => (1.0 - y, i, q),
                13 => (y, -i, q),
                _ => (y, i, -q),
            };
            (
                [
                    y + 0.956 * i + 0.619 * q,
                    y - 0.272 * i - 0.647 * q,
                    y - 1.106 * i + 1.703 * q,
                ],
                a,
            )
        }
        _ => (rgb, a),
    }
}

/// Brightness & Contrast, as Skottie draws After Effects' curves.
fn brightness_contrast(rgb: [f32; 3], brightness: f32, contrast: f32, legacy: bool) -> [f32; 3] {
    if legacy {
        // An offset of up to 100 of 255, and a scale about the middle
        // grey that -100 flattens to it and 100 pulls apart without end.
        let b = brightness.clamp(-100.0, 100.0) / 255.0;
        let c = contrast.clamp(-100.0, 100.0) / 100.0;
        let s = if c > 0.0 {
            1.0 / (1.0 - c).max(1.0 / 4096.0)
        } else {
            1.0 + c
        };
        let offset = 0.5 * (1.0 - s) + b * s.max(1.0);
        return rgb.map(|v| s * v + offset);
    }
    let mut rgb = rgb;
    let b = brightness.clamp(-150.0, 150.0) / 150.0;
    if b != 0.0 {
        let e = 2f32.powf(1.8 * b);
        rgb = rgb.map(|v| 1.0 - (1.0 - v.clamp(0.0, 1.0)).powf(e));
    }
    if contrast != 0.0 {
        // A cubic through (0, 0), (0.5, 0.5) and (1, 1), steeper in the
        // middle the more contrast.
        let k = std::f32::consts::PI * contrast.clamp(-50.0, 100.0) / 100.0;
        let (a, c) = (-2.0 * k / 3.0, 1.0 - k / 3.0);
        rgb = rgb.map(|v| ((a * v + k) * v + c) * v);
    }
    rgb
}

/// Hue/Saturation's master controls, as Skottie draws them: lightness,
/// then saturation, then hue.
fn hue_saturation(rgb: [f32; 3], hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let mut rgb = rgb;
    if lightness != 0.0 {
        // Towards black below 0, towards white above.
        let l = (lightness / 100.0).clamp(-1.0, 1.0);
        let scale = 1.0 - l.abs();
        let offset = if l < 0.0 { 0.0 } else { 1.0 - scale };
        rgb = rgb.map(|v| scale * v + offset);
    }
    if saturation != 0.0 {
        // Each channel moved from the middle of the darkest and lightest,
        // no further than keeps them all between 0 and 1, and no more
        // than 126 times.
        let s = (saturation / 100.0).clamp(-1.0, 1.0);
        let scale = if s < 0.0 {
            s + 1.0
        } else {
            (1.0 / (1.0 - s)).min(126.0)
        };
        let (max, min) = (
            rgb[0].max(rgb[1]).max(rgb[2]),
            rgb[0].min(rgb[1]).min(rgb[2]),
        );
        let chroma = (max - min).max(1e-4);
        let mid = (max + min) / 2.0;
        let scale = scale.min(mid.min(1.0 - mid) / chroma * 2.0);
        rgb = rgb.map(|v| mid + (v - mid) * scale);
    }
    if hue != 0.0 {
        let [h, s, l] = to_hsl(rgb);
        rgb = from_hsl([h + hue / 360.0, s, l]);
    }
    rgb
}

impl ColorMap {
    /// Maps a straight colour.
    fn straight(&self, rgb: [f32; 3], a: f32) -> ([f32; 3], f32) {
        match *self {
            Self::Fill { color, opacity } => (color, a * opacity),
            Self::Tint {
                black,
                white,
                amount,
            } => (mix(rgb, mix(black, white, grey(rgb)), amount), a),
            Self::Tritone {
                bright,
                mid,
                dark,
                blend,
            } => {
                let l = grey(rgb);
                let toned = if l < 0.5 {
                    mix(dark, mid, l * 2.0)
                } else {
                    mix(mid, bright, (l - 0.5) * 2.0)
                };
                (mix(toned, rgb, blend), a)
            }
            Self::Levels(ref l) => {
                let [r, g, b] = rgb;
                (
                    [
                        l.at(0, l.at(1, r)),
                        l.at(0, l.at(2, g)),
                        l.at(0, l.at(3, b)),
                    ],
                    l.at(4, a),
                )
            }
            Self::BlackAndWhite(k) => {
                let [r, g, b] = rgb;
                let m = r.min(g).min(b);
                let (dr, dg, db) = (r - m, g - m, b - m);
                let (wy, wc, wm) = (dr.min(dg), dg.min(db), db.min(dr));
                let (wr, wg, wb) = (dr - wy - wm, dg - wy - wc, db - wc - wm);
                let l = m + k[0] * wr + k[1] * wy + k[2] * wg + k[3] * wc + k[4] * wb + k[5] * wm;
                ([l; 3], a)
            }
            Self::Threshold(level) => ([if luma(rgb) >= level { 1.0 } else { 0.0 }; 3], a),
            Self::Invert(channel) => invert(channel, rgb, a),
            Self::BrightnessContrast {
                brightness,
                contrast,
                legacy,
            } => (brightness_contrast(rgb, brightness, contrast, legacy), a),
            Self::HueSaturation {
                hue,
                saturation,
                lightness,
            } => (hue_saturation(rgb, hue, saturation, lightness), a),
        }
    }

    /// Whether the map is a straight line in colour, so that mapping a
    /// gradient's stops maps every colour between them: only Tint is.
    fn is_linear(&self) -> bool {
        matches!(self, Self::Tint { .. })
    }

    fn rgba(&self, c: Rgba) -> Rgba {
        let straight = if c.a > 0.0 {
            [c.r / c.a, c.g / c.a, c.b / c.a]
        } else {
            [0.0; 3]
        };
        let ([r, g, b], a) = self.straight(straight, c.a.max(0.0));
        let [r, g, b, a] = [r, g, b, a].map(|v| v.clamp(0.0, 1.0));
        Rgba::from_straight(r, g, b, a)
    }

    /// Maps premultiplied 8-bit pixels.
    fn pixels(&self, image: &ImageHandle) -> Option<ImageHandle> {
        let mut data = image.data().to_vec();
        for px in data.as_chunks_mut::<4>().0 {
            let [r, g, b, a] = px.map(|c| f32::from(c) / 255.0);
            let c = self.rgba(Rgba::from_premul(r, g, b, a));
            *px = [c.r, c.g, c.b, c.a].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        ImageHandle::from_premultiplied(image.width(), image.height(), data).ok()
    }
}

/// Maps the colours of the layer as drawn. Where a translucent op lies
/// over another, mapping each op's colours is not the same (a Tritone maps
/// black at half opacity over white to its midtone, not to a blend of its
/// shadow and highlight), so the layer is drawn into pixels and those are
/// mapped; otherwise the ops stay shapes. Fill needs neither: it keeps no
/// colour of what it paints, and the coverage of ops one over another is
/// the layer's.
///
/// A gradient is drawn into pixels too, unless the map is a straight line
/// in colour: mapping its stops maps the colours between them only then
/// (a Threshold of a black to white ramp is black then white, not the
/// ramp between its mapped ends).
///
/// A map that gives clear pixels a colour (Levels raising alpha's output
/// black) colours every clear pixel of its [`filter_region`], as far as
/// lottie-web's filter reaches, and nothing outside it: on a turned layer
/// that region is turned with it, and the pixels around it stay clear.
fn recolour_drawn(ops: &mut Vec<Op>, map: &ColorMap, area: Rect, world: Affine, own: Option<Rect>) {
    let lifts = map.straight([0.0; 3], 0.0).1 > 0.0;
    let mut region = None;
    if lifts && let Some(path) = filter_region(ops, world, own) {
        let path = Arc::new(path);
        region = Some(path.clone());
        ops.insert(
            0,
            Op {
                path,
                style: ShapeStyle::Fill(FillRule::NonZero),
                brush: Brush::Solid(Rgba::TRANSPARENT),
                groups: Vec::new(),
            },
        );
    }
    let placed = region.is_some();
    let graded = !map.is_linear() && ops.iter().any(|op| matches!(op.brush, Brush::Gradient(_)));
    let rect = (lifts || graded || overlapping(ops))
        .then(|| pixel_rect(ops, |b| b, area, 0.0))
        .flatten();
    let Some(mut px) = rect.and_then(|r| draw(ops, r, Vec2::ZERO)) else {
        // The clear region was there only to be drawn into pixels:
        // mapped as a shape it would be a solid of the lifted colour.
        // Only it goes; a file's own clear ops are mapped as they are.
        if placed {
            ops.remove(0);
        }
        recolour(ops, map);
        return;
    };
    let inside = region.and_then(|path| {
        let cover = Op {
            path,
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(1.0, 1.0, 1.0, 1.0)),
            groups: Vec::new(),
        };
        draw(&[cover], px.rect, Vec2::ZERO)
    });
    for (k, p) in px.channels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let c = map.rgba(Rgba::from_premul(p[0], p[1], p[2], p[3]));
        let cover = inside.as_ref().map_or(1.0, |m| m.channels[k * 4 + 3]);
        *p = [c.r, c.g, c.b, c.a].map(|v| v * cover);
    }
    if let Some(op) = picture_op(&px) {
        *ops = vec![op];
    }
}

/// Where lottie-web's SVG filter reaches on a layer that drew `ops`
/// through `world`, in frame coordinates: the box of the paths in the
/// layer's own coordinates (strokes left out, as SVG measures it), grown
/// by a tenth of its size each way, the region an SVG filter takes when
/// it names none, and kept to the layer's `own` rectangle. `None` when
/// the layer is flattened to nothing.
fn filter_region(ops: &[Op], world: Affine, own: Option<Rect>) -> Option<BezPath> {
    if world.determinant().abs() < f64::EPSILON {
        return None;
    }
    let local = world.inverse();
    let drawn = ops
        .iter()
        .map(|op| {
            let mut path = (*op.path).clone();
            path.apply_affine(local);
            path.bounding_box()
        })
        .reduce(|a, b| a.union(b))?;
    let grown = drawn.inflate(drawn.width() / 10.0, drawn.height() / 10.0);
    let region = own.map_or(grown, |own| grown.intersect(own));
    if region.width() <= 0.0 || region.height() <= 0.0 {
        return None;
    }
    let mut path = region.to_path(TOLERANCE);
    path.apply_affine(world);
    Some(path)
}

/// Whether an op of `ops` mixes in a blend mode: its colour as drawn
/// depends on what lies beneath it, so mapping its brush and mapping the
/// mix differ.
fn blended(ops: &[Op]) -> bool {
    ops.iter().any(|op| !op.groups.is_empty())
}

/// Whether a translucent op of `ops` (bottom first) lies over another, or
/// any op mixes in a blend mode.
fn overlapping(ops: &[Op]) -> bool {
    if blended(ops) {
        return true;
    }
    let reach = |op: &Op| {
        let r = op.style.reach();
        op.path.bounding_box().inflate(r, r)
    };
    ops.iter().enumerate().skip(1).any(|(i, op)| {
        let over = reach(op);
        !opaque(&op.brush)
            && ops[..i]
                .iter()
                .any(|below| over.intersect(reach(below)).area() > 0.0)
    })
}

fn opaque(brush: &Brush) -> bool {
    match brush {
        Brush::Solid(c) => c.a >= 1.0,
        Brush::Gradient(g) => g.stops.iter().all(|s| s.color.a >= 1.0),
        Brush::Image(i) => i.opacity >= 1.0 && i.image.is_opaque(),
    }
}

fn recolour(ops: &mut [Op], map: &ColorMap) {
    for op in ops {
        op.brush = match &op.brush {
            Brush::Solid(c) => Brush::Solid(map.rgba(*c)),
            Brush::Gradient(g) => {
                let mut g = BrushGradient::clone(g);
                for stop in &mut g.stops {
                    stop.color = map.rgba(stop.color);
                }
                Brush::Gradient(Arc::new(g))
            }
            Brush::Image(i) => {
                let Some(image) = map.pixels(&i.image) else {
                    continue;
                };
                Brush::Image(Arc::new(ImageBrush {
                    image,
                    ..ImageBrush::clone(i)
                }))
            }
        };
    }
}

/// The whole pixels around what `ops` draw, grown by `grow` and kept to
/// `area` grown by `reach`: nothing further out shows or blurs in.
fn pixel_rect(ops: &[Op], grow: impl Fn(Rect) -> Rect, area: Rect, reach: f64) -> Option<Rect> {
    let drawn = ops
        .iter()
        .map(|op| {
            let r = op.style.reach();
            op.path.bounding_box().inflate(r, r)
        })
        .reduce(|a, b| a.union(b))?;
    let r = grow(drawn).intersect(area.inflate(reach, reach)).expand();
    let side = |s: f64| s > 0.0 && s <= MAX_SIDE;
    let fits = side(r.width()) && side(r.height()) && r.area() <= MAX_PIXELS;
    fits.then_some(r)
}

/// A layer drawn into the pixels of `rect`, `w` by `h` of them:
/// premultiplied channels, 0 to 1.
struct Pixels {
    rect: Rect,
    w: usize,
    h: usize,
    channels: Vec<f32>,
}

/// `ops` drawn into the pixels of `rect`, moved by `moved`, or `None`
/// when the painter cannot hold that many: every buffer is then sized and
/// indexed as the painter allocated, never as asked.
fn draw(ops: &[Op], rect: Rect, moved: Vec2) -> Option<Pixels> {
    let mut painter = CanvasPainter::new(rect.width() as u32, rect.height() as u32);
    let (w, h) = painter.size();
    if f64::from(w) != rect.width() || f64::from(h) != rect.height() {
        return None;
    }
    let shift = Affine::translate(moved - rect.origin().to_vec2());
    let st = DrawState {
        transform: shift,
        ..DrawState::default()
    };
    put(&mut painter, ops, 0, shift, &st);
    let (w, h) = (w as usize, h as usize);
    let channels = match painter.picture() {
        Some(p) if (p.width(), p.height()) == painter.size() => {
            p.data().iter().map(|&c| f32::from(c) / 255.0).collect()
        }
        Some(_) => return None,
        None => vec![0.0; w * h * 4],
    };
    Some(Pixels {
        rect,
        w,
        h,
        channels,
    })
}

/// `ops` drawn into `painter`, each blend group into a painter of its
/// own and mixed in as one picture, nested as `render::paint_ops` nests
/// them: the ops of a group mix with each other as usual, and only what
/// they make together with what lies beneath.
fn put(painter: &mut CanvasPainter, ops: &[Op], depth: usize, shift: Affine, st: &DrawState) {
    let mut i = 0;
    while let Some(op) = ops.get(i) {
        let Some(group) = op.groups.get(depth) else {
            let path = shift * op.path.as_ref();
            let paint = CanvasPaint::Brush(op.brush.clone());
            match &op.style {
                ShapeStyle::Fill(rule) => painter.fill(&path, *rule, &paint, st),
                ShapeStyle::Stroke(stroke) => painter.stroke(&path, stroke, &paint, st),
            }
            i += 1;
            continue;
        };
        let n = ops[i..]
            .iter()
            .take_while(|o| o.groups.get(depth) == Some(group))
            .count();
        let members = &ops[i..i + n];
        i += n;
        // Only the pixels the group's ink can reach: a small group on a
        // big layer allocates and mixes no more than it covers.
        let Some(r) = group_pixels(members, shift, painter.size()) else {
            continue;
        };
        let mut inner = CanvasPainter::new(r.width() as u32, r.height() as u32);
        let moved = Affine::translate(-r.origin().to_vec2()) * shift;
        let inner_st = DrawState {
            transform: moved,
            ..*st
        };
        put(&mut inner, members, depth + 1, moved, &inner_st);
        if let Some(picture) = inner.picture() {
            let (w, h) = inner.size();
            let src = Rect::new(0.0, 0.0, f64::from(w), f64::from(h));
            let dst = Rect::from_origin_size(r.origin(), src.size());
            let mix = DrawState {
                transform: Affine::IDENTITY,
                blend: group.mode.peniko(),
                ..*st
            };
            painter.draw_image(&picture, src, dst, &mix);
        }
    }
}

/// The whole pixels of a `w` by `h` painter that `ops`, moved by
/// `shift`, can ink: their bounds, a stroke's reach and a pixel of
/// smoothing on each side, kept to the painter. `None` when that is none.
fn group_pixels(ops: &[Op], shift: Affine, (w, h): (u32, u32)) -> Option<Rect> {
    let ink = ops
        .iter()
        .map(|op| {
            let r = op.style.reach() + 1.0;
            shift
                .transform_rect_bbox(op.path.bounding_box())
                .inflate(r, r)
        })
        .reduce(|a, b| a.union(b))?;
    let r = ink
        .intersect(Rect::new(0.0, 0.0, f64::from(w), f64::from(h)))
        .expand();
    (r.width() > 0.0 && r.height() > 0.0).then_some(r)
}

/// A picture of the pixels as an op that draws it where they were drawn.
fn picture_op(px: &Pixels) -> Option<Op> {
    let data = px
        .channels
        .iter()
        .map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8)
        .collect();
    let image = ImageHandle::from_premultiplied(px.w as u32, px.h as u32, data).ok()?;
    let rect = px.rect;
    Some(Op {
        path: Arc::new(rect.to_path(TOLERANCE)),
        style: ShapeStyle::Fill(FillRule::NonZero),
        brush: Brush::Image(Arc::new(ImageBrush {
            image,
            transform: Affine::translate(rect.origin().to_vec2()),
            repeat: [false, false],
            smooth: true,
            opacity: 1.0,
        })),
        groups: Vec::new(),
    })
}

/// What `ops` draw, blurred: one picture in their place.
fn blurred(ops: &[Op], area: Rect, sigma: f64, across: bool, down: bool) -> Option<Op> {
    let radii = box_radii(sigma);
    let r = radii.iter().sum::<usize>() as f64;
    if r == 0.0 || !(across || down) {
        return None;
    }
    let (rx, ry) = (if across { r } else { 0.0 }, if down { r } else { 0.0 });
    let rect = pixel_rect(ops, |b| b.inflate(rx, ry), area, r)?;
    let mut px = draw(ops, rect, Vec2::ZERO)?;
    blur(&mut px.channels, px.w, px.h, 4, radii, across, down);
    picture_op(&px)
}

/// A drop shadow's colour (premultiplied, its opacity in its alpha), how
/// far it lies from the layer and how soft it is.
#[derive(Clone, Copy)]
struct Shadow {
    color: Rgba,
    offset: Vec2,
    sigma: f64,
}

/// The shadow `ops` cast: a picture to draw under them. One that neither
/// moves nor softens still shows through a translucent layer.
fn shadowed(ops: &[Op], area: Rect, shadow: Shadow) -> Option<Op> {
    if shadow.color.a <= 0.0 {
        return None;
    }
    let offset = shadow.offset;
    let radii = box_radii(shadow.sigma);
    let r = radii.iter().sum::<usize>() as f64;
    let rect = pixel_rect(
        ops,
        |b| b.union(b + offset).inflate(r, r),
        area,
        r + offset.hypot(),
    )?;
    // The coverage, drawn where the shadow falls, parts of a pixel too.
    let mut px = draw(ops, rect, offset)?;
    let mut alpha: Vec<f32> = px.channels.iter().skip(3).step_by(4).copied().collect();
    blur(&mut alpha, px.w, px.h, 1, radii, true, true);
    let c = shadow.color;
    px.channels = alpha
        .iter()
        .flat_map(|&a| [c.r * a, c.g * a, c.b * a, c.a * a])
        .collect();
    picture_op(&px)
}

/// The radii of the three box blurs that together come near a Gaussian
/// of `sigma` (Kovesi, "Fast Almost-Gaussian Filtering").
fn box_radii(sigma: f64) -> [usize; 3] {
    if sigma.is_nan() || sigma <= 0.0 {
        return [0; 3];
    }
    const N: f64 = 3.0;
    let var = sigma * sigma;
    let mut wl = ((12.0 * var / N) + 1.0).sqrt().floor() as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let wlf = wl as f64;
    let m = ((12.0 * var - N * wlf * wlf - 4.0 * N * wlf - 3.0 * N) / (-4.0 * wlf - 4.0)).round();
    [0, 1, 2].map(|i| {
        let width = if (i as f64) < m { wl } else { wu };
        ((width - 1) / 2).max(0) as usize
    })
}

/// Blurs `px`, `w` by `h` of `n` channels each, by three box blurs of
/// `radii`, across and down as asked. Outside the picture is transparent.
fn blur(px: &mut [f32], w: usize, h: usize, n: usize, radii: [usize; 3], across: bool, down: bool) {
    let mut line = Vec::new();
    if across {
        for row in px.chunks_exact_mut(w * n) {
            for &r in &radii {
                box_line(row, n, r, &mut line);
            }
        }
    }
    if down {
        let mut column = vec![0.0f32; h * n];
        for x in 0..w {
            for y in 0..h {
                column[y * n..(y + 1) * n].copy_from_slice(&px[(y * w + x) * n..][..n]);
            }
            for &r in &radii {
                box_line(&mut column, n, r, &mut line);
            }
            for y in 0..h {
                px[(y * w + x) * n..][..n].copy_from_slice(&column[y * n..(y + 1) * n]);
            }
        }
    }
}

/// One box blur of radius `r` along a line of `n`-channel values.
fn box_line(values: &mut [f32], n: usize, r: usize, scratch: &mut Vec<f32>) {
    if r == 0 {
        return;
    }
    let len = values.len() / n;
    scratch.clear();
    scratch.extend_from_slice(values);
    let scale = 1.0 / (2 * r + 1) as f32;
    for c in 0..n {
        let at = |i: usize| scratch[i * n + c];
        // The sum of the window around index 0.
        let mut sum: f32 = (0..=r.min(len - 1)).map(at).sum();
        for i in 0..len {
            values[i * n + c] = sum * scale;
            if i + r + 1 < len {
                sum += at(i + r + 1);
            }
            if let Some(j) = i.checked_sub(r) {
                sum -= at(j);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_boxes_come_near_the_sigma() {
        for sigma in [1.0, 2.5, 6.0, 20.0] {
            // A box of radius r has variance r(r + 1) / 3.
            let var: f64 = box_radii(sigma)
                .iter()
                .map(|&r| (r * (r + 1)) as f64 / 3.0)
                .sum();
            assert!((var.sqrt() - sigma).abs() < 0.6, "{sigma}: {}", var.sqrt());
        }
        assert_eq!(box_radii(0.0), [0; 3]);
    }

    #[test]
    fn a_box_blur_keeps_the_total() {
        let mut v = vec![0.0f32; 21];
        v[10] = 1.0;
        let mut scratch = Vec::new();
        box_line(&mut v, 1, 3, &mut scratch);
        let total: f32 = v.iter().sum();
        assert!((total - 1.0).abs() < 1e-5, "{total}");
        assert_eq!(v[7], v[13]);
        assert_eq!(v[6], 0.0);
    }

    /// A layer whose side the painter cannot hold is drawn without the
    /// effects that need it as pixels, not indexed past the painter's
    /// pixels: 65536 by 200 is under `MAX_PIXELS` but past `MAX_SIDE`.
    #[test]
    fn a_layer_too_wide_for_the_painter_keeps_its_shapes() {
        use serde_json::json;
        let wide = Rect::new(0.0, 0.0, 65536.0, 200.0);
        assert!(wide.area() <= MAX_PIXELS);
        let op = |a: f32| Op {
            path: Arc::new(wide.to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(1.0, 0.0, 0.0, a)),
            groups: Vec::new(),
        };
        let fixed = |v: serde_json::Value| crate::model::prop(&json!({ "a": 0, "k": v }));
        let effect = |kind, controls| Effect {
            kind,
            enabled: true,
            controls,
        };
        let shadow = effect(
            EffectKind::DropShadow,
            vec![
                fixed(json!([0, 0, 0, 1])),
                fixed(json!(255)),
                fixed(json!(135)),
                fixed(json!(10)),
                fixed(json!(20)),
            ],
        );
        let blur = effect(
            EffectKind::GaussianBlur,
            vec![fixed(json!(20)), fixed(json!(1))],
        );
        let tint = effect(
            EffectKind::Tint,
            vec![fixed(json!([0, 0, 0, 1])), fixed(json!([1, 1, 1, 1]))],
        );
        for e in [shadow, blur, tint] {
            let mut ops = vec![op(1.0), op(0.5)];
            apply(
                std::slice::from_ref(&e),
                0.0,
                Affine::IDENTITY,
                wide,
                None,
                &mut ops,
            );
            assert_eq!(ops.len(), 2, "{:?}", e.kind);
            assert!(ops.iter().all(|o| matches!(o.brush, Brush::Solid(_))));
        }
    }

    /// Levels whose alpha output black is above 0 shows the clear pixels
    /// of a precomp's whole rectangle, not only what it drew.
    #[test]
    fn levels_raising_alpha_colour_the_layers_box_grown_by_a_tenth() {
        let area = Rect::new(0.0, 0.0, 40.0, 40.0);
        let mut ops = vec![Op {
            path: Arc::new(Rect::new(10.0, 10.0, 20.0, 20.0).to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(1.0, 1.0, 1.0, 1.0)),
            groups: Vec::new(),
        }];
        let half = Levels {
            out_black: 0.5,
            ..Levels::IDENTITY
        };
        let map = ColorMap::Levels(ChannelLevels {
            rgb: Levels::IDENTITY,
            channels: [Levels::IDENTITY, Levels::IDENTITY, Levels::IDENTITY, half],
            tables: None,
        });
        recolour_drawn(&mut ops, &map, area, Affine::IDENTITY, None);
        let [op] = ops.as_slice() else {
            panic!("{} ops", ops.len());
        };
        let Brush::Image(image) = &op.brush else {
            panic!("not drawn into pixels");
        };
        // The square is 10 wide, so the region runs from 9 to 21.
        assert_eq!((image.image.width(), image.image.height()), (12, 12));
        // A clear corner is now black at half opacity; the square stays.
        assert_eq!(image.image.data()[..4], [0, 0, 0, 128]);
        let middle = (6 * 12 + 6) * 4;
        assert_eq!(image.image.data()[middle..middle + 4], [255; 4]);
    }

    /// A Threshold of a gradient thresholds each colour along it, not the
    /// two stops: black then white, never the ramp between mapped ends.
    #[test]
    fn threshold_of_a_gradient_is_drawn_into_pixels() {
        use ljos::item::{GradientGeometry, GradientStop, Spread};
        let stop = |offset, v| GradientStop {
            offset,
            color: Rgba::from_straight(v, v, v, 1.0),
        };
        let ramp = BrushGradient::new(
            GradientGeometry::Linear {
                start: Point::new(0.0, 0.0),
                end: Point::new(20.0, 0.0),
            },
            vec![stop(0.0, 0.0), stop(1.0, 1.0)],
            Spread::Pad,
        );
        let area = Rect::new(0.0, 0.0, 40.0, 40.0);
        let mut ops = vec![Op {
            path: Arc::new(Rect::new(0.0, 0.0, 20.0, 4.0).to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Gradient(Arc::new(ramp)),
            groups: Vec::new(),
        }];
        recolour_drawn(
            &mut ops,
            &ColorMap::Threshold(0.5),
            area,
            Affine::IDENTITY,
            None,
        );
        let [op] = ops.as_slice() else {
            panic!("{} ops", ops.len());
        };
        let Brush::Image(image) = &op.brush else {
            panic!("the gradient's stops mapped, not its pixels");
        };
        let (w, data) = (image.image.width() as usize, image.image.data());
        let row = w * 4 * 2;
        assert_eq!(data[row..row + 4], [0, 0, 0, 255]);
        assert_eq!(data[row + (w - 1) * 4..row + w * 4], [255; 4]);
    }

    /// On a turned layer the lifted region is turned with it: the pixels
    /// of its box outside it stay clear.
    #[test]
    fn levels_raising_alpha_colour_only_a_turned_layers_region() {
        let area = Rect::new(0.0, 0.0, 40.0, 40.0);
        let world = Affine::rotate_about(std::f64::consts::FRAC_PI_4, Point::new(15.0, 15.0));
        let mut square = Rect::new(10.0, 10.0, 20.0, 20.0).to_path(TOLERANCE);
        square.apply_affine(world);
        let mut ops = vec![Op {
            path: Arc::new(square),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(1.0, 1.0, 1.0, 1.0)),
            groups: Vec::new(),
        }];
        let half = Levels {
            out_black: 0.5,
            ..Levels::IDENTITY
        };
        let map = ColorMap::Levels(ChannelLevels {
            rgb: Levels::IDENTITY,
            channels: [Levels::IDENTITY, Levels::IDENTITY, Levels::IDENTITY, half],
            tables: None,
        });
        recolour_drawn(&mut ops, &map, area, world, None);
        let [op] = ops.as_slice() else {
            panic!("{} ops", ops.len());
        };
        let Brush::Image(image) = &op.brush else {
            panic!("not drawn into pixels");
        };
        let (w, h) = (image.image.width() as usize, image.image.height() as usize);
        let data = image.image.data();
        let px = |x: usize, y: usize| &data[(y * w + x) * 4..(y * w + x) * 4 + 4];
        // The box's corner lies outside the turned region.
        assert_eq!(px(0, 0), [0, 0, 0, 0]);
        assert_eq!(px(w / 2, h / 2), [255; 4]);
        // The region's tip, past the square's, is lifted black.
        let tip = px(0, h / 2);
        assert!(tip[..3] == [0, 0, 0] && tip[3] > 0, "{tip:?}");
    }

    /// Levels raising alpha that cannot be drawn into pixels (more of
    /// them than `MAX_PIXELS`) maps the layer's shapes, and only those:
    /// the clear region put in to be drawn into pixels is taken out
    /// again, not left as a solid of the lifted colour. A clear op of the
    /// layer's own is kept.
    #[test]
    fn levels_raising_alpha_past_the_pixels_maps_only_the_layers_own_ops() {
        let big = Rect::new(0.0, 0.0, 5000.0, 5000.0);
        assert!(big.area() > MAX_PIXELS);
        let op = |rect: Rect, c: Rgba| Op {
            path: Arc::new(rect.to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(c),
            groups: Vec::new(),
        };
        let mut ops = vec![
            op(Rect::new(0.0, 0.0, 10.0, 10.0), Rgba::TRANSPARENT),
            op(big, Rgba::from_straight(1.0, 1.0, 1.0, 1.0)),
        ];
        let half = Levels {
            out_black: 0.5,
            ..Levels::IDENTITY
        };
        let map = ColorMap::Levels(ChannelLevels {
            rgb: Levels::IDENTITY,
            channels: [Levels::IDENTITY, Levels::IDENTITY, Levels::IDENTITY, half],
            tables: None,
        });
        recolour_drawn(&mut ops, &map, big, Affine::IDENTITY, None);
        let [own_clear, square] = ops.as_slice() else {
            panic!("{} ops", ops.len());
        };
        assert_eq!(
            own_clear.path.bounding_box(),
            Rect::new(0.0, 0.0, 10.0, 10.0)
        );
        // Mapped as the file has it: clear raised to black at half opacity.
        assert_eq!(
            own_clear.brush,
            Brush::Solid(Rgba::from_straight(0.0, 0.0, 0.0, 0.5))
        );
        assert_eq!(square.path.bounding_box(), big);
        assert_eq!(
            square.brush,
            Brush::Solid(Rgba::from_straight(1.0, 1.0, 1.0, 1.0))
        );
    }

    fn fixed(v: serde_json::Value) -> Prop {
        crate::model::prop(&serde_json::json!({ "a": 0, "k": v }))
    }

    fn red_square() -> Vec<Op> {
        vec![Op {
            path: Arc::new(Rect::new(10.0, 10.0, 20.0, 20.0).to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(1.0, 0.0, 0.0, 1.0)),
            groups: Vec::new(),
        }]
    }

    fn applied(kind: EffectKind, controls: Vec<Prop>) -> Vec<Op> {
        let mut ops = red_square();
        let effect = Effect {
            kind,
            enabled: true,
            controls,
        };
        let area = Rect::new(0.0, 0.0, 40.0, 40.0);
        apply(&[effect], 0.0, Affine::IDENTITY, area, None, &mut ops);
        ops
    }

    fn solid(ops: &[Op]) -> Rgba {
        let [op] = ops else {
            panic!("{} ops", ops.len());
        };
        let Brush::Solid(c) = op.brush else {
            panic!("not a solid");
        };
        c
    }

    /// Hue/Saturation draws its master controls only, as Skottie does:
    /// with a channel range of its own selected the layer is drawn as it
    /// was. The channel is truncated, as Skottie reads it.
    #[test]
    fn hue_saturation_turns_only_with_the_master_channel() {
        let hue_120 = |channel: f64| {
            let controls = [channel, 0.0, 120.0, 0.0, 0.0]
                .map(|v| fixed(serde_json::json!(v)))
                .into();
            solid(&applied(EffectKind::HueSaturation, controls))
        };
        let red = Rgba::from_straight(1.0, 0.0, 0.0, 1.0);
        for master in [1.0, 1.5] {
            let c = hue_120(master);
            assert!(near([c.r, c.g, c.b], [0.0, 1.0, 0.0]), "{master}: {c:?}");
        }
        for range in [0.0, 2.0, 0.9, 7.0] {
            assert_eq!(hue_120(range), red, "{range}");
        }
    }

    /// Easy Levels' channel control: 1 red, green and blue together, 2
    /// red, 3 green, 4 blue, 5 alpha, as Skottie maps it; any other is
    /// left undrawn and the layer drawn as it was.
    #[test]
    fn easy_levels_maps_the_channel_its_control_names() {
        // Input white at a half: 0.25 goes to 0.5 on the curve's channel.
        let controls = |channel: f64| -> Vec<Prop> {
            [channel, 0.0, 0.0, 0.5, 1.0, 0.0, 1.0, 1.0, 1.0]
                .map(|v| fixed(serde_json::json!(v)))
                .into()
        };
        // Curves of `ChannelLevels::at`: together, red, green, blue, alpha.
        for (channel, curve) in [(1.0, 0), (2.0, 1), (3.0, 2), (4.0, 3), (5.0, 4)] {
            let levels = easy_levels(&controls(channel), 0.0).expect("a channel");
            for i in 0..5 {
                let want = if i == curve { 0.5 } else { 0.25 };
                assert_eq!(levels.at(i, 0.25), want, "channel {channel}, curve {i}");
            }
        }
        for other in [0.0, 6.0, -1.0] {
            assert!(easy_levels(&controls(other), 0.0).is_none(), "{other}");
            let red = Rgba::from_straight(1.0, 0.0, 0.0, 1.0);
            assert_eq!(
                solid(&applied(EffectKind::EasyLevels, controls(other))),
                red
            );
        }
    }

    fn square(c: [f32; 3], groups: Vec<crate::render::BlendGroup>) -> Op {
        Op {
            path: Arc::new(Rect::new(0.0, 0.0, 8.0, 8.0).to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(c[0], c[1], c[2], 1.0)),
            groups,
        }
    }

    fn group(mode: ljos::item::BlendMode, id: u32) -> crate::render::BlendGroup {
        crate::render::BlendGroup { mode, id }
    }

    fn near_px(got: &[f32], want: Rgba) -> bool {
        got.iter()
            .zip([want.r, want.g, want.b, want.a])
            .all(|(a, b)| (a - b).abs() <= 2.0 / 255.0)
    }

    /// A blend group is drawn into the pixels its ink reaches, not the
    /// whole layer, and mixed in where it was drawn.
    #[test]
    fn a_blend_group_is_drawn_into_its_own_pixels_and_mixed_in_place() {
        let multiply = group(ljos::item::BlendMode::Multiply, 1);
        let at = |r: Rect, c: [f32; 3], groups| Op {
            path: Arc::new(r.to_path(TOLERANCE)),
            ..square(c, groups)
        };
        let small = Rect::new(20.0, 20.0, 28.0, 28.0);
        let ops = vec![
            at(Rect::new(0.0, 0.0, 32.0, 32.0), [1.0, 0.0, 0.0], Vec::new()),
            at(small, [0.0, 1.0, 0.0], vec![multiply]),
        ];
        assert_eq!(
            group_pixels(&ops[1..], Affine::IDENTITY, (32, 32)),
            Some(Rect::new(19.0, 19.0, 29.0, 29.0))
        );
        // Kept to the painter: a group off its edge has no pixels.
        let off = Affine::translate((100.0, 0.0));
        assert_eq!(group_pixels(&ops[1..], off, (32, 32)), None);
        let px = draw(&ops, Rect::new(0.0, 0.0, 32.0, 32.0), Vec2::ZERO).unwrap();
        let pixel = |x: usize, y: usize| &px.channels[(y * px.w + x) * 4..][..4];
        let red = Rgba::from_straight(1.0, 0.0, 0.0, 1.0);
        let black = Rgba::from_straight(0.0, 0.0, 0.0, 1.0);
        assert!(near_px(pixel(24, 24), black), "{:?}", pixel(24, 24));
        assert!(near_px(pixel(4, 4), red), "{:?}", pixel(4, 4));
        assert!(near_px(pixel(18, 24), red), "{:?}", pixel(18, 24));
    }

    /// A tint over a blend group maps what the group made with what lies
    /// beneath it: red multiplied by green is black, and stays black. Op
    /// by op it would be the product of two greys.
    #[test]
    fn a_tint_maps_a_blend_group_as_mixed() {
        use serde_json::json;
        let fixed = |v: serde_json::Value| crate::model::prop(&json!({ "a": 0, "k": v }));
        let tint = Effect {
            kind: EffectKind::Tint,
            enabled: true,
            controls: vec![
                fixed(json!([0, 0, 0, 1])),
                fixed(json!([1, 1, 1, 1])),
                fixed(json!(100)),
            ],
        };
        let multiply = group(ljos::item::BlendMode::Multiply, 1);
        let mut ops = vec![
            square([1.0, 0.0, 0.0], Vec::new()),
            square([0.0, 1.0, 0.0], vec![multiply]),
        ];
        let area = Rect::new(0.0, 0.0, 8.0, 8.0);
        apply(&[tint], 0.0, Affine::IDENTITY, area, None, &mut ops);
        let [op] = ops.as_slice() else {
            panic!("drawn into one picture, not {} ops", ops.len())
        };
        let Brush::Image(brush) = &op.brush else {
            panic!("a picture")
        };
        let at = (4 * brush.image.width() as usize + 4) * 4;
        let data = brush.image.data().to_vec();
        let px: Vec<f32> = data[at..at + 4]
            .iter()
            .map(|&c| f32::from(c) / 255.0)
            .collect();
        assert!(
            near_px(&px, Rgba::from_straight(0.0, 0.0, 0.0, 1.0)),
            "{px:?}"
        );
    }

    /// Groups nest: the inner one mixes with the outer one's own drawing
    /// only, and the outer one's result with what lies beneath.
    #[test]
    fn nested_blend_groups_mix_inside_out() {
        use ljos::item::BlendMode;
        let (c0, c1, c2) = ([0.5, 0.25, 0.75], [0.9, 0.1, 0.3], [0.2, 0.8, 0.6]);
        let screen = group(BlendMode::Screen, 1);
        let difference = group(BlendMode::Difference, 2);
        let ops = vec![
            square(c0, Vec::new()),
            square(c1, vec![screen]),
            square(c2, vec![screen, difference]),
        ];
        let px = draw(&ops, Rect::new(0.0, 0.0, 8.0, 8.0), Vec2::ZERO).expect("drawn");
        let solid = |c: [f32; 3]| Rgba::from_straight(c[0], c[1], c[2], 1.0);
        let inner = BlendMode::Difference.composite(solid(c1), solid(c2));
        let want = BlendMode::Screen.composite(solid(c0), inner);
        let at = (4 * px.w + 4) * 4;
        assert!(
            near_px(&px.channels[at..at + 4], want),
            "{:?} vs {want:?}",
            &px.channels[at..at + 4]
        );
    }

    #[test]
    fn tritone_meets_its_three_colours() {
        let map = ColorMap::Tritone {
            bright: [1.0, 1.0, 0.0],
            mid: [0.0, 1.0, 0.0],
            dark: [1.0, 0.0, 0.0],
            blend: 0.0,
        };
        assert!(near(map.straight([0.0; 3], 1.0).0, [1.0, 0.0, 0.0]));
        assert!(near(map.straight([1.0; 3], 1.0).0, [1.0, 1.0, 0.0]));
        assert!(near(map.straight([0.5; 3], 1.0).0, [0.0, 1.0, 0.0]));
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3)
    }

    #[test]
    fn levels_map_the_input_range_to_the_output_range() {
        let levels = |in_black, in_white, gamma, out_black, out_white| Levels {
            in_black,
            in_white,
            gamma,
            out_black,
            out_white,
            ..Levels::IDENTITY
        };
        assert_eq!(Levels::IDENTITY.map(0.25), 0.25);
        assert_eq!(levels(0.0, 0.5, 1.0, 0.0, 1.0).map(0.25), 0.5);
        assert_eq!(levels(0.0, 0.5, 1.0, 0.0, 1.0).map(0.75), 1.0);
        assert!((levels(0.0, 1.0, 2.0, 0.0, 1.0).map(0.25) - 0.5).abs() < 1e-6);
        // A reversed input range turns the curve round.
        assert_eq!(levels(1.0, 0.0, 1.0, 0.0, 1.0).map(0.25), 0.75);
        // An output range alone squeezes it.
        assert_eq!(levels(0.0, 1.0, 1.0, 0.25, 0.75).map(1.0), 0.75);
        // Unclipped, the curve runs past the output white up to 1.
        let open = Levels {
            clip_white: false,
            ..levels(0.0, 0.5, 1.0, 0.0, 0.8)
        };
        assert_eq!(open.map(0.5), 0.8);
        assert_eq!(open.map(1.0), 1.0);
        assert_eq!(levels(0.0, 0.5, 1.0, 0.0, 0.8).map(1.0), 0.8);
    }

    #[test]
    fn pro_levels_tables_take_a_full_channel_to_black_at_a_gamma_of_0() {
        let curve = Levels {
            gamma: 0.0,
            out_black: 0.25,
            ..Levels::IDENTITY
        };
        let mut levels = ChannelLevels {
            rgb: curve,
            channels: [Levels::IDENTITY; 4],
            tables: None,
        };
        // Read straight off the curve, a full channel stays full.
        assert_eq!(levels.at(0, 1.0), 1.0);
        levels.tables = Some(Box::new([
            curve.table(),
            Levels::IDENTITY.table(),
            Levels::IDENTITY.table(),
            Levels::IDENTITY.table(),
            Levels::IDENTITY.table(),
        ]));
        assert_eq!(levels.at(0, 1.0), 0.25);
        assert_eq!(levels.at(0, 0.5), 0.25);
        // An identity table reads back what it is given, near enough.
        assert!((levels.at(1, 0.3) - 0.3).abs() < 2e-3);
        assert!((levels.at(1, 1.0) - 1.0).abs() < 1e-6);
    }

    /// Gamma 0 past an input white below 1, onto an output range of no
    /// width, is that output, not nought times infinity.
    #[test]
    fn pro_levels_tables_past_the_input_range_take_its_end() {
        let curve = Levels {
            in_white: 0.5,
            gamma: 0.0,
            out_black: 0.5,
            out_white: 0.5,
            ..Levels::IDENTITY
        };
        assert!(
            curve.table().iter().all(|&v| v == 0.5),
            "{:?}",
            curve.table()
        );
        let reversed = Levels {
            in_black: 0.5,
            in_white: 0.0,
            gamma: 0.0,
            ..Levels::IDENTITY
        };
        let table = reversed.table();
        assert_eq!((table[0], table[255]), (1.0, 0.0));
        assert!(table.iter().all(|v| v.is_finite()));
    }

    /// Easy Levels whose ends go where they are, unbent, maps nothing,
    /// as Skottie skips it: not even a clip.
    #[test]
    fn easy_levels_with_each_end_in_place_maps_nothing() {
        let controls: Vec<Prop> = [1.0, 0.0, 0.3, 0.3, 1.0, 0.3, 0.3, 1.0, 1.0]
            .map(|v| fixed(serde_json::json!(v)))
            .into();
        let levels = easy_levels(&controls, 0.0).expect("a channel");
        for v in [0.0, 0.2, 0.3, 0.9] {
            assert_eq!(levels.at(0, v), v);
        }
    }

    #[test]
    fn black_and_white_weighs_each_hue() {
        let map = ColorMap::BlackAndWhite([0.4, 0.6, 0.4, 0.6, 0.2, 0.8]);
        assert!(near(map.straight([1.0, 0.0, 0.0], 1.0).0, [0.4; 3]));
        assert!(near(map.straight([1.0, 1.0, 0.0], 1.0).0, [0.6; 3]));
        assert!(near(map.straight([1.0, 0.0, 1.0], 1.0).0, [0.8; 3]));
        assert!(near(map.straight([0.5; 3], 1.0).0, [0.5; 3]));
    }

    #[test]
    fn brightness_and_contrast_follow_after_effects_curves() {
        // 2^(1.8 / 3) steeper towards white.
        let b = brightness_contrast([0.5; 3], 50.0, 0.0, false);
        assert!(near(b, [1.0 - 0.5f32.powf(2f32.powf(0.6)); 3]), "{b:?}");
        // Contrast keeps the middle grey and the ends.
        for v in [0.0, 0.5, 1.0] {
            assert!(near(brightness_contrast([v; 3], 0.0, 80.0, false), [v; 3]));
        }
        assert!(brightness_contrast([0.25; 3], 0.0, 80.0, false)[0] < 0.25);
        // Legacy: brightness an offset out of 255, contrast -100 flat grey.
        assert!(near(
            brightness_contrast([0.4; 3], 51.0, 0.0, true),
            [0.6; 3]
        ));
        assert!(near(
            brightness_contrast([0.9; 3], 0.0, -100.0, true),
            [0.5; 3]
        ));
    }

    #[test]
    fn hue_saturation_turns_hues_and_greys_them() {
        assert!(near(
            hue_saturation([1.0, 0.0, 0.0], 120.0, 0.0, 0.0),
            [0.0, 1.0, 0.0]
        ));
        assert!(near(
            hue_saturation([1.0, 0.5, 0.0], 0.0, -100.0, 0.0),
            [0.5; 3]
        ));
        assert!(near(hue_saturation([0.5; 3], 0.0, 0.0, 50.0), [0.75; 3]));
        assert!(near(hue_saturation([0.5; 3], 0.0, 0.0, -50.0), [0.25; 3]));
        // Saturating stops where a channel would leave 0 to 1.
        let s = hue_saturation([0.6, 0.4, 0.4], 0.0, 100.0, 0.0);
        assert!(s.iter().all(|c| (0.0..=1.0).contains(c)), "{s:?}");
    }

    #[test]
    fn hsl_goes_there_and_back() {
        for rgb in [
            [1.0, 0.0, 0.0],
            [0.2, 0.6, 0.9],
            [0.5, 0.5, 0.5],
            [0.9, 0.1, 0.7],
        ] {
            assert!(near(from_hsl(to_hsl(rgb)), rgb), "{rgb:?}");
        }
    }

    #[test]
    fn invert_turns_the_channel_asked() {
        let red = [1.0, 0.0, 0.0];
        assert!(near(invert(1, red, 1.0).0, [0.0, 1.0, 1.0]));
        assert!(near(invert(3, red, 1.0).0, [1.0, 1.0, 0.0]));
        assert_eq!(invert(16, red, 0.25).1, 0.75);
        // Y only: the luma turned round, the colour kept.
        let (y, _) = invert(12, [0.5; 3], 1.0);
        assert!(near(y, [0.5; 3]), "{y:?}");
    }

    #[test]
    fn grey_is_the_mean_of_the_light() {
        // Blue is a third of white's light.
        assert!((grey([0.0, 0.0, 1.0]) - to_srgb(1.0 / 3.0)).abs() < 1e-6);
        assert!((grey([0.5; 3]) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_transform_effect_moves_scales_and_fades_about_its_anchor() {
        use serde_json::json;
        let fixed = |v: serde_json::Value| crate::model::prop(&json!({ "a": 0, "k": v }));
        let controls = [
            json!([50, 50]),
            json!([30, 50]),
            json!(1),
            json!(50),
            json!(200),
            json!(0),
            json!(0),
            json!(90),
            json!(50),
        ]
        .map(fixed)
        .into();
        let effect = Effect {
            kind: EffectKind::Transform,
            enabled: true,
            controls,
        };
        let (m, alpha) = transform(std::slice::from_ref(&effect), 0.0);
        assert_eq!(alpha, 0.5);
        // Uniform: the height's 50 both ways, then a quarter turn.
        let p = m * Point::new(70.0, 50.0);
        assert!((p - Point::new(30.0, 60.0)).hypot() < 1e-9, "{p:?}");
        let off = Effect {
            enabled: false,
            ..effect
        };
        assert_eq!(transform(&[off], 0.0), (Affine::IDENTITY, 1.0));
    }
}
