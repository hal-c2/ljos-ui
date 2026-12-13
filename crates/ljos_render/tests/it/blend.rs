//! Blend groups on R: every mode's pixels against W3C's formula
//! (`BlendMode::composite`), and a group mixed as a whole.
//!
//! Sources: W3C, Compositing and Blending Level 1 (§5.1, §5.8, §5.9,
//! §9.1.1); crates/ljos_render/src/blend.rs.

use ljos_render::kurbo::{Rect, Size};
use ljos_render::{
    BlendMode, DisplayListBuilder, DrawOp, FrameView, RasterConfig, RenderTree, Rgba, RgbaImage,
    TextMode, VelloCpuReference,
};

/// What vello_cpu's 8-bit pipeline may differ by from the formula in f32.
const TOLERANCE: i32 = 3;

fn draw(background: Rgba, f: impl FnOnce(&mut DisplayListBuilder)) -> RgbaImage {
    let mut tree = RenderTree::new();
    let root = tree.root();
    tree.set_size(root, Size::new(20.0, 20.0));
    let node = tree.add_child(root);
    tree.set_size(node, Size::new(20.0, 20.0));
    let mut b = DisplayListBuilder::new();
    f(&mut b);
    tree.set_content(node, Some(b.finish_arc()));
    let snap = tree.compose(Rect::new(0.0, 0.0, 20.0, 20.0), 1);
    VelloCpuReference::new(RasterConfig {
        background,
        text: TextMode::Skip,
    })
    .render(&FrameView::new(&snap, 1.0))
    .unwrap()
}

fn close(got: [u8; 4], want: [u8; 4]) -> bool {
    got.iter()
        .zip(want)
        .all(|(&g, w)| (i32::from(g) - i32::from(w)).abs() <= TOLERANCE)
}

/// The pairs each mode is tried on: opaque over opaque, and translucent
/// over opaque, where the formula's alpha terms count.
fn pairs() -> [(Rgba, Rgba); 3] {
    [
        (Rgba::rgb(0x40, 0x80, 0xc0), Rgba::rgb(0xe0, 0x60, 0x20)),
        (
            Rgba::rgb(0x20, 0xd0, 0x50),
            Rgba::from_straight_u8(0x90, 0x30, 0xf0, 0x99),
        ),
        (Rgba::rgb(0xff, 0xff, 0xff), Rgba::rgb(0x10, 0x20, 0x30)),
    ]
}

#[test]
fn every_mode_mixes_as_the_formula_says() {
    let mut wrong = Vec::new();
    for mode in BlendMode::ALL {
        for (backdrop, source) in pairs() {
            let img = draw(backdrop, |b| {
                let mut group = DisplayListBuilder::new();
                group.fill_rect(Rect::new(5.0, 5.0, 15.0, 15.0), source);
                b.blend(mode, group);
            });
            let want = mode.composite(backdrop, source).to_straight_u8();
            let got = img.pixel(10, 10);
            if !close(got, want) {
                wrong.push(format!(
                    "{}: {source:?} over {backdrop:?}: got {got:?}, want {want:?}",
                    mode.css_name()
                ));
            }
            // Outside the group the backdrop is untouched.
            assert!(
                close(img.pixel(1, 1), backdrop.to_straight_u8()),
                "{}",
                mode.css_name()
            );
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_group_is_mixed_as_a_whole() {
    let backdrop = Rgba::rgb(0x40, 0x80, 0xc0);
    let img = draw(backdrop, |b| {
        let mut group = DisplayListBuilder::new();
        group.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), Rgba::rgb(0xe0, 0x60, 0x20));
        group.fill_rect(Rect::new(10.0, 0.0, 20.0, 20.0), Rgba::WHITE);
        b.blend(BlendMode::Multiply, group);
    });
    // Within the group white lies over orange; white multiplied keeps
    // what is beneath.
    assert!(close(img.pixel(15, 10), backdrop.to_straight_u8()));
    let orange = BlendMode::Multiply
        .composite(backdrop, Rgba::rgb(0xe0, 0x60, 0x20))
        .to_straight_u8();
    assert!(close(img.pixel(5, 10), orange));
}

#[test]
fn groups_nest() {
    let backdrop = Rgba::rgb(0x40, 0x80, 0xc0);
    let source = Rgba::rgb(0xe0, 0x60, 0x20);
    let img = draw(backdrop, |b| {
        let mut inner = DisplayListBuilder::new();
        inner.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), source);
        let mut outer = DisplayListBuilder::new();
        outer.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), Rgba::WHITE);
        outer.blend(BlendMode::Difference, inner);
        b.blend(BlendMode::Multiply, outer);
    });
    // The inner group mixes with the outer group's white, never with the
    // backdrop; the outer group, so made, is multiplied with it.
    let layer = BlendMode::Difference.composite(Rgba::WHITE, source);
    let want = BlendMode::Multiply
        .composite(backdrop, layer)
        .to_straight_u8();
    assert!(
        close(img.pixel(10, 10), want),
        "{:?} {want:?}",
        img.pixel(10, 10)
    );
}

#[test]
fn a_normal_group_is_its_ops() {
    let mut group = DisplayListBuilder::new();
    group.fill_rect(Rect::new(0.0, 0.0, 4.0, 4.0), Rgba::WHITE);
    let mut b = DisplayListBuilder::new();
    b.blend(BlendMode::Normal, group);
    b.blend(BlendMode::Multiply, DisplayListBuilder::new());
    let list = b.finish();
    assert_eq!(list.ops().len(), 1);
    assert!(!matches!(list.ops()[0], DrawOp::Blend { .. }));
}

#[test]
fn a_group_is_bounded_by_its_ops() {
    let mut group = DisplayListBuilder::new();
    group.fill_rect(Rect::new(1.0, 2.0, 4.0, 4.0), Rgba::WHITE);
    group.fill_rect(Rect::new(6.0, 0.0, 8.0, 3.0), Rgba::WHITE);
    let mut b = DisplayListBuilder::new();
    b.blend(BlendMode::Screen, group);
    let list = b.finish();
    let DrawOp::Blend { bounds, mode, ops } = &list.ops()[0] else {
        panic!("{:?}", list.ops());
    };
    assert_eq!(*mode, BlendMode::Screen);
    assert_eq!(ops.len(), 2);
    assert_eq!(*bounds, Rect::new(1.0, 0.0, 8.0, 4.0));
}
