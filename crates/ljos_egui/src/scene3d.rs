//! A 3D view in egui's own pass, on egui-wgpu's device.
//!
//! The host installs [`Scene3dResources`] once on the painter's renderer;
//! each frame a view paints a [`Scene3dPaint`] callback over its rect.
//! egui-wgpu runs the callback's `prepare` before its pass opens, and the
//! view's scene is drawn there into a picture of its own (only when its
//! revision or size changed); in the pass, `paint` draws that picture over
//! the rect egui has set as the viewport, clipped as any shape is. Nothing
//! here makes a device or a second queue: the 3D pass is one more pass in
//! egui's submission. What draws the scene is the 3D module's
//! (`ljos_render::scene3d::Wgpu3d`): this crate only gives it the device.

use std::collections::HashMap;
use std::sync::Arc;

use egui_wgpu::{CallbackResources, CallbackTrait, RenderState, ScreenDescriptor, wgpu};
use ljos_render::scene3d::{self, Scene3d, Target3d, ViewKey, Wgpu3d};

/// What a device for 3D views is asked for beside what its host asks for:
/// the timestamps a view's GPU time is read from, where reading them back
/// does not wait for the GPU, and the outlines a wireframe is drawn with.
/// Asked for always, as the device is there before the 3D module may be.
pub fn device_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    let resolves = adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::NONBLOCKING_QUERY_RESOLVE);
    let mut wanted = wgpu::Features::POLYGON_MODE_LINE;
    if resolves {
        wanted |= wgpu::Features::TIMESTAMP_QUERY;
    }
    adapter.features() & wanted
}

/// The locations between a material's stages such a device is asked for:
/// what the adapter has, up to the 16 a 3D material may use.
pub fn varying_limit(adapter: &wgpu::Adapter) -> u32 {
    adapter.limits().max_inter_stage_shader_variables.min(16)
}

/// The renderer and every view's picture, kept in egui-wgpu's callback
/// resources.
pub struct Scene3dResources {
    painter: Box<dyn Wgpu3d>,
    targets: HashMap<ViewKey, Box<dyn Target3d>>,
}

impl std::fmt::Debug for Scene3dResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene3dResources")
            .field("views", &self.targets.len())
            .finish_non_exhaustive()
    }
}

impl Scene3dResources {
    /// Puts the renderer on `state`'s painter, for the format it draws
    /// into. Again on the same painter it changes nothing, and nor does it
    /// before the 3D module has given what draws.
    pub fn install(state: &RenderState) {
        let mut renderer = state.renderer.write();
        if renderer.callback_resources.contains::<Scene3dResources>() {
            return;
        }
        let painter = scene3d::painter()
            .and_then(|p| p.on_wgpu(&state.device, &state.adapter, &state.target_format));
        if let Some(painter) = painter {
            renderer.callback_resources.insert(Scene3dResources {
                painter,
                targets: HashMap::new(),
            });
        }
    }

    /// Lets go of the pictures of views `keep` says are gone.
    pub fn retain(state: &RenderState, mut keep: impl FnMut(ViewKey) -> bool) {
        let mut renderer = state.renderer.write();
        if let Some(r) = renderer.callback_resources.get_mut::<Scene3dResources>() {
            r.targets.retain(|k, _| keep(*k));
        }
    }

    /// How long the GPU took to draw the views, added up over the readings
    /// that came back since the last time this was asked; `None` when none
    /// did, or the device cannot time ([`device_features`]).
    pub fn take_gpu_time(state: &RenderState) -> Option<std::time::Duration> {
        let mut renderer = state.renderer.write();
        let r = renderer.callback_resources.get_mut::<Scene3dResources>()?;
        r.targets
            .values_mut()
            .filter_map(|target| target.take_gpu_time())
            .reduce(|a, b| a + b)
    }

    /// [`Self::take_gpu_time`] of the passes after the views' scene passes
    /// (post-processing), which that time leaves out.
    pub fn take_gpu_post_time(state: &RenderState) -> Option<std::time::Duration> {
        let mut renderer = state.renderer.write();
        let r = renderer.callback_resources.get_mut::<Scene3dResources>()?;
        r.targets
            .values_mut()
            .filter_map(|target| target.take_gpu_post_time())
            .reduce(|a, b| a + b)
    }

    pub fn views(&self) -> usize {
        self.targets.len()
    }
}

/// One view's frame: its scene, as of this frame, at its size in device
/// pixels.
#[derive(Debug)]
pub struct Scene3dPaint {
    pub view: ViewKey,
    pub scene: Arc<dyn Scene3d>,
    pub size_px: [u32; 2],
}

impl Scene3dPaint {
    /// The shape that paints `self` over `rect`, in points.
    pub fn shape(self, rect: egui::Rect) -> egui::Shape {
        egui::Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, self))
    }
}

impl CallbackTrait for Scene3dPaint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        // Not installed: the host draws no 3D, and the view shows what is
        // under it, as with any painter that cannot draw a shape.
        let Some(r) = resources.get_mut::<Scene3dResources>() else {
            return Vec::new();
        };
        let Scene3dResources { painter, targets } = r;
        let size = [self.size_px[0].max(1), self.size_px[1].max(1)];
        if targets.get(&self.view).is_none_or(|t| t.size() != size) {
            let Some(target) = painter.target(device, size) else {
                return Vec::new();
            };
            targets.insert(self.view, target);
        }
        if let Some(target) = targets.get_mut(&self.view) {
            painter.draw(device, queue, encoder, &*self.scene, &mut **target);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(r) = resources.get::<Scene3dResources>() else {
            return;
        };
        if let Some(target) = r.targets.get(&self.view) {
            r.painter.show(pass, &**target);
        }
    }
}
