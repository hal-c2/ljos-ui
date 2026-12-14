//! A frame of a Lottie file as Ljós draws it, and the pictures a failure is
//! shown with.

use std::panic::{AssertUnwindSafe, catch_unwind};

use ljos_lottie::model::Composition;
use ljos_render::kurbo::{Affine, Rect, Size};
use ljos_render::{
    DisplayListBuilder, FrameView, RasterConfig, RenderTree, Rgba, TextMode, VelloCpuReference,
};
use qml_compare::image::Rgba as Picture;

/// Reads a file the way the item does, with a panic counted as a failure to
/// load: one broken file costs the gate one line, not the run.
pub fn load(bytes: &[u8]) -> Result<Composition, String> {
    // The item decodes the pictures a file carries on the compute pool;
    // this tool is off the UI thread already and decodes them here.
    let read = || {
        let mut comp = ljos_lottie::model::parse(bytes)?;
        ljos_lottie::glyphs::resolve_bundled(&mut comp);
        comp.decode_carried();
        Ok::<_, ljos_lottie::model::LoadError>(comp)
    };
    match catch_unwind(read) {
        Ok(Ok(comp)) => Ok(comp),
        Ok(Err(e)) => Err(e.to_string()),
        Err(panic) => Err(format!("the reader panicked: {}", panic_text(&*panic))),
    }
}

/// `frame` (the file's own numbering, which `ip` and `op` use) at `width` by
/// `height` pixels, the composition scaled to fit and centred, as references
/// are drawn. Straight alpha on a transparent background.
pub fn frame(comp: &Composition, frame: f64, width: u32, height: u32) -> Result<Picture, String> {
    let (w, h) = (f64::from(width), f64::from(height));
    let scale = (w / comp.width).min(h / comp.height);
    let view = Affine::translate((
        (w - comp.width * scale) / 2.0,
        (h - comp.height * scale) / 2.0,
    )) * Affine::scale(scale);
    let ops = catch_unwind(AssertUnwindSafe(|| {
        ljos_lottie::render::render(comp, frame, view)
    }))
    .map_err(|panic| format!("drawing panicked: {}", panic_text(&*panic)))?;

    // The same path the item's paint takes: a display list on a node, drawn
    // by R, whose pixels are the same on every machine.
    let mut list = DisplayListBuilder::new();
    list.reserve(ops.len());
    for op in ops {
        list.shape(op.path, op.style, op.brush);
    }
    let mut tree = RenderTree::new();
    let root = tree.root();
    tree.set_size(root, Size::new(w, h));
    let node = tree.add_child(root);
    tree.set_size(node, Size::new(w, h));
    tree.set_content(node, Some(list.finish_arc()));
    let snapshot = tree.compose(Rect::new(0.0, 0.0, w, h), 1);
    let image = VelloCpuReference::new(RasterConfig {
        background: Rgba::TRANSPARENT,
        text: TextMode::Skip,
    })
    .render(&FrameView::new(&snapshot, 1.0))
    .map_err(|e| e.to_string())?;
    Picture::new(image.width, image.height, image.data).map_err(|e| e.to_string())
}

fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_owned())
}

/// `picture` over white. References come with transparent backgrounds, and
/// the score takes the commonest colour as background; over white, a shape
/// drawn half transparent is scored by the colour a viewer sees.
#[must_use]
pub fn on_white(picture: &Picture) -> Picture {
    let data = picture
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|px| {
            let a = u32::from(px[3]);
            let over = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
            [over(px[0]), over(px[1]), over(px[2]), 255]
        })
        .collect();
    Picture {
        width: picture.width,
        height: picture.height,
        data,
    }
}

/// Reference, Ljós and the difference, left to right, each scaled up by a
/// whole number so the smallest corpus files are still legible.
#[must_use]
pub fn side_by_side(pictures: [&Picture; 3]) -> Picture {
    let (w, h) = (pictures[0].width, pictures[0].height);
    let zoom = (240 / w.max(h).max(1)).max(1);
    let gap = 4;
    let (cw, ch) = (w * zoom, h * zoom);
    let width = cw * 3 + gap * 2;
    let mut data = vec![255u8; (width * ch * 4) as usize];
    for (i, picture) in pictures.into_iter().enumerate() {
        let left = i as u32 * (cw + gap);
        for y in 0..ch {
            for x in 0..cw {
                let (sx, sy) = (x / zoom, y / zoom);
                if sx >= picture.width || sy >= picture.height {
                    continue;
                }
                let from = ((sy * picture.width + sx) * 4) as usize;
                let to = ((y * width + left + x) * 4) as usize;
                data[to..to + 4].copy_from_slice(&picture.data[from..from + 4]);
            }
        }
    }
    Picture {
        width,
        height: ch,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: &str = r#"{"v":"5.7.0","fr":60,"ip":0,"op":60,"w":100,"h":100,"layers":[
      {"ty":4,"ip":0,"op":60,"st":0,"ks":{},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[50,50]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}]}"#;

    fn at(p: &Picture, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * p.width + x) * 4) as usize;
        p.data[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn a_red_square_at_half_size() {
        let comp = load(SQUARE.as_bytes()).unwrap();
        let picture = frame(&comp, 0.0, 50, 50).unwrap();
        assert_eq!((picture.width, picture.height), (50, 50));
        assert_eq!(at(&picture, 25, 25), [255, 0, 0, 255]);
        assert_eq!(at(&picture, 2, 2), [0, 0, 0, 0]);
    }

    #[test]
    fn a_wide_picture_centres_the_composition() {
        let comp = load(SQUARE.as_bytes()).unwrap();
        let picture = frame(&comp, 0.0, 200, 100).unwrap();
        assert_eq!(at(&picture, 100, 50), [255, 0, 0, 255]);
        assert_eq!(at(&picture, 60, 50), [0, 0, 0, 0]);
    }

    #[test]
    fn a_file_that_is_not_lottie_does_not_load() {
        assert!(load(b"{}").is_err());
        assert!(load(b"not json").is_err());
    }

    #[test]
    fn over_white() {
        let p = Picture::new(2, 1, vec![255, 0, 0, 0, 0, 0, 255, 128]).unwrap();
        assert_eq!(on_white(&p).data, [255, 255, 255, 255, 127, 127, 255, 255]);
    }
}
