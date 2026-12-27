//! What a step can ask of a running QML application, independent of who runs it.

use std::fmt;

use serde_json::Value;

pub mod android;
pub(crate) mod attached;
#[cfg(target_os = "linux")]
pub mod desktop;
pub mod fake_platform;
pub mod inspector;
pub mod ljos;
pub mod lsp;
pub mod qt;
mod rfb;
pub mod testrun;
pub mod top;

#[derive(Debug, thiserror::Error)]
pub enum BackendError {
    /// The backend exists but the capability does not yet. Reported as pending.
    #[error("not implemented yet: {0}")]
    NotImplemented(&'static str),
    /// The oracle cannot do this (e.g. Qt cannot read default accessible names).
    #[error("unsupported on the {backend} backend: {what}")]
    Unsupported {
        backend: &'static str,
        what: &'static str,
    },
    #[error("{0}")]
    Failed(String),
    /// An inspector's tool refused, with the code it refused with
    /// (`stale_ref`, `not_found`, …), so that a step can tell a window that
    /// moved on since it looked from one that is wrong.
    #[error("{tool}: {message}")]
    Refused {
        tool: String,
        code: String,
        message: String,
    },
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, BackendError>;

/// A QML source file staged by a `Given` step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QmlFile {
    pub name: String,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warning,
    Critical,
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "error",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// One node of the accessibility tree, as an assistive technology sees it;
/// the Ljós backend reads it straight off the scene's tree.
pub use ljos_a11y::AccessibleNode as A11yNode;

/// What a scenario sees of the files of an application's user
/// (`user-qml`).
#[derive(Debug, Clone, Default)]
pub struct UserSeen {
    /// The user's files are compiled and run.
    pub active: bool,
    /// The user's files are being compiled, to run when they are.
    pub compiling: bool,
    /// A watch is kept.
    pub watching: bool,
    /// Saves applied.
    pub reloads: u64,
    /// What the application's fault handler was told.
    pub told: Vec<String>,
    /// The user's directory, as a `file:` URL with no `/` at its end.
    pub dir: String,
    /// A compiler was made for QML a script holds as text, or for a file
    /// the application was not built with.
    pub texts: bool,
    /// How often the application was woken while it was last left alone.
    pub woken: u64,
    /// The files were last read again, as asked, and were as they were.
    pub read_unchanged: bool,
}

/// Why a changed file was not applied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReloadFailure {
    /// The file's name with `.qml`; empty when the fault is in no one file.
    pub file: String,
    /// 1-based; 0 when unknown.
    pub line: u32,
    pub message: String,
}

/// A fault no UI boundary took: what a host shows over the application.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApplicationFault {
    /// `"Panic"`, `"JsInterrupted"`, `"Startup"`, ...
    pub kind: String,
    pub message: String,
}

/// A backdrop a window asks the window system for, in a scenario's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackdropAsked {
    /// `"blurred"` or `"glass"`.
    pub kind: &'static str,
    /// `"light"`, `"dark"`, or `"the system's"` when the window leaves it
    /// to the window system.
    pub look: &'static str,
}

/// A drag out of the window, as the window system is asked to carry it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragOutAsked {
    /// What it offers, by MIME type, in order.
    pub formats: Vec<(String, String)>,
    /// The actions it allows, by name, in the order copy, move, link.
    pub allowed: Vec<String>,
    /// The action it proposes.
    pub proposed: String,
}

/// The fingers down in one frame of touch input: `(id, x, y)`.
pub type TouchFrame = Vec<(u32, f64, f64)>;

/// What a pointer does in one step of a press, drag and release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerStep {
    Press,
    /// With the button held if it was pressed and not yet released.
    Move,
    Release,
}

/// A mouse button other than the left one, which `touch` and `pointer`
/// use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherButton {
    Right,
    Middle,
}

/// How far a wheel event scrolls, with Qt's signs: positive is away from
/// the user (content goes up or left to its beginning).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelBy {
    /// Notches of a mouse wheel, sideways and lengthways.
    Notches(f64, f64),
    /// Pixels, from a device that scrolls by the pixel (a touchpad).
    Pixels(f64, f64),
}

/// What an assistive technology asks of a node besides a press and the
/// focus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum A11yAction {
    Increase,
    Decrease,
    SetValue(f64),
    /// `(0, 1)` is down and `(-1, 0)` left; by a page, or else by a step.
    Scroll {
        dx: i8,
        dy: i8,
        page: bool,
    },
    /// The node's default action: what a screen reader's "activate" does.
    Press,
    /// Come into view.
    ShowOnScreen,
    Expand,
    Collapse,
}

/// A setting of the system an application adapts to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SystemSetting {
    DarkScheme(bool),
    HighContrast(bool),
    ReducedMotion(bool),
    /// How much larger than written the user wants text.
    FontScale(f64),
    /// Whether an assistive technology reads the application.
    ScreenReader(bool),
    /// Solid backgrounds in place of translucent ones.
    ReducedTransparency(bool),
    DifferentiateWithoutColor(bool),
    /// Shapes around controls (iOS's Show Borders).
    ShowBorders(bool),
    /// Whether the platform itself draws Liquid Glass.
    LiquidGlass(bool),
    /// Clear or Tinted: the slider at its end.
    GlassLook(ljos_a11y::GlassLook),
    /// Where the Liquid Glass slider stands, from 0 (Clear) to 1 (Tinted).
    GlassTint(f64),
    /// The accent colour the user picked, or none.
    Accent(Option<ljos_a11y::Accent>),
    /// How large the user wants a sidebar's rows and icons.
    SidebarSize(ljos_a11y::SidebarSize),
    /// How far, in pixels, a pointer goes before a press is a drag: what a
    /// platform such as Android says its touch slop is.
    DragDistance(i32),
}

/// A step of a drag that comes from another application.
#[derive(Clone, Debug, PartialEq)]
pub enum OutsideDrag {
    /// It comes over the window at this point, offering these MIME types
    /// with these contents.
    Enter {
        formats: Vec<(String, String)>,
        at: (f64, f64),
    },
    /// It comes over the window at this point, offering these MIME
    /// types, before the window system has handed over what they hold.
    Offer {
        formats: Vec<String>,
        at: (f64, f64),
    },
    Move((f64, f64)),
    /// Where it is, the other application now proposes this action
    /// (`"copy"`, `"move"` or `"link"`).
    Propose(String),
    /// It leaves the window, or is given up.
    Leave,
    /// It is let go where it was last seen.
    Drop,
}

/// What the user does with a dialog the system shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemDialogAnswer {
    /// Chooses these files or this folder.
    Choose(Vec<String>),
    /// Presses the button with this text (`"OK"`).
    Button(String),
    /// Closes it without choosing.
    Dismiss,
}

/// What an assistive technology asks of a node that holds text.
/// Characters are counted from the start of the node's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum A11yTextAction {
    /// From the first character to the second, which may be before it.
    Select(usize, usize),
    ReplaceSelection(String),
    SetValue(String),
}

/// Where a scenario runs: in this process, on the desktop sandbox
/// (`@desktop`) or on a phone (`@android`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Headless,
    Desktop,
    Phone,
}

/// The surface the steps drive: a running application a scenario loads,
/// reads, writes and acts on. `!Send` is fine: cucumber 0.23 does not need
/// `Send`.
///
/// Every backend has these verbs. What only some have (more kinds of
/// input, the system around the application, the runtime's own tools) is
/// a capability trait, reached through the `as_` method of its name. A
/// step asks for it by the method of `dyn Backend` of the same name
/// (`b.input()?`), which says which backend lacks it.
pub trait Backend: fmt::Debug {
    fn name(&self) -> &'static str;

    /// Stage `files` and instantiate `entry` (one of them). May be called repeatedly.
    fn load(&mut self, files: &[QmlFile], entry: &str) -> Result<()>;

    fn set(&mut self, object: &str, property: &str, value: &Value) -> Result<()>;

    /// Replace the property by a binding to `expression`, as `Qt.binding` does.
    fn bind(&mut self, object: &str, property: &str, expression: &str) -> Result<()>;

    fn get(&mut self, object: &str, property: &str) -> Result<Value>;

    fn call(&mut self, object: &str, method: &str, args: &[Value]) -> Result<Value>;

    fn exists(&mut self, object: &str) -> Result<bool>;

    /// Let `ms` of application time pass (virtual on Ljós, real on Qt).
    fn advance(&mut self, ms: u64) -> Result<()>;

    /// Whether each question runs everything since `load` again, as Qt's
    /// recorder does in a fresh `qml6`: a question then costs all the time
    /// waited before it, and a step that looks often should look less often.
    fn replays(&self) -> bool {
        false
    }

    /// The scenario's web server is `web`: one that replays has the server
    /// answer each run as it did the first.
    fn served_by(&mut self, _web: &crate::web::WebServer) {}

    /// Whether the application's time is the machine's, as a phone's is:
    /// a wait then takes as long as it says, and the looks within it take
    /// time of their own.
    fn clock_is_real(&self) -> bool {
        false
    }

    /// Click the control with this accessible role and name, as a hand
    /// would: in its middle, with the pointer moved there first.
    fn click(&mut self, role: &str, name: &str) -> Result<()>;

    /// Press and release a key chord (`"Ctrl+S"`, `"Tab"`), as a keyboard does.
    fn key(&mut self, chord: &str) -> Result<()>;

    /// One half of a click, or a move between the two: what a held or
    /// dragged pointer is made of.
    fn pointer(&mut self, step: PointerStep, x: f64, y: f64) -> Result<()>;

    fn a11y_tree(&mut self) -> Result<A11yNode>;

    fn log(&mut self) -> Result<Vec<LogEntry>>;

    /// PNG bytes of the window.
    fn grab(&mut self) -> Result<Vec<u8>>;

    /// Which frame the last [`grab`](Self::grab) read and which root the
    /// application shows now, in words, for a picture that is not the one
    /// wanted. `None` where the picture is made when it is asked for, so
    /// that it can only be of the scene as it is.
    fn grabbed(&mut self) -> Option<String> {
        None
    }

    /// The scenario as a device with a panel `width` by `height` draws
    /// it: the same program, time and pointer, with no JavaScript engine,
    /// on the device's own types and renderer.
    fn device_picture(&mut self, _width: u32, _height: u32) -> Result<ljos_render::RgbaImage> {
        Err(BackendError::NotImplemented("drawing as a device does"))
    }

    /// The pixel at `x`, `y` in each picture of the window kept since
    /// [`Environment::keep_pictures`], oldest first.
    fn kept_pixels(&mut self, _x: u32, _y: u32) -> Result<Vec<[u8; 4]>> {
        Err(BackendError::NotImplemented("the window's pictures kept"))
    }

    /// Puts back what the scenario changed outside its application (a
    /// device's settings, say), once its steps are done, and fails with
    /// what it reads if that is not as the scenario found it.
    fn put_back(&mut self) -> Result<()> {
        Ok(())
    }

    fn as_input(&mut self) -> Option<&mut dyn Input> {
        None
    }

    fn as_assistive(&mut self) -> Option<&mut dyn Assistive> {
        None
    }

    fn as_files(&mut self) -> Option<&mut dyn Files> {
        None
    }

    fn as_environment(&mut self) -> Option<&mut dyn Environment> {
        None
    }

    fn as_platform(&mut self) -> Option<&mut dyn Platform> {
        None
    }

    fn as_application(&mut self) -> Option<&mut dyn Application> {
        None
    }

    fn as_reload(&mut self) -> Option<&mut dyn Reload> {
        None
    }

    fn as_probes(&mut self) -> Option<&mut dyn Probes> {
        None
    }

    fn as_tooling(&mut self) -> Option<&mut dyn Tooling> {
        None
    }

    fn as_device(&mut self) -> Option<&mut dyn Device> {
        None
    }
}

/// A capability the backend lacks: not yet written, or, for Ljós's own
/// extensions, something the oracle has nothing like.
fn lacks(backend: &'static str, what: &'static str, own: bool) -> BackendError {
    if own {
        BackendError::Unsupported { backend, what }
    } else {
        BackendError::NotImplemented(what)
    }
}

impl dyn Backend + '_ {
    /// What the backend can do as [`Input`].
    ///
    /// # Errors
    /// It cannot.
    pub fn input(&mut self) -> Result<&mut dyn Input> {
        let backend = self.name();
        self.as_input().ok_or_else(|| {
            lacks(
                backend,
                "input beyond a click, a key and the pointer",
                false,
            )
        })
    }

    /// What the backend can do as [`Assistive`].
    ///
    /// # Errors
    /// It cannot.
    pub fn assistive(&mut self) -> Result<&mut dyn Assistive> {
        let backend = self.name();
        self.as_assistive()
            .ok_or_else(|| lacks(backend, "an assistive technology's requests", false))
    }

    /// What the backend can do as [`Files`].
    ///
    /// # Errors
    /// It cannot.
    pub fn files(&mut self) -> Result<&mut dyn Files> {
        let backend = self.name();
        self.as_files()
            .ok_or_else(|| lacks(backend, "files beside the QML", false))
    }

    /// What the backend can do as [`Environment`].
    ///
    /// # Errors
    /// It cannot.
    pub fn environment(&mut self) -> Result<&mut dyn Environment> {
        let backend = self.name();
        self.as_environment()
            .ok_or_else(|| lacks(backend, "the environment the application starts in", false))
    }

    /// What the backend can do as [`Platform`].
    ///
    /// # Errors
    /// It cannot.
    pub fn platform(&mut self) -> Result<&mut dyn Platform> {
        let backend = self.name();
        self.as_platform()
            .ok_or_else(|| lacks(backend, "the system's services", false))
    }

    /// What the backend can do as [`Application`].
    ///
    /// # Errors
    /// It cannot.
    pub fn application(&mut self) -> Result<&mut dyn Application> {
        let backend = self.name();
        self.as_application()
            .ok_or_else(|| lacks(backend, "the application around the QML", false))
    }

    /// What the backend can do as [`Reload`].
    ///
    /// # Errors
    /// It cannot.
    pub fn reloading(&mut self) -> Result<&mut dyn Reload> {
        let backend = self.name();
        self.as_reload()
            .ok_or_else(|| lacks(backend, "hot reload", true))
    }

    /// What the backend can do as [`Probes`].
    ///
    /// # Errors
    /// It cannot.
    pub fn probes(&mut self) -> Result<&mut dyn Probes> {
        let backend = self.name();
        self.as_probes()
            .ok_or_else(|| lacks(backend, "seeing inside the runtime", true))
    }

    /// What the backend can do as [`Tooling`].
    ///
    /// # Errors
    /// It cannot.
    pub fn tooling(&mut self) -> Result<&mut dyn Tooling> {
        let backend = self.name();
        self.as_tooling()
            .ok_or_else(|| lacks(backend, "Ljós's own tooling", true))
    }

    /// What the backend can do as [`Device`].
    ///
    /// # Errors
    /// It cannot.
    pub fn device(&mut self) -> Result<&mut dyn Device> {
        let backend = self.name();
        self.as_device()
            .ok_or_else(|| lacks(backend, "a phone the application runs on", false))
    }
}

/// What became of a link the application was opened at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkOutcome {
    /// The application took it.
    Taken,
    /// The application has no router yet: the first one decides, and
    /// where it goes says what it decided.
    Waiting,
    /// It is the system's to open elsewhere.
    LeftToSystem,
}

/// One step of the system's Back: a swipe (predictive back) as it goes,
/// or a lone `Invoked` for a key or a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackSwipe {
    Started,
    Progressed,
    Cancelled,
    Invoked,
}

/// What the user and the system do to an application on a phone, which
/// owns its screen, takes it away and gives it back, and ends a hidden
/// application's screen to save memory (ARCHITECTURE.md §10.2).
pub trait Device: Backend {
    /// The user goes to the home screen; the application stays running.
    fn leave_for_home(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("going to the home screen"))
    }

    /// The user opens the application again, from its icon or the
    /// recent applications.
    fn open_again(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "opening the application again",
        ))
    }

    /// The user turns the phone a quarter turn, to `landscape` or back to
    /// `portrait`.
    fn turn(&mut self, _landscape: bool) -> Result<()> {
        Err(BackendError::NotImplemented("turning the phone"))
    }

    /// The user presses or swipes Back.
    fn back(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("Back"))
    }

    /// The system ends the screen of the hidden application, keeping the
    /// application (Android's activity, destroyed; its process kept).
    fn end_screen(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the system ending the application's screen",
        ))
    }

    /// The application's process is running.
    fn running(&mut self) -> Result<bool> {
        Err(BackendError::NotImplemented(
            "whether the application's process runs",
        ))
    }

    /// The application is the one the user sees.
    fn in_front(&mut self) -> Result<bool> {
        Err(BackendError::NotImplemented(
            "which application is in front",
        ))
    }

    /// The system thinks the application stopped answering.
    fn not_responding(&mut self) -> Result<bool> {
        Err(BackendError::NotImplemented(
            "an application not responding",
        ))
    }

    /// What the system logged of the application's process aborting
    /// since the scenario started, one line each: a call into Java its
    /// checks refused (Android's CheckJNI), a misuse the C library caught,
    /// the signal it ended on.
    fn aborts(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented(
            "what the system logs of an abort",
        ))
    }

    /// The developer connects to the inspector of the application on the
    /// phone from the computer (`ljos android connect`: a port forwarded
    /// over adb, the token read with `run-as`); the inspector steps then
    /// ask that inspector.
    fn connect_inspector(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "connecting to the inspector of the application on the phone",
        ))
    }

    /// The developer undoes that connect (`ljos android disconnect`): the
    /// port forwarded for it goes.
    fn disconnect_inspector(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "disconnecting from the inspector of the application on the phone",
        ))
    }

    /// The application is started anew, so that its inspector listens at
    /// another port, and the developer connects to it again with the same
    /// token file (`ljos android connect`): the forward the last connect
    /// made leads nowhere now.
    fn connect_inspector_anew(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "connecting to the inspector of the application started anew",
        ))
    }

    /// Whether the port the developer's last connect forwarded, as they
    /// disconnected or connected to the application started anew, is
    /// still forwarded to the phone.
    fn inspector_forwarded(&mut self) -> Result<bool> {
        Err(BackendError::NotImplemented(
            "the forwards of this computer to the phone",
        ))
    }

    /// The system tells the application it is short of memory (Android's
    /// `onTrimMemory`, `am send-trim-memory`).
    fn short_of_memory(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the system being short of memory",
        ))
    }

    /// The bytes the application said it gave back the last time the
    /// system was short of memory: what it draws again (glyph atlas,
    /// textures, decoded pictures), never its objects or their values.
    fn memory_given_back(&mut self) -> Result<usize> {
        Err(BackendError::NotImplemented(
            "the memory the application gave back",
        ))
    }

    /// The system ends the application's process, as it ends a hidden
    /// one to save memory; the user opening it again starts a new one.
    fn end_process(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the system ending the application's process",
        ))
    }

    /// The application keeps `secret` as `key` of `service` in the
    /// system's store of secrets.
    fn keep_secret(&mut self, service: &str, key: &str, secret: &str) -> Result<()> {
        let _ = (service, key, secret);
        Err(BackendError::NotImplemented("keeping a secret"))
    }

    /// The application removes the secret kept as `key` of `service`.
    fn remove_secret(&mut self, service: &str, key: &str) -> Result<()> {
        let _ = (service, key);
        Err(BackendError::NotImplemented("removing a secret"))
    }

    /// The secret the application reads as `key` of `service`, if any.
    fn read_secret(&mut self, service: &str, key: &str) -> Result<Option<String>> {
        let _ = (service, key);
        Err(BackendError::NotImplemented("reading a secret"))
    }

    /// Whether `path` is a directory that is the application's own: the
    /// system keeps it for the application alone and removes it with it.
    fn own_directory(&mut self, path: &str) -> Result<bool> {
        let _ = path;
        Err(BackendError::NotImplemented(
            "a directory of the application's own",
        ))
    }

    /// The names the system gives the directory `name` it keeps for the
    /// application (Android's `files` or `cache` under the application's
    /// data directory), each one path to the same directory.
    fn app_directory(&mut self, name: &str) -> Result<Vec<String>> {
        let _ = name;
        Err(BackendError::NotImplemented(
            "a directory the system keeps for the application",
        ))
    }

    /// Whether any file of the application's own holds `text` as it is.
    fn files_hold(&mut self, text: &str) -> Result<bool> {
        let _ = text;
        Err(BackendError::NotImplemented(
            "searching the application's files",
        ))
    }

    /// The phone sends the application's package the broadcast `action`,
    /// as another application or the system would; it returns once the
    /// application's receivers have had it.
    fn broadcast(&mut self, action: &str) -> Result<()> {
        let _ = action;
        Err(BackendError::NotImplemented(
            "broadcasts to the application",
        ))
    }

    /// Whether the system keeps the application's permission to the
    /// document or folder `url` of a provider for as long as the
    /// application is installed, past its restarts.
    fn keeps_permission(&mut self, url: &str) -> Result<bool> {
        let _ = url;
        Err(BackendError::NotImplemented(
            "the permissions the system keeps to documents",
        ))
    }

    /// The phone's Downloads hold the file `path` (a `/` in it is a folder)
    /// with `text` in it, put there as the user would, before the
    /// application looks.
    fn put_download(&mut self, path: &str, text: &str) -> Result<()> {
        let _ = (path, text);
        Err(BackendError::NotImplemented(
            "files in the phone's Downloads",
        ))
    }

    /// Whether the phone's Downloads hold the file `path`.
    fn download_exists(&mut self, path: &str) -> Result<bool> {
        let _ = path;
        Err(BackendError::NotImplemented(
            "files in the phone's Downloads",
        ))
    }
}

/// Input besides a click by name, a key and the pointer's steps.
/// What an input method that tells the whole of what it holds holds;
/// positions count UTF-16 units.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldText {
    pub text: String,
    pub anchor: usize,
    pub cursor: usize,
    /// The part still being composed.
    pub compose: Option<std::ops::Range<usize>>,
}

/// Where an input method that places its windows by the text is told
/// the editor with focus, its cursor and each UTF-16 unit it composes
/// are, in the window's coordinates: `[x, y, width, height]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputMethodGeometry {
    pub editor: [f64; 4],
    pub cursor: [f64; 4],
    pub composing: Vec<[f64; 4]>,
}

pub trait Input: Backend {
    /// Hold a chord down until the keyboard has repeated it `repeats` times,
    /// then let go.
    fn key_hold(&mut self, chord: &str, repeats: u32) -> Result<()>;

    /// The window becomes, or stops being, the one the keyboard types into.
    fn window_active(&mut self, active: bool) -> Result<()>;

    fn touch(&mut self, x: f64, y: f64) -> Result<()>;

    /// The seat the application runs on has a keyboard (`present`) or has
    /// none, from before the application starts.
    fn seat_keyboard(&mut self, _present: bool) -> Result<()> {
        Err(BackendError::NotImplemented("a seat without a keyboard"))
    }

    /// Type `text` on the keyboard, one key press per character.
    fn type_text(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("typing text"))
    }

    /// The keys of `chord` pressed and let go, typing `text`: a character
    /// a layout composes with modifiers, as AltGr+Q types `@` on an
    /// Icelandic keyboard, which some systems report as Ctrl+Alt.
    fn type_chord(&mut self, _chord: &str, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a chord that types"))
    }

    /// A click of `button` at one place: down and up, with nothing between.
    fn click_button(&mut self, _button: OtherButton, _x: f64, _y: f64) -> Result<()> {
        Err(BackendError::NotImplemented("a click of another button"))
    }

    /// A click of the left button with the modifiers of `"Ctrl+Shift"`
    /// held.
    fn click_holding(&mut self, _modifiers: &str, _x: f64, _y: f64) -> Result<()> {
        Err(BackendError::NotImplemented("a click with modifiers held"))
    }

    /// `count` clicks of the left button at one place in quick
    /// succession: a double click, a triple click.
    fn clicks(&mut self, _count: u8, _x: f64, _y: f64) -> Result<()> {
        Err(BackendError::NotImplemented("a double or triple click"))
    }

    /// Press at `from`, move to `to` with the button held, release there.
    fn drag(&mut self, _from: (f64, f64), _to: (f64, f64)) -> Result<()> {
        Err(BackendError::NotImplemented("a drag"))
    }

    /// The application hands the item at `path` the press of `chord`, as
    /// a native type does (`ljos::input::send_input`): the focus stays
    /// where it is.
    fn send_key_to(&mut self, _chord: &str, _path: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a key sent to one item"))
    }

    /// The keys of `chord` go down and stay down (`down`), or come up.
    fn key_state(&mut self, _chord: &str, _down: bool) -> Result<()> {
        Err(BackendError::NotImplemented("a key held while time passes"))
    }

    /// [`Input::drag`] with the keys `modifiers` held, such as `"Ctrl"`.
    fn drag_holding(&mut self, _modifiers: &str, _from: (f64, f64), _to: (f64, f64)) -> Result<()> {
        Err(BackendError::NotImplemented("a drag with keys held"))
    }

    /// Fingers on the screen, frame by frame: in each, every finger down
    /// then, as `(id, x, y)`. A finger new in a frame comes down, one gone
    /// from it is lifted, and after the last frame every finger is. Frames
    /// are some milliseconds apart, as a touch screen reports them.
    fn touch_frames(&mut self, _frames: &[TouchFrame]) -> Result<()> {
        Err(BackendError::NotImplemented("fingers on a touch screen"))
    }

    /// The wheel turns, or a touchpad scrolls, with the pointer at `at`.
    fn wheel(&mut self, _at: (f64, f64), _by: WheelBy) -> Result<()> {
        Err(BackendError::NotImplemented("the wheel"))
    }

    /// [`Input::wheel`] with the keys `modifiers` held, such as `"Ctrl"`.
    fn wheel_holding(&mut self, _modifiers: &str, _at: (f64, f64), _by: WheelBy) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the wheel turned with keys held",
        ))
    }

    /// An input method shows `text` as what is being composed at the
    /// cursor; an empty text ends the composition with nothing typed.
    fn compose(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("an input method"))
    }

    /// An input method ends the composition and types `text`.
    fn commit(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("an input method"))
    }

    /// An input method tells the whole of what it holds: `text`, its
    /// selection and the part of it still being composed, in UTF-16
    /// units (Android's GameTextInput).
    fn input_method_holds(&mut self, _held: &HeldText) -> Result<()> {
        Err(BackendError::NotImplemented(
            "an input method that tells all it holds",
        ))
    }

    /// What an input method that places its windows by the text is told
    /// now (Android's CursorAnchorInfo); `None` without an editor that
    /// takes text.
    fn input_method_geometry(&mut self) -> Result<Option<InputMethodGeometry>> {
        Err(BackendError::NotImplemented(
            "an input method told where the text is",
        ))
    }
}

/// What an assistive technology asks of the application, besides reading
/// its tree.
pub trait Assistive: Backend {
    /// What a screen reader's "move the focus here" does to the node with
    /// this role and name. A node that refuses is not an error.
    fn a11y_focus(&mut self, role: &str, name: &str) -> Result<()>;

    /// An assistive technology asks the node with this role and name to
    /// do something. A node that refuses is not an error.
    fn a11y_act(&mut self, _role: &str, _name: &str, _action: A11yAction) -> Result<()> {
        Err(BackendError::NotImplemented(
            "an assistive technology's requests",
        ))
    }

    /// An assistive technology asks the node with this role and name to
    /// select or change its text. A node that refuses is not an error.
    fn a11y_text(&mut self, _role: &str, _name: &str, _action: A11yTextAction) -> Result<()> {
        Err(BackendError::NotImplemented(
            "an assistive technology's requests",
        ))
    }
}

/// Files that are not QML, beside the QML files or in the user's home.
pub trait Files: Backend {
    /// Put a file that is not QML (an image) beside the QML files, where a
    /// relative URL in them finds it.
    fn resource(&mut self, name: &str, bytes: &[u8]) -> Result<()>;

    /// A text file beside the QML files, where a relative URL finds it.
    fn text_file(&mut self, name: &str, text: &str) -> Result<()> {
        self.resource(name, text.as_bytes())
    }

    /// A text file in the user's home directory, at `path` below it.
    fn user_file(&mut self, _path: &str, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("the user's home directory"))
    }

    /// A folder of the system's at `at`, outside the user's home, holding
    /// a copy of the runner's folder `from` (a fixture under `features/`).
    fn system_folder(&mut self, _at: &str, _from: &std::path::Path) -> Result<()> {
        Err(BackendError::NotImplemented("the system's own folders"))
    }

    /// What the text file beside the QML files holds, once everything the
    /// application wrote has reached it; `None` when there is no file.
    fn read_text_file(&mut self, _name: &str) -> Result<Option<String>> {
        Err(BackendError::NotImplemented("reading back files"))
    }

    /// How many bytes the file beside the QML files holds, once the
    /// settings the application wrote have reached it; `None` when there
    /// is no file. For files that are not text. A file the application
    /// writes through a request is on disk once its reply came: a
    /// scenario waits for what the application does after that.
    fn file_size(&mut self, _name: &str) -> Result<Option<u64>> {
        Err(BackendError::NotImplemented("reading back files"))
    }
}

/// What the application starts with (a style, a locale, a clock, fonts)
/// and what the system says while it runs (settings, the language).
pub trait Environment: Backend {
    /// Make the translations of a Qt Linguist `.ts` file, or of a PO
    /// catalogue of messages (`.po`), available for the language it names
    /// (a `.ts` file's `language` attribute, a `.po` file's `Language:`
    /// header or else its file name). Nothing is shown in that language
    /// until it is the UI language.
    fn translation(&mut self, name: &str, text: &str) -> Result<()>;

    /// What assigning `Qt.uiLanguage` does.
    fn set_ui_language(&mut self, language: &str) -> Result<()>;

    /// The host makes another font the application font while the
    /// application runs: the default font with these attributes (`family`,
    /// `pointSize`, `pixelSize`, `weight`, `bold`, `italic`), or the
    /// default again for `None`.
    fn set_application_font(&mut self, _font: Option<&[(String, String)]>) -> Result<()> {
        Err(BackendError::NotImplemented(
            "changing the application font",
        ))
    }
    /// The program starts with the Qt Quick Controls style `name`, as
    /// `QT_QUICK_CONTROLS_STYLE` chooses it: a built-in style or a module
    /// of the scenario's files.
    fn controls_style(&mut self, _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("choosing a style"))
    }

    /// The program starts with `-style name` on its command line, which
    /// comes before the variables and the file.
    fn command_line_style(&mut self, _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a style on the command line"))
    }

    /// The program starts with this text in the file
    /// `QT_QUICK_CONTROLS_CONF` names.
    fn controls_configuration(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a controls configuration file",
        ))
    }

    /// The program starts with the variable `name` (one of
    /// `QT_QUICK_CONTROLS_`) set to `value`.
    fn controls_variable(&mut self, _name: &str, _value: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a controls variable"))
    }

    /// The program starts with the variable `name` set to `value`, as its
    /// environment had it: one of the directories it finds its files by
    /// (`XDG_DATA_DIRS`). A path in it is one of the scenario's system.
    fn environment_variable(&mut self, _name: &str, _value: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the application's environment",
        ))
    }

    /// The program starts with `QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT` set
    /// to `value`.
    fn resolve_urls_on_assignment(&mut self, _value: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT",
        ))
    }

    /// The program starts with these locale variables (`LANG`, `LC_ALL`,
    /// `LC_NUMERIC`, …) in its environment and no others.
    fn locale_environment(&mut self, _vars: &[(String, String)]) -> Result<()> {
        Err(BackendError::NotImplemented("a locale environment"))
    }

    /// The system says what the user prefers: before anything is loaded
    /// it is what the application starts with, after that it is a setting
    /// the user changed.
    fn system_setting(&mut self, _setting: SystemSetting) -> Result<()> {
        Err(BackendError::NotImplemented("system settings"))
    }

    /// The application sets a setting of the system itself, over what the
    /// system says.
    fn app_setting(&mut self, _setting: SystemSetting) -> Result<()> {
        Err(BackendError::NotImplemented(
            "an application's own settings",
        ))
    }

    /// The desktop's settings portal says a key's value: before anything
    /// is loaded, what the desktop had at start.
    fn desktop_setting(
        &mut self,
        _namespace: &str,
        _key: &str,
        _value: ljos_a11y::SettingValue,
    ) -> Result<()> {
        Err(BackendError::NotImplemented("a desktop's settings"))
    }

    /// The system says what it knows of its network: before anything is
    /// loaded, what it had at start.
    fn network(&mut self, _status: ljos_platform::NetworkStatus) -> Result<()> {
        Err(BackendError::NotImplemented("the system's network"))
    }

    /// The system says whether the application is shown, and in front:
    /// `Qt.application.state`, and Ljos.Lifecycle with it.
    fn application_state(&mut self, _state: ljos_controls::ApplicationState) -> Result<()> {
        Err(BackendError::NotImplemented("the application's state"))
    }

    /// A host sets the application palette's link colour, which QML cannot
    /// write: before anything is loaded, what it starts with.
    fn link_colour(&mut self, _colour: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a host's application palette"))
    }

    /// The wall clock a script's `Date` reads is `epoch_ms` (milliseconds
    /// since the UNIX epoch) when the application starts, and moves with
    /// application time.
    fn wall_clock(&mut self, _epoch_ms: f64) -> Result<()> {
        Err(BackendError::NotImplemented("a pinned wall clock"))
    }

    /// The local clock is `offset_s` seconds east of UTC: the zone an
    /// instant's local fields and the clock's hour and day steps are read
    /// in. Only Ljós has `Ljos.Core`'s clock.
    fn time_zone(&mut self, _offset_s: i32) -> Result<()> {
        Err(BackendError::NotImplemented("a pinned time zone"))
    }

    /// The program is built without the JavaScript engine: a file with an
    /// expression only that engine runs is refused when it loads, and the
    /// engine is never started. Given before anything is loaded.
    fn without_js_engine(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a program built without the JavaScript engine",
        ))
    }

    /// The files the scenario gives run the code compiled from them
    /// ahead of time, as a shipped application's do. Only Ljós compiles
    /// QML to native code.
    fn compiled_ahead_of_time(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("files compiled ahead of time"))
    }

    /// The files the scenario gives in Qt's QML are lowered to Ljós's own
    /// API (`Ljos.Ui`) before they compile, as `ljos run --compat=lower`
    /// does. Qt has no such API.
    fn qt_qml_lowered(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "Qt's QML lowered to Ljós's API",
        ))
    }

    /// Every run of code compiled ahead of time is compared with the
    /// dynamic one, a difference being a warning; or not (`on` false).
    fn aot_check(&mut self, _on: bool) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the cross-check of compiled code",
        ))
    }

    /// Every binding tier 1 runs is run in tier 2 as well and the two
    /// compared, a difference being a warning; or not (`on` false).
    fn tier1_check(&mut self, _on: bool) -> Result<()> {
        Err(BackendError::NotImplemented("the tier 1 cross-check"))
    }

    /// The limits on a run of JavaScript read a clock that moves ten
    /// milliseconds each time the interrupt polls it (about every 10k
    /// opcodes), and by `native` over
    /// each piece of native work a script asks for (compiling a component,
    /// making an object).
    fn js_clock(&mut self, _native: std::time::Duration) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a clock for JavaScript's time limits",
        ))
    }

    /// One run of JavaScript (a binding, a handler) is stopped after
    /// `hard`, in place of the long limit the tests otherwise give it, so a
    /// scenario can tell that limit from a load's.
    fn js_slice(&mut self, _hard: std::time::Duration) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a time limit on one run of JavaScript",
        ))
    }

    /// Each reading of the application's clock moves it on by `cost`, so
    /// that what the application spreads over time by that clock (making
    /// delegates ahead) takes the time of several screen refreshes.
    fn clock_reading(&mut self, _cost: std::time::Duration) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a clock each reading of which takes time",
        ))
    }

    /// From the first QML loaded on, a picture of the window is kept each
    /// time the window is drawn ([`Backend::kept_pixels`]).
    fn keep_pictures(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("the window's pictures kept"))
    }

    /// A web view waits `wait` for the storage of a profile made a moment
    /// ago before its page fails, until the scenario ends.
    fn profile_wait(&mut self, _wait: std::time::Duration) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a set time for web views to wait for a new profile",
        ))
    }

    /// A profile kept on disk made from now on stays unready once the web
    /// engine has readied its storage, until [`Environment::profile_ready`]
    /// lets it go, or the scenario ends.
    fn hold_new_profiles(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a new profile held unready by the scenario",
        ))
    }

    /// Waits until the web engine has readied the storage of the profile
    /// named `storage_name`, and lets it go if it is held.
    fn profile_ready(&mut self, _storage_name: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "waiting for a new profile's storage to be ready",
        ))
    }

    /// The application replaces the engine's log handler with one that
    /// keeps nothing.
    fn own_log_handler(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a log handler of the application's",
        ))
    }

    /// The limits on a run of JavaScript read a clock that moves ten
    /// milliseconds of the script's time each time the interrupt polls it,
    /// and `stall` in which the application does not have the processor.
    fn js_clock_stalled(&mut self, _stall: std::time::Duration) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a clock for JavaScript's time limits",
        ))
    }

    /// The application takes its standard keys (`StandardKey`, the keys
    /// of an entry) from `platform`'s key bindings, whatever the machine.
    fn key_bindings(&mut self, _platform: ljos_quick::keys::Platform) -> Result<()> {
        Err(BackendError::NotImplemented(
            "another platform's key bindings",
        ))
    }

    /// Text is set in the fonts installed on the machine, as a desktop
    /// application's is, instead of only the fonts the toolkit carries.
    /// Given before anything is loaded.
    fn system_fonts(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("the system's fonts"))
    }
}

/// What a program's tap on a microphone heard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeardSound {
    /// Frames (one sample of every channel) heard.
    pub frames: u64,
    /// Frames a second, as the last block said; 0 before any.
    pub sample_rate: u32,
    /// The largest magnitude of any sample.
    pub loudest: f32,
    /// How often the first channel crossed zero going up: a tone's cycles.
    pub cycles: u64,
}

/// The system's services: the clipboard, dialogs, drags from other
/// applications, permissions, sensors, a position, opening URLs, and what
/// the window system draws behind a window.
pub trait Platform: Backend {
    /// What the window system is asked to draw behind the window at
    /// `object`; `None` for nothing.
    fn window_backdrop(&mut self, _object: &str) -> Result<Option<BackdropAsked>> {
        Err(BackendError::NotImplemented("window backdrops"))
    }

    /// The buttons the window system is asked to give the title bar of
    /// the window at `object`, of "minimize", "maximize" and "close".
    fn title_bar_buttons(&mut self, _object: &str) -> Result<Vec<&'static str>> {
        Err(BackendError::NotImplemented("title bar buttons"))
    }

    /// The window system brings no files dragged in from other
    /// applications, as winit has none on Wayland.
    fn xhr_local_read(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "XMLHttpRequest reading local files",
        ))
    }

    /// The host lets a script's `fetch` read (or, with `write`, write)
    /// the files under `dir`, a directory beside the QML.
    fn allow_files(&mut self, _write: bool, _dir: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "letting fetch read and write files",
        ))
    }

    fn no_external_drops(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a window system without drops from outside",
        ))
    }

    /// The window system draws a blur behind a window when asked
    /// (`blur`), and its own glass (`glass`), as its host says.
    fn backdrop_support(&mut self, _blur: bool, _glass: bool) -> Result<()> {
        Err(BackendError::NotImplemented(
            "saying which backdrops the window system draws",
        ))
    }

    /// Put `text` on the clipboard, as copying it in another application
    /// does.
    fn set_clipboard(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("the clipboard"))
    }

    /// Put formatted text on the clipboard, as copying it in a rich text
    /// editor of another application does: `html`, and its characters as
    /// plain text beside it.
    fn set_clipboard_html(&mut self, _html: &str) -> Result<()> {
        Err(BackendError::NotImplemented("HTML on the clipboard"))
    }

    /// The text on the clipboard.
    fn clipboard(&mut self) -> Result<String> {
        Err(BackendError::NotImplemented("the clipboard"))
    }

    /// The application copies a picture of `width` by `height` pixels
    /// through its platform's clipboard, as a "Copy image" command does.
    fn copy_picture(&mut self, _width: u32, _height: u32) -> Result<()> {
        Err(BackendError::NotImplemented("pictures on the clipboard"))
    }

    /// The width and height of the picture on the clipboard, read back
    /// as a paste in this application reads it; `None` when it holds none.
    fn clipboard_picture(&mut self) -> Result<Option<(u32, u32)>> {
        Err(BackendError::NotImplemented("pictures on the clipboard"))
    }

    /// The kind (`"open file"`) and title of each dialog the system shows.
    fn system_dialogs(&mut self) -> Result<Vec<(String, String)>> {
        Err(BackendError::NotImplemented("the system's dialogs"))
    }

    /// The user answers the dialog the system shows.
    fn answer_system_dialog(&mut self, _answer: SystemDialogAnswer) -> Result<()> {
        Err(BackendError::NotImplemented("the system's dialogs"))
    }

    /// What was chosen in the answers the system was told no dialog heard.
    fn unheard_system_answers(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented("the system's dialogs"))
    }

    /// The system cannot take away a dialog it shows, from now on.
    fn system_dialogs_stay(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("the system's dialogs"))
    }

    /// One step of the system's Back, `progress` (0 to 1) being how far a
    /// swipe has come.
    fn system_back(&mut self, _step: BackSwipe, _progress: f64) -> Result<()> {
        Err(BackendError::NotImplemented("the system's Back"))
    }

    /// Whether the application took the last step of the system's Back;
    /// when it did not, Back was the system's to do.
    fn back_taken(&mut self) -> Result<bool> {
        Err(BackendError::NotImplemented("the system's Back"))
    }

    /// The system opens the application at a link: its URL scheme, or an
    /// https link it answers for.
    fn open_link(&mut self, _url: &str) -> Result<()> {
        Err(BackendError::NotImplemented("links from outside"))
    }

    /// What became of the last link the application was opened at.
    fn link_taken(&mut self) -> Result<LinkOutcome> {
        Err(BackendError::NotImplemented("links from outside"))
    }

    /// The application's own code, the code that starts it, takes the
    /// links of `scheme` from now on, before any router sees them.
    fn own_code_takes_links(&mut self, _scheme: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "links taken by the application's own code",
        ))
    }

    /// The links the application's own code took, oldest first.
    fn own_code_links(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented(
            "links taken by the application's own code",
        ))
    }

    /// A step of a drag from another application, as the window system
    /// reports it.
    fn drag_from_outside(&mut self, _step: &OutsideDrag) -> Result<()> {
        Err(BackendError::NotImplemented(
            "drags from other applications",
        ))
    }

    /// What the application answered the last step: whether a drop target
    /// under the drag takes it (after `Drop`, whether one took the drop).
    fn outside_drag_taken(&mut self) -> Result<bool> {
        Ok(self.outside_drag_action()?.is_some())
    }

    /// The action the application answered the last step with (`"copy"`,
    /// `"move"`, `"link"`); `None` when nothing takes the drag.
    fn outside_drag_action(&mut self) -> Result<Option<String>> {
        Err(BackendError::NotImplemented(
            "drags from other applications",
        ))
    }

    /// The drags other applications make from now on allow these actions
    /// and propose that one; otherwise they allow any and propose a copy.
    fn outside_drags_allow(&mut self, _allowed: &[String], _proposed: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "the actions of drags from other applications",
        ))
    }

    /// The window system carries drags out of the window to other
    /// applications.
    fn drags_out(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("drags to other applications"))
    }

    /// The last drag the window system was asked to carry out of the
    /// window.
    fn drag_out_asked(&mut self) -> Result<Option<DragOutAsked>> {
        Err(BackendError::NotImplemented("drags to other applications"))
    }

    /// Whether the application gave up a drag out of the window.
    fn drag_out_given_up(&mut self) -> Result<bool> {
        Err(BackendError::NotImplemented("drags to other applications"))
    }

    /// The drag out of the window ends: the application it was let go over
    /// took it with `action`, or turned it down (`None`).
    fn drag_out_ends(&mut self, _action: Option<&str>) -> Result<()> {
        Err(BackendError::NotImplemented("drags to other applications"))
    }

    /// The drag out of the window comes back over it at `at`, as the
    /// window system brings any drag: with what it offers and allows.
    fn drag_out_comes_back(&mut self, _at: (f64, f64)) -> Result<()> {
        Err(BackendError::NotImplemented("drags to other applications"))
    }

    /// Another application copies `text` while this one runs, and nobody
    /// tells it. Where the clipboard tells every application of a change,
    /// that is putting it on the clipboard.
    fn copy_elsewhere(&mut self, text: &str) -> Result<()> {
        self.set_clipboard(text)
    }

    /// Another application copies only a picture, `width` by `height`
    /// pixels, while this one runs: what the clipboard held is gone, text
    /// included, and nobody tells this one.
    fn copy_picture_elsewhere(&mut self, _width: u32, _height: u32) -> Result<()> {
        Err(BackendError::NotImplemented(
            "pictures copied in another application",
        ))
    }

    /// The system asks the user before it grants a permission. Said before
    /// anything is loaded.
    fn permissions_ask(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a system that asks for permissions",
        ))
    }

    /// The device has a sensor (`"accelerometer"`, as
    /// `ljos_platform::SensorKind::describe` names it). Said before
    /// anything is loaded.
    fn add_sensor(&mut self, _kind: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a sensor a scenario reads for",
        ))
    }

    /// The device's sensor measures `values`, timestamped with the
    /// scenario's clock.
    fn sensor_reads(&mut self, _kind: &str, _values: &[f64]) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a sensor a scenario reads for",
        ))
    }

    /// The system has the camera `name`, the first one its default. Said
    /// before the QML; without it there is none.
    fn add_camera(&mut self, _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a camera the system has"))
    }

    /// The camera `name` captures a picture of one colour, `width` by
    /// `height`.
    fn camera_captures(&mut self, _name: &str, _width: u32, _height: u32) -> Result<()> {
        Err(BackendError::NotImplemented("a camera the system has"))
    }

    /// The camera `name` is taken away.
    fn camera_disconnected(&mut self, _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a camera the system has"))
    }

    /// The system has the microphone `name`, the first one its default,
    /// which hears a tone of `hertz` peaking at `level`. Said before the
    /// QML; without it there is none.
    fn add_microphone(&mut self, _name: &str, _hertz: f64, _level: f32) -> Result<()> {
        Err(BackendError::NotImplemented("a microphone the system has"))
    }

    /// The microphone `name` is taken away.
    fn microphone_disconnected(&mut self, _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a microphone the system has"))
    }

    /// The system has Ljós's fake cameras and microphones, the ones
    /// `--fake-media-devices` puts in, and none other. Said before the QML.
    fn use_fake_media_devices(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("Ljós's fake media devices"))
    }

    /// The system has a speaker the scenario listens to. Said before the
    /// QML.
    fn add_speaker(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a speaker the scenario listens to",
        ))
    }

    /// Lets `ms` milliseconds pass and says what the speaker played in
    /// them: its frames a second and its first channel. What it played
    /// before is not heard.
    fn speaker_plays(&mut self, _ms: u64) -> Result<(u32, Vec<f32>)> {
        Err(BackendError::NotImplemented(
            "a speaker the scenario listens to",
        ))
    }

    /// The names of the microphones capturing now, once for each capture.
    fn microphones_capturing(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented("a microphone the system has"))
    }

    /// The program's Rust taps the `AudioInput` at `path`, keeping what
    /// it hears; a tap it had before is dropped.
    fn tap_microphone(&mut self, _path: &str) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a program's tap on a microphone",
        ))
    }

    /// The program drops its tap.
    fn stop_tapping_microphone(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a program's tap on a microphone",
        ))
    }

    /// The program's tap forgets what it heard so far.
    fn forget_heard_sound(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a program's tap on a microphone",
        ))
    }

    /// What the program's tap heard since it was made or last forgot.
    fn heard_sound(&mut self) -> Result<HeardSound> {
        Err(BackendError::NotImplemented(
            "a program's tap on a microphone",
        ))
    }

    /// The system's position service is at `latitude`, `longitude` and
    /// `altitude` (NaN when it is not known). Said before anything is
    /// loaded; without it there is no service, as on a desktop.
    fn system_position(&mut self, _latitude: f64, _longitude: f64, _altitude: f64) -> Result<()> {
        Err(BackendError::NotImplemented("a position the system is at"))
    }

    /// The system's position moves: every started position source is
    /// given the new fix.
    fn system_position_moves(
        &mut self,
        _latitude: f64,
        _longitude: f64,
        _altitude: f64,
    ) -> Result<()> {
        Err(BackendError::NotImplemented("a position the system is at"))
    }

    /// The application runs on the system Qt names `os` (`osx`,
    /// `windows`). Said before the QML.
    fn platform_os(&mut self, _os: &str) -> Result<()> {
        Err(BackendError::NotImplemented("another system"))
    }

    /// A title bar drawn over the window covers its top `height` logical
    /// pixels. Said before the QML.
    fn title_bar_over_window(&mut self, _height: f64) -> Result<()> {
        Err(BackendError::NotImplemented("a title bar over the window"))
    }

    /// The system has a menu bar of its own, as macOS has. Said before the
    /// QML.
    fn system_menu_bar(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a menu bar of the system's"))
    }

    /// The menu bar the system shows; `None` if it shows none of the
    /// application's.
    fn system_menu_bar_shown(&mut self) -> Result<Option<ljos_platform::SystemBar>> {
        Err(BackendError::NotImplemented("a menu bar of the system's"))
    }

    /// The user chooses the item at `path` (menu titles, then the item's
    /// text) in the system's menu bar.
    fn choose_in_system_menu_bar(&mut self, _path: &[String]) -> Result<()> {
        Err(BackendError::NotImplemented("a menu bar of the system's"))
    }

    /// The user chooses `text` ("Quit", "About") in the system's
    /// application menu.
    fn choose_in_application_menu(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a menu bar of the system's"))
    }

    /// The system has toolbars of its own, as macOS has. Said before the
    /// QML.
    fn system_toolbars(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a toolbar of the system's"))
    }

    /// The toolbars the system shows, one a window that has one.
    fn system_toolbars_shown(&mut self) -> Result<Vec<ljos_platform::SystemToolbar>> {
        Err(BackendError::NotImplemented("a toolbar of the system's"))
    }

    /// The user chooses the item `text` in the system's toolbar.
    fn choose_in_system_toolbar(&mut self, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a toolbar of the system's"))
    }

    /// The URLs the application asked the system to open, in order.
    fn opened_urls(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented("the system's opener of URLs"))
    }

    /// The permissions (`"camera"`) the system is asking the user for.
    fn permission_requests(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented(
            "a system that asks for permissions",
        ))
    }

    /// The user grants or denies the permission the system asks for.
    fn answer_permission(&mut self, _name: &str, _granted: bool) -> Result<()> {
        Err(BackendError::NotImplemented(
            "a system that asks for permissions",
        ))
    }

    /// The application sets its badge to `count` as it starts. Said
    /// before the QML.
    fn badge_at_start(&mut self, _count: u32) -> Result<()> {
        Err(BackendError::NotImplemented("the application's badge"))
    }

    /// The count the system shows on the application's icon; 0 when it
    /// shows none.
    fn badge_shown(&mut self) -> Result<u32> {
        Err(BackendError::NotImplemented("the application's badge"))
    }
}

/// What the application written around the QML does: windows of its
/// own, models written in Rust, files it watches, faults in native code.
pub trait Application: Backend {
    /// The application makes a root of `name` with no parent, as it
    /// makes each window it opens beside the first. `files`: what the
    /// application is made of by now, a file given since the last load
    /// among them.
    fn open_window(&mut self, _files: &[QmlFile], _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a window of its own"))
    }

    /// The application makes a root of the loaded file `name` and puts it
    /// in the window of the root `old`, which goes. The inner error is the
    /// window refusing the root, with why; the outer one is the root not
    /// made, or the step not done, which no scenario expects.
    fn put_in_window(
        &mut self,
        _name: &str,
        _old: &str,
    ) -> Result<std::result::Result<(), String>> {
        Err(BackendError::NotImplemented("another root in a window"))
    }

    /// The application, in development, watches the loaded files on disk
    /// under each of `roots` (directories named by the files' paths,
    /// earlier first) and makes its root of the first of `entries` that
    /// compiles and can be made, at the start and at every reload.
    fn watch_roots(&mut self, _roots: &[String], _entries: &[String]) -> Result<()> {
        Err(BackendError::NotImplemented("a watch over files on disk"))
    }

    /// As [`watch_roots`](Self::watch_roots), with each module of
    /// `aliases` imported from its directory (by the files' paths). A
    /// directory that does not hold its module is `Failed` with the
    /// application's refusal.
    fn watch_roots_aliased(
        &mut self,
        _roots: &[String],
        _entries: &[String],
        _aliases: &[(String, String)],
    ) -> Result<()> {
        Err(BackendError::NotImplemented("module aliases"))
    }

    /// The file `name` of the watched files is written with `text` (None:
    /// it is removed), and the application takes what the watcher brings.
    fn save_on_disk(&mut self, _name: &str, _text: Option<&str>) -> Result<()> {
        Err(BackendError::NotImplemented("a watch over files on disk"))
    }

    /// The file `name` of the user's directory of an application its
    /// users change (`user-qml`) is written with `text` (None: removed);
    /// while the application runs, it takes what the save brings.
    fn user_qml_file(&mut self, _name: &str, _text: Option<&str>) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The file `from` of the user's directory is renamed to `to` with
    /// its text as it is, and the application takes what that brings.
    fn user_qml_rename(&mut self, _from: &str, _to: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// As [`user_qml_file`](Self::user_qml_file), of a file that is no
    /// text: a picture, say.
    fn user_qml_bytes(&mut self, _name: &str, _bytes: Option<&[u8]>) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The user's file `name` is a link to a file outside the directory,
    /// in place of what it was.
    fn user_qml_link_out(&mut self, _name: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The user's directory is removed and made again at the same path,
    /// both before the application hears of either.
    fn user_qml_dir_made_again(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The user's directory is listed, as a file manager or a shell lists
    /// it: nothing in it changes. What the application's start woke it for
    /// is answered first, until it is quiet, so that a count after this
    /// starts from the read.
    fn user_qml_dir_read(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// For `wall` of real time nobody touches the application, which
    /// answers every wake as a host does: it takes what the wake brought.
    /// The wakes are counted from the last step's on; the start's were
    /// taken by [`user_qml_dir_read`](Self::user_qml_dir_read).
    fn user_qml_left_alone(&mut self, _wall: std::time::Duration) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The application keeps its user's modules in `dir`, a directory in
    /// the user's (`UserQml::modules`); set before it runs.
    fn user_qml_modules(&mut self, _dir: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The application reads its user's `theme.json` itself
    /// (`UserQml::theme(false)`); set before it runs.
    fn user_qml_own_theme(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The application keeps no watch on its user's files
    /// (`UserQml::watch(false)`): it reads them when it starts and when it
    /// asks. Set before it runs.
    fn user_qml_unwatched(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The application reads its user's files once, when it starts
    /// (`UserQml::watch(false)` and `reads_when_asked(false)`). Set before
    /// it runs.
    fn user_qml_read_once(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// The application's own code asks for its user's files to be read
    /// again (`UserSession::read_again`), and takes what that brings.
    fn user_qml_read_again(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// Runs `entry` of the given files built ahead into a pack that
    /// carries their sources (`sources`; else none), with the user's
    /// directory over them. `files`: what the application is built from,
    /// a file given since the last load among them. `built_from`: files
    /// the build compiled from other texts than the sources it carries.
    fn run_with_user_qml(
        &mut self,
        _files: &[QmlFile],
        _entry: &str,
        _built_from: &[(String, String)],
        _sources: bool,
    ) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// As [`run_with_user_qml`](Self::run_with_user_qml) with its
    /// sources, the root made with no parent and shown in a window of its
    /// own, as an application's first window is. `files`: what the
    /// application is built from, a file given since the last load among
    /// them.
    fn run_with_user_qml_in_window(&mut self, _files: &[QmlFile], _entry: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// Runs `entry` of the given files built ahead into a pack, as an
    /// application built without `user-qml` runs: no user's directory and
    /// no compiler.
    fn run_built_ahead(&mut self, _entry: &str) -> Result<()> {
        Err(BackendError::NotImplemented("an application built ahead"))
    }

    /// The file `name` of the directory the application loads its
    /// plugins from while it runs (`UserQml::loads_from`) is `text`.
    fn plugin_file(&mut self, _name: &str, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a plugin directory"))
    }

    /// The address of the file `name` of the application's plugin
    /// directory, as a script is given it.
    fn plugin_url(&mut self, _name: &str) -> Result<String> {
        Err(BackendError::NotImplemented("a plugin directory"))
    }

    /// The file `name` of the application's plugin directory is a link
    /// to the file `target` outside the application's directories.
    fn plugin_link_out(&mut self, _name: &str, _target: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a plugin directory"))
    }

    /// The file `name` in neither the user's directory nor one the
    /// application loads from is `text`.
    fn outside_file(&mut self, _name: &str, _text: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a plugin directory"))
    }

    /// The address of the file `name` outside the application's
    /// directories, as a script is given it.
    fn outside_url(&mut self, _name: &str) -> Result<String> {
        Err(BackendError::NotImplemented("a plugin directory"))
    }

    /// Each `Window` is a platform window of its own, as where the
    /// application runs on a desktop: a tree of its own wherever it is
    /// declared. Given before anything is loaded.
    fn windows_of_their_own(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented("platform windows"))
    }

    /// The `objectName` of what each of the application's platform
    /// windows shows: the roots shown in windows of their own, then each
    /// other `Window` that is shown.
    fn application_windows(&mut self) -> Result<Vec<String>> {
        Err(BackendError::NotImplemented("platform windows"))
    }

    /// What the application's user's files are doing.
    fn user_qml_seen(&mut self) -> Result<UserSeen> {
        Err(BackendError::NotImplemented("a user's directory"))
    }

    /// As [`Application::open_window`], for an application that made the
    /// window's `Fixtures` `Document` itself, titled `title`, and gives it
    /// to the window.
    fn open_window_given(&mut self, _name: &str, _title: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a window given its singleton"))
    }

    /// The title of the `Document` the application gave a window.
    fn given_title(&mut self) -> Result<String> {
        Err(BackendError::NotImplemented("a window given its singleton"))
    }

    /// The application works out a binding when it is read, as `ljos run`
    /// does, not when it is installed and after every change, as the
    /// backend does to report binding loops when Qt does. Given before
    /// anything is loaded.
    fn bindings_when_read(&mut self) -> Result<()> {
        Err(BackendError::NotImplemented(
            "bindings worked out when read",
        ))
    }

    /// The application interrupts a worker's message that runs longer
    /// than `ms` as the worker's fault. Given before anything is loaded.
    fn worker_time_limit(&mut self, _ms: u64) -> Result<()> {
        Err(BackendError::NotImplemented("a worker time limit"))
    }

    /// How many WorkerScript workers' threads run, those of earlier
    /// sources still ending among them.
    fn running_workers(&mut self) -> Result<usize> {
        Err(BackendError::NotImplemented("counting workers"))
    }

    /// The worker of the WorkerScript at `object` panics with `message`
    /// when it takes this from its inbox.
    fn panic_worker(&mut self, _object: &str, _message: &str) -> Result<()> {
        Err(BackendError::NotImplemented("a worker that panics"))
    }

    /// The application holds the script heap to `bytes`. Given before
    /// anything is loaded.
    fn script_heap_limit(&mut self, _bytes: usize) -> Result<()> {
        Err(BackendError::NotImplemented("a script heap limit"))
    }

    /// The application makes the files under the scenario's directory
    /// `dir` one plugin, its script held to `quota` bytes of the script
    /// heap, or to the default part of it. Given before anything is
    /// loaded.
    fn plugin_under(&mut self, _dir: &str, _quota: Option<usize>) -> Result<()> {
        Err(BackendError::NotImplemented("plugins held to a quota"))
    }

    /// The application gives the QML a tree model named `name` that reads
    /// a folder's rows only when a view asks for them, and has them
    /// `delay_ms` later. `rows` are (folder, name) pairs, the folder ""
    /// being the top. Given before anything is loaded.
    fn lazy_tree(&mut self, _name: &str, _delay_ms: u64, _rows: &[(String, String)]) -> Result<()> {
        Err(BackendError::NotImplemented("tree models written in Rust"))
    }

    /// The application gives the QML a list model named `name` of
    /// `total` rows ("row 0" on) that it reads `page` at a time, each page
    /// `delay_ms` after a view asks for more. None is read at the start.
    /// Given before anything is loaded.
    fn paged_model(
        &mut self,
        _name: &str,
        _total: usize,
        _page: usize,
        _delay_ms: u64,
    ) -> Result<()> {
        Err(BackendError::NotImplemented("list models written in Rust"))
    }

    /// The user opens the application again, as a click on its icon in
    /// the Dock does. Qt's QML is not told.
    fn reopen(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "opening the application again",
        })
    }

    /// The application ends, as a host ends it after `Qt.quit()`: what
    /// its windows keep of themselves is kept. The oracle is itself the
    /// application that would end, so it cannot.
    fn end(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "ending the application",
        })
    }

    /// The application is started with `arguments` after the program's
    /// own name, as `Application.arguments` gives them, before anything
    /// is loaded.
    fn started_with(&mut self, _arguments: &[String]) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "starting the application with arguments",
        })
    }

    /// Whether the application asked to end (`Qt.quit()`). The oracle is
    /// itself the application that would end, so it cannot say.
    fn quit_requested(&mut self) -> Result<bool> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "seeing a request to quit",
        })
    }

    /// Native code running for the object panics with `message`, as a
    /// bug in a type written in Rust does.
    fn panic_in(&mut self, _object: &str, _message: &str) -> Result<()> {
        Err(self.no_faults())
    }

    /// The last fault that no UI boundary took.
    fn application_fault(&mut self) -> Result<Option<ApplicationFault>> {
        Err(self.no_faults())
    }

    /// Faults and their boundaries are Ljós's own.
    fn no_faults(&self) -> BackendError {
        BackendError::Unsupported {
            backend: self.name(),
            what: "faults and UI boundaries",
        }
    }
}

/// Files changed under the running application, as a development build
/// reloads them.
pub trait Reload: Backend {
    /// The scenario changes files while the application runs: what a
    /// reload needs is noted from the first load on, as a development
    /// build notes it. Called before anything is loaded.
    fn watch_files(&mut self) {}
    /// A file of the running application is saved with new text, or
    /// removed (`None`). It is applied when the files have been quiet.
    fn change_file(&mut self, _name: &str, _source: Option<&str>) -> Result<()> {
        Err(self.no_reload())
    }

    /// The editor closed the file it saved last (`change_file`): the save
    /// is whole, and the quiet time is a short one.
    fn finish_save(&mut self, _name: &str) -> Result<()> {
        Err(self.no_reload())
    }

    /// A file that is not QML ([`Files::resource`]) is saved again
    /// while the application runs. It is shown when the files have been
    /// quiet.
    fn change_resource(&mut self, _name: &str, _bytes: &[u8]) -> Result<()> {
        Err(self.no_reload())
    }

    /// A file of the running application is emptied by a save that has
    /// not finished: its text comes with a later `change_file`.
    fn empty_file(&mut self, _name: &str) -> Result<()> {
        Err(self.no_reload())
    }

    /// The quiet time ends now: what was saved is applied. A change that
    /// cannot be applied is not an error here; `reload_error` says why.
    fn reload(&mut self) -> Result<()> {
        Err(self.no_reload())
    }

    /// The last reload that failed, until one succeeds.
    fn reload_error(&mut self) -> Result<Option<ReloadFailure>> {
        Err(self.no_reload())
    }

    /// How many reloads were applied.
    fn reload_count(&mut self) -> Result<u64> {
        Err(self.no_reload())
    }

    /// The theme file `name` says `text`, or is gone (`None`). Before
    /// anything is loaded it is what the application starts with; later
    /// it is applied when the files have been quiet.
    fn change_theme(&mut self, _name: &str, _text: Option<&str>) -> Result<()> {
        Err(self.no_reload())
    }

    /// The generation of what runs: it moves with every reload applied,
    /// one of a theme too.
    fn reload_generation(&mut self) -> Result<u64> {
        Err(self.no_reload())
    }

    /// Hot reload is a Ljós extension; the oracle has nothing like it.
    fn no_reload(&self) -> BackendError {
        BackendError::Unsupported {
            backend: self.name(),
            what: "hot reload",
        }
    }
}

/// What a picture the host asked of an item, with no script, came to.
#[derive(Debug, Clone)]
pub enum HostGrab {
    /// No frame has drawn it yet.
    Waiting,
    /// The item could not give one; why, as the runtime says it.
    Refused(String),
    /// The host was called back with no picture.
    Empty,
    /// The pixels, premultiplied, row by row.
    Picture {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

/// What the runtime can say of itself that a QML program cannot see:
/// what it has scheduled, what it keeps, how much work it does.
pub trait Probes: Backend {
    /// Whether the file `file` (`Main.qml`) as the application has it now
    /// runs code compiled ahead of time, and how many runs of such code
    /// the application has made. Only Ljós compiles QML to native code.
    fn compiled_code(&mut self, _file: &str) -> Result<(bool, u64)> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "seeing which files run compiled code",
        })
    }

    /// How many times compiled code has stopped and a script has run the
    /// expression in its place.
    fn compiled_fallbacks(&mut self) -> Result<u64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "seeing which compiled code fell back to a script",
        })
    }

    /// Starts counting the application's wakes: each time time that passes
    /// stops because a timer, a frame or an answer is due, as a host's
    /// event loop would wake. The oracle's event loop cannot be read.
    fn count_timer_wakes(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the application's wakes",
        })
    }

    /// The wakes since [`Probes::count_timer_wakes`].
    fn timer_wakes_since_counted(&mut self) -> Result<u64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the application's wakes",
        })
    }

    /// Whether the program has no JavaScript engine: built without one,
    /// it has started none.
    fn carries_no_js_engine(&mut self) -> Result<bool> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "building a program without the JavaScript engine",
        })
    }

    /// What the application would wake for if no one touched it: the
    /// next timer, the next frame of something moving, an answer it waits
    /// for. Empty when it is idle. The oracle's event loop cannot be read.
    fn scheduled(&mut self) -> Result<Vec<String>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "seeing what the application has scheduled",
        })
    }

    /// Shows the first frame as a desktop window does, which waits a short
    /// while for the large pictures it started to decode. The oracle
    /// decodes them on the spot and has no such frame.
    fn first_frame(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "showing a first frame that waits for its pictures",
        })
    }

    /// Asks for a picture of `object` for the host, as a program's own
    /// Rust asks with no script: [`Probes::host_grabbed`] says what came
    /// of it. Qt's C++ grab is not the oracle's to give a scenario.
    fn host_grab(&mut self, _object: &str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "a picture of an item taken for the host",
        })
    }

    /// What the last [`Probes::host_grab`] came to.
    fn host_grabbed(&mut self) -> Result<HostGrab> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "a picture of an item taken for the host",
        })
    }

    /// The size in pixels of the picture kept for the image `object`, None
    /// while none is. The oracle does not say what it keeps.
    fn kept_picture(&mut self, _object: &str) -> Result<Option<(u32, u32)>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "seeing the size a picture is kept at",
        })
    }

    /// Starts counting the passes the window runs (a run of its scene and
    /// a paint), less those the counting itself causes. Only a shell runs
    /// passes; the oracle's event loop cannot be read.
    fn count_passes(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the passes a window runs",
        })
    }

    /// The passes run since [`Probes::count_passes`].
    fn passes_counted(&mut self) -> Result<u64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the passes a window runs",
        })
    }

    /// Starts counting what the window's glass (each `BackdropEffect`)
    /// costs: how often its picture of what lies beneath is taken and
    /// blurred again, and the blur passes that takes. Qt has no such item.
    fn count_backdrops(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting what the window's glass costs",
        })
    }

    /// The glass's pictures taken again, and the blur passes run, since
    /// [`Probes::count_backdrops`].
    fn backdrops_counted(&mut self) -> Result<ljos_render::BackdropFrame> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting what the window's glass costs",
        })
    }

    /// Starts counting how many times Text items are laid out to say what
    /// they measure. The oracle does not say when it lays text out.
    fn count_text_measures(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the times text is measured",
        })
    }

    /// Runs the design audit (`ljos_audit`) on what the application shows
    /// at the points of `matrix` (`current`, `full` or points such as
    /// `font-scale=2 size=640x480`) and keeps its report, which it gives
    /// as `app_audit` gives it. With no matrix, the kept report, or an
    /// audit of the scene as it is when none ran. Qt has no such audit.
    fn design_audit(&mut self, _matrix: Option<&str>) -> Result<Value> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "auditing the design",
        })
    }

    /// The times text was measured since [`Probes::count_text_measures`].
    fn text_measures_counted(&mut self) -> Result<u64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the times text is measured",
        })
    }

    /// Starts counting how often each of the application's threads is
    /// woken. Only a shell's process can be read: the oracle's threads
    /// are its own.
    fn count_wakes(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the wakes of the application's threads",
        })
    }

    /// Each thread but the window's own that woke since
    /// [`Probes::count_wakes`], by name, with how many times it did.
    fn wakes_counted(&mut self) -> Result<Vec<(String, u64)>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the wakes of the application's threads",
        })
    }

    /// Each call the application made on the session bus since it
    /// started, and when it was answered. Only a bus the scenario watches
    /// can say.
    fn bus_asked(&mut self) -> Result<Vec<crate::wake_cause::Asked>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "watching the session bus",
        })
    }

    /// What the accessibility bus (AT-SPI) sent the application since
    /// [`Probes::count_wakes`]. Only a bus the scenario watches can say.
    fn a11y_bus_sent(&mut self) -> Result<Vec<crate::wake_cause::Sent>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "watching the accessibility bus",
        })
    }

    /// Waits until the application has a connection on the accessibility
    /// bus, up to a bound.
    fn join_a11y_bus(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "joining the accessibility bus",
        })
    }

    /// Pings the application on the accessibility bus as an assistive
    /// technology's registry does (`org.freedesktop.DBus.Peer.Ping`), and
    /// waits for its answer.
    fn ping_on_a11y_bus(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "pinging the application on the accessibility bus",
        })
    }

    /// Why the threads that [`Probes::wakes_counted`] names woke, other
    /// than those `skip` names, as far as can be told from outside the
    /// application. Asked only when a check failed.
    fn wakes_explained(&mut self, skip: &dyn Fn(&str) -> bool) -> Result<String> {
        let _ = skip;
        Ok(String::new())
    }

    /// The compositor puts the application's window where nobody can see
    /// it (`away`), or back where it was seen. Only a compositor the
    /// scenario runs can be told so.
    fn window_out_of_sight(&mut self, away: bool) -> Result<()> {
        let _ = away;
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "moving the window out of sight",
        })
    }

    /// The window is given that size in logical pixels, as a window
    /// manager would, for an application laid out for a larger window
    /// than the scenario's own.
    fn window_size(&mut self, width: f64, height: f64) -> Result<()> {
        let _ = (width, height);
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "resizing the window",
        })
    }

    /// How many times the window's own thread, the UI thread, woke since
    /// [`Probes::count_wakes`].
    fn window_wakes_counted(&mut self) -> Result<u64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the wakes of the application's threads",
        })
    }

    /// Starts `ljos observe` on the running application. Only a shell is
    /// observed: the observer is a window of its own.
    fn observe(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "an observer window",
        })
    }

    /// Starts `ljos observe` on a program the scenario started itself,
    /// through the inspector token it wrote (`token`): a set's program
    /// (features/tooling/observe-modules.feature), which loads its modules
    /// as one ships and is no application of the backend's.
    fn observe_program(&mut self, _token: &std::path::Path) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "an observer window",
        })
    }

    /// Calls a tool of the observer's own inspector (`ljos observe
    /// --mcp=inspect,input`), to see what its window shows and to press
    /// what is on it, as an agent would.
    fn observer_call(
        &mut self,
        _tool: &str,
        _arguments: serde_json::Value,
    ) -> Result<serde_json::Value> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "driving an observer window",
        })
    }

    /// Gives the observer's window the keyboard as a person does, by
    /// bringing it to the front, and waits until its window says it has
    /// it: keys given to a window in the background reach nothing.
    fn give_observer_keyboard(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "driving an observer window",
        })
    }

    /// Turns the application's calls away until
    /// [`Probes::late_call_turned_away`], and keeps the first of `late`
    /// when it is made again (ARCHITECTURE.md §19.7).
    fn turn_calls_away(&mut self, _late: &'static str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "turning the application's calls away",
        })
    }

    /// Waits until that call was turned away, and has the application
    /// answer what is asked from then on.
    fn late_call_turned_away(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "turning the application's calls away",
        })
    }

    /// Waits until that call was made again and has the application
    /// answer it, which it doesn't before this.
    fn late_call_passed_on(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "answering a call late",
        })
    }

    /// Has the application's inspector answer every call of `tool` from
    /// now on without its `field`, as an older inspector's answer, or
    /// another make's, may come: what reads it is to take the answer for
    /// what it says. Every other call is answered as the application
    /// answers it.
    fn leave_out(&mut self, _tool: &str, _field: &str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "answering in the application's place",
        })
    }

    /// Turns away every call made of the application's inspector from
    /// now until [`Probes::calls_answered_again`], as the inspector does
    /// when its second is full. The application is not to be asked
    /// meanwhile: that call is turned away as well.
    fn turn_every_call_away(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "turning every call to the application away",
        })
    }

    /// [`Probes::observer_call`] without waiting for what it woke to be
    /// done: the next call follows while the application is still asked.
    fn observer_call_now(
        &mut self,
        _tool: &str,
        _arguments: serde_json::Value,
    ) -> Result<serde_json::Value> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "driving an observer window",
        })
    }

    /// Lets go of what [`Probes::turn_every_call_away`] holds, and waits
    /// for the windows to settle. It does not wait for a reply still owed:
    /// an observer waiting on an inspection may have nothing left to draw
    /// until it comes, so this can return first. A step that needs the
    /// answer waits for it itself, as the late answer's does.
    fn calls_answered_again(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "turning the application's calls away",
        })
    }

    /// Starts counting the work the application and its observer do
    /// (passes, frames, jobs, messages), less what the counting causes.
    fn count_work(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the work an observed application does",
        })
    }

    /// The work done since [`Probes::count_work`], one line for each
    /// kind that was; empty when there was none.
    fn work_counted(&mut self) -> Result<Vec<String>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "counting the work an observed application does",
        })
    }

    /// Draws the windows the application opens from now on on the
    /// processor, into memory shared with the window system, rather than
    /// through a graphics driver. Only a desktop shell has more than one
    /// way to draw; the oracle's is its own.
    fn draw_on_processor(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "drawing the window on the processor",
        })
    }

    /// Draws the windows the application opens from now on with wgpu
    /// (egui-wgpu's painter), as `LJOS_PAINTER=wgpu` asks: the painter
    /// macOS, iOS and Windows use. Only a desktop shell has more than one
    /// way to draw.
    fn draw_with_wgpu(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "drawing the window with wgpu",
        })
    }

    /// Waits for the application's process to end by itself; says so if
    /// it is still there after `within`.
    fn application_ended(&mut self, within: std::time::Duration) -> Result<()> {
        let _ = within;
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "watching the application's process end",
        })
    }

    /// Runs the application as a client of an X server: there a window's
    /// pictures are not kept while it is unmapped, and the server says
    /// when it has to be drawn again.
    fn be_x11_client(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "running as a client of an X server",
        })
    }

    /// Has the X server's compositing manager announce KDE's blur, as KDE's
    /// does while its blur effect is on, or stop announcing it.
    fn announce_kde_blur(&mut self, on: bool) -> Result<()> {
        let _ = on;
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "an X server's compositing manager",
        })
    }

    /// Lets the shell choose what draws the windows the application opens
    /// from now on, as it does for a user who did not choose: the
    /// processor where a graphics driver would draw in software too.
    fn let_shell_choose_painter(&mut self) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "the shell's own choice of what draws the window",
        })
    }

    /// The window as the reference renderer (R) draws the scene it shows
    /// now, as a PNG the size of [`Backend::grab`]'s. Only a window drawn
    /// some other way has a second picture to compare.
    fn reference_picture(&mut self) -> Result<Vec<u8>> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "the reference renderer's picture of the window",
        })
    }

    /// The keyboard modifiers the application sees as held, as the bits of
    /// `Qt.KeyboardModifier`. Qt gives QML no application-wide value, so
    /// the oracle has none to read.
    fn keyboard_modifiers(&mut self) -> Result<i64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "the keyboard modifiers the application sees",
        })
    }

    /// The `Qt.CursorShape` the pointer shows. The oracle runs off-screen,
    /// where there is no pointer to show one.
    fn pointer_cursor(&mut self) -> Result<i64> {
        Err(BackendError::Unsupported {
            backend: self.name(),
            what: "seeing the pointer's cursor",
        })
    }
}

/// Ljós's tools: the QML test runner, the inspector and the `top` overlay.
pub trait Tooling: Backend {
    /// Runs the staged `tst_*.qml` files with this backend's test runner
    /// and gives what it printed. Nothing is loaded for this: the runner
    /// is a program of its own.
    fn run_tests(
        &mut self,
        _files: &[QmlFile],
        _run: &testrun::TestRun,
    ) -> Result<testrun::TestReport> {
        Err(BackendError::NotImplemented("running QML tests"))
    }

    /// An agent's inspector is asked something (ARCHITECTURE.md §19.4).
    fn inspector(&mut self, _ask: &inspector::Ask) -> Result<()> {
        Err(self.no_inspector())
    }

    /// What the agent has been offered and was last answered.
    fn inspector_seen(&mut self) -> Result<inspector::Seen> {
        Err(self.no_inspector())
    }

    /// The `top` overlay is shown or hidden (ARCHITECTURE.md §19.10).
    fn top(&mut self, _shown: bool) -> Result<()> {
        Err(self.no_top())
    }

    /// The overlay as it stands.
    fn top_seen(&mut self) -> Result<top::TopSeen> {
        Err(self.no_top())
    }

    /// The overlay is Ljós's own tooling; the oracle has none.
    fn no_top(&self) -> BackendError {
        BackendError::Unsupported {
            backend: self.name(),
            what: "the top overlay",
        }
    }

    /// The inspector is Ljós's own tooling; the oracle has none.
    fn no_inspector(&self) -> BackendError {
        BackendError::Unsupported {
            backend: self.name(),
            what: "the inspector",
        }
    }
}

/// Which backends run a scenario (`LJOS_BDD_BACKEND=qt|ljos|both`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendMode {
    Qt,
    Ljos,
    Both,
}

impl BackendMode {
    /// Default is `ljos`: the ledger is about Ljós, Qt is the oracle.
    #[must_use]
    pub fn from_env() -> Self {
        std::env::var("LJOS_BDD_BACKEND").map_or(Self::Ljos, |v| {
            Self::parse(&v)
                .unwrap_or_else(|| panic!("LJOS_BDD_BACKEND must be qt, ljos or both (got {v:?})"))
        })
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "qt" => Some(Self::Qt),
            "ljos" | "" => Some(Self::Ljos),
            "both" => Some(Self::Both),
            _ => None,
        }
    }

    /// Backends for a scenario. Only `@qt-parity` scenarios reach Qt; a
    /// `@desktop` one runs Ljós on the desktop sandbox instead of headless,
    /// and an `@android` one on the phone.
    #[must_use]
    pub fn backends_for(self, qt_parity: bool, surface: Surface) -> Vec<Box<dyn Backend>> {
        let mut out: Vec<Box<dyn Backend>> = Vec::new();
        if surface == Surface::Phone {
            if matches!(self, Self::Ljos | Self::Both) {
                out.push(Box::new(android::AndroidBackend::new()));
            }
            return out;
        }
        if surface == Surface::Desktop {
            // Off Linux the runner has left these scenarios out already.
            #[cfg(target_os = "linux")]
            if matches!(self, Self::Ljos | Self::Both) {
                out.push(Box::new(desktop::DesktopBackend::new()));
            }
            return out;
        }
        if matches!(self, Self::Qt | Self::Both) && qt_parity {
            out.push(Box::new(qt::QtBackend::new()));
        }
        if matches!(self, Self::Ljos | Self::Both) {
            out.push(Box::new(ljos::LjosBackend::new()));
        }
        out
    }
}

/// Gives a program the runner starts a home of its own under `dir`: what
/// it saves (Settings, LocalStorage) stays with the scenario and never
/// reaches the developer's directories, and a relative XDG variable falls
/// back inside it. The user's fonts and their configuration come along,
/// so text measures as it does outside. Ljós is told the real home, which
/// it then refuses to write in.
pub(crate) fn own_home(
    command: &mut std::process::Command,
    dir: &std::path::Path,
) -> std::io::Result<()> {
    use std::path::PathBuf;
    let real = std::env::var_os("HOME").map(PathBuf::from);
    let user = |key: &str, fallback: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| real.as_ref().map(|h| h.join(fallback)))
    };
    let home = dir.join("home");
    let (config, data) = (home.join(".config"), home.join(".local/share"));
    for d in [
        &config,
        &data,
        &home.join(".local/state"),
        &home.join(".cache"),
    ] {
        std::fs::create_dir_all(d)?;
    }
    for (from, to) in [
        (
            user("XDG_CONFIG_HOME", ".config"),
            config.join("fontconfig"),
        ),
        (user("XDG_DATA_HOME", ".local/share"), data.join("fonts")),
    ] {
        let Some(from) = from.map(|f| f.join(to.file_name().unwrap_or_default())) else {
            continue;
        };
        #[cfg(unix)]
        if from.is_dir() && !to.exists() {
            std::os::unix::fs::symlink(&from, &to)?;
        }
        // Where there are no symbolic links the sandbox goes without them.
        #[cfg(not(unix))]
        let _ = (from, &to);
    }
    command
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_DATA_HOME", &data)
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CACHE_HOME", home.join(".cache"));
    if let Some(real) = real {
        command.env(ljos_platform::GUARD_HOME_VAR, real);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_parsing() {
        assert_eq!(BackendMode::parse("QT"), Some(BackendMode::Qt));
        assert_eq!(BackendMode::parse("both"), Some(BackendMode::Both));
        assert_eq!(BackendMode::parse("nope"), None);
    }

    #[test]
    fn only_parity_scenarios_reach_qt() {
        let names = |m: BackendMode, p| -> Vec<&'static str> {
            m.backends_for(p, Surface::Headless)
                .iter()
                .map(|b| b.name())
                .collect()
        };
        assert_eq!(names(BackendMode::Both, true), ["qt", "ljos"]);
        assert_eq!(names(BackendMode::Both, false), ["ljos"]);
        assert!(names(BackendMode::Qt, false).is_empty());
    }

    #[test]
    fn a11y_find_is_depth_first() {
        let tree = A11yNode {
            role: "window".into(),
            children: vec![A11yNode {
                role: "button".into(),
                name: "Save".into(),
                ..A11yNode::default()
            }],
            ..A11yNode::default()
        };
        assert!(tree.find("button", "Save").is_some());
        assert!(tree.focus().is_none());
        assert!(tree.find("button", "Open").is_none());
        assert_eq!(tree.parent_of("button", "Save").unwrap().role, "window");
        assert!(tree.parent_of("window", "").is_none());
    }
}
