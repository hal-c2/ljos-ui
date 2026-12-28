//! What the shell draws a platform window with: the graphics device all
//! windows share, a painter for each, and the surface of a window that
//! is open.
//!
//! The surface belongs to the window: it is made when the window opens
//! and goes before the window does. The painter stays with the pictures
//! it was given, so a window that is hidden and shown again draws at
//! once.

#[cfg(wgpu_painter)]
use std::cell::Cell;
use std::num::NonZeroU32;
use std::sync::Arc;
#[cfg(any(gl_painter, wgpu_painter))]
use std::sync::mpsc;

use crate::PainterError;
use crate::color_space::ColorSpace;
use crate::cpu::CpuPainter;
use crate::present::{Change, Frame, Steps};
#[cfg(wgpu_painter)]
use egui::ViewportId;
#[cfg(wgpu_painter)]
use egui_wgpu::{
    RendererOptions, SurfaceConfig, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew,
    WgpuSetupExisting, wgpu,
};
use egui_winit::winit::dpi::PhysicalSize;
use egui_winit::winit::event_loop::OwnedDisplayHandle;
use egui_winit::winit::window::Window;
use ljos_host::{WindowId, WindowState};

#[cfg(gl_painter)]
use crate::gl::{self, Gl, GlPainter};

/// Whether the painters add egui's noise to colours as they cut them to
/// eight bits. They do not: the noise is by place on screen, so the pixels
/// of a scrolled clip that are moved rather than drawn again would keep the
/// noise of where they were and differ from a clip drawn there by one or
/// two levels; Qt Quick does not dither either.
#[cfg(any(gl_painter, wgpu_painter))]
pub(crate) const DITHER: bool = false;

/// What the windows are drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// GL through EGL, and where that cannot be had wgpu, or the processor
    /// in a program built without wgpu ([`Built::where_gl_fails`]).
    Gl,
    Wgpu,
    /// The processor, into shared memory ([`crate::cpu`]).
    Cpu,
}

/// The painters this program was built with, beside the processor's, which
/// every program has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Built {
    gl: bool,
    wgpu: bool,
}

impl Built {
    pub(crate) const HERE: Built = Built {
        gl: cfg!(gl_painter),
        wgpu: cfg!(wgpu_painter),
    };

    /// What draws a window GL was asked for and could not be had for.
    fn where_gl_fails(self) -> Choice {
        if self.wgpu { Choice::Wgpu } else { Choice::Cpu }
    }

    /// What the windows made after one GL was `refused` for ask for, those
    /// before it having asked for `choice`. The processor needs no device
    /// that would tell them GL was tried, so where no window can have GL
    /// they ask for the processor at once. A window that alone was refused
    /// changes nothing for the others.
    pub(crate) fn after(self, refused: &GlRefused, choice: Choice) -> Choice {
        if refused.everywhere && self.where_gl_fails() == Choice::Cpu {
            Choice::Cpu
        } else {
            choice
        }
    }
}

/// GL was asked for, for a window, and could not be had.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(gl_painter), allow(dead_code, reason = "nothing asks for GL"))]
pub(crate) struct GlRefused {
    pub(crate) why: String,
    /// EGL does not start on the display, so no window can have GL.
    /// Otherwise it was refused for the window it was asked for, whose
    /// format or surface GL would not take.
    everywhere: bool,
}

#[cfg(gl_painter)]
impl GlRefused {
    fn everywhere(why: String) -> Self {
        Self {
            why,
            everywhere: true,
        }
    }

    fn here(why: String) -> Self {
        Self {
            why,
            everywhere: false,
        }
    }
}

/// The two sides of a window of `size`, for a painter's surface. `None`
/// while the window has no area (minimized on some platforms).
pub(crate) fn sides(size: PhysicalSize<u32>) -> Option<(NonZeroU32, NonZeroU32)> {
    Some((NonZeroU32::new(size.width)?, NonZeroU32::new(size.height)?))
}

impl Chosen {
    /// From `LJOS_PAINTER` (`gl`, `wgpu` or `cpu`), else the processor
    /// where the application asked for it (`on_processor`), else the first
    /// of GL, wgpu and the processor that `built` has. Where EGL would
    /// offer only a software rasteriser (`only_software`, asked only
    /// then), the processor instead of GL, chosen by the shell:
    /// [`Chosen::automatic`]. A painter asked for and not built is
    /// [`Chosen::not_built`], and the choice is as if none was asked for.
    pub(crate) fn from_env(
        value: Option<&str>,
        on_processor: bool,
        built: Built,
        only_software: impl FnOnce() -> bool,
    ) -> Self {
        let by_the_user = |choice| Chosen {
            choice,
            automatic: false,
            not_built: None,
        };
        let not_built = match value.map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("cpu") => return by_the_user(Choice::Cpu),
            Some(v) if v.eq_ignore_ascii_case("gl") => {
                if built.gl {
                    return by_the_user(Choice::Gl);
                }
                Some(Choice::Gl)
            }
            Some(v) if v.eq_ignore_ascii_case("wgpu") => {
                if built.wgpu {
                    return by_the_user(Choice::Wgpu);
                }
                Some(Choice::Wgpu)
            }
            _ => None,
        };
        let automatic = !on_processor && built.gl && only_software();
        let choice = if on_processor || automatic {
            Choice::Cpu
        } else if built.gl {
            Choice::Gl
        } else {
            built.where_gl_fails()
        };
        Chosen {
            choice,
            automatic,
            not_built,
        }
    }
}

/// What the windows are drawn with, and who chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chosen {
    pub(crate) choice: Choice,
    /// The shell chose the processor, as EGL would draw in software too:
    /// the windows go to GL as soon as one shows what only GL draws (a
    /// `ShaderEffect`'s program, what egui draws, a window that can be
    /// seen through). Chosen by the user, the processor stays.
    pub(crate) automatic: bool,
    /// The painter `LJOS_PAINTER` asks for, where this program has none
    /// ([`Built`]).
    pub(crate) not_built: Option<Choice>,
}

impl Chosen {
    /// What the log says of a painter asked for and not built.
    pub(crate) fn not_built_said(&self) -> Option<String> {
        let name = |choice| match choice {
            Choice::Gl => "gl",
            Choice::Wgpu => "wgpu",
            Choice::Cpu => "cpu",
        };
        let asked = name(self.not_built?);
        Some(format!(
            "LJOS_PAINTER={asked}: this program is built without that painter \
             (the shell's `{asked}` feature, for a platform that has it); {} draws",
            match self.choice {
                Choice::Gl => "GL",
                Choice::Wgpu => "wgpu",
                Choice::Cpu => "the processor",
            }
        ))
    }
}

/// The device the first window was given. Every later window draws with
/// the same one: a second device would be a second set of everything.
#[derive(Clone)]
pub(crate) enum Gpu {
    #[cfg(wgpu_painter)]
    Wgpu {
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    },
    #[cfg(gl_painter)]
    Gl(std::rc::Rc<Gl>),
}

impl std::fmt::Debug for Gpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gpu").finish_non_exhaustive()
    }
}

impl Gpu {
    /// The device of a painter that has drawn into a window; `None`
    /// before its first window.
    #[cfg(any(gl_painter, wgpu_painter))]
    fn of(painter: &Painter) -> Option<Gpu> {
        match painter {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => {
                let state = painter.render_state()?;
                Some(Gpu::Wgpu {
                    instance: state.instance,
                    adapter: state.adapter,
                    device: state.device,
                    queue: state.queue,
                })
            }
            #[cfg(gl_painter)]
            Painter::Gl(painter) => Some(Gpu::Gl(painter.gl())),
            Painter::Cpu(_) => None,
        }
    }
}

/// What draws the pictures of one window's context.
// One per context, made once: its size does not matter.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Painter {
    #[cfg(wgpu_painter)]
    Wgpu(egui_wgpu::winit::Painter),
    #[cfg(gl_painter)]
    Gl(GlPainter),
    Cpu(Box<CpuPainter>),
}

impl Painter {
    fn set_window(&mut self, window: &Arc<Window>) -> Result<(), PainterError> {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => {
                pollster::block_on(painter.set_window(ViewportId::ROOT, Some(Arc::clone(window))))
                    .map_err(|e| PainterError::Gpu(e.to_string()))
            }
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.set_window(window).map_err(PainterError::Gpu),
            Painter::Cpu(painter) => painter.set_window(window).map_err(PainterError::Cpu),
        }
    }

    pub(crate) fn max_texture_side(&self) -> Option<usize> {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => painter.max_texture_side(),
            #[cfg(gl_painter)]
            Painter::Gl(painter) => Some(painter.max_texture_side()),
            // Ljós's pictures are drawn by R, which takes any size
            // vello_cpu does.
            Painter::Cpu(_) => Some(usize::from(u16::MAX)),
        }
    }

    /// The window is going: what draws into it goes first.
    pub(crate) fn forget_window(&mut self) {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => painter.gc_viewports(&egui::ViewportIdSet::default()),
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.forget_window(),
            Painter::Cpu(painter) => painter.forget_window(),
        }
    }

    fn resized(&mut self, w: NonZeroU32, h: NonZeroU32) {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => painter.on_window_resized(ViewportId::ROOT, w, h),
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.resized(w, h),
            Painter::Cpu(painter) => painter.resized(w, h),
        }
    }

    /// What draws, for the inspector; `None` before the first window.
    #[cfg(feature = "mcp")]
    pub(crate) fn describe(&self) -> Option<ljos_dev::mcp::PainterInfo> {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => {
                let info = painter.render_state()?.adapter.get_info();
                let driver = [info.driver.as_str(), info.driver_info.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                Some(ljos_dev::mcp::PainterInfo {
                    painter: "wgpu".into(),
                    backend: Some(format!("{:?}", info.backend)),
                    adapter: Some(if driver.is_empty() {
                        info.name
                    } else {
                        format!("{} ({driver})", info.name)
                    }),
                    // As `wgpu_painter` configures it.
                    present_mode: Some(format!("{:?}", wgpu::PresentMode::Fifo)),
                    partial_redraw: Some(false),
                })
            }
            #[cfg(gl_painter)]
            Painter::Gl(painter) => Some(painter.describe()),
            Painter::Cpu(painter) => Some(painter.describe()),
        }
    }

    /// Whether the painter fills plain rectangles cheaper than meshes
    /// (`LjosView::set_solid_rects`).
    pub(crate) fn fills_rects(&self) -> bool {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => false,
            Painter::Cpu(_) => false,
            #[cfg(gl_painter)]
            Painter::Gl(_) => true,
        }
    }

    /// Whether the painter runs a `ShaderEffect`'s program
    /// (`LjosView::set_draws_shaders`): GL from each stage's GL text,
    /// egui-wgpu from its WGSL (`ljos_egui::shader_wgpu`). The processor
    /// draws nothing in their place.
    pub(crate) fn draws_shaders(&self) -> bool {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => true,
            Painter::Cpu(_) => false,
            #[cfg(gl_painter)]
            Painter::Gl(_) => true,
        }
    }

    /// Whether the painter draws a `View3D` on its own device, in paint
    /// order (`LjosView::set_draws_scenes3d`): egui-wgpu does, and GL with
    /// wgpu on its context, with `quick3d`. The processor's view is a
    /// picture drawn off-screen and read back.
    pub(crate) fn draws_3d(&self) -> bool {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => cfg!(feature = "quick3d"),
            Painter::Cpu(_) => false,
            #[cfg(gl_painter)]
            Painter::Gl(_) => cfg!(feature = "quick3d"),
        }
    }

    /// Whether the painter draws a backdrop material's paint callback
    /// (`LjosView::set_draws_backdrop_materials`): it copies what it has
    /// drawn so far, blurs it and runs the glass pass (ARCHITECTURE.md
    /// §7.1.1). Where it does not, a backdrop is its opaque colour. The
    /// processor's window draws them with R (`glass_cpu`) and needs no
    /// callback.
    pub(crate) fn draws_backdrop_materials(&self) -> bool {
        match self {
            // DECISION: on. `crate::backdrop_wgpu` draws the frame up to
            // each backdrop into a canvas before egui-wgpu's window pass,
            // on every target this painter serves (desktop and iOS).
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => true,
            Painter::Cpu(_) => false,
            // DECISION: on wherever GL runs the passes (GL 3.3, GLES 3.0),
            // software GL included: llvmpipe pays for the copy and the
            // blur only when what lies beneath changes.
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.draws_backdrop_materials(),
        }
    }

    /// Whether the painter composites a blend group's paint callbacks
    /// (`LjosView::set_draws_blend_modes`); where it does not, a group is
    /// drawn as normal.
    pub(crate) fn draws_blend_modes(&self) -> bool {
        match self {
            // DECISION: on. `crate::backdrop_wgpu` draws each group into a
            // layer and composites it, on every target this painter serves.
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => true,
            // The processor's window draws the scene itself with R, which
            // blends without a callback.
            Painter::Cpu(_) => false,
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.draws_blend_modes(),
        }
    }

    /// Notes the 3D views and backdrops the whole frame `shapes` shows,
    /// before it is cut to where it changed: the pictures of the others
    /// are let go of.
    pub(crate) fn views_shown(&mut self, shapes: &[egui::epaint::ClippedShape]) {
        match self {
            #[cfg(gl_painter)]
            Painter::Gl(painter) => {
                painter.backdrops_shown(shapes);
                #[cfg(feature = "quick3d")]
                painter.views_shown(shapes);
            }
            // egui-wgpu's frames are drawn whole (`scene3d::paint_views`).
            _ => {
                let _ = shapes;
            }
        }
    }

    /// Gives back the backdrop materials' pictures under memory pressure.
    pub(crate) fn trim_backdrops(&self, level: ljos_runtime::MemoryPressure) {
        match self {
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.trim_backdrops(level),
            _ => {
                let _ = level;
            }
        }
    }

    /// Whether the painter draws the scene itself rather than what egui is
    /// handed (`LjosView::set_encodes`).
    pub(crate) fn draws_scene(&self) -> bool {
        matches!(self, Painter::Cpu(_))
    }

    /// The shapes as this painter draws them best.
    pub(crate) fn prepare(
        &self,
        shapes: &[egui::epaint::ClippedShape],
        pixels_per_point: f32,
    ) -> Vec<egui::epaint::ClippedShape> {
        match self {
            #[cfg(feature = "quick3d")]
            Painter::Wgpu(painter) => {
                let _ = pixels_per_point;
                crate::scene3d::paint_views(painter, shapes)
            }
            // Shader callbacks are swapped after the upload
            // (`ljos_egui::shader_wgpu::paint_shaders`); 3D views never
            // reach it without `quick3d` (`draws_3d`).
            #[cfg(all(wgpu_painter, not(feature = "quick3d")))]
            Painter::Wgpu(_) => {
                let _ = pixels_per_point;
                shapes.to_vec()
            }
            Painter::Cpu(_) => {
                let _ = pixels_per_point;
                shapes.to_vec()
            }
            #[cfg(gl_painter)]
            Painter::Gl(painter) => {
                let mut shapes =
                    crate::gl::fill_rects(shapes, pixels_per_point, painter.software());
                crate::gl_shader::programs(painter.programs(), &mut shapes);
                crate::gl_backdrop::backdrops(painter.backdrops(), &mut shapes);
                crate::gl_blend::blends(painter.blends(), &mut shapes);
                shapes
            }
        }
    }

    /// Readies, while the window is idle, what drawing it may soon need.
    pub(crate) fn warm(&mut self) {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => {}
            Painter::Cpu(_) => {}
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.warm(),
        }
    }

    /// Whether [`Painter::frame`] uses where a picture changes, or only
    /// whether it does (`LastPicture::differs`): egui-wgpu draws every
    /// frame whole.
    pub(crate) fn wants_areas(&self) -> bool {
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => false,
            Painter::Cpu(_) => false,
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.wants_areas(),
        }
    }

    /// Where `shapes` sample the pictures `pending` hands over again, for
    /// a painter that draws only where the picture changed.
    pub(crate) fn resampled(
        &self,
        shapes: &[egui::epaint::ClippedShape],
        pending: &egui::TexturesDelta,
        pixels_per_point: f32,
    ) -> Vec<egui::Rect> {
        match self {
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.resampled(shapes, pending, pixels_per_point),
            _ => {
                let _ = (shapes, pending, pixels_per_point);
                Vec::new()
            }
        }
    }

    /// What of a picture that makes `change` is drawn, with the pictures
    /// `pending` hands over.
    pub(crate) fn frame(
        &mut self,
        change: Change,
        pending: &egui::TexturesDelta,
        pixels_per_point: f32,
    ) -> Frame {
        #[cfg(not(gl_painter))]
        let _ = pixels_per_point;
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(_) => whole_frame(change, pending),
            Painter::Cpu(_) => whole_frame(change, pending),
            #[cfg(gl_painter)]
            Painter::Gl(painter) => painter.frame(change, pixels_per_point),
        }
    }

    /// Draws `primitives` (all of `frame`) into `window`, with the
    /// pictures `pending` hands over, and shows them as being in
    /// `color_space`; says how long the steps took where the painter can
    /// tell them apart.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint(
        &mut self,
        pixels_per_point: f32,
        clear: egui::Color32,
        frame: &Frame,
        primitives: &[egui::ClippedPrimitive],
        pending: &mut egui::TexturesDelta,
        window: &Arc<Window>,
        color_space: ColorSpace,
    ) -> Steps {
        // Only macOS's GPU windows are told (`layer_color_space`).
        #[cfg(not(target_os = "macos"))]
        let _ = color_space;
        match self {
            #[cfg(wgpu_painter)]
            Painter::Wgpu(painter) => {
                if !wgpu_presents(frame) {
                    return Steps::default();
                }
                if painter.render_state().is_none() {
                    // No device yet, and so no surface: nothing is shown.
                    return Steps {
                        lost: true,
                        ..Steps::default()
                    };
                }
                let upload = wgpu_upload(painter, pending);
                // After the upload, so an effect's textures are there.
                let shaded = painter
                    .render_state()
                    .and_then(|state| ljos_egui::shader_wgpu::paint_shaders(&state, primitives));
                let primitives = shaded.as_deref().unwrap_or(primitives);
                #[cfg(target_os = "macos")]
                crate::layer_color_space::tag(window, color_space);
                let started = std::time::Instant::now();
                WGPU_DROPPED.set(false);
                // A frame with backdrop materials is drawn up to its last
                // one beforehand, and its time counts as drawing; one
                // without is handed over untouched.
                let clear = clear.to_normalized_gamma_f32();
                let split = crate::backdrop_wgpu::draw_beneath(
                    painter,
                    window,
                    pixels_per_point,
                    clear,
                    primitives,
                );
                let primitives = split.as_deref().unwrap_or(primitives);
                // egui-wgpu draws and presents in one call, and times only
                // the waits inside it: for the surface's next texture, the
                // submit and the present.
                let waited = painter.paint_and_update_textures(
                    ViewportId::ROOT,
                    pixels_per_point,
                    clear,
                    primitives,
                    pending,
                    Vec::new(),
                    window,
                );
                let all = started.elapsed();
                let waited = std::time::Duration::from_secs_f32(waited.max(0.0)).min(all);
                // The views' passes went in egui-wgpu's own submit, which
                // is not timed apart from its waits.
                #[cfg(feature = "quick3d")]
                ljos_3d::stats::frame_end(0.0);
                #[cfg(feature = "quick3d")]
                let (gpu_3d, gpu_post) = (
                    crate::scene3d::take_gpu_time(painter),
                    crate::scene3d::take_gpu_post_time(painter),
                );
                #[cfg(not(feature = "quick3d"))]
                let (gpu_3d, gpu_post) = (None, None);
                Steps {
                    upload,
                    draw: Some(all - waited),
                    present: Some(waited),
                    gpu_3d,
                    gpu_post,
                    moved: false,
                    lost: WGPU_DROPPED.take(),
                }
            }
            #[cfg(gl_painter)]
            Painter::Gl(painter) => {
                painter.paint(pixels_per_point, clear, frame, primitives, pending, window)
            }
            // It draws the scene itself (`desktop::run_pass`).
            Painter::Cpu(_) => {
                let _ = (pixels_per_point, clear, frame, primitives, window);
                pending.clear();
                Steps::default()
            }
        }
    }
}

/// What a painter that draws every frame whole (egui-wgpu) draws of a
/// picture that makes `change`: nothing when neither the picture nor its
/// pictures changed.
fn whole_frame(change: Change, pending: &egui::TexturesDelta) -> Frame {
    if change == Change::None && pending.is_empty() {
        Frame::Nothing
    } else {
        Frame::Whole
    }
}

/// Whether egui-wgpu is handed `frame`. It clears and presents whatever it
/// is handed, even no shapes at all, so a frame of nothing must not reach
/// it: the window would show only its clear colour until the next change,
/// and flicker on every input that changes nothing. Nothing is pending
/// then ([`whole_frame`]), so no picture waits for an upload.
#[cfg(wgpu_painter)]
fn wgpu_presents(frame: &Frame) -> bool {
    *frame != Frame::Nothing
}

/// The graphics drivers being started while the application is built, on
/// a thread of its own. Starting them takes longer than building most
/// applications (hundreds of milliseconds for EGL on Mesa, more for
/// Vulkan's loader and its layers); the first window only waits for what
/// is left of it. One start-up at a time, for what the windows will be
/// drawn with: EGL's display for GL, else one wgpu instance for every
/// backend. Drivers started side by side, each on a thread of its own,
/// crashed and hung the process.
pub(crate) struct Starting {
    chosen: Chosen,
    started: Started,
    /// Waited for when the application ends before its first window: a
    /// process that ends while a driver is starting can hang in its exit.
    thread: Option<std::thread::JoinHandle<()>>,
}

enum Started {
    #[cfg(wgpu_painter)]
    Wgpu {
        instance: mpsc::Receiver<wgpu::Instance>,
        setup: Box<WgpuSetupCreateNew>,
    },
    #[cfg(gl_painter)]
    Gl(mpsc::Receiver<Result<crate::gl::Display, String>>),
    /// Nothing to start: the processor draws.
    Nothing,
}

impl Drop for Starting {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl std::fmt::Debug for Starting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_struct("Starting");
        match &self.started {
            #[cfg(wgpu_painter)]
            Started::Wgpu { setup, .. } => f.field("backends", &setup.instance_descriptor.backends),
            #[cfg(gl_painter)]
            Started::Gl(_) => f.field("backends", &"EGL"),
            Started::Nothing => f.field("backends", &"none"),
        }
        .finish_non_exhaustive()
    }
}

impl Starting {
    /// Starts the drivers `chosen` draws with.
    pub(crate) fn start(display: OwnedDisplayHandle, chosen: Chosen) -> Self {
        match chosen.choice {
            // Without the thread the first window's painter starts them.
            #[cfg(gl_painter)]
            Choice::Gl => {
                let (tx, started) = mpsc::sync_channel(1);
                let thread = spawn(move || {
                    let _ = tx.send(crate::gl::Display::start(&display));
                });
                Self {
                    chosen,
                    started: Started::Gl(started),
                    thread,
                }
            }
            #[cfg(wgpu_painter)]
            Choice::Wgpu => {
                let setup = create_new(display);
                let (tx, instance) = mpsc::sync_channel(1);
                let new = WgpuSetup::CreateNew(setup.clone());
                let thread = spawn(move || {
                    let _ = tx.send(pollster::block_on(new.new_instance()));
                });
                Self {
                    chosen,
                    started: Started::Wgpu {
                        instance,
                        setup: Box::new(setup),
                    },
                    thread,
                }
            }
            _ => {
                // Nothing here is started on it. Not `drop`: winit's handle
                // is an empty struct on Android, Apple's systems and
                // Windows, where clippy refuses to drop it.
                let _ = display;
                Self {
                    chosen,
                    started: Started::Nothing,
                    thread: None,
                }
            }
        }
    }

    /// What the windows are drawn with, and who chose.
    pub(crate) fn chosen(&self) -> Chosen {
        self.chosen
    }

    /// The device for `window`: GL's context on the display started, or
    /// the adapter wgpu ranks first among those that can draw into it.
    /// `None` when there is none; the painter then starts its own and says
    /// why.
    pub(crate) fn device_for(self, window: &Arc<Window>) -> Option<Gpu> {
        match &self.started {
            Started::Nothing => {
                let _ = window;
                None
            }
            #[cfg(gl_painter)]
            Started::Gl(display) => {
                let display = display.recv().ok()?.ok()?;
                Gl::with_display(display, window).ok().map(Gpu::Gl)
            }
            #[cfg(wgpu_painter)]
            Started::Wgpu { instance, setup } => {
                let instance = instance.recv().ok()?;
                let surface = instance.create_surface(Arc::clone(window)).ok()?;
                let adapter =
                    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: setup.power_preference,
                        force_fallback_adapter: false,
                        compatible_surface: Some(&surface),
                        apply_limit_buckets: false,
                    }));
                // The painter makes the window's own surface.
                drop(surface);
                let adapter = adapter.ok()?;
                let descriptor = (setup.device_descriptor)(&adapter);
                let (device, queue) =
                    pollster::block_on(adapter.request_device(&descriptor)).ok()?;
                Some(Gpu::Wgpu {
                    instance,
                    adapter,
                    device,
                    queue,
                })
            }
        }
    }
}

/// Runs `start` on the thread the graphics drivers are started on.
#[cfg(any(gl_painter, wgpu_painter))]
fn spawn(start: impl FnOnce() + Send + 'static) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("ljos-gpu".into())
        .spawn(start)
        .ok()
}

/// How a wgpu device is asked for: every backend wgpu was built with (or
/// those `WGPU_BACKEND` names), on the window system's display.
#[cfg(wgpu_painter)]
fn create_new(display: OwnedDisplayHandle) -> WgpuSetupCreateNew {
    let mut new = WgpuSetupCreateNew::from_display_handle(display);
    // A debug build turns wgpu's validation on, and on GL that hands
    // EGL a debug callback which wgpu-hal 30.0.1 lets read a null
    // command name: Mesa reports a failed eglInitialize through it
    // and the process segfaults as it starts. WGPU_VALIDATION=1
    // still asks for it.
    if std::env::var_os("WGPU_VALIDATION").is_none() {
        new.instance_descriptor
            .flags
            .remove(wgpu::InstanceFlags::VALIDATION);
    }
    // 3D views time their drawing where the device can do it without
    // waiting, and outline a wireframe's triangles where it can; what
    // egui-wgpu asks for otherwise stays as it is.
    #[cfg(feature = "quick3d")]
    {
        let asked = std::sync::Arc::clone(&new.device_descriptor);
        new.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut d = asked(adapter);
            d.required_features |=
                ljos_3d::timing_features(adapter) | ljos_3d::wireframe_features(adapter);
            d.required_limits.max_inter_stage_shader_variables = ljos_3d::varying_limit(adapter);
            d
        });
    }
    new
}

/// Gives `painter` the window `window`, making the painter (and with the
/// first, the device) if there is none yet. `Ok(Some(refused))`: GL was
/// asked for and could not be had, what draws this window instead is
/// [`Built::where_gl_fails`]'s, and what the next ones ask for is
/// [`Built::after`]'s.
pub(crate) fn attach(
    painter: &mut Option<Painter>,
    ctx: &egui::Context,
    gpu: &mut Option<Gpu>,
    display: OwnedDisplayHandle,
    window: &Arc<Window>,
    choice: Choice,
) -> Result<Option<GlRefused>, PainterError> {
    if let Some(painter) = painter {
        return painter.set_window(window).map(|()| None);
    }
    #[cfg_attr(not(gl_painter), allow(unused_mut))]
    let mut refused = None;
    #[cfg(gl_painter)]
    {
        let gl = match gpu {
            _ if choice == Choice::Cpu => None,
            Some(Gpu::Gl(gl)) => Some(Ok(std::rc::Rc::clone(gl))),
            None if choice == Choice::Gl => Some(
                gl::Display::start(&display)
                    .map_err(GlRefused::everywhere)
                    .and_then(|display| Gl::with_display(display, window).map_err(GlRefused::here)),
            ),
            _ => None,
        };
        if let Some(gl) = gl {
            let made = gl.and_then(|gl| {
                let mut painter = GlPainter::new(gl).map_err(GlRefused::here)?;
                painter.set_window(window).map_err(GlRefused::here)?;
                Ok(painter)
            });
            match made {
                Ok(made) => {
                    let made = Painter::Gl(made);
                    if gpu.is_none() {
                        *gpu = Gpu::of(&made);
                    }
                    *painter = Some(made);
                    return Ok(None);
                }
                // Drawn by wgpu, on a device of its own where the other
                // windows have GL's, or by the processor.
                Err(e) => refused = Some(e),
            }
        }
    }
    #[cfg(wgpu_painter)]
    if choice != Choice::Cpu {
        let mut made = Painter::Wgpu(wgpu_painter(ctx, gpu.as_ref(), display));
        made.set_window(window)?;
        if gpu.is_none() {
            *gpu = Gpu::of(&made);
        }
        *painter = Some(made);
        return Ok(refused);
    }
    // Only a GPU's painter is made for a context, on a shared device.
    let _ = (ctx, gpu, choice);
    let mut made = Painter::Cpu(Box::new(CpuPainter::new(display)));
    made.set_window(window)?;
    *painter = Some(made);
    Ok(refused)
}

#[cfg(wgpu_painter)]
thread_local! {
    /// Whether egui-wgpu's last paint on this thread got no surface
    /// texture, and so presented nothing. Windows are painted on the UI
    /// thread, one at a time, and the painter asks inside the paint.
    static WGPU_DROPPED: Cell<bool> = const { Cell::new(false) };
}

/// A wgpu painter for the windows of `ctx`. The first one (`gpu` is
/// `None`) picks the device when it is given its window.
#[cfg(wgpu_painter)]
fn wgpu_painter(
    ctx: &egui::Context,
    gpu: Option<&Gpu>,
    display: OwnedDisplayHandle,
) -> egui_wgpu::winit::Painter {
    let wgpu_setup = match gpu {
        Some(Gpu::Wgpu {
            instance,
            adapter,
            device,
            queue,
        }) => WgpuSetup::Existing(WgpuSetupExisting {
            instance: instance.clone(),
            adapter: adapter.clone(),
            device: device.clone(),
            queue: queue.clone(),
        }),
        _ => WgpuSetup::CreateNew(create_new(display)),
    };
    let act_on = WgpuConfiguration::default().on_surface_status;
    let config = WgpuConfiguration {
        // egui-wgpu draws no frame when the surface gives it no texture,
        // and says nothing of it but to this.
        on_surface_status: Arc::new(move |status| {
            WGPU_DROPPED.set(true);
            act_on(status)
        }),
        surface: SurfaceConfig {
            // ARCHITECTURE.md §7.2 step 12: a frame waits for the display
            // and none is torn or dropped. It is also what keeps a window
            // that animates from drawing more often than it is shown.
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: Some(2),
        },
        wgpu_setup,
    };
    let options = RendererOptions {
        // B0 antialiases its own edges (feathering).
        msaa_samples: 1,
        dithering: DITHER,
        ..RendererOptions::default()
    };
    // A surface that can be seen through, for every window: whether a
    // window is, is said when the window is opened (and an opaque one
    // clears to an opaque colour), while the painter outlives it.
    let see_through = true;
    pollster::block_on(egui_wgpu::winit::Painter::new(
        ctx.clone(),
        config,
        see_through,
        options,
    ))
}

/// An open platform window and what egui needs to be shown in it.
pub(crate) struct Surface {
    pub(crate) id: WindowId,
    pub(crate) window: Arc<Window>,
    /// egui's side of the window: input, the input method and the
    /// clipboard.
    pub(crate) state: egui_winit::State,
    /// What an assistive technology talks to; told every window event
    /// before egui is.
    pub(crate) accesskit: accesskit_winit::Adapter,
    pub(crate) info: egui::ViewportInfo,
    /// Opened unseen; shown once there is a picture in it.
    pub(crate) shown: bool,
    /// The size in physical pixels the painter was last told.
    px: Option<[u32; 2]>,
}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Surface")
            .field("id", &self.id)
            .field("shown", &self.shown)
            .finish_non_exhaustive()
    }
}

impl Surface {
    pub(crate) fn new(
        id: WindowId,
        window: Arc<Window>,
        state: egui_winit::State,
        accesskit: accesskit_winit::Adapter,
    ) -> Self {
        Self {
            id,
            window,
            state,
            accesskit,
            info: egui::ViewportInfo::default(),
            shown: false,
            px: None,
        }
    }

    /// The window's size in points of `ctx`, and whether its size in
    /// pixels is another than the painter knew, which the painter is then
    /// told. `None` while the window has no area (minimized on some
    /// platforms).
    pub(crate) fn fit(
        &mut self,
        ctx: &egui::Context,
        painter: &mut Painter,
    ) -> Option<([f64; 2], bool)> {
        let px = self.window.inner_size();
        let (w, h) = sides(px)?;
        let resized = self.px != Some([px.width, px.height]);
        if resized {
            self.px = Some([px.width, px.height]);
            painter.resized(w, h);
        }
        let ppp = f64::from(egui_winit::pixels_per_point(ctx, &self.window));
        Some((
            [f64::from(px.width) / ppp, f64::from(px.height) / ppp],
            resized,
        ))
    }

    /// The window's size in physical pixels its painter was last told,
    /// none before it is.
    pub(crate) fn px(&self) -> [u32; 2] {
        self.px.unwrap_or_default()
    }

    /// How the platform shows the window now; `known` is how the shell
    /// last knew it to be.
    pub(crate) fn shown_as(&self, known: Option<WindowState>) -> WindowState {
        if self.window.fullscreen().is_some() {
            WindowState::FullScreen
        } else if self.window.is_minimized() == Some(true) {
            WindowState::Minimized
        } else if maximized(
            cfg!(target_os = "macos")
                && !(self.window.is_decorated() && self.window.is_resizable()),
            known,
            || self.window.is_maximized(),
        ) {
            WindowState::Maximized
        } else {
            WindowState::Normal
        }
    }
}

/// Whether a window is maximized. AppKit answers only for a window with a
/// title bar that can be resized, so winit gives any other window that
/// title bar alone for the question and takes it away again; the change
/// ends its user's drag of an edge after its first step and cuts the
/// window to the screen's visible frame (#133), and of a frameless
/// window's hidden title bar (#140) it shows the bar for the moment.
/// Such a window has no zoom button: it is maximized when the
/// application asked, and the platform is not asked.
fn maximized(unzoomable_mac: bool, known: Option<WindowState>, ask: impl FnOnce() -> bool) -> bool {
    if unzoomable_mac {
        known == Some(WindowState::Maximized)
    } else {
        ask()
    }
}

/// Drops from `pending` the pictures that were made and thrown away
/// again before any window could be given them. A window that is not on
/// the screen keeps what it would have to upload; without this an
/// application that never shows it would keep everything it ever drew.
pub(crate) fn forget_freed(pending: &mut egui::TexturesDelta) {
    if pending.free.is_empty() {
        return;
    }
    let free = &pending.free;
    // The frees stay: the painter may hold an earlier upload of them.
    pending.set.retain(|id, _| !free.contains(id));
}

/// Hands the pictures `pending` sets to the GPU, the first thing
/// egui-wgpu's paint would do, so that it is timed apart from the
/// drawing; the paint then finds nothing left to upload. A frame with no
/// new picture costs nothing here.
#[cfg(wgpu_painter)]
fn wgpu_upload(
    painter: &egui_wgpu::winit::Painter,
    pending: &mut egui::TexturesDelta,
) -> Option<std::time::Duration> {
    if pending.set.is_empty() {
        return None;
    }
    let state = painter.render_state()?;
    let started = std::time::Instant::now();
    let mut renderer = state.renderer.write();
    for (id, deltas) in pending.set.drain() {
        for delta in deltas {
            renderer.update_texture(&state.device, &state.queue, id, &delta);
        }
    }
    Some(started.elapsed())
}

/// Gives the GPU memory of what `pending` frees back now, for a window
/// that is not on the screen: its next picture may be far off, and a
/// trimmed view frees most of what it drew (ARCHITECTURE §8.5).
pub(crate) fn free_now(painter: Option<&mut Painter>, pending: &mut egui::TexturesDelta) {
    if pending.free.is_empty() {
        return;
    }
    match painter {
        #[cfg(wgpu_painter)]
        Some(Painter::Wgpu(painter)) => {
            let Some(state) = painter.render_state() else {
                return;
            };
            let mut renderer = state.renderer.write();
            for id in std::mem::take(&mut pending.free) {
                renderer.free_texture(&id);
            }
        }
        #[cfg(gl_painter)]
        Some(Painter::Gl(painter)) => painter.free(pending),
        Some(Painter::Cpu(_)) => pending.free.clear(),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use egui::epaint::ImageDelta;
    use egui::{ColorImage, TextureId, TextureOptions};

    use super::*;

    const BOTH: Built = Built {
        gl: true,
        wgpu: true,
    };
    /// As an ordinary program on Linux is built.
    const GL: Built = Built {
        gl: true,
        wgpu: false,
    };
    /// As every program is built where there is no EGL.
    const WGPU: Built = Built {
        gl: false,
        wgpu: true,
    };
    const NEITHER: Built = Built {
        gl: false,
        wgpu: false,
    };

    fn choice(value: Option<&str>, on_processor: bool, built: Built) -> Choice {
        Chosen::from_env(value, on_processor, built, || false).choice
    }

    #[test]
    fn a_program_draws_with_the_first_painter_it_was_built_with() {
        for (built, default) in [
            (BOTH, Choice::Gl),
            (GL, Choice::Gl),
            (WGPU, Choice::Wgpu),
            (NEITHER, Choice::Cpu),
        ] {
            assert_eq!(choice(None, false, built), default, "{built:?}");
            assert_eq!(choice(Some(""), false, built), default, "{built:?}");
            assert_eq!(choice(Some("vulkan"), false, built), default, "{built:?}");
            assert_eq!(choice(Some("cpu"), false, built), Choice::Cpu, "{built:?}");
        }
        assert_eq!(choice(Some("wgpu"), false, BOTH), Choice::Wgpu);
        assert_eq!(choice(Some(" WGPU "), false, BOTH), Choice::Wgpu);
        assert_eq!(choice(Some("gl"), false, BOTH), Choice::Gl);
    }

    #[test]
    fn a_painter_asked_for_and_not_built_is_said_and_the_default_draws() {
        for (value, on_processor, built, draws, said) in [
            (
                "wgpu",
                false,
                GL,
                Choice::Gl,
                "LJOS_PAINTER=wgpu: this program is built without that painter \
                 (the shell's `wgpu` feature, for a platform that has it); GL draws",
            ),
            (
                "gl",
                false,
                WGPU,
                Choice::Wgpu,
                "LJOS_PAINTER=gl: this program is built without that painter \
                 (the shell's `gl` feature, for a platform that has it); wgpu draws",
            ),
            (
                "wgpu",
                true,
                GL,
                Choice::Cpu,
                "LJOS_PAINTER=wgpu: this program is built without that painter \
                 (the shell's `wgpu` feature, for a platform that has it); the processor draws",
            ),
        ] {
            let chosen = Chosen::from_env(Some(value), on_processor, built, || false);
            assert_eq!(chosen.choice, draws, "{value}, {built:?}");
            assert_eq!(chosen.not_built_said().as_deref(), Some(said));
        }
        for value in [None, Some("vulkan"), Some("cpu"), Some("gl")] {
            let chosen = Chosen::from_env(value, false, GL, || false);
            assert_eq!(chosen.not_built_said(), None, "{value:?}");
        }
    }

    #[test]
    fn where_gl_cannot_be_had_the_processor_draws_a_program_without_wgpu() {
        assert_eq!(BOTH.where_gl_fails(), Choice::Wgpu);
        assert_eq!(GL.where_gl_fails(), Choice::Cpu);
    }

    /// Each window that asked for GL and was refused it, in turn: what the
    /// next one asks for.
    #[test]
    fn a_window_refused_gl_leaves_the_others_theirs() {
        let refused = |everywhere| GlRefused {
            why: "EGL has no config for the window".into(),
            everywhere,
        };
        assert_eq!(GL.after(&refused(false), Choice::Gl), Choice::Gl);
        // EGL that does not start is not started again for every window.
        assert_eq!(GL.after(&refused(true), Choice::Gl), Choice::Cpu);
        // With wgpu the first window's device tells the next ones.
        for everywhere in [false, true] {
            assert_eq!(BOTH.after(&refused(everywhere), Choice::Gl), Choice::Gl);
        }
    }

    #[test]
    fn a_window_without_an_area_has_no_surface_to_draw_on() {
        let side = |s| NonZeroU32::new(s).unwrap();
        assert_eq!(
            sides(PhysicalSize::new(640, 480)),
            Some((side(640), side(480)))
        );
        assert_eq!(sides(PhysicalSize::new(0, 480)), None);
        assert_eq!(sides(PhysicalSize::new(640, 0)), None);
    }

    #[test]
    fn an_application_drawn_on_the_processor_can_be_drawn_otherwise() {
        assert_eq!(choice(None, true, BOTH), Choice::Cpu);
        assert_eq!(choice(Some("vulkan"), true, BOTH), Choice::Cpu);
        assert_eq!(choice(Some("gl"), true, BOTH), Choice::Gl);
        assert_eq!(choice(Some("wgpu"), true, BOTH), Choice::Wgpu);
    }

    #[test]
    fn where_egl_draws_in_software_the_shell_chooses_the_processor() {
        let software = |value, on_processor, built| {
            let mut asked = false;
            let chosen = Chosen::from_env(value, on_processor, built, || {
                asked = true;
                true
            });
            (chosen.choice, chosen.automatic, asked)
        };
        assert_eq!(software(None, false, BOTH), (Choice::Cpu, true, true));
        assert_eq!(software(None, false, GL), (Choice::Cpu, true, true));
        // Without GL there is no EGL to ask.
        assert_eq!(software(None, false, WGPU), (Choice::Wgpu, false, false));
        assert_eq!(software(None, false, NEITHER), (Choice::Cpu, false, false));
        // The user's choice wins, and the system is not asked.
        for (value, on_processor, want) in [
            (Some("gl"), false, Choice::Gl),
            (Some("wgpu"), false, Choice::Wgpu),
            (Some("cpu"), false, Choice::Cpu),
            (None, true, Choice::Cpu),
        ] {
            assert_eq!(software(value, on_processor, BOTH), (want, false, false));
        }
    }

    #[test]
    fn a_mac_window_without_a_resizable_title_bar_is_not_asked_whether_it_is_maximized() {
        let asked = std::cell::Cell::new(false);
        let ask = || {
            asked.set(true);
            true
        };
        assert!(!maximized(true, Some(WindowState::Normal), ask));
        assert!(maximized(true, Some(WindowState::Maximized), ask));
        assert!(!maximized(true, None, ask));
        assert!(!asked.get());
        assert!(maximized(false, Some(WindowState::Normal), ask));
        assert!(asked.get());
    }

    fn picture() -> ImageDelta {
        ImageDelta::full(
            ColorImage::filled([1, 1], egui::Color32::WHITE),
            TextureOptions::LINEAR,
        )
    }

    #[test]
    fn a_picture_thrown_away_before_it_was_shown_is_not_kept() {
        let mut pending = egui::TexturesDelta::default();
        pending.push(TextureId::Managed(1), picture());
        pending.push(TextureId::Managed(2), picture());
        pending.free(TextureId::Managed(1));
        forget_freed(&mut pending);
        let kept: Vec<_> = pending.set.keys().copied().collect();
        assert_eq!(kept, vec![TextureId::Managed(2)]);
        assert!(
            pending.free.contains(&TextureId::Managed(1)),
            "the painter may have an earlier upload to drop"
        );
        pending.clear();
    }

    #[cfg(wgpu_painter)]
    #[test]
    fn a_wgpu_window_whose_picture_did_not_change_is_not_presented_again() {
        let mut pending = egui::TexturesDelta::default();
        let frame = whole_frame(Change::None, &pending);
        assert_eq!(frame, Frame::Nothing);
        assert!(
            !wgpu_presents(&frame),
            "egui-wgpu would show only the clear colour"
        );

        pending.push(TextureId::Managed(1), picture());
        let frame = whole_frame(Change::None, &pending);
        assert!(wgpu_presents(&frame), "a picture waits to be uploaded");
        pending.clear();
    }

    #[test]
    fn pictures_still_in_use_are_all_kept() {
        let mut pending = egui::TexturesDelta::default();
        pending.push(TextureId::Managed(1), picture());
        forget_freed(&mut pending);
        assert_eq!(pending.set.len(), 1);
        pending.clear();
    }
}
