//! The desktop shell: its own loop on `ljos_host` with egui-winit, and
//! egui's GL painter on EGL, egui-wgpu where that cannot be had, or the
//! processor (ARCHITECTURE.md §7.3; the features `gl` and `wgpu` say which
//! a program has beside the processor), one [`Engine`] with QtQuick
//! registered, a platform window for the root and one for every QML
//! `Window` that is shown, and the UI inbox through which other threads
//! talk to the Engine (§7.2 step 1; principle: threads talk to the Engine
//! through `UiHandle` only).
//!
//! The loop sleeps until something asks for a pass: input, a timer, an
//! animation, a message or dirty state. The shell owns each window's
//! surface (presented with vsync), and its AccessKit adapter, into whose
//! tree of egui the scene's own tree is grafted (§14).
//!
//! ```no_run
//! use ljos_shell::{ShellConfig, run};
//! # fn build(_: &ljos_engine::Engine) -> ljos_engine::ObjectId { unimplemented!() }
//! run::<()>(ShellConfig::new("Hello"), |setup| Ok(build(setup.engine()))).unwrap();
//! ```

// Android has no native thread locals, and std's fallback for them turns a
// `const { }` initialiser into the same lazy function as any other, which
// this lint then reports. Every initialiser here is checked on Linux.
#![cfg_attr(
    target_os = "android",
    allow(
        clippy::missing_const_for_thread_local,
        reason = "a false report where thread locals are not native"
    )
)]

#[cfg(feature = "dev")]
mod dev;
#[cfg(feature = "dev")]
pub use ljos_dev::Overlay;
#[cfg(feature = "user-qml")]
pub use ljos_dev::{ReloadStats, Report};
#[cfg(feature = "dev")]
mod tools;
#[cfg(feature = "user-qml-module")]
mod user;
#[cfg(feature = "user-qml")]
pub use ljos_dev::UserSession;
/// The global allocator that lets the inspector tell what Rust code
/// holds from what C libraries do.
#[cfg(feature = "mcp")]
pub use ljos_dev::mcp::CountingAlloc;
#[cfg(feature = "dev")]
pub use ljos_dev::{TopRow, TopView};
#[cfg(feature = "user-qml-module")]
pub use ljos_engine::UserQml;
#[cfg(feature = "mcp")]
pub use tools::{InspectorAccess, InspectorAddress, InspectorOptions};

mod a11y_send;
#[cfg(all(feature = "android", target_os = "android"))]
pub mod android;
#[cfg(all(feature = "android", target_os = "android"))]
mod android_a11y;
#[cfg(target_os = "macos")]
mod appkit_drag;
#[cfg(target_os = "macos")]
mod appkit_drag_out;
#[cfg(target_os = "macos")]
mod appkit_menu;
#[cfg(target_os = "macos")]
mod appkit_toolbar;
mod back_told;
#[cfg(wgpu_painter)]
mod backdrop_wgpu;
mod badge;
mod color_space;
mod cpu;
mod desktop;
mod desktop_font;
mod drags;
#[cfg(target_os = "linux")]
mod drivers;
mod exit;
#[cfg(gl_painter)]
mod gl;
#[cfg(gl_painter)]
mod gl_backdrop;
#[cfg(gl_painter)]
mod gl_blend;
#[cfg(gl_painter)]
mod gl_mesh;
#[cfg(all(gl_painter, feature = "quick3d"))]
mod gl_scene3d;
#[cfg(gl_painter)]
mod gl_shader;
#[cfg(gl_painter)]
mod gl_text;
mod instance;
// The Android shell's; built wherever wgpu is, so that its tests run on any
// host.
#[cfg(wgpu_painter)]
#[cfg_attr(not(all(feature = "android", target_os = "android")), allow(dead_code))]
mod gpu_flags;
mod headless;
#[cfg(target_os = "macos")]
mod layer_color_space;
mod native_drag;
mod network;
mod platform;
mod present;
mod pressure;
mod repaint;
mod roots;
#[cfg(feature = "quick3d")]
mod scene3d;
mod screen_reader;
mod settings;
mod soft_keyboard;
#[cfg(gl_painter)]
mod software;
mod streams;
mod surface;
mod system_fonts;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod system_icons;
#[cfg(all(test, target_os = "linux"))]
mod test_bus;
// The Android shell's; built everywhere so that its tests run on any host.
#[cfg_attr(not(all(feature = "android", target_os = "android")), allow(dead_code))]
mod wake;
mod wayland_drag;
#[cfg(target_os = "windows")]
mod win32_drag;
#[cfg(target_os = "windows")]
mod win32_drag_out;
mod window_spec;
mod x11_drag;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub use color_space::ColorSpace;
pub use exit::Exit;
use ljos_egui::{LjosView, ViewError};
use ljos_engine::{Color, Engine, ObjectId, TurnCause};
use ljos_quick::TimerHook;
use ljos_runtime::{
    BatchPolicy, BatchSender, Clock, Drain, DrainBudget, DrainReport, UiHandle, UiInbox,
};

/// Window and pipeline settings. A root that is a `Window` (or an
/// `ApplicationWindow`) says its own title, size, limits and colour; what
/// is here is for a root that is a plain item, and for the title and the
/// size such a window leaves unsaid.
#[derive(Clone, Debug)]
pub struct ShellConfig {
    pub title: String,
    /// Initial inner size in logical pixels.
    pub size: [f32; 2],
    /// A root that is a plain item opens a window of its own width and
    /// height, as `qml6` does; `size` is for a side it leaves at 0.
    pub root_sized: bool,
    pub min_size: Option<[f32; 2]>,
    /// Painted behind a root that is a plain item (QQuickWindow's default
    /// is white). A root `Window` paints its own `color`.
    pub background: Color,
    /// Bound on queued messages; a full inbox pushes back on senders.
    pub inbox_capacity: usize,
    /// How much of a frame the inbox drain may take; the rest waits for the
    /// next frame (which the inbox requests itself).
    pub drain_budget: DrainBudget,
    /// [`run`] lays text out with the fonts installed on the system, and the
    /// platform's interface font when a `Text` names no family. False keeps
    /// the bundled font only, so text has the same size on every machine.
    ///
    /// Only [`run`] reads this. A host that builds a [`ShellApp`] itself
    /// keeps the text engine its thread already has (bundled fonts, unless
    /// it called [`ljos_quick::set_text_engine`]).
    pub system_fonts: bool,
    /// [`run`] starts the application in the system's locale and UI
    /// language, as the environment's locale categories name them
    /// (`LC_ALL`, `LC_MESSAGES`, `LC_NUMERIC`, `LC_TIME`, `LC_COLLATE`,
    /// `LANG`, `LANGUAGE`), before anything of the application runs, so
    /// that the application's own choice comes after it and wins. False
    /// keeps the engine's `en_US`, the same on every machine.
    pub system_locale: bool,
    /// [`run`] shows its windows through X11 rather than Wayland where the
    /// session has both (XWayland), for a compositor that gives the shell
    /// no drags from other applications. False keeps Wayland where there
    /// is one.
    /// The environment's `LJOS_PREFER_X11` (`1` or `0`) overrides it, for
    /// the user to choose either way. A program built without the `x11`
    /// feature has Wayland alone, and logs that it does.
    pub prefer_x11: bool,
    /// [`run`] draws its windows on the processor, into memory it shares
    /// with the window system (`wl_shm`, X11's MIT-SHM), with no graphics
    /// driver: the reference renderer draws what changed. A `ShaderEffect`'s
    /// own program and what egui draws (the inspector) are left out, and
    /// the log says so once. False draws with GL, or wgpu where there is
    /// no GL, or on the processor in a program built without wgpu (the
    /// features `gl` and `wgpu`); where EGL would offer only a software rasteriser and the
    /// background is opaque, the shell draws on the processor itself, and
    /// goes to GL as soon as a window shows what it leaves out. The
    /// environment's `LJOS_PAINTER` (`cpu`, `gl` or `wgpu`) overrides it.
    pub drawn_on_processor: bool,
    /// The colour space every window says its pixels are in: sRGB, which
    /// QML colours are written in, unless the application chooses
    /// otherwise, such as [`ColorSpace::Untagged`] to look as a Qt Quick
    /// application does on a wide-gamut display. The environment's
    /// `LJOS_COLOR_SPACE` (`srgb` or `untagged`) overrides it.
    pub color_space: ColorSpace,
    /// Links the application is opened at (`demo://users/3`), given to
    /// the application's own handler ([`Setup::on_open_url`]) or else the
    /// router that takes each once the root is made, as a link the system
    /// opens later is (ARCHITECTURE.md §10.4). One neither takes is
    /// logged.
    pub open_urls: Vec<String>,
    /// The name of the application's desktop entry (`org.example.Notes`)
    /// when it runs as one instance: on Linux the first process owns that
    /// name on the session bus, and a later one hands its
    /// [`ShellConfig::open_urls`] to the first and returns from [`run`]
    /// without opening a window (`src/instance.rs`). `None` runs every
    /// process on its own. [`run_headless`] ignores it.
    pub single_instance: Option<String>,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            title: "Ljós".to_owned(),
            size: [800.0, 600.0],
            root_sized: false,
            min_size: None,
            background: Color::WHITE,
            inbox_capacity: 1024,
            drain_budget: DrainBudget::time(Duration::from_millis(4)),
            system_fonts: true,
            system_locale: true,
            prefer_x11: false,
            drawn_on_processor: false,
            color_space: ColorSpace::Srgb,
            open_urls: Vec::new(),
            single_instance: None,
        }
    }
}

impl ShellConfig {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.size = [width, height];
        self
    }

    /// See [`ShellConfig::root_sized`].
    pub fn root_sized(mut self) -> Self {
        self.root_sized = true;
        self
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    /// See [`ShellConfig::prefer_x11`].
    pub fn prefer_x11(mut self) -> Self {
        self.prefer_x11 = true;
        self
    }

    /// See [`ShellConfig::drawn_on_processor`].
    pub fn drawn_on_processor(mut self) -> Self {
        self.drawn_on_processor = true;
        self
    }

    /// See [`ShellConfig::color_space`].
    pub fn with_color_space(mut self, space: ColorSpace) -> Self {
        self.color_space = space;
        self
    }

    /// See [`ShellConfig::open_urls`].
    pub fn opened_at(mut self, urls: impl IntoIterator<Item = String>) -> Self {
        self.open_urls.extend(urls);
        self
    }

    /// See [`ShellConfig::single_instance`].
    pub fn single_instance(mut self, desktop_entry: impl Into<String>) -> Self {
        self.single_instance = Some(desktop_entry.into());
        self
    }
}

/// A link from outside goes to the application's own handler, if it took
/// it, or else to the router that takes it; one neither takes is another
/// application's, and the log says so. One that comes before any router
/// waits for the first, which logs it if it does not take it.
pub(crate) fn open_url(engine: &ljos_engine::Engine, url: &str) {
    if ljos_quick::deliver_url(engine, url) == ljos_quick::Delivery::NotTaken {
        engine.log(
            ljos_engine::LogLevel::Warning,
            "ljos.router",
            format!("no router takes {url}"),
        );
    }
}

/// What a setup closure may fail with.
pub type SetupError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    #[error("window: {0}")]
    Window(#[from] ljos_host::HostError),
    /// No surface to draw the first window into.
    #[error("graphics: {0}")]
    Painter(#[from] PainterError),
    #[error("setup: {0}")]
    Setup(SetupError),
    #[error(transparent)]
    View(#[from] ViewError),
    /// Another instance owns the application's name
    /// ([`ShellConfig::single_instance`]) and did not take this process's
    /// links, so no second window is opened.
    #[error("single instance: {0}")]
    Instance(String),
}

/// Why a window has no painter: what its painter said when it was given
/// the window.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PainterError {
    /// A GPU painter (wgpu, or GL where the platform has EGL) cannot draw
    /// into the window.
    #[error("{0}")]
    Gpu(String),
    /// The CPU painter cannot reach the window's pixel buffer.
    #[error("{0}")]
    Cpu(String),
}

type MessageHandler<M> = Box<dyn FnMut(&Engine, M)>;

/// Handed to the setup closure: the Engine to build the root in, the
/// thread-safe handle for posting messages, and hooks.
pub struct Setup<'a, M> {
    engine: &'a Rc<Engine>,
    handle: UiHandle<M>,
    clock: Arc<dyn Clock>,
    on_message: Option<MessageHandler<M>>,
    message_kinds: Option<fn(&M) -> &'static str>,
    streams: streams::Streams,
    timer_hook: Option<TimerHook>,
    #[cfg(feature = "dev")]
    dev: dev::DevSetup,
    #[cfg(feature = "dev")]
    tools: tools::ToolSetup,
    #[cfg(feature = "user-qml-module")]
    user: user::UserSetup,
}

impl<M> Setup<'_, M> {
    /// QtQuick is already registered.
    pub fn engine(&self) -> &Rc<Engine> {
        self.engine
    }

    /// Clone this into worker threads; every `send` wakes the UI.
    pub fn handle(&self) -> UiHandle<M> {
        self.handle.clone()
    }

    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// The font families the windows will lay text out with, sorted:
    /// under [`run`] the [`ShellConfig::system_fonts`] choice is already
    /// applied, so a family picked from here is one the text will use.
    /// A host that builds a [`ShellApp`] itself gets its thread's text
    /// engine (see [`ljos_quick::font_families`]).
    pub fn font_families(&self) -> Vec<String> {
        ljos_quick::font_families()
    }

    /// Runs on the UI thread for every message, at the start of a frame.
    /// Each message is a turn of its own ([`Engine::turn`]): a panic in
    /// the handler reaches the engine's fault handler and the next
    /// message is still handled.
    pub fn on_message(&mut self, f: impl FnMut(&Engine, M) + 'static) {
        self.on_message = Some(Box::new(f));
    }

    /// Makes a side stream (ARCHITECTURE.md §3.3): a bounded queue of
    /// `T` beside the application's inbox, for a thread that feeds the UI
    /// many small items (folder events, a child process's output, the
    /// deltas of a stream). It wakes the UI as the inbox does, and each
    /// frame the items queued are handed to its [`Setup::on_batch`]
    /// handler together, in one turn, after the inbox's messages and out
    /// of the same [`ShellConfig::drain_budget`] count. `capacity` is
    /// fixed; when full, `policy` says what gives way. Clone the sender
    /// into the threads that feed it; it never blocks. An observer lists
    /// the stream by `name`, as a mailbox of kind `batch`.
    pub fn batch<T: Send + 'static>(
        &mut self,
        name: &'static str,
        capacity: usize,
        policy: BatchPolicy<T>,
    ) -> BatchSender<T>
    where
        M: Send + 'static,
    {
        let (batch, sender) = self.handle.batch(name, capacity, policy);
        self.streams.add(batch);
        sender
    }

    /// Runs on the UI thread for the items `sender`'s stream queued, at
    /// the start of a frame: one turn ([`Engine::turn`]) for the whole run,
    /// in the order they were sent. Items the handler does not take from
    /// the [`Drain`] are dropped. A stream without a handler drops its
    /// items, with a warning.
    ///
    /// # Panics
    ///
    /// When `sender` was not made by this setup's [`Setup::batch`].
    pub fn on_batch<T: Send + 'static>(
        &mut self,
        sender: &BatchSender<T>,
        f: impl FnMut(&Engine, Drain<'_, T>) + 'static,
    ) {
        let Some(stream) = self.streams.find(sender) else {
            panic!(
                "Setup::on_batch: the stream {:?} was not made by this setup's Setup::batch",
                sender.name()
            );
        };
        stream.handler = Some(Box::new(f));
    }

    /// Names each message's kind (its variant, never what it carries),
    /// for an observer of the `application` mailbox and for a turn that
    /// runs long: the warning then says which message it was.
    pub fn name_messages(&mut self, kind_of: fn(&M) -> &'static str) {
        self.message_kinds = Some(kind_of);
    }

    /// Installs an application-wide key filter: `filter` sees every key
    /// event a window is given (presses, auto-repeats, releases) before
    /// its shortcuts and focused item, with the window's root, and true
    /// keeps it. See [`ljos_quick::keys::add_key_filter`].
    pub fn add_key_filter(
        &mut self,
        filter: impl Fn(&Engine, ObjectId, &ljos_quick::KeyEvent) -> bool + 'static,
    ) -> ljos_quick::keys::KeyFilterId {
        ljos_quick::keys::add_key_filter(self.engine, filter)
    }

    /// Gives every link the system opens the application at to `handler`
    /// before any QML `Router`, on the UI thread: true takes the link,
    /// false lets it go on to the routers. The links in
    /// [`ShellConfig::open_urls`] come too, once the root is made, and so
    /// does each link the platform brings later. See
    /// [`ljos_quick::set_link_handler`].
    pub fn on_open_url(&mut self, handler: impl Fn(&Engine, &str) -> bool + 'static) {
        ljos_quick::set_link_handler(self.engine, handler);
    }

    /// See [`ljos_quick::TimerHook`]; times come from [`Setup::clock`].
    pub fn set_timer_hook(&mut self, hook: TimerHook) {
        self.timer_hook = Some(hook);
    }
}

impl<M> std::fmt::Debug for Setup<'_, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("on_message", &self.on_message.is_some())
            .field("streams", &self.streams.len())
            .field("timer_hook", &self.timer_hook.is_some())
            .finish_non_exhaustive()
    }
}

/// What [`run`] shows: the Engine, the view of its root, the inbox and
/// the development tools. Public so that tests and hosts with an egui
/// loop of their own can build one from an `egui::Context` and run its
/// passes ([`ShellApp::begin_pass`], [`ShellApp::show`]); with the feature
/// `eframe` it is an `eframe::App`. Shown that way a QML `Window` is an
/// item of the scene: only [`run`] gives each a platform window.
pub struct ShellApp<M> {
    view: LjosView,
    inbox: UiInbox<M>,
    on_message: Option<MessageHandler<M>>,
    /// The side streams the setup made, drained after the inbox.
    streams: streams::Streams,
    budget: DrainBudget,
    background: egui::Color32,
    /// Whether [`ShellApp::show`] paints the background: not behind a
    /// root that is a window of its own, which paints its `color`.
    backdrop: bool,
    last_drain: DrainReport,
    /// The watched application of a development build.
    #[cfg(feature = "dev")]
    dev: Option<dev::Dev>,
    /// The `top` overlay and the inspector of a development build.
    #[cfg(feature = "dev")]
    tools: tools::Tools,
    /// The files of the application's user over its own.
    #[cfg(feature = "user-qml-module")]
    user: Option<user::User>,
}

impl<M> std::fmt::Debug for ShellApp<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShellApp")
            .field("view", &self.view)
            .field("queued", &self.inbox.len())
            .field("last_drain", &self.last_drain)
            .finish_non_exhaustive()
    }
}

/// What [`run`] and [`run_headless`] add to a [`ShellApp`]: the system's
/// services and, on a display, platform windows.
pub(crate) struct Hosting {
    /// The AccessKit tree of the root's scene, grafted into egui's; `None`
    /// with no window for a screen reader to read.
    pub(crate) tree: Option<egui::accesskit::TreeId>,
    /// Called when a QML `Window` wants something else of its platform
    /// window than it has; `None` where there are no platform windows,
    /// and every `Window` is an item of the scene.
    pub(crate) changed: Option<Box<dyn Fn()>>,
    /// Wakes the loop for the root's window without going through egui,
    /// which the loop's own passes do not answer for
    /// ([`LjosView::set_waker`]).
    pub(crate) wake: ljos_egui::Waker,
    /// Wakes the loop, and not a window, for the platform's answers, which
    /// the loop then runs between passes ([`ShellApp::take_answers`]);
    /// `None` where a pass runs them, and they wake a window.
    pub(crate) answers: Option<Arc<dyn Fn() + Send + Sync>>,
    /// What the host shows on, which `Qt.platform.pluginName` says.
    pub(crate) display: platform::Display,
    /// The displays the host knows of, the primary one first; empty for a
    /// host with none, whose windows have the offscreen platform's one.
    pub(crate) screens: Vec<ljos_controls::ScreenSpec>,
}

impl<M: Send + 'static> ShellApp<M> {
    /// Creates the Engine, registers QtQuick, runs `setup` to build the
    /// root item and wires the inbox to wake `ctx`. `ctx` is given the
    /// bundled font family for what egui itself writes (the dev overlay).
    pub fn new(
        ctx: &egui::Context,
        config: &ShellConfig,
        clock: Arc<dyn Clock>,
        setup: impl FnOnce(&mut Setup<'_, M>) -> Result<ObjectId, SetupError>,
    ) -> Result<Self, ShellError> {
        // eframe is built without its defaults, which leaves egui with no
        // fonts; the shell's own loop gives its contexts the family too.
        ctx.set_fonts(ljos_egui::font_definitions());
        Self::build(ctx, config, clock, setup, None)
    }

    /// As [`ShellApp::new`], for the shell's own loop: every QML `Window`
    /// of the engine is a platform window of `hosting`.
    pub(crate) fn hosted(
        ctx: &egui::Context,
        config: &ShellConfig,
        clock: Arc<dyn Clock>,
        setup: impl FnOnce(&mut Setup<'_, M>) -> Result<ObjectId, SetupError>,
        hosting: Hosting,
    ) -> Result<Self, ShellError> {
        Self::build(ctx, config, clock, setup, Some(hosting))
    }

    fn build(
        ctx: &egui::Context,
        config: &ShellConfig,
        clock: Arc<dyn Clock>,
        setup: impl FnOnce(&mut Setup<'_, M>) -> Result<ObjectId, SetupError>,
        hosting: Option<Hosting>,
    ) -> Result<Self, ShellError> {
        let engine = Rc::new(Engine::new());
        // Without `standard`, the program registers the parts it keeps.
        #[cfg(feature = "standard")]
        {
            ljos_quick::register(&engine);
            ljos_controls::register(&engine);
            ljos_styles::register(&engine);
        }
        // QML compiled while the program runs chooses the platform's own
        // style when the program has it, as Qt does.
        #[cfg(feature = "user-qml")]
        ljos_dev::add_linked_styles(ljos_styles::style_names());
        #[cfg(feature = "media")]
        ljos_media::register(&engine);
        #[cfg(feature = "pdf")]
        ljos_pdf::register(&engine);
        #[cfg(feature = "webengine")]
        ljos_webengine::register(&engine);
        #[cfg(feature = "webrtc")]
        ljos_webrtc::register(&engine);
        // Before `setup`: a window knows from its first moment whether it
        // is an item of a scene or a window of the platform.
        let (tree, waker, changed, display, answers) = match hosting {
            Some(h) => {
                let changed = h.changed.map(|changed| {
                    let changed: Rc<dyn Fn()> = Rc::from(changed);
                    let windows = Rc::clone(&changed);
                    ljos_controls::WindowSystem::of(&engine).set_host(move || windows());
                    changed
                });
                // Before `setup`, as in Qt: what a window reads of its
                // screen as it is made (`Component.onCompleted` sizing it
                // to the display) is the display it will be shown on.
                if !h.screens.is_empty() {
                    ljos_controls::WindowSystem::of(&engine).set_screens(&engine, &h.screens);
                }
                (h.tree, Some(h.wake), changed, Some(h.display), h.answers)
            }
            None => (None, None, None, None, None),
        };
        let wake: Arc<dyn Fn() + Send + Sync> = match &waker {
            Some(waker) => {
                let waker = Arc::clone(waker);
                Arc::new(move || waker(std::time::Duration::ZERO))
            }
            None => {
                let ctx = ctx.clone();
                Arc::new(move || ctx.request_repaint())
            }
        };
        {
            // A root the application asks for is shown before the next
            // frame, and before the platform's windows are made to match.
            let wake = Arc::clone(&wake);
            ljos_quick::roots::RootSwaps::of(&engine).set_wake(move || {
                if let Some(changed) = &changed {
                    changed();
                }
                wake();
            });
        }
        if let Some(display) = display {
            if config.system_locale {
                engine.use_system_locale();
            }
            // As Qt does, before the root: the Material theme and colours
            // the configuration file and its variables name.
            ljos_controls::set_material_defaults(
                &engine,
                ljos_controls::MaterialDefaults::from_environment(),
            );
            // Before `setup` too: a `Settings` reads its file, and a
            // binding may ask `Qt.platform`, while the root is built.
            let wake = answers.unwrap_or_else(|| Arc::clone(&wake));
            platform::install(&engine, display, move || wake());
            // Pictures fill in after the window is drawn, as they do in
            // Qt: their fetches and decodes never hold up a frame.
            ljos_quick::ImageStore::of(&engine).set_start_after_frame(true);
        }
        // A turn that runs long is warned of, and one that never ends is
        // reported while it runs, in a debug build or as the variables say.
        engine.watch_turns_by_default();
        let (inbox, handle) = UiInbox::channel_with_wake(config.inbox_capacity, Arc::clone(&wake));
        let mut s = Setup {
            engine: &engine,
            handle,
            clock: Arc::clone(&clock),
            on_message: None,
            message_kinds: None,
            streams: streams::Streams::default(),
            timer_hook: None,
            #[cfg(feature = "dev")]
            dev: dev::DevSetup::new(Arc::clone(&wake)),
            #[cfg(feature = "dev")]
            tools: {
                let [r, g, b, _] = config.background.to_rgba8();
                tools::ToolSetup::new(Arc::clone(&wake), [r, g, b])
            },
            #[cfg(feature = "user-qml-module")]
            user: user::UserSetup::new(Arc::clone(&wake)),
        };
        let root = setup(&mut s).map_err(ShellError::Setup)?;
        let Setup {
            on_message,
            message_kinds,
            streams,
            timer_hook,
            #[cfg(feature = "dev")]
            dev,
            #[cfg(feature = "dev")]
            tools,
            #[cfg(feature = "user-qml-module")]
            user,
            ..
        } = s;
        // The application's own messages: their kinds are its business,
        // named only if it names them.
        inbox.observe_as("application", message_kinds);
        let mut view = LjosView::new(Rc::clone(&engine), root)?.with_clock(clock);
        ljos_quick::roots::RootSwaps::of(&engine).shows(&engine, None, root);
        if let Some(tree) = tree {
            view = view.with_accessibility_graft(tree);
        }
        if let Some(waker) = waker {
            view.set_waker(waker);
        }
        view.bind_context(ctx);
        if let Some(h) = timer_hook {
            view.set_timer_hook(h);
        }
        let [r, g, b, a] = config.background.to_rgba8();
        Ok(Self {
            view,
            inbox,
            on_message,
            streams,
            budget: config.drain_budget,
            background: egui::Color32::from_rgba_unmultiplied(r, g, b, a),
            backdrop: true,
            last_drain: DrainReport::default(),
            #[cfg(feature = "dev")]
            dev: dev.finish(),
            #[cfg(feature = "dev")]
            tools: tools.finish(),
            #[cfg(feature = "user-qml-module")]
            user: user.finish(root),
        })
    }

    pub fn handle(&self) -> UiHandle<M> {
        self.inbox.handle()
    }

    pub fn view(&self) -> &LjosView {
        &self.view
    }

    /// A build without a watcher hears no saves.
    #[cfg(not(feature = "dev"))]
    pub(crate) fn take_edited(&self) -> bool {
        false
    }

    pub fn view_mut(&mut self) -> &mut LjosView {
        &mut self.view
    }

    pub fn engine(&self) -> &Rc<Engine> {
        self.view.engine()
    }

    /// The application ends, as it asked to or with its last window: it is
    /// told ([`WindowSystem::ending`](ljos_controls::WindowSystem::ending)).
    /// The code it ends with is read before, for what it asks as it is told
    /// comes too late, as in Qt.
    pub(crate) fn end(&self) -> Exit {
        let engine = self.engine();
        let exit = Exit::new(engine.exit_code());
        let root = self.view.scene().root();
        ljos_controls::WindowSystem::of(engine).ending(engine, root.as_slice());
        exit
    }

    /// Runs the platform's answers that arrived since the last pass (a
    /// file read, a download), and the promise jobs they let go on,
    /// between passes. A pass would run them too, but a window's pass
    /// waits for the display: a script that reads one file after another
    /// would read one a frame. What they change asks for a pass as any
    /// change does, at the display's pace. Promise jobs past the time a
    /// run of them may take are left for the next pass.
    pub(crate) fn take_answers(&self) {
        let engine = self.engine();
        let platform = ljos_platform::Platform::of(engine);
        if !platform.has_answers() {
            return;
        }
        platform.deliver(engine);
        if engine.has_due_calls() {
            engine.turn(None, || engine.run_pending_calls());
        }
        // Between turns, as a frame delivers them after its timers.
        engine.deliver_faults();
    }

    /// The most recent inbox drain.
    pub fn last_drain(&self) -> DrainReport {
        self.last_drain
    }

    /// Pipeline step 1: deliver queued messages, then each side stream's
    /// run ([`Setup::batch`]), under one [`DrainBudget`]. The report adds
    /// the streams' items to the inbox's messages. The view's waker is
    /// held because the pass that follows shows whatever the handlers
    /// changed.
    pub fn drain_inbox(&mut self) -> DrainReport {
        let Self {
            view,
            inbox,
            on_message,
            streams,
            budget,
            ..
        } = self;
        let report = view.without_wake(|view| {
            let engine = Rc::clone(view.engine());
            let clock = Arc::clone(view.clock());
            let report = inbox.drain(*budget, &*clock, |m| {
                if let Some(f) = on_message.as_mut() {
                    // One message, one turn: a handler that panics is a
                    // fault of the application, not the end of it, and
                    // the messages after it are still handled.
                    let cause = TurnCause::Message {
                        mailbox: inbox.name().unwrap_or("application"),
                        kind: inbox.kind_of(&m),
                    };
                    engine.turn_for(cause, None, || f(&engine, m));
                }
            });
            if streams.len() == 0 {
                return report;
            }
            let more = streams.drain(&engine, *budget, report.drained, &*clock);
            DrainReport {
                drained: report.drained + more.drained,
                remaining: report.remaining + more.remaining,
                elapsed: report.elapsed + more.elapsed,
            }
        });
        self.last_drain = report;
        report
    }
}

impl<M: Send + 'static> ShellApp<M> {
    /// Pipeline step 1, at the start of a pass and before
    /// [`ShellApp::show`]: the inbox, then what the watcher and the
    /// inspector of a development build brought.
    pub fn begin_pass(&mut self) {
        self.swap_roots();
        #[cfg(feature = "dev")]
        self.begin_tools();
        self.drain_inbox();
        #[cfg(feature = "user-qml-module")]
        self.pump_user();
        #[cfg(feature = "dev")]
        self.pump_dev();
        // A root a reload made may stand for a window, shown in its place
        // before this frame.
        #[cfg(any(feature = "user-qml-module", feature = "dev"))]
        self.swap_roots();
        #[cfg(feature = "dev")]
        self.pump_tools();
    }

    /// The rest of a pass: the scene over all of `ui`, and the overlays
    /// of a development build on top.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if self.backdrop {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, self.background);
        }
        self.view.show(ui);
        #[cfg(feature = "dev")]
        self.show_dev(ui);
        #[cfg(feature = "dev")]
        self.end_tools(ui);
        #[cfg(feature = "dev")]
        self.tell_shown();
    }

    /// Whether the background is painted behind the root.
    pub(crate) fn set_backdrop(&mut self, on: bool) {
        self.backdrop = on;
    }

    /// What a host whose `Window`s are items of the scene, with no
    /// platform window each, clears its one window to after a pass: what
    /// the view left for it ([`LjosView::backdrop`]), else the colour of
    /// a root `Window`, which no item paints, else the background. As the
    /// desktop clears a root window.
    #[cfg_attr(not(all(feature = "android", target_os = "android")), allow(dead_code))]
    pub(crate) fn clear_color(&self) -> egui::Color32 {
        if let Some(folded) = self.view.backdrop() {
            return folded;
        }
        // A translucent background is painted behind the root
        // (`set_backdrop`): clearing to it as well would blend it twice.
        let color = self
            .view
            .scene()
            .root()
            .and_then(|root| window_color(self.engine(), root))
            .unwrap_or_else(|| self.background.to_srgba_unmultiplied());
        window_spec::clear(color)
    }

    /// Chooses what is drawn behind the root of a host whose `Window`s are
    /// items of the scene, as the desktop does: a translucent background
    /// is painted behind a plain root, and otherwise the view leaves its
    /// backdrop to the clear ([`ShellApp::clear_color`]); a root `Window`
    /// is cleared to its own colour, with nothing painted over it.
    /// Chosen in every pass before the scene is shown, so a root that
    /// changes kind is drawn under the right choice at once. Whether the
    /// choice changed.
    #[cfg_attr(not(all(feature = "android", target_os = "android")), allow(dead_code))]
    pub(crate) fn backdrop_for_root(&mut self) -> bool {
        let window = self
            .view
            .scene()
            .root()
            .and_then(|root| window_color(self.engine(), root))
            .is_some();
        let backdrop = !window && self.background.a() < 255;
        let changed = backdrop != self.backdrop;
        self.set_backdrop(backdrop);
        self.view.set_fold_backdrop(!backdrop);
        changed
    }

    /// Calls `changed` whenever the colour of the root, a `Window`,
    /// changes, until the root is gone: a host that clears to it
    /// ([`ShellApp::clear_color`]) draws a frame, which nothing in the
    /// scene asks for. The root watched; `None` when it is no `Window`.
    #[cfg_attr(not(all(feature = "android", target_os = "android")), allow(dead_code))]
    pub(crate) fn on_root_color(&self, changed: impl Fn() + 'static) -> Option<ObjectId> {
        let engine = self.engine();
        let root = self.view.scene().root()?;
        window_color(engine, root)?;
        let color = ljos_quick::Rectangle::COLOR.index;
        engine.watch(root, color, move |_, _| changed()).ok()?;
        Some(root)
    }
}

#[cfg(feature = "eframe")]
impl<M: Send + 'static> eframe::App for ShellApp<M> {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.begin_pass();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// Opens the application's windows and runs until the last of them is
/// closed or the application quits (`Qt.quit()`, `Qt.exit(code)`), and
/// says with which code it asked to end. `setup` builds the root item in
/// the given Engine.
///
/// A root that is a plain item is shown in a window made from `config`.
/// A root `Window` is that window, and like every other `Window` it is
/// on the screen while its `visible` is true.
///
/// Call it on the main thread: some platforms allow a loop nowhere else.
pub fn run<M: Send + 'static>(
    config: ShellConfig,
    setup: impl FnOnce(&mut Setup<'_, M>) -> Result<ObjectId, SetupError> + 'static,
) -> Result<Exit, ShellError> {
    large_buffers_from_the_system();
    // Before anything starts a thread; done already when the fonts were
    // read early.
    #[cfg(target_os = "linux")]
    drivers::choose();
    let ran = desktop::run(config, setup);
    shut_down_web_pages();
    ran
}

/// Pages still open close and the web engine shuts down on the thread that
/// ran it, or its threads keep the process from ending.
fn shut_down_web_pages() {
    #[cfg(feature = "webengine")]
    ljos_webengine::shutdown();
}

/// Runs the application as [`run`] does, with no window and no display:
/// for an agent that drives it through the inspector, a test, or a script
/// that does its work and quits. The root is laid out at
/// [`ShellConfig::size`], or at its own size with
/// [`ShellConfig::root_sized`]; every QML `Window` is an item of the
/// scene. Timers and animations run on the system's clock, and the thread
/// sleeps while none is due. Returns when the application quits
/// (`Qt.quit()`, `Qt.exit(code)`), with the code it asked to end with.
///
/// `Qt.platform.pluginName` is `offscreen`, as in Qt run with no display;
/// the clipboard and dialogs are the application's own, and
/// `Qt.openUrlExternally` opens nothing.
pub fn run_headless<M: Send + 'static>(
    config: ShellConfig,
    setup: impl FnOnce(&mut Setup<'_, M>) -> Result<ObjectId, SetupError> + 'static,
) -> Result<Exit, ShellError> {
    large_buffers_from_the_system();
    let ran = headless::run(config, setup);
    shut_down_web_pages();
    ran
}

/// Starts reading the system's fonts on a thread of their own, so that
/// what a program does before [`run`], such as loading or compiling its
/// QML, runs meanwhile. [`run`] starts it itself when it has not been
/// started, and with [`ShellConfig::system_fonts`] off does not wait for it.
///
/// It chooses the graphics drivers first, as [`run`] would, since that
/// sets the environment, which must not change once the reader starts.
/// Call it on the main thread before starting threads of your own.
pub fn read_system_fonts_early() {
    system_fonts::start();
}

/// Buffers of a mebibyte or more (decoded pictures and the scratch they
/// are made in) are mapped from the system and given back when freed.
/// glibc raises that threshold each time such a buffer is freed, after
/// which they come from the heaps of the threads that decode, which keep
/// the memory: on rssnews a quarter of a gigabyte of pictures long gone
/// stayed resident. Setting the threshold stops it moving.
fn large_buffers_from_the_system() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt only sets a parameter of the allocator, under its
    // own lock.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
    }
}

/// Gives the memory the allocator's heaps hold free back to the system.
/// glibc returns only what is free at the top of a heap by itself; what
/// was freed below something still live stays resident. Start-up (shader
/// compiles, the first layout) and a burst of picture decodes leave such
/// holes: about 1.5–2 MiB of a settled window on llvmpipe. Costs a walk of
/// the heaps, so it is done after start-up, after a burst of picture loads
/// and under memory pressure, never per frame.
pub(crate) fn give_back_freed_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim takes the allocator's locks itself.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// The colour of `obj` if it is a `Window`, as its [`WindowSpec`] would
/// say it, read without the rest of the spec: a host reads it every frame.
///
/// [`WindowSpec`]: ljos_controls::WindowSpec
#[cfg_attr(not(all(feature = "android", target_os = "android")), allow(dead_code))]
fn window_color(engine: &Engine, obj: ObjectId) -> Option<[u8; 4]> {
    engine.with::<ljos_controls::Window, _>(obj, |_| ()).ok()?;
    Some(
        match engine.untrack(|| engine.read(obj, ljos_quick::Rectangle::COLOR.index)) {
            ljos_engine::Value::Color(c) => c.to_rgba8(),
            _ => [255; 4],
        },
    )
}

/// Locks `m` whether or not a thread went down holding it: what the
/// shell's threads share is whole between their steps, and a panic on
/// one of them is not to stop the others.
pub(crate) fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    /// Resident bytes of this process.
    fn resident() -> usize {
        let statm = std::fs::read_to_string("/proc/self/statm").unwrap();
        let pages: usize = statm.split_whitespace().nth(1).unwrap().parse().unwrap();
        // SAFETY: sysconf only reads a constant of the system.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        pages * usize::try_from(page).unwrap()
    }

    #[test]
    fn memory_freed_below_live_memory_goes_back_to_the_system() {
        const BLOCK: usize = 16 << 10;
        const FREED: usize = 32 << 20;
        let blocks: Vec<Box<[u8]>> = (0..FREED / BLOCK)
            .map(|i| vec![u8::try_from(i % 251).unwrap() | 1; BLOCK].into_boxed_slice())
            .collect();
        // Live above what is freed, so that the heap cannot shrink from
        // its top by itself.
        let above = std::hint::black_box(vec![1u8; BLOCK]);
        drop(std::hint::black_box(blocks));
        let before = resident();
        super::give_back_freed_heap();
        let saved = before.saturating_sub(resident());
        assert!(
            saved >= FREED * 3 / 4,
            "{saved} of {FREED} freed bytes given back"
        );
        drop(above);
    }

    /// The displays a host names reach the engine before the root is made:
    /// a window that sizes itself to `Screen` as it is completed, as a
    /// drop-down does, has the host's display and not the stand-in one.
    #[cfg(feature = "dev")]
    #[test]
    fn a_window_completed_reads_the_display_the_host_names() {
        use std::sync::Arc;

        use ljos_controls::ScreenSpec;
        use ljos_runtime::SystemClock;

        let dir = tempfile::tempdir().unwrap();
        let entry = dir.path().canonicalize().unwrap().join("Main.qml");
        std::fs::write(
            &entry,
            "import QtQuick\nWindow {\n  objectName: \"w\"\n  property int made: -1\n  \
             Component.onCompleted: { made = Screen.width; width = Screen.width }\n}\n",
        )
        .unwrap();
        let hosting = super::Hosting {
            tree: Some(egui::accesskit::TreeId::ROOT),
            changed: Some(Box::new(|| {})),
            wake: Arc::new(|_| {}),
            answers: None,
            display: super::platform::Display::Other,
            screens: vec![ScreenSpec {
                name: "wide".into(),
                size: [1600.0, 1000.0],
                ..ScreenSpec::default()
            }],
        };
        let app = super::ShellApp::hosted(
            &egui::Context::default(),
            &super::ShellConfig::default(),
            Arc::new(SystemClock::new()),
            |setup: &mut super::Setup<'_, ()>| setup.watch(&entry),
            hosting,
        )
        .unwrap();
        let engine = app.engine();
        let root = app.view().scene().root().unwrap();
        assert_eq!(engine.read_by_name(root, "made").to_number(), 1600.0);
        assert_eq!(engine.read_by_name(root, "width").to_number(), 1600.0);
    }

    /// A host whose `Window`s are items of the scene, as on Android, has
    /// no platform window to give a root `Window`'s colour to: it clears
    /// to it, and is told when it changes.
    #[cfg(feature = "dev")]
    #[test]
    fn a_root_window_scenes_draw_in_is_cleared_to_its_colour() {
        use std::cell::Cell;
        use std::rc::Rc;
        use std::sync::Arc;

        use ljos_runtime::SystemClock;

        let dir = tempfile::tempdir().unwrap();
        let entry = dir.path().canonicalize().unwrap().join("Main.qml");
        std::fs::write(
            &entry,
            "import QtQuick\nWindow {\n  visible: true\n  color: \"#10141c\"\n}\n",
        )
        .unwrap();
        let config = super::ShellConfig::default().with_background(ljos_engine::Color::BLACK);
        let app = super::ShellApp::new(
            &egui::Context::default(),
            &config,
            Arc::new(SystemClock::new()),
            |setup: &mut super::Setup<'_, ()>| setup.watch(&entry),
        )
        .unwrap();
        assert_eq!(
            app.clear_color(),
            egui::Color32::from_rgb(16, 20, 28),
            "the Window's colour, not the background"
        );

        let told = Rc::new(Cell::new(0));
        let root = app.view().scene().root();
        assert_eq!(
            app.on_root_color({
                let told = Rc::clone(&told);
                move || told.set(told.get() + 1)
            }),
            root
        );
        let engine = app.engine();
        let root = app.view().scene().root().unwrap();
        engine
            .write_by_name(
                root,
                "color",
                ljos_engine::Value::Color(ljos_engine::Color::from_rgba8(200, 30, 40, 255)),
            )
            .unwrap();
        assert_eq!(told.get(), 1, "a change of colour asks for a frame");
        assert_eq!(app.clear_color(), egui::Color32::from_rgb(200, 30, 40));
    }

    /// A translucent background is painted behind a plain root, never
    /// over a root `Window`, which is cleared to its own colour.
    #[cfg(feature = "dev")]
    #[test]
    fn a_translucent_background_is_painted_behind_a_plain_root_only() {
        use std::sync::Arc;

        use ljos_runtime::SystemClock;

        let dir = tempfile::tempdir().unwrap();
        let entry = dir.path().canonicalize().unwrap().join("Main.qml");
        for (qml, backdrop) in [
            ("Window {\n  visible: true\n  color: \"#10141c\"\n}", false),
            ("Item {}", true),
        ] {
            std::fs::write(&entry, format!("import QtQuick\n{qml}\n")).unwrap();
            let config = super::ShellConfig::default()
                .with_background(ljos_engine::Color::from_rgba8(1, 2, 3, 128));
            let mut app = super::ShellApp::new(
                &egui::Context::default(),
                &config,
                Arc::new(SystemClock::new()),
                |setup: &mut super::Setup<'_, ()>| setup.watch(&entry),
            )
            .unwrap();
            app.set_backdrop(!backdrop);
            assert!(app.backdrop_for_root(), "{qml}: the choice changed");
            assert_eq!(app.backdrop, backdrop, "{qml}");
            assert!(!app.backdrop_for_root(), "{qml}: and stays");
        }
    }

    /// A plain root has no colour of its own: the window is cleared to
    /// an opaque background, and to nothing under a translucent one,
    /// which is painted behind the root instead.
    #[cfg(feature = "dev")]
    #[test]
    fn a_plain_root_is_cleared_to_the_background() {
        use std::sync::Arc;

        use ljos_runtime::SystemClock;

        let dir = tempfile::tempdir().unwrap();
        let entry = dir.path().canonicalize().unwrap().join("Main.qml");
        std::fs::write(&entry, "import QtQuick\nItem {}\n").unwrap();
        for (alpha, cleared) in [
            (255, egui::Color32::from_rgb(1, 2, 3)),
            (128, egui::Color32::TRANSPARENT),
        ] {
            let config = super::ShellConfig::default()
                .with_background(ljos_engine::Color::from_rgba8(1, 2, 3, alpha));
            let app = super::ShellApp::new(
                &egui::Context::default(),
                &config,
                Arc::new(SystemClock::new()),
                |setup: &mut super::Setup<'_, ()>| setup.watch(&entry),
            )
            .unwrap();
            assert_eq!(app.clear_color(), cleared, "background alpha {alpha}");
            assert_eq!(app.on_root_color(|| {}), None, "nothing to watch");
        }
    }
}
