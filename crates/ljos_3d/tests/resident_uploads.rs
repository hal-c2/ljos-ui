// Kept out of tests/it: the upload counts it reads are the whole process's.
//! What a `ResourceLoader` lists (`ljos_3d::Resident`), textures and
//! meshes, is uploaded though nothing draws it, and kept while a scene
//! holds it.
//!
//! One test, in a process of its own: the counts are the process's.

#[allow(dead_code)]
#[path = "it/spike_scene.rs"]
mod spike_scene;

use std::sync::Arc;

use ljos_3d::{
    ComponentType, CustomGeometry, Gpu, Node, NodeKind, PixelEncoding, PrimitiveType, Resident,
    Scene, Semantic, Target, Texture, TextureImage, TexturePixels, fresh_pixels_id, stats,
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

/// A triangle no model draws.
fn triangle() -> Arc<CustomGeometry> {
    let mut g = CustomGeometry::new();
    g.set_vertex_data(
        [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect(),
    );
    g.set_stride(12);
    g.add_attribute(Semantic::Position, 0, ComponentType::F32);
    g.set_primitive_type(PrimitiveType::Triangles);
    g.update();
    Arc::new(g)
}

/// The cube, and a node that draws nothing and holds `texture` and `mesh`.
fn holding(texture: Option<&Texture>, mesh: Option<&Arc<CustomGeometry>>) -> Scene {
    let mut scene = lit_cube(grey());
    if texture.is_some() || mesh.is_some() {
        let mut n = Node::new(NodeKind::Group);
        // Hidden: a loader keeps what it lists wherever it is.
        n.visible = false;
        n.resident = Some(Arc::new(Resident {
            textures: texture.into_iter().cloned().collect(),
            meshes: mesh.into_iter().cloned().collect(),
        }));
        scene.add(None, n);
    }
    scene
}

#[test]
fn what_is_listed_is_uploaded_before_it_is_drawn_and_kept() {
    let gpu = match pollster::block_on(Gpu::new()) {
        Ok(g) => g,
        // No adapter is a machine without one; an adapter that gives no
        // device is the renderer's asking gone wrong, and fails (#1476).
        Err(e @ ljos_3d::SurfaceViewError::Adapter(_)) => {
            eprintln!("SKIPPED: {e}");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let mut target = Target::new(gpu.device(), &gpu.renderer(), [WIDTH, HEIGHT]);
    let texture = Texture::new(TextureImage(Arc::new(Pixels {
        id: fresh_pixels_id(),
        data: vec![0x80; 64 * 64 * 4],
    })));

    // The cube's own first frame, so what follows counts the texture alone.
    frame(&gpu, &mut target, &holding(None, None));

    let first = frame(&gpu, &mut target, &holding(Some(&texture), None));
    assert_eq!(first.texture_uploads, 1, "{first:?}");
    assert!(first.texture_upload_bytes >= 64 * 64 * 4, "{first:?}");

    // Listed in the next scene too: it is on the device already.
    let kept = frame(&gpu, &mut target, &holding(Some(&texture), None));
    assert_eq!(kept.texture_uploads, 0, "{kept:?}");

    // A mesh: uploaded once though no model draws it, then held.
    let mesh = triangle();
    let meshes = gpu.renderer().custom_meshes();
    let uploads = gpu.renderer().custom_uploads();
    frame(&gpu, &mut target, &holding(None, Some(&mesh)));
    assert_eq!(gpu.renderer().custom_uploads(), uploads + 1);
    assert_eq!(gpu.renderer().custom_meshes(), meshes + 1);
    frame(&gpu, &mut target, &holding(None, Some(&mesh)));
    assert_eq!(gpu.renderer().custom_uploads(), uploads + 1);
    assert_eq!(gpu.renderer().custom_meshes(), meshes + 1);
}
