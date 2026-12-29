//! Ljós UI: a Rust UI toolkit for malleable software, and the facade an
//! application is written against.
//!
//! Everything an application needs is here behind a small interface:
//! [`App`] is the start of an application (its modules, its compiled
//! components, its root, its windows), the [`prelude`] has the types a
//! native QML type is written with, and [`engine`] makes an [`Engine`]
//! with the standard modules registered for a host that assembles its
//! own start. With the `shell` feature, on by default, [`run`] is the
//! shell's loop under the builder. The workspace crates behind this
//! facade (`ljos_engine`, `ljos_quick`, `ljos_controls`,
//! `ljos_platform`, `ljos_shell`) stay usable directly, but their full
//! surfaces are internal in spirit: what is not re-exported here may
//! change without notice.
//!
//! A native type an application registers looks like this (see
//! `docs/MIGRATION.md` section 6 for the longer walk-through):
//!
//! ```
//! use ljos::prelude::*;
//!
//! #[derive(Default, LjosObject)]
//! #[ljos(module = "Example", name = "Counter")]
//! pub struct Counter {
//!     #[ljos(notify)]
//!     pub count: i32,
//! }
//!
//! #[ljos_impl]
//! impl Counter {
//!     #[ljos(signal)]
//!     fn bumped();
//!
//!     #[ljos(invokable)]
//!     fn increment(cx: &Cx) -> Result<(), EngineError> {
//!         let n = cx.get(Counter::COUNT)?;
//!         cx.set(Counter::COUNT, n + 1)
//!     }
//! }
//!
//! pub fn register(engine: &Engine) {
//!     engine.register_module(ljos::module!("Example" 1.0 => [Counter]));
//! }
//!
//! let engine = ljos::engine();
//! register(&engine);
//! let counter = engine.create_by_name("Example", "Counter", None).unwrap();
//! engine.invoke_by_name(counter, "increment", &[]).unwrap();
//! assert_eq!(engine.get(counter, Counter::COUNT), Ok(1));
//! ```
//!
//! The `register` function is the seam every native module sits at: the
//! toolkit's own modules register the same way, and a host (the shell, a
//! test, the gallery renderer) calls each module's `register` on the
//! Engine it made. Nothing else about a module needs to be public.
//!
//! A visual type that paints itself and takes keys, the wheel and focus
//! is written against [`item`]: its paint, key and wheel hooks, the
//! display list it paints into and the text layout it may use.
//!
//! Network access is a host service, reached as
//! `Platform::fetch(url, done)` ([`prelude::Platform`]): the fetch
//! runs on a thread of its own and `done` runs on the Engine thread.
//! The desktop shell installs an HTTPS-capable fetcher, so an
//! application run through [`App`] or [`run`] can fetch. A headless
//! host — a test, a renderer, another shell — installs its own with
//! `Platform::of(engine).set_fetcher(..)`, or keeps the default,
//! under which every fetch fails with
//! [`FetchError::NoNetwork`](prelude::FetchError).

/// What a native type is written with: the Engine and object model, the
/// value types, the derive and its `ljos_impl` and `ljos_singleton`
/// companions (with the [`Version`](prelude::Version) a singleton is
/// registered under), list and tree models for Rust-owned rows, the `Timer` a
/// host may run from Rust, the [`Item`](prelude::Item) a visual type extends
/// (`extends = Item` with a `#[ljos(base)]` field), the platform
/// services (fetch, settings, dialogs, permissions, the paths, opening a
/// URL, the badge, the clipboard) a type may ask the host for, with what
/// a host's own service takes and gives and the drags from other
/// applications ([`ExternalDrag`](prelude::ExternalDrag), carrying a
/// [`DragData`](prelude::DragData) and the source's
/// [`DragActions`](prelude::DragActions)) a host hands on, with the
/// [`DropAction`](prelude::DropAction) the application answers it
/// with, and what the
/// Engine's own
/// methods hand out: the [`Time`](prelude::Time) of `Engine::now`, the
/// [`TimerId`](prelude::TimerId) of `Engine::call_at`, the
/// [`ConnectionId`](prelude::ConnectionId) of `Engine::connect`, the
/// [`MetaRef`](prelude::MetaRef) of `Engine::meta_of`, the
/// [`Prop`](prelude::Prop) handles a derive makes (`Counter::COUNT`), the
/// [`Application`](prelude::Application) singleton (`Qt.application`),
/// the [`StyleHints`](prelude::StyleHints) object of [`style_hints`]
/// and the [`ColorScheme`](prelude::ColorScheme) of [`color_scheme`];
/// and the standard locations ([`Location`](prelude::Location), Qt's
/// `QStandardPaths`) a [`PathEnv`](prelude::PathEnv) is read with.
///
/// A field's `#[ljos(write = Self::name)]` is its setter: a
/// `fn(&self, T) -> Option<T>` every write goes through before it is
/// stored, from QML, a binding, an animation or Rust
/// (`Engine::write_by_name`, `Engine::set`). It returns the value to
/// store, which may be a clamped one, or `None` to refuse the write. It
/// runs for every write, one of the value already held included; nothing
/// hears of a write that leaves the value as it was.
///
/// A setter that has more to do, as a `WRITE` function in Qt may, takes
/// `fn(cx: &Cx, T) -> Option<T>` instead: `cx.this` is the object, and
/// what it writes to the object's other properties goes through their
/// own setters and is heard before the assignment returns. Writing its
/// own property from inside is refused with
/// [`EngineError::WriteInOwnSetter`](prelude::EngineError); what it
/// returns is what is stored.
///
/// ```
/// use ljos::prelude::*;
///
/// #[derive(Debug, Default, LjosObject)]
/// #[ljos(module = "Example", name = "Dial")]
/// pub struct Dial {
///     #[ljos(notify, write = Self::clamp_level)]
///     level: i32,
/// }
///
/// impl Dial {
///     fn clamp_level(&self, level: i32) -> Option<i32> {
///         Some(level.clamp(0, 10))
///     }
/// }
///
/// let engine = ljos::engine();
/// engine.register_module(ljos::module!("Example" 1.0 => [Dial]));
/// let dial = engine.create_by_name("Example", "Dial", None).unwrap();
/// engine.set(dial, Dial::LEVEL, 42).unwrap();
/// assert_eq!(engine.get(dial, Dial::LEVEL), Ok(10));
///
/// #[derive(Debug, Default, LjosObject)]
/// #[ljos(module = "Example", name = "Browser")]
/// pub struct Browser {
///     #[ljos(notify, write = Self::keep_root)]
///     root_path: Atom,
///     #[ljos(notify)]
///     error: Atom,
/// }
///
/// impl Browser {
///     // Any write, the path already open included, clears the error.
///     fn keep_root(cx: &Cx, path: Atom) -> Option<Atom> {
///         cx.set(Self::ERROR, Atom::default()).ok()?;
///         Some(path)
///     }
/// }
///
/// engine.register_module(ljos::module!("Example" 1.0 => [Browser]));
/// let browser = engine.create_by_name("Example", "Browser", None).unwrap();
/// engine.set(browser, Browser::ERROR, Atom::from("denied")).unwrap();
/// engine.set(browser, Browser::ROOT_PATH, Atom::default()).unwrap();
/// assert_eq!(engine.get(browser, Browser::ERROR), Ok(Atom::default()));
/// ```
#[cfg(not(target_arch = "wasm32"))]
pub mod prelude {
    pub use crate::task::Task;
    pub use ljos_controls::{Application, ApplicationState};
    pub use ljos_engine::{
        AsPassed, Atom, Color, ConnectionId, ContextId, Copied, Cx, Engine, EngineError,
        FollowedFiles, Handler, ItemModel, ItemTree, JsError, LjosList, LjosListModel, LjosObject,
        LjosSingleton, LjosType, LjosValue, LogEntry, LogLevel, MetaRef, ModelChange,
        ModelListener, ModelListeners, ModelSignals, ObjectId, Point, Promised, Prop, PropIndex,
        PropertyMap, QtObject, Quaternion, Rect, RowKey, ScopedEvent, ScopedSingleton, SignalIndex,
        SingletonScope, Size, Strings, Timer, TreeChange, TreeListener, TreeListeners, Url, Value,
        Vector3d, Version, WindowScope, invalid_model_index, list_model, ljos_impl, ljos_singleton,
        model_index, tree_model,
    };
    pub use ljos_platform::{
        BadgeService, ClipboardError, ClipboardImage, ClipboardMode, ClipboardService,
        DialogAnswer, DialogKind, DialogReply, DialogRequest, DialogService, DragActions, DragData,
        DropAction, DropActions, ExternalDrag, FakeSensors, FetchError, Fetcher, FileAccess,
        FileScope, Location, Measurement, Method, NameFilter, NoSensors, OpenUrlService, Opener,
        PathEnv, Permission, PermissionAnswer, PermissionService, PermissionStatus, Platform, Post,
        RecordedBadge, RecordedUrls, Request, Response, SensorKind, SensorRequest, SensorService,
        SensorSink, StandardPaths, encoded_url, external_drag, file_url, is_remote, url_path,
    };
    pub use ljos_quick::{ColorScheme, Item, StyleHints};
    pub use ljos_runtime::{Time, TimerId};
    // rename-qml: keep-start
    // The names from before the rename away from "QML", for one release.
    #[doc(hidden)]
    pub use ljos_engine::deprecated::*;
    // rename-qml: keep-end
}

#[cfg(not(target_arch = "wasm32"))]
pub mod accessible;
#[cfg(not(target_arch = "wasm32"))]
mod app;
#[cfg(feature = "build")]
#[cfg(not(target_arch = "wasm32"))]
pub mod build;
#[cfg(any(feature = "dev-qml", feature = "build"))]
#[cfg(not(target_arch = "wasm32"))]
mod compile;
#[cfg(feature = "dev-qml")]
#[cfg(not(target_arch = "wasm32"))]
pub mod dev;
#[cfg(not(target_arch = "wasm32"))]
pub mod item;
#[cfg(not(target_arch = "wasm32"))]
pub mod locale;
#[cfg(feature = "mcp")]
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
#[cfg(any(
    feature = "dev-qml",
    feature = "build",
    all(feature = "user-qml", feature = "shell")
))]
#[cfg(not(target_arch = "wasm32"))]
mod oracle {
    //! The [`EngineOracle`](ljos_oracle::EngineOracle), in a crate of its
    //! own so that a set's `compiler` module links it alone.
    pub use ljos_oracle::*;
}
#[cfg(feature = "dev")]
#[cfg(not(target_arch = "wasm32"))]
mod dev_sources;
/// Hot reload in a development build (the `dev` feature): what
/// [`Setup::watch`](crate::Setup) and its kin tell
/// [`Setup::on_reload`](crate::Setup), and the type oracles
/// [`Setup::watch_with`](crate::Setup) compiles against.
#[cfg(feature = "dev")]
#[cfg(not(target_arch = "wasm32"))]
pub mod reload {
    pub use ljos_dev::{AnyOracle, QtTypeOracle, TypeOracle};
    pub use ljos_shell::{Overlay, ReloadStats, Report};
}
/// Video a program makes or receives itself, shown by a `VideoOutput`,
/// a `Video` or a `VideoSink` (the `media` feature): a
/// [`media::VideoFrameInput`] takes frames from any thread and keeps the
/// newest. What a camera or a microphone captures reaches Rust through
/// [`media::tap_camera`] and [`media::tap_microphone`]. Sound plays through the system's output only with
/// `media-audio` (on by default); without it the sound library is not
/// linked and sound goes nowhere.
#[cfg(feature = "media")]
#[cfg(not(target_arch = "wasm32"))]
pub mod media {
    pub use ljos_media::{
        AudioFrame, CameraFrames, CameraInfo, CameraPosition, CameraService, CameraTap,
        CameraTapError, Capture, DecodeError, Decoder, FakeCameras, FakeMicrophones, FakeSpeaker,
        FrameError, LIVE_AHEAD, LiveFeed, LiveSound, LiveSoundError, MOVING_SIZE, MediaStream,
        MicrophoneInfo, MicrophoneSamples, MicrophoneService, MicrophoneTap, MicrophoneTapError,
        NoCameras, NoMicrophones, PixelFormat, Plane, StreamError, StreamFormat, StreamOptions,
        StridedPlane, VideoFrame, VideoFrameInput, VideoSink, YuvColour, YuvMatrix, cameras,
        microphones, moving_picture, play_live, set_cameras, set_microphones, tap_camera,
        tap_microphone, use_fake_devices, use_fake_speaker,
    };
}
#[cfg(feature = "render")]
#[cfg(not(target_arch = "wasm32"))]
pub mod render;
/// The parts the standard modules are registered in (docs/ARCHITECTURE.md
/// §5.5): what [`engine`] and the shell register, all of them, and what a
/// shaken program's registration names one by one, the ones its QML
/// reaches. A part's name is its path here: `quick::SHAPES` is
/// `ljos::registration::quick::SHAPES`.
#[cfg(not(target_arch = "wasm32"))]
pub mod registration {
    pub use ljos_controls::registration as controls;
    pub use ljos_platform::registration as platform;
    pub use ljos_quick::registration as quick;
    pub use ljos_styles::registration as styles;

    /// Parts kept whenever the first of a pair is, though the program
    /// names nothing of the second: `ljos_styles`' files draw the
    /// controls over `ljos_controls`' of the same keys (Material, macOS),
    /// so a program with the controls registers both. A shaken build
    /// registers each from its own packs, with only the style files its
    /// QML reaches (`ljos::build`, docs/research/14-tree-shaking.md §6.4).
    pub static FOLLOWS: &[(&str, &str)] = &[("controls::CONTROLS", "styles::STYLES")];
}
#[cfg(any(feature = "render", feature = "testing"))]
#[cfg(not(target_arch = "wasm32"))]
mod scene_error;
#[cfg(not(target_arch = "wasm32"))]
pub mod system;
#[cfg(not(target_arch = "wasm32"))]
pub mod task;
#[cfg(feature = "testing")]
#[cfg(not(target_arch = "wasm32"))]
pub mod testing;
#[cfg(feature = "dev-qml")]
#[cfg(not(target_arch = "wasm32"))]
mod texts;
#[cfg(not(target_arch = "wasm32"))]
pub mod types;

#[cfg(not(target_arch = "wasm32"))]
pub use app::{App, UpdateSlots, create_root, register_pack_files};

#[cfg(not(target_arch = "wasm32"))]
pub mod window;

/// Key events as a host delivers them, the application-wide key filters
/// that see each before a window's shortcuts and focused item, and the
/// modifiers held as the last key, pointer or wheel event said
/// ([`keys::keyboard_modifiers`]), for code run from a handler that has
/// no event at hand.
#[cfg(not(target_arch = "wasm32"))]
pub mod keys {
    pub use ljos_quick::keys::{
        KeyFilter, KeyFilterId, add_key_filter, key, keyboard_modifiers, remove_key_filter,
    };
    pub use ljos_quick::{KeyEvent, KeyKind, Modifiers};
}

/// A type of the application's own that loads one object as `Loader`
/// does (from a `Component` or a file, now or in the background, a
/// boundary of what it made): it implements [`loader::Loads`], calls
/// [`loader::watch`] and [`loader::start`] from its `on_complete` and
/// [`loader::set_source`] from its `setSource`, and is registered with
/// [`loader::register_loader`]. Its `Status` enumeration is
/// [`loader::loader_enums`].
#[cfg(not(target_arch = "wasm32"))]
pub mod loader {
    pub use ljos_quick::enums::{loader_enums, loader_status};
    pub use ljos_quick::loader::{
        CarriedCall, LoaderRun, Loads, migrate, note_child, register_loader, set_source, snapshot,
        start, watch,
    };
}

/// Input for a live window and input seen in an item, the user's or not
/// (ARCHITECTURE.md goal 2): [`input::post_input`] hands a window a
/// pointer, key or wheel event through the path the window system's takes,
/// [`input::send_input`] hands one item an event at once and says whether
/// it was taken, and [`input::watch_input`] tells of each one routed into
/// an item, with who gave it.
#[cfg(not(target_arch = "wasm32"))]
pub mod input {
    pub use ljos_quick::{
        Input, InputOrigin, InputWatch, KeyEvent, KeyKind, Modifiers, MouseButtons, PointerEvent,
        PointerKind, PointerSource, PostInputError, WatchedInput, WheelEvent, post_input,
        send_input, unwatch_input, watch_input,
    };
}

/// The components a build script packed with [`build::compile_dir`]
/// (the `build` feature, in `[build-dependencies]`), embedded in the
/// program: `include_qml!("qml.pack")` reads `$OUT_DIR/qml.pack` into a
/// [`MapSource`] for [`App::source`]. The program links no parser.
/// Panics only on a pack its own build did not write whole.
#[macro_export]
#[cfg(not(target_arch = "wasm32"))]
macro_rules! include_qml {
    ($name:literal) => {
        $crate::MapSource::from_static_pack(::core::include_bytes!(::core::concat!(
            ::core::env!("OUT_DIR"),
            "/",
            $name
        )))
        .expect("the QML pack this build wrote")
    };
}
/// The bindings and handlers a build script compiled to Rust with
/// [`build::compile_dirs_to_rust`] (the `build` feature), embedded in the
/// program: `include_compiled!("qml.rs")` includes `$OUT_DIR/qml.rs` and
/// is its table, for [`App::compiled`].
#[macro_export]
#[cfg(not(target_arch = "wasm32"))]
macro_rules! include_compiled {
    ($name:literal) => {{
        mod __ljos_compiled {
            ::core::include!(::core::concat!(::core::env!("OUT_DIR"), "/", $name));
        }
        __ljos_compiled::COMPILED
    }};
}

/// What code compiled from QML by an application's build runs with
/// ([`include_compiled!`]); only that code names it.
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_engine::aot;

/// The engine crate itself, for the paths the `LjosObject` derive,
/// `ljos_impl` and `ljos_singleton` generate in a crate that depends on
/// this facade alone (`::ljos::ljos_engine::…`); such a crate needs no
/// line of its own for them. Writing code against it directly bypasses
/// the curated surface.
#[doc(hidden)]
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_engine;
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_engine::log_to_stderr;
#[doc(hidden)]
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_engine::module;
/// What a shaken program was built with, and whether an update of its QML
/// fits it ([`App::update`], `ljos update`).
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_engine::update;
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_engine::{ComponentSource, Engine, MapSource, NodeId, ObjectId, ReloadError};
/// The headers the shared runtime and its module libraries export for
/// each other (docs/research/15-runtime-modules.md §3.2): what
/// `ljos_dylib::export_module!` writes into a module, and what the loader
/// checks before any of the module's code runs.
#[cfg(not(target_arch = "wasm32"))]
pub mod modules {
    pub use ljos_engine::{
        HEADER_VERSION, LoadableModule, LoadedModule, MODULE_MAGIC, MODULE_SYMBOL,
        MODULES_LOG_CATEGORY, ModuleHeader, ModuleStr, RUNTIME_MAGIC, RUNTIME_SYMBOL,
        RuntimeHeader, RuntimeLibrary, SetId, UriList, set_id_hex,
    };
}
/// Waits until every line [`log_to_stderr`] queued so far is written, at
/// most two seconds: what a host that opened the application with
/// [`App::build`] and writes its log to stderr calls before it ends, so
/// its last lines are not lost. [`App::run`] calls it itself.
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_runtime::stderr::flush as flush_log_to_stderr;

/// An Engine with the standard modules registered (QtQml, QtQuick,
/// QtQuick.Controls, with `media` QtMultimedia, with `pdf` QtQuick.Pdf, with `styles-*` those
/// styles, and what they pull in), ready for an application's own
/// `register` functions and its root component.
#[cfg(not(target_arch = "wasm32"))]
pub fn engine() -> Engine {
    let engine = Engine::new();
    ljos_quick::register(&engine);
    ljos_controls::register(&engine);
    ljos_styles::register(&engine);
    // QML compiled in this process chooses the platform's own style when
    // the program has it, as Qt does.
    #[cfg(any(feature = "dev-qml", feature = "user-qml"))]
    ljos_compiler::add_linked_styles(ljos_styles::style_names());
    #[cfg(feature = "media")]
    ljos_media::register(&engine);
    #[cfg(feature = "pdf")]
    ljos_pdf::register(&engine);
    register_web(&engine);
    engine
}

/// The web engine and WebRTC, which the shell does not know: an engine it
/// makes is given them before the application's own setup.
#[cfg(not(target_arch = "wasm32"))]
fn register_web(
    #[cfg_attr(
        not(any(feature = "webengine", feature = "webrtc")),
        allow(unused_variables)
    )]
    engine: &Engine,
) {
    #[cfg(feature = "webengine")]
    ljos_webengine::register(engine);
    #[cfg(feature = "webrtc")]
    ljos_webrtc::register(engine);
}

/// `setup`, on an engine that has what [`register_web`] gives.
#[cfg(feature = "shell")]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn with_web<M: Send + 'static>(
    setup: impl FnOnce(&mut ljos_shell::Setup<'_, M>) -> Result<ObjectId, ljos_shell::SetupError>
    + 'static,
) -> impl FnOnce(&mut ljos_shell::Setup<'_, M>) -> Result<ObjectId, ljos_shell::SetupError> + 'static
{
    move |shell| {
        register_web(shell.engine());
        setup(shell)
    }
}

/// The font families text is laid out with on this thread, sorted:
/// what `Qt.fontFamilies()` answers, for choosing a UI font from Rust
/// (a configured family, else the first of a list that is installed).
///
/// The answer depends on whether the text engine reads the system's
/// fonts, which [`run`] and [`App::run`] switch on
/// ([`ShellConfig::system_fonts`]) before anything of the application
/// runs. Ask from inside the application — a closure given to
/// [`App::register`], the setup closure ([`Setup::font_families`] is the
/// same) or later — not before `run`: there only the bundled font is
/// visible.
#[cfg(not(target_arch = "wasm32"))]
pub fn font_families() -> Vec<String> {
    ljos_quick::font_families()
}

/// The face `font` resolves to, as QML's `FontInfo` tells it
/// (`QFontInfo`): its family and style, and whether it is fixed-pitch,
/// judged by its characters' widths rather than by its name. Asked from
/// inside the application, as [`font_families`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn font_info(font: &item::Font) -> item::FaceInfo {
    ljos_quick::font_info(font)
}

/// The family the system sets fixed-pitch text in
/// (`QFontDatabase::systemFont(QFontDatabase::FixedFont)`): what the
/// family `"monospace"` resolves to, a terminal's default face. Asked from
/// inside the application, as [`font_families`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn fixed_font_family() -> String {
    ljos_quick::fixed_font_family()
}

/// The colour scheme the application follows: its own when it set one
/// (`Qt.styleHints.colorScheme`), else the system's. Tracked: a binding or
/// a native type's tracked read that asks follows a change of scheme.
#[cfg(not(target_arch = "wasm32"))]
pub fn color_scheme(engine: &Engine) -> prelude::ColorScheme {
    ljos_quick::color_scheme(engine)
}

/// `Qt.styleHints` (`Application.styleHints`): the object whose
/// [`StyleHints`](prelude::StyleHints) properties a native type reads,
/// and whose `colorScheme` it may write to choose the application's
/// scheme (`Qt.ColorScheme.Unknown` follows the system's again). `None`
/// only when the Engine cannot make it.
#[cfg(not(target_arch = "wasm32"))]
pub fn style_hints(engine: &Engine) -> Option<ObjectId> {
    ljos_quick::style_hints(engine)
}

/// Whether something asked to be made, by a `Loader` or anything that
/// incubates, is not made yet. Not tracked: frames run while it is true.
#[cfg(not(target_arch = "wasm32"))]
pub fn incubating(engine: &Engine) -> bool {
    ljos_quick::incubating(engine)
}

/// Whether the user asked for less motion
/// (`Qt.styleHints.accessibility.motionPreference`). Tracked: a binding
/// or a native type's tracked read that asks follows the setting.
#[cfg(not(target_arch = "wasm32"))]
pub fn reduced_motion(engine: &Engine) -> bool {
    ljos_quick::reduced_motion(engine)
}

/// Whether the user asked for solid backgrounds in place of translucent
/// ones (`Qt.styleHints.accessibility.reducedTransparency`). Tracked, as
/// [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn reduced_transparency(engine: &Engine) -> bool {
    ljos_quick::reduced_transparency(engine)
}

/// The contrast the user asked for
/// (`Qt.styleHints.accessibility.contrastPreference`). Tracked, as
/// [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn contrast(engine: &Engine) -> system::Contrast {
    ljos_quick::contrast(engine)
}

/// How much larger than written the user wants text
/// (`Qt.styleHints.accessibility.fontScale`), 1 for as written. Tracked,
/// as [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn font_scale(engine: &Engine) -> f64 {
    ljos_quick::font_scale(engine)
}

/// Whether a screen reader reads the application
/// (`Qt.styleHints.accessibility.screenReaderActive`). Tracked, as
/// [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn screen_reader_active(engine: &Engine) -> bool {
    ljos_quick::screen_reader_active(engine)
}

/// Whether shapes are to be outlined: the user asked for borders
/// (`Qt.styleHints.accessibility.showBorders`), or that nothing be told by
/// colour alone (`differentiateWithoutColor`). Tracked, as
/// [`reduced_motion`] is, by both: with one on, a change of the other may
/// run a read again that finds the same answer.
#[cfg(not(target_arch = "wasm32"))]
pub fn show_borders(engine: &Engine) -> bool {
    ljos_quick::show_borders(engine)
}

/// Whether the platform itself draws Liquid Glass
/// (`Qt.styleHints.liquidGlass`). Tracked, as [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn liquid_glass(engine: &Engine) -> bool {
    ljos_quick::liquid_glass(engine)
}

/// Clear or Tinted Liquid Glass (`Qt.styleHints.glassLook`). Tracked, as
/// [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn glass_look(engine: &Engine) -> system::GlassLook {
    ljos_quick::glass_look(engine)
}

/// Where the user's Liquid Glass slider stands, from 0 (Clear) to 1
/// (Tinted) (`Qt.styleHints.glassTint`). Tracked, as [`reduced_motion`]
/// is.
#[cfg(not(target_arch = "wasm32"))]
pub fn glass_tint(engine: &Engine) -> f64 {
    ljos_quick::glass_tint(engine)
}

/// How large the user wants a sidebar's rows and icons
/// (`Qt.styleHints.sidebarRowHeight` reads its row height). Tracked, as
/// [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn sidebar_size(engine: &Engine) -> system::SidebarSize {
    ljos_quick::sidebar_size(engine)
}

/// The accent colour the user picked, as the system draws it in the colour
/// scheme shown (`Qt.styleHints.accentColor`); `None` while the system
/// names none. Tracked, as [`reduced_motion`] is.
#[cfg(not(target_arch = "wasm32"))]
pub fn accent_color(engine: &Engine) -> Option<prelude::Color> {
    ljos_quick::accent_color(engine)
}

/// Makes `font` the application font while the application runs, or the
/// default again for `None`: every control, label and window that
/// inherits its font takes it, keeping what it or an object above it set,
/// and `Qt.application.font` reads it (QML cannot assign it, as in Qt). A
/// plain `Text`, `TextInput` or `TextEdit` follows it, except in what it names itself.
///
/// ```
/// use ljos::item::Font;
///
/// let engine = ljos::engine();
/// let large = Font { pixel_size: 20, point_size: -1.0, ..Font::default() };
/// ljos::set_application_font(&engine, Some(&large));
/// assert_eq!(ljos::application_font(&engine).pixel_size, 20);
/// ljos::set_application_font(&engine, None);
/// assert_eq!(*ljos::application_font(&engine), Font::default());
/// ```
#[cfg(not(target_arch = "wasm32"))]
pub fn set_application_font(engine: &Engine, font: Option<&item::Font>) {
    ljos_controls::set_application_font(engine, font);
}

/// The application font. Tracked: a binding or a native type's tracked
/// read that asks follows [`set_application_font`].
#[cfg(not(target_arch = "wasm32"))]
pub fn application_font(engine: &Engine) -> std::sync::Arc<item::Font> {
    ljos_controls::application_font(engine)
}

/// Opens the application's windows and runs until the last of them is
/// closed, on the desktop shell. What it returns is the code the
/// application asked to end with, for `main` to return. `setup` receives
/// the shell's setup (the Engine — already holding the standard modules —
/// and the thread-safe handle worker threads post messages through) and
/// builds the root item.
///
/// Call it on the main thread: some platforms allow a loop nowhere else.
#[cfg(feature = "shell")]
#[cfg(not(target_arch = "wasm32"))]
pub fn run<M: Send + 'static>(
    config: ljos_shell::ShellConfig,
    setup: impl FnOnce(&mut ljos_shell::Setup<'_, M>) -> Result<ObjectId, ljos_shell::SetupError>
    + 'static,
) -> Result<Exit, ljos_shell::ShellError> {
    ljos_shell::run(config, with_web(setup))
}

/// Runs the application as [`run`] does, with no window and no display
/// (`Qt.platform.pluginName` is `offscreen`): the root is laid out at
/// [`ShellConfig::size`] and every `Window` is an item of one scene.
/// Timers and animations run on the system's clock and nothing polls
/// between them. Returns when the application quits (`Qt.quit()`,
/// `Qt.exit(code)`).
#[cfg(feature = "shell")]
#[cfg(not(target_arch = "wasm32"))]
pub fn run_headless<M: Send + 'static>(
    config: ljos_shell::ShellConfig,
    setup: impl FnOnce(&mut ljos_shell::Setup<'_, M>) -> Result<ObjectId, ljos_shell::SetupError>
    + 'static,
) -> Result<Exit, ljos_shell::ShellError> {
    ljos_shell::run_headless(config, with_web(setup))
}

/// What an Android application's `android_main` is handed
/// ([`run_android`], [`run_android_with`]).
#[cfg(all(feature = "android", target_os = "android"))]
pub mod android {
    pub use ljos_shell::android::AndroidApp;
}
#[cfg(all(feature = "android", target_os = "android"))]
pub use app::{run_android, run_android_with};

/// A side stream (ARCHITECTURE.md §3.3): for a thread that feeds the UI
/// many small items, made by [`Setup::batch`] and handled by
/// [`Setup::on_batch`] a run at a time. Its [`BatchSender`] never blocks:
/// a full stream gives way by its [`BatchPolicy`].
#[cfg(feature = "shell")]
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_runtime::{BatchPolicy, BatchSender, Drain, UiBatch};
/// The thread-safe handle a worker thread posts messages to the
/// Engine through: what [`Setup::handle`] hands out. Its `send`
/// fails fast on a full inbox with a [`SendError`]; `send_blocking`
/// and `send_async` ([`SendAsync`]) wait for room instead, for a
/// stream that must not lose messages. `send_coalesced` keeps only the
/// newest message under each [`CoalesceKey`].
#[cfg(feature = "shell")]
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_runtime::{CoalesceKey, DrainBudget, SendAsync, SendError, UiHandle};
#[cfg(feature = "shell")]
#[cfg(not(target_arch = "wasm32"))]
pub use ljos_shell::{ColorSpace, Exit, PainterError, Setup, SetupError, ShellConfig, ShellError};
/// The files a shipped application's users change it with
/// ([`App::user_qml`]), and what a fault of theirs is.
#[cfg(all(feature = "user-qml-module", feature = "shell"))]
#[cfg(not(target_arch = "wasm32"))]
pub use {ljos_engine::ReloadFault, ljos_shell::UserQml};

// On a page `ljos` is `ljos_web`: the same names, with no engine behind them.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub use ljos_web;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub use ljos_web::{Engine, NodeId, ObjectId, accessible, engine, item, module, prelude};
