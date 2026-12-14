// Kept out of tests/it: the upload counts it reads are the whole process's.
//! What a `ResourceLoader` lists (`ljos_3d::Resident`) is uploaded though
//! nothing draws it, and kept while a scene holds it.
//!
//! One test, in a process of its own: the counts are the process's.

#[allow(dead_code)]
#[path = "it/spike_scene.rs"]
mod spike_scene;

use std::sync::Arc;

use ljos_3d::{
    Gpu, Node, NodeKind, PixelEncoding, Resident, Scene, Target, Texture, TextureImage,
    TexturePixels, fresh_pixels_id, stats,
};
use spike_scene::{HEIGHT, WIDTH, grey, lit_cube};

#[derive(Debug)]
struct Pixels {
    id: u64,
    data: Vec<u8>,
}

impl TexturePixels for Pixels {
    fn id(&self) -> u64 {
        self.id
    }
    fn size(&self) -> [u32; 2] {
        [64, 64]
    }
    fn encoding(&self) -> PixelEncoding {
        PixelEncoding::Srgb8Straight
    }
    fn opaque(&self) -> bool {
        true
    }
    fn with_pixels(&self, f: &mut dyn FnMut(&[u8])) {
        f(&self.data);
    }
}

fn frame(gpu: &Gpu, target: &mut Target, scene: &Scene) -> stats::FrameCounters {
    let mut encoder = gpu
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    gpu.renderer()
        .render(gpu.device(), gpu.queue(), &mut encoder, scene, target);
    gpu.queue().submit([encoder.finish()]);
    stats::frame_end(0.0);
    stats::snapshot().last
}

/// The cube, and a node that draws nothing and holds `texture`.
fn holding(texture: Option<&Texture>) -> Scene {
    let mut scene = lit_cube(grey());
    if let Some(texture) = texture {
        let mut n = Node::new(NodeKind::Group);
        // Hidden: a loader keeps what it lists wherever it is.
        n.visible = false;
        n.resident = Some(Arc::new(Resident {
            textures: vec![texture.clone()],
            meshes: Vec::new(),
        }));
        scene.add(None, n);
    }
    scene
}

#[test]
fn a_listed_texture_is_uploaded_before_it_is_drawn_and_kept() {
    let gpu = match pollster::block_on(Gpu::new()) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("SKIPPED: {e}");
            return;
        }
    };
    let mut target = Target::new(gpu.device(), &gpu.renderer(), [WIDTH, HEIGHT]);
    let texture = Texture::new(TextureImage(Arc::new(Pixels {
        id: fresh_pixels_id(),
        data: vec![0x80; 64 * 64 * 4],
    })));

    // The cube's own first frame, so what follows counts the texture alone.
    frame(&gpu, &mut target, &holding(None));

    let first = frame(&gpu, &mut target, &holding(Some(&texture)));
    assert_eq!(first.texture_uploads, 1, "{first:?}");
    assert!(first.texture_upload_bytes >= 64 * 64 * 4, "{first:?}");

    // Listed in the next scene too: it is on the device already.
    let kept = frame(&gpu, &mut target, &holding(Some(&texture)));
    assert_eq!(kept.texture_uploads, 0, "{kept:?}");
}
