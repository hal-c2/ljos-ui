//! The Ljós backend (ARCHITECTURE.md §18.3): the scenario runs in-process on
//! a real [`Engine`] with `QtQuick` registered, under a [`QuickScene`], on a
//! virtual clock.
//!
//! It mirrors the Qt oracle's setup so that one scenario means the same on
//! both: every loaded file is created as a child of a 400×400 driver item,
//! objects are found by `objectName` below the loaded roots, and Qt-style
//! messages are collected from the engine and the scene. Unlike the oracle,
//! nothing is replayed: each step acts on the live engine, then the scene is
//! settled (frames run until nothing is dirty), as a host would before the
//! user could see anything. Time is virtual: "1 second passes" fires each
//! timer at its own deadline without sleeping.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use ljos_a11y::NodeKey;
use ljos_compiler::{Project, compile_file, failure_reason};
use ljos_drive::{Advance, Chord, DriveError, DriveState, Driver, Host, Wheel, parse_modifiers};
use ljos_engine::{Engine, EngineError, MapSource, MemberIndex, ObjectId, Value as LjosValue};
use ljos_front::project::{ControlsStyle, is_script, is_shader};
use ljos_quick::{Modifiers, MouseButtons, PointerEvent, PointerId, QuickScene, WheelEvent};
use ljos_render::RasterConfig;
use ljos_render::kurbo::{self, Point};
use ljos_runtime::{Clock as _, VirtualClock};
use serde_json::{Map, Number, Value, json};

use super::fake_platform::{self, FakePlatform};
use super::{
    A11yNode, Application, ApplicationFault, Assistive, Backend, BackendError, Environment, Files,
    HostGrab, Input, LogEntry, LogLevel, Platform, PointerStep, Probes, QmlFile, Reload, Result,
    Tooling,
};

mod aot;
mod compiled;
mod device;
mod disk;
mod environment;
mod fixtures;
mod inspect;
mod lazy;
mod paged;
mod platform;
mod reload;
mod text;
mod top;
mod user;

/// The driver's file key. Not a valid QML type name for a scenario author
/// to collide with by accident.
const DRIVER: &str = "__LjosBddDriver";

/// Same size as the Qt oracle's driver item, so `parent.width` agrees.
const VIEWPORT: f64 = 400.0;

/// Helpers that need JavaScript semantics. `bindWith` is how `Qt.binding`
/// gets a function with the target's properties in scope; the function
/// itself is made by a sloppy-mode `eval` (QML modules are strict and do
/// not allow `with`).
const DRIVER_SOURCE: &str = r#"import QtQuick
Item {
    width: 400
    height: 400
    function bindWith(target, prop, maker) {
        var parts = prop.split(".")
        var o = target
        for (var i = 0; i < parts.length - 1; ++i) o = o[parts[i]]
        o[parts[parts.length - 1]] = Qt.binding(maker(target))
    }
    function toJson(v) {
        try { return JSON.stringify(v) } catch (e) { return JSON.stringify(String(v)) }
    }
}
"#;

/// The driver of a program built without the JavaScript engine: nothing in
/// it needs one, so it loads where the scenario's files must. The steps
/// that need `bindWith` or `toJson` need JavaScript anyway.
const DRIVER_SOURCE_NO_JS: &str = r#"import QtQuick
Item {
    width: 400
    height: 400
}
"#;

/// The time one call into JS may take, as a wall clock measures it. A
/// frame-driven host interrupts a dispatch after 100 ms, but a scenario
/// must mean the same whatever the machine's speed (the clock is virtual
/// and image decodes are held for the same reason), and a handler that
/// does its work in a loop — a Canvas paint reading its pixels back
/// takes most of that budget on a fast machine in a debug build — would
/// otherwise be stopped mid-handler on a slow runner, leaving the
/// properties it had not reached at their defaults. Five seconds is far
/// past any handler that means to finish and still ends one that never
/// would, at the price of those few scenarios taking that long.
const JS_BUDGET: Duration = Duration::from_secs(5);

/// The live parts, made by the first `load`.
struct Live {
    engine: Engine,
    clock: Arc<VirtualClock>,
    scene: QuickScene,
    driver: ObjectId,
    /// What each `load` created, in order; lookups start here.
    roots: Vec<ObjectId>,
    /// Those of `roots` opened in a window of their own: made with no
    /// parent, so no child of the driver.
    windows: Vec<ObjectId>,
    /// The `Fixtures` `Document` the application made and gave a window.
    given: Option<ObjectId>,
    /// Shared with the engine's and the scene's log handlers, so the order
    /// of messages across both is kept.
    log: Rc<RefCell<Vec<LogEntry>>>,
    /// The staged files the component source was last built from.
    compiled_from: BTreeMap<String, String>,
    /// The style behind `import QtQuick.Controls`, chosen before the first
    /// load as a program chooses it when it starts.
    controls_style: Option<ControlsStyle>,
    /// What the scene driver keeps between steps: when the scene next
    /// asks to be woken, and the buttons held down.
    drive: DriveState,
    /// The reload session of a scenario that changes files while it runs.
    reloads: Option<reload::Rig>,
    /// The watch over files on disk of a scenario that has one.
    disk: Option<disk::Disk>,
    /// The user's directory of an application its users change.
    user: Option<user::User>,
    /// (old, new) for each window of its own a reload made again, which
    /// `windows` and `roots` are to follow.
    remade: Rc<RefCell<Vec<(ObjectId, ObjectId)>>>,
    /// The `top` overlay; hidden unless a scenario shows it.
    top: ljos_dev::Top,
    /// The files given run code compiled ahead of time.
    ahead: bool,
    /// The files given are lowered from Qt's QML to Ljós's API first.
    lowered: bool,
    /// What the application answered the last step of a drag from
    /// another application.
    outside_taken: Option<ljos_platform::DropAction>,
    /// Where that drag was last.
    outside_at: (f64, f64),
    /// Where the scene had its items when the last load came to rest: a
    /// design audit after time passed finds what moved since.
    rest: Option<Arc<ljos_audit::Placement>>,
    /// When the grace of the user's last input ends, while it has not:
    /// what moves until then is that input's doing, and `rest` is taken
    /// again there.
    rest_due: Option<ljos_runtime::Time>,
    /// The window's picture after each frame, when a scenario keeps them,
    /// or why that frame's picture could not be drawn.
    kept: Option<Vec<KeptPicture>>,
    /// How often time that passed stopped because something was due (a
    /// timer, a frame, a reload): each is a wake a host would have had.
    wakes: u64,
    /// `wakes` when a step last counted them.
    wakes_counted: Option<u64>,
    /// What the window's glass cost since a step started counting it, or
    /// none before one did. The scene's frames are drained into it, so
    /// each step that reads it sees the whole stretch.
    backdrops: Option<ljos_render::BackdropFrame>,
    /// The program's tap on a microphone, and what it heard.
    ear: Option<platform::Ear>,
    /// The test driver's QML: [`DRIVER_SOURCE`], or with no JavaScript
    /// engine [`DRIVER_SOURCE_NO_JS`].
    driver_source: &'static str,
    /// What a device is to play of the scenario, for the step that holds
    /// it to the desktop's picture.
    device: device::Trace,
}

#[derive(Default)]
pub struct LjosBackend {
    live: Option<Live>,
    /// The report of the last design audit a step ran at a point of
    /// its own, for the steps that read it.
    audited: Option<Value>,
    /// What the host's last grab of an item came to, written by its
    /// callback.
    host_grab: Option<Rc<RefCell<HostGrab>>>,
    /// Catalogues given before anything was loaded; the engine gets them
    /// when it is made.
    catalogs: Vec<ljos_i18n::Catalog>,
    /// Picture files given before anything was loaded, by URL.
    resources: Vec<(String, Vec<u8>)>,
    /// Text files given before anything was loaded, for the picture store.
    image_texts: Vec<(String, Vec<u8>)>,
    /// The modules the scenario's `qmldir` files describe: the address of
    /// each one's files and its directory on the platform.
    module_dirs: Vec<(String, String)>,
    /// Whether the scenario changes files while it runs.
    watching: bool,
    /// The theme file given before anything was loaded: its name, and
    /// what it says.
    theme: Option<(String, String)>,
    /// What the system prefers, said before anything was loaded.
    settings: Vec<HostSetting>,
    /// What the desktop's settings portal said.
    desktop: ljos_a11y::DesktopSettings,
    /// The inspector of a scenario that an agent looks at.
    inspector: Option<inspect::Rig>,
    /// The scenario's file system and the system's dialogs.
    platform: FakePlatform,
    /// What the drags other applications make allow and propose.
    outside_actions: ljos_platform::DragActions,
    /// Whether the application took the last step of the system's Back.
    back_taken: Option<bool>,
    /// What became of the last link the application was opened at.
    link_taken: Option<crate::backend::LinkOutcome>,
    /// The scheme whose links the application's own code takes, and the
    /// links it took.
    own_links: Option<(String, Rc<RefCell<Vec<String>>>)>,
    /// The wall clock the scenario pinned, in milliseconds since the UNIX
    /// epoch; given before anything was loaded.
    wall_clock: Option<f64>,
    /// The time zone the scenario pinned, in seconds east of UTC.
    time_zone: Option<i32>,
    /// The program is built without the JavaScript engine.
    without_js: bool,
    /// The tier 1 cross-check the scenario asked for, when it asked.
    tier1_check: Option<bool>,
    /// The scenario's files run code compiled ahead of time.
    ahead: bool,
    /// The scenario's files are lowered to Ljós's API before they compile.
    lowered: bool,
    /// The cross-check of that code the scenario asked for, when it asked.
    aot_check: Option<bool>,
    /// What native work takes on the clock of JavaScript's time limits,
    /// when the scenario gave them one.
    js_native: Option<Duration>,
    js_stall: Option<Duration>,
    /// The limit on one run of JavaScript, when the scenario gave one.
    js_slice: Option<Duration>,
    /// What each reading of the application's clock takes, when the
    /// scenario said.
    clock_reading: Option<Duration>,
    /// Every picture of the window is kept from the first load on.
    keep_pictures: bool,
    /// The platform whose key bindings the scenario asked for.
    key_bindings: Option<ljos_quick::keys::Platform>,
    /// The thread's text engine reads the machine's fonts for this scenario.
    system_fonts: bool,
    /// The style the scenario chose, given before anything was loaded.
    controls_style: Option<ControlsStyle>,
    /// The controls configuration file and variables the program starts
    /// with.
    controls_conf: Option<String>,
    controls_vars: Vec<(String, String)>,
    /// The style `-style` names on the program's command line.
    command_line_style: Option<String>,
    /// The locale variables the program starts with, as a desktop
    /// program reads them.
    locale_env: Option<Vec<(String, String)>>,
    /// Tree models in Rust the QML is given, by name, before it is loaded.
    lazy_trees: Vec<(String, lazy::LazyTree)>,
    paged_models: Vec<(String, paged::PagedModel)>,
    /// Bindings are worked out when they are read, as `ljos run` runs
    /// them, rather than when they are installed and after every change.
    bindings_when_read: bool,
    /// [`Application::script_heap_limit`].
    script_heap_limit: Option<usize>,
    /// [`Application::worker_time_limit`].
    worker_time_limit: Option<std::time::Duration>,
    /// [`Application::plugin_under`]: the directory and its quota.
    plugins: Vec<(String, Option<usize>)>,
    /// [`Application::windows_of_their_own`].
    windows_of_their_own: bool,
    /// [`ljos_quick::texts_measured`] when the scenario started counting.
    measures_from: Option<u64>,
}

impl Drop for LjosBackend {
    fn drop(&mut self) {
        // The text engine belongs to the thread, which runs the next
        // scenario too: that one starts with the bundled font again, and
        // without the fonts this one's FontLoaders registered, as a
        // program of its own would. The application ends first: putting
        // the fonts back tells whatever follows them, and a handler of
        // this scenario's that ran then could load a font into the
        // fresh engine.
        self.inspector = None;
        self.live = None;
        let registered =
            ljos_quick::text_engine_in_use().is_some_and(|t| t.borrow().fonts_changed_since_made());
        if self.system_fonts || registered {
            ljos_quick::set_text_engine(ljos_quick::TextEngine::new());
        }
    }
}

impl std::fmt::Debug for LjosBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LjosBackend")
            .field("loaded", &self.live.as_ref().map_or(0, |l| l.roots.len()))
            .finish()
    }
}

/// Who said what the user prefers.
#[derive(Clone, Debug)]
enum HostSetting {
    System(super::SystemSetting),
    App(super::SystemSetting),
    Desktop(ljos_a11y::HostPrefs),
    /// The desktop's interface font, which the shell makes the
    /// application font.
    Font(ljos_engine::Font),
    Network(ljos_platform::NetworkStatus),
    ApplicationState(ljos_controls::ApplicationState),
    /// The application palette's link colour, as a host sets it.
    LinkColour(ljos_engine::Color),
    NoExternalDrops,
    /// What the window system draws behind a window, as a host says.
    Backdrops(ljos_controls::BackdropSupport),
    /// `QML_XHR_ALLOW_FILE_READ` is 1.
    XhrLocalRead,
    /// `QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT` turns resolving on (or off).
    ResolveUrlsOnAssignment(bool),
    /// `ljos run --allow-read=<dir>` or `--allow-write=<dir>`.
    Files(ljos_platform::FileAccess, std::path::PathBuf),
    /// The desktop's icon theme, by its name, which the shell looks
    /// `icon.name` up in.
    IconTheme(String),
    /// The command line the application was started with, the program
    /// first: `Application.arguments`.
    Arguments(Vec<String>),
}

fn apply(engine: &Engine, said: HostSetting) {
    match said {
        // Not one of the preferences: the platform says it, and nothing an
        // application sets stands over it.
        HostSetting::System(super::SystemSetting::DragDistance(pixels))
        | HostSetting::App(super::SystemSetting::DragDistance(pixels)) => {
            ljos_quick::set_start_drag_distance(engine, pixels)
        }
        // The platform's say, which an assistive technology that listens no
        // longer stands in for.
        HostSetting::System(super::SystemSetting::ScreenReader(active)) => {
            ljos_quick::set_screen_reader_from_platform(engine, active)
        }
        HostSetting::System(setting) => {
            let mut prefs = ljos_quick::system_prefs(engine);
            change_setting(&mut prefs, setting);
            report_all(engine, prefs);
        }
        HostSetting::App(setting) => {
            ljos_quick::update_system_prefs(engine, |p| change_setting(p, setting))
        }
        HostSetting::Desktop(report) => ljos_quick::report_system_prefs(engine, report),
        HostSetting::Font(font) => ljos_controls::set_application_font(engine, Some(&font)),
        HostSetting::Network(status) => ljos_platform::report_network_status(engine, status),
        HostSetting::ApplicationState(state) => {
            ljos_controls::WindowSystem::of(engine).set_application_state(engine, state)
        }
        HostSetting::LinkColour(link) => {
            let palette = ljos_quick::application_palette(engine).with_link(link);
            ljos_quick::set_application_palette(engine, palette)
        }
        HostSetting::Backdrops(support) => {
            ljos_controls::WindowSystem::of(engine).set_backdrop_support(engine, support)
        }
        HostSetting::XhrLocalRead => ljos_platform::Platform::of(engine).set_local_file_read(true),
        HostSetting::ResolveUrlsOnAssignment(on) => engine.set_resolve_urls_on_assignment(on),
        HostSetting::Files(access, dir) => ljos_platform::Platform::of(engine)
            .allow_files(access, ljos_platform::FileScope::Under(dir)),
        HostSetting::NoExternalDrops => ljos_platform::Platform::of(engine)
            .set_external_drops_unavailable(engine, "the window system has no drag-and-drop"),
        HostSetting::IconTheme(name) => ljos_controls::set_xdg_icon_theme_name(engine, &name),
        HostSetting::Arguments(args) => ljos_controls::set_application_arguments(engine, args),
    }
}

/// A drop action by the name a scenario gives it.
fn drop_action(name: &str) -> Result<ljos_platform::DropAction> {
    ljos_platform::DropAction::named(name)
        .ok_or_else(|| BackendError::Failed(format!("no drop action is called {name:?}")))
}

/// The system, which says every setting.
fn report_all(engine: &Engine, p: ljos_a11y::SystemPrefs) {
    ljos_quick::report_system_prefs(
        engine,
        ljos_a11y::HostPrefs {
            color_scheme: Some(p.color_scheme),
            contrast: Some(p.contrast),
            reduced_motion: Some(p.reduced_motion),
            font_scale: Some(p.font_scale),
            screen_reader_active: Some(p.screen_reader_active),
            reduced_transparency: Some(p.reduced_transparency),
            differentiate_without_color: Some(p.differentiate_without_color),
            show_borders: Some(p.show_borders),
            liquid_glass: Some(p.liquid_glass),
            glass_tint: Some(p.glass_tint),
            accent: Some(p.accent),
            sidebar_size: Some(p.sidebar_size),
        },
    );
}

fn change_setting(p: &mut ljos_a11y::SystemPrefs, setting: super::SystemSetting) {
    use super::SystemSetting as S;
    match setting {
        S::DarkScheme(dark) => {
            p.color_scheme = if dark {
                ljos_a11y::ColorScheme::Dark
            } else {
                ljos_a11y::ColorScheme::Light
            }
        }
        S::HighContrast(high) => {
            p.contrast = if high {
                ljos_a11y::Contrast::High
            } else {
                ljos_a11y::Contrast::NoPreference
            }
        }
        S::ReducedMotion(reduced) => p.reduced_motion = reduced,
        S::FontScale(scale) => p.font_scale = scale,
        S::ScreenReader(active) => p.screen_reader_active = active,
        S::ReducedTransparency(reduced) => p.reduced_transparency = reduced,
        S::DifferentiateWithoutColor(differentiate) => {
            p.differentiate_without_color = differentiate
        }
        S::ShowBorders(shown) => p.show_borders = shown,
        S::LiquidGlass(drawn) => p.liquid_glass = drawn,
        S::GlassLook(look) => p.glass_tint = look.tint(),
        S::GlassTint(tint) => p.glass_tint = tint,
        S::Accent(accent) => p.accent = accent,
        S::SidebarSize(size) => p.sidebar_size = size,
        // Not a preference; `apply` hands it to the engine before this.
        S::DragDistance(_) => {}
    }
}

/// How long before the scenario's deadline a step that lets time pass
/// gives up.
pub const TIME_PASSING_GIVES_UP: Duration = Duration::from_secs(10);

/// What a step that let time pass too slowly says.
#[must_use]
pub fn slow_time(asked_ms: u64, passed: Duration, wall: Duration, stops: u64) -> String {
    format!(
        "time passes too slowly to finish before the scenario's deadline: {} of the {asked_ms} ms \
         asked passed in {:.1} s of real time, over {stops} stops (frames and timers), {:.0} ms \
         each",
        passed.as_millis(),
        wall.as_secs_f64(),
        wall.as_secs_f64() * 1000.0 / stops.max(1) as f64,
    )
}

fn failed(e: impl std::fmt::Display) -> BackendError {
    BackendError::Failed(e.to_string())
}

fn not_loaded() -> BackendError {
    BackendError::Failed("nothing is loaded yet".into())
}

/// `Scenario.qml` or `Scenario.ljos` → `Scenario`, the engine's file key.
fn key_of(name: &str) -> &str {
    ljos_ir::files::stem(name)
}

/// The directory `name` is the `qmldir` file of (empty for the scenario's
/// own), if it is one: it describes a module and is not QML.
fn qmldir_of(name: &str) -> Option<&str> {
    match name.strip_suffix("qmldir")? {
        "" => Some(""),
        dir => dir.strip_suffix('/'),
    }
}

/// Whether a device's run follows a step of the user's input
/// ([`device::Trace`]).
#[derive(Clone, Copy)]
enum Device {
    /// The step notes what a device plays of it.
    Follows,
    /// A device has no such input: what the step did, for the refusal.
    CannotFollow(&'static str),
}

impl LjosBackend {
    /// Runs a step of the user's input and takes where the items rest
    /// again once its grace has passed: what the user's own input moves
    /// (a panel they open, sliding in) is not a layout shift, and what
    /// moves later by itself still is. A settle does not run an
    /// animation the input started, so where the items are when the step
    /// ends is only its first frame.
    ///
    /// `device` says whether a device's run follows the step: one that it
    /// cannot follow refuses the device's picture of the scenario.
    fn input(&mut self, device: Device, step: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        if let Device::CannotFollow(what) = device {
            self.desktop_only(what);
        }
        step(self)?;
        let live = self.live()?;
        live.take_rest();
        let grace =
            Duration::from_millis(u64::from(ljos_design::limits::LAYOUT_SHIFT_INPUT_GRACE_MS));
        live.rest_due = Some(live.clock.now().saturating_add(grace));
        Ok(())
    }

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The scenario took a step a device cannot follow, which `what` says
    /// ("sets a property"): its picture on a device is refused.
    fn desktop_only(&mut self, what: &'static str) {
        if let Some(live) = self.live.as_mut() {
            live.device.cannot_follow(what);
        }
    }

    /// How many drags the window system has carried out of the window.
    fn drags_out_started(&self) -> usize {
        self.platform
            .drag_out()
            .map_or(0, ljos_platform::RecordedDragOut::started)
    }

    fn live(&mut self) -> Result<&mut Live> {
        self.live.as_mut().ok_or_else(not_loaded)
    }

    /// A setting said now, or at the start when nothing is loaded yet.
    fn apply_or_queue(&mut self, said: HostSetting) -> Result<()> {
        match self.live.as_mut() {
            Some(live) => {
                live.device
                    .cannot_follow("changes a setting of the host once loaded");
                apply(&live.engine, said);
                live.settle()
            }
            None => {
                self.settings.push(said);
                Ok(())
            }
        }
    }

    /// `without_js`: the program is built without the JavaScript engine,
    /// kept off before anything, the driver included, could start it.
    fn start(without_js: bool) -> Result<Live> {
        let engine = Engine::new();
        if without_js {
            engine.set_without_js().map_err(|e| failed(e.to_string()))?;
        }
        let driver_source = if without_js {
            DRIVER_SOURCE_NO_JS
        } else {
            DRIVER_SOURCE
        };
        // Qt evaluates a binding when it is installed, which is when it
        // reports a binding loop; lazy evaluation would stay silent.
        engine.set_eager_bindings(true);
        ljos_quick::register(&engine);
        ljos_controls::register(&engine);
        ljos_styles::register(&engine);
        ljos_compiler::add_linked_styles(ljos_styles::style_names());
        // Opt-in modules a scenario may import (QtQml.XmlListModel,
        // Qt.labs.folderlistmodel, Qt.labs.lottieqt, QtPositioning,
        // QtMultimedia, QtQuick.LocalStorage, QtWebEngine, QtWebSockets).
        // Sound goes nowhere: the clock is virtual.
        ljos_xml::register(&engine);
        ljos_jsonmodel::register(&engine);
        ljos_packages_qml::register(&engine);
        ljos_lottie::register(&engine);
        ljos_pdf::register(&engine);
        ljos_quick3d::register(&engine);
        ljos_quick3d_physics::register(&engine);
        ljos_timeline::register(&engine);
        ljos_folderlistmodel::register(&engine);
        ljos_positioning::register(&engine);
        ljos_websockets::register(&engine);
        ljos_media::register(&engine);
        ljos_media::use_null_audio(&engine);
        ljos_webengine::register(&engine);
        ljos_webrtc::register(&engine);
        ljos_webrtc::set_network(&engine, ljos_webrtc::Network::Memory);
        ljos_localstorage::register(&engine);
        fixtures::register(&engine);
        let clock = Arc::new(VirtualClock::new());
        engine.set_clock(Rc::new(clock.clone()));
        // What the design audit finds is the scenario's application, not
        // how fast this machine ran it. Not the scenario's clock, which
        // the audit moves as it looks.
        ljos_audit::steady_turns(&engine);
        let log: Rc<RefCell<Vec<LogEntry>>> = Rc::default();
        let sink = log.clone();
        engine.set_log_handler(move |e| {
            sink.borrow_mut().push(LogEntry {
                level: level(e.level),
                message: e.message.clone(),
            });
        });
        fixtures::log_documents(&engine);
        let mut compiled = BTreeMap::new();
        compiled.insert(format!("{DRIVER}.qml"), driver_source.to_owned());
        engine.set_component_source(compile(&compiled, None, false)?);
        let driver = engine
            .create_from_url(DRIVER, None, Vec::new())
            .map_err(|e| failed(format!("the test driver does not load: {e}")))?;
        // The budget is the JS host's, which the driver has started by now.
        if !without_js {
            engine
                .set_js_dispatch_budget(JS_BUDGET, JS_BUDGET)
                .map_err(|e| failed(format!("the JS budget is not set: {e}")))?;
        }
        let mut scene = QuickScene::new(kurbo::Size::new(VIEWPORT, VIEWPORT));
        scene.set_root(&engine, driver).map_err(failed)?;
        let mut live = Live {
            engine,
            clock,
            scene,
            driver,
            roots: Vec::new(),
            windows: Vec::new(),
            given: None,
            log,
            compiled_from: compiled,
            controls_style: None,
            drive: DriveState::default(),
            reloads: None,
            disk: None,
            user: None,
            remade: Rc::default(),
            device: device::Trace::default(),
            top: ljos_dev::Top::new(),
            ahead: false,
            lowered: false,
            outside_taken: None,
            outside_at: (0.0, 0.0),
            rest: None,
            rest_due: None,
            kept: None,
            wakes: 0,
            wakes_counted: None,
            backdrops: None,
            ear: None,
            driver_source,
        };
        // A decode takes as long as it takes; scenarios see its result when
        // time is advanced and not before, whatever the machine's speed.
        ljos_quick::ImageStore::of(&live.engine).set_held(true);
        live.settle()?;
        Ok(live)
    }

    /// Gives a new engine what the scenario said before anything was
    /// loaded: settings, locale, style, platform, clocks and the data
    /// and resources its program will find.
    fn configure(&mut self, live: &mut Live) -> Result<()> {
        for catalog in self.catalogs.drain(..) {
            live.engine.install_catalog(Box::new(catalog));
        }
        for said in self.settings.drain(..) {
            apply(&live.engine, said);
        }
        if let Some((scheme, got)) = &self.own_links {
            platform::take_own_links(&live.engine, scheme, got);
        }
        if self.bindings_when_read {
            live.engine.set_eager_bindings(false);
        }
        if let Some(limit) = self.script_heap_limit.take()
            && !live.engine.set_script_heap_limit(Some(limit))
        {
            return Err(failed("the script heap could not be limited"));
        }
        if let Some(limit) = self.worker_time_limit.take() {
            ljos_platform::set_worker_time_limit(&live.engine, Some(limit));
        }
        for (dir, quota) in self.plugins.drain(..) {
            // Scenario files live at `file:///<name>`.
            let root = format!("file:///{}/", dir.trim_matches('/'));
            if !live.engine.add_plugin(&root, quota) {
                return Err(failed(format!("{root} could not be made a plugin")));
            }
        }
        if self.windows_of_their_own {
            ljos_controls::WindowSystem::of(&live.engine).set_host(|| {});
        }
        if let Some(vars) = self.locale_env.take() {
            let system = ljos_i18n::SystemLocale::from_vars(|k| {
                vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
            });
            live.engine.use_system_locale_from(&system);
        }
        let conf = self.controls_conf.take();
        let mut vars = std::mem::take(&mut self.controls_vars);
        // `-style` comes before the variable; `ljos run` gives it as one.
        if let Some(name) = self.command_line_style.take() {
            vars.push(("QT_QUICK_CONTROLS_STYLE".to_owned(), name));
        }
        let var = |name: &str| match name {
            "QT_QUICK_CONTROLS_CONF" => conf.as_ref().map(|_| "qtquickcontrols2.conf".into()),
            _ => vars
                .iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone()),
        };
        let read = |_: &str| conf.clone();
        if conf.is_some() || !vars.is_empty() {
            ljos_controls::set_material_defaults(
                &live.engine,
                ljos_controls::MaterialDefaults::from_vars(var, read),
            );
        }
        // With nothing chosen, the platform's style, as a program has.
        if self.controls_style.is_none() {
            self.controls_style = ljos_compiler::controls_style(var, read);
        }
        self.platform.install(&live.engine)?;
        live.engine.set_wall_clock_origin(self.wall_clock);
        if let Some(on) = self.tier1_check {
            live.engine.set_tier1_check(on);
        }
        live.lowered = self.lowered;
        if self.ahead {
            live.engine
                .register_compiled(compiled::COMPILED)
                .map_err(|e| failed(e.to_string()))?;
            live.ahead = true;
        }
        if let Some(on) = self.aot_check {
            live.engine.set_aot_check(on);
        }
        live.engine.set_utc_offset(self.time_zone);
        if let Some(native) = self.js_native {
            set_js_clock(&live.engine, native)?;
        }
        if let Some(stall) = self.js_stall {
            set_js_clock_stalled(&live.engine, stall)?;
        }
        if let Some(hard) = self.js_slice {
            set_js_slice(&live.engine, hard)?;
        }
        if let Some(cost) = self.clock_reading {
            live.engine.set_clock(Rc::new(ReadingCosts {
                clock: live.clock.clone(),
                cost: u64::try_from(cost.as_micros()).unwrap_or(u64::MAX),
                readings: std::sync::atomic::AtomicU64::new(0),
            }));
        }
        if self.keep_pictures {
            live.kept = Some(Vec::new());
        }
        // A scenario is not told which desktop ran it: with none asked
        // for, the build's platform, and on Linux no desktop's own keys.
        let platform = self.key_bindings.unwrap_or_else(|| {
            use ljos_quick::keys::Platform;
            match Platform::current() {
                Platform::Gnome | Platform::Kde => Platform::Linux,
                p => p,
            }
        });
        ljos_quick::keys::set_platform(&live.engine, platform);
        for (name, tree) in self.lazy_trees.drain(..) {
            let e = &live.engine;
            let obj = e
                .create_by_name("QtQml", "QtObject", None)
                .map_err(failed)?;
            e.set_object_tree(obj, Rc::new(tree)).map_err(failed)?;
            e.set_context_property(e.root_context(), &name, LjosValue::Object(obj));
        }
        for (name, model) in self.paged_models.drain(..) {
            let e = &live.engine;
            let obj = e
                .create_by_name("QtQml", "QtObject", None)
                .map_err(failed)?;
            e.set_object_model(obj, Some(Rc::new(model)))
                .map_err(failed)?;
            e.set_context_property(e.root_context(), &name, LjosValue::Object(obj));
        }
        let images = ljos_quick::ImageStore::of(&live.engine);
        for (url, bytes) in self.resources.drain(..) {
            ljos_platform::Platform::of(&live.engine).register_resource(&url, bytes.clone());
            images.register_resource(url, bytes);
        }
        for (url, bytes) in self.image_texts.drain(..) {
            images.register_resource(url, bytes);
        }
        for (address, dir) in self.module_dirs.drain(..) {
            mount_module(&live.engine, &address, &dir);
        }
        live.controls_style = self.controls_style.take();
        Ok(())
    }
}

fn level(l: ljos_engine::LogLevel) -> LogLevel {
    match l {
        ljos_engine::LogLevel::Debug => LogLevel::Debug,
        ljos_engine::LogLevel::Info => LogLevel::Info,
        ljos_engine::LogLevel::Warning => LogLevel::Warning,
        ljos_engine::LogLevel::Critical => LogLevel::Critical,
    }
}

/// Compiles every file against every other, as `qml6` sees one directory.
/// A file with errors fails the whole load, as `Qt.createComponent` would
/// for the file that uses it.
/// The oracle every compile in a scenario uses: the table plus the types
/// a BDD engine registers itself (ljos_xml is in no table), snapshotted
/// once per thread.
pub(super) fn oracle() -> ljos::dev::EngineOracle {
    thread_local! {
        static ORACLE: std::cell::RefCell<Option<ljos::dev::EngineOracle>> =
            const { std::cell::RefCell::new(None) };
    }
    ORACLE.with(|cell| {
        cell.borrow_mut()
            .get_or_insert_with(|| {
                let snapshot = Engine::new();
                ljos_quick::register(&snapshot);
                ljos_controls::register(&snapshot);
                ljos_styles::register(&snapshot);
                ljos_xml::register(&snapshot);
                ljos_jsonmodel::register(&snapshot);
                ljos_packages_qml::register(&snapshot);
                ljos_lottie::register(&snapshot);
                ljos_pdf::register(&snapshot);
                ljos_quick3d::register(&snapshot);
                ljos_quick3d_physics::register(&snapshot);
                ljos_timeline::register(&snapshot);
                ljos_folderlistmodel::register(&snapshot);
                ljos_positioning::register(&snapshot);
                ljos_websockets::register(&snapshot);
                ljos_media::register(&snapshot);
                ljos_webengine::register(&snapshot);
                ljos_webrtc::register(&snapshot);
                ljos_localstorage::register(&snapshot);
                fixtures::register(&snapshot);
                ljos::dev::EngineOracle::from_engine(&snapshot)
            })
            .clone()
    })
}

fn compile(
    files: &BTreeMap<String, String>,
    style: Option<&ControlsStyle>,
    lowered: bool,
) -> Result<MapSource> {
    let project = project_of(files, style, lowered);
    let mut out = MapSource::new();
    let keys = files
        .keys()
        .filter(|name| {
            qmldir_of(name).is_none()
                && !is_script(name)
                && !is_shader(name)
                && !ljos_compiler::is_declarations(name)
        })
        .map(|name| key_of(name))
        // The files of the Controllers the modules export, and the types
        // the shaders are.
        .chain(
            project
                .files()
                .filter(|key| ljos_compiler::is_generated(key)),
        );
    for key in keys {
        // A file that does not compile stops nothing until an object of
        // it is made, which is then told why.
        match compile_file(&project, key) {
            Ok(c) if !c.has_errors() => out.insert(key, c.file),
            Ok(c) => out.insert_failure_as(key, c.file.dialect, c.failure_reason()),
            Err(ds) => out.insert_failure_as(key, project.dialect(key), failure_reason(&ds)),
        }
    }
    Ok(out)
}

/// A scenario's files as the project a loader reads from disk.
fn project_of(
    files: &BTreeMap<String, String>,
    style: Option<&ControlsStyle>,
    lowered: bool,
) -> Project<ljos::dev::EngineOracle> {
    let mut project = Project::new(oracle());
    // A scenario's files have the URLs of files at the root of the disk
    // (`file:///Main.qml`), so that is where a `file:` URL leads.
    project.add_place(std::path::Path::new("/"), "");
    project.set_controls_style(style.cloned());
    for (name, source) in files {
        if is_script(name) {
            project.add_script(name, source.as_str());
        } else if is_shader(name) {
            project.add_shader(name, source.as_str());
        } else if ljos_compiler::is_declarations(name) {
            // Read below, as a loader reads them from disk.
        } else if qmldir_of(name).is_none() {
            // A `.ljos` file is Ljós's API whatever it imports.
            match ljos_ir::files::split(name) {
                Some((key, dialect)) => project.add_as(key, dialect, source.as_str()),
                None => project.add(name, source.as_str()),
            }
        }
    }
    // Only the declarations beside a JavaScript file of theirs, as the
    // loaders read them: a lone `.d.ts` types nothing. The names are paths
    // from the root, so only the root's `context.d.ts` is the context's.
    let names: Vec<String> = files.keys().cloned().collect();
    for name in ljos_compiler::declared_beside(&names, true) {
        project.add_declarations(name, files[name].as_str());
    }
    // After the files, which are what a module's lines name.
    for (name, source) in files {
        if let Some(dir) = qmldir_of(name) {
            project.add_qmldir(dir, source);
        }
    }
    // Once every file is in: files that name one another lower together.
    project.set_compat(lowered);
    project
}

impl Live {
    /// Runs frames until the scene is idle: polish (positioners, text),
    /// anchors, deferred deletes and sync, as a host does before the user
    /// sees anything.
    fn settle(&mut self) -> Result<()> {
        self.drive(|d| d.settle())
    }

    /// Takes where the items rest once the last input's grace ends, if
    /// it ends by `end`: when nothing is due before then, the scene stays
    /// as it is now until then, so no frame is made to look.
    fn rest_after_grace(&mut self, end: ljos_runtime::Time) {
        let Some(due) = self.rest_due.filter(|due| *due <= end) else {
            return;
        };
        let next = [
            self.engine.next_timer_deadline(),
            self.drive.wake,
            self.reload_due(),
        ]
        .into_iter()
        .flatten()
        .min();
        if next.is_none_or(|t| t > due) {
            self.take_rest();
            self.rest_due = None;
        }
    }

    /// Takes where the items are now as where they rest.
    fn take_rest(&mut self) {
        self.rest = Some(Arc::new(ljos_audit::Placement::of(
            &self.engine,
            &self.scene,
        )));
    }

    /// Runs `act` on the scene driver, with this backend playing the
    /// host's part around each settle.
    fn drive<R>(
        &mut self,
        act: impl FnOnce(&mut Driver<'_>) -> std::result::Result<R, DriveError>,
    ) -> Result<R> {
        for (old, new) in self.remade.take() {
            for r in self.windows.iter_mut().chain(self.roots.iter_mut()) {
                if *r == old {
                    *r = new;
                }
            }
        }
        let mut host = Hosting {
            windows: &mut self.windows,
            roots: &mut self.roots,
            top: &mut self.top,
            kept: self.kept.as_mut(),
        };
        let mut driver = Driver::new(&self.engine, &mut self.scene, &*self.clock, &mut self.drive)
            .hosted(&mut host);
        act(&mut driver).map_err(failed)
    }

    fn load(&mut self, files: &[QmlFile], entry: &str) -> Result<()> {
        self.compile_files(files, false)?;
        let obj = self
            .engine
            .create_from_url(key_of(entry), Some(self.driver), Vec::new())
            .map_err(|e| failed(format!("cannot load {entry}: {e}")))?;
        // `createObject(driver)`: an item becomes a visual child.
        ljos_quick::add_data(&self.engine, self.driver, obj).map_err(failed)?;
        self.roots.push(obj);
        self.device.loaded(
            &self.engine,
            self.clock.now(),
            entry,
            &self.compiled_from,
            self.ahead,
        );
        self.settle()?;
        self.take_rest();
        self.rest_due = None;
        Ok(())
    }

    /// Compiles `files` when they are not what the engine runs: what a
    /// scenario gave since the last load is made from then on. `kept`: a
    /// file the reload session refuses is the engine's reload error, for
    /// what is made of the files to meet, rather than this step's failure.
    fn compile_files(&mut self, files: &[QmlFile], kept: bool) -> Result<()> {
        let mut wanted: BTreeMap<String, String> = files
            .iter()
            .map(|f| (f.name.clone(), f.source.clone()))
            .collect();
        wanted.insert(format!("{DRIVER}.qml"), self.driver_source.to_owned());
        if wanted != self.compiled_from {
            self.write_scripts(&wanted)?;
            // A scenario that reloads compiles through its reload session.
            match self.reload_compile(&wanted) {
                Ok(true) => {}
                Ok(false) => {
                    let source = compile(&wanted, self.controls_style.as_ref(), self.lowered)?;
                    self.engine.set_component_source(source);
                }
                // The engine runs what it ran: what was given is made
                // from it again next time, and refused again.
                Err(_) if kept && self.engine.last_reload_error().is_some() => {
                    self.engine
                        .set_component_text_compiler(Some(text::compiler(&wanted)));
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
            self.engine
                .set_component_text_compiler(Some(text::compiler(&wanted)));
            self.compiled_from = wanted;
            if self.ahead {
                let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
                self.compiled_ahead(&names)?;
            }
        }
        Ok(())
    }

    /// Puts the scenario's scripts on its disk, at the paths their
    /// `file:///` URLs name. What the program compiles is read from
    /// `files`; this copy is for what reads a script as a file at run
    /// time, as a WorkerScript does, and the modules it imports beside it.
    /// A shader file is put there too, as its item reads it when it runs.
    fn write_scripts(&self, files: &BTreeMap<String, String>) -> Result<()> {
        let mut scripts = files
            .iter()
            .filter(|(name, _)| is_script(name) || is_shader(name))
            .peekable();
        // A scenario that left its sandbox for the real disk (roots it
        // watches, a shipped application) may still compile files with
        // no script in them.
        if scripts.peek().is_none() {
            return Ok(());
        }
        let env = ljos_platform::Platform::of(&self.engine).env();
        // Only into the scenario's own directory, never the machine's root.
        let root = std::path::Path::new("/");
        if env.real(root).map_err(failed)? == root {
            return Err(failed(
                "the scenario has no directory of its own for its scripts",
            ));
        }
        for (name, source) in scripts {
            let path = env
                .real(std::path::Path::new(&format!("/{name}")))
                .map_err(|e| failed(format!("{name}: {e}")))?;
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| failed(format!("{name}: {e}")))?;
            }
            std::fs::write(&path, source).map_err(|e| failed(format!("{name}: {e}")))?;
        }
        Ok(())
    }

    fn open_window(&mut self, name: &str) -> Result<()> {
        let obj = self
            .engine
            .create_from_url(key_of(name), None, Vec::new())
            .map_err(|e| failed(format!("cannot open {name}: {e}")))?;
        self.roots.push(obj);
        self.windows.push(obj);
        ljos_quick::roots::RootSwaps::of(&self.engine).shows(&self.engine, None, obj);
        // As an application that opens windows beside the first: what a
        // reload makes again of this one goes in its window.
        let remade = Rc::clone(&self.remade);
        self.engine
            .remake_on_reload(obj, move |engine, old, new| {
                ljos_quick::roots::adopt(engine, old, new);
                ljos_quick::roots::RootSwaps::of(engine).shows(engine, Some(old), new);
                remade.borrow_mut().push((old, new));
            })
            .map_err(failed)?;
        self.settle()
    }

    /// What an application does that makes its interface again: a new
    /// root, put in the window of the old one by the host before its next
    /// frame.
    fn put_in_window(&mut self, name: &str, old: &str) -> Result<std::result::Result<(), String>> {
        let old = self.find(old)?;
        let new = self
            .engine
            .create_from_url(key_of(name), None, Vec::new())
            .map_err(|e| failed(format!("cannot make {name}: {e}")))?;
        if let Err(e) = ljos_quick::roots::replace_root(&self.engine, old, new) {
            self.engine.destroy(new);
            return Ok(Err(e.to_string()));
        }
        self.settle().map(Ok)
    }

    /// As an application that makes a window's `Document` before the
    /// window does: the object is made, given to a scope of the window's
    /// own, and the root is made in that scope.
    fn open_window_given(&mut self, name: &str, title: &str) -> Result<()> {
        let made = fixtures::document(&self.engine, title).map_err(failed)?;
        let window = self.engine.window_scope();
        self.engine
            .set_singleton_in::<fixtures::Document>(window, made)
            .map_err(failed)?;
        let obj = self
            .engine
            .in_window_scope(window, || {
                self.engine.create_from_url(key_of(name), None, Vec::new())
            })
            .map_err(|e| failed(format!("cannot open {name}: {e}")))?;
        self.given = Some(made);
        self.roots.push(obj);
        self.windows.push(obj);
        self.settle()
    }

    /// An object path below the loaded roots ([`ljos_drive::find`]).
    fn find(&self, path: &str) -> Result<ObjectId> {
        ljos_drive::find(&self.engine, &self.roots, path).map_err(failed)
    }

    /// The object and property a dotted path names: `anchors.margins` is
    /// one (flattened) property of the item; `foo.bar` where `foo` holds an
    /// object is `bar` of that object; `Accessible.name` is `name` of the
    /// object that type attaches.
    fn owner(&self, obj: ObjectId, prop: &str) -> Result<(ObjectId, String)> {
        let mut obj = obj;
        let mut rest = prop;
        loop {
            if self.engine.property_index(obj, rest).is_ok() {
                return Ok((obj, rest.to_owned()));
            }
            let Some((head, tail)) = rest.split_once('.') else {
                return Ok((obj, rest.to_owned()));
            };
            let next = match self.engine.read_by_name(obj, head).as_object() {
                Some(next) => Some(next),
                None => self.attached(obj, head),
            };
            match next {
                Some(next) => {
                    obj = next;
                    rest = tail;
                }
                None => match self.further(obj, rest) {
                    Some((next, tail)) => {
                        obj = next;
                        rest = tail;
                    }
                    None => return Ok((obj, rest.to_owned())),
                },
            }
        }
    }

    /// The object further along `rest` than its first name: the one a
    /// member of a group holds (`up.indicator.x`), or an element of a list
    /// by its number (`children.0.visible`), and the path that is left.
    fn further<'p>(&self, obj: ObjectId, rest: &'p str) -> Option<(ObjectId, &'p str)> {
        for (at, _) in rest.match_indices('.') {
            let (head, tail) = (&rest[..at], &rest[at + 1..]);
            if self.engine.property_index(obj, head).is_err() {
                continue;
            }
            match self.engine.read_by_name(obj, head) {
                LjosValue::List(items) => {
                    let (index, after) = tail.split_once('.')?;
                    let next = items.get(index.parse::<usize>().ok()?)?.as_object()?;
                    return Some((next, after));
                }
                held => {
                    if let Some(next) = held.as_object() {
                        return Some((next, tail));
                    }
                }
            }
        }
        None
    }

    /// A write to a member of a value type (`font.pixelSize`) as the write
    /// of the whole value with that member changed, which is what QML does.
    /// Anything else comes back as it was.
    fn member_write(&self, owner: ObjectId, prop: String, v: LjosValue) -> (String, LjosValue) {
        if self.engine.property_index(owner, &prop).is_ok() {
            return (prop, v);
        }
        let whole = prop.split_once('.').and_then(|(head, member)| {
            let meta = self.engine.meta_of(owner)?;
            let ty = meta.property(meta.property_index(head)?)?.ty.clone();
            let changed = self
                .engine
                .read_by_name(owner, head)
                .with_member(&ty, member, &v)?;
            Some((head.to_owned(), changed))
        });
        whole.unwrap_or((prop, v))
    }

    /// The object the type `name` attaches to `obj`, made on first use as
    /// QML makes it. Type names are capitalised; properties are not.
    fn attached(&self, obj: ObjectId, name: &str) -> Option<ObjectId> {
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let attacher = self.engine.lookup_type_any(name)?;
        self.engine.attached_object(obj, &attacher).ok()
    }

    fn to_qml(&self, v: &Value) -> Result<LjosValue> {
        Ok(match v {
            Value::Null => LjosValue::Null,
            Value::Bool(b) => LjosValue::Bool(*b),
            Value::Number(n) => match n.as_i64().and_then(|i| i32::try_from(i).ok()) {
                Some(i) => LjosValue::Int(i),
                None => LjosValue::Real(n.as_f64().unwrap_or(f64::NAN)),
            },
            Value::String(s) => LjosValue::string(s.as_str()),
            Value::Array(items) => LjosValue::list(
                items
                    .iter()
                    .map(|i| self.to_qml(i))
                    .collect::<Result<_>>()?,
            ),
            // A JS object literal, made by JS so that it is one.
            Value::Object(_) => self.engine.eval_js(&format!("({v})")).map_err(failed)?,
        })
    }

    /// As the Qt driver's `ser`: what `JSON.stringify` would give, colours
    /// as their `#rrggbb` text.
    fn to_json(&self, v: &LjosValue) -> Value {
        // Whole numbers print as integers, as `JSON.stringify` does.
        let num = |n: f64| {
            if n.fract() == 0.0 && n.abs() < 9.0e15 {
                json!(n as i64)
            } else {
                Number::from_f64(n).map_or_else(|| Value::String(n.to_string()), Value::Number)
            }
        };
        match v {
            LjosValue::Undefined | LjosValue::Null => Value::Null,
            LjosValue::Bool(b) => Value::Bool(*b),
            LjosValue::Int(i) => json!(i),
            LjosValue::Real(r) => num(*r),
            LjosValue::String(s) | LjosValue::Url(s) => Value::String(s.to_string()),
            LjosValue::Color(c) => Value::String(c.to_string()),
            LjosValue::Enum(e) => json!(e.value),
            LjosValue::Point(p) => json!({"x": num(p.x), "y": num(p.y)}),
            LjosValue::IntPoint(p) => json!({"x": p.x, "y": p.y}),
            LjosValue::Size(s) => json!({"width": num(s.width), "height": num(s.height)}),
            LjosValue::Rect(r) => json!({
                "x": num(r.x), "y": num(r.y), "width": num(r.width), "height": num(r.height)
            }),
            LjosValue::List(items) => Value::Array(items.iter().map(|i| self.to_json(i)).collect()),
            LjosValue::Map(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(k, v)| (k.to_string(), self.to_json(v)))
                    .collect(),
            ),
            LjosValue::Font(_)
            | LjosValue::Vector2d(_)
            | LjosValue::Vector3d(_)
            | LjosValue::Vector4d(_)
            | LjosValue::Quaternion(_)
            | LjosValue::Js(_)
            | LjosValue::Custom(_)
            | LjosValue::Object(_) => self.js_json(v),
        }
    }

    /// Values only JavaScript can describe, through `JSON.stringify`.
    fn js_json(&self, v: &LjosValue) -> Value {
        match self
            .engine
            .invoke_by_name(self.driver, "toJson", std::slice::from_ref(v))
        {
            Ok(LjosValue::String(s)) => {
                serde_json::from_str(s.as_str()).unwrap_or(Value::Object(Map::new()))
            }
            _ => Value::String(self.engine.to_js_string(v).to_string()),
        }
    }

    /// Lets `ms` pass on the test clock as the scene driver does, also
    /// stopping when a saved file's quiet time ends, to reload it there.
    fn advance(&mut self, ms: u64) -> Result<()> {
        let mut advance = Advance::new(&*self.clock, ms).map_err(failed)?;
        let from = self.clock.now();
        let started = std::time::Instant::now();
        let mut stops = 0_u64;
        // Every step ends settled, so the scene's next wake is known: a
        // settle here would make a frame with nothing new, and take back
        // the next frame a held press asked for.
        self.drive(|d| d.finish_promised())?;
        loop {
            // A worker and a server answer on the wall clock: they are given
            // the time before each stop, so what the application sent at one
            // timer can be answered before the next fires.
            // Not past the point where it gives up below, which waits for
            // the wait to end.
            let give_up = crate::watchdog::time_left()
                .map(|left| std::time::Instant::now() + left.saturating_sub(TIME_PASSING_GIVES_UP));
            self.drive(|d| d.let_workers_run(&advance, give_up))?;
            self.rest_after_grace(advance.end());
            let due = self.reload_due();
            if !self.drive(|d| d.let_live_sources_run(&advance, due, give_up))? {
                let passed = self.clock.now() - from;
                return Err(failed(slow_time(ms, passed, started.elapsed(), stops)));
            }
            let stop = advance
                .stop(&self.engine, &*self.clock, self.drive.wake, due)
                .map_err(failed)?;
            if stop.is_none() {
                return Ok(());
            }
            stops += 1;
            if advance.stopped_for_something_due() {
                self.wakes += 1;
            }
            self.reload_if_due()?;
            self.drive(|d| d.finish_promised())?;
            self.settle()?;
            // A scene whose every frame is slow lets time pass slowly but
            // never hangs; it fails here as itself, saying how far it got,
            // rather than having the watchdog name only the step.
            if let Some(left) = crate::watchdog::time_left()
                && left < TIME_PASSING_GIVES_UP
            {
                let passed = self.clock.now() - from;
                return Err(failed(slow_time(ms, passed, started.elapsed(), stops)));
            }
        }
    }

    /// Each frame as one touch event of what changed since the last, as
    /// the shell gives the scene a pass's touches.
    fn touch_frames(&mut self, frames: &[super::TouchFrame]) -> Result<()> {
        use ljos_quick::touch::{TouchEvent, TouchPhase};
        // A device's panel reads one finger.
        let one_finger = frames.iter().all(|f| f.len() <= 1);
        if !one_finger {
            self.device
                .cannot_follow("touches the window with more than one finger");
        }
        let mut down: Vec<(u32, f64, f64)> = Vec::new();
        for frame in frames.iter().chain(std::iter::once(&Vec::new())) {
            let now = self.clock.now();
            let event = |id: u32, phase, x, y| TouchEvent {
                id: PointerId(u64::from(id) + 1),
                phase,
                pos: kurbo::Point::new(x, y),
                time: now,
            };
            let mut events = Vec::new();
            for &(id, x, y) in &down {
                if !frame.iter().any(|f| f.0 == id) {
                    events.push(event(id, TouchPhase::End, x, y));
                }
            }
            for &(id, x, y) in frame {
                match down.iter().find(|d| d.0 == id) {
                    Some(d) if (d.1, d.2) == (x, y) => {}
                    Some(_) => events.push(event(id, TouchPhase::Move, x, y)),
                    None => events.push(event(id, TouchPhase::Begin, x, y)),
                }
            }
            if one_finger {
                for e in &events {
                    let touch = match e.phase {
                        TouchPhase::Begin => device::Touch::Down,
                        TouchPhase::Move => device::Touch::Move,
                        _ => device::Touch::Up,
                    };
                    self.device.touched(now, touch, e.pos.x, e.pos.y);
                }
            }
            if !events.is_empty() {
                self.scene.touch_event(&self.engine, &events);
                self.settle()?;
            }
            down.clone_from(frame);
        }
        Ok(())
    }

    /// A click of the left button with `held` down, where it is: no
    /// move first, as a test's click is.
    fn tap_holding(&mut self, held: Modifiers, x: f64, y: f64) -> Result<()> {
        self.drive(|d| {
            let now = d.now();
            d.send_pointer(&PointerEvent::press(x, y, now).with_modifiers(held));
            d.send_pointer(&PointerEvent::release(x, y, now).with_modifiers(held));
            d.settle()
        })
    }

    fn pointer(&mut self, step: PointerStep, x: f64, y: f64) -> Result<()> {
        let touch = match step {
            PointerStep::Press => device::Touch::Down,
            PointerStep::Move => device::Touch::Move,
            PointerStep::Release => device::Touch::Up,
        };
        self.device.touched(self.clock.now(), touch, x, y);
        let at = Point::new(x, y);
        self.drive(|d| {
            match step {
                PointerStep::Press => d.press(at, MouseButtons::LEFT),
                PointerStep::Move => d.move_to(at),
                PointerStep::Release => d.release(at, MouseButtons::LEFT),
            }
            .map(|_| ())
        })
    }

    /// The press goes to the window system: the scene lets go of it.
    fn pointer_taken(&mut self) -> Result<()> {
        self.drive(|d| {
            let now = d.now();
            d.send_pointer(&PointerEvent::cancel(now));
            d.settle()
        })
    }

    /// The tree as steps see it: role words, names and nesting.
    fn a11y(&self) -> A11yNode {
        // The window is named by its title, as the shell tells it.
        let sys = ljos_controls::WindowSystem::of(&self.engine);
        let name = self
            .roots
            .iter()
            .find_map(|r| sys.spec(&self.engine, *r))
            .map(|s| s.title)
            .unwrap_or_default();
        ljos_drive::a11y::tree(&self.scene, name)
    }

    /// The first node, in tree order, with this role and name.
    fn accessible_key(&self, role: &str, name: &str) -> Option<NodeKey> {
        ljos_drive::a11y::node(&self.scene, role, name)
    }

    fn grab(&mut self) -> Result<Vec<u8>> {
        self.drive(|d| d.grab(RasterConfig::default()))
    }
}

/// The host's part a scenario plays around each settle.
struct Hosting<'a> {
    windows: &'a mut Vec<ObjectId>,
    roots: &'a mut Vec<ObjectId>,
    top: &'a mut ljos_dev::Top,
    kept: Option<&'a mut Vec<KeptPicture>>,
}

/// A frame's picture, or why the reference renderer could not draw it.
type KeptPicture = std::result::Result<ljos_render::RgbaImage, String>;

/// The pixel at `x`, `y` in each kept picture. A frame that was not drawn
/// fails the lot: what it showed is unknown, so no step may pass over it.
fn kept_pixels_at(kept: &[KeptPicture], x: u32, y: u32) -> Result<Vec<[u8; 4]>> {
    kept.iter()
        .enumerate()
        .map(|(i, p)| match p {
            Ok(p) if x < p.width && y < p.height => Ok(p.pixel(x, y)),
            Ok(p) => Err(failed(format!(
                "{x}, {y} is outside the window's picture, which is {} by {}",
                p.width, p.height
            ))),
            Err(e) => Err(failed(format!(
                "picture {} of {} was not drawn: {e}",
                i + 1,
                kept.len()
            ))),
        })
        .collect()
}

impl Host for Hosting<'_> {
    /// The host's part of [`Live::put_in_window`]: each window of its own
    /// shows the root asked for, at its size, and the old root goes.
    fn before_frame(&mut self, engine: &Engine, _: &mut QuickScene) {
        let swaps = ljos_quick::roots::RootSwaps::of(engine);
        if !swaps.is_pending() {
            return;
        }
        for i in 0..self.windows.len() {
            let (shown, gone) = swaps.swap_in(engine, self.windows[i], &mut |_, _| true);
            self.windows[i] = shown;
            // A root that stands for the window shown stays the root of
            // what the scenario made; one that is gone gives its place to
            // what the window shows now.
            for r in self.roots.iter_mut() {
                if gone.contains(r) {
                    *r = shown;
                }
            }
        }
    }

    /// A root asked for in a window of its own during a frame (a
    /// `ShellLoader` that took another shell) is shown before the settle
    /// ends, as a host shows it at its next frame.
    fn wants_frame(&self, engine: &Engine) -> bool {
        let swaps = ljos_quick::roots::RootSwaps::of(engine);
        self.windows.iter().any(|w| swaps.is_pending_for(*w))
    }

    /// After a frame: what its creation jobs cost goes to the `top`
    /// overlay while it is shown. Hidden, the report is left where it is,
    /// for the inspector's measurements.
    fn after_frame(&mut self, engine: &Engine, scene: &mut QuickScene) {
        if self.top.visible() {
            let report = scene.take_incubation_report().unwrap_or_default();
            self.top.record(engine, &report);
        }
        if let (Some(kept), Some(snapshot)) = (self.kept.as_deref_mut(), scene.snapshot()) {
            let picture = ljos_render::VelloCpuReference::new(RasterConfig::default())
                .render(&ljos_render::FrameView::new(snapshot, 1.0));
            kept.push(picture.map_err(|e| e.to_string()));
        }
    }
}

impl Backend for LjosBackend {
    fn name(&self) -> &'static str {
        "ljos"
    }

    fn load(&mut self, files: &[QmlFile], entry: &str) -> Result<()> {
        if self.live.is_none() {
            let mut live = Self::start(self.without_js)?;
            self.configure(&mut live)?;
            self.live = Some(live);
            // An inspector connected before anything was loaded reads
            // this application's log from its first message.
            if let (Some(rig), Some(live)) = (&mut self.inspector, &self.live) {
                rig.attach(live)?;
            }
            // Before the scenario's first object: a reload knows only
            // what was made while it was noted.
            if self.watching
                && let Some(live) = self.live.as_mut()
            {
                reload::Rig::install(live);
            }
            if let (Some((name, text)), Some(live)) = (self.theme.take(), self.live.as_mut()) {
                live.start_theme(&name, text);
            }
        }
        self.live()?.load(files, entry)
    }

    fn set(&mut self, object: &str, property: &str, value: &Value) -> Result<()> {
        self.desktop_only("sets a property");
        let live = self.live()?;
        let obj = live.find(object)?;
        let (owner, prop) = live.owner(obj, property)?;
        let v = live.to_qml(value)?;
        let (prop, v) = live.member_write(owner, prop, v);
        live.engine
            .write_by_name(owner, &prop, v)
            .map_err(|e| failed(format!("cannot set {property}: {e}")))?;
        live.settle()
    }

    fn bind(&mut self, object: &str, property: &str, expression: &str) -> Result<()> {
        self.desktop_only("binds a property");
        let live = self.live()?;
        let obj = live.find(object)?;
        // Sloppy mode, so `with` can put the object's properties in scope,
        // exactly as a binding written inside the object would see them.
        // The host evaluates scripts in strict mode, so the sloppy function
        // comes from the `Function` constructor.
        let body = format!("return function () {{ with (self) {{ return ({expression}); }} }};");
        let body = Value::String(body).to_string();
        let maker = live
            .engine
            .eval_js(&format!("new Function(\"self\", {body})"))
            .map_err(|e| failed(format!("cannot compile {expression:?}: {e}")))?;
        live.engine
            .invoke_by_name(
                live.driver,
                "bindWith",
                &[LjosValue::Object(obj), LjosValue::string(property), maker],
            )
            .map_err(failed)?;
        live.settle()
    }

    fn get(&mut self, object: &str, property: &str) -> Result<Value> {
        let live = self.live()?;
        let obj = live.find(object)?;
        let (owner, prop) = live.owner(obj, property)?;
        if live.engine.property_index(owner, &prop).is_err()
            && let Some((head, members)) = prop.split_once('.')
        {
            // A member of a value type (`childrenRect.x`, `font.pixelSize`):
            // the value is a copy, so read it whole and pick the member out.
            let whole = live.to_json(&live.engine.read_by_name(owner, head));
            return Ok(members
                .split('.')
                .try_fold(whole, |v, m| match (&v, m) {
                    // A list has a length, as it has in a binding.
                    (Value::Array(items), "length") => Some(Value::from(items.len())),
                    _ => v.get(m).cloned(),
                })
                .unwrap_or(Value::Null));
        }
        let v = live.engine.read_by_name(owner, &prop);
        Ok(live.to_json(&v))
    }

    fn call(&mut self, object: &str, method: &str, args: &[Value]) -> Result<Value> {
        self.desktop_only("calls a method");
        let live = self.live()?;
        let obj = live.find(object)?;
        let args = args
            .iter()
            .map(|a| live.to_qml(a))
            .collect::<Result<Vec<_>>>()?;
        let emit = || (live.engine.emit_by_name(obj, method, &args)).map(|()| LjosValue::Undefined);
        // A signal is called as a method is, and calling it emits it.
        let out = match live.engine.find_member(obj, method) {
            Some(MemberIndex::Signal(_)) => emit(),
            // The host's own, which goes past what a script is refused.
            None if method == "destroy" => {
                live.engine.destroy(obj);
                Ok(LjosValue::Undefined)
            }
            _ => match live.engine.invoke_by_name(obj, method, &args) {
                Err(EngineError::UnknownMethod { .. })
                    if live.engine.signal_index(obj, method).is_ok() =>
                {
                    emit()
                }
                r => r,
            },
        }
        .map_err(|e| failed(format!("cannot call {method}: {e}")))?;
        let out = live.to_json(&out);
        live.settle()?;
        // What the call asked the user's session for (a ShellLoader's
        // `reload()`) is taken as the host's next frames take it.
        live.user_qml_answer()?;
        Ok(out)
    }

    fn exists(&mut self, object: &str) -> Result<bool> {
        let live = self.live()?;
        Ok(live.find(object).is_ok())
    }

    fn advance(&mut self, ms: u64) -> Result<()> {
        self.live()?.advance(ms)
    }

    fn click(&mut self, role: &str, name: &str) -> Result<()> {
        self.input(
            Device::CannotFollow("clicks a control by its role and name"),
            |b| {
                // A user's click: a pointer in the middle of the control, so
                // whatever covers it there takes the click, as on screen. One a
                // user could not click there (disabled, outside the window) is
                // not clicked, and the step goes on, as the user would.
                let live = b.live()?;
                live.drive(|d| match d.click_accessible(role, name) {
                    Err(DriveError::Refused { .. }) => Ok(()),
                    r => r,
                })?;
                // What the click asked the user's session for (a ShellLoader's
                // `reload()`) is taken as the host's next frames take it.
                live.user_qml_answer()
            },
        )
    }

    fn key(&mut self, chord: &str) -> Result<()> {
        self.key_hold(chord, 0)
    }

    fn pointer(&mut self, step: PointerStep, x: f64, y: f64) -> Result<()> {
        self.input(Device::Follows, |b| {
            let before = b.drags_out_started();
            b.live()?.pointer(step, x, y)?;
            // The window system took the press for the drag it carries now,
            // as the shell's windows let it go (`LjosView::pointer_taken`).
            if b.drags_out_started() != before {
                b.live()?.pointer_taken()?;
            }
            Ok(())
        })
    }

    fn a11y_tree(&mut self) -> Result<A11yNode> {
        let live = self.live()?;
        live.drive(|d| d.listen())?;
        Ok(live.a11y())
    }

    fn log(&mut self) -> Result<Vec<LogEntry>> {
        // A load that failed before anything was made has an empty log.
        Ok(self
            .live
            .as_ref()
            .map(|l| l.log.borrow().clone())
            .unwrap_or_default())
    }

    fn grab(&mut self) -> Result<Vec<u8>> {
        self.live()?.grab()
    }

    fn device_picture(&mut self, width: u32, height: u32) -> Result<ljos_render::RgbaImage> {
        let live = self.live()?;
        let side = |v: u32| {
            u16::try_from(v)
                .map_err(|_| failed(format!("a panel {v} pixels wide is past a device's")))
        };
        let (w, h) = (side(width)?, side(height)?);
        live.device.draw(live.clock.now(), w, h).map_err(failed)
    }

    fn kept_pixels(&mut self, x: u32, y: u32) -> Result<Vec<[u8; 4]>> {
        let kept = self
            .live()?
            .kept
            .as_ref()
            .ok_or_else(|| failed("no pictures of the window are kept"))?;
        kept_pixels_at(kept, x, y)
    }

    fn as_input(&mut self) -> Option<&mut dyn Input> {
        Some(self)
    }

    fn as_assistive(&mut self) -> Option<&mut dyn Assistive> {
        Some(self)
    }

    fn as_files(&mut self) -> Option<&mut dyn Files> {
        Some(self)
    }

    fn as_environment(&mut self) -> Option<&mut dyn Environment> {
        Some(self)
    }

    fn as_platform(&mut self) -> Option<&mut dyn Platform> {
        Some(self)
    }

    fn as_application(&mut self) -> Option<&mut dyn Application> {
        Some(self)
    }

    fn as_reload(&mut self) -> Option<&mut dyn Reload> {
        Some(self)
    }

    fn as_probes(&mut self) -> Option<&mut dyn Probes> {
        Some(self)
    }

    fn as_tooling(&mut self) -> Option<&mut dyn Tooling> {
        Some(self)
    }
}

impl Input for LjosBackend {
    fn key_hold(&mut self, chord: &str, repeats: u32) -> Result<()> {
        self.input(Device::CannotFollow("presses a key"), |b| {
            let chord = Chord::parse(chord).map_err(failed)?;
            b.live()?.drive(|d| d.chord(&chord, repeats))
        })
    }

    fn key_state(&mut self, chord: &str, down: bool) -> Result<()> {
        self.input(Device::CannotFollow("presses or releases a key"), |b| {
            let chord = Chord::parse(chord).map_err(failed)?;
            b.live()?.drive(|d| {
                if down {
                    d.key_down(&chord)
                } else {
                    d.key_up(&chord)
                }
            })
        })
    }

    fn send_key_to(&mut self, chord: &str, path: &str) -> Result<()> {
        self.input(Device::CannotFollow("sends a key to an item"), |b| {
            let chord = Chord::parse(chord).map_err(failed)?;
            let live = b.live()?;
            let item = live.find(path)?;
            let ev = ljos_quick::KeyEvent::press(chord.key)
                .with_modifiers(chord.modifiers)
                .with_text(chord.text);
            ljos_quick::send_input(&live.engine, item, &ljos_quick::Input::Key(ev));
            live.settle()
        })
    }

    fn window_active(&mut self, active: bool) -> Result<()> {
        self.input(
            Device::CannotFollow("makes the window active or inactive"),
            |b| {
                let live = b.live()?;
                live.scene.set_window_active(&live.engine, active);
                live.settle()
            },
        )
    }

    fn touch(&mut self, x: f64, y: f64) -> Result<()> {
        self.input(Device::Follows, |b| {
            // The step is a click of the mouse where it is, as the oracle's
            // is ("taps … with a finger" is the touch screen's).
            let live = b.live()?;
            let now = live.clock.now();
            live.device.touched(now, device::Touch::Down, x, y);
            live.device.touched(now, device::Touch::Up, x, y);
            live.drive(|d| {
                let now = d.now();
                d.send_pointer(&PointerEvent::press(x, y, now).with_id(ljos_drive::FINGER));
                d.send_pointer(&PointerEvent::release(x, y, now).with_id(ljos_drive::FINGER));
                d.settle()
            })
        })
    }

    fn click_holding(&mut self, modifiers: &str, x: f64, y: f64) -> Result<()> {
        self.input(Device::CannotFollow("clicks with keys held"), |b| {
            let held = parse_modifiers(modifiers).map_err(failed)?;
            b.live()?.tap_holding(held, x, y)
        })
    }

    fn touch_frames(&mut self, frames: &[super::TouchFrame]) -> Result<()> {
        self.input(Device::Follows, |b| b.live()?.touch_frames(frames))
    }

    fn wheel(&mut self, at: (f64, f64), by: super::WheelBy) -> Result<()> {
        self.input(Device::CannotFollow("turns a wheel"), |b| {
            let by = match by {
                super::WheelBy::Notches(x, y) => Wheel::Notches(x, y),
                super::WheelBy::Pixels(x, y) => Wheel::Pixels(x, y),
            };
            b.live()?
                .drive(|d| d.wheel(Point::new(at.0, at.1), by).map(|_| ()))
        })
    }

    // The move to where the wheel turns holds the keys too, as a mouse
    // moved with Ctrl down does.
    fn wheel_holding(&mut self, modifiers: &str, at: (f64, f64), by: super::WheelBy) -> Result<()> {
        self.input(Device::CannotFollow("turns a wheel with keys held"), |b| {
            let held = parse_modifiers(modifiers).map_err(failed)?;
            b.live()?.drive(|d| {
                let t = d.now();
                let buttons = d.state.buttons;
                d.send_pointer(&PointerEvent::moved(at.0, at.1, buttons, t).with_modifiers(held));
                let ev = match by {
                    super::WheelBy::Notches(x, y) => WheelEvent::notches(at.0, at.1, x, y, t),
                    super::WheelBy::Pixels(x, y) => WheelEvent::pixels(at.0, at.1, x, y, t),
                };
                d.send_wheel(&ev.with_modifiers(held));
                d.settle()
            })
        })
    }

    fn type_text(&mut self, text: &str) -> Result<()> {
        self.input(Device::CannotFollow("types text"), |b| {
            b.live()?.drive(|d| d.type_text(text))
        })
    }

    fn type_chord(&mut self, chord: &str, text: &str) -> Result<()> {
        self.input(Device::CannotFollow("types a chord"), |b| {
            let mut chord = Chord::parse(chord).map_err(failed)?;
            chord.text = text.to_owned();
            b.live()?.drive(|d| d.chord(&chord, 0))
        })
    }

    fn click_button(&mut self, button: super::OtherButton, x: f64, y: f64) -> Result<()> {
        self.input(
            Device::CannotFollow("clicks a button other than the left"),
            |b| {
                let which = match button {
                    super::OtherButton::Right => MouseButtons::RIGHT,
                    super::OtherButton::Middle => MouseButtons::MIDDLE,
                };
                b.live()?.drive(|d| d.click(Point::new(x, y), which, 1))
            },
        )
    }

    fn clicks(&mut self, count: u8, x: f64, y: f64) -> Result<()> {
        // One click is a tap; more, a double click, a device's finger has no
        // count of.
        let follow = match count {
            1 => Device::Follows,
            _ => Device::CannotFollow("clicks more than once in a row"),
        };
        self.input(follow, |b| {
            let live = b.live()?;
            if count == 1 {
                let now = live.clock.now();
                live.device.touched(now, device::Touch::Down, x, y);
                live.device.touched(now, device::Touch::Up, x, y);
            }
            live.drive(|d| d.click(Point::new(x, y), MouseButtons::LEFT, count.into()))
        })
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<()> {
        self.input(Device::Follows, |b| {
            let (from, to) = (Point::new(from.0, from.1), Point::new(to.0, to.1));
            let live = b.live()?;
            let now = live.clock.now();
            live.device
                .touched(now, device::Touch::Down, from.x, from.y);
            for p in ljos_drive::steps_between(from, to) {
                live.device.touched(now, device::Touch::Move, p.x, p.y);
            }
            live.device.touched(now, device::Touch::Up, to.x, to.y);
            live.drive(|d| d.drag(from, to))
        })
    }

    fn drag_holding(&mut self, modifiers: &str, from: (f64, f64), to: (f64, f64)) -> Result<()> {
        self.input(Device::CannotFollow("drags with keys held"), |b| {
            let held = parse_modifiers(modifiers).map_err(failed)?;
            let (from, to) = (Point::new(from.0, from.1), Point::new(to.0, to.1));
            b.live()?.drive(|d| d.drag_holding(held, from, to))
        })
    }

    fn compose(&mut self, text: &str) -> Result<()> {
        self.input(
            Device::CannotFollow("composes text with an input method"),
            |b| {
                let live = b.live()?;
                // With no editor in focus the input method has nowhere to compose;
                // the scenario says what it expects of that.
                live.drive(|d| d.preedit(text, None).map(|_| ()))
            },
        )
    }

    fn input_method_holds(&mut self, held: &super::HeldText) -> Result<()> {
        let now = ljos_quick::ImeText {
            text: held.text.clone(),
            anchor: held.anchor,
            cursor: held.cursor,
            compose: held.compose.clone(),
        };
        self.input(Device::CannotFollow("gives the input method text"), |b| {
            b.live()?.drive(|d| d.ime_text(&now).map(|_| ()))
        })
    }

    fn commit(&mut self, text: &str) -> Result<()> {
        self.input(
            Device::CannotFollow("commits text from an input method"),
            |b| b.live()?.drive(|d| d.commit(text).map(|_| ())),
        )
    }

    fn input_method_geometry(&mut self) -> Result<Option<super::InputMethodGeometry>> {
        let live = self.live()?;
        let rect = |r: kurbo::Rect| [r.x0, r.y0, r.width(), r.height()];
        Ok(live
            .scene
            .ime_geometry(&live.engine)
            .map(|g| super::InputMethodGeometry {
                editor: rect(g.editor),
                cursor: rect(g.cursor),
                composing: g.composing.into_iter().map(rect).collect(),
            }))
    }
}

impl Assistive for LjosBackend {
    fn a11y_focus(&mut self, role: &str, name: &str) -> Result<()> {
        self.desktop_only("focuses a control through accessibility");
        let live = self.live()?;
        live.drive(|d| d.listen())?;
        let key = live
            .accessible_key(role, name)
            .ok_or_else(|| failed(format!("no {role:?} named {name:?}")))?;
        // A node may refuse; the scenario says what it expects of that.
        live.scene.accessible_focus(&live.engine, key);
        live.settle()
    }

    fn a11y_act(&mut self, role: &str, name: &str, action: super::A11yAction) -> Result<()> {
        self.desktop_only("acts on a control through accessibility");
        use ljos_quick::AccessibleAction as To;
        let live = self.live()?;
        live.drive(|d| d.listen())?;
        let key = live
            .accessible_key(role, name)
            .ok_or_else(|| failed(format!("no {role:?} named {name:?}")))?;
        let action = match action {
            super::A11yAction::Press => {
                let now = live.clock.now();
                live.scene.accessible_press(&live.engine, key, now);
                return live.settle();
            }
            super::A11yAction::ShowOnScreen => To::ShowOnScreen,
            super::A11yAction::Expand => To::Expand,
            super::A11yAction::Collapse => To::Collapse,
            super::A11yAction::Increase => To::Increase,
            super::A11yAction::Decrease => To::Decrease,
            super::A11yAction::SetValue(to) => To::SetValue(to),
            super::A11yAction::Scroll { dx, dy, page } => match (dx, dy) {
                (0, 1..) => To::ScrollDown { page },
                (0, _) => To::ScrollUp { page },
                (1.., _) => To::ScrollRight { page },
                _ => To::ScrollLeft { page },
            },
        };
        // A node may refuse; the scenario says what it expects of that.
        live.scene.accessible_action(&live.engine, key, action);
        live.settle()
    }

    fn a11y_text(&mut self, role: &str, name: &str, action: super::A11yTextAction) -> Result<()> {
        self.desktop_only("edits text through accessibility");
        use ljos_quick::AccessibleTextAction as To;
        let live = self.live()?;
        live.drive(|d| d.listen())?;
        let key = live
            .accessible_key(role, name)
            .ok_or_else(|| failed(format!("no {role:?} named {name:?}")))?;
        let value = live
            .scene
            .accessibility_tree()
            .get(key)
            .and_then(|d| d.text.as_ref())
            .map(|t| t.value.clone())
            .unwrap_or_default();
        // The scenario counts characters; the tree counts bytes.
        let byte = |n: usize| {
            value
                .char_indices()
                .nth(n)
                .map_or(value.len(), |(at, _)| at)
        };
        let action = match action {
            super::A11yTextAction::Select(from, to) => To::Select {
                anchor: byte(from),
                cursor: byte(to),
            },
            super::A11yTextAction::ReplaceSelection(text) => To::ReplaceSelection(text),
            super::A11yTextAction::SetValue(text) => To::SetValue(text),
        };
        // A node may refuse; the scenario says what it expects of that.
        live.scene.accessible_text_action(&live.engine, key, action);
        live.settle()
    }
}

/// As `ljos run` does for a module it finds: its files answer to the
/// address a build gives them, for pictures and for what else loads them.
fn mount_module(engine: &ljos_engine::Engine, address: &str, dir: &str) {
    let platform = ljos_platform::Platform::of(engine);
    if let Ok(dir) = platform.env().real(std::path::Path::new(dir)) {
        platform.mount_resources(address, dir.clone());
        ljos_quick::ImageStore::of(engine).mount_resources(address, dir);
    }
}

impl Files for LjosBackend {
    fn text_file(&mut self, name: &str, text: &str) -> Result<()> {
        self.platform.write(name, text)?;
        if let Some(dir) = name.strip_suffix("qmldir")
            && (dir.is_empty() || dir.ends_with('/'))
            && let Some(module) = ljos_front::discover::qmldir(text)
        {
            let dir = (module.address(""), format!("/{dir}"));
            match self.live.as_ref() {
                Some(live) => mount_module(&live.engine, &dir.0, &dir.1),
                None => self.module_dirs.push(dir),
            }
        }
        // A text file may be a picture too (an SVG). Only the picture store
        // sees this copy: the platform's files stay writable.
        let url = format!("file:///{name}");
        match self.live.as_ref() {
            Some(live) => {
                ljos_quick::ImageStore::of(&live.engine).register_resource(url, text.as_bytes())
            }
            None => self.image_texts.push((url, text.as_bytes().to_vec())),
        }
        Ok(())
    }

    fn user_file(&mut self, path: &str, text: &str) -> Result<()> {
        self.platform
            .write(&format!("{}/{path}", fake_platform::HOME), text)
    }

    fn system_folder(&mut self, at: &str, from: &std::path::Path) -> Result<()> {
        self.platform.copy_folder(at, from)
    }

    fn read_text_file(&mut self, name: &str) -> Result<Option<String>> {
        if let Some(live) = self.live.as_ref() {
            fake_platform::settle_writes(&live.engine);
        }
        self.platform.read(name)
    }

    fn file_size(&mut self, name: &str) -> Result<Option<u64>> {
        if let Some(live) = self.live.as_ref() {
            fake_platform::settle_writes(&live.engine);
        }
        self.platform.size(name)
    }

    // Scenario files live at `file:///<name>`, so a picture beside them
    // does too; nothing is written to disk.
    fn resource(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        let url = format!("file:///{name}");
        match self.live.as_ref() {
            Some(live) => {
                ljos_platform::Platform::of(&live.engine).register_resource(&url, bytes.to_vec());
                ljos_quick::ImageStore::of(&live.engine).register_resource(url, bytes.to_vec());
            }
            None => self.resources.push((url, bytes.to_vec())),
        }
        Ok(())
    }
}

impl Application for LjosBackend {
    fn open_window(&mut self, files: &[QmlFile], name: &str) -> Result<()> {
        let live = self.live()?;
        live.compile_files(files, true)?;
        live.open_window(name)
    }

    fn put_in_window(&mut self, name: &str, old: &str) -> Result<std::result::Result<(), String>> {
        self.live()?.put_in_window(name, old)
    }

    fn watch_roots(&mut self, roots: &[String], entries: &[String]) -> Result<()> {
        self.live()?.watch_roots(roots, entries, &[])
    }

    fn watch_roots_aliased(
        &mut self,
        roots: &[String],
        entries: &[String],
        aliases: &[(String, String)],
    ) -> Result<()> {
        self.live()?.watch_roots(roots, entries, aliases)
    }

    fn save_on_disk(&mut self, name: &str, text: Option<&str>) -> Result<()> {
        self.live()?.save_on_disk(name, text)
    }

    fn user_qml_file(&mut self, name: &str, text: Option<&str>) -> Result<()> {
        self.live()?.user_qml_file(name, text.map(str::as_bytes))
    }

    fn user_qml_rename(&mut self, from: &str, to: &str) -> Result<()> {
        self.live()?.user_qml_rename(from, to)
    }

    fn user_qml_bytes(&mut self, name: &str, bytes: Option<&[u8]>) -> Result<()> {
        self.live()?.user_qml_file(name, bytes)
    }

    fn user_qml_link_out(&mut self, name: &str) -> Result<()> {
        self.live()?.user_qml_link_out(name)
    }

    fn user_qml_dir_made_again(&mut self) -> Result<()> {
        self.live()?.user_qml_dir_made_again()
    }

    fn user_qml_dir_read(&mut self) -> Result<()> {
        self.live()?.user_qml_dir_read()
    }

    fn user_qml_left_alone(&mut self, wall: std::time::Duration) -> Result<()> {
        self.live()?.user_qml_left_alone(wall)
    }

    fn user_qml_modules(&mut self, dir: &str) -> Result<()> {
        self.live()?.user()?.modules = Some(dir.to_owned());
        Ok(())
    }

    fn user_qml_own_theme(&mut self) -> Result<()> {
        self.live()?.user()?.own_theme = true;
        Ok(())
    }

    fn user_qml_unwatched(&mut self) -> Result<()> {
        self.live()?.user()?.watch = false;
        Ok(())
    }

    fn user_qml_read_once(&mut self) -> Result<()> {
        let user = self.live()?.user()?;
        user.watch = false;
        user.when_asked = false;
        Ok(())
    }

    fn user_qml_read_again(&mut self) -> Result<()> {
        self.live()?.user_qml_read_again()
    }

    fn run_with_user_qml(
        &mut self,
        files: &[QmlFile],
        entry: &str,
        built_from: &[(String, String)],
        sources: bool,
    ) -> Result<()> {
        self.live()?
            .run_with_user_qml_at(entry, files, built_from, sources, false)
    }

    fn run_with_user_qml_in_window(&mut self, files: &[QmlFile], entry: &str) -> Result<()> {
        self.live()?
            .run_with_user_qml_at(entry, files, &[], true, true)
    }

    fn run_built_ahead(&mut self, entry: &str) -> Result<()> {
        self.live()?.run_built_ahead(entry)
    }

    fn plugin_file(&mut self, name: &str, text: &str) -> Result<()> {
        self.live()?.plugin_file(name, text)
    }

    fn plugin_url(&mut self, name: &str) -> Result<String> {
        self.live()?.plugin_url(name)
    }

    fn plugin_link_out(&mut self, name: &str, target: &str) -> Result<()> {
        self.live()?.plugin_link_out(name, target)
    }

    fn outside_file(&mut self, name: &str, text: &str) -> Result<()> {
        self.live()?.outside_file(name, text)
    }

    fn outside_url(&mut self, name: &str) -> Result<String> {
        self.live()?.outside_url(name)
    }

    fn windows_of_their_own(&mut self) -> Result<()> {
        self.windows_of_their_own = true;
        if let Some(live) = self.live.as_ref() {
            // A Window made before the host was set is an item for good.
            let system = ljos_controls::WindowSystem::of(&live.engine);
            if !system.windows(&live.engine).is_empty() {
                return Err(failed(
                    "windows are said to be platform windows before any Window is made",
                ));
            }
            system.set_host(|| {});
        }
        Ok(())
    }

    fn application_windows(&mut self) -> Result<Vec<String>> {
        let live = self.live()?;
        let engine = &live.engine;
        let mut shown = live.windows.clone();
        for w in ljos_controls::WindowSystem::of(engine).windows(engine) {
            let visible = engine.read_by_name(w, "visible").to_boolean();
            if visible && !shown.contains(&w) {
                shown.push(w);
            }
        }
        Ok(shown
            .into_iter()
            .map(|w| {
                engine
                    .to_js_string(&engine.read_by_name(w, "objectName"))
                    .to_string()
            })
            .collect())
    }

    fn user_qml_seen(&mut self) -> Result<super::UserSeen> {
        self.live()?.user_qml_seen()
    }

    fn open_window_given(&mut self, name: &str, title: &str) -> Result<()> {
        self.live()?.open_window_given(name, title)
    }

    fn given_title(&mut self) -> Result<String> {
        let live = self.live()?;
        let given = live
            .given
            .ok_or_else(|| failed("the application gave no window a Document"))?;
        fixtures::title(&live.engine, given).map_err(failed)
    }

    fn bindings_when_read(&mut self) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "bindings are said to be worked out when read before the QML is loaded",
            ));
        }
        self.bindings_when_read = true;
        Ok(())
    }

    fn script_heap_limit(&mut self, bytes: usize) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "the script heap is limited before the QML is loaded",
            ));
        }
        self.script_heap_limit = Some(bytes);
        Ok(())
    }

    fn worker_time_limit(&mut self, ms: u64) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "the worker time limit is given before the QML is loaded",
            ));
        }
        self.worker_time_limit = Some(std::time::Duration::from_millis(ms));
        Ok(())
    }

    fn running_workers(&mut self) -> Result<usize> {
        let live = self.live()?;
        // A WorkerScript destroyed in the last step goes when the engine
        // settles; its workers with it.
        live.settle()?;
        Ok(ljos_platform::running_workers(&live.engine))
    }

    fn panic_worker(&mut self, object: &str, message: &str) -> Result<()> {
        let live = self.live()?;
        let obj = live.find(object)?;
        if !ljos_platform::panic_worker(&live.engine, obj, message) {
            return Err(failed(format!("{object} has no worker")));
        }
        Ok(())
    }

    fn plugin_under(&mut self, dir: &str, quota: Option<usize>) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "a plugin is said to be one before the QML is loaded",
            ));
        }
        self.plugins.push((dir.to_owned(), quota));
        Ok(())
    }

    fn lazy_tree(&mut self, name: &str, delay_ms: u64, rows: &[(String, String)]) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "a tree model is given to the QML before it is loaded",
            ));
        }
        let tree = lazy::LazyTree::new(rows, Duration::from_millis(delay_ms));
        self.lazy_trees.push((name.to_owned(), tree));
        Ok(())
    }

    fn paged_model(&mut self, name: &str, total: usize, page: usize, delay_ms: u64) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "a list model is given to the QML before it is loaded",
            ));
        }
        let model = paged::PagedModel::new(total, page, Duration::from_millis(delay_ms));
        self.paged_models.push((name.to_owned(), model));
        Ok(())
    }

    fn reopen(&mut self) -> Result<()> {
        let live = self.live()?;
        let engine = &live.engine;
        let sys = ljos_controls::WindowSystem::of(engine);
        let shown = sys
            .windows(engine)
            .iter()
            .any(|w| sys.spec(engine, *w).is_some_and(|s| s.visible));
        ljos_controls::application_reopened(engine, shown);
        live.settle()
    }

    fn end(&mut self) -> Result<()> {
        let live = self.live()?;
        let engine = &live.engine;
        ljos_controls::WindowSystem::of(engine).ending(engine, &live.roots);
        live.settle()
    }

    fn quit_requested(&mut self) -> Result<bool> {
        Ok(self.live()?.engine.quit_requested())
    }

    fn started_with(&mut self, arguments: &[String]) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("the application has started already"));
        }
        let program = std::iter::once("ljos".to_owned());
        let args = program.chain(arguments.iter().cloned()).collect();
        self.apply_or_queue(HostSetting::Arguments(args))
    }

    fn panic_in(&mut self, object: &str, message: &str) -> Result<()> {
        let live = self.live()?;
        let obj = live.find(object)?;
        let message = message.to_owned();
        // A turn of the object's own code, as a host runs one: the panic
        // is caught where the turn ends.
        let _: Option<()> = live
            .engine
            .turn(Some(obj), move || std::panic::panic_any(message));
        live.settle()
    }

    fn application_fault(&mut self) -> Result<Option<ApplicationFault>> {
        let live = self.live()?;
        Ok(live.engine.application_fault().map(|f| ApplicationFault {
            kind: f.kind().to_owned(),
            message: f.message(),
        }))
    }
}

impl Reload for LjosBackend {
    fn watch_files(&mut self) {
        self.watching = true;
    }

    fn change_file(&mut self, name: &str, source: Option<&str>) -> Result<()> {
        self.desktop_only("changes a file once loaded");
        self.live()?.change_file(name, source)
    }

    fn empty_file(&mut self, name: &str) -> Result<()> {
        self.desktop_only("empties a file once loaded");
        self.live()?.empty_file(name)
    }

    fn finish_save(&mut self, _name: &str) -> Result<()> {
        self.live()?.finish_save()
    }

    fn change_resource(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        self.desktop_only("changes a resource once loaded");
        let url = format!("file:///{name}");
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).register_resource(&url, bytes.to_vec());
        ljos_quick::ImageStore::of(&live.engine).register_resource(url.clone(), bytes.to_vec());
        live.change_resource(url)
    }

    fn reload(&mut self) -> Result<()> {
        self.desktop_only("reloads the program");
        self.live()?.reload_flush()?;
        self.note_reload();
        Ok(())
    }

    fn reload_error(&mut self) -> Result<Option<super::ReloadFailure>> {
        let fault = self.live()?.engine.last_reload_error();
        Ok(fault.map(|f| super::ReloadFailure {
            file: f.file,
            line: f.line,
            message: f.message,
        }))
    }

    fn reload_count(&mut self) -> Result<u64> {
        self.live()?.reload_count()
    }

    fn change_theme(&mut self, name: &str, text: Option<&str>) -> Result<()> {
        self.desktop_only("changes the theme once loaded");
        match &mut self.live {
            Some(live) => live.change_theme(name, text),
            None => {
                self.theme = text.map(|t| (name.to_owned(), t.to_owned()));
                Ok(())
            }
        }
    }

    fn reload_generation(&mut self) -> Result<u64> {
        Ok(self.live()?.engine.reload_generation())
    }
}

impl Probes for LjosBackend {
    fn window_size(&mut self, width: f64, height: f64) -> Result<()> {
        let live = self.live()?;
        live.scene
            .set_viewport(kurbo::Rect::new(0.0, 0.0, width, height));
        // The driver is what the window shows, so it takes the window's
        // size, as a viewer sizes its root: `Window.width` of a loaded
        // plain root, and its `parent.width`, say the new size. A root
        // with a size of its own keeps it.
        let (engine, driver) = (&live.engine, live.driver);
        engine.batch(|| {
            for (prop, n) in [
                (ljos_quick::Item::WIDTH.index, width),
                (ljos_quick::Item::HEIGHT.index, height),
            ] {
                engine
                    .write(
                        driver,
                        prop,
                        LjosValue::Real(n),
                        ljos_engine::WriteKind::Layout,
                    )
                    .map_err(failed)?;
            }
            Ok::<_, BackendError>(())
        })?;
        live.settle()
    }

    fn compiled_code(&mut self, file: &str) -> Result<(bool, u64)> {
        let live = self.live()?;
        let source = live
            .engine
            .component_source()
            .ok_or_else(|| failed("no files are given"))?;
        let url = source.url(key_of(file));
        let ran = live.engine.aot_file(&url).unwrap_or(false);
        Ok((ran, live.engine.aot_stats().runs))
    }

    fn compiled_fallbacks(&mut self) -> Result<u64> {
        Ok(self.live()?.engine.aot_stats().fallbacks)
    }

    fn count_backdrops(&mut self) -> Result<()> {
        let live = self.live()?;
        live.scene.count_backdrops(true);
        live.backdrops = Some(ljos_render::BackdropFrame::default());
        Ok(())
    }

    fn backdrops_counted(&mut self) -> Result<ljos_render::BackdropFrame> {
        let live = self.live()?;
        let sum = live
            .backdrops
            .as_mut()
            .ok_or_else(|| failed("what the window's glass costs was not counted"))?;
        for f in live.scene.take_backdrop_frames() {
            *sum += f;
        }
        Ok(*sum)
    }

    fn count_timer_wakes(&mut self) -> Result<()> {
        let live = self.live()?;
        live.wakes_counted = Some(live.wakes);
        Ok(())
    }

    fn timer_wakes_since_counted(&mut self) -> Result<u64> {
        let live = self.live()?;
        let from = live
            .wakes_counted
            .ok_or_else(|| failed("the application's wakes were not counted"))?;
        Ok(live.wakes - from)
    }

    fn carries_no_js_engine(&mut self) -> Result<bool> {
        let engine = &self.live()?.engine;
        Ok(engine.without_js() && !engine.js_started())
    }

    fn scheduled(&mut self) -> Result<Vec<String>> {
        let live = self.live()?;
        let now = live.clock.now();
        let mut what = Vec::new();
        if let Some(t) = live.engine.next_timer_deadline() {
            what.push(format!(
                "a timer in {} ms",
                t.saturating_since(now).as_millis()
            ));
        }
        if let Some(t) = live.drive.wake {
            what.push(format!(
                "a frame in {} ms",
                t.saturating_since(now).as_millis()
            ));
        }
        let platform = ljos_platform::Platform::of(&live.engine);
        what.extend(platform.promises().iter().map(|p| {
            let busy = if p.busy { ", still busy" } else { "" };
            format!("an answer from the platform ({}{busy})", p.what)
        }));
        Ok(what)
    }

    fn first_frame(&mut self) -> Result<()> {
        let live = self.live()?;
        // That the frame waits is the behaviour; how long a desktop host
        // lets it is a budget a debug build on a busy runner can miss.
        ljos_quick::ImageStore::of(&live.engine)
            .wait_for_frame(&live.engine, Duration::from_secs(30));
        live.settle()
    }

    fn host_grab(&mut self, object: &str) -> Result<()> {
        let live = self.live()?;
        let item = live.find(object)?;
        let slot = Rc::new(RefCell::new(HostGrab::Waiting));
        let kept = slot.clone();
        let asked = ljos_quick::grab(&live.engine, item, move |_, picture| {
            *kept.borrow_mut() = match picture {
                Some(p) => HostGrab::Picture {
                    width: p.width(),
                    height: p.height(),
                    rgba: p.data().to_vec(),
                },
                None => HostGrab::Empty,
            };
        });
        if let Err(why) = asked {
            *slot.borrow_mut() = HostGrab::Refused(why.to_string());
        }
        self.host_grab = Some(slot);
        Ok(())
    }

    fn host_grabbed(&mut self) -> Result<HostGrab> {
        self.live()?.settle()?;
        match &self.host_grab {
            Some(slot) => Ok(slot.borrow().clone()),
            None => Err(failed("the host has not asked for a picture of an item")),
        }
    }

    fn kept_picture(&mut self, object: &str) -> Result<Option<(u32, u32)>> {
        let live = self.live()?;
        let obj = live.find(object)?;
        Ok(ljos_quick::kept_pixels(&live.engine, obj))
    }

    fn design_audit(&mut self, matrix: Option<&str>) -> Result<Value> {
        if matrix.is_none()
            && let Some(kept) = &self.audited
        {
            return Ok(kept.clone());
        }
        let live = self.live()?;
        let options = ljos_audit::Options {
            matrix: matrix
                .unwrap_or("current")
                .parse()
                .map_err(|e| failed(format!("{e}")))?,
            // Within an input's grace, what moved since is its doing.
            before: live.rest.clone().filter(|_| live.rest_due.is_none()),
            // The scenario's application is the test's own: acting on it
            // is what the acting checks' scenarios are about.
            act: true,
            ..ljos_audit::Options::desktop()
        };
        live.settle()?;
        let now = live.clock.now();
        let report = ljos_audit::audit(&live.engine, &mut live.scene, now, &options);
        // The acting checks framed the scene later than `now`; the
        // scenario's clock goes on from there rather than back.
        live.clock.set(report.until);
        live.settle()?;
        let report = report.json();
        if matrix.is_some() {
            self.audited = Some(report.clone());
        }
        Ok(report)
    }

    fn count_text_measures(&mut self) -> Result<()> {
        self.live()?.settle()?;
        self.measures_from = Some(ljos_quick::texts_measured());
        Ok(())
    }

    fn text_measures_counted(&mut self) -> Result<u64> {
        let from = self
            .measures_from
            .ok_or_else(|| BackendError::Failed("text measures were not being counted".into()))?;
        self.live()?.settle()?;
        Ok(ljos_quick::texts_measured() - from)
    }

    fn keyboard_modifiers(&mut self) -> Result<i64> {
        let live = self.live()?;
        Ok(i64::from(
            ljos_quick::keys::keyboard_modifiers(&live.engine).bits(),
        ))
    }

    fn pointer_cursor(&mut self) -> Result<i64> {
        // A shape that changed under the pointer shows at the frame.
        self.live()?.settle()?;
        Ok(i64::from(self.live()?.scene.cursor_shape()))
    }
}

impl Tooling for LjosBackend {
    fn run_tests(
        &mut self,
        files: &[QmlFile],
        run: &super::testrun::TestRun,
    ) -> Result<super::testrun::TestReport> {
        super::testrun::run_ljos(files, run)
    }

    fn inspector(&mut self, ask: &super::inspector::Ask) -> Result<()> {
        // An agent's tools may drive the app as the user does.
        self.desktop_only("asks the inspector");
        self.ask_inspector(ask)
    }

    fn inspector_seen(&mut self) -> Result<super::inspector::Seen> {
        self.seen_by_inspector()
    }

    fn top(&mut self, shown: bool) -> Result<()> {
        self.show_top(shown)
    }

    fn top_seen(&mut self) -> Result<super::top::TopSeen> {
        self.top_as_seen()
    }
}

/// The default font with the attributes a scenario names.
fn application_font(attrs: &[(String, String)]) -> Result<ljos_engine::Font> {
    let mut font = ljos_engine::Font::default();
    let bad = |k: &str, v: &str| BackendError::Failed(format!("{v:?} is not a font's {k}"));
    for (k, v) in attrs {
        let number = || v.parse::<f64>().map_err(|_| bad(k, v));
        let flag = || v.parse::<bool>().map_err(|_| bad(k, v));
        match k.as_str() {
            "family" => font.set_family(ljos_engine::Atom::from(v.as_str())),
            "pointSize" => {
                font.point_size = number()?;
                font.pixel_size = -1;
            }
            "pixelSize" => {
                font.pixel_size = number()? as i32;
                font.point_size = -1.0;
            }
            "weight" => font.weight = number()? as i32,
            "bold" => font.weight = if flag()? { 700 } else { 400 },
            "italic" => font.italic = flag()?,
            _ => return Err(BackendError::Failed(format!("a font has no {k:?}"))),
        }
    }
    Ok(font)
}

/// The application's clock of `Given each reading of the application's
/// clock takes ...`: the scenario's clock, and `cost` microseconds more for
/// each time it was read.
#[derive(Debug)]
struct ReadingCosts {
    clock: Arc<VirtualClock>,
    cost: u64,
    readings: std::sync::atomic::AtomicU64,
}

impl ljos_runtime::Clock for ReadingCosts {
    fn now(&self) -> ljos_runtime::Time {
        use std::sync::atomic::Ordering;
        let n = self.readings.fetch_add(1, Ordering::Relaxed) + 1;
        self.clock
            .now()
            .saturating_add(Duration::from_micros(n.saturating_mul(self.cost)))
    }
}

/// The clock of `Given JavaScript is timed by a clock ...`: a poll of the
/// interrupt moves it ten milliseconds, native work by `native`.
fn set_js_clock(engine: &Engine, native: Duration) -> Result<()> {
    use ljos_engine::JsTiming;
    let now = Rc::new(Cell::new(std::time::Instant::now()));
    engine
        .set_js_clock(Some(Rc::new(move |t| {
            match t {
                JsTiming::Poll => now.set(now.get() + Duration::from_millis(10)),
                JsTiming::NativeEnd => now.set(now.get() + native),
                _ => {}
            }
            now.get()
        })))
        .map_err(|e| failed(format!("the JS clock is not set: {e}")))
}

/// The soft limit is the hard one: what is asked of here is when a run is
/// stopped, and a warning before then would only fill the log.
fn set_js_slice(engine: &Engine, hard: Duration) -> Result<()> {
    engine
        .set_js_dispatch_budget(hard, hard)
        .map_err(|e| failed(format!("the limit on a run of JavaScript is not set: {e}")))
}

/// The clock of `Given JavaScript is timed by a clock ... loses the
/// processor ...`: a poll of the interrupt moves the thread's own time ten
/// milliseconds, and the wall clock `stall` more.
fn set_js_clock_stalled(engine: &Engine, stall: Duration) -> Result<()> {
    use ljos_engine::JsTiming;
    let wall = Rc::new(Cell::new(std::time::Instant::now()));
    let thread = Rc::new(Cell::new(wall.get()));
    engine
        .set_js_clock(Some(Rc::new(move |t| {
            if t == JsTiming::Poll {
                wall.set(wall.get() + Duration::from_millis(10) + stall);
                thread.set(thread.get() + Duration::from_millis(10));
            }
            if t == JsTiming::Thread {
                thread.get()
            } else {
                wall.get()
            }
        })))
        .map_err(|e| failed(format!("the JS clock is not set: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, source: &str) -> QmlFile {
        QmlFile {
            name: name.into(),
            source: source.into(),
        }
    }

    fn loaded(source: &str) -> LjosBackend {
        let mut b = LjosBackend::new();
        b.load(&[file("Main.qml", source)], "Main.qml")
            .expect("Main.qml loads");
        b
    }

    const PANEL: &str = r#"import Ljos.Ui
Rectangle { objectName: "root"; width: 20; height: 20; fill: "blue" }
"#;

    fn on_panel() -> LjosBackend {
        let mut b = LjosBackend::new();
        b.load(&[file("Main.ljos", PANEL)], "Main.ljos")
            .expect("Main.ljos loads");
        b
    }

    /// A step a device has no input for refuses its picture and names
    /// the step, rather than drawing the program as if it had not been
    /// taken.
    #[test]
    fn a_device_refuses_a_scenario_with_a_step_it_cannot_follow() {
        let mut b = on_panel();
        b.device_picture(20, 20).expect("nothing it cannot follow");

        b.set("root", "fill", &json!("red")).unwrap();
        let said = b.device_picture(20, 20).expect_err("a set").to_string();
        assert!(said.contains("sets a property"), "{said}");

        let mut b = on_panel();
        b.key("Space").unwrap();
        let said = b.device_picture(20, 20).expect_err("a key").to_string();
        assert!(said.contains("presses a key"), "{said}");

        let mut b = on_panel();
        b.wheel((10.0, 10.0), crate::backend::WheelBy::Notches(0.0, 1.0))
            .unwrap();
        let said = b.device_picture(20, 20).expect_err("a wheel").to_string();
        assert!(said.contains("turns a wheel"), "{said}");
    }

    /// A finger's touches are given to the device as its panel reads
    /// them; two fingers are more than it reads.
    #[test]
    fn a_device_follows_one_finger_and_refuses_two() {
        let mut b = on_panel();
        b.touch_frames(&[vec![(0, 5.0, 5.0)], vec![(0, 8.0, 5.0)]])
            .unwrap();
        assert_eq!(b.live().unwrap().device.noted(), 3, "down, move, up");
        b.device_picture(20, 20).expect("one finger is followed");
        b.clicks(1, 5.0, 5.0).unwrap();
        assert_eq!(b.live().unwrap().device.noted(), 5, "and a click, a tap");

        let mut b = on_panel();
        b.touch_frames(&[vec![(0, 5.0, 5.0), (1, 15.0, 15.0)]])
            .unwrap();
        let said = b.device_picture(20, 20).expect_err("two").to_string();
        assert!(said.contains("more than one finger"), "{said}");
    }

    /// A file whose `v` tier 1 runs with its own `f()` inlined.
    const INLINED: &str = r#"import QtQuick
Rectangle {
    width: 20; height: 20
    property int n: 0
    property int v: n == 0 ? 0 : f() + n
    color: v > 0 ? "red" : "blue"
    function f() { return 1 }
    TapHandler { onTapped: parent.n = 1 }
}
"#;

    /// What the compiled tiers give up on only as the program runs is
    /// refused for want of JavaScript as well as what they cannot load:
    /// `Main` gives its `Base` another `f()`, so the `v` a tap wakes is
    /// not the one tier 1 inlined and is left to QuickJS, which a device
    /// has not. The step fails and says so, rather than comparing a
    /// picture the program never finished.
    #[test]
    fn a_device_refuses_what_needs_javascript_once_a_tap_wakes_it() {
        let main = "import QtQuick\nBase { objectName: \"root\"; function f() { return 10 } }\n";
        let mut b = LjosBackend::new();
        b.load(
            &[file("Base.qml", INLINED), file("Main.qml", main)],
            "Main.qml",
        )
        .expect("Main.qml loads");
        b.device_picture(20, 20)
            .expect("nothing has needed JavaScript yet");
        b.clicks(1, 5.0, 5.0).unwrap();
        assert_eq!(b.get("root", "v").unwrap(), json!(11), "the desktop ran it");
        let Err(said) = b.device_picture(20, 20) else {
            panic!("the tap needs JavaScript, but the device drew the picture");
        };
        let said = said.to_string();
        assert!(said.contains("refused to run part of"), "{said}");
        assert!(said.contains(ljos_engine::NEEDS_JS), "{said}");
        assert!(said.contains("Base"), "{said}");
    }

    #[test]
    fn a_frame_not_drawn_fails_the_kept_pixels() {
        let red = ljos_render::RgbaImage {
            width: 1,
            height: 1,
            data: vec![255, 0, 0, 255],
        };
        let kept = vec![Ok(red.clone()), Err("out of memory".to_string()), Ok(red)];
        let err = kept_pixels_at(&kept, 0, 0).expect_err("a frame was not drawn");
        let said = err.to_string();
        assert!(
            said.contains("picture 2 of 3 was not drawn: out of memory"),
            "{said}"
        );
        assert_eq!(
            kept_pixels_at(&kept[..1], 0, 0).ok(),
            Some(vec![[255, 0, 0, 255]])
        );
    }

    const BINDING: &str = r#"import QtQuick
Item {
    objectName: "root"
    property int a: 1
    property int b: a + 1
    function twice(n) { return n * 2 }
    Item { objectName: "kid"; width: parent.width / 2 }
}
"#;

    #[test]
    fn a_heavy_handler_finishes_whatever_the_machines_speed() {
        // A handler that does a quarter of a second of wall-clock work in
        // one dispatch (a Canvas paint that reads its pixels back in a
        // loop does more, in a debug build) must run to its last line:
        // the budget of a frame-driven host would stop it mid-handler on
        // a slow machine and the scenario's later properties would keep
        // their defaults.
        let mut b = loaded(
            r#"import QtQuick
Item {
    objectName: "root"
    property bool done: false
    function work() {
        var until = Date.now() + 250
        while (Date.now() < until) { }
        done = true
    }
}
"#,
        );
        b.call("root", "work", &[]).unwrap();
        assert_eq!(b.get("root", "done").unwrap(), json!(true));
    }

    #[test]
    fn a_scenario_reads_only_the_declarations_beside_its_javascript() {
        let files: BTreeMap<String, String> = [
            ("Main.qml", "import QtQuick\nItem {}\n"),
            ("logic/calc.js", "function add(a, b) { return a + b }\n"),
            (
                "logic/calc.d.ts",
                "export declare function add(a: number, b: number): number;\n",
            ),
            ("logic/lone.d.ts", "export declare const n: number;\n"),
            ("calc.d.ts", "export declare const m: number;\n"),
            ("logic/calc.d.mts", "export declare const k: number;\n"),
        ]
        .into_iter()
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .collect();
        let project = project_of(&files, None, false);
        let mut read: Vec<&str> = project.declarations().map(|(path, _)| path).collect();
        read.sort_unstable();
        assert_eq!(read, ["logic/calc.d.ts"]);
    }

    /// A scenario's fonts end with it, whatever its handlers do when the
    /// fonts are put back: the next scenario, on the same thread, starts
    /// with the bundled font only. A handler that loads the font again
    /// when its family stops resolving to it would otherwise load it into
    /// the fresh engine, as the scenario ends.
    #[test]
    fn a_scenario_s_handlers_load_no_fonts_once_it_has_ended() {
        let family = || ljos_engine::Font {
            family: "Ljos Alternate Test".into(),
            ..ljos_engine::Font::default()
        };
        let name = "LjosAlternateTest-Regular.ttf";
        let font = std::fs::read(
            crate::checkout::root()
                .join("features/text/fonts")
                .join(name),
        )
        .unwrap();
        ljos_quick::set_text_engine(ljos_quick::TextEngine::new());
        let mut b = LjosBackend::new();
        b.as_files().unwrap().resource(name, &font).unwrap();
        b.load(
            &[file(
                "Main.qml",
                r#"import QtQuick
Item {
    objectName: "root"
    FontInfo { id: info; font.family: "Ljos Alternate Test" }
    property string family: info.family
    FontLoader { source: "LjosAlternateTest-Regular.ttf" }
    FontLoader { id: again }
    onFamilyChanged: if (family !== "Ljos Alternate Test") again.source = "LjosAlternateTest-Regular.ttf"
}
"#,
            )],
            "Main.qml",
        )
        .unwrap();
        b.advance(100).unwrap();
        assert_eq!(
            b.get("root", "family").unwrap(),
            json!("Ljos Alternate Test")
        );

        drop(b);
        let next = ljos_quick::font_info(&family());
        assert_ne!(&*next.family, "Ljos Alternate Test", "{next:?}");
    }

    #[test]
    fn nothing_works_before_a_load() {
        let mut b = LjosBackend::new();
        assert!(matches!(b.get("root", "a"), Err(BackendError::Failed(_))));
        assert!(b.log().unwrap().is_empty());
    }

    #[test]
    fn bindings_follow_and_break() {
        let mut b = loaded(BINDING);
        assert_eq!(b.get("root", "b").unwrap(), json!(2));
        b.set("root", "a", &json!(5)).unwrap();
        assert_eq!(b.get("root", "b").unwrap(), json!(6));
        b.set("root", "b", &json!(100)).unwrap();
        b.set("root", "a", &json!(8)).unwrap();
        assert_eq!(b.get("root", "b").unwrap(), json!(100));
    }

    #[test]
    fn bind_installs_a_binding_over_the_objects_properties() {
        let mut b = loaded(BINDING);
        b.bind("root", "b", "a * 10").unwrap();
        b.set("root", "a", &json!(3)).unwrap();
        assert_eq!(b.get("root", "b").unwrap(), json!(30));
    }

    #[test]
    fn methods_are_called_with_arguments() {
        let mut b = loaded(BINDING);
        assert_eq!(b.call("root", "twice", &[json!(21)]).unwrap(), json!(42));
    }

    #[test]
    fn roots_are_children_of_a_400_pixel_driver() {
        let mut b = loaded(BINDING);
        assert_eq!(b.get("root", "parent.width").unwrap(), json!(400));
        assert!(b.exists("root/kid").unwrap());
        assert!(!b.exists("root/nobody").unwrap());
    }

    #[test]
    fn unknown_properties_are_rejected() {
        let mut b = loaded(BINDING);
        assert!(matches!(
            b.set("root", "nothing", &json!(1)),
            Err(BackendError::Failed(_))
        ));
    }

    #[test]
    fn syntax_errors_reject_the_load() {
        let mut b = LjosBackend::new();
        let r = b.load(
            &[file(
                "Broken.qml",
                "import QtQuick\nItem { property int p: }\n",
            )],
            "Broken.qml",
        );
        assert!(matches!(r, Err(BackendError::Failed(_))), "{r:?}");
    }

    #[test]
    fn colours_read_as_lower_case_hex() {
        let mut b = loaded("import QtQuick\nRectangle { objectName: \"r\"; color: \"#0000FF\" }\n");
        assert_eq!(b.get("r", "color").unwrap(), json!("#0000ff"));
    }

    #[test]
    fn members_of_value_types_are_read_from_a_copy() {
        let mut b = loaded(
            r#"import QtQuick
Item {
    objectName: "root"
    property rect area: Qt.rect(1, 2, 30, 40)
}
"#,
        );
        assert_eq!(b.get("root", "area.width").unwrap(), json!(30));
        assert_eq!(b.get("root", "area.nothing").unwrap(), Value::Null);
    }

    #[test]
    fn time_is_virtual_and_fires_timers_at_their_deadlines() {
        let mut b = loaded(
            r#"import QtQuick
Item {
    objectName: "root"
    property int ticks: 0
    Timer { interval: 100; repeat: true; running: true; onTriggered: root.ticks++ }
    id: root
}
"#,
        );
        b.advance(350).unwrap();
        assert_eq!(b.get("root", "ticks").unwrap(), json!(3));
    }

    #[test]
    fn binding_loops_reach_the_log_as_warnings() {
        let mut b =
            loaded("import QtQuick\nItem { property int p: q + 1; property int q: p + 1 }\n");
        let log = b.log().unwrap();
        assert!(
            log.iter().any(
                |e| e.level == LogLevel::Warning && e.message.contains("Binding loop detected")
            ),
            "{log:?}"
        );
    }

    #[test]
    fn touches_reach_mouse_areas() {
        // The MouseArea is the root, so the test does not depend on how
        // declared children join the item tree.
        let mut b = loaded(
            r#"import QtQuick
MouseArea {
    objectName: "root"
    width: 100; height: 100
    property int clicks: 0
    onClicked: clicks++
}
"#,
        );
        b.touch(10.0, 10.0).unwrap();
        b.touch(150.0, 150.0).unwrap();
        assert_eq!(b.get("root", "clicks").unwrap(), json!(1));
    }

    #[test]
    fn grab_renders_the_window() {
        let mut b =
            loaded("import QtQuick\nRectangle { width: 10; height: 10; color: \"#ff0000\" }\n");
        let png = b.grab().unwrap();
        let image = ljos_render::RgbaImage::from_png(&png).unwrap();
        assert_eq!((image.width, image.height), (400, 400));
        assert_eq!(image.pixel(5, 5), [255, 0, 0, 255]);
        assert_eq!(image.pixel(50, 50)[3], 0);
    }

    const TOOLS: &str = r#"import QtQuick
Item {
    objectName: "root"
    width: 200; height: 100
    property int clicks: 0
    Item {
        objectName: "tools"
        x: 10; y: 10; width: 180; height: 40
        Accessible.role: Accessible.ToolBar
        Accessible.name: "Tools"
        Rectangle {
            objectName: "save"
            x: 5; y: 5; width: 80; height: 30
            Accessible.role: Accessible.Button
            Accessible.name: "Save"
            Accessible.description: "Writes the file"
            MouseArea { anchors.fill: parent; onClicked: root.clicks++ }
        }
    }
    id: root
}
"#;

    #[test]
    fn the_accessibility_tree_has_roles_names_and_nesting() {
        let mut b = loaded(TOOLS);
        let tree = b.a11y_tree().unwrap();
        assert_eq!(tree.role, "window");
        let save = tree.find("button", "Save").expect("the button");
        assert_eq!(save.object_name, "save");
        assert_eq!(save.description, "Writes the file");
        assert!(
            tree.parent_of("button", "Save")
                .unwrap()
                .is("toolbar", "Tools")
        );
        // The plain root item is not a node.
        assert_eq!(tree.children.len(), 1);
    }

    #[test]
    fn attached_properties_are_set_and_read_by_their_type_name() {
        let mut b = loaded(TOOLS);
        assert_eq!(b.get("save", "Accessible.name").unwrap(), json!("Save"));
        b.set("save", "Accessible.name", &json!("Store")).unwrap();
        let tree = b.a11y_tree().unwrap();
        assert!(tree.find("button", "Store").is_some());
        assert!(tree.find("button", "Save").is_none());
        // Once read, the tree follows later changes too.
        b.set("save", "Accessible.ignored", &json!(true)).unwrap();
        assert!(b.a11y_tree().unwrap().find("button", "Store").is_none());
    }

    #[test]
    fn clicks_find_the_control_by_role_and_name() {
        let mut b = loaded(TOOLS);
        b.click("button", "Save").unwrap();
        assert_eq!(b.get("root", "clicks").unwrap(), json!(1));
        assert!(matches!(
            b.click("button", "Open"),
            Err(BackendError::Failed(_))
        ));
    }

    const KEYS: &str = r#"import QtQuick
Item {
    objectName: "root"
    focus: true
    property string log: ""
    property bool lit: activeFocus
    Keys.onPressed: (event) => log += event.key + (event.isAutoRepeat ? "r " : " ")
    Keys.onReleased: (event) => log += "up "
}
"#;

    #[test]
    fn keys_reach_the_focus_item() {
        let mut b = loaded(KEYS);
        b.key("A").unwrap();
        assert_eq!(b.get("root", "log").unwrap(), json!("65 up "));
        b.key_hold("B", 2).unwrap();
        assert_eq!(b.get("root", "log").unwrap(), json!("65 up 66 66r 66r up "));
    }

    #[test]
    fn an_inactive_window_gets_no_keys() {
        let mut b = loaded(KEYS);
        assert_eq!(b.get("root", "lit").unwrap(), json!(true));
        b.window_active(false).unwrap();
        assert_eq!(b.get("root", "lit").unwrap(), json!(false));
        b.key("A").unwrap();
        assert_eq!(b.get("root", "log").unwrap(), json!(""));
        b.window_active(true).unwrap();
        b.key("A").unwrap();
        assert_eq!(b.get("root", "log").unwrap(), json!("65 up "));
    }
}
