//! The glass's two pictures and its rim spike, drawn by the R backend
//! (`glass_cpu`): clarity mixes the backdrop as it is with the frosted one,
//! the contrast fill thickens the glass only where the two disagree, and
//! the spike lights the outline's device pixel, and a little of the next,
//! with the picture beyond the edge band (docs/research/liquid-glass.md §10.1, §10.4). The numbers are
//! worked by hand in each test.

use std::sync::Arc;

use ljos_render::kurbo::{Rect, Size, Vec2};
use ljos_render::{
    BackdropOp, BackdropShadow, BackdropShape, DisplayListBuilder, FrameView, Material, NodeId,
    PixelRect, RasterConfig, RenderTree, Rgba, RgbaImage, TextMode, Tier, VelloCpuReference,
};

const BLACK: Rgba = Rgba::from_premul(0.0, 0.0, 0.0, 1.0);
const WHITE: Rgba = Rgba::WHITE;

struct Scene {
    tree: RenderTree,
    vp: Rect,
}

impl Scene {
    fn new(w: f64, h: f64) -> Self {
        let mut tree = RenderTree::new();
        let r = tree.root();
        tree.set_size(r, Size::new(w, h));
        Self {
            tree,
            vp: Rect::new(0.0, 0.0, w, h),
        }
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Rgba) {
        let root = self.tree.root();
        let n = self.tree.add_child(root);
        self.tree.set_pos(n, x, y);
        self.tree.set_size(n, Size::new(w, h));
        let mut b = DisplayListBuilder::new();
        b.fill_rect(Rect::new(0.0, 0.0, w, h), color);
        self.tree.set_content(n, Some(b.finish_arc()));
    }

    fn glass(&mut self, rect: Rect, material: Material) -> NodeId {
        let root = self.tree.root();
        let n = self.tree.add_child(root);
        self.tree.set_size(n, self.vp.size());
        let op = Arc::new(BackdropOp::single(
            BackdropShape::rounded(rect, 0.0),
            material,
        ));
        let mut b = DisplayListBuilder::new();
        b.backdrop(rect, op);
        self.tree.set_content(n, Some(b.finish_arc()));
        n
    }

    fn group(&mut self, op: BackdropOp) {
        let root = self.tree.root();
        let n = self.tree.add_child(root);
        self.tree.set_size(n, self.vp.size());
        let rect = op.shape_bounds();
        let mut b = DisplayListBuilder::new();
        b.backdrop(rect, Arc::new(op));
        self.tree.set_content(n, Some(b.finish_arc()));
    }

    fn render(&mut self, scale: f32) -> RgbaImage {
        let snap = self.tree.compose(self.vp, 1);
        reference().render(&FrameView::new(&snap, scale)).unwrap()
    }

    /// Only `area` of the picture at 1x, premultiplied, a row of
    /// `area.width` pixels after another.
    fn render_area(&mut self, area: PixelRect) -> Vec<u8> {
        let snap = self.tree.compose(self.vp, 1);
        reference()
            .render_area(&FrameView::new(&snap, 1.0), area)
            .unwrap()
            .to_vec()
    }
}

fn reference() -> VelloCpuReference {
    VelloCpuReference::new(RasterConfig {
        background: BLACK,
        text: TextMode::Skip,
    })
}

fn grey(img: &RgbaImage, x: u32, y: u32) -> i32 {
    i32::from(img.pixel(x, y)[0])
}

fn full(material: Material) -> Material {
    Material {
        tier: Tier::Full,
        ..material
    }
}

fn split(clarity: f32) -> RgbaImage {
    let mut s = Scene::new(200.0, 200.0);
    s.rect(100.0, 0.0, 100.0, 200.0, WHITE);
    s.glass(
        Rect::new(50.0, 50.0, 150.0, 150.0),
        full(Material {
            blur: 8.0,
            clarity,
            ..Material::default()
        }),
    );
    s.render(1.0)
}

/// Clarity 1 shows the edge between black and white as it is through a
/// blur of 8; clarity 0 is the blur alone, which at 2 px from the edge
/// reads about 0.4 and 0.6 of white.
#[test]
fn clarity_shows_the_backdrop_as_it_is() {
    let sharp = split(1.0);
    assert!(grey(&sharp, 98, 100) <= 1, "{}", grey(&sharp, 98, 100));
    assert!(grey(&sharp, 102, 100) >= 254, "{}", grey(&sharp, 102, 100));
    let frosted = split(0.0);
    let (l, r) = (grey(&frosted, 98, 100), grey(&frosted, 102, 100));
    assert!(
        (88..=128).contains(&l) && (127..=167).contains(&r),
        "{l} {r}"
    );
    // Half and half is halfway between the two.
    let half = split(0.5);
    let h = grey(&half, 98, 100);
    assert!((h - l / 2).abs() <= 2, "{h} against {l}");
}

/// At 1x the pixel on each side of an edge moves an eighth of the way to
/// the other side: Apple's 2x picture moves the device pixel beside it a
/// quarter, and a 1x pixel covers that one and one that stays
/// (`backdrop::sharp_spread`, docs/research/liquid-glass.md §10.15).
#[test]
fn the_sharp_picture_moves_the_pixel_beside_an_edge_an_eighth_at_1x() {
    let sharp = split(1.0);
    let (black, white) = (grey(&sharp, 99, 100), grey(&sharp, 100, 100));
    assert!((black - 32).abs() <= 3, "{black}");
    assert!((white - 223).abs() <= 3, "{white}");
}

/// The contrast fill is laid over where the sharp picture and the frosted
/// one disagree: over 4 px stripes blurred by 6 each stripe is a full half
/// from the blur's grey, so half of white goes over a black stripe; over a
/// flat grey the two agree and the glass is the grey.
#[test]
fn the_contrast_fill_thickens_only_a_busy_backdrop() {
    let mut s = Scene::new(200.0, 200.0);
    s.rect(
        100.0,
        0.0,
        100.0,
        200.0,
        Rgba::from_premul(0.25, 0.25, 0.25, 1.0),
    );
    for i in 0..13 {
        s.rect(f64::from(i) * 8.0, 0.0, 4.0, 200.0, WHITE);
    }
    s.glass(
        Rect::new(10.0, 50.0, 190.0, 150.0),
        full(Material {
            blur: 6.0,
            clarity: 1.0,
            contrast_fill: Rgba::from_premul(0.5, 0.5, 0.5, 0.5),
            ..Material::default()
        }),
    );
    let img = s.render(1.0);
    // A black stripe (44..48) under half of white.
    assert!(
        (grey(&img, 46, 100) - 128).abs() <= 4,
        "{}",
        grey(&img, 46, 100)
    );
    // A white one stays white.
    assert!(grey(&img, 42, 100) >= 253, "{}", grey(&img, 42, 100));
    // The flat grey, far from the stripes.
    assert!(
        (grey(&img, 160, 100) - 64).abs() <= 1,
        "{}",
        grey(&img, 160, 100)
    );
}

fn spike(scale: f32) -> RgbaImage {
    spike_wide(scale, Material::default().rim_spike_width)
}

fn spike_wide(scale: f32, width: f32) -> RgbaImage {
    let mut s = Scene::new(200.0, 200.0);
    s.rect(0.0, 0.0, 40.0, 200.0, WHITE);
    s.glass(
        Rect::new(50.0, 50.0, 150.0, 150.0),
        full(Material {
            edge: 20.0,
            rim_spike: 0.5,
            rim_spike_width: width,
            ..Material::default()
        }),
    );
    s.render(scale)
}

/// The spike reads the picture an edge band beyond the outline: white on
/// the left, black elsewhere. At 1x its 0.64 point covers 0.64 of the edge
/// pixel (0.5 × 0.64 of white, 82 levels) and nothing inside it.
#[test]
fn the_rim_spike_follows_the_light_beyond_the_edge() {
    let img = spike(1.0);
    assert!(
        (grey(&img, 50, 100) - 82).abs() <= 2,
        "{}",
        grey(&img, 50, 100)
    );
    assert_eq!(grey(&img, 51, 100), 0);
    assert_eq!(grey(&img, 149, 100), 0, "black beyond the right edge");
    assert_eq!(grey(&img, 100, 50), 0, "black beyond the top edge");
}

/// At 2x the 0.64 point is 1.28 device pixels: the outline's wholly lit
/// (0.5 of white), and 0.28 of the next (36 levels), as Apple's left edge
/// on macOS 27 carries its spike a little into the second device pixel
/// (docs/research/liquid-glass.md §10.4).
#[test]
fn the_rim_spike_reaches_a_little_into_the_second_device_pixel_at_2x() {
    let img = spike(2.0);
    assert!(
        (grey(&img, 100, 200) - 128).abs() <= 2,
        "{}",
        grey(&img, 100, 200)
    );
    assert!(
        (grey(&img, 101, 200) - 36).abs() <= 2,
        "{}",
        grey(&img, 101, 200)
    );
    assert_eq!(grey(&img, 102, 200), 0);
}

/// Apple's light glass carries its spike 0.69 of a point, 1.38 device
/// pixels at 2x: the outline's wholly lit (0.5 of white) and 0.38 of the
/// next (48 levels), where the dark glass's 0.64 lights 0.28 of it
/// (docs/research/liquid-glass.md §10.4).
#[test]
fn a_wider_spike_lights_more_of_the_second_device_pixel() {
    let img = spike_wide(2.0, 0.69);
    assert!(
        (grey(&img, 100, 200) - 128).abs() <= 2,
        "{}",
        grey(&img, 100, 200)
    );
    assert!(
        (grey(&img, 101, 200) - 48).abs() <= 2,
        "{}",
        grey(&img, 101, 200)
    );
    assert_eq!(grey(&img, 102, 200), 0);
}

/// The sharp picture is softened a little, as Apple's is: on macOS 27 at
/// 2x one device pixel on each side of a stripe's edge moves a quarter of
/// the way to the other side, [¼, ½, ¼] (docs/research/liquid-glass.md
/// §10.15). At 2x that is 0.354 points, a quarter of white (64) on the
/// black pixel next to the edge and three quarters (191) on the white
/// one; a pixel further out keeps its own colour.
#[test]
fn the_sharp_picture_is_softened_by_a_third_of_a_point() {
    let img = {
        let mut s = Scene::new(200.0, 200.0);
        s.rect(100.0, 0.0, 100.0, 200.0, WHITE);
        s.glass(
            Rect::new(50.0, 50.0, 150.0, 150.0),
            full(Material {
                blur: 8.0,
                clarity: 1.0,
                ..Material::default()
            }),
        );
        s.render(2.0)
    };
    let at = |x| grey(&img, x, 200);
    assert!(at(198) <= 1, "{}", at(198));
    assert!((at(199) - 64).abs() <= 2, "{}", at(199));
    assert!((at(200) - 191).abs() <= 2, "{}", at(200));
    assert!(at(201) >= 254, "{}", at(201));
}

/// The reference kit's container scene: two 100 × 44 capsules 10 apart,
/// merged with a smoothness of 20, white glass over black. Where they
/// meet, the union's field slopes by as little as 0.05, so its value is a
/// twentieth of the distance to the outline; antialiased by the value, the
/// neck was a ramp three pixels wide, 255, 206, 155, 130 at x 196 to 199,
/// the dark notch round 5 saw through light glass. Antialiased by the
/// value over its slope the neck is solid up to the pixel the two
/// outlines meet in (docs/research/liquid-glass.md §10.9).
#[test]
fn a_merged_neck_is_solid_glass_up_to_where_the_outlines_meet() {
    let mut s = Scene::new(400.0, 200.0);
    let mut op = BackdropOp::single(
        BackdropShape::rounded(Rect::new(95.0, 60.0, 195.0, 104.0), 22.0),
        full(Material {
            fill: WHITE,
            ..Material::default()
        }),
    );
    op.shapes.push(BackdropShape::rounded(
        Rect::new(205.0, 60.0, 305.0, 104.0),
        22.0,
    ));
    op.smooth = 20.0;
    s.group(op);
    let img = s.render(1.0);
    let at = |x, y| grey(&img, x, y);
    // The centre row: solid up to the meeting pixel, which the two
    // outlines cross 0.65 of.
    for x in [196, 197, 198, 201, 202, 203] {
        assert!(at(x, 82) >= 250, "{x}: {}", at(x, 82));
    }
    for x in [199, 200] {
        assert!((at(x, 82) - 165).abs() <= 12, "{x}: {}", at(x, 82));
    }
    // Six above the centre the gap is open four pixels wide, where the
    // value alone left a grey 61 and 13 in it.
    assert!((at(196, 76) - 143).abs() <= 12, "{}", at(196, 76));
    for x in 197..=202 {
        assert!(at(x, 76) <= 1, "{x}: {}", at(x, 76));
    }
    // Away from the neck the field slopes by 1 and the outline is where
    // it was: the capsule's left end is 95.
    assert!(at(94, 82) <= 1, "{}", at(94, 82));
    assert!(at(95, 82) >= 254, "{}", at(95, 82));
}

fn shadowed(sides: f32) -> RgbaImage {
    let mut s = Scene::new(200.0, 200.0);
    s.rect(0.0, 0.0, 200.0, 200.0, WHITE);
    let mut op = BackdropOp::single(
        BackdropShape::rounded(Rect::new(60.0, 60.0, 140.0, 140.0), 0.0),
        full(Material::default()),
    );
    op.shadow = Some(BackdropShadow {
        offset: Vec2::new(0.0, 6.0),
        blur: 16.0,
        color: Rgba::from_premul(0.0, 0.0, 0.0, 0.6),
        sides,
    });
    s.group(op);
    s.render(1.0)
}

/// A shadow cast down keeps its strength below the shape, `sides` of it
/// beside and `sides` squared above: Apple's glass darkens the band beside
/// it about a third as much as an even shadow would (Mac round 5,
/// docs/research/liquid-glass.md §10.8). The pixels beside and below are
/// both 7.5 past the offset outline, where an even shadow of blur 16 and
/// alpha 0.6 leaves 228 of white; above is 9.5 past it, 239.
#[test]
fn a_shadow_cast_down_is_lighter_beside_the_glass_and_lighter_still_above() {
    let even = shadowed(1.0);
    let down = shadowed(0.25);
    let (beside, below, above) = ((52, 100), (100, 153), (100, 56));
    let at = |img: &RgbaImage, (x, y): (u32, u32)| grey(img, x, y);
    for p in [beside, below] {
        assert!((at(&even, p) - 228).abs() <= 2, "{p:?}: {}", at(&even, p));
    }
    assert!((at(&even, above) - 239).abs() <= 2, "{}", at(&even, above));
    // A quarter of 27 levels beside, a sixteenth of 16 above, and below
    // as it was.
    assert!(
        (at(&down, beside) - 248).abs() <= 2,
        "{}",
        at(&down, beside)
    );
    assert!(at(&down, above) >= 253, "{}", at(&down, above));
    assert_eq!(at(&down, below), at(&even, below));
}

/// A row of glass, each pane near enough the next to read it: the whole
/// picture keeps each pane's picture for the ones after it, and an area
/// in the middle, whose panes are cut to it and so made again beneath
/// each later one, draws the same pixels.
#[test]
fn glass_beside_glass_reads_the_pane_before_it_as_drawn_on_its_own() {
    let mut s = Scene::new(240.0, 60.0);
    for (i, x) in [0.0, 40.0, 80.0, 120.0, 160.0, 200.0]
        .into_iter()
        .enumerate()
    {
        let c = if i % 2 == 0 { 0.9 } else { 0.2 };
        s.rect(
            x,
            0.0,
            40.0,
            60.0,
            Rgba::from_premul(c, c * 0.5, 1.0 - c, 1.0),
        );
    }
    for i in 0..8 {
        let x = 8.0 + 28.0 * f64::from(i);
        s.glass(
            Rect::new(x, 16.0, x + 20.0, 44.0),
            full(Material {
                blur: 4.0,
                ..Material::default()
            }),
        );
    }
    let whole = s.render(1.0);
    let area = PixelRect {
        x: 90,
        y: 10,
        width: 60,
        height: 40,
    };
    let part = s.render_area(area);
    let mut differ = 0;
    for y in 0..area.height {
        for x in 0..area.width {
            let at = ((y * area.width + x) * 4) as usize;
            if part[at..at + 4] != whole.pixel(area.x + x, area.y + y)[..] {
                differ += 1;
            }
        }
    }
    assert_eq!(
        differ, 0,
        "{differ} pixels of the area differ from the whole picture"
    );
}
