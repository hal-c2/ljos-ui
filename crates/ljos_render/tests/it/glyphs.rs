//! Glyph runs in both backends.
//!
//! R fills outlines; its pixels are checked directly and against a golden
//! image. B0 fills the same outlines into its atlas and emits textured quads;
//! the test below draws those quads in software and compares the result with
//! R, so the two backends are proven to put the same ink in the same place.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use ljos_render::kurbo::{Affine, Point, Rect, Shape, Size, Vec2};
use ljos_render::peniko::{Blob, FontData};
use ljos_render::{
    ClipSpec, Decorations, DisplayListBuilder, FrameView, GlyphOutlines, GlyphRun, NodeId,
    PositionedGlyph, RasterConfig, RenderTree, Rgba, RgbaImage, TextMode, VelloCpuReference,
    font_tables, glyph_ink_bounds,
};
use skrifa::instance::{LocationRef, Size as FontSize};
use skrifa::{FontRef, MetadataProvider};

/// Liberation Sans Regular (SIL OFL 1.1), the font `ljos_text` bundles.
const FONT: &[u8] = include_bytes!("../../../ljos_text/fonts/LiberationSans-Regular.ttf");

/// Ljos Color Test (features/text/fonts, made by make-color-test.py there): a
/// colour bitmap font, as Noto Color Emoji is. Glyph 1 is a PNG of 20 by 20
/// at 20 pixels per em, red above and blue below, 16 pixels above the
/// baseline, with no outline.
const COLOR_FONT: &[u8] =
    include_bytes!("../../../../features/text/fonts/LjosColorTest-Regular.ttf");
/// A colour layer font (`COLR`), as Windows' and newer Android's emoji fonts
/// are: glyph 1 is a version 0 glyph, 2 a version 1 glyph (see
/// make-colr-test.py beside it).
const COLR_FONT: &[u8] = include_bytes!("../../../../features/text/fonts/LjosColrTest-Regular.ttf");

const WHITE_BG: RasterConfig = RasterConfig {
    background: Rgba::WHITE,
    text: TextMode::Skip,
};

/// One blob for every run, as a shaper hands them out: backends tell fonts
/// apart by the blob's id.
fn font() -> FontData {
    static DATA: OnceLock<FontData> = OnceLock::new();
    DATA.get_or_init(|| FontData::new(Blob::new(Arc::new(FONT)), 0))
        .clone()
}

/// Lay `text` out on one line by advance widths alone: enough for a renderer
/// test, and it keeps this crate free of the shaper.
fn run(text: &str, size: f32, baseline: f32) -> GlyphRun {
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
            y: baseline,
        });
        x += metrics.advance_width(id).unwrap_or(0.0);
    }
    let bounds = Rect::new(
        -f64::from(size),
        f64::from(baseline - size * 1.5),
        f64::from(x + size),
        f64::from(baseline + size),
    );
    GlyphRun::new(font(), size, glyphs, baseline, bounds)
}

fn color_font() -> FontData {
    static DATA: OnceLock<FontData> = OnceLock::new();
    DATA.get_or_init(|| FontData::new(Blob::new(Arc::new(COLOR_FONT)), 0))
        .clone()
}

/// The colour glyph, once, with its origin on `baseline`.
fn color_run(size: f32, baseline: f32) -> GlyphRun {
    let glyphs = vec![PositionedGlyph {
        id: 1,
        x: 0.0,
        y: baseline,
    }];
    let bounds = Rect::new(
        -f64::from(size),
        f64::from(baseline - size * 1.5),
        f64::from(size * 2.0),
        f64::from(baseline + size),
    );
    GlyphRun::new(color_font(), size, glyphs, baseline, bounds)
}

fn colr_font() -> FontData {
    static DATA: OnceLock<FontData> = OnceLock::new();
    DATA.get_or_init(|| FontData::new(Blob::new(Arc::new(COLR_FONT)), 0))
        .clone()
}

/// Glyph `id` of the colour layer font, once, with its origin on `baseline`.
fn colr_run(id: u32, size: f32, baseline: f32) -> GlyphRun {
    let mut run = color_run(size, baseline);
    run.font = colr_font();
    run.glyphs[0].id = id;
    run
}

struct Scene {
    tree: RenderTree,
    vp: Rect,
    frame: u64,
}

impl Scene {
    fn new(w: f64, h: f64) -> Self {
        let mut tree = RenderTree::new();
        let r = tree.root();
        tree.set_size(r, Size::new(w, h));
        Self {
            tree,
            vp: Rect::new(0.0, 0.0, w, h),
            frame: 0,
        }
    }

    fn node(&mut self, parent: Option<NodeId>, x: f64, y: f64, w: f64, h: f64) -> NodeId {
        let p = parent.unwrap_or(self.tree.root());
        let n = self.tree.add_child(p);
        self.tree.set_pos(n, x, y);
        self.tree.set_size(n, Size::new(w, h));
        n
    }

    fn paint(&mut self, id: NodeId, f: impl FnOnce(&mut DisplayListBuilder)) {
        let mut b = DisplayListBuilder::new();
        f(&mut b);
        self.tree.set_content(id, Some(b.finish_arc()));
    }

    /// One node at the origin, as large as the scene, drawing one run.
    fn with_run(w: f64, h: f64, run: GlyphRun, origin: Vec2, deco: Decorations) -> Self {
        let mut s = Self::new(w, h);
        let n = s.node(None, 0.0, 0.0, w, h);
        s.paint(n, |b| {
            b.glyphs(Arc::new(run), origin, Rgba::BLACK, deco);
        });
        s
    }

    fn render(&mut self, scale: f32) -> RgbaImage {
        self.frame += 1;
        let snap = self.tree.compose(self.vp, self.frame);
        VelloCpuReference::new(WHITE_BG)
            .render(&FrameView::new(&snap, scale))
            .unwrap()
    }
}

/// How dark a pixel is, 0 (white) to 255 (black).
fn ink(img: &RgbaImage, x: u32, y: u32) -> u8 {
    255 - img.pixel(x, y)[0]
}

/// Bounding box of everything darker than `threshold`: x0, y0, x1, y1, the
/// last two exclusive. `None` for a blank image.
fn ink_box(img: &RgbaImage, threshold: u8) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for y in 0..img.height {
        for x in 0..img.width {
            if ink(img, x, y) > threshold {
                b = Some(match b {
                    None => (x, y, x + 1, y + 1),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
                });
            }
        }
    }
    b
}

fn total_ink(img: &RgbaImage) -> u64 {
    (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .map(|(x, y)| u64::from(ink(img, x, y)))
        .sum()
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.png"))
}

fn assert_golden(name: &str, img: &RgbaImage) {
    let path = golden_path(name);
    if std::env::var_os("LJOS_BLESS").is_some() {
        std::fs::write(&path, img.to_png().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap_or_else(|e| {
        panic!(
            "missing golden {}: {e} (run with LJOS_BLESS=1)",
            path.display()
        )
    });
    let want = RgbaImage::from_png(&bytes).unwrap();
    assert_eq!(
        (img.width, img.height),
        (want.width, want.height),
        "{name}: size"
    );
    assert!(
        img.data == want.data,
        "{name}: pixels differ from the golden"
    );
}

#[test]
fn r_draws_outlines_on_the_baseline() {
    // A capital H at 40 px: two stems and a bar, flat on the baseline.
    let mut s = Scene::with_run(
        60.0,
        60.0,
        run("H", 40.0, 0.0),
        Vec2::new(10.0, 45.0),
        Decorations::default(),
    );
    let img = s.render(1.0);
    let (x0, y0, x1, y1) = ink_box(&img, 128).expect("ink");
    // The baseline is row 45: ink ends just above it.
    assert_eq!(y1, 45);
    // Cap height of Liberation Sans is 0.729 em: 29 rows at 40 px.
    assert!((15..=17).contains(&y0), "{y0}");
    // The glyph starts a side bearing right of its origin and is 0.72 em wide.
    assert!((12..=14).contains(&x0), "{x0}");
    assert!((36..=39).contains(&x1), "{x1}");
    // A stem is solid, the counter above the bar is empty, the bar is solid.
    assert_eq!(ink(&img, x0 + 2, 20), 255);
    assert_eq!(ink(&img, (x0 + x1) / 2, 20), 0);
    assert_eq!(ink(&img, (x0 + x1) / 2, 30), 255);
    // Nothing leaks below the baseline or outside the glyph.
    assert_eq!(ink_box(&img, 0).unwrap().3, 45);
    assert_eq!(ink(&img, 5, 30), 0);
}

#[test]
fn r_snaps_the_baseline_to_a_device_pixel() {
    // Half a pixel down would blur the foot of the H over two rows.
    for y in [45.0, 45.3, 44.6] {
        let mut s = Scene::with_run(
            60.0,
            60.0,
            run("H", 40.0, 0.0),
            Vec2::new(10.0, y),
            Decorations::default(),
        );
        let img = s.render(1.0);
        assert_eq!(ink_box(&img, 0).unwrap().3, 45, "origin y {y}");
        assert_eq!(ink(&img, 15, 44), 255, "origin y {y}");
    }
}

#[test]
fn r_scales_with_the_device_pixel_ratio() {
    let make = || {
        Scene::with_run(
            60.0,
            60.0,
            run("H", 40.0, 0.0),
            Vec2::new(10.0, 45.0),
            Decorations::default(),
        )
    };
    let one = make().render(1.0);
    let two = make().render(2.0);
    assert_eq!((two.width, two.height), (120, 120));
    let a = ink_box(&one, 128).unwrap();
    let b = ink_box(&two, 128).unwrap();
    assert_eq!(b.3, 90);
    for (small, large) in [(a.0, b.0), (a.1, b.1), (a.2, b.2)] {
        assert!((i64::from(small) * 2 - i64::from(large)).abs() <= 2);
    }
    // Four times the pixels, four times the ink.
    let ratio = total_ink(&two) as f64 / total_ink(&one) as f64;
    assert!((ratio - 4.0).abs() < 0.1, "{ratio}");
}

#[test]
fn r_draws_a_line_of_text() {
    let mut s = Scene::with_run(
        150.0,
        30.0,
        run("Hello, Ljós!", 20.0, 0.0),
        Vec2::new(6.0, 21.0),
        Decorations::default(),
    );
    let img = s.render(1.0);
    assert_golden("glyph_run", &img);
    let (x0, _, x1, y1) = ink_box(&img, 64).unwrap();
    assert!(x0 >= 6 && x1 <= 120, "{x0} {x1}");
    // The comma and the j reach below the baseline, nothing else does.
    assert!(y1 > 21 && y1 <= 27, "{y1}");
}

#[test]
fn r_draws_decorations_as_whole_pixel_bars() {
    let glyphs = run("Hi", 20.0, 0.0);
    let deco = Decorations {
        underline: Some(Rect::new(0.0, 1.4, 20.0, 2.4)),
        strike_through: Some(Rect::new(0.0, -5.2, 20.0, -4.6)),
    };
    let mut s = Scene::with_run(40.0, 40.0, glyphs, Vec2::new(10.0, 25.0), deco);
    let img = s.render(1.0);
    // Underline: top 26.4 rounds to row 26, one pixel thick, sharp.
    assert_eq!(ink(&img, 29, 26), 255);
    assert_eq!(ink(&img, 29, 27), 0);
    assert_eq!(ink(&img, 29, 25), 0);
    // Strike-through: 0.6 thick, still a full row (19.8 rounds to 20).
    assert_eq!(ink(&img, 29, 20), 255);
    assert_eq!(ink(&img, 29, 19), 0);
    assert_eq!(ink(&img, 29, 21), 0);
    // Bars span the run, not the node.
    assert_eq!(ink(&img, 9, 26), 0);
    assert_eq!(ink(&img, 30, 26), 0);
}

#[test]
fn r_draws_synthetic_bold_and_italic() {
    let render = |f: fn(&mut GlyphRun)| {
        let mut r = run("l", 40.0, 0.0);
        f(&mut r);
        Scene::with_run(40.0, 60.0, r, Vec2::new(15.0, 45.0), Decorations::default()).render(1.0)
    };
    let plain = render(|_| {});
    let bold = render(|r| r.embolden = true);
    let slanted = render(|r| r.skew = 0.25);

    assert!(total_ink(&bold) as f64 > total_ink(&plain) as f64 * 1.2);
    let (p, b) = (ink_box(&plain, 128).unwrap(), ink_box(&bold, 128).unwrap());
    assert!(b.2 - b.0 > p.2 - p.0, "bold is wider: {p:?} {b:?}");

    // The top of a slanted stem moves right; its foot stays on the baseline.
    let left_edge = |img: &RgbaImage, y: u32| (0..img.width).find(|x| ink(img, *x, y) > 128);
    let top = left_edge(&slanted, 20).unwrap() as i64 - left_edge(&plain, 20).unwrap() as i64;
    let foot = left_edge(&slanted, 43).unwrap() as i64 - left_edge(&plain, 43).unwrap() as i64;
    assert!((5..=7).contains(&top), "25 rows up at 0.25: {top}");
    assert!(foot <= 1, "{foot}");
    assert_eq!(ink_box(&slanted, 0).unwrap().3, 45);
}

/// macOS's font smoothing (#1142): a run that asks for it grows its
/// outlines, more for light text than for dark, at 1x and 2x.
#[test]
fn r_smooths_a_run_that_asks_as_macos_does() {
    let render = |smoothing: bool, colour: Rgba, scale: f32| {
        let mut r = run("Hamburg", 20.0, 0.0);
        r.smoothing = smoothing;
        let mut s = Scene::new(120.0, 30.0);
        let n = s.node(None, 0.0, 0.0, 120.0, 30.0);
        s.paint(n, |b| {
            b.glyphs(
                Arc::new(r),
                Vec2::new(4.0, 22.0),
                colour,
                Decorations::default(),
            );
        });
        // Ink as a share of the text's contrast with the white beneath.
        let img = s.render(scale);
        let contrast = 255.0 - f64::from(colour.to_straight_u8()[0]);
        total_ink(&img) as f64 / contrast / f64::from(scale * scale)
    };
    let grey = Rgba::from_straight(0.6, 0.6, 0.6, 1.0);
    for scale in [1.0, 2.0] {
        let plain = render(false, Rgba::BLACK, scale);
        let dark = render(true, Rgba::BLACK, scale);
        let light = render(true, grey, scale);
        assert!(dark > plain * 1.03, "{scale}x: {plain} -> {dark}");
        assert!(
            light > dark * 1.02,
            "{scale}x: lighter text grows more: {dark} {light}"
        );
        // Plain grey ink is plain black ink: only the smoothing tells them apart.
        let plain_grey = render(false, grey, scale);
        assert!(
            (plain_grey / plain - 1.0).abs() < 0.02,
            "{plain} {plain_grey}"
        );
    }
}

#[test]
fn r_clips_and_skips_what_is_off_the_canvas() {
    // A run far outside draws nothing and costs nothing.
    let mut s = Scene::with_run(
        40.0,
        40.0,
        run("H", 20.0, 0.0),
        Vec2::new(500.0, 500.0),
        Decorations::default(),
    );
    assert_eq!(ink_box(&s.render(1.0), 0), None);

    // A clip cuts a glyph in half.
    let mut s = Scene::new(60.0, 60.0);
    let clip = s.node(None, 0.0, 0.0, 24.0, 60.0);
    s.tree
        .set_clip(clip, Some(ClipSpec::bounds(Size::new(24.0, 60.0))));
    let text = s.node(Some(clip), 0.0, 0.0, 60.0, 60.0);
    s.paint(text, |b| {
        b.glyphs(
            Arc::new(run("H", 40.0, 0.0)),
            Vec2::new(10.0, 45.0),
            Rgba::BLACK,
            Decorations::default(),
        );
    });
    let img = s.render(1.0);
    let (x0, _, x1, _) = ink_box(&img, 0).unwrap();
    assert!(x0 >= 12 && x1 == 24, "{x0} {x1}");
}

#[test]
fn r_draws_rotated_text() {
    let mut s = Scene::new(60.0, 60.0);
    let n = s.node(None, 0.0, 0.0, 60.0, 60.0);
    s.tree.set_local(
        n,
        Affine::rotate_about(std::f64::consts::FRAC_PI_2, (30.0, 30.0)),
    );
    s.paint(n, |b| {
        b.glyphs(
            Arc::new(run("l", 40.0, 0.0)),
            Vec2::new(26.0, 45.0),
            Rgba::BLACK,
            Decorations::default(),
        );
    });
    let img = s.render(1.0);
    let (x0, y0, x1, y1) = ink_box(&img, 128).unwrap();
    // An upright stem became a lying one.
    assert!(x1 - x0 > 20 && y1 - y0 < 8, "{:?}", (x0, y0, x1, y1));
}

/// A colour glyph is its picture, whatever the text's colour: a white
/// text's emoji is not white.
fn color_scene(size: f32, colour: Rgba, opacity: f32) -> Scene {
    let mut s = Scene::new(60.0, 60.0);
    let n = s.node(None, 0.0, 0.0, 60.0, 60.0);
    s.tree.set_opacity(n, opacity);
    s.paint(n, |b| {
        b.glyphs(
            Arc::new(color_run(size, 0.0)),
            Vec2::new(10.0, 30.0),
            colour,
            Decorations::default(),
        );
    });
    s
}

#[test]
fn r_draws_colour_glyphs_as_their_pictures() {
    for colour in [Rgba::BLACK, Rgba::WHITE, Rgba::TRANSPARENT] {
        let img = color_scene(20.0, colour, 1.0).render(1.0);
        // The picture: 20 by 20 from the origin's x, its top 16 above the
        // baseline at row 30.
        assert_eq!(img.pixel(19, 16), [255, 0, 0, 255], "{colour:?}");
        assert_eq!(img.pixel(19, 31), [0, 0, 255, 255], "{colour:?}");
        assert_eq!(img.pixel(19, 13), [255, 255, 255, 255], "{colour:?}");
        assert_eq!(img.pixel(19, 34), [255, 255, 255, 255], "{colour:?}");
        assert_eq!(img.pixel(9, 20), [255, 255, 255, 255], "{colour:?}");
        assert_eq!(img.pixel(30, 20), [255, 255, 255, 255], "{colour:?}");
    }
    // Scaled with the text, and with the device pixel ratio.
    let img = color_scene(40.0, Rgba::BLACK, 1.0).render(1.0);
    assert_eq!(img.pixel(29, 0), [255, 0, 0, 255]);
    assert_eq!(img.pixel(29, 37), [0, 0, 255, 255]);
    assert_eq!(img.pixel(29, 40), [255, 255, 255, 255]);
    let img = color_scene(20.0, Rgba::BLACK, 1.0).render(2.0);
    assert_eq!(img.pixel(38, 30), [255, 0, 0, 255]);
    assert_eq!(img.pixel(38, 66), [0, 0, 255, 255]);
    assert_eq!(img.pixel(38, 69), [255, 255, 255, 255]);
}

#[test]
fn runs_say_whether_they_hold_colour_glyphs() {
    assert!(ljos_render::run_has_color_glyphs(&color_run(20.0, 0.0)));
    assert!(!ljos_render::run_has_color_glyphs(&run("Hx", 20.0, 0.0)));
}

#[test]
fn colour_glyph_ink_is_its_picture() {
    let boxes = glyph_ink_bounds(&color_run(20.0, 30.0));
    let b = boxes[0].expect("a colour glyph has ink");
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (0.0, 14.0, 20.0, 34.0));
}

/// A colour layer glyph at 20 pixels, its origin at (10, 30), in `colour`.
fn colr_scene(id: u32, colour: Rgba, opacity: f32) -> Scene {
    let mut s = Scene::new(60.0, 60.0);
    let n = s.node(None, 0.0, 0.0, 60.0, 60.0);
    s.tree.set_opacity(n, opacity);
    s.paint(n, |b| {
        b.glyphs(
            Arc::new(colr_run(id, 20.0, 0.0)),
            Vec2::new(10.0, 30.0),
            colour,
            Decorations::default(),
        );
    });
    s
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const PAPER: [u8; 4] = [255, 255, 255, 255];

#[test]
fn r_draws_colour_layers_in_their_palettes_colours() {
    for id in [1, 2] {
        let img = colr_scene(id, Rgba::BLACK, 1.0).render(1.0);
        // Red from 16 to 6 pixels above the baseline at row 30, the em wide;
        // nothing of the glyph's plain box outline around it.
        assert_eq!(img.pixel(15, 18), RED, "glyph {id}");
        assert_eq!(img.pixel(29, 14), RED, "glyph {id}");
        assert_eq!(img.pixel(15, 13), PAPER, "glyph {id}");
        assert_eq!(img.pixel(9, 20), PAPER, "glyph {id}");
        assert_eq!(img.pixel(30, 20), PAPER, "glyph {id}");
        assert_eq!(img.pixel(15, 34), PAPER, "glyph {id}");
    }
    // Version 0: the lower layer is blue.
    let img = colr_scene(1, Rgba::BLACK, 1.0).render(1.0);
    assert_eq!(img.pixel(14, 31), BLUE);
    // Version 1: a gradient, blue at the left edge to green at the right.
    let img = colr_scene(2, Rgba::BLACK, 1.0).render(1.0);
    let [r, g, b, _] = img.pixel(10, 31);
    assert!(r < 8 && g < 16 && b > 239, "{:?}", [r, g, b]);
    let [r, g, b, _] = img.pixel(29, 31);
    assert!(r < 8 && g > 239 && b < 16, "{:?}", [r, g, b]);
}

#[test]
fn r_fills_text_coloured_layers_in_the_texts_colour() {
    let lime = Rgba::rgb(0, 255, 0);
    for id in [1, 2] {
        // The square 8 to 12 pixels across and 1 to 5 above the baseline.
        for (colour, want) in [
            (Rgba::BLACK, [0, 0, 0, 255]),
            (lime, [0, 255, 0, 255]),
            (Rgba::WHITE, PAPER),
        ] {
            let img = colr_scene(id, colour, 1.0).render(1.0);
            assert_eq!(img.pixel(20, 27), want, "glyph {id} in {colour:?}");
            assert_eq!(img.pixel(15, 18), RED, "glyph {id} in {colour:?}");
        }
        // A transparent text shows the layers that are not its colour.
        let img = colr_scene(id, Rgba::TRANSPARENT, 1.0).render(1.0);
        assert_eq!(img.pixel(15, 18), RED, "glyph {id}");
        assert_ne!(img.pixel(20, 27), PAPER, "glyph {id}");
        assert_eq!(img.pixel(20, 27)[0], 0, "glyph {id}");
    }
}

/// One renderer keeps its pictures from frame to frame, so a text whose
/// colour changes must not be drawn from the picture made for the old colour.
#[test]
fn r_redraws_text_coloured_layers_when_the_texts_colour_changes() {
    let lime = Rgba::rgb(0, 255, 0);
    for id in [1, 2] {
        let mut r = VelloCpuReference::new(WHITE_BG);
        for (colour, want) in [
            (Rgba::BLACK, [0, 0, 0, 255]),
            (lime, [0, 255, 0, 255]),
            (Rgba::TRANSPARENT, BLUE),
            (Rgba::BLACK, [0, 0, 0, 255]),
        ] {
            let mut s = colr_scene(id, colour, 1.0);
            s.frame += 1;
            let snap = s.tree.compose(s.vp, s.frame);
            let img = r.render(&FrameView::new(&snap, 1.0)).unwrap();
            let got = img.pixel(20, 27);
            if colour == Rgba::TRANSPARENT {
                // The blue layer, or the gradient, under the square shows.
                assert_eq!(got[0], 0, "glyph {id} in {colour:?}");
                assert_ne!(got, PAPER, "glyph {id} in {colour:?}");
            } else {
                assert_eq!(got, want, "glyph {id} in {colour:?}");
            }
            assert_eq!(img.pixel(15, 18), RED, "glyph {id} in {colour:?}");
        }
    }
}

#[test]
fn r_fades_colour_layers_with_the_items_opacity() {
    let img = colr_scene(1, Rgba::WHITE, 0.5).render(1.0);
    let [r, g, b, _] = img.pixel(15, 18);
    assert_eq!(r, 255);
    assert!((126..=129).contains(&g) && g == b, "{:?}", [r, g, b]);
}

#[test]
fn runs_say_whether_they_hold_colour_layer_glyphs() {
    assert!(ljos_render::run_has_color_glyphs(&colr_run(1, 20.0, 0.0)));
    assert!(ljos_render::run_has_color_glyphs(&colr_run(2, 20.0, 0.0)));
}

#[test]
fn colour_layer_glyph_ink_is_its_layers() {
    for id in [1, 2] {
        let boxes = glyph_ink_bounds(&colr_run(id, 20.0, 30.0));
        let b = boxes[0].expect("a colour layer glyph has ink");
        assert_eq!(
            (b.x0, b.y0, b.x1, b.y1),
            (0.0, 14.0, 20.0, 34.0),
            "glyph {id}"
        );
    }
}

#[cfg(feature = "b0")]
mod b0 {
    use egui::epaint::{ClippedShape, Shape};
    use egui::{Context, Pos2, TextureId};
    use ljos_render::b0::{EguiSink, EpaintBackend};
    use ljos_render::{EncodeStats, MemoryPressure, RenderBackend};

    use super::*;

    /// The textures a GPU holds for a context: what each pass handed over,
    /// coverage only, with what a pass frees gone before the next draws.
    #[derive(Clone, Default)]
    struct Gpu(Arc<std::sync::Mutex<GpuTextures>>);

    #[derive(Default)]
    struct GpuTextures {
        /// Width and coverage of each texture.
        held: std::collections::HashMap<TextureId, (usize, Vec<u8>)>,
        freed: Vec<TextureId>,
    }

    fn gpu(ctx: &Context) -> Gpu {
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Gpu>(egui::Id::NULL).clone())
    }

    fn pass(ctx: &Context, f: impl FnMut(&mut egui::Ui)) {
        let mut delta = ctx.run_ui(Default::default(), f).textures_delta;
        let gpu = gpu(ctx);
        let mut gpu = gpu.0.lock().unwrap();
        // As egui-wgpu does: a texture freed by a frame is drawn by it, and
        // gone by the next.
        for id in std::mem::take(&mut gpu.freed) {
            gpu.held.remove(&id);
        }
        for (id, deltas) in delta.set.drain() {
            for d in deltas {
                let egui::ImageData::Color(image) = &d.image;
                let [w, h] = image.size;
                match d.pos {
                    None => {
                        let alpha = image.pixels.iter().map(|p| p.a()).collect();
                        gpu.held.insert(id, (w, alpha));
                    }
                    Some([x, y]) => {
                        let (width, alpha) = gpu.held.get_mut(&id).expect("updated once made");
                        for row in 0..h {
                            for col in 0..w {
                                alpha[(y + row) * *width + x + col] =
                                    image.pixels[row * w + col].a();
                            }
                        }
                    }
                }
            }
        }
        gpu.freed.extend(delta.free.drain());
    }

    fn encode(
        s: &mut Scene,
        be: &mut EpaintBackend,
        ctx: Option<&Context>,
        scale: f32,
    ) -> (Vec<ClippedShape>, EncodeStats) {
        s.frame += 1;
        let snap = s.tree.compose(s.vp, s.frame);
        let view = FrameView::new(&snap, scale);
        be.sync(&view);
        let mut sink = EguiSink::new(ctx, Pos2::ZERO);
        let stats = be.encode(&view, &mut sink);
        (sink.shapes, stats)
    }

    /// One frame inside an egui pass, the way the view runs it.
    fn frame(
        s: &mut Scene,
        be: &mut EpaintBackend,
        ctx: &Context,
        scale: f32,
    ) -> (Vec<ClippedShape>, EncodeStats) {
        let mut out = None;
        pass(ctx, |_ui| out = Some(encode(s, be, Some(ctx), scale)));
        out.unwrap()
    }

    /// Draw B0's glyph quads the way a GPU would for upright text: every quad
    /// copies a rectangle of its mesh's texture as the GPU holds it, texel
    /// on pixel, inside its clip. A mesh whose texture the GPU does not
    /// hold draws nothing, as egui's painters do.
    fn blit(shapes: &[ClippedShape], ctx: &Context, w: u32, h: u32, scale: f32) -> RgbaImage {
        let gpu = gpu(ctx);
        let gpu = gpu.0.lock().unwrap();
        let mut cover = vec![0u8; (w * h) as usize];
        for clipped in shapes {
            let Shape::Mesh(mesh) = &clipped.shape else {
                panic!("glyphs are meshes")
            };
            assert_ne!(mesh.texture_id, TextureId::default(), "atlas texture");
            let Some((width, alpha)) = gpu.held.get(&mesh.texture_id) else {
                continue;
            };
            let (width, height) = (*width, alpha.len() / *width);
            // Nearest texel, as a GPU samples; outside the texture is empty.
            let texel = |u: f32, v: f32| {
                let (x, y) = ((u * width as f32).floor(), (v * height as f32).floor());
                if x < 0.0 || y < 0.0 || x as usize >= width || y as usize >= height {
                    0
                } else {
                    alpha[y as usize * width + x as usize]
                }
            };
            let clip = clipped.clip_rect;
            for quad in mesh.vertices.as_chunks::<4>().0 {
                let (tl, br) = (quad[0], quad[2]);
                let px = |v: f32| (v * scale).round() as i64;
                let (x0, y0, x1, y1) = (px(tl.pos.x), px(tl.pos.y), px(br.pos.x), px(br.pos.y));
                for y in y0.max(0)..y1.min(i64::from(h)) {
                    for x in x0.max(0)..x1.min(i64::from(w)) {
                        let (cx, cy) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
                        if !clip.contains(Pos2::new(cx, cy)) {
                            continue;
                        }
                        let (fx, fy) = (
                            ((x - x0) as f32 + 0.5) / (x1 - x0) as f32,
                            ((y - y0) as f32 + 0.5) / (y1 - y0) as f32,
                        );
                        let a = texel(
                            tl.uv.x + (br.uv.x - tl.uv.x) * fx,
                            tl.uv.y + (br.uv.y - tl.uv.y) * fy,
                        );
                        let a = (u32::from(a) * u32::from(tl.color.a()) / 255) as u8;
                        let at = &mut cover[(y as u32 * w + x as u32) as usize];
                        *at = (*at).max(a);
                    }
                }
            }
        }
        let data = cover
            .iter()
            .flat_map(|c| [255 - c, 255 - c, 255 - c, 255])
            .collect();
        RgbaImage {
            width: w,
            height: h,
            data,
        }
    }

    /// Largest and mean difference between two images.
    fn difference(a: &RgbaImage, b: &RgbaImage) -> (u8, f64) {
        assert_eq!((a.width, a.height), (b.width, b.height));
        let (mut max, mut sum) = (0u8, 0u64);
        for (p, q) in a
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.data.as_chunks::<4>().0)
        {
            let d = p[0].abs_diff(q[0]);
            max = max.max(d);
            sum += u64::from(d);
        }
        (max, sum as f64 / f64::from(a.width * a.height))
    }

    fn line() -> Scene {
        let deco = Decorations {
            underline: Some(Rect::new(0.0, 1.4, 100.0, 2.4)),
            strike_through: None,
        };
        Scene::with_run(
            150.0,
            30.0,
            run("Hello, Ljós!", 20.0, 0.0),
            Vec2::new(6.3, 21.0),
            deco,
        )
    }

    #[test]
    fn b0_puts_the_same_ink_where_r_does() {
        for scale in [1.0, 2.0] {
            let mut s = line();
            let reference = s.render(scale);
            let ctx = Context::default();
            let mut be = EpaintBackend::new();
            let (shapes, stats) = frame(&mut s, &mut be, &ctx, scale);
            assert_eq!(stats.warnings, 0);
            assert_eq!(shapes.len(), 1, "one mesh for the run and its bar");
            let img = blit(&shapes, &ctx, reference.width, reference.height, scale);
            let (max, mean) = difference(&img, &reference);
            // The atlas fills a glyph at one of four sub-pixel positions, so an
            // edge may sit an eighth of a pixel off: 32 of 255 on a sharp edge.
            assert!(max <= 40, "scale {scale}: max {max}");
            assert!(mean < 2.0, "scale {scale}: mean {mean}");
            // And it is text, not a blank image.
            assert!(total_ink(&img) > 100_000 * (scale * scale) as u64 / 2);
            let ratio = total_ink(&img) as f64 / total_ink(&reference) as f64;
            assert!((ratio - 1.0).abs() < 0.02, "scale {scale}: {ratio}");
        }
    }

    /// B0's atlas grows a smoothed glyph as R does (#1142).
    #[test]
    fn b0_smooths_as_r_does() {
        for scale in [1.0, 2.0] {
            let mut r = run("Hello, Ljós!", 20.0, 0.0);
            r.smoothing = true;
            let mut s =
                Scene::with_run(150.0, 30.0, r, Vec2::new(6.3, 21.0), Decorations::default());
            let reference = s.render(scale);
            let ctx = Context::default();
            let mut be = EpaintBackend::new();
            let (shapes, _) = frame(&mut s, &mut be, &ctx, scale);
            let img = blit(&shapes, &ctx, reference.width, reference.height, scale);
            let (max, mean) = difference(&img, &reference);
            // As unsmoothed text, an edge may sit an eighth of a pixel off;
            // a grown edge is a stroke's, a little steeper.
            assert!(max <= 48, "scale {scale}: max {max}");
            assert!(mean < 2.0, "scale {scale}: mean {mean}");
            let ratio = total_ink(&img) as f64 / total_ink(&reference) as f64;
            assert!((ratio - 1.0).abs() < 0.02, "scale {scale}: {ratio}");
        }
    }

    /// A window of a few words keeps a small atlas: 256² coverage and the
    /// same as RGBA texels, where it once started at 512² (1.25 MiB).
    #[test]
    fn b0_starts_with_a_small_atlas() {
        let mut s = line();
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(be.glyph_atlas().side, 256);
        assert_eq!(be.memory().glyph_atlas_bytes, 256 * 256 + 256 * 256 * 4);
    }

    /// Text drawn at a new size each frame, as a scale animation draws it:
    /// the sizes gone are let go, not kept by an atlas that doubles for
    /// them, here to 1024² by the 34th size.
    #[test]
    fn b0_lets_go_of_sizes_no_longer_drawn_before_it_grows() {
        let mut s = Scene::new(1200.0, 120.0);
        let n = s.node(None, 0.0, 0.0, 1200.0, 120.0);
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        for k in 0..120 {
            let size = 24.0 + k as f32 * 0.25;
            s.paint(n, |b| {
                b.glyphs(
                    Arc::new(run("ABCDEFGHIJKLMNOP", size, 0.0)),
                    Vec2::new(4.0, 90.0),
                    Rgba::BLACK,
                    Decorations::default(),
                );
            });
            let (_, stats) = frame(&mut s, &mut be, &ctx, 1.0);
            assert_eq!(stats.warnings, 0);
            let side = be.glyph_atlas().side;
            assert!(side <= 512, "{size}: {side}");
        }
        let held = be.glyph_atlas().glyphs;
        assert!(held <= 16 * 8, "{held}");
    }

    /// A glyph drawn on in the frame that lets the others go is copied,
    /// not filled again, and drawn as a backend that never held the
    /// others draws it.
    #[test]
    fn b0_copies_the_glyphs_it_keeps_when_it_lets_others_go() {
        let mut s = Scene::new(1200.0, 200.0);
        let still = s.node(None, 0.0, 0.0, 1200.0, 90.0);
        let moving = s.node(None, 0.0, 100.0, 1200.0, 100.0);
        s.paint(still, |b| {
            b.glyphs(
                Arc::new(run("abcdefghij", 20.0, 0.0)),
                Vec2::new(4.0, 40.0),
                Rgba::BLACK,
                Decorations::default(),
            );
        });
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        let mut compactions = 0;
        for k in 0..120 {
            let size = 24.0 + k as f32 * 0.25;
            s.paint(moving, |b| {
                b.glyphs(
                    Arc::new(run("ABCDEFGHIJKLMNOP", size, 0.0)),
                    Vec2::new(4.0, 80.0),
                    Rgba::BLACK,
                    Decorations::default(),
                );
            });
            let (held, filled) = (be.glyph_atlas().glyphs, be.glyph_atlas().rasterised);
            let (shapes, _) = frame(&mut s, &mut be, &ctx, 1.0);
            let new = be.glyph_atlas().rasterised - filled;
            assert_eq!(new, if k == 0 { 26 } else { 16 }, "{size}");
            if be.glyph_atlas().glyphs < held {
                compactions += 1;
                let img = blit(&shapes, &ctx, 1200, 200, 1.0);
                let (whole, _) = frame(&mut s, &mut EpaintBackend::new(), &ctx, 1.0);
                assert_eq!(difference(&img, &blit(&whole, &ctx, 1200, 200, 1.0)).0, 0);
            }
        }
        assert!(compactions >= 2, "{compactions}");
    }

    /// Glyphs that do not fit double the atlas, and are drawn as before.
    #[test]
    fn b0_grows_the_atlas_and_keeps_the_ink() {
        let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let mut s = Scene::with_run(
            1900.0,
            80.0,
            run(text, 48.0, 0.0),
            Vec2::new(6.3, 55.0),
            Decorations::default(),
        );
        let reference = s.render(1.0);
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        let (shapes, stats) = frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(stats.warnings, 0);
        assert_eq!(be.glyph_atlas().side, 512);
        let img = blit(&shapes, &ctx, reference.width, reference.height, 1.0);
        let (max, mean) = difference(&img, &reference);
        assert!(max <= 40, "max {max}");
        assert!(mean < 2.0, "mean {mean}");
        let ratio = total_ink(&img) as f64 / total_ink(&reference) as f64;
        assert!((ratio - 1.0).abs() < 0.02, "{ratio}");
    }

    /// Text that only moved keeps its quads, moved: what a backend that
    /// never saw it draws, without a look in the atlas for each glyph.
    #[test]
    fn b0_moves_the_quads_of_text_that_only_moved() {
        for scale in [1.0, 1.25, 2.0] {
            let mut s = Scene::new(200.0, 400.0);
            let n = s.node(None, 0.0, 10.0, 150.0, 30.0);
            s.paint(n, |b| {
                let run = Arc::new(run("Hello, Ljós!", 20.0, 0.0));
                b.glyphs(
                    run,
                    Vec2::new(6.3, 21.0),
                    Rgba::BLACK,
                    Decorations::default(),
                );
            });
            let ctx = Context::default();
            let mut be = EpaintBackend::new();
            frame(&mut s, &mut be, &ctx, scale);
            let built = be.glyph_meshes_built();
            for y in [10.4, 11.0, 13.75, 40.2, 97.5] {
                s.tree.set_pos(n, 0.0, y);
                let (moved, _) = frame(&mut s, &mut be, &ctx, scale);
                let mut fresh = EpaintBackend::new();
                let (again, _) = frame(&mut s, &mut fresh, &ctx, scale);
                let (w, h) = ((200.0 * scale) as u32, (400.0 * scale) as u32);
                let (a, b) = (
                    blit(&moved, &ctx, w, h, scale),
                    blit(&again, &ctx, w, h, scale),
                );
                assert_eq!(difference(&a, &b).0, 0, "scale {scale}, y {y}");
                assert!(total_ink(&a) > 0);
            }
            assert_eq!(be.glyph_meshes_built(), built, "scale {scale}");
        }
    }

    #[test]
    fn b0_fills_each_glyph_once() {
        let mut s = line();
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        let (first, _) = frame(&mut s, &mut be, &ctx, 1.0);
        let atlas = be.glyph_atlas();
        // "Hello, Ljós!" has two l: eleven different glyphs at most (two glyphs
        // at different sub-pixel offsets count twice), never twelve fills of
        // the same one.
        assert!(atlas.glyphs >= 10 && atlas.glyphs <= 12, "{}", atlas.glyphs);
        let filled = atlas.rasterised;
        assert!(filled >= 10);

        // A second frame fills nothing and reuses the mesh.
        let (second, stats) = frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(be.glyph_atlas().rasterised, filled);
        assert_eq!(stats.caches_reused, 1);
        let (Shape::Mesh(a), Shape::Mesh(b)) = (&first[0].shape, &second[0].shape) else {
            panic!("meshes")
        };
        assert!(Arc::ptr_eq(a, b));

        // The same text again in another node costs no fill either.
        let n = s.node(None, 0.0, 0.0, 150.0, 30.0);
        s.paint(n, |b| {
            b.glyphs(
                Arc::new(run("Hello, Ljós!", 20.0, 0.0)),
                Vec2::new(6.3, 21.0),
                Rgba::BLACK,
                Decorations::default(),
            );
        });
        frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(be.glyph_atlas().rasterised, filled);
    }

    #[test]
    fn b0_hands_over_only_the_glyphs_it_fills() {
        let mut s = line();
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        let (first, _) = frame(&mut s, &mut be, &ctx, 1.0);
        let Shape::Mesh(shown) = &first[0].shape else {
            panic!("glyphs are meshes")
        };
        let side = be.glyph_atlas().side as f32;
        // The texels of the glyphs already shown.
        let boxes: Vec<_> = shown
            .vertices
            .as_chunks::<4>()
            .0
            .iter()
            .map(|q| (q[0].uv.to_vec2() * side, q[2].uv.to_vec2() * side))
            .collect();

        let n = s.node(None, 0.0, 30.0, 150.0, 30.0);
        s.paint(n, |b| {
            b.glyphs(
                Arc::new(run("xyz", 20.0, 0.0)),
                Vec2::new(6.0, 21.0),
                Rgba::BLACK,
                Decorations::default(),
            );
        });
        let mut out = ctx.run_ui(Default::default(), |_| {
            encode(&mut s, &mut be, Some(&ctx), 1.0);
        });
        let delta = std::mem::take(&mut out.textures_delta.set).remove(&shown.texture_id);
        let delta = delta.expect("the new glyphs are handed over");
        for d in &delta {
            let [x, y] = d.pos.expect("a part of the atlas, not all of it");
            let [w, h] = d.image.size();
            assert!(w < side as usize, "{w} texels wide: whole rows");
            let (x0, y0, x1, y1) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
            for (min, max) in &boxes {
                let apart = max.x <= x0 || x1 <= min.x || max.y <= y0 || y1 <= min.y;
                assert!(apart, "{:?} handed over again", (min, max));
            }
        }
    }

    #[test]
    fn b0_does_not_fill_clipped_glyphs() {
        // A long line in a narrow clip: only the glyphs near the clip are filled.
        let text = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let mut s = Scene::new(400.0, 40.0);
        let clip = s.node(None, 0.0, 0.0, 30.0, 40.0);
        s.tree
            .set_clip(clip, Some(ClipSpec::bounds(Size::new(30.0, 40.0))));
        let node = s.node(Some(clip), 0.0, 0.0, 400.0, 40.0);
        s.paint(node, |b| {
            b.glyphs(
                Arc::new(run(text, 10.0, 0.0)),
                Vec2::new(2.0, 20.0),
                Rgba::BLACK,
                Decorations::default(),
            );
        });
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(shapes.len(), 1);
        let filled = be.glyph_atlas().rasterised;
        assert!((4..=12).contains(&filled), "{filled} of 52 glyphs");

        // A run wholly outside its clip: nothing filled, nothing emitted.
        let mut s = Scene::new(400.0, 40.0);
        let clip = s.node(None, 0.0, 0.0, 30.0, 40.0);
        s.tree
            .set_clip(clip, Some(ClipSpec::bounds(Size::new(30.0, 40.0))));
        let node = s.node(Some(clip), 200.0, 0.0, 200.0, 40.0);
        s.paint(node, |b| {
            b.glyphs(
                Arc::new(run(text, 10.0, 0.0)),
                Vec2::new(2.0, 20.0),
                Rgba::BLACK,
                Decorations::default(),
            );
        });
        let mut be = EpaintBackend::new();
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(be.glyph_atlas().rasterised, 0);
        assert!(shapes.is_empty(), "{}", shapes.len());
    }

    #[test]
    fn b0_needs_a_context_for_text() {
        let mut s = line();
        let mut be = EpaintBackend::new();
        let (shapes, stats) = encode(&mut s, &mut be, None, 1.0);
        assert!(shapes.is_empty());
        assert_eq!(stats.warnings, 1);
    }

    #[test]
    fn b0_refills_after_a_scale_change_or_a_trim() {
        let mut s = line();
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        frame(&mut s, &mut be, &ctx, 1.0);
        let at_one = be.glyph_atlas().rasterised;

        // Other pixels per point: other glyph sizes, the old ones are gone.
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 2.0);
        let at_two = be.glyph_atlas().rasterised;
        assert!(at_two > at_one);
        assert!(be.glyph_atlas().glyphs <= 12);
        let reference = s.render(2.0);
        let img = blit(&shapes, &ctx, reference.width, reference.height, 2.0);
        assert!(difference(&img, &reference).0 <= 40);

        be.trim(MemoryPressure::Critical);
        assert_eq!(be.glyph_atlas().glyphs, 0);
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 2.0);
        assert!(be.glyph_atlas().rasterised > at_two);
        let img = blit(&shapes, &ctx, reference.width, reference.height, 2.0);
        assert!(difference(&img, &reference).0 <= 40);
    }

    #[test]
    fn b0_applies_opacity_and_colour() {
        let mut s = Scene::new(60.0, 60.0);
        let n = s.node(None, 0.0, 0.0, 60.0, 60.0);
        s.tree.set_opacity(n, 0.5);
        s.paint(n, |b| {
            b.glyphs(
                Arc::new(run("H", 40.0, 0.0)),
                Vec2::new(10.0, 45.0),
                Rgba::rgb(255, 0, 0),
                Decorations::default(),
            );
        });
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 1.0);
        let Shape::Mesh(mesh) = &shapes[0].shape else {
            panic!("mesh")
        };
        // Premultiplied half-transparent red on every vertex.
        for v in &mesh.vertices {
            assert!((126..=129).contains(&v.color.a()), "{:?}", v.color);
            assert!((126..=129).contains(&v.color.r()), "{:?}", v.color);
            assert_eq!((v.color.g(), v.color.b()), (0, 0));
        }
    }

    /// A colour glyph is a picture: one textured quad over the picture's
    /// box, in white so the text's colour does not tint it, faded by the
    /// node's opacity alone.
    #[test]
    fn b0_draws_colour_glyphs_as_pictures() {
        for scale in [1.0, 2.0] {
            let mut s = color_scene(20.0, Rgba::BLACK, 0.5);
            let ctx = Context::default();
            let mut be = EpaintBackend::new();
            let (shapes, stats) = frame(&mut s, &mut be, &ctx, scale);
            assert_eq!(stats.warnings, 0);
            let quads: Vec<_> = shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    Shape::Mesh(m) => Some(m),
                    _ => None,
                })
                .flat_map(|m| m.vertices.as_chunks::<4>().0.iter())
                .collect();
            assert_eq!(quads.len(), 1, "scale {scale}: one picture, no outline");
            let (tl, br) = (quads[0][0], quads[0][2]);
            assert_eq!(
                (tl.pos.x, tl.pos.y, br.pos.x, br.pos.y),
                (10.0, 14.0, 30.0, 34.0)
            );
            for v in quads[0] {
                assert!((126..=129).contains(&v.color.a()), "{:?}", v.color);
                assert_eq!(v.color.r(), v.color.a(), "{:?}", v.color);
                assert_eq!(v.color.g(), v.color.a(), "{:?}", v.color);
                assert_eq!(v.color.b(), v.color.a(), "{:?}", v.color);
            }
        }
    }

    /// A colour layer glyph is a picture too, its plain box outline not
    /// filled over it, whatever the text's colour.
    #[test]
    fn b0_draws_colour_layer_glyphs_as_pictures() {
        for id in [1, 2] {
            for colour in [Rgba::BLACK, Rgba::TRANSPARENT] {
                let mut s = colr_scene(id, colour, 1.0);
                let ctx = Context::default();
                let mut be = EpaintBackend::new();
                let (shapes, stats) = frame(&mut s, &mut be, &ctx, 1.0);
                assert_eq!(stats.warnings, 0);
                let quads: Vec<_> = shapes
                    .iter()
                    .filter_map(|c| match &c.shape {
                        Shape::Mesh(m) => Some(m),
                        _ => None,
                    })
                    .flat_map(|m| m.vertices.as_chunks::<4>().0.iter())
                    .collect();
                assert_eq!(quads.len(), 1, "glyph {id} in {colour:?}: one picture");
                let (tl, br) = (quads[0][0], quads[0][2]);
                assert_eq!(
                    (tl.pos.x, tl.pos.y, br.pos.x, br.pos.y),
                    (10.0, 14.0, 30.0, 34.0)
                );
            }
        }
    }

    /// A text that stays put keeps its emoji while another text runs
    /// through hundreds of sizes: its list is cached, so it asks for its
    /// picture only once, and the cache letting go of pictures a frame
    /// didn't ask for must not take that one from it.
    #[test]
    fn b0_keeps_a_cached_lists_pictures_while_others_come_and_go() {
        let mut s = Scene::new(200.0, 60.0);
        let still = s.node(None, 0.0, 0.0, 60.0, 60.0);
        let moving = s.node(None, 60.0, 0.0, 140.0, 60.0);
        s.paint(still, |b| {
            b.glyphs(
                Arc::new(colr_run(1, 20.0, 0.0)),
                Vec2::new(10.0, 30.0),
                Rgba::BLACK,
                Decorations::default(),
            );
        });
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        for step in 0..300 {
            let size = 2.0 + step as f32 * 0.25;
            s.paint(moving, |b| {
                b.glyphs(
                    Arc::new(colr_run(2, size, 0.0)),
                    Vec2::new(0.0, 50.0),
                    Rgba::BLACK,
                    Decorations::default(),
                );
            });
            frame(&mut s, &mut be, &ctx, 1.0);
        }
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 1.0);
        let gpu = gpu(&ctx);
        let gpu = gpu.0.lock().unwrap();
        let drawn = shapes.iter().any(|c| {
            let Shape::Mesh(m) = &c.shape else {
                return false;
            };
            let Some((width, alpha)) = gpu.held.get(&m.texture_id) else {
                return false;
            };
            m.vertices.as_chunks::<4>().0.iter().any(|q| {
                let (tl, br) = (q[0], q[2]);
                let at = (tl.pos.x, tl.pos.y, br.pos.x, br.pos.y);
                let height = alpha.len() / width;
                let (u, v) = ((tl.uv.x + br.uv.x) / 2.0, (tl.uv.y + br.uv.y) / 2.0);
                let texel =
                    alpha[(v * height as f32) as usize * width + (u * *width as f32) as usize];
                at == (10.0, 14.0, 30.0, 34.0) && texel > 0
            })
        });
        assert!(drawn, "the still text's picture is still drawn");
    }

    /// Two lines on a GPU that takes textures no wider than 256: each fits
    /// the atlas alone, the two together do not.
    fn crowded() -> (Scene, NodeId, NodeId, Context) {
        let mut s = Scene::new(500.0, 200.0);
        let upper = s.node(None, 0.0, 0.0, 500.0, 90.0);
        let lower = s.node(None, 0.0, 100.0, 500.0, 90.0);
        for (n, text) in [(upper, "ABCDEFGHIJ"), (lower, "abcdefghij")] {
            s.paint(n, |b| {
                b.glyphs(
                    Arc::new(run(text, 64.0, 0.0)),
                    Vec2::new(4.0, 70.0),
                    Rgba::BLACK,
                    Decorations::default(),
                );
            });
        }
        let ctx = Context::default();
        ljos_render::b0::set_max_texture_side(&ctx, 256);
        (s, upper, lower, ctx)
    }

    /// Ink in rows `y0..y1` of the picture.
    fn ink_in(img: &RgbaImage, y0: u32, y1: u32) -> u64 {
        (y0..y1)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .map(|(x, y)| u64::from(ink(img, x, y)))
            .sum()
    }

    /// What a backend that never saw the crowd draws of the scene now.
    fn drawn_fresh(s: &mut Scene, ctx: &Context) -> RgbaImage {
        let mut fresh = EpaintBackend::new();
        let (shapes, stats) = frame(s, &mut fresh, ctx, 1.0);
        assert_eq!(stats.warnings, 0, "one line fits alone");
        blit(&shapes, ctx, 500, 200, 1.0)
    }

    /// A run drawn without the glyphs a full atlas had no room for is not
    /// kept as finished: once there is room, it is drawn whole.
    #[test]
    fn b0_draws_what_a_full_atlas_left_out_once_there_is_room() {
        let (mut s, upper, _, ctx) = crowded();
        let mut be = EpaintBackend::new();
        let (shapes, stats) = frame(&mut s, &mut be, &ctx, 1.0);
        assert!(stats.warnings >= 1, "the atlas is full");
        let crowded_img = blit(&shapes, &ctx, 500, 200, 1.0);
        assert_eq!(be.memory().glyph_runs_incomplete, 1);

        s.tree.set_content(upper, None);
        let (shapes, stats) = frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(stats.warnings, 0);
        let img = blit(&shapes, &ctx, 500, 200, 1.0);
        let whole = drawn_fresh(&mut s, &ctx);
        assert!(
            ink_in(&crowded_img, 100, 200) < ink_in(&whole, 100, 200),
            "the lower line missed glyphs while crowded"
        );
        assert_eq!(difference(&img, &whole).0, 0);
        assert_eq!(be.memory().glyph_runs_incomplete, 0);
    }

    /// A run that missed glyphs and then scrolled by whole pixels is not
    /// moved as it was, with its gaps: it is drawn whole where it went.
    #[test]
    fn b0_does_not_move_a_run_with_missing_glyphs_as_finished() {
        let (mut s, upper, lower, ctx) = crowded();
        let mut be = EpaintBackend::new();
        frame(&mut s, &mut be, &ctx, 1.0);

        s.tree.set_content(upper, None);
        s.tree.set_pos(lower, 0.0, 87.0);
        let (shapes, _) = frame(&mut s, &mut be, &ctx, 1.0);
        let img = blit(&shapes, &ctx, 500, 200, 1.0);
        let whole = drawn_fresh(&mut s, &ctx);
        assert!(total_ink(&whole) > 0);
        assert_eq!(difference(&img, &whole).0, 0);
    }

    /// A run that misses glyphs asks for one more frame, which may find
    /// room for them; while the atlas stays full it asks no more, so an
    /// idle window stays idle.
    #[test]
    fn b0_asks_once_for_another_frame_for_missing_glyphs() {
        let (mut s, _, _, ctx) = crowded();
        let mut be = EpaintBackend::new();
        let (_, stats) = frame(&mut s, &mut be, &ctx, 1.0);
        assert!(stats.again);
        for _ in 0..3 {
            let (_, stats) = frame(&mut s, &mut be, &ctx, 1.0);
            assert!(stats.warnings >= 1, "still full");
            assert!(!stats.again);
        }
    }

    /// Text drawn in a frame whose atlas grew, glyph by glyph and run by
    /// run, is whole in that frame and the next, and asks for no other.
    #[test]
    fn b0_draws_every_run_whole_in_a_frame_that_grows_the_atlas() {
        let (mut s, ..) = crowded();
        let reference = s.render(1.0);
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        for _ in 0..2 {
            let (shapes, stats) = frame(&mut s, &mut be, &ctx, 1.0);
            assert_eq!(stats.warnings, 0);
            assert!(!stats.again);
            assert!(be.glyph_atlas().side > 256, "it grew");
            let img = blit(&shapes, &ctx, 500, 200, 1.0);
            let (max, mean) = difference(&img, &reference);
            assert!(max <= 40, "max {max}");
            assert!(mean < 2.0, "mean {mean}");
            assert_eq!(be.memory().glyph_runs_incomplete, 0);
        }
    }

    /// Runs first drawn in a frame whose atlas outgrows a texture the GPU
    /// already holds are drawn from the texture that replaces it: a run met
    /// after the growth is not kept as finished on the texture being freed,
    /// though the atlas never filled.
    #[test]
    fn b0_draws_runs_met_after_the_atlas_grew_from_the_new_texture() {
        let mut s = Scene::new(500.0, 300.0);
        let rows = ["ABCDEFGHIJ", "abcdefghij", "KLMNOPQRST"]
            .map(|text| (s.node(None, 0.0, 0.0, 500.0, 90.0), text));
        for (i, (n, _)) in rows.iter().enumerate() {
            s.tree.set_pos(*n, 0.0, 100.0 * i as f64);
        }
        let draw = |s: &mut Scene, (n, text): (NodeId, &str)| {
            s.paint(n, |b| {
                b.glyphs(
                    Arc::new(run(text, 64.0, 0.0)),
                    Vec2::new(4.0, 70.0),
                    Rgba::BLACK,
                    Decorations::default(),
                );
            });
        };
        draw(&mut s, rows[0]);
        let ctx = Context::default();
        let mut be = EpaintBackend::new();
        frame(&mut s, &mut be, &ctx, 1.0);
        assert_eq!(be.glyph_atlas().side, 256, "one line fits the first page");

        draw(&mut s, rows[1]);
        draw(&mut s, rows[2]);
        let reference = s.render(1.0);
        for _ in 0..2 {
            let (shapes, stats) = frame(&mut s, &mut be, &ctx, 1.0);
            assert_eq!(stats.warnings, 0, "the atlas never fills");
            assert!(be.glyph_atlas().side > 256, "it grew");
            let img = blit(&shapes, &ctx, 500, 300, 1.0);
            let (max, mean) = difference(&img, &reference);
            assert!(max <= 40, "max {max}");
            assert!(mean < 2.0, "mean {mean}");
        }
    }
}

#[test]
fn font_tables_are_read_in_font_units() {
    let t = font_tables(&font()).expect("the bundled font has the tables");
    assert_eq!(t.units_per_em, 2048);
    assert_eq!((t.ascender, t.descender, t.line_gap), (1854, -434, 67));
    assert_eq!(t.advance_width_max, 2740);
    assert!(t.min_left_side_bearing < 0 && t.min_right_side_bearing < 0);
    let os2 = t.os2.expect("the bundled font has an OS/2 table");
    assert_eq!((os2.win_ascent, os2.win_descent), (1854, 434));
    assert_eq!(
        (os2.typo_ascender, os2.typo_descender, os2.typo_line_gap),
        (1491, -431, 307)
    );
    assert!(!os2.use_typo_metrics);
    assert_eq!(os2.x_avg_char_width, 1187);

    let not_a_font = FontData::new(Blob::new(Arc::new([0u8; 16])), 0);
    assert_eq!(font_tables(&not_a_font), None);
}

#[test]
fn ink_bounds_follow_the_glyphs() {
    let r = run("x g", 20.0, 30.0);
    let boxes = glyph_ink_bounds(&r);
    assert_eq!(boxes.len(), 3);
    let (x, g) = (boxes[0].unwrap(), boxes[2].unwrap());
    // A space has no ink.
    assert_eq!(boxes[1], None);
    // x stands on the baseline and is as tall as the font's x-height.
    assert!((x.y1 - 30.0).abs() < 0.01, "{x:?}");
    assert!((x.height() - 1082.0 * 20.0 / 2048.0).abs() < 0.01, "{x:?}");
    assert!(x.x0 >= 0.0 && x.x1 <= f64::from(r.glyphs[1].x));
    // g hangs below it, and sits where its glyph is.
    assert!(g.y1 > 33.0, "{g:?}");
    assert!(g.x0 >= f64::from(r.glyphs[2].x), "{g:?}");

    // A synthetic slant leans ink above the baseline to the right.
    let mut slanted = run("l", 20.0, 30.0);
    slanted.skew = 0.25;
    let upright = glyph_ink_bounds(&run("l", 20.0, 30.0))[0].unwrap();
    let leaning = glyph_ink_bounds(&slanted)[0].unwrap();
    assert!(leaning.x1 > upright.x1 + 2.0, "{leaning:?} {upright:?}");
    assert_eq!((leaning.y0, leaning.y1), (upright.y0, upright.y1));
}

#[test]
fn glyph_outlines_lie_where_the_run_is_drawn() {
    let r = run("Hix", 20.0, 30.0);
    let origin = Point::new(7.0, -3.0);
    let mut outlines = GlyphOutlines::new();
    let path = outlines.path(&r, origin);
    let ink = glyph_ink_bounds(&r)
        .into_iter()
        .flatten()
        .reduce(|a, b| a.union(b))
        .expect("the run has ink")
        + origin.to_vec2();
    let drawn = path.bounding_box();
    for (a, b) in [
        (drawn.x0, ink.x0),
        (drawn.y0, ink.y0),
        (drawn.x1, ink.x1),
        (drawn.y1, ink.y1),
    ] {
        assert!((a - b).abs() < 1e-6, "{drawn:?} {ink:?}");
    }
    // Asked again, from the cache, it is the same path.
    assert_eq!(outlines.path(&r, origin), path);

    // A slant leans the outlines as it leans the ink.
    let mut slanted = run("l", 20.0, 30.0);
    slanted.skew = 0.25;
    let upright = outlines
        .path(&run("l", 20.0, 30.0), Point::ZERO)
        .bounding_box();
    let leaning = outlines.path(&slanted, Point::ZERO).bounding_box();
    assert!(leaning.x1 > upright.x1 + 2.0, "{leaning:?} {upright:?}");

    // A space has no outline, and a colour glyph none to give.
    assert!(
        outlines
            .path(&run(" ", 20.0, 30.0), origin)
            .elements()
            .is_empty()
    );
    assert!(
        outlines
            .path(&color_run(20.0, 30.0), origin)
            .elements()
            .is_empty()
    );
}

#[test]
fn glyph_advances_are_the_fonts_own() {
    let r = run("Hx ", 20.0, 30.0);
    let ids: Vec<u32> = r.glyphs.iter().map(|g| g.id).collect();
    let (units_per_em, advances) =
        ljos_render::glyph_advances(&font(), &[], &ids).expect("the bundled font");
    assert_eq!(units_per_em, 2048);
    // Liberation Sans: H, x and the space.
    assert_eq!(advances, [1479.0, 1024.0, 569.0]);
    // A glyph the font does not have takes no room.
    let (_, missing) = ljos_render::glyph_advances(&font(), &[], &[0x00FF_FFFF]).unwrap();
    assert_eq!(missing, [0.0]);

    let not_a_font = FontData::new(Blob::new(Arc::new([0u8; 16])), 0);
    assert_eq!(ljos_render::glyph_advances(&not_a_font, &[], &ids), None);
}
