//! T, the 16-bit tile renderer, against R on one watch face (`dial`).
//!
//! A Rust test, not a `features/` scenario: the feature runner drives apps
//! through the shell, which draws with B0 or R, and T draws into a buffer a
//! device hands it, which no app run on a desktop has. What a scenario
//! would say is said here: T's picture is R's within a stated tolerance, a
//! frame drawn in bands is the frame drawn whole, and a damaged frame
//! changes only the damaged pixels.

use std::sync::{Arc, OnceLock};

use ljos_render::kurbo::{Affine, Point, Rect, Size, Vec2};
use ljos_render::peniko::{Blob, FontData};
use ljos_render::{
    AlphaMask, CoverageImage, Decorations, DisplayListBuilder, DrawOp, FillRule, FrameSnapshot,
    FrameView, GlyphMask, GlyphMasks, GlyphOutlines, GlyphRun, PixelRect, PositionedGlyph,
    RasterConfig, RenderBackend, RenderTree, Rgb565Target, Rgba, RgbaImage, TextMode, TileRenderer,
    VelloCpuReference, frame_damage,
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
    /// Of those, how many lie on the text, on the card with its shadow, and
    /// elsewhere ([`place`]).
    by_place: [usize; 3],
    max: u8,
    worst: (u32, u32),
    pixels: usize,
}

/// Where on the face a device pixel at `scale` lies: 0 on a line of text,
/// 1 on the card, its shadow or the badge over it, 2 elsewhere (the disc,
/// rings, ticks and hands).
fn place(x: u32, y: u32, scale: f64) -> usize {
    let p = Point::new((f64::from(x) + 0.5) / scale, (f64::from(y) + 0.5) / scale);
    let on_text = text().iter().any(|(run, at)| {
        let size = f64::from(run.font_size);
        let end = run.glyphs.last().map_or(0.0, |g| f64::from(g.x)) + size;
        Rect::new(at.x - 2.0, at.y - size, at.x + end, at.y + 0.3 * size).contains(p)
    });
    // The card's rectangle, grown by its shadow's blur and offset.
    let card = Rect::new(130.0, 292.0, 350.0, 372.0).inflate(24.0, 24.0);
    if on_text {
        0
    } else if card.contains(p) {
        1
    } else {
        2
    }
}

/// With `LJOS_TILE_DUMP` naming a folder, R's picture and T's go there as
/// `<name>-r.png` and `<name>-t.png`, to look at what differs.
fn dump(name: &str, want: &RgbaImage, got: &RgbaImage) {
    let Some(dir) = std::env::var_os("LJOS_TILE_DUMP") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    for (who, image) in [("r", want), ("t", got)] {
        let path = dir.join(format!("{name}-{who}.png"));
        std::fs::write(&path, image.to_png().unwrap()).unwrap();
    }
}

fn to_565_and_back(c: [u8; 3]) -> [u8; 3] {
    let q = |c: u8, steps: u32| {
        let v = (u32::from(c) * steps + 127) / 255;
        ((v * 255 + steps / 2) / steps) as u8
    };
    [q(c[0], 31), q(c[1], 63), q(c[2], 31)]
}

fn diff(want: &RgbaImage, got: &RgbaImage, scale: f64) -> Diff {
    assert_eq!((want.width, want.height), (got.width, got.height));
    let mut d = Diff {
        beyond_one_step: 0,
        by_place: [0; 3],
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
            d.by_place[place(i as u32 % want.width, i as u32 / want.width, scale)] += 1;
        }
        if most > d.max {
            d.max = most;
            d.worst = (i as u32 % want.width, i as u32 / want.width);
        }
    }
    d
}

/// T draws the face as R does: all but six pixels in a thousand within one
/// 16-bit step of R's, and none a quarter of the range off. What differs
/// lies on edges, where the two rasterizers' antialiasing rounds
/// differently, on glyph edges (T's masks are its own fills) and in the
/// shadow's fringe (an analytic blur against vello_cpu's approximation).
/// The bounds are what T measured (5.7 and 4.7 in a thousand, largest 49
/// and 45, both on text), rounded up: a change to T that moves it further
/// from R fails here and says where.
#[test]
fn the_face_is_r_within_a_step() {
    let mut face = dial::dial(&text(), dial::icon());
    let snap = face.tree.compose(Dial::viewport(), 1);
    let want = reference(&snap, 1.0);
    let mut t = renderer();
    let got = t.snapshot_rgba(&FrameView::new(&snap, 1.0)).unwrap();
    dump("face", &want, &got);
    let d = diff(&want, &got, 1.0);
    let stats = t.stats();
    eprintln!(
        "T against R: {} of {} pixels beyond one 16-bit step (text, card, elsewhere: {:?}), largest {} at {:?}; {stats:?}",
        d.beyond_one_step, d.pixels, d.by_place, d.max, d.worst
    );
    assert_eq!(stats.not_drawn(), 0, "{stats:?}");
    assert!(
        d.beyond_one_step * 1000 <= d.pixels * 6,
        "{} pixels beyond one step",
        d.beyond_one_step
    );
    assert!(d.max <= 64, "a pixel {} off at {:?}", d.max, d.worst);
}

/// The same at one and a half device pixels to the logical one, where
/// every edge falls between pixels: all but five in a thousand.
#[test]
fn the_face_scaled_is_r_within_a_step() {
    let mut face = dial::dial(&text(), dial::icon());
    let snap = face.tree.compose(Rect::new(0.0, 0.0, 320.0, 320.0), 1);
    let want = reference(&snap, 1.5);
    let mut t = renderer();
    let got = t.snapshot_rgba(&FrameView::new(&snap, 1.5)).unwrap();
    assert_eq!(t.stats().not_drawn(), 0, "{:?}", t.stats());
    dump("face-1.5", &want, &got);
    let d = diff(&want, &got, 1.5);
    eprintln!(
        "T against R at 1.5: {} of {} beyond one step (text, card, elsewhere: {:?}), largest {} at {:?}",
        d.beyond_one_step, d.pixels, d.by_place, d.max, d.worst
    );
    assert!(
        d.beyond_one_step * 1000 <= d.pixels * 5,
        "{} pixels beyond one step",
        d.beyond_one_step
    );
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

    // A colour no pixel of the face has (full red and blue, no green, in
    // 5-6-5): what is left of it is untouched.
    const UNTOUCHED: u16 = 0xF81F;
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
    use ljos_render::TextAlign;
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

/// Damage rectangles that overlap draw their shared pixels once, and the
/// picture is the frame's wherever any of them reaches.
#[test]
fn overlapping_damage_is_drawn_once() {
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
    let rect = |x, y, width, height| PixelRect {
        x,
        y,
        width,
        height,
    };
    // Two crossing, one inside another, and one given twice.
    let damage = [
        rect(100, 150, 120, 80),
        rect(160, 190, 90, 100),
        rect(170, 200, 20, 20),
        rect(30, 30, 40, 40),
        rect(30, 30, 40, 40),
    ];
    let inside = |x: u32, y: u32| {
        damage
            .iter()
            .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
    };
    let union = (0..side * side)
        .filter(|i| inside(i % side, i / side))
        .count() as u64;
    let sum: u64 = damage.iter().map(PixelRect::area).sum();
    assert!(union < sum);

    const UNTOUCHED: u16 = 0xF81F;
    let mut pixels = vec![UNTOUCHED; (side * side) as usize];
    draw(&mut t, &snap, &damage, &mut pixels, side);
    let stats = t.stats();
    assert_eq!(stats.pixels, union, "{stats:?}");
    for (i, (p, w)) in pixels.iter().zip(&whole).enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        let want = if inside(x, y) { *w } else { UNTOUCHED };
        assert_eq!(*p, want, "pixel ({x}, {y})");
    }
}

/// A frame `size` logical pixels square holding one node, placed by
/// `local`, that draws `content`.
fn scene(size: f64, local: Affine, content: DisplayListBuilder) -> Arc<FrameSnapshot> {
    let mut tree = RenderTree::new();
    let root = tree.root();
    tree.set_size(root, Size::new(size, size));
    let n = tree.add_child(root);
    tree.set_size(n, Size::new(size, size));
    tree.set_local(n, local);
    tree.set_content(n, Some(content.finish_arc()));
    tree.compose(Rect::new(0.0, 0.0, size, size), 1)
}

/// Pixels of `image` that are not the background.
fn lit(image: &RgbaImage) -> usize {
    image
        .data
        .chunks(4)
        .filter(|p| p[..3].iter().any(|c| *c > 8))
        .count()
}

/// A run that is turned, sheared or stretched T does not draw, and counts
/// each of its glyphs: its masks are upright, at one size.
#[test]
fn a_run_not_upright_is_counted_and_not_drawn() {
    let about = Point::new(32.0, 32.0);
    for (name, local) in [
        ("turned", Affine::rotate_about(0.4, about)),
        ("sheared", Affine::skew(0.3, 0.0)),
        ("stretched", Affine::scale_non_uniform(1.5, 1.0)),
    ] {
        let mut b = DisplayListBuilder::new();
        b.glyphs(
            run("Ab", 20.0),
            Vec2::new(8.0, 40.0),
            Rgba::WHITE,
            Decorations::default(),
        );
        let snap = scene(64.0, local, b);
        let want = reference(&snap, 1.0);
        let mut t = renderer();
        let got = t.snapshot_rgba(&FrameView::new(&snap, 1.0)).unwrap();
        let stats = t.stats();
        assert_eq!(stats.glyphs_not_upright, 2, "{name}: {stats:?}");
        assert_eq!(stats.not_drawn(), 2, "{name}: {stats:?}");
        assert!(lit(&want) > 0, "{name}: R draws the run");
        assert_eq!(lit(&got), 0, "{name}: T draws none of it");
    }
}

/// An underline and a strike-through, the run itself empty, at a scale
/// that puts their edges between device pixels.
fn bars(local: Affine) -> Arc<FrameSnapshot> {
    let mut b = DisplayListBuilder::new();
    b.glyphs(
        run("", 16.0),
        Vec2::new(7.3, 30.6),
        Rgba::rgb(230, 153, 51),
        Decorations {
            underline: Some(Rect::new(0.0, 1.7, 41.4, 2.6)),
            strike_through: Some(Rect::new(0.0, -6.2, 41.4, -4.9)),
        },
    );
    scene(64.0, local, b)
}

/// Upright, a bar lands on whole device pixels, as R snaps it: T's bars
/// are R's to a 16-bit step, every pixel.
#[test]
fn an_upright_bar_is_r_within_a_step() {
    let snap = bars(Affine::translate((1.35, 2.15)));
    let want = reference(&snap, 1.5);
    let mut t = renderer();
    let got = t.snapshot_rgba(&FrameView::new(&snap, 1.5)).unwrap();
    dump("bars", &want, &got);
    assert_eq!(t.stats().not_drawn(), 0, "{:?}", t.stats());
    let d = diff(&want, &got, 1.5);
    assert!(lit(&got) > 100, "the bars are drawn");
    assert_eq!(d.beyond_one_step, 0, "largest {} at {:?}", d.max, d.worst);
}

/// Turned, a bar is filled where it falls, unsnapped, as R fills it: what
/// differs is antialiasing on its edges.
#[test]
fn a_turned_bar_is_r_within_a_step() {
    let snap = bars(Affine::rotate_about(0.35, Point::new(32.0, 32.0)));
    let want = reference(&snap, 1.5);
    let mut t = renderer();
    let got = t.snapshot_rgba(&FrameView::new(&snap, 1.5)).unwrap();
    dump("bars-turned", &want, &got);
    assert_eq!(t.stats().not_drawn(), 0, "{:?}", t.stats());
    let d = diff(&want, &got, 1.5);
    let drawn = lit(&got);
    eprintln!(
        "turned bars: {} of {drawn} drawn pixels beyond one step, largest {} at {:?}",
        d.beyond_one_step, d.max, d.worst
    );
    assert!(drawn > 100, "the bars are drawn");
    assert!(
        d.beyond_one_step * 20 <= drawn,
        "{} pixels beyond one step",
        d.beyond_one_step
    );
    assert!(d.max <= 64, "a pixel {} off at {:?}", d.max, d.worst);
}

/// A coverage picture is a white picture tinted, read a byte a pixel: each
/// pixel is its coverage times the colour, premultiplied, so a colour's
/// alpha (the op's opacity in it) darkens the full-coverage pixel too.
#[test]
fn a_coverage_picture_is_its_colour_by_each_byte() {
    let image = CoverageImage::new(3, 2, vec![0, 128, 255, 0, 128, 255]).unwrap();
    let orange = Rgba::rgb(255, 128, 0);
    let mut content = DisplayListBuilder::new();
    for (row, color) in [(0.0, orange), (1.0, Rgba::WHITE.with_opacity(0.5))] {
        content.push(DrawOp::Coverage {
            image: image.clone(),
            src: Rect::new(0.0, row, 3.0, row + 1.0),
            dst: Rect::new(0.0, row, 3.0, row + 1.0),
            smooth: false,
            color,
        });
    }
    let snap = scene(4.0, Affine::IDENTITY, content);
    let mut pixels = vec![0_u16; 16];
    draw(
        &mut renderer(),
        &snap,
        &[PixelRect::whole(4, 4)],
        &mut pixels,
        4,
    );
    let widen = |p: u16| {
        let (r, g, b) = (
            u32::from(p >> 11),
            u32::from((p >> 5) & 63),
            u32::from(p & 31),
        );
        [
            (r * 255 + 15) / 31,
            (g * 255 + 31) / 63,
            (b * 255 + 15) / 31,
        ]
    };
    for (row, color) in [(0, orange), (1, Rgba::WHITE.with_opacity(0.5))] {
        let premul = color.to_premul_u8();
        for (col, coverage) in [0_u32, 128, 255].into_iter().enumerate() {
            let got = widen(pixels[row * 4 + col]);
            let want = premul[..3]
                .iter()
                .map(|c| (u32::from(*c) * coverage + 127) / 255)
                .collect::<Vec<_>>();
            for (channel, (g, w)) in got.iter().zip(&want).enumerate() {
                // One 16-bit step: 8 of red and blue, 4 of green.
                let step = if channel == 1 { 4 } else { 8 };
                assert!(
                    g.abs_diff(*w) <= step,
                    "row {row} column {col}: {got:?}, want {want:?}"
                );
            }
        }
        assert_eq!(
            pixels[row * 4 + 3],
            0,
            "row {row}: nothing past the picture"
        );
    }
}
