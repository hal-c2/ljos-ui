//! The baked pixels against the full path's: the same text laid out by the
//! full engine and drawn by the reference renderer (`VelloCpuReference`,
//! which fills each outline at its exact pen), and laid out from the bake
//! and drawn by blending its masks, as a device's renderer would.
//!
//! They cannot agree exactly: the bake draws each glyph once, at a whole
//! pixel, where the reference draws it at its pen's fraction, so an edge
//! may sit up to half a pixel apart. What is held to a tolerance is what a
//! reader sees: how much ink each picture has, where it sits, and how far
//! the average inked pixel differs. The numbers are printed, A4 against
//! A8, for docs/research/16-small-devices.md.

use std::sync::{Arc, OnceLock};

use ljos_glyphs::{Bake, Coverage, Params, lay_out};
use ljos_glyphs_bake::Baked;
use ljos_render::kurbo::{Rect, Size, Vec2};
use ljos_render::{
    Decorations, DisplayListBuilder, FrameView, RasterConfig, RenderTree, Rgba, TextMode,
    VelloCpuReference,
};
use ljos_text::{LayoutParams, TextEngine};

use super::{bake_with, key, styles, text_style};

const TEXT: &str = "The quick brown fox jumps over the lazy dog.\nAVATAR Toyota WAVE 0123456789 (caf\u{e9}) {[x-ray]}";

/// The margin around the text, in pixels.
const MARGIN: u32 = 4;

/// Ink, 0 (white) to 255 (black), a row after another.
struct Picture {
    width: u32,
    height: u32,
    ink: Vec<u8>,
}

impl Picture {
    fn at(&self, x: u32, y: u32) -> u8 {
        self.ink[(y * self.width + x) as usize]
    }

    fn total(&self) -> u64 {
        self.ink.iter().map(|&i| u64::from(i)).sum()
    }

    /// The ink's centre, in pixels.
    fn centre(&self) -> (f64, f64) {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        for y in 0..self.height {
            for x in 0..self.width {
                let i = f64::from(self.at(x, y));
                sx += i * f64::from(x);
                sy += i * f64::from(y);
                n += i;
            }
        }
        (sx / n, sy / n)
    }
}

fn full(style: &ljos_glyphs_bake::Style, width: u32, height: u32) -> Picture {
    let mut engine = TextEngine::new();
    let layout = engine.layout(TEXT, &text_style(style), &LayoutParams::default());
    let mut tree = RenderTree::new();
    let root = tree.root();
    let (w, h) = (f64::from(width), f64::from(height));
    tree.set_size(root, Size::new(w, h));
    let node = tree.add_child(root);
    tree.set_pos(node, f64::from(MARGIN), f64::from(MARGIN));
    tree.set_size(node, Size::new(w, h));
    let mut b = DisplayListBuilder::new();
    for line in &layout.lines {
        for run in &line.runs {
            b.glyphs(
                Arc::clone(&run.glyphs),
                Vec2::ZERO,
                Rgba::BLACK,
                Decorations::default(),
            );
        }
    }
    tree.set_content(node, Some(b.finish_arc()));
    let snap = tree.compose(Rect::new(0.0, 0.0, w, h), 1);
    let img = VelloCpuReference::new(RasterConfig {
        background: Rgba::WHITE,
        text: TextMode::Skip,
    })
    .render(&FrameView::new(&snap, 1.0))
    .expect("the reference renders");
    let ink = (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .map(|(x, y)| 255 - img.pixel(x, y)[0])
        .collect();
    Picture {
        width: img.width,
        height: img.height,
        ink,
    }
}

/// The bake's masks blended over white, each over what is under it, as a
/// renderer blends any coverage.
fn baked(bake: &Bake<'_>, style: &ljos_glyphs_bake::Style, width: u32, height: u32) -> Picture {
    let face = bake.find(&key(style)).expect("the style is baked");
    let layout = lay_out(&face, TEXT, &Params::default());
    let mut white = vec![255u32; (width * height) as usize];
    for mask in layout.masks() {
        for my in 0..mask.height {
            for mx in 0..mask.width {
                let x = mask.x + i32::from(mx) + MARGIN as i32;
                let y = mask.y + i32::from(my) + MARGIN as i32;
                if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                    continue;
                }
                let at = (y as u32 * width + x as u32) as usize;
                let coverage = u32::from(mask.at(mx, my));
                white[at] = (white[at] * (255 - coverage) + 127) / 255;
            }
        }
    }
    Picture {
        width,
        height,
        ink: white.into_iter().map(|w| 255 - w as u8).collect(),
    }
}

struct Difference {
    /// Baked ink over the reference's.
    ink_ratio: f64,
    /// How far the ink's centre moved, in pixels.
    shift: f64,
    /// The mean difference over pixels either picture inks, 0 to 255.
    mean: f64,
    /// The largest difference of one pixel.
    max: u8,
}

fn difference(a: &Picture, b: &Picture) -> Difference {
    let (mut sum, mut n, mut max) = (0u64, 0u64, 0u8);
    for y in 0..a.height {
        for x in 0..a.width {
            let (p, q) = (a.at(x, y), b.at(x, y));
            if p == 0 && q == 0 {
                continue;
            }
            let d = p.abs_diff(q);
            sum += u64::from(d);
            n += 1;
            max = max.max(d);
        }
    }
    let (ca, cb) = (a.centre(), b.centre());
    Difference {
        ink_ratio: b.total() as f64 / a.total() as f64,
        shift: ((ca.0 - cb.0).powi(2) + (ca.1 - cb.1).powi(2)).sqrt(),
        mean: sum as f64 / n.max(1) as f64,
        max,
    }
}

fn a8() -> &'static Baked {
    static BAKED: OnceLock<Baked> = OnceLock::new();
    BAKED.get_or_init(|| bake_with(Coverage::A8))
}

/// How far a baked picture may be from the reference's. The bake draws a
/// glyph at its pen rounded to a whole pixel, so an edge may move by up
/// to half a pixel, which a pixel of a stem can turn into a difference of
/// half its ink; averaged over the inked pixels, and in total ink, the
/// pictures stay this close. The pen and the baseline each round by up to
/// half a pixel, so the ink's centre may move by up to their hypotenuse,
/// √0.5, and no further.
const MAX_MEAN: f64 = 40.0;
const INK: std::ops::RangeInclusive<f64> = 0.95..=1.05;
const MAX_SHIFT: f64 = std::f64::consts::FRAC_1_SQRT_2;

#[test]
fn baked_pixels_agree_with_the_full_path_within_the_tolerance() {
    let bakes = [("A4", super::shared()), ("A8", a8())];
    let mut failures = Vec::new();
    eprintln!("style | coverage | ink ratio | centre shift px | mean diff | max diff");
    for style in styles() {
        let face = Bake::open(&bakes[0].1.bytes)
            .unwrap()
            .find(&key(&style))
            .unwrap();
        let layout = lay_out(&face, TEXT, &Params::default());
        let width = (layout.natural_width_64 / 64) as u32 + 2 * MARGIN + 2;
        let height = (layout.implicit_height_64 / 64) as u32 + 2 * MARGIN + 2;
        let reference = full(&style, width, height);
        for (name, baked_bytes) in bakes {
            let bake = Bake::open(&baked_bytes.bytes).unwrap();
            let picture = baked(&bake, &style, reference.width, reference.height);
            let d = difference(&reference, &picture);
            eprintln!(
                "{style} | {name} | {:.3} | {:.3} | {:.1} | {}",
                d.ink_ratio, d.shift, d.mean, d.max
            );
            if d.mean > MAX_MEAN || !INK.contains(&d.ink_ratio) || d.shift > MAX_SHIFT {
                failures.push(format!(
                    "{style} {name}: ink ×{:.3}, centre moved {:.3} px, mean {:.1}",
                    d.ink_ratio, d.shift, d.mean
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn four_bits_cost_little_against_eight() {
    let (a4, a8) = (super::shared(), a8());
    let style = super::style(14, 400, false);
    let face = Bake::open(&a4.bytes).unwrap().find(&key(&style)).unwrap();
    let layout = lay_out(&face, TEXT, &Params::default());
    let width = (layout.natural_width_64 / 64) as u32 + 2 * MARGIN + 2;
    let height = (layout.implicit_height_64 / 64) as u32 + 2 * MARGIN + 2;
    let four = baked(&Bake::open(&a4.bytes).unwrap(), &style, width, height);
    let eight = baked(&Bake::open(&a8.bytes).unwrap(), &style, width, height);
    let d = difference(&eight, &four);
    eprintln!(
        "A4 against A8 at {style}: mean {:.2}, max {}, bytes {} against {}",
        d.mean,
        d.max,
        a4.bytes.len(),
        a8.bytes.len()
    );
    // A nibble rounds a mask's coverage to the nearest of 16 steps of 17,
    // half a step each; where two glyphs' masks overlap (a kerned pair)
    // both errors add up, to at most one step.
    assert!(d.max <= 17, "within one four-bit step: {}", d.max);
    assert!(a4.bytes.len() < a8.bytes.len());
}
