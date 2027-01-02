//! A `View3D`'s picture in the display list (ARCHITECTURE.md §7.8).
//!
//! An item that shows a 3D scene paints a [`DrawOp::View3d`] with the
//! scene as it is now. This crate, and whoever hosts it, knows a scene
//! only as a [`Scene3d`]: what is in it, and what draws it, is the 3D
//! module's, which gives a [`Painter3d`] as it registers its types
//! ([`set_painter`]). A program without the module links no 3D
//! (docs/research/15-runtime-modules.md, D7).
//!
//! The scene is never drawn on a device of this crate's choosing:
//!
//! - B0 hands it to a painter that draws 3D as a paint callback whose
//!   callback is a [`View3dPaint`] (`EguiSink::scenes3d`), and the painter
//!   has the module draw it on its own device, in paint order ([`Gl3d`],
//!   [`Wgpu3d`]);
//! - everywhere else (R, B0 for a painter that draws no 3D) it is a
//!   picture the module draws off-screen and reads back
//!   ([`Painter3d::picture`]).
//!
//! [`DrawOp::View3d`]: crate::DrawOp::View3d

use std::any::Any;
use std::collections::HashMap;
use std::error::Error;
use std::ffi::{CStr, c_void};
use std::fmt::Debug;
use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::ImageHandle;

/// Which view a picture belongs to: the host's numbering, stable while
/// the view lives, so a painter keeps one target per view and lets go of
/// it when the key is no longer drawn.
pub type ViewKey = u64;

/// A 3D scene, whatever is in it.
pub trait Scene3d: Any + Debug + Send + Sync {
    /// Changes whenever the scene would be drawn otherwise.
    fn revision(&self) -> u64;
}

/// One view's scene, as of the frame that painted it.
#[derive(Debug)]
pub struct View3dOp {
    pub key: ViewKey,
    pub scene: Arc<dyn Scene3d>,
}

/// What a painter that draws 3D gets in B0's paint callback.
#[derive(Debug)]
pub struct View3dPaint {
    pub key: ViewKey,
    pub scene: Arc<dyn Scene3d>,
    /// The view's size in device pixels: the size of its target.
    pub size_px: [u32; 2],
}

/// The size in device pixels of a view `w` by `h` in points, at `scale`
/// device pixels to a point; at least one pixel a side.
pub fn size_px(w: f64, h: f64, scale: f64) -> [u32; 2] {
    let px = |v: f64| (v * scale).round().clamp(1.0, f64::from(u16::MAX)) as u32;
    [px(w), px(h)]
}

/// What draws the scenes: the 3D module's, one for the process.
pub trait Painter3d: Send + Sync {
    /// `scene` drawn off-screen, `size` pixels large and read back: rows
    /// top to bottom, premultiplied sRGB RGBA8. The 3D frame stays open
    /// until [`Painter3d::frame_end`].
    fn picture(&self, scene: &dyn Scene3d, size: [u32; 2]) -> Option<Vec<u8>>;

    /// Ends the 3D frame of the views the host's frame drew: one frame
    /// however many it drew. Its submit took `submit_seconds`.
    fn frame_end(&self, submit_seconds: f64);

    /// What the last frame ended cost.
    fn last_frame(&self) -> Frame3d;

    /// The seconds the GPU took for a frame's views, and of those the ones
    /// after the scenes' own passes, as the host's painter read them.
    fn set_gpu_seconds(&self, all: f64, post: Option<f64>);

    /// A device on the GL context that is current, whose functions
    /// `lookup` finds. `opened` is called once the device is open and has
    /// done nothing else yet, for the state of GL it leaves.
    ///
    /// # Errors
    /// The context is not one it can draw on ([`NoGl3d`]), or it could not
    /// be opened.
    ///
    /// # Safety
    /// The context must be current now, and whenever the device or a
    /// target made with it is used or dropped.
    unsafe fn on_gl(
        &self,
        lookup: &mut dyn FnMut(&CStr) -> *const c_void,
        opened: &mut dyn FnMut(),
    ) -> Result<Box<dyn Gl3d>, Box<dyn Error + Send + Sync>>;

    /// What draws on a wgpu device: a `wgpu::Device`, the `wgpu::Adapter`
    /// it is of and the `wgpu::TextureFormat` of the window. This crate
    /// names no wgpu, so they come as [`Any`]; `None` where they are not
    /// the module's own wgpu's.
    fn on_wgpu(
        &self,
        device: &dyn Any,
        adapter: &dyn Any,
        format: &dyn Any,
    ) -> Option<Box<dyn Wgpu3d>>;
}

/// The GL context is not one 3D is drawn on, as a machine without a GPU
/// has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("wgpu cannot use the GL context (it needs GL 3.3 or GLES 3)")]
pub struct NoGl3d;

/// The picture of one view, kept while the view is shown.
pub trait Target3d: Any + Send + Sync {
    fn size(&self) -> [u32; 2];

    /// The GL texture it is in, for a target made on a GL context.
    fn gl_texture(&self) -> Option<NonZeroU32>;

    /// The GPU time of its drawings read since the last time this was
    /// asked; `None` when none came back, or the device cannot time.
    fn take_gpu_time(&mut self) -> Option<Duration>;

    /// [`Target3d::take_gpu_time`] of the passes after the scene's own
    /// (post-processing), which that time leaves out.
    fn take_gpu_post_time(&mut self) -> Option<Duration>;
}

/// What draws scenes on a painter's GL context, the context current.
pub trait Gl3d {
    fn target(&self, size: [u32; 2]) -> Box<dyn Target3d>;

    /// Records the drawing of `scene` into `target`, if that is not what
    /// the target shows.
    fn draw(&mut self, scene: &dyn Scene3d, target: &mut dyn Target3d);

    /// Has GL do what was recorded, and ends the 3D frame if anything was.
    fn submit(&mut self);

    /// Deletes what is still held of targets dropped, and says whether
    /// everything submitted is done. Never waits: what is not done yet is
    /// seen the next time.
    fn release(&self) -> bool;

    /// Whether it may leave GL drawing triangles as their outlines.
    fn outlines(&self) -> bool;

    /// Whether its targets' drawings are timed.
    fn times(&self) -> bool;

    /// The textures the device holds, for a check that none is left.
    fn textures(&self) -> usize;
}

/// What draws scenes on the painter's own wgpu device, in its submission.
/// Each `&dyn Any` is the `wgpu` type its name says.
pub trait Wgpu3d: Send + Sync {
    fn target(&self, device: &dyn Any, size: [u32; 2]) -> Option<Box<dyn Target3d>>;

    /// Records the drawing of `scene` into `target` on `encoder` (a
    /// `wgpu::CommandEncoder`), if that is not what the target shows.
    fn draw(
        &mut self,
        device: &dyn Any,
        queue: &dyn Any,
        encoder: &mut dyn Any,
        scene: &dyn Scene3d,
        target: &mut dyn Target3d,
    );

    /// Draws `target`'s picture over the viewport of `pass` (a
    /// `wgpu::RenderPass<'static>`).
    fn show(&self, pass: &mut dyn Any, target: &dyn Target3d);
}

/// What a frame of 3D views cost, for the inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame3d {
    /// Frames ended so far, this one the last.
    pub frames: u64,
    pub draw_calls: u64,
    pub vertices: u64,
    pub render_passes: u64,
    pub pipeline_switches: u64,
    pub bind_group_sets: u64,
    pub buffer_writes: u64,
    pub buffer_write_bytes: u64,
    pub texture_uploads: u64,
    pub texture_upload_bytes: u64,
    pub pipelines_created: u64,
    pub shader_modules_created: u64,
    pub models_drawn: u64,
    pub models_culled: u64,
    pub sync_seconds: f64,
    pub prepare_seconds: f64,
    pub encode_seconds: f64,
    pub submit_seconds: f64,
}

static PAINTER: OnceLock<&'static dyn Painter3d> = OnceLock::new();

/// Gives the process what draws its 3D scenes. The first one given stays.
pub fn set_painter(painter: &'static dyn Painter3d) {
    let _ = PAINTER.set(painter);
}

/// What draws 3D scenes; `None` until the 3D module has registered, when
/// there is no scene to draw either.
pub fn painter() -> Option<&'static dyn Painter3d> {
    PAINTER.get().copied()
}

struct Kept {
    revision: u64,
    size: [u32; 2],
    image: ImageHandle,
    frame: u64,
}

/// The pictures of one backend's views, drawn off-screen and read back,
/// each drawn again only when its scene's revision or its size changed. A
/// view not drawn in a frame loses its picture at the end of it.
#[derive(Default)]
pub(crate) struct Pictures {
    kept: HashMap<ViewKey, Kept>,
    frame: u64,
}

impl Pictures {
    pub(crate) fn picture(&mut self, op: &View3dOp, size: [u32; 2]) -> Option<ImageHandle> {
        let frame = self.frame;
        if let Some(k) = self.kept.get_mut(&op.key)
            && k.revision == op.scene.revision()
            && k.size == size
        {
            k.frame = frame;
            return Some(k.image.clone());
        }
        let pixels = painter()?.picture(&*op.scene, size)?;
        let image = ImageHandle::from_premultiplied(size[0], size[1], pixels).ok()?;
        self.kept.insert(
            op.key,
            Kept {
                revision: op.scene.revision(),
                size,
                image: image.clone(),
                frame,
            },
        );
        Some(image)
    }

    /// Ends the 3D frame of the views this host frame drew: one frame
    /// however many views it drew.
    pub(crate) fn frame_drawn(&mut self) {
        if let Some(painter) = painter() {
            painter.frame_end(0.0);
        }
    }

    /// Lets go of the pictures of views this frame did not draw.
    pub(crate) fn end_frame(&mut self) {
        let frame = self.frame;
        self.kept.retain(|_, k| k.frame == frame);
        self.frame += 1;
    }

    pub(crate) fn clear(&mut self) {
        self.kept.clear();
    }

    pub(crate) fn len(&self) -> usize {
        self.kept.len()
    }
}
