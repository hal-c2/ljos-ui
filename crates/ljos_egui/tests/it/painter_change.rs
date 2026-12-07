//! A host that changes what draws a view's window, as the shell does when
//! it moves a window from the processor to GL, has a painter that never
//! received the textures the renderer sent before. After
//! `LjosView::forget_uploads` every texture the next pass samples is sent
//! whole with it, as on a fresh start.

use std::collections::HashSet;
use std::rc::Rc;

use egui::{Pos2, Rect, TextureId, Vec2};
use ljos_egui::LjosView;
use ljos_engine::{Engine, ObjectId, Value};
use ljos_quick::{Image, ImageStore, Item, Text};

use crate::common::{make, set};

/// A `w` by `h` red PNG.
fn red(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        let data: Vec<u8> = (0..w * h).flat_map(|_| [255, 0, 0, 255]).collect();
        writer.write_image_data(&data).unwrap();
    }
    out
}

/// An Image and a Text: one picture texture and the glyph atlas.
fn scene() -> (Rc<Engine>, ObjectId) {
    let e = Rc::new(Engine::new());
    ljos_quick::register(&e);
    ImageStore::of(&e).register_resource("red.png", red(8, 8));
    let root = make::<Item>(&e, None);
    let image = make::<Image>(&e, Some(root));
    e.set(image, Item::WIDTH, 40.0).unwrap();
    e.set(image, Item::HEIGHT, 40.0).unwrap();
    set(&e, image, "asynchronous", Value::Bool(false));
    set(&e, image, "source", Value::Url("red.png".into()));
    let text = make::<Text>(&e, Some(root));
    e.set(text, Item::Y, 60.0).unwrap();
    set(&e, text, "text", Value::string("Hello"));
    (e, root)
}

fn pass(ctx: &egui::Context, view: &mut LjosView) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 120.0))),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        view.show(ui);
    })
}

/// The textures of Ljós's own the shapes sample from; egui's font atlas
/// (`TextureId::default()`) is the host's to send again.
fn sampled(out: &egui::FullOutput) -> HashSet<TextureId> {
    out.shapes
        .iter()
        .filter_map(|cs| match &cs.shape {
            egui::Shape::Mesh(m) if m.texture_id != TextureId::default() => Some(m.texture_id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_painter_is_sent_every_texture_the_view_draws_with() {
    let (e, root) = scene();
    let mut view = LjosView::new(Rc::clone(&e), root).unwrap();
    let ctx = egui::Context::default();

    // The first painter took these, and the next one never sees them.
    let mut before = pass(&ctx, &mut view);
    before.textures_delta.clear();
    assert_eq!(
        sampled(&before).len(),
        2,
        "the picture and the glyph atlas are drawn from textures"
    );

    view.forget_uploads();
    let mut after = pass(&ctx, &mut view);
    let sent: HashSet<TextureId> = after
        .textures_delta
        .set
        .iter()
        .filter(|(_, deltas)| deltas.iter().any(|d| d.pos.is_none()))
        .map(|(id, _)| *id)
        .collect();
    after.textures_delta.clear();
    let drawn = sampled(&after);
    assert_eq!(drawn.len(), 2, "the same text and picture are drawn");
    let missing: Vec<_> = drawn.difference(&sent).collect();
    assert!(
        missing.is_empty(),
        "drawn from textures the new painter was never sent: {missing:?}"
    );
}
