//! What the hosts of a display list draw 3D scenes with: the renderer
//! behind `ljos_render`'s [`Painter3d`], off-screen, on a GL context and on
//! a wgpu device. `ljos_render` and the shell know no more of 3D than that
//! trait (docs/research/15-runtime-modules.md, D7), so a program links this
//! crate only when it shows a scene.

use std::any::Any;
use std::error::Error;
use std::ffi::{CStr, c_void};
use std::num::NonZeroU32;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use ljos_render::scene3d::{Frame3d, Gl3d, Painter3d, Scene3d, Target3d, Wgpu3d};

use crate::offscreen::Offscreen;
use crate::{Renderer, Scene, Target, stats};

/// Has this crate draw the process's 3D scenes. The module that registers
/// the QML types calls it with them.
pub fn install() {
    static HOST: Host = Host;
    ljos_render::scene3d::set_painter(&HOST);
}

impl Scene3d for Scene {
    fn revision(&self) -> u64 {
        Scene::revision(self)
    }
}

/// The scene behind the trait; `None` for another crate's, which this one
/// cannot draw.
fn scene_of(scene: &dyn Scene3d) -> Option<&Scene> {
    let scene: &dyn Any = scene;
    scene.downcast_ref()
}

fn target_of(target: &mut dyn Target3d) -> Option<&mut Target> {
    let target: &mut dyn Any = target;
    target.downcast_mut()
}

impl Target3d for Target {
    fn size(&self) -> [u32; 2] {
        Target::size(self)
    }

    fn gl_texture(&self) -> Option<NonZeroU32> {
        gl::texture_of(self)
    }

    fn take_gpu_time(&mut self) -> Option<Duration> {
        Target::take_gpu_time(self)
    }

    fn take_gpu_post_time(&mut self) -> Option<Duration> {
        Target::take_gpu_post_time(self)
    }
}

struct Host;

/// One device for the process, made the first time a picture is asked
/// for: a host whose painter draws 3D never makes it. `None` when there is
/// no adapter, which is said once.
fn offscreen() -> Option<&'static Mutex<Offscreen>> {
    static DEVICE: OnceLock<Option<Mutex<Offscreen>>> = OnceLock::new();
    DEVICE
        .get_or_init(|| match Offscreen::new() {
            Ok(o) => {
                tracing::debug!("3D views are drawn off-screen on {:?}", o);
                Some(Mutex::new(o))
            }
            Err(e) => {
                tracing::warn!("3D views are not drawn: {e}");
                None
            }
        })
        .as_ref()
}

impl Painter3d for Host {
    fn picture(&self, scene: &dyn Scene3d, [width, height]: [u32; 2]) -> Option<Vec<u8>> {
        let scene = scene_of(scene)?;
        let drawn = offscreen()?.lock().ok()?.render(scene, width, height);
        drawn
            .inspect_err(|e| tracing::warn!("a 3D view was not drawn: {e}"))
            .ok()
            .map(|picture| picture.pixels)
    }

    fn frame_end(&self, submit_seconds: f64) {
        stats::frame_end(submit_seconds);
    }

    fn last_frame(&self) -> Frame3d {
        let stats = stats::snapshot();
        let f = stats.last;
        Frame3d {
            frames: stats.frames,
            draw_calls: f.draw_calls,
            vertices: f.vertices,
            render_passes: f.render_passes,
            pipeline_switches: f.pipeline_switches,
            bind_group_sets: f.bind_group_sets,
            buffer_writes: f.buffer_writes,
            buffer_write_bytes: f.buffer_write_bytes,
            texture_uploads: f.texture_uploads,
            texture_upload_bytes: f.texture_upload_bytes,
            pipelines_created: f.pipelines_created,
            shader_modules_created: f.shader_modules_created,
            models_drawn: f.models_drawn,
            models_culled: f.models_culled,
            sync_seconds: f.sync_seconds,
            prepare_seconds: f.prepare_seconds,
            encode_seconds: f.encode_seconds,
            submit_seconds: f.submit_seconds,
        }
    }

    fn set_gpu_seconds(&self, all: f64, post: Option<f64>) {
        stats::set_gpu_seconds(Some(all), post);
    }

    unsafe fn on_gl(
        &self,
        lookup: &mut dyn FnMut(&CStr) -> *const c_void,
        opened: &mut dyn FnMut(),
    ) -> Result<Box<dyn Gl3d>, Box<dyn Error + Send + Sync>> {
        // SAFETY: the caller's promises are the ones asked for.
        unsafe { gl::open(lookup, opened) }
    }

    fn on_wgpu(
        &self,
        device: &dyn Any,
        adapter: &dyn Any,
        format: &dyn Any,
    ) -> Option<Box<dyn Wgpu3d>> {
        let device = device.downcast_ref::<wgpu::Device>()?;
        let format = *format.downcast_ref::<wgpu::TextureFormat>()?;
        let mut renderer = Renderer::new(device);
        renderer.use_adapter_formats(adapter.downcast_ref()?);
        renderer.prepare_blit(device, format);
        Some(Box::new(OnWgpu { renderer, format }))
    }
}

struct OnWgpu {
    renderer: Renderer,
    format: wgpu::TextureFormat,
}

impl Wgpu3d for OnWgpu {
    fn target(&self, device: &dyn Any, size: [u32; 2]) -> Option<Box<dyn Target3d>> {
        let target = Target::new(device.downcast_ref()?, &self.renderer, size);
        Some(Box::new(target))
    }

    fn draw(
        &mut self,
        device: &dyn Any,
        queue: &dyn Any,
        encoder: &mut dyn Any,
        scene: &dyn Scene3d,
        target: &mut dyn Target3d,
    ) {
        if let (Some(device), Some(queue), Some(encoder), Some(scene), Some(target)) = (
            device.downcast_ref(),
            queue.downcast_ref(),
            encoder.downcast_mut(),
            scene_of(scene),
            target_of(target),
        ) {
            self.renderer.render(device, queue, encoder, scene, target);
        }
    }

    fn show(&self, pass: &mut dyn Any, target: &dyn Target3d) {
        let target: &dyn Any = target;
        if let (Some(pass), Some(target)) = (
            pass.downcast_mut::<wgpu::RenderPass<'static>>(),
            target.downcast_ref(),
        ) {
            self.renderer.blit(pass, self.format, target);
        }
    }
}

/// wgpu's GL backend on a context a painter draws with (ARCHITECTURE.md
/// §7.8): one driver, one set of pictures, nothing read back.
#[cfg(all(unix, not(target_vendor = "apple"), not(target_os = "android")))]
mod gl {
    use std::error::Error;
    use std::ffi::{CStr, CString, c_void};
    use std::num::NonZeroU32;

    use ljos_render::scene3d::{Gl3d, NoGl3d, Scene3d, Target3d};

    use super::{scene_of, target_of};
    use crate::{Renderer, Target, stats};

    struct OnGl {
        /// Kept for its report of what the device holds.
        instance: wgpu::Instance,
        device: wgpu::Device,
        queue: wgpu::Queue,
        renderer: Renderer,
        /// The commands of the frame being drawn, and whether they draw
        /// anything.
        encoder: Option<wgpu::CommandEncoder>,
        drawn: bool,
    }

    /// # Safety
    /// As [`ljos_render::scene3d::Painter3d::on_gl`]'s.
    pub(super) unsafe fn open(
        lookup: &mut dyn FnMut(&CStr) -> *const c_void,
        opened: &mut dyn FnMut(),
    ) -> Result<Box<dyn Gl3d>, Box<dyn Error + Send + Sync>> {
        // SAFETY: the caller's promises are the ones asked for.
        let device = unsafe { OnGl::new(lookup, opened) }?;
        Ok(Box::new(device))
    }

    impl OnGl {
        /// # Safety
        /// As [`ljos_render::scene3d::Painter3d::on_gl`]'s.
        unsafe fn new(
            lookup: &mut dyn FnMut(&CStr) -> *const c_void,
            opened: &mut dyn FnMut(),
        ) -> Result<OnGl, Box<dyn Error + Send + Sync>> {
            let find = |name: &str| {
                CString::new(name).map_or(std::ptr::null(), |name| lookup(name.as_c_str()))
            };
            // Fences done at once. GL keeps the commands in order, and every
            // read wgpu makes of a buffer (glMapBufferRange, glGetBufferSubData)
            // waits for the writes before it, so a fence only tells wgpu when it
            // may map or let go of what a submission used. Asking for one costs
            // each submit a glFenceSync, and the next a glGetSynciv and a
            // glDeleteSync: on radeonsi a quarter of a millisecond, two thirds of
            // the submit of a spinning cube. Mapping before the GPU is done waits
            // in GL instead, which only a timing read asks for, a drawing after
            // the one it reads.
            let options = wgpu::GlBackendOptions {
                fence_behavior: wgpu::GlFenceBehavior::AutoFinish,
                ..wgpu::GlBackendOptions::default()
            };
            // SAFETY: the caller made the context current, and keeps it so for
            // everything the adapter makes.
            let exposed =
                unsafe { wgpu::hal::gles::Adapter::new_external(find, options) }.ok_or(NoGl3d)?;
            // No backend of its own: the adapter is the context's, and wgpu's
            // GL backend would start an EGL display of its own for nothing
            // (4.7 ms of the first frame on radeonsi).
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::empty(),
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            // SAFETY: the instance has no backend whose adapters this one could
            // be confused with; wgpu-core only wraps it.
            let adapter =
                unsafe { instance.create_adapter_from_hal::<wgpu::hal::api::Gles>(exposed) };
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                    label: Some("ljos_3d on GL"),
                    required_features: crate::timing_features(&adapter)
                        | crate::wireframe_features(&adapter),
                    required_limits: crate::device_limits(&adapter),
                    ..Default::default()
                }))
                .map_err(|e| format!("wgpu has no device on the GL context: {e}"))?;
            opened();
            let mut renderer = Renderer::new(&device);
            // WebGL2's limits ask for no float targets; the context may still
            // have them, as a light probe's maps need.
            renderer.use_adapter_formats(&adapter);
            Ok(OnGl {
                instance,
                device,
                queue,
                renderer,
                encoder: None,
                drawn: false,
            })
        }
    }

    impl Gl3d for OnGl {
        fn target(&self, size: [u32; 2]) -> Box<dyn Target3d> {
            Box::new(Target::new(&self.device, &self.renderer, size))
        }

        fn draw(&mut self, scene: &dyn Scene3d, target: &mut dyn Target3d) {
            let (Some(scene), Some(target)) = (scene_of(scene), target_of(target)) else {
                return;
            };
            let device = &self.device;
            let encoder = self.encoder.get_or_insert_with(|| {
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("ljos_3d views on GL"),
                })
            });
            self.drawn |= self
                .renderer
                .render(device, &self.queue, encoder, scene, target);
        }

        fn submit(&mut self) {
            let encoder = self.encoder.take();
            if !std::mem::take(&mut self.drawn) {
                return;
            }
            if let Some(encoder) = encoder {
                let submit = stats::Stopwatch::start();
                self.queue.submit([encoder.finish()]);
                stats::frame_end(submit.seconds());
            }
        }

        fn release(&self) -> bool {
            self.device
                .poll(wgpu::PollType::Poll)
                .is_ok_and(|status| status.is_queue_empty())
        }

        fn outlines(&self) -> bool {
            let features = self.device.features();
            features.contains(wgpu::Features::POLYGON_MODE_LINE)
        }

        fn times(&self) -> bool {
            let features = self.device.features();
            features.contains(wgpu::Features::TIMESTAMP_QUERY)
        }

        fn textures(&self) -> usize {
            self.instance
                .generate_report()
                .map_or(0, |report| report.hub_report().textures.num_kept_from_user)
        }
    }

    /// The GL texture behind `target`'s picture. wgpu made it with nearest
    /// filtering, which a picture the size of its view on the screen samples
    /// texel for pixel; the painter's meshes bind no sampler object, so that
    /// is how they sample it.
    pub(super) fn texture_of(target: &Target) -> Option<NonZeroU32> {
        // SAFETY: the texture is only read for its name here, on the device's
        // own backend.
        let raw = unsafe { target.texture().as_hal::<wgpu::hal::api::Gles>() }?;
        match raw.inner {
            wgpu::hal::gles::TextureInner::Texture { raw, .. } => Some(raw.0),
            _ => None,
        }
    }
}

/// No painter draws with GL there: Apple's systems, Android, Windows.
#[cfg(not(all(unix, not(target_vendor = "apple"), not(target_os = "android"))))]
mod gl {
    use std::error::Error;
    use std::ffi::{CStr, c_void};
    use std::num::NonZeroU32;

    use ljos_render::scene3d::{Gl3d, NoGl3d};

    pub(super) unsafe fn open(
        _: &mut dyn FnMut(&CStr) -> *const c_void,
        _: &mut dyn FnMut(),
    ) -> Result<Box<dyn Gl3d>, Box<dyn Error + Send + Sync>> {
        Err(NoGl3d.into())
    }

    pub(super) fn texture_of(_: &crate::Target) -> Option<NonZeroU32> {
        None
    }
}
