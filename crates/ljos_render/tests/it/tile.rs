//! T, the 16-bit tile renderer, against R on one watch face (`dial`).
//!
//! A Rust test, not a `features/` scenario: the feature runner drives apps
//! through the shell, which draws with B0 or R, and T draws into a buffer a
//! device hands it, which no app run on a desktop has. What a scenario
//! would say is said here: T's picture is R's within a stated tolerance, a
//! frame drawn in bands is the frame drawn whole, and a damaged frame
//! changes only the damaged pixels.

use std::sync::{Arc, OnceLock};

use ljos_render::kurbo::{Affine, Point, Rect, Vec2};
use ljos_render::peniko::{Blob, FontData};
use ljos_render::{
    AlphaMask, FillRule, FrameSnapshot, FrameView, GlyphMask, GlyphMasks, GlyphOutlines, GlyphRun,
    PixelRect, PositionedGlyph, RasterConfig, RenderBackend, Rgb565Target, Rgba, RgbaImage,
    TextMode, TileRenderer, VelloCpuReference, frame_damage,
};
use skrifa::instance::{LocationRef, Size as FontSize};
use skrifa::{FontRef, MetadataProvider};

use super::dial::{self, Dial};

const FONT: &[u8] = include_bytes!("../../../ljos_text/fonts/LiberationSans-Regular.ttf");

fn font() -> FontData {
    static DATA: OnceLock<FontData> = OnceLock::new();
    DATA.get_or_init(|| FontData::new(Blob::new(Arc::new(FONT)), 0))
        .clone()
}

/// `text` on one line by advance widths, its baseline at the origin.
fn run(text: &str, size: f32) -> Arc<GlyphRun> {
    let font_ref = FontRef::new(FONT).unwrap();
    let charmap = font_ref.charmap();
    let metrics = font_ref.glyph_metrics(FontSize::new(size), LocationRef::default());
    let mut x = 0.0;
    let mut glyphs = Vec::new();
    for c in text.chars() {
        let id = charmap.map(c).expect("the font has the character");
        glyphs.push(PositionedGlyph {
            id: id.to_u32(),
            x,
            y: 0.0,
        });
        x += metrics.advance_width(id).unwrap_or(0.0);
    }
    let s = f64::from(size);
    let bounds = Rect::new(-s, -1.5 * s, f64::from(x) + s, s);
    Arc::new(GlyphRun::new(font(), size, glyphs, 0.0, bounds))
}

fn text() -> Vec<(Arc<GlyphRun>, Vec2)> {
    vec![
        (run("10:09", 64.0), Vec2::new(150.0, 200.0)),
        (run("WED 16", 18.0), Vec2::new(205.0, 120.0)),
        (run("8,412 steps", 17.0), Vec2::new(212.0, 338.0)),
    ]
}

/// A glyph seam for a desktop: each glyph's outline filled by T's own
/// rasterizer at the exact phase asked for.
#[derive(Default)]
struct Outlines {
    outlines: GlyphOutlines,
    last: AlphaMask,
}

impl GlyphMasks for Outlines {
    fn mask(
        &mut self,
        run: &GlyphRun,
        glyph: u32,
        size_px: f32,
        phase: [f32; 2],
    ) -> Option<GlyphMask<'_>> {
        let mut one = run.clone();
        one.font_size = size_px;
        one.glyphs = vec![PositionedGlyph {
            id: glyph,
            x: 0.0,
            y: 0.0,
        }];
        let at = Point::new(f64::from(phase[0]), f64::from(phase[1]));
        let path = self.outlines.path(&one, at);
        self.last = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::NonZero);
        Some(self.last.as_glyph([0, 0]))
    }
}

const BACKGROUND: Rgba = Rgba::BLACK;

fn reference(snap: &FrameSnapshot, scale: f32) -> RgbaImage {
    let mut r = VelloCpuReference::new(RasterConfig {
        background: BACKGROUND,
        text: TextMode::Skip,
    });
    r.render(&FrameView::new(snap, scale)).unwrap()
}

fn renderer() -> TileRenderer<Outlines> {
    let mut t = TileRenderer::new(Outlines::default());
    t.set_background(BACKGROUND);
    t
}

/// How far T's pixels are from R's, once R's are rounded to 16 bits as a
/// panel would show them: in 8-bit steps, the largest of the three
/// channels.
struct Diff {
    /// Pixels more than one 16-bit step away.
    beyond_one_step: usize,
    max: u8,
    worst: (u32, u32),
    pixels: usize,
}

fn to_565_and_back(c: [u8; 3]) -> [u8; 3] {
    let q = |c: u8, steps: u32| {
        let v = (u32::from(c) * steps + 127) / 255;
        ((v * 255 + steps / 2) / steps) as u8
    };
    [q(c[0], 31), q(c[1], 63), q(c[2], 31)]
}

fn diff(want: &RgbaImage, got: &RgbaImage) -> Diff {
    assert_eq!((want.width, want.height), (got.width, got.height));
    let mut d = Diff {
        beyond_one_step: 0,
        max: 0,
        worst: (0, 0),
        pixels: (want.width * want.height) as usize,
    };
    for (i, (w, g)) in want.data.chunks(4).zip(got.data.chunks(4)).enumerate() {
        let w = to_565_and_back([w[0], w[1], w[2]]);
        // One step of five bits is 8.2 in eight; of six, 4.0.
        let steps = [9_u8, 5, 9];
        let mut far = false;
        let mut most = 0;
        for k in 0..3 {
            let e = w[k].abs_diff(g[k]);
            far |= e > steps[k];
            most = most.max(e);
        }
        if far {
            d.beyond_one_step += 1;
        }
        if most > d.max {
            d.max = most;
            d.worst = (i as u32 % want.width, i as u32 / want.width);
        }
    }
    d
}

/// T draws the face as R does: all but a few pixels in a thousand within one
/// 16-bit step of R's, and none far off. What differs lies on edges, where
/// the two rasterizers' antialiasing rounds differently, on glyph edges
/// (T's masks are its own fills) and in the shadow's fringe (an analytic
/// blur against vello_cpu's approximation).
#[test]
fn the_face_is_r_within_a_step() {
    let mut face = dial::dial(&text(), dial::icon());
    let snap = face.tree.compose(Dial::viewport(), 1);
    let want = reference(&snap, 1.0);
    let mut t = renderer();
    let got = t.snapshot_rgba(&FrameView::new(&snap, 1.0)).unwrap();
    let d = diff(&want, &got);
    let stats = t.stats();
    eprintln!(
        "T against R: {} of {} pixels beyond one 16-bit step, largest {} at {:?}; {stats:?}",
        d.beyond_one_step, d.pixels, d.max, d.worst
    );
    assert_eq!(stats.not_drawn(), 0, "{stats:?}");
    assert!(
        d.beyond_one_step * 1000 <= d.pixels * 3,
        "{} pixels beyond one step",
        d.beyond_one_step
    );
    assert!(d.max <= 64, "a pixel {} off at {:?}", d.max, d.worst);
}

/// The same at one and a half device pixels to the logical one, where
/// every edge falls between pixels.
#[test]
fn the_face_scaled_is_r_within_a_step() {
    let mut face = dial::dial(&text(), dial::icon());
    let snap = face.tree.compose(Rect::new(0.0, 0.0, 320.0, 320.0), 1);
    let want = reference(&snap, 1.5);
    let got = renderer()
        .snapshot_rgba(&FrameView::new(&snap, 1.5))
        .unwrap();
    let d = diff(&want, &got);
    eprintln!(
        "T against R at 1.5: {} of {} beyond one step, largest {} at {:?}",
        d.beyond_one_step, d.pixels, d.max, d.worst
    );
    assert!(d.beyond_one_step * 1000 <= d.pixels * 3);
    assert!(d.max <= 64, "a pixel {} off at {:?}", d.max, d.worst);
}

/// Drawn into `pixels`, a whole frame `side` wide, only where `damage` says.
fn draw(
    t: &mut TileRenderer<Outlines>,
    snap: &FrameSnapshot,
    damage: &[PixelRect],
    pixels: &mut [u16],
    side: u32,
) {
    let mut target =
        Rgb565Target::new(pixels, side as usize, PixelRect::whole(side, side)).unwrap();
    t.render(&FrameView::new(snap, 1.0), damage, &mut target);
}

/// A frame sent to the panel in bands of 16 lines is the frame drawn whole.
#[test]
fn bands_make_the_whole_frame() {
    let side = dial::SIDE as u32;
    let mut face = dial::dial(&text(), dial::icon());
    let snap = face.tree.compose(Dial::viewport(), 1);
    let mut t = renderer();
    let mut whole = vec![0_u16; (side * side) as usize];
    draw(
        &mut t,
        &snap,
        &[PixelRect::whole(side, side)],
        &mut whole,
        side,
    );
    let mut band = vec![0_u16; (side * 16) as usize];
    for y in (0..side).step_by(16) {
        let area = PixelRect {
            x: 0,
            y,
            width: side,
            height: 16,
        };
        let mut target = Rgb565Target::new(&mut band, side as usize, area).unwrap();
        t.render(
            &FrameView::new(&snap, 1.0),
            &[PixelRect::whole(side, side)],
            &mut target,
        );
        let rows = &whole[(y * side) as usize..((y + 16) * side) as usize];
        let off = band.iter().zip(rows).filter(|(a, b)| a != b).count();
        assert_eq!(off, 0, "{off} pixels of the band at {y} differ");
    }
}

/// Only damaged tiles are drawn: a pixel outside the damage keeps what the
/// caller's buffer held, and the damaged parts drawn over the old frame
/// make the new frame.
#[test]
fn only_the_damage_is_drawn() {
    let side = dial::SIDE as u32;
    let mut face = dial::dial(&text(), dial::icon());
    let before = face.tree.compose(Dial::viewport(), 1);
    face.set_seconds(7);
    let now = face.tree.compose(Dial::viewport(), 2);
    let damage = frame_damage(&before, &now, 1.0, side, side);
    assert!(!damage.is_empty());
    let damaged: u64 = damage.iter().map(PixelRect::area).sum();
    assert!(damaged < u64::from(side * side) / 50, "{damage:?}");

    // A colour no pixel of the face has: what is left of it is untouched.
    const UNTOUCHED: u16 = 0b11111_000000_11111;
    let mut t = renderer();
    let mut pixels = vec![UNTOUCHED; (side * side) as usize];
    draw(&mut t, &now, &damage, &mut pixels, side);
    let stats = t.stats();
    assert_eq!(stats.pixels, damaged, "{stats:?}");
    let inside = |x: u32, y: u32| {
        damage
            .iter()
            .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
    };
    for (i, p) in pixels.iter().enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        assert_eq!(*p == UNTOUCHED, !inside(x, y), "pixel ({x}, {y})");
    }

    let mut old = vec![0_u16; (side * side) as usize];
    draw(
        &mut t,
        &before,
        &[PixelRect::whole(side, side)],
        &mut old,
        side,
    );
    draw(&mut t, &now, &damage, &mut old, side);
    let mut new = vec![0_u16; (side * side) as usize];
    draw(
        &mut t,
        &now,
        &[PixelRect::whole(side, side)],
        &mut new,
        side,
    );
    let off = old.iter().zip(&new).filter(|(a, b)| a != b).count();
    assert_eq!(off, 0, "{off} pixels differ from the new frame drawn whole");
}

/// What T cannot draw it counts, and draws the rest.
#[test]
fn what_t_cannot_draw_is_counted() {
    use ljos_render::kurbo::Size;
    use ljos_render::{DisplayListBuilder, RenderTree, TextAlign};
    let mut tree = RenderTree::new();
    let root = tree.root();
    tree.set_size(root, Size::new(40.0, 40.0));
    let n = tree.add_child(root);
    tree.set_size(n, Size::new(40.0, 40.0));
    let mut b = DisplayListBuilder::new();
    b.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), Rgba::WHITE);
    b.text_stopgap(
        Rect::new(0.0, 20.0, 40.0, 40.0),
        "hi",
        12.0,
        Rgba::WHITE,
        TextAlign::Left,
    );
    b.glyphs(
        run("x", 12.0),
        Vec2::new(4.0, 36.0),
        Rgba::WHITE,
        Default::default(),
    );
    tree.set_content(n, Some(b.finish_arc()));
    let snap = tree.compose(Rect::new(0.0, 0.0, 40.0, 40.0), 1);
    let mut t = TileRenderer::default();
    let mut px = vec![0_u16; 1600];
    let mut target = Rgb565Target::new(&mut px, 40, PixelRect::whole(40, 40)).unwrap();
    let stats = t.render(
        &FrameView::new(&snap, 1.0),
        &[PixelRect::whole(40, 40)],
        &mut target,
    );
    assert_eq!((stats.text, stats.glyphs_missing), (1, 1), "{stats:?}");
    assert_eq!(px[0], 0xffff);
    assert_eq!(px[39 * 40 + 39], 0);
}
