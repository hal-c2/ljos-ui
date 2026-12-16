//! A 480 by 480 watch face: the scene T is compared with R on, and the one
//! `bench/tile-probe` measures on a device. Filled and stroked circles and
//! arcs, rounded rectangles with a border and a shadow, a linear and a
//! radial gradient, a clip, a faded node, a picture scaled up, and text.
//!
//! It needs only an allocator, as the probe has no standard library: the
//! caller brings the text, shaped, and the scene brings no font.

extern crate alloc;

use alloc::sync::Arc;
use alloc::vec::Vec;

use ljos_render::kurbo::{
    self, Affine, BezPath, Cap, Circle, Point, Rect, Shape, Size, Stroke, Vec2,
};
use ljos_render::{
    Border, Brush, BrushGradient, ClipSpec, Decorations, DisplayListBuilder, FillRule, GlyphRun,
    GradientGeometry, GradientStop, ImageHandle, LinearGradient, NodeId, Paint, PathStyle,
    RenderTree, Rgba, ShapeStyle, Spread,
};

/// The face's side, in logical pixels.
pub const SIDE: f64 = 480.0;

const CENTER: Point = Point::new(240.0, 240.0);

fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba::from_straight_u8(r, g, b, 255)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba::from_straight_u8(r, g, b, a)
}

fn stop(offset: f32, color: Rgba) -> GradientStop {
    GradientStop { offset, color }
}

/// A point `r` from the centre, `turn` of a full turn clockwise from twelve.
fn on_face(r: f64, turn: f64) -> Point {
    CENTER + r * Vec2::from_angle((turn - 0.25) * core::f64::consts::TAU)
}

fn line(a: Point, b: Point) -> BezPath {
    let mut p = BezPath::new();
    p.move_to(a);
    p.line_to(b);
    p
}

fn round_stroke(width: f64) -> Arc<Stroke> {
    Arc::new(Stroke::new(width).with_caps(Cap::Round))
}

/// The picture on the card: 16 by 16, a soft disc over a gradient, as an
/// app icon is drawn.
pub fn icon() -> ImageHandle {
    let n = 16_u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (f64::from(x) + 0.5 - 8.0, f64::from(y) + 0.5 - 8.0);
            let d = (fx * fx + fy * fy) / 64.0;
            let a = if d < 0.6 {
                255
            } else if d < 1.0 {
                180
            } else {
                0
            };
            let r = (40 + x * 12) as u8;
            let g = (200 - y * 8) as u8;
            data.extend_from_slice(&[r, g, 230, a]);
        }
    }
    ImageHandle::from_straight(n, n, data).expect("16 by 16 pixels")
}

/// The face's nodes that change.
pub struct Dial {
    pub tree: RenderTree,
    /// The dot that marks the seconds on the ring.
    pub seconds: NodeId,
}

/// The face, with `text` (each run and where its origin is) drawn on it.
pub fn dial(text: &[(Arc<GlyphRun>, Vec2)], icon: ImageHandle) -> Dial {
    let mut tree = RenderTree::new();
    let root = tree.root();
    tree.set_size(root, Size::new(SIDE, SIDE));
    let node = |tree: &mut RenderTree, parent: NodeId, r: Rect| {
        let n = tree.add_child(parent);
        tree.set_pos(n, r.x0, r.y0);
        tree.set_size(n, r.size());
        n
    };

    // The face: a disc lit from the top left, a ring and minute ticks.
    let face = node(&mut tree, root, Rect::new(0.0, 0.0, SIDE, SIDE));
    let mut b = DisplayListBuilder::new();
    let disc = Arc::new(Circle::new(CENTER, 232.0).to_path(0.1));
    let lit = BrushGradient::new(
        GradientGeometry::Radial {
            focal: Point::new(170.0, 150.0),
            focal_radius: 0.0,
            center: CENTER,
            radius: 260.0,
        },
        alloc::vec![
            stop(0.0, rgb(52, 64, 96)),
            stop(0.6, rgb(20, 24, 40)),
            stop(1.0, rgb(6, 8, 14)),
        ],
        Spread::Pad,
    );
    b.shape(
        disc.clone(),
        ShapeStyle::Fill(FillRule::NonZero),
        Brush::Gradient(Arc::new(lit)),
    );
    b.shape(
        disc,
        ShapeStyle::Stroke(Arc::new(Stroke::new(3.0))),
        Brush::Solid(rgb(90, 100, 130)),
    );
    // The track the progress ring runs on, then the progress: three
    // quarters of it, with round ends.
    b.path(
        Circle::new(CENTER, 196.0).to_path(0.1),
        PathStyle::Stroke { width: 14.0 },
        Paint::Solid(rgba(255, 255, 255, 40)),
    );
    let progress = kurbo::Arc::new(
        CENTER,
        (196.0, 196.0),
        -core::f64::consts::FRAC_PI_2,
        4.4,
        0.0,
    );
    b.shape(
        Arc::new(progress.into_path(0.1)),
        ShapeStyle::Stroke(round_stroke(14.0)),
        Brush::Solid(rgb(255, 120, 60)),
    );
    for m in 0..60 {
        let turn = f64::from(m) / 60.0;
        let (inner, width) = if m % 5 == 0 {
            (208.0, 4.0)
        } else {
            (218.0, 1.5)
        };
        b.path(
            line(on_face(inner, turn), on_face(226.0, turn)),
            PathStyle::Stroke { width },
            Paint::Solid(rgb(220, 224, 235)),
        );
    }
    tree.set_content(face, Some(b.finish_arc()));

    // A card for a complication: shadow, gradient, border, and a picture
    // and a label inside a rounded clip.
    let card_rect = Rect::new(130.0, 292.0, 350.0, 372.0);
    let card = node(&mut tree, root, card_rect);
    let local = Rect::from_origin_size((0.0, 0.0), card_rect.size());
    let mut b = DisplayListBuilder::new();
    b.shadow(local, [16.0; 4], 14.0, 2.0, rgba(0, 0, 0, 150));
    let sheen = LinearGradient::new(
        Point::new(0.0, 0.0),
        Point::new(0.0, local.height()),
        alloc::vec![stop(0.0, rgb(70, 82, 120)), stop(1.0, rgb(36, 42, 66))],
    );
    b.rounded_rect(
        local,
        [16.0; 4],
        Paint::LinearGradient(Arc::new(sheen)),
        Some(Border {
            width: 2.0,
            paint: Paint::Solid(rgba(255, 255, 255, 70)),
        }),
    );
    tree.set_content(card, Some(b.finish_arc()));
    let inside = node(
        &mut tree,
        card,
        Rect::new(0.0, 0.0, card_rect.width(), card_rect.height()),
    );
    tree.set_clip(inside, Some(ClipSpec::rounded(local.inset(-2.0), 14.0)));
    let picture = node(&mut tree, inside, Rect::new(-6.0, 12.0, 62.0, 80.0));
    let mut b = DisplayListBuilder::new();
    b.image(icon, Rect::new(0.0, 0.0, 68.0, 68.0));
    tree.set_content(picture, Some(b.finish_arc()));

    // A faded badge over the card's corner.
    let badge = node(&mut tree, root, Rect::new(318.0, 276.0, 350.0, 308.0));
    tree.set_opacity(badge, 0.85);
    let mut b = DisplayListBuilder::new();
    b.path(
        Circle::new((16.0, 16.0), 14.0).to_path(0.1),
        PathStyle::Fill,
        Paint::Solid(rgb(240, 70, 90)),
    );
    tree.set_content(badge, Some(b.finish_arc()));

    // The text, over everything else.
    if !text.is_empty() {
        let label = node(&mut tree, root, Rect::new(0.0, 0.0, SIDE, SIDE));
        let mut b = DisplayListBuilder::new();
        for (run, origin) in text {
            b.glyphs(
                run.clone(),
                *origin,
                rgb(245, 246, 250),
                Decorations::default(),
            );
        }
        tree.set_content(label, Some(b.finish_arc()));
    }

    // Hands: the hour hand a filled spindle, the minute hand a round
    // stroke, and a cap over the middle.
    let hands = node(&mut tree, root, Rect::new(0.0, 0.0, SIDE, SIDE));
    let mut b = DisplayListBuilder::new();
    let hour = Affine::rotate_about(core::f64::consts::TAU * (10.15 / 12.0), CENTER);
    let mut spindle = BezPath::new();
    spindle.move_to(CENTER + Vec2::new(0.0, 24.0));
    spindle.line_to(CENTER + Vec2::new(9.0, -40.0));
    spindle.line_to(CENTER + Vec2::new(0.0, -120.0));
    spindle.line_to(CENTER + Vec2::new(-9.0, -40.0));
    spindle.close_path();
    b.path(
        hour * spindle,
        PathStyle::Fill,
        Paint::Solid(rgb(235, 238, 245)),
    );
    b.shape(
        Arc::new(line(on_face(-20.0, 9.0 / 60.0), on_face(170.0, 9.0 / 60.0))),
        ShapeStyle::Stroke(round_stroke(6.0)),
        Brush::Solid(rgb(235, 238, 245)),
    );
    b.path(
        Circle::new(CENTER, 10.0).to_path(0.1),
        PathStyle::Fill,
        Paint::Solid(rgb(255, 120, 60)),
    );
    tree.set_content(hands, Some(b.finish_arc()));

    let seconds = node(&mut tree, root, Rect::new(0.0, 0.0, SIDE, SIDE));
    let mut dial = Dial { tree, seconds };
    dial.set_seconds(0);
    dial
}

impl Dial {
    /// Moves the seconds dot to second `s`: a small damaged region.
    pub fn set_seconds(&mut self, s: u32) {
        let mut b = DisplayListBuilder::new();
        b.path(
            Circle::new(on_face(196.0, f64::from(s) / 60.0), 6.0).to_path(0.1),
            PathStyle::Fill,
            Paint::Solid(rgb(255, 255, 255)),
        );
        self.tree.set_content(self.seconds, Some(b.finish_arc()));
    }

    /// The whole face.
    pub fn viewport() -> Rect {
        Rect::new(0.0, 0.0, SIDE, SIDE)
    }
}
