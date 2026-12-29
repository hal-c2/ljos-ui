//! [`App`]: the repeated start of an application behind one builder.
//!
//! Every application that runs on the shell today writes the same
//! lines: make a window configuration from a title and a size,
//! register each native module, hand the Engine its compiled
//! components, put any context state in scope, and create the root
//! component. [`App`] is those lines once. What varies stays visible:
//! the modules, the components and the root are the parameters, the
//! message handler is a parameter, and [`App::run_with`] hands the
//! caller the shell's full [`Setup`](crate::Setup) after the repeated
//! part, for everything the builder does not cover (a watcher, an
//! inspector, a timer hook — development hosts keep those).
//!
//! ```ignore
//! fn main() -> Result<ljos::Exit, ljos::ShellError> {
//!     ljos::App::new("Hello")
//!         .size(640.0, 420.0)
//!         .register(my_module::register)
//!         .source(ljos::include_qml!("qml.pack"))
//!         .root("Main")
//!         .run()
//! }
//! ```
//!
//! A `main` that returns what [`App::run`] does ends the process with
//! the code the application gave `App.exit()`.
//!
//! The same builder builds headlessly ([`App::build`]), which is how
//! an application tests its own start: the test crosses the same
//! interface as the running program, minus the window.
//!
//! A shipped application gives [`App::source`] components compiled
//! ahead of time — its build script packs them with `ljos::build`
//! (the `build` feature) and the program embeds the pack with
//! [`include_qml!`](crate::include_qml), as above and as
//! `crates/ljos_facade_aot` does — so it links no QML parser. Compiling a directory of `.qml` files at
//! start-up is development-only: it is behind the non-default
//! `dev-qml` feature as [`crate::dev::compile_dir`]. On the builder,
//! [`App::qml_dir`] compiles against the application's own native
//! types too — the ones [`App::register`] collected before the
//! `qml_dir` call — so the QML may `import` the application's
//! modules; the bare `compile_dir` knows the table of types alone.
//! A file that does not compile is recorded, not fatal: only making
//! that component fails ([`crate::dev::OnError`] has the strict
//! choice).
//!
//! What the application logs (`console.log`, `console.warn`, the
//! engine's warnings) goes to stderr when it runs, one line each after
//! its level (`debug: hello`, `warning: …`), as `ljos run` writes it
//! and through the same writer ([`log_to_stderr`](crate::log_to_stderr)):
//! from a thread of its own, started by the first line, so a stderr
//! nobody reads never holds the application up and an application that
//! logs nothing starts no thread. [`App::on_log`] sends it elsewhere and
//! [`App::log_to_stderr`] keeps it in the Engine instead
//! ([`Engine::take_log`]); a handler the application sets on the Engine
//! itself, in a module or in [`App::run_with`]'s setup, replaces either.
//! A headless [`App::build`] keeps the log in the Engine unless told
//! otherwise, for the test that reads it; one told to write stderr
//! calls [`flush_log_to_stderr`](crate::flush_log_to_stderr) before it
//! ends, as [`App::run`] does itself.
//!
//! Neither the builder nor its parameters name an egui type; the
//! shell's loop, and its 0 % CPU idle, stay the shell's business.

use ljos_engine::{Engine, EngineError, LogEntry, MapSource, ObjectId, Value};

/// Runs once on the Engine being built, before the root is made: a
/// context property put in scope, or a window hook installed.
type BuildStep = Box<dyn FnOnce(&Engine)>;
/// Registers one native module on an Engine; may run more than once.
type Module = Box<dyn Fn(&Engine)>;
/// Handles one message from a worker thread, on the Engine thread.
type MessageHandler<M> = Box<dyn FnMut(&Engine, M) + 'static>;

/// Where what the application logs goes, as [`App::on_log`] and
/// [`App::log_to_stderr`] chose.
enum Log {
    /// Stderr, through [`crate::log_to_stderr`].
    Stderr,
    /// The application's own handler.
    Handler(Box<dyn FnMut(&LogEntry)>),
    /// Kept in the Engine, for [`Engine::take_log`].
    Kept,
}

impl Log {
    fn install(self, engine: &Engine) {
        match self {
            Log::Stderr => engine.set_log_handler(crate::log_to_stderr),
            Log::Handler(handler) => engine.set_log_handler(handler),
            Log::Kept => engine.clear_log_handler(),
        }
    }
}

#[cfg(feature = "dev-qml")]
type DiagnosticsHandler = Box<dyn FnMut(&[crate::dev::Diagnostic])>;

/// What [`App::qml_dirs`] compiled and how, with the `dev-qml` feature.
#[cfg(feature = "dev-qml")]
#[derive(Default)]
struct DevQml {
    errors: crate::dev::OnError,
    diagnostics: Option<DiagnosticsHandler>,
    /// What `Qt.createQmlObject` compiles with, over the directories
    /// `qml_dirs` compiled.
    texts: Option<crate::texts::DiskTexts>,
    /// The directories `qml_dirs` compiled, earlier ones first: what hot
    /// reload follows.
    dirs: Vec<std::path::PathBuf>,
}

/// The start of an application: configuration, native modules,
/// compiled components, context state and the root component.
///
/// `M` is the type of message other threads post to the Engine
/// through the handle the shell's setup hands out; applications
/// without worker threads leave it as `()`.
pub struct App<M = ()> {
    title: String,
    size: [f32; 2],
    #[cfg(feature = "shell")]
    shell_config: Option<crate::ShellConfig>,
    #[cfg(feature = "dev-qml")]
    dev: DevQml,
    #[cfg(feature = "mcp")]
    inspector: Option<crate::mcp::CapSet>,
    #[cfg(all(feature = "user-qml-module", feature = "shell"))]
    user_qml: Option<crate::UserQml>,
    modules: Vec<Module>,
    source: Option<MapSource>,
    root: Option<String>,
    context: Vec<BuildStep>,
    on_window: Vec<BuildStep>,
    on_message: Option<MessageHandler<M>>,
    /// Unset: stderr when it runs, kept in the Engine when it is built.
    log: Option<Log>,
}

impl<M> std::fmt::Debug for App<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("App");
        d.field("title", &self.title)
            .field("size", &self.size)
            .field("modules", &self.modules.len())
            .field("source", &self.source.is_some())
            .field("root", &self.root)
            .field("context", &self.context.len())
            .field("on_window", &self.on_window.len())
            .field("on_message", &self.on_message.is_some())
            .field(
                "log",
                &self.log.as_ref().map(|log| match log {
                    Log::Stderr => "stderr",
                    Log::Handler(_) => "handler",
                    Log::Kept => "kept",
                }),
            );
        #[cfg(feature = "mcp")]
        d.field("inspector", &self.inspector.is_some());
        #[cfg(all(feature = "user-qml-module", feature = "shell"))]
        d.field("user_qml", &self.user_qml);
        d.finish_non_exhaustive()
    }
}

impl App<()> {
    /// An application whose window (for a root that is a plain item,
    /// or one that leaves it unsaid) is called `title`. It starts
    /// with no worker-thread messages; [`on_message`](App::on_message)
    /// chooses their type.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: [800.0, 600.0],
            #[cfg(feature = "shell")]
            shell_config: None,
            #[cfg(feature = "dev-qml")]
            dev: DevQml::default(),
            #[cfg(feature = "mcp")]
            inspector: None,
            #[cfg(all(feature = "user-qml-module", feature = "shell"))]
            user_qml: None,
            modules: Vec::new(),
            source: None,
            root: None,
            context: Vec::new(),
            on_window: Vec::new(),
            on_message: None,
            log: None,
        }
    }
}

impl<M> App<M> {
    /// The window's initial size in logical pixels, for a root that
    /// does not say its own.
    #[must_use]
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = [width, height];
        self
    }

    /// Names the application's desktop entry, the base name of its
    /// `.desktop` file (`org.example.Notes`), as
    /// `QGuiApplication::setDesktopFileName` does: its windows go by it
    /// (the Wayland app id, the X11 class) and the desktop finds its icon
    /// and shows its badge by it. Without it the program's file name is
    /// used ([`Platform::desktop_file_name`](crate::prelude::Platform::desktop_file_name)).
    #[must_use]
    pub fn desktop_file_name(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.modules.push(Box::new(move |engine: &Engine| {
            ljos_platform::Platform::of(engine).set_desktop_file_name(&name);
        }));
        self
    }

    /// Gives the application an icon of its own, for the desktop to show
    /// for it and for its windows: the Dock's on macOS, the title bar's
    /// and the task bar's on Windows and X11, and on Wayland the one a
    /// compositor with `xdg-toplevel-icon-v1` shows. Elsewhere, and
    /// without one, the desktop finds the icon by the desktop entry
    /// ([`App::desktop_file_name`]), or by the bundle on macOS. A window
    /// can have its own in place of it
    /// ([`Platform::set_window_icon`](crate::prelude::Platform::set_window_icon)).
    #[must_use]
    pub fn icon(mut self, icon: crate::window::Icon) -> Self {
        self.modules.push(Box::new(move |engine: &Engine| {
            ljos_platform::Platform::of(engine).set_application_icon(Some(icon.clone()));
        }));
        self
    }

    /// [`App::icon`] from a picture file, in any format `Image` shows. It
    /// is decoded off the UI thread, and given to the desktop when it is
    /// ready; one that cannot be read is a warning in the log, and the
    /// desktop's icon stays. A relative path is from the working
    /// directory.
    #[must_use]
    pub fn icon_file(self, path: impl AsRef<std::path::Path>) -> Self {
        let path = path.as_ref();
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        self.icon_url(ljos_engine::file_url(&path))
    }

    /// [`App::icon_file`] from a URL `Image` reads: a resource compiled
    /// in (`qrc:`, or one the program registered), `data:`, `file:` or
    /// `http(s):`.
    #[must_use]
    pub fn icon_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();
        self.modules.push(Box::new(move |engine: &Engine| {
            crate::window::load_application_icon(engine, &url);
        }));
        self
    }

    /// Whether closing the last window ends the application, as
    /// `QGuiApplication::setQuitOnLastWindowClosed` says; true unless this
    /// says otherwise. Without it the application runs on with no window,
    /// at rest, until `Qt.quit()`, and hears when its user opens it again
    /// (`Qt.application.reopened`). The application can change it as it
    /// runs (`Qt.application.quitOnLastWindowClosed`).
    #[must_use]
    pub fn quit_on_last_window_closed(mut self, quits: bool) -> Self {
        self.modules.push(Box::new(move |engine: &Engine| {
            ljos_controls::set_quit_on_last_window_closed(engine, quits);
        }));
        self
    }

    /// Lets the application's scripts read the files under `dir` with
    /// `fetch("file:///…")`, GET and HEAD, as `ljos run --allow-read=DIR`
    /// does. May be called more than once. Without it a script reads only
    /// the program's own files (docs/DIALECT.md §4.19).
    #[must_use]
    pub fn allow_read(self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.allow_files(ljos_platform::FileAccess::Read, dir.into())
    }

    /// Lets the application's scripts write and remove the files under
    /// `dir` with `fetch`, PUT and DELETE, as `ljos run --allow-write=DIR`
    /// does. Writing does not let them read.
    #[must_use]
    pub fn allow_write(self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.allow_files(ljos_platform::FileAccess::Write, dir.into())
    }

    /// The command line the application was started with, the program
    /// first: what `Application.arguments` holds when the root is made,
    /// as `ljos run FILE -- ARGS` gives a QML file its own. A program that
    /// takes options of its own passes on the rest; without this the
    /// list is empty.
    #[must_use]
    pub fn arguments(self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let args: Vec<String> = args.into_iter().map(Into::into).collect();
        self.register(move |engine: &Engine| {
            ljos_controls::set_application_arguments(engine, args.iter().cloned());
        })
    }

    fn allow_files(mut self, access: ljos_platform::FileAccess, dir: std::path::PathBuf) -> Self {
        let scope = ljos_platform::FileScope::Under(dir);
        self.modules.push(Box::new(move |engine: &Engine| {
            ljos_platform::Platform::of(engine).allow_files(access, scope.clone());
        }));
        self
    }

    /// The application's locale (`de_DE`, `is`), over the system's: what
    /// `Qt.locale()` and [`Locale::of`](crate::locale::Locale::of)
    /// describe, which numbers, dates and times are written by. The UI
    /// language, which translations are looked up in, stays the system's;
    /// [`ui_language`](App::ui_language) chooses it.
    ///
    /// Without it, [`run`](App::run) starts in the system's locale (see
    /// [`crate::locale`]) and [`build`](App::build) in `en_US`, the same on
    /// every machine.
    #[must_use]
    pub fn locale(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.modules
            .push(Box::new(move |engine: &Engine| engine.set_locale(&name)));
        self
    }

    /// The application's UI language (`Qt.uiLanguage`), over the system's.
    #[must_use]
    pub fn ui_language(mut self, language: impl Into<String>) -> Self {
        let language = language.into();
        self.modules.push(Box::new(move |engine: &Engine| {
            engine.set_ui_language(&language)
        }));
        self
    }

    /// A whole shell configuration, replacing the title and size the
    /// builder would make one from. For the settings with no builder
    /// shorthand: the background colour, the inbox bounds, fonts.
    #[cfg(feature = "shell")]
    #[must_use]
    pub fn shell_config(mut self, config: crate::ShellConfig) -> Self {
        self.shell_config = Some(config);
        self
    }

    /// Serves the MCP inspector (the `mcp` feature) to clients holding
    /// `caps`, under the rules of `ljos run --mcp`: `inspect` among them,
    /// and not `fs` or `run`. `LJOS_MCP`, when set, wins (`ljos::mcp`).
    #[cfg(feature = "mcp")]
    #[must_use]
    pub fn inspector(mut self, caps: crate::mcp::CapSet) -> Self {
        self.inspector = Some(caps);
        self
    }

    /// Registers one native module when the Engine is built. A
    /// module is a `register` function — the one seam every native
    /// module sits at, the toolkit's own included — or a closure
    /// that captures what the module is configured with (a path, a
    /// client handle, a flag), and an application calls this once
    /// per module it is made of:
    ///
    /// ```no_run
    /// # mod my_module { pub fn register(_: &ljos::Engine) {} }
    /// # mod store { pub fn register(_: &ljos::Engine, _: &str) {} }
    /// let data_dir = String::from("/var/lib/example");
    /// let app = ljos::App::new("Hello")
    ///     .register(my_module::register)
    ///     .register(move |engine| store::register(engine, &data_dir));
    /// ```
    ///
    /// The module may run more than once, so it is `Fn`: once on
    /// each Engine the builder makes, and with
    /// [`qml_dir`](App::qml_dir) also once on the throwaway Engine
    /// the QML is compiled against. Keep it to registering; state
    /// it must make only once belongs outside it.
    #[must_use]
    pub fn register(mut self, module: impl Fn(&Engine) + 'static) -> Self {
        self.modules.push(Box::new(module));
        self
    }

    /// The application's compiled components, by key (`"Main"` for
    /// `Main.qml`). A shipped application fills the [`MapSource`]
    /// ahead of time; see the module documentation.
    #[must_use]
    pub fn source(mut self, source: MapSource) -> Self {
        self.source = Some(source);
        self
    }

    /// Runs the update `pack` (a pack `ljos update` made for this program,
    /// shipped to it after it was installed) in place of the
    /// [`source`](App::source) it was built with, when the program
    /// `installed` describes takes it: `installed` is the kept set its
    /// build wrote into it (`modules.rs`'s `KEPT`), in the binary form
    /// [`Installed::to_binary`](crate::update::Installed::to_binary)
    /// writes, which the program reads with no JSON reader. Call it after
    /// [`source`](App::source): a
    /// `source` after it replaces the update with the pack it names, and
    /// nothing is logged.
    ///
    /// A shaken program links only what its QML reached when it was
    /// built, so an update that reaches a type, a style file or a
    /// dependency it left out, or one it cannot tell of, is refused: the
    /// program logs, as an error, what the update reaches that it lacks,
    /// and runs the pack it was built with. So is a pack it cannot read.
    /// A program that did not shake takes any update made for it
    /// (docs/research/14-tree-shaking.md §7, S9).
    ///
    /// ```ignore
    /// mod modules {
    ///     include!(concat!(env!("OUT_DIR"), "/modules.rs"));
    /// }
    /// let mut app = ljos::App::new("Hello")
    ///     .register(modules::register)
    ///     .source(ljos::include_qml!("qml.pack"));
    /// if let Some(pack) = downloaded_update() {
    ///     app = app.update(modules::KEPT, pack);
    /// }
    /// app.root("Main").run()?;
    /// ```
    #[must_use]
    pub fn update(mut self, installed: &[u8], pack: impl AsRef<std::path::Path>) -> Self {
        let pack = pack.as_ref();
        let checked = crate::update::Installed::from_binary(installed)
            // The program, not its build script, knows it links the JS
            // engine.
            .map(|installed| installed.linking_js(cfg!(feature = "js")))
            .map_err(crate::update::Refused::Installed)
            .and_then(|installed| {
                let bytes = std::fs::read(pack)
                    .map_err(|e| crate::update::Refused::Unreadable(e.to_string()))?;
                crate::update::check(&installed, &bytes)
            });
        match checked {
            Ok(source) => self.source = Some(source),
            Err(refused) => {
                let message = format!(
                    "the update {} was not applied: {refused}; running the pack the program was \
                     built with",
                    pack.display()
                );
                // Once the log is installed, so it goes where the
                // application's own lines go.
                self.context.push(Box::new(move |engine: &Engine| {
                    engine.log(ljos_engine::LogLevel::Critical, "qml", message);
                }));
            }
        }
        self
    }

    /// Takes updates of the program's QML into two slots in a directory
    /// (ARCHITECTURE §12.2): the update it runs, and the one before it. A
    /// new update, stored there with
    /// [`Slots::stage`](crate::update::Slots::stage), runs on trial at the
    /// next start: it is kept (promoted) once the program has run it
    /// [`TRIAL_QUIET`](crate::update::TRIAL_QUIET) long with no supervisor
    /// down and no fault that reached the application, and, when the slots are [`held`](UpdateSlots::held), once the
    /// program also says it is healthy
    /// ([`Trial::healthy`](crate::update::Trial::healthy)). A trial the
    /// program ends before then, by a crash or otherwise, is rolled back at
    /// the next start, which runs the update before it or the pack the
    /// program was built with.
    ///
    /// Each start checks the update it runs as [`update`](App::update)
    /// does, its signature first when the program was built with an
    /// update key: a trial it refuses is rolled back at once, and one it
    /// runs already that it refuses is logged and left for the pack the
    /// program was built with. Every step is logged where the
    /// application's own lines go. Call it after [`source`](App::source).
    ///
    /// ```ignore
    /// let slots = ljos::UpdateSlots::new(data_dir.join("updates"));
    /// if let Some(update) = downloaded_update() {
    ///     ljos::update::Slots::open(slots.dir())?.stage(&update)?;
    /// }
    /// ljos::App::new("Hello")
    ///     .register(modules::register)
    ///     .source(ljos::include_qml!("qml.pack"))
    ///     .update_slots(modules::KEPT, slots)
    ///     .root("Main")
    ///     .run()?;
    /// ```
    #[must_use]
    pub fn update_slots(mut self, installed: &[u8], slots: UpdateSlots) -> Self {
        use crate::update::{self, Pack, Slots};
        use ljos_engine::LogLevel;
        let mut said: Vec<(LogLevel, String)> = Vec::new();
        let mut trial = None;
        let built_with = "running the pack the program was built with";
        let dir = slots.dir.clone();
        match update::Installed::from_binary(installed)
            // The program, not its build script, knows it links the JS
            // engine.
            .map(|installed| installed.linking_js(cfg!(feature = "js")))
            .map_err(update::Refused::Installed)
            .map_err(|refused| refused.to_string())
            .and_then(|installed| {
                let mut store = Slots::open(&dir).map_err(|e| e.to_string())?;
                // A refused trial is rolled back, and the start after it
                // runs what the trial would have replaced.
                for _ in 0..2 {
                    let start = store.start().map_err(|e| e.to_string())?;
                    if let Some(slot) = start.rolled_back {
                        said.push((
                            LogLevel::Warning,
                            format!(
                                "the update {} on trial was rolled back: the program ended \
                                 before it was promoted",
                                store.path(slot).display()
                            ),
                        ));
                    }
                    let (slot, bytes, on_trial) = match start.pack {
                        Pack::BuiltIn => return Ok(None),
                        Pack::Active { slot, bytes } => (slot, bytes, false),
                        Pack::Trial { slot, bytes } => (slot, bytes, true),
                    };
                    let path = store.path(slot);
                    match update::check(&installed, &bytes) {
                        Ok(source) => {
                            if on_trial {
                                said.push((
                                    LogLevel::Info,
                                    format!("the update {} is on trial", path.display()),
                                ));
                                trial = Some(slot);
                            }
                            return Ok(Some(source));
                        }
                        Err(refused) if on_trial => {
                            let rolled = store.roll_back().map_err(|e| e.to_string())?;
                            said.push((
                                LogLevel::Critical,
                                format!(
                                    "the update {} was not applied: {refused}; it was rolled \
                                     back ({rolled})",
                                    path.display()
                                ),
                            ));
                        }
                        Err(refused) => {
                            said.push((
                                LogLevel::Critical,
                                format!(
                                    "the update {} was not applied: {refused}; {built_with}",
                                    path.display()
                                ),
                            ));
                            return Ok(None);
                        }
                    }
                }
                Ok(None)
            }) {
            Ok(Some(source)) => self.source = Some(source),
            Ok(None) => {}
            Err(why) => said.push((
                LogLevel::Critical,
                format!(
                    "the updates in {} were not looked at: {why}; {built_with}",
                    dir.display()
                ),
            )),
        }
        let quiet = update::trial_quiet(slots.quiet);
        let held = slots.held;
        // Once the log is installed, so it goes where the application's
        // own lines go; the trial's quiet runs from the engine's start.
        self.context.push(Box::new(move |engine: &Engine| {
            for (level, message) in said {
                engine.log(level, "qml", message);
            }
            if let Some(slot) = trial {
                update::Trial::begin(engine, dir, slot, quiet, held);
            }
        }));
        self
    }

    /// Lets the application's users change it while it runs (the
    /// `user-qml` feature, or `user-qml-module` in a program of a set that
    /// has the `compiler` module): the files of the directory `config` names are
    /// laid over the [`source`](App::source) it was built with. A user's
    /// file of a key replaces the application's, a new one adds a type a
    /// `ShellLoader` or an import can name, and each save is applied with
    /// the application's state kept. A file that does not compile leaves
    /// the application as it was and is told
    /// ([`UserQml::on_fault`](crate::UserQml::on_fault),
    /// [`Engine::last_reload_error`]).
    ///
    /// Until the user has a file nothing is parsed or compiled, and a
    /// program of a set has not loaded the compiler. The
    /// source must be a pack built with its sources
    /// ([`build::Options::with_sources`](crate::build::Options::with_sources));
    /// only the directory is read, and an address outside it (another
    /// directory, the network) is refused and told.
    ///
    /// ```no_run
    /// # fn run(pack: ljos::MapSource) -> Result<ljos::Exit, ljos::ShellError> {
    /// // pack: ljos::include_qml!("qml.pack"), built with its sources
    /// ljos::App::new("Shell")
    ///     .source(pack)
    ///     .user_qml(ljos::UserQml::dir("shell").on_fault(|f| eprintln!("{f}")))
    ///     .root("Main")
    ///     .run()
    /// # }
    /// ```
    ///
    /// Only the shell applies them: [`run`](App::run) and the other
    /// `run` methods. [`build`](App::build) and
    /// [`build_engine`](App::build_engine) have no loop to watch the
    /// directory and apply a save in, so they apply none of the user's
    /// files and say so in the engine's log.
    #[cfg(all(feature = "user-qml-module", feature = "shell"))]
    #[must_use]
    pub fn user_qml(mut self, config: crate::UserQml) -> Self {
        self.user_qml = Some(config);
        self
    }

    /// The application's bindings and handlers compiled to Rust by its
    /// build ([`build::compile_dirs_to_rust`](crate::build::compile_dirs_to_rust)),
    /// as [`include_compiled!`](crate::include_compiled) embeds them: a
    /// file runs its compiled code while it is the file the code was made
    /// from, and dynamically once it is not (a reload, another build).
    #[must_use]
    pub fn compiled(self, files: &'static [&'static crate::aot::File]) -> Self {
        self.register(move |engine| {
            if let Err(e) = engine.register_compiled(files) {
                engine.warn(e.to_string());
            }
        })
    }

    /// The component to make as the root: the key [`App::source`]
    /// knows it by.
    #[must_use]
    pub fn root(mut self, key: impl Into<String>) -> Self {
        self.root = Some(key.into());
        self
    }

    /// Compiles the QML directory `dir` now (development only, the
    /// `dev-qml` feature) and makes `root` its root component.
    ///
    /// The compile knows the application's own native types, not
    /// only the table of types, so the QML may `import` a module
    /// the application registers and create objects of its types —
    /// with no oracle named by the user. [`register`](App::register)
    /// calls must come before this call for their types to be
    /// importable: the types are snapshotted when `qml_dir` runs
    /// (on a throwaway Engine holding the standard modules and
    /// every module collected so far, so a module's `register`
    /// function runs once for the snapshot and again on the real
    /// Engine). A module registered afterwards is, to this
    /// compile, an unknown type, and a file naming it has an error.
    ///
    /// Each file's URL is the file itself (`file://` and its absolute
    /// path), so `Qt.resolvedUrl` and the relative addresses its
    /// objects use (an `Image` source, a `Loader` source) find what is
    /// beside it, as a QML file loaded from disk does.
    ///
    /// A file with an error does not stop the application: it is
    /// recorded, its diagnostics are printed (or handed to
    /// [`qml_diagnostics`](App::qml_diagnostics)), and making that
    /// component (the root included) fails with the compiler's
    /// message, as a QML engine fails a component only where it is
    /// made. [`qml_errors`](App::qml_errors) set to
    /// [`OnError::Fail`](crate::dev::OnError::Fail) before this
    /// call makes any error fail `qml_dir` instead. `Err` also when
    /// the directory cannot be read.
    ///
    /// The Engine is given a compiler for `Qt.createQmlObject` over the
    /// same directories and types
    /// ([`install_text_compiler`](crate::dev::install_text_compiler)),
    /// so QML a program holds as text, a user's own file read at run
    /// time, can be made, with the types beside the place it is given.
    /// The disk is read as the text is made: a file added to a directory
    /// since the start is a type the text may name, and a text placed
    /// in a directory of its own finds the files beside it there.
    /// Nothing watches the disk for it.
    #[cfg(feature = "dev-qml")]
    pub fn qml_dir(
        self,
        dir: impl AsRef<std::path::Path>,
        root: impl Into<String>,
    ) -> Result<Self, crate::dev::CompileError> {
        self.qml_dirs([dir], root)
    }

    /// [`qml_dir`](App::qml_dir) over several QML roots, as an import
    /// path names them: an application's own tree, a shared library
    /// of components, a dependency's modules. Each root's files are
    /// keyed by their path from that root, so `root` is named from
    /// its own tree (`Main` for `app/Main.qml` under the root `app`),
    /// and a file may `import` a module whose `qmldir` is in another
    /// root. Where two roots have a file of the same key, the earlier
    /// root's is used.
    #[cfg(feature = "dev-qml")]
    pub fn qml_dirs(
        mut self,
        dirs: impl IntoIterator<Item = impl AsRef<std::path::Path>>,
        root: impl Into<String>,
    ) -> Result<Self, crate::dev::CompileError> {
        // The same throwaway snapshot the BDD backend and the
        // gallery's `--example` compile against: the standard
        // registrations the final Engine gets (`crate::engine`),
        // plus every module this builder has collected so far.
        let snapshot = crate::engine();
        for module in &self.modules {
            module(&snapshot);
        }
        let dirs: Vec<std::path::PathBuf> =
            dirs.into_iter().map(|d| d.as_ref().to_owned()).collect();
        let dirs: Vec<&std::path::Path> = dirs.iter().map(|d| d.as_path()).collect();
        let compiled = crate::dev::compile_quiet(&dirs, Some(&snapshot))?;
        match &mut self.dev.diagnostics {
            Some(handler) => handler(&compiled.diagnostics),
            None => {
                for d in &compiled.diagnostics {
                    eprintln!("{d}");
                }
            }
        }
        self.source = Some(crate::compile::checked_source(
            &dirs,
            compiled,
            self.dev.errors,
        )?);
        self.dev.texts = Some(crate::texts::DiskTexts::new(
            &dirs,
            crate::dev::EngineOracle::from_engine(&snapshot),
        ));
        self.dev.dirs = dirs.iter().map(|d| d.to_path_buf()).collect();
        self.root = Some(root.into());
        Ok(self)
    }

    /// What a later [`qml_dir`](App::qml_dir) or
    /// [`qml_dirs`](App::qml_dirs) does with what the compile found:
    /// hands every diagnostic to `handler`, once, instead of printing
    /// each to stderr. An application shows them its own way, counts
    /// them, or keeps the warnings quiet. A file with an error is
    /// still recorded (or, with [`qml_errors`](App::qml_errors) set to
    /// fail, fails the call) after `handler` has seen it.
    #[cfg(feature = "dev-qml")]
    #[must_use]
    pub fn qml_diagnostics(
        mut self,
        handler: impl FnMut(&[crate::dev::Diagnostic]) + 'static,
    ) -> Self {
        self.dev.diagnostics = Some(Box::new(handler));
        self
    }

    /// What a later [`qml_dir`](App::qml_dir) or
    /// [`qml_dirs`](App::qml_dirs) does with a file that
    /// has an error: record it (the default) or fail with every
    /// error, for a run that wants the whole directory clean.
    #[cfg(feature = "dev-qml")]
    #[must_use]
    pub fn qml_errors(mut self, on_error: crate::dev::OnError) -> Self {
        self.dev.errors = on_error;
        self
    }

    /// Puts `name` in scope for the root and everything made after
    /// it (`setContextProperty`): the state a thin QML view reads
    /// before it has items of its own. The value is made when the
    /// Engine is built, after the modules are registered, so it can
    /// be an object of a native type:
    ///
    /// ```no_run
    /// # use ljos::prelude::*;
    /// # mod backend { pub fn register(_: &ljos::Engine) {} }
    /// let app = ljos::App::new("Hello")
    ///     .register(backend::register)
    ///     .context_property("backend", |engine| {
    ///         Value::Object(engine.create_by_name("Example", "Backend", None).unwrap())
    ///     });
    /// ```
    ///
    /// `ljos check` cannot see the value's type, so the project declares
    /// it in `context.d.ts` at its root (`declare const backend: Backend;`,
    /// docs/DIALECT.md §5.1).
    #[must_use]
    pub fn context_property(
        mut self,
        name: impl Into<String>,
        value: impl FnOnce(&Engine) -> Value + 'static,
    ) -> Self {
        let name = name.into();
        self.context.push(Box::new(move |engine: &Engine| {
            let value = value(engine);
            engine.set_context_property(engine.root_context(), &name, value);
        }));
        self
    }

    /// Calls `hook` with each window of the platform's the host opens for
    /// the application, before anything is drawn in it: the QML `Window`
    /// it is for (`None` for the window a root that is a plain item is
    /// given) and the platform's window, whose handles
    /// ([`raw_window_handle`](crate::window::raw_window_handle)) reach
    /// what only the platform's own API does. A host may open a window
    /// again in another's place, and hands that one over too. A headless
    /// [`build`](App::build) opens no window, and calls no hook.
    #[must_use]
    pub fn on_window(
        mut self,
        hook: impl FnMut(&Engine, Option<ObjectId>, &dyn crate::window::NativeWindow) + 'static,
    ) -> Self {
        self.on_window.push(Box::new(move |engine: &Engine| {
            ljos_platform::Platform::of(engine).on_native_window(hook);
        }));
        self
    }

    /// Gives every link the system opens the application at (its URL
    /// scheme on a desktop, an Android VIEW intent, an Apple event on
    /// macOS, a link handed over by a second instance) to `handler`, on
    /// the Engine thread, before any QML `Router`. `handler` answers true
    /// for a link it takes, which then goes no further; one it answers
    /// false for goes on to the routers as if there were no handler. The
    /// links the application is started at come too, once the root is
    /// made. A second call replaces the first. See
    /// [`ljos_quick::set_link_handler`].
    ///
    /// ```no_run
    /// let app = ljos::App::new("Notes").on_open_url(|_engine, url| {
    ///     // The application's own handling, then: taken.
    ///     url.starts_with("notes:")
    /// });
    /// ```
    #[must_use]
    pub fn on_open_url(mut self, handler: impl Fn(&Engine, &str) -> bool + 'static) -> Self {
        self.context.push(Box::new(move |engine: &Engine| {
            ljos_quick::set_link_handler(engine, handler);
        }));
        self
    }

    /// Runs on the Engine thread for every message a worker thread
    /// posts through the shell's handle, and so chooses the message
    /// type `N` of the application. Each message is a turn of its own:
    /// a panic in the handler reaches the engine's fault handler and the
    /// next message is still handled. Only the shell has an inbox; a
    /// headless [`build`](App::build) drops the handler.
    #[must_use]
    pub fn on_message<N>(self, handler: impl FnMut(&Engine, N) + 'static) -> App<N> {
        let Self {
            title,
            size,
            #[cfg(feature = "shell")]
            shell_config,
            #[cfg(feature = "dev-qml")]
            dev,
            #[cfg(feature = "mcp")]
            inspector,
            #[cfg(all(feature = "user-qml-module", feature = "shell"))]
            user_qml,
            modules,
            source,
            root,
            context,
            on_window,
            log,
            ..
        } = self;
        App {
            title,
            size,
            #[cfg(feature = "shell")]
            shell_config,
            #[cfg(feature = "dev-qml")]
            dev,
            #[cfg(feature = "mcp")]
            inspector,
            #[cfg(all(feature = "user-qml-module", feature = "shell"))]
            user_qml,
            modules,
            source,
            root,
            context,
            on_window,
            on_message: Some(Box::new(handler)),
            log,
        }
    }

    /// Sends every entry the application logs (`console.log`,
    /// `console.warn`, the engine's warnings) to `handler`, on the Engine
    /// thread, instead of stderr: for an application that writes its log
    /// somewhere of its own or shows it. One that wants stderr as well
    /// calls [`log_to_stderr`](crate::log_to_stderr), the default
    /// handler, from its own. [`build`](App::build) uses it too.
    ///
    /// The handler runs inside the script that logged: it should not
    /// block. Of this and [`log_to_stderr`](App::log_to_stderr), the last
    /// call wins; a handler the application sets on the Engine itself
    /// ([`Engine::set_log_handler`], in a module or in
    /// [`run_with`](App::run_with)'s setup) wins over both.
    #[must_use]
    pub fn on_log(mut self, handler: impl FnMut(&LogEntry) + 'static) -> Self {
        self.log = Some(Log::Handler(Box::new(handler)));
        self
    }

    /// Whether what the application logs goes to stderr, as it does by
    /// default when it runs ([`run`](App::run)); a headless
    /// [`build`](App::build) keeps it in the Engine unless this says
    /// `true`. With `false` it is kept in the Engine, the last 1024
    /// entries, for [`Engine::take_log`]: an application that logs
    /// nothing anywhere, or reads its own log when it wants it.
    ///
    /// The lines are written from a thread of their own, after the call
    /// that logged them returns. [`run`](App::run) waits for the last of
    /// them before it returns; a host that opened the application with
    /// [`build`](App::build) or [`build_engine`](App::build_engine) and
    /// `true` here calls [`flush_log_to_stderr`](crate::flush_log_to_stderr)
    /// before it ends, or the lines still queued then are lost.
    ///
    /// Of this and [`on_log`](App::on_log), the last call wins.
    #[must_use]
    pub fn log_to_stderr(mut self, writes: bool) -> Self {
        self.log = Some(if writes { Log::Stderr } else { Log::Kept });
        self
    }

    /// The Engine the application starts with, without a root: the
    /// standard modules, then this application's, then its
    /// components and context state. What it logs is kept in it
    /// ([`Engine::take_log`]) unless [`on_log`](App::on_log) or
    /// [`log_to_stderr`](App::log_to_stderr) said otherwise; the host
    /// of an Engine that writes stderr flushes it
    /// ([`flush_log_to_stderr`](crate::flush_log_to_stderr)) before it
    /// ends.
    pub fn build_engine(self) -> Engine {
        let Self {
            modules,
            source,
            context,
            on_window,
            log,
            #[cfg(feature = "dev-qml")]
            dev,
            #[cfg(all(feature = "user-qml-module", feature = "shell"))]
            user_qml,
            ..
        } = self;
        let engine = crate::engine();
        // Before the modules: one that sets a handler of its own wins.
        if let Some(log) = log {
            log.install(&engine);
        }
        // Said, not dropped: a host that set it would otherwise take its
        // users' files for applied.
        #[cfg(all(feature = "user-qml-module", feature = "shell"))]
        if let Some(user_qml) = user_qml {
            engine.log(
                ljos_engine::LogLevel::Warning,
                "qml",
                format!(
                    "App::user_qml: build and build_engine open the application without the \
                     shell's loop, so the user's files in {} are not applied; App::run applies them",
                    user_qml.path().display()
                ),
            );
        }
        #[cfg(feature = "dev-qml")]
        let source = Source {
            source,
            texts: dev.texts,
        };
        prepare(&engine, modules, source, context, on_window);
        engine
    }

    /// The Engine and its root object, without a window: what a
    /// test or a host with a loop of its own opens the application
    /// with. Fails as creating the root fails, and when no root was
    /// named.
    pub fn build(self) -> Result<(Engine, ObjectId), EngineError> {
        let root = self.root.clone();
        let engine = self.build_engine();
        let root = root.ok_or_else(|| {
            EngineError::Load("the application names no root component (App::root)".to_owned())
        })?;
        let object = engine.create_from_url(&root, None, Vec::new())?;
        Ok((engine, object))
    }

    /// Opens the application's windows and runs until the last of
    /// them is closed: the modules, components and context state go
    /// in, and the root component is created.
    ///
    /// With the `dev` feature, an application whose QML
    /// [`qml_dirs`](App::qml_dirs) compiled is watched in every one of
    /// those directories, and a save to any of them is applied while it
    /// runs, its state kept (`Setup::watch_qml_dirs`).
    ///
    /// Returned from `main`, the [`Exit`](crate::Exit) ends the process
    /// with the code the application gave `App.exit()`, 0 when it gave
    /// none.
    ///
    /// Call it on the main thread: some platforms allow a loop
    /// nowhere else.
    #[cfg(feature = "shell")]
    pub fn run(self) -> Result<crate::Exit, crate::ShellError>
    where
        M: Send + 'static,
    {
        self.run_root(Launch::Desktop)
    }

    /// As [`run`](App::run), with no window and no display
    /// ([`run_headless`](crate::run_headless)): the root is laid out at
    /// the builder's size, or its [`ShellConfig`](crate::ShellConfig)'s
    /// when it has one ([`shell_config`](App::shell_config)), every `Window` is an item of one scene, and
    /// the run ends when the application quits (`Qt.quit()`,
    /// `Qt.exit(code)`). For an
    /// application started where there is no display, driven by an agent
    /// through its inspector, or one that does its work and quits.
    /// `Qt.platform.pluginName` is `offscreen`.
    #[cfg(feature = "shell")]
    pub fn run_headless(self) -> Result<crate::Exit, crate::ShellError>
    where
        M: Send + 'static,
    {
        self.run_root(Launch::Headless)
    }

    /// [`run`](App::run) and [`run_headless`](App::run_headless): the
    /// root the builder names, made in the shell `launch` picks.
    #[cfg(feature = "shell")]
    fn run_root(self, launch: Launch) -> Result<crate::Exit, crate::ShellError>
    where
        M: Send + 'static,
    {
        let Some(root) = self.root.clone() else {
            return Err(crate::ShellError::Setup(
                "the application names no root component (App::root)".into(),
            ));
        };
        self.launch(launch, move |setup| {
            // A development build follows every directory `qml_dirs`
            // compiled: a save to any of them is applied as it runs.
            #[cfg(all(feature = "dev", feature = "dev-qml"))]
            if !setup.qml_dirs().is_empty() {
                let oracle = crate::dev::EngineOracle::from_engine(setup.engine());
                return setup.watch_qml_dirs_with(&[&root], Vec::new(), oracle);
            }
            setup
                .engine()
                .create_from_url(&root, None, Vec::new())
                .map_err(|e| -> crate::SetupError { e.to_string().into() })
        })
    }

    /// As [`run`](App::run), with the root built by `setup` from the
    /// shell's full setup — the escape hatch. The builder's part
    /// (modules, components, context state, message handler) is
    /// already in when `setup` runs; what it makes is the root, and
    /// anything it sets on the setup afterwards wins over the
    /// builder's — a second `on_message` replaces the handler.
    ///
    /// With the `dev` feature the setup already knows the directories
    /// [`qml_dirs`](App::qml_dirs) compiled, so `setup.watch_qml_dirs(&["override",
    /// "Main"])` follows them all, the root made of the first of those
    /// keys there is.
    #[cfg(feature = "shell")]
    pub fn run_with(
        self,
        setup: impl FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError> + 'static,
    ) -> Result<crate::Exit, crate::ShellError>
    where
        M: Send + 'static,
    {
        self.launch(Launch::Desktop, setup)
    }

    /// As [`run_with`](App::run_with), with no window and no display, as
    /// [`run_headless`](App::run_headless) runs.
    #[cfg(feature = "shell")]
    pub fn run_headless_with(
        self,
        setup: impl FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError> + 'static,
    ) -> Result<crate::Exit, crate::ShellError>
    where
        M: Send + 'static,
    {
        self.launch(Launch::Headless, setup)
    }

    /// The builder's part, then `setup`, in the shell `launch` picks:
    /// both shells take the same setup, so an application runs the same
    /// with a display or without one.
    #[cfg(feature = "shell")]
    fn launch(
        self,
        launch: Launch,
        setup: impl FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError> + 'static,
    ) -> Result<crate::Exit, crate::ShellError>
    where
        M: Send + 'static,
    {
        let (config, setup) = self.prepared(setup)?;
        let ran = match launch {
            Launch::Desktop => crate::run(config, setup),
            Launch::Headless => crate::run_headless(config, setup),
        };
        // The last lines logged are written before the program goes on
        // to end, unless stderr does not take them.
        ljos_runtime::stderr::flush();
        ran
    }

    /// The root the builder names, as [`run_root`](App::run_root) makes
    /// it, for a shell that is not started here.
    #[cfg(all(feature = "android", target_os = "android"))]
    fn root_setup(&self) -> Result<RootSetup<M>, crate::ShellError> {
        let Some(root) = self.root.clone() else {
            return Err(crate::ShellError::Setup(
                "the application names no root component (App::root)".into(),
            ));
        };
        Ok(Box::new(move |setup: &mut crate::Setup<'_, M>| {
            setup
                .engine()
                .create_from_url(&root, None, Vec::new())
                .map_err(|e| -> crate::SetupError { e.to_string().into() })
        }))
    }

    /// The window's configuration and the shell's setup: the builder's
    /// part, then `setup`.
    #[cfg(feature = "shell")]
    #[allow(
        clippy::type_complexity,
        reason = "a type alias cannot name the returned `impl FnOnce` on stable Rust"
    )]
    fn prepared(
        self,
        setup: impl FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError> + 'static,
    ) -> Result<
        (
            crate::ShellConfig,
            impl FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError> + 'static,
        ),
        crate::ShellError,
    >
    where
        M: Send + 'static,
    {
        let Self {
            title,
            size,
            shell_config,
            modules,
            source,
            context,
            on_window,
            mut on_message,
            log,
            #[cfg(feature = "mcp")]
            inspector,
            #[cfg(feature = "dev-qml")]
            dev,
            #[cfg(feature = "user-qml-module")]
            user_qml,
            ..
        } = self;
        // A development build started to follow the developer's saves
        // writes them where its user layer reads.
        #[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
        let user_qml = crate::dev_sources::follow(user_qml);
        // The user's files go over the application's in place of them.
        #[cfg(feature = "user-qml-module")]
        let (source, user_qml) = match user_qml {
            Some(config) => (None, Some((source.unwrap_or_default(), config))),
            None => (source, None),
        };
        #[cfg(feature = "mcp")]
        let inspector = inspector_to_serve(inspector)?;
        #[cfg(not(feature = "mcp"))]
        if let Some(note) = unbuilt_inspector(std::env::var_os("LJOS_MCP").as_deref()) {
            eprintln!("{note}");
        }
        let config = shell_config
            .unwrap_or_else(|| crate::ShellConfig::new(title).with_size(size[0], size[1]));
        let setup = move |s: &mut crate::Setup<'_, M>| {
            // First of all, so that what the inspector, the modules and
            // the root log is written; a handler a module or `setup` sets
            // on the Engine afterwards replaces this one.
            log.unwrap_or(Log::Stderr).install(s.engine());
            // Before the root is made: what it logs and does is seen.
            #[cfg(feature = "mcp")]
            if let Some(inspector) = &inspector {
                inspector.serve(s)?;
            }
            // The shell's Engine already holds the standard modules;
            // `install` must not register them a second time, so it
            // is the first half of the `prepare` `build_engine` uses.
            #[cfg(feature = "dev-qml")]
            let source = Source {
                source,
                texts: dev.texts,
            };
            install(s.engine(), modules, source);
            // After the modules, whose types the user's files compile
            // against; before the context, whose values may be objects
            // of the user's types.
            #[cfg(feature = "user-qml-module")]
            if let Some((pack, config)) = user_qml {
                // Its fonts and pictures, as `install` registers a pack it
                // is given: this one goes to the user's files instead.
                register_pack_files(s.engine(), &pack);
                // The application's own file, which the user's files do
                // not replace.
                read_own_conf(s.engine(), &pack);
                // A program linked with the compiler reads the user's
                // files with it; one of a set loads the set's `compiler`
                // module when the user's first file comes.
                #[cfg(feature = "user-qml")]
                s.link_user_compiler(crate::oracle::EngineOracle::from_engine);
                s.user_qml(pack, config);
            }
            put_context(s.engine(), context, on_window);
            #[cfg(all(feature = "dev", feature = "dev-qml"))]
            s.set_qml_dirs(dev.dirs);
            #[cfg(all(feature = "dev-qml", not(feature = "dev")))]
            drop(dev.dirs);
            if let Some(handler) = on_message.take() {
                s.on_message(handler);
            }
            setup(s)
        };
        Ok((config, setup))
    }
}

/// The root's half of the setup, made before the shell that runs it.
#[cfg(all(feature = "android", target_os = "android"))]
type RootSetup<M> =
    Box<dyn FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError>>;

/// Runs an application in an Android activity: call it from the
/// application library's `android_main`, and return after it.
///
/// `build` makes the builder, once per process, on the application's own
/// thread: the application outlives every activity (a rotation, Back, the
/// system ending a hidden one), and each later activity only lends it a
/// screen again. The QML root fills the screen; there is one window.
///
/// ```ignore
/// #[unsafe(no_mangle)]
/// fn android_main(app: ljos::android::AndroidApp) {
///     ljos::run_android(app, || {
///         ljos::App::new("Hello")
///             .source(ljos::include_qml!("qml.pack"))
///             .root("Main")
///     });
/// }
/// ```
#[cfg(all(feature = "android", target_os = "android"))]
pub fn run_android<M: Send + 'static>(
    app: crate::android::AndroidApp,
    build: impl FnOnce() -> App<M> + Send + 'static,
) {
    android_main(app, move || {
        let app = build();
        let root = app.root_setup()?;
        Ok((app, root))
    });
}

/// As [`run_android`], with the root made by `setup` from the shell's
/// full setup, as [`App::run_with`] makes it on a desktop: the builder's
/// part (the log, the inspector, the modules, the pack's and the user's
/// files, the context) is in when `setup` runs, and `setup` can make side
/// streams ([`Setup::batch`](crate::Setup::batch)), hear the user's
/// reports and open the root it returns. Both run once per process, on
/// the application's thread, one after the other; a later activity only
/// lends the application a screen again.
///
/// ```ignore
/// #[unsafe(no_mangle)]
/// fn android_main(app: ljos::android::AndroidApp) {
///     ljos::run_android_with(
///         app,
///         || ljos::App::new("Hello").source(ljos::include_qml!("qml.pack")),
///         |setup| {
///             let feed = setup.batch("feed", 64, ljos::BatchPolicy::DropOldest);
///             setup.on_batch(&feed, |engine, items| { /* … */ });
///             setup
///                 .engine()
///                 .create_from_url("Main", None, Vec::new())
///                 .map_err(|e| e.to_string().into())
///         },
///     );
/// }
/// ```
#[cfg(all(feature = "android", target_os = "android"))]
pub fn run_android_with<M: Send + 'static>(
    app: crate::android::AndroidApp,
    build: impl FnOnce() -> App<M> + Send + 'static,
    setup: impl FnOnce(&mut crate::Setup<'_, M>) -> Result<ObjectId, crate::SetupError> + Send + 'static,
) {
    android_main(app, move || Ok((build(), Box::new(setup) as RootSetup<M>)));
}

/// [`run_android`] and [`run_android_with`]: the builder and the root's
/// setup `made` gives, once, on the application's thread.
#[cfg(all(feature = "android", target_os = "android"))]
fn android_main<M: Send + 'static>(
    app: crate::android::AndroidApp,
    made: impl FnOnce() -> Result<(App<M>, RootSetup<M>), crate::ShellError> + Send + 'static,
) {
    ljos_shell::android::main::<M, RootSetup<M>>(app, move || {
        let prepared = made().and_then(|(mut app, root)| {
            // Unless the application chose, its log goes to logcat: stderr
            // goes nowhere on Android.
            if app.log.is_none() {
                app.log = Some(Log::Handler(Box::new(ljos_shell::android::log_entry)));
            }
            app.prepared(root)
        });
        match prepared {
            Ok((config, setup)) => (config, Box::new(crate::with_web(setup)) as RootSetup<M>),
            Err(e) => {
                let config = crate::ShellConfig::new(String::new());
                let failed: RootSetup<M> =
                    Box::new(move |_| Err(crate::SetupError::from(e.to_string())));
                (config, failed)
            }
        }
    });
}

/// Which of the shell's loops an [`App`] runs in.
#[cfg(feature = "shell")]
#[derive(Clone, Copy, Debug)]
enum Launch {
    /// Windows on the desktop ([`crate::run`]).
    Desktop,
    /// No window and no display ([`crate::run_headless`]).
    Headless,
}

/// What [`App::run_with`] serves: the environment's choice, or else the
/// builder's.
#[cfg(feature = "mcp")]
fn inspector_to_serve(
    caps: Option<crate::mcp::CapSet>,
) -> Result<Option<crate::mcp::Inspector>, crate::ShellError> {
    use crate::mcp::{CAPS_VAR, DIR_VAR, Inspector, RATE_VAR};
    let refused = |e: crate::mcp::InspectorError| crate::ShellError::Setup(e.to_string().into());
    if let Some(inspector) = Inspector::from_env()
        .map_err(|e| crate::ShellError::Setup(format!("{CAPS_VAR}: {e}").into()))?
    {
        return Ok(Some(inspector));
    }
    let Some(caps) = caps else {
        return Ok(None);
    };
    let inspector = Inspector::new(caps)
        .and_then(|i| i.rate_var(std::env::var_os(RATE_VAR).as_deref()))
        .map_err(refused)?;
    Ok(Some(
        match std::env::var_os(DIR_VAR).filter(|d| !d.is_empty()) {
            Some(dir) => inspector.below(dir),
            None => inspector,
        },
    ))
}

/// Said when `LJOS_MCP` asks a program built without the `mcp` feature
/// for an inspector, rather than nothing happening.
#[cfg(all(feature = "shell", not(feature = "mcp")))]
fn unbuilt_inspector(caps: Option<&std::ffi::OsStr>) -> Option<String> {
    caps.filter(|c| !c.is_empty()).map(|c| {
        format!(
            "ljos: LJOS_MCP={} asks for the inspector, but this program was built without \
             the `mcp` feature of `ljos`: nothing is served",
            c.to_string_lossy()
        )
    })
}

/// The components an application starts with, and with `dev-qml` what
/// `Qt.createQmlObject` reads from the disk beyond them.
#[cfg(feature = "dev-qml")]
struct Source {
    source: Option<MapSource>,
    texts: Option<crate::texts::DiskTexts>,
}

#[cfg(not(feature = "dev-qml"))]
type Source = Option<MapSource>;

/// Registers the application's modules, hands over its components
/// and puts its context state in scope, in that order: a context
/// value may be an object of a type a module just registered, and
/// the root — made next — sees all of it. The window hooks go in before
/// the root too: its windows open after.
fn prepare(
    engine: &Engine,
    modules: Vec<Module>,
    source: Source,
    context: Vec<BuildStep>,
    on_window: Vec<BuildStep>,
) {
    install(engine, modules, source);
    put_context(engine, context, on_window);
}

/// What a program says as it starts when it registered no part of the
/// standard modules, `registered` being the parts it did register: why its
/// first `Rectangle` will fail, and the two ways out.
#[cfg(any(test, not(feature = "standard")))]
fn no_standard_module<T>(registered: &[T]) -> Option<&'static str> {
    registered.is_empty().then_some(
        "no standard module is registered: turn on ljos's `standard` feature, \
         or register the modules.rs a build writes (ljos::build)",
    )
}

/// The first half of [`prepare`]: the modules, then the components.
fn install(engine: &Engine, modules: Vec<Module>, source: Source) {
    for module in modules {
        module(engine);
    }
    // Without `standard` the shell registers no standard module, and a
    // program that names none of their parts (no build's `modules.rs`)
    // would fail on its first `Rectangle` with no word of why. A
    // `default-features = false` manifest written before the feature
    // existed is the one that meets this.
    #[cfg(not(feature = "standard"))]
    if let Some(warning) = no_standard_module(&engine.registered_parts()) {
        // Through the engine's log, which reaches the app's log handler
        // where stderr goes nowhere (Android); it adds the `warning:` level.
        engine.warn(warning.to_owned());
    }
    #[cfg(feature = "dev-qml")]
    if let Some(source) = &source.source {
        register_pack_files(engine, source);
        read_own_conf(engine, source);
    }
    #[cfg(feature = "dev-qml")]
    match source {
        Source {
            source,
            texts: Some(texts),
        } => texts.install(engine, source),
        Source {
            source: Some(source),
            texts: None,
        } => engine.set_component_source(source),
        Source { .. } => {}
    }
    #[cfg(not(feature = "dev-qml"))]
    if let Some(source) = source {
        register_pack_files(engine, &source);
        read_own_conf(engine, &source);
        engine.set_component_source(source);
    }
}

/// Gives the controls the settings of the configuration file `source`
/// carries as the program's own ([`ljos_controls::BUILT_CONF`], which a
/// build puts there), as a Qt program reads the one its build compiled in
/// as it starts: before the root is made. A file `QT_QUICK_CONTROLS_CONF`
/// names is read in its place, and each style's variables come before
/// either ([`ljos_controls::MaterialDefaults::from_vars_and_own`]). A pack
/// that carries none leaves what the shell read from the environment.
pub(crate) fn read_own_conf(engine: &Engine, source: &MapSource) {
    let Some(own) = source.resource(ljos_controls::BUILT_CONF) else {
        return;
    };
    let own = String::from_utf8_lossy(own);
    ljos_controls::set_material_defaults(
        engine,
        ljos_controls::MaterialDefaults::from_vars_and_own(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path).ok(),
            Some(&own),
        ),
    );
}

/// Makes the files `source` carries besides its QML (a pack's fonts and
/// pictures, [`build::Options::with_files`](crate::build::Options::with_files))
/// what their URLs load: beside the QML files that name them, and at
/// each other address the pack gives one (a module's `qrc:` address).
/// Their bytes stay where the pack has them. A picture a build that shakes
/// left out ([`MapSource::left_out_files`]) fails to load saying so. [`App::source`] and
/// [`create_root`] call this; a setup that gives the Engine a pack
/// itself calls it first.
pub fn register_pack_files(engine: &Engine, source: &MapSource) {
    let platform = ljos_platform::Platform::of(engine);
    let images = ljos_quick::ImageStore::of(engine);
    let register = |url: &str, bytes: &ljos_engine::ResourceBytes| {
        platform.register_kept_resource(url, bytes.clone());
        images.register_kept_resource(url, bytes.clone());
    };
    for (path, bytes) in source.resources() {
        // One the pack carries only for its address has that for its path,
        // and is nowhere beside the QML.
        if !path.starts_with("qrc:/") {
            register(&source.resource_url(path), bytes);
        }
    }
    for (address, path) in source.resource_addresses() {
        if let Some(bytes) = source.resource(path) {
            register(address, bytes);
        }
    }
    // A picture a computed path names that a build that shakes left out
    // says so, and how to keep it, where it would say it is not there.
    for path in source.left_out_files() {
        images.register_left_out(source.resource_url(path), path);
    }
    install_pack_catalogs(engine, source);
}

/// The directory of a pack that holds its catalogues, one `.ljl` file a
/// language (`ljos::build` writes them from the application's `i18n`).
const CATALOGS: &str = "i18n/";

/// A catalogue's bytes where the pack holds them, uncopied.
struct PackBytes(ljos_engine::ResourceBytes);

impl AsRef<[u8]> for PackBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Installs the catalogues `source` carries, in name order as `ljos run`
/// installs a directory's, and tells `engine` those its build left out,
/// so that a UI language that would use one says so.
fn install_pack_catalogs(engine: &Engine, source: &MapSource) {
    let is_catalog = |path: &str| path.starts_with(CATALOGS) && path.ends_with(".ljl");
    // `resources` are in name order.
    for (path, bytes) in source.resources().filter(|&(path, _)| is_catalog(path)) {
        match ljos_i18n::Ljl::open(PackBytes(bytes.clone())) {
            Ok(catalog) => engine.install_catalog(Box::new(catalog)),
            // The program runs in its source language rather than not at all.
            Err(error) => engine.warn(format!("{path}: {error}")),
        }
    }
    let left_out: Vec<String> = source
        .left_out_files()
        .filter(|&path| is_catalog(path))
        .map(|path| path[CATALOGS.len()..path.len() - ".ljl".len()].to_owned())
        .collect();
    if !left_out.is_empty() {
        engine.set_left_out_catalogs(left_out);
    }
}

/// The second half of [`prepare`]: the context, then the window hooks.
fn put_context(engine: &Engine, context: Vec<BuildStep>, on_window: Vec<BuildStep>) {
    for put in context {
        put(engine);
    }
    for hook in on_window {
        hook(engine);
    }
}

/// Gives `engine` the components `source` and creates the one at
/// `root`: the two lines every setup closure that shows compiled
/// QML writes, for a caller that stays with [`crate::run`] and its
/// setup rather than the builder.
pub fn create_root(
    engine: &Engine,
    source: MapSource,
    root: &str,
) -> Result<ObjectId, EngineError> {
    register_pack_files(engine, &source);
    read_own_conf(engine, &source);
    engine.set_component_source(source);
    engine.create_from_url(root, None, Vec::new())
}

#[cfg(all(test, feature = "shell", not(feature = "mcp")))]
mod tests {
    use std::ffi::OsStr;

    use super::{no_standard_module, unbuilt_inspector};

    #[test]
    fn a_program_that_registers_no_standard_module_says_so_and_one_that_does_not() {
        let warning = no_standard_module::<&str>(&[]).expect("said");
        assert!(
            warning.contains("no standard module is registered"),
            "{warning}"
        );
        assert!(warning.contains("`standard` feature"), "{warning}");
        assert!(warning.contains("modules.rs"), "{warning}");
        assert_eq!(no_standard_module(&["quick::ITEMS"]), None);
    }

    #[test]
    fn a_program_without_the_inspector_says_so_when_asked_for_it() {
        let note = unbuilt_inspector(Some(OsStr::new("inspect,input"))).expect("said");
        assert!(note.contains("`mcp` feature"), "{note}");
        assert!(note.contains("LJOS_MCP=inspect,input"), "{note}");
        assert_eq!(unbuilt_inspector(None), None);
        assert_eq!(unbuilt_inspector(Some(OsStr::new(""))), None);
    }
}

/// Where a program keeps its updates and how it tries a new one
/// ([`App::update_slots`]).
#[derive(Clone, Debug)]
pub struct UpdateSlots {
    dir: std::path::PathBuf,
    quiet: std::time::Duration,
    held: bool,
}

impl UpdateSlots {
    /// The slots in `dir`, made at the first start that finds none; a
    /// trial is promoted after [`TRIAL_QUIET`](crate::update::TRIAL_QUIET).
    pub fn new(dir: impl Into<std::path::PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            quiet: crate::update::TRIAL_QUIET,
            held: false,
        }
    }

    /// The directory the slots are in.
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    /// A trial is promoted after `quiet` with no supervisor down and no
    /// fault that reached the application. The
    /// variable [`TRIAL_MS_VAR`](crate::update::TRIAL_MS_VAR) wins over it.
    #[must_use]
    pub fn quiet(mut self, quiet: std::time::Duration) -> Self {
        self.quiet = quiet;
        self
    }

    /// A trial is promoted only once the program also says it is healthy,
    /// as it learns it (its server answered, say):
    /// [`Trial::of(engine).healthy(engine)`](crate::update::Trial::healthy).
    /// One it never says so of is rolled back at the next start.
    #[must_use]
    pub fn held(mut self) -> Self {
        self.held = true;
        self
    }
}
