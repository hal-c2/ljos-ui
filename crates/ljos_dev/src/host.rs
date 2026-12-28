//! The application's side of a reload: applying a patch between two
//! frames, with what only a host knows (which root is shown, where the
//! keyboard focus is), and the session that ties an engine to a watcher.

use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use ljos_compiler::{Alias, AliasError, Aliases, CompileFault, ReloadSession};
use ljos_engine::{
    ComponentSource, Engine, MapSource, ObjectId, ReloadError, ReloadFault, ReloadOutcome, Value,
};
use ljos_front::{AnyOracle, QtTypeOracle};
use ljos_ir::{CompiledFile, ReloadOp, ReloadPatch};
use ljos_quick::focus::{FocusReason, active_focus_item, force_active_focus};
use ljos_runtime::{Clock, CoalesceKey, DrainBudget, UiInbox, WakeHook};

use ljos_design::theme::Theme;

use crate::{
    reloader::{Reloader, ThemeChange},
    text::ProjectTexts,
    watch::{DevMsg, WatchError, Watcher, lock},
};

// In the runtime: a program that loads its compiler late made its first
// objects with them (docs/research/15-runtime-modules.md, step D4).
pub use ljos_quick::reload_state::{STATE_PROPERTIES, prepare};

/// A compiler's fault as the engine holds the last reload error.
#[must_use]
pub fn fault_of(fault: &CompileFault) -> ReloadFault {
    ReloadFault {
        file: fault.file.clone(),
        line: fault.line,
        column: fault.column,
        message: fault.message.clone(),
    }
}

/// What a theme file is called where it is in the project: its path from
/// the first of `roots`, or as given when it is outside them.
#[must_use]
pub fn theme_name(roots: &[PathBuf], path: &Path) -> String {
    roots
        .first()
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// The theme file at `path` as the application starts: what it says
/// (None when there is none), and what becomes of it.
pub fn read_theme(name: &str, path: &Path) -> (Option<String>, ThemeChange) {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let read = parse_theme(name, &text);
            (Some(text), read)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (None, Ok(None)),
        Err(e) => (
            None,
            Err(vec![CompileFault {
                file: name.to_owned(),
                line: 0,
                column: 0,
                message: format!("cannot be read: {e}"),
            }]),
        ),
    }
}

/// [`ljos_design::theme::parse`], its errors as a build's.
pub fn parse_theme(name: &str, text: &str) -> ThemeChange {
    ljos_design::theme::parse(name, text)
        .map(Some)
        .map_err(|errors| errors.into_iter().map(theme_fault).collect())
}

fn theme_fault(e: ljos_design::theme::ThemeError) -> CompileFault {
    CompileFault {
        file: e.file,
        line: e.line,
        column: e.column,
        message: e.message,
    }
}

/// Puts `theme` on the roles of `Ljos.Design` in place of the one before
/// (None: the module's own), and moves the engine to `generation`: a
/// reload that makes nothing again, so what the user did is kept.
///
/// # Errors
/// The theme was refused (its colours fail the contrast check); the one
/// before stays, and the generation with it.
pub fn set_theme(
    engine: &Engine,
    theme: Option<&Theme>,
    generation: u64,
) -> Result<(), Vec<CompileFault>> {
    ljos_design_qml::theme::apply(engine, theme)
        .map_err(|errors| errors.into_iter().map(theme_fault).collect::<Vec<_>>())?;
    engine
        .advance_reload(engine.reload_generation(), generation)
        .map_err(|e| {
            vec![CompileFault {
                file: theme.map(|t| t.file.clone()).unwrap_or_default(),
                line: 0,
                column: 0,
                message: e.to_string(),
            }]
        })
}

/// The files the application runs as the engine takes them, with why
/// each file that did not compile is missing. `base` is the URL of the
/// project's directory, for what a file names beside itself (a picture).
#[must_use]
pub fn component_source(session: &ReloadSession, base: Option<&str>) -> MapSource {
    let mut source = match base {
        Some(base) => MapSource::new().with_base_url(base),
        None => MapSource::new(),
    };
    for (key, file) in session.live() {
        source.insert(key.clone(), file.clone());
    }
    for (key, faults) in session.failures() {
        if let Some(first) = faults.first() {
            source.insert_failure_as(key, session.dialect(key), first.reason());
        }
    }
    source
}

/// The files of a session that started from what its entry reaches
/// ([`Reloader::open_reaching`]): what it compiled, and a file the program
/// makes an object of only when it runs (a `Loader`'s or
/// `Qt.createComponent`'s URL) read and compiled when the engine asks.
/// That file is the session's from then on, so a save of it reloads. The
/// engine waits while the watcher builds.
struct DevSource {
    urls: MapSource,
    /// With more than one root, each with its `file://` URL: a file's
    /// URL is beside it, in whichever root has it.
    roots: Vec<(PathBuf, String)>,
    /// The key prefix of each directory outside the roots an alias may
    /// name, with its `file://` URL: a file's URL is beside it there too.
    mounts: Vec<(String, String)>,
    reloader: Arc<Mutex<Reloader>>,
    /// The keys the engine loaded and whose warnings are not yet told:
    /// the next pump tells them. No frame is asked for, as the objects
    /// made of a file loaded in a frame ask for the next one.
    loaded: Arc<Mutex<Vec<String>>>,
}

impl DevSource {
    /// The file name of `rest`, the part of the key `key` below a root or
    /// a mount, with the file's own extension (docs/DIALECT.md §4.23).
    fn file_of(&self, key: &str, rest: &str) -> String {
        lock(&self.reloader).session().dialect(key).file_name(rest)
    }
}

impl ComponentSource for DevSource {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        let file = lock(&self.reloader).provide(key)?.ok()?;
        lock(&self.loaded).push(key.to_owned());
        Some(file)
    }

    fn failure(&self, key: &str) -> Option<String> {
        lock(&self.reloader).provide(key)?.err()
    }

    fn url(&self, key: &str) -> String {
        let mounted = self.mounts.iter().find_map(|(prefix, base)| {
            let rest = key.strip_prefix(prefix.as_str())?.strip_prefix('/')?;
            Some(format!("{base}/{}", self.file_of(key, rest)))
        });
        if let Some(url) = mounted {
            return url;
        }
        // One root has nothing to choose between, so asks no file.
        if self.roots.len() > 1 {
            let name = self.file_of(key, key);
            if let Some((_, base)) = self
                .roots
                .iter()
                .find(|(root, _)| root.join(&name).exists())
            {
                return format!("{base}/{name}");
            }
        }
        let dialect = lock(&self.reloader).session().dialect(key);
        self.urls.url_of(key, dialect)
    }

    fn key(&self, url: &str) -> String {
        let mounted = self.mounts.iter().find_map(|(prefix, base)| {
            let rest = url.strip_prefix(base.as_str())?.strip_prefix('/')?;
            Some(format!("{prefix}/{}", ljos_ir::files::stem(rest)))
        });
        if let Some(key) = mounted {
            return key;
        }
        let below = self.roots.iter().find_map(|(_, base)| {
            url.strip_prefix(base.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
        });
        match below {
            Some(rest) if self.roots.len() > 1 => ljos_ir::files::stem(rest).to_owned(),
            _ => self.urls.key(url),
        }
    }

    /// A project run from its directory may reach beside it, as `qml` lets it.
    fn refuse_step_up(&self, _base: &str, _rel: &str) -> Option<String> {
        None
    }
}

/// The component a file the reloader names is, when it is a component
/// file, `.qml` or `.ljos`.
fn key_of(file: &str) -> Option<&str> {
    ljos_ir::files::split(file).map(|(key, _)| key)
}

/// The URL of the directory `dir`, escaped as every file URL the engine
/// makes is: a `#`, `?` or `%` in a directory's name is part of it.
/// `path` with `.` and `..` taken out by its words alone.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn base_url(dir: &Path) -> String {
    ljos_engine::file_url(dir)
}

/// Applies `patch` to `roots` as [`Engine::reload`] does, and puts the
/// keyboard focus back where it was: on the object that went on for the
/// one that had it. `window` is the root item of the window the roots are
/// shown in (the root itself when it fills the window).
///
/// The focus stays where the new files put it when the patch changes a
/// `focus` declaration: what was edited wins over what was carried.
pub fn apply(
    engine: &Engine,
    patch: &ReloadPatch,
    roots: &[ObjectId],
    window: Option<ObjectId>,
    swap: &mut dyn FnMut(&Engine, ObjectId, ObjectId),
) -> Result<ReloadOutcome, ReloadError> {
    let focus = window.and_then(|w| active_focus_item(engine, w));
    let focus_edited = patch
        .ops
        .iter()
        .any(|op| matches!(op, ReloadOp::PropertyChanged { property, .. } if property == "focus"));
    let done = engine.reload(patch, roots, swap)?;
    if !focus_edited
        && let Some(old) = focus
        && let Some(new) = engine.reload_counterpart(old)
    {
        force_active_focus(engine, new, FocusReason::Other);
    }
    Ok(done)
}

/// What a reload needs of the application's window: the runtime's, so
/// that a host linked without the compiler shows a reload the compiler
/// it loaded later applies.
pub use ljos_engine::ReloadHost as Host;

/// One reload that was applied.
#[derive(Debug, Clone, PartialEq)]
pub struct ReloadStats {
    pub generation: u64,
    /// Reading and compiling, on the watcher's thread.
    pub build: Duration,
    /// Applying the patch, on the application's thread.
    pub apply: Duration,
    pub kept: usize,
    pub fresh: usize,
    pub remounted: usize,
    pub warnings: Vec<CompileFault>,
    /// When the first file event of the saves it applied came.
    pub saved: Instant,
    /// From that event to the start of the build.
    pub quiet: Duration,
    /// From the end of the build to the start of the apply: the message
    /// waiting for the application's thread.
    pub waited: Duration,
    /// From that event to the end of the first frame that shows the
    /// result: filled in by a host that paints, once it has.
    pub shown: Option<Duration>,
}

/// What [`DevSession::pump`] did, for a host that tells the developer.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Reloaded(ReloadStats),
    /// The application goes on as it was. `more` errors came with this
    /// one.
    Failed {
        fault: ReloadFault,
        more: usize,
    },
    /// The theme file was read again and the roles set again, at this
    /// generation, in this long. Nothing was made again.
    Theme {
        generation: u64,
        apply: Duration,
    },
    /// The files are what runs again; the error is gone.
    Cleared,
    /// The files were read again, as asked, and are as they were: what
    /// runs is kept.
    Unchanged,
    /// Pictures were saved, and this many images show them again.
    Pictures {
        shown: usize,
    },
    /// Data files were saved, and this many objects read them again.
    DataFiles {
        readers: usize,
    },
    /// What the files the program just loaded warn of, told once as each
    /// is loaded (at the start, or when a `Loader` first reaches one), as
    /// Qt tells a file's warnings when it loads it. A reload tells only
    /// the ones that are new since.
    Warnings(Vec<CompileFault>),
}

#[derive(Debug, thiserror::Error)]
pub enum DevError {
    #[error("{} is not a `.qml` or `.ljos` file", .0.display())]
    NotQml(PathBuf),
    #[error(transparent)]
    Read(#[from] ljos_compiler::Error),
    #[error(transparent)]
    Watch(#[from] WatchError),
    #[error("{} is not a directory that can be read", .0.display())]
    NotDir(PathBuf),
    #[error("no entry to make")]
    NoEntry,
}

/// Whether the files the application runs have a key, as a reload finds
/// them before it is answered.
struct Runs(Rc<dyn Fn(&str) -> bool>);

/// Gives the reloader new aliases, or says why it did not take them.
struct SetAliases(Box<dyn Fn(Aliases) -> Result<(), AliasError>>);

impl std::fmt::Debug for SetAliases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetAliases")
    }
}

impl std::fmt::Debug for Runs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Runs")
    }
}

/// The warnings the session's files have now, for the keys given.
type WarningsFn = dyn Fn(&[String]) -> Vec<CompileFault>;

struct WarningsOf(Rc<WarningsFn>);

impl std::fmt::Debug for WarningsOf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WarningsOf")
    }
}

/// Why the session's file of a key does not compile; empty when it does.
type FailuresFn = dyn Fn(&str) -> Vec<CompileFault>;

struct FailuresOf(Rc<FailuresFn>);

impl std::fmt::Debug for FailuresOf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FailuresOf")
    }
}

/// The watcher never has more than one message out, and the watcher's
/// state messages replace each other.
const INBOX: usize = 5;
const DEV_KEY: CoalesceKey = CoalesceKey(0x006c_6a6f_7364_6576);
/// The answer to a flush is not news of the files: it does not replace it.
const IDLE_KEY: CoalesceKey = CoalesceKey(0x006c_6a6f_7364_6577);
/// Saved pictures are not news of the files either. The paths wait in
/// [`DevSession::pictures`]; the message only says that some do.
const PICTURES_KEY: CoalesceKey = CoalesceKey(0x006c_6a6f_7364_6578);
/// A theme is news of another file than the QML: a build of the QML saved
/// with it must not replace it.
const THEME_KEY: CoalesceKey = CoalesceKey(0x006c_6a6f_7364_6579);
/// Data files saved: added to what waits, like pictures.
const DATA_KEY: CoalesceKey = CoalesceKey(0x006c_6a6f_7364_657a);
/// Each has every file left out, so the last says it all.
const LEFT_OUT_KEY: CoalesceKey = CoalesceKey(0x006c_6a6f_7364_657b);

/// How a watched project is read ([`DevSession::open_configured`]).
#[derive(Debug, Clone, Default)]
pub struct DevOptions {
    /// Modules imported from a directory of the caller's choosing, as
    /// [`DevSession::open_aliased`] says.
    pub aliases: Aliases,
    /// The theme file the roles of `Ljos.Design` are set from; None: the
    /// [`THEME_FILE`] nearest the entry, in its directory or one above it
    /// up to the project's. The file is watched with the project: an edit
    /// sets the roles again ([`Report::Theme`]), and one that cannot be
    /// read keeps the theme before. A theme that is refused at the start
    /// leaves the module's own roles, and [`Engine::last_reload_error`]
    /// says why.
    pub theme: Option<PathBuf>,
    /// Files in Qt's QML are lowered to Ljós's API before they compile, at
    /// the start and at every save (`ljos run --compat lower`).
    pub lower: bool,
}

/// An application under the watcher: its files compiled, its root made,
/// and every save applied as it comes.
///
/// The host calls [`pump`](Self::pump) at the start of a frame. Nothing
/// else runs for it: the watcher's thread sleeps until a file changes and
/// then wakes the host through the hook given to [`open`](Self::open).
#[derive(Debug)]
pub struct DevSession {
    watcher: Watcher,
    inbox: UiInbox<DevMsg>,
    /// The keys the root may be made of, the one wanted most first.
    entries: Vec<String>,
    /// The one of `entries` the root is made of.
    entry: String,
    runs: Runs,
    failures_of: FailuresOf,
    warnings_of: WarningsOf,
    /// The generation the application runs, as it applied it.
    running: Rc<Cell<u64>>,
    /// The compiler's warnings on the files loaded, as they run now.
    warnings: Vec<CompileFault>,
    /// They changed since [`take_warnings`](Self::take_warnings).
    warnings_changed: bool,
    /// The keys the engine loaded since the last pump.
    loaded: Arc<Mutex<Vec<String>>>,
    /// What the root is given when this session makes it.
    properties: Vec<(String, Value)>,
    root: Option<ObjectId>,
    /// A frame has to pass before the last reload counts as settled.
    settling: bool,
    more_errors: usize,
    reloads: u64,
    /// The warnings told, by file and message: a later
    /// reload tells only the ones that are new, so a save to one file does
    /// not repeat what another's were. Not by line, which an edit above
    /// moves.
    told: HashMap<(String, String), usize>,
    /// The files another is read in the place of, as the watcher last said.
    left_out: Vec<CompileFault>,
    /// The watcher answered a [`reload_now`](Self::reload_now).
    flushed: bool,
    /// What `Qt.createQmlObject` compiles against.
    texts: Rc<ProjectTexts>,
    /// The modules imported from a directory of their own.
    aliases: Aliases,
    /// Gives the reloader new aliases: the reloader's type is not the
    /// session's.
    set_aliases: SetAliases,
    /// What a relative directory of an alias is from: the first root.
    project: PathBuf,
    /// The roots and the directories outside them the session started
    /// with, links followed: where an alias may point.
    places: Vec<PathBuf>,
    /// Pictures saved and not yet shown again. A message that one waits
    /// may replace another in the inbox; the paths must not.
    pictures: Arc<Mutex<Vec<PathBuf>>>,
    /// The data files saved, while the message that says so waits.
    data_files: Arc<Mutex<Vec<PathBuf>>>,
    /// Why the theme file was refused, while it is: it stands until the
    /// theme is read again, whatever the QML does.
    theme_fault: Option<ReloadFault>,
}

impl DevSession {
    /// Compiles the directory of `main` (a path to the entry file, such
    /// as `ui/Main.qml`), makes the root in `engine` and starts watching.
    /// `wake` asks the host for a frame; it is called from the watcher's
    /// thread.
    ///
    /// A file that does not compile is not an error here, as it is not
    /// for a program that never makes an object of it. When the entry
    /// cannot be made there is no [`root`](Self::root) yet,
    /// [`Engine::last_reload_error`] says why, and the first save that
    /// compiles makes it.
    pub fn open(engine: &Engine, main: &Path, wake: WakeHook) -> Result<Self, DevError> {
        Self::open_in(engine, main, None, wake)
    }

    /// As [`open`](Self::open), over the project in `project` when the
    /// entry is below it rather than in it (`App/Main.qml` beside the
    /// modules it imports); None: the entry's directory.
    pub fn open_in(
        engine: &Engine,
        main: &Path,
        project: Option<&Path>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        Self::open_with(engine, main, project, Vec::new(), QtTypeOracle, wake)
    }

    /// As [`open_in`](Self::open_in), the root given `properties` as it is
    /// made (a `required property` the program sets), and the files
    /// compiled against `oracle`: Qt's types, and the ones the program
    /// registers on `engine`. A reload makes the root again with the same
    /// properties.
    pub fn open_with(
        engine: &Engine,
        main: &Path,
        project: Option<&Path>,
        properties: Vec<(String, Value)>,
        oracle: impl Into<AnyOracle>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        Self::open_aliased(
            engine,
            main,
            project,
            properties,
            Aliases::new(),
            oracle,
            wake,
        )
    }

    /// As [`open_with`](Self::open_with), with each module of `aliases`
    /// imported from its directory (`ljos run --alias`). A directory
    /// outside the project is watched as the project is, and is one
    /// [`set_alias`](Self::set_alias) may name again later.
    pub fn open_aliased(
        engine: &Engine,
        main: &Path,
        project: Option<&Path>,
        properties: Vec<(String, Value)>,
        aliases: Aliases,
        oracle: impl Into<AnyOracle>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        let options = DevOptions {
            aliases,
            ..DevOptions::default()
        };
        Self::open_configured(engine, main, project, properties, options, oracle, wake)
    }

    /// As [`open_with`](Self::open_with), the project read as `options`
    /// say.
    pub fn open_configured(
        engine: &Engine,
        main: &Path,
        project: Option<&Path>,
        properties: Vec<(String, Value)>,
        options: DevOptions,
        oracle: impl Into<AnyOracle>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        Self::configured(
            engine,
            main,
            project,
            properties,
            options,
            oracle.into(),
            wake,
        )
    }

    fn configured(
        engine: &Engine,
        main: &Path,
        project: Option<&Path>,
        properties: Vec<(String, Value)>,
        options: DevOptions,
        oracle: AnyOracle,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        // The watcher is told absolute paths; with the same root they
        // are the project's.
        let main = std::fs::canonicalize(main).map_err(|_| DevError::NotQml(main.to_owned()))?;
        let dir = match project {
            Some(p) => std::fs::canonicalize(p).map_err(|_| DevError::NotQml(main.clone()))?,
            None => main
                .parent()
                .ok_or_else(|| DevError::NotQml(main.clone()))?
                .to_owned(),
        };
        let Some(entry) = main
            .strip_prefix(&dir)
            .ok()
            .and_then(|below| below.to_str())
            .and_then(|below| ljos_ir::files::split(below).map(|(stem, _)| stem))
            .map(|below| below.replace('\\', "/"))
        else {
            return Err(DevError::NotQml(main));
        };
        let (theme, candidates) = theme_path(options.theme.as_deref(), &dir, &entry);
        let mut reloader = Reloader::open_reaching_aliased(&dir, &entry, options.aliases, oracle)?;
        reloader.set_compat(options.lower);
        Self::start(
            engine,
            reloader,
            vec![dir],
            vec![entry],
            properties,
            (theme, candidates),
            wake,
        )
    }

    /// As [`open_with`](Self::open_with), over every QML file under each
    /// of `roots`, the import path of an application whose QML is spread
    /// over several trees (a file of one may import a module of another,
    /// and where two have a file of one key the earlier root's is used),
    /// with every root watched.
    ///
    /// The root is made of the first of `entries` (keys, such as
    /// `override` or `Main`) that compiles and can be made, at the start
    /// and again at every reload: a file that appears early in the list
    /// takes the window, and when it goes or no longer compiles the next
    /// one does. A reload that keeps the entry keeps the application's
    /// state, as [`open_with`](Self::open_with)'s does; a root that takes
    /// another's place starts afresh, in the same window.
    ///
    /// # Errors
    /// A root that cannot be read, or no entries.
    pub fn open_roots(
        engine: &Engine,
        roots: &[&Path],
        entries: &[&str],
        properties: Vec<(String, Value)>,
        oracle: impl Into<AnyOracle>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        Self::open_roots_aliased(
            engine,
            roots,
            entries,
            properties,
            Aliases::new(),
            oracle,
            wake,
        )
    }

    /// As [`open_roots`](Self::open_roots), with each module of `aliases`
    /// imported from its directory, as [`open_aliased`](Self::open_aliased).
    pub fn open_roots_aliased(
        engine: &Engine,
        roots: &[&Path],
        entries: &[&str],
        properties: Vec<(String, Value)>,
        aliases: Aliases,
        oracle: impl Into<AnyOracle>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        let options = DevOptions {
            aliases,
            ..DevOptions::default()
        };
        Self::open_roots_configured(engine, roots, entries, properties, options, oracle, wake)
    }

    /// As [`open_roots`](Self::open_roots), the project read as `options`
    /// say. Without a theme file of the caller's choosing it is the
    /// [`THEME_FILE`] nearest the first entry, up to the first root.
    pub fn open_roots_configured(
        engine: &Engine,
        roots: &[&Path],
        entries: &[&str],
        properties: Vec<(String, Value)>,
        options: DevOptions,
        oracle: impl Into<AnyOracle>,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        Self::configured_roots(
            engine,
            roots,
            entries,
            properties,
            options,
            oracle.into(),
            wake,
        )
    }

    fn configured_roots(
        engine: &Engine,
        roots: &[&Path],
        entries: &[&str],
        properties: Vec<(String, Value)>,
        options: DevOptions,
        oracle: AnyOracle,
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        if entries.is_empty() || roots.is_empty() {
            return Err(DevError::NoEntry);
        }
        let roots = roots
            .iter()
            .map(|r| std::fs::canonicalize(r).map_err(|_| DevError::NotDir((*r).to_owned())))
            .collect::<Result<Vec<_>, _>>()?;
        let dirs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
        let mut reloader = Reloader::open_roots_aliased(&dirs, options.aliases, oracle)?;
        reloader.set_compat(options.lower);
        let entries: Vec<String> = entries.iter().map(|e| (*e).to_owned()).collect();
        let theme = theme_path(options.theme.as_deref(), &roots[0], &entries[0]);
        Self::start(engine, reloader, roots, entries, properties, theme, wake)
    }

    fn start(
        engine: &Engine,
        mut reloader: Reloader,
        roots: Vec<PathBuf>,
        entries: Vec<String>,
        properties: Vec<(String, Value)>,
        (theme, candidates): (PathBuf, Vec<PathBuf>),
        wake: WakeHook,
    ) -> Result<Self, DevError> {
        prepare(engine);
        // Before the root is made, so that nothing shows the module's own
        // roles first.
        let theme_file = theme_name(&roots, &theme);
        let (text, read) = read_theme(&theme_file, &theme);
        let theme_fault = read
            .and_then(|t| set_theme(engine, t.as_ref(), engine.reload_generation()))
            .err()
            .and_then(|faults| faults.first().map(fault_of));
        reloader.watch_theme(&theme_file, Some(theme), text);
        reloader.watch_theme_candidates(candidates);
        let texts = ProjectTexts::over(&roots);
        engine.set_component_text_compiler(Some(texts.compiler()));
        reloader.start();
        let failures: Vec<(String, usize)> = reloader
            .session()
            .failures()
            .map(|(key, faults)| (key.to_owned(), faults.len()))
            .collect();
        let known: Vec<String> = entries
            .iter()
            .filter(|e| reloader.session().source(e).is_some())
            .cloned()
            .collect();
        let aliases = reloader.session().aliases().clone();
        let places = reloader.places();
        let mounts = reloader
            .session()
            .mounts()
            .iter()
            .map(|m| (m.prefix.clone(), base_url(&m.dir)))
            .collect();
        let reloader = Arc::new(Mutex::new(reloader));
        let set_aliases = {
            let reloader = reloader.clone();
            SetAliases(Box::new(move |aliases| {
                lock(&reloader).set_aliases(aliases)
            }))
        };
        let loaded: Arc<Mutex<Vec<String>>> = Arc::default();
        engine.set_component_source(DevSource {
            urls: MapSource::new().with_base_url(base_url(&roots[0])),
            roots: roots.iter().map(|r| (r.clone(), base_url(r))).collect(),
            mounts,
            reloader: reloader.clone(),
            loaded: loaded.clone(),
        });
        let mut root = None;
        let mut entry = entries[0].clone();
        let mut more_errors = 0;
        let mut first_fault = None;
        for key in &entries {
            match engine.create_from_url(key, None, properties.clone()) {
                Ok(made) => {
                    root = Some(made);
                    entry = key.clone();
                    break;
                }
                // An entry with no file is passed over without a word.
                Err(_) if entries.len() > 1 && !known.contains(key) => {}
                Err(e) => {
                    if first_fault.is_none() {
                        let fault = engine.reload_fault(&e);
                        // The entry's own mistakes, when it is the file
                        // that did not compile.
                        more_errors = failures
                            .iter()
                            .find(|(key, _)| key_of(&fault.file) == Some(key.as_str()))
                            .map_or(0, |(_, faults)| faults.saturating_sub(1));
                        first_fault = Some(fault);
                    }
                }
            }
        }
        if let Some(fault) = first_fault.or_else(|| theme_fault.clone()) {
            engine.set_last_reload_error(Some(fault));
        }
        let runs = {
            let reloader = reloader.clone();
            Runs(Rc::new(move |key| {
                lock(&reloader).session().live().contains_key(key)
            }))
        };
        let failures_of = {
            let reloader = reloader.clone();
            FailuresOf(Rc::new(move |key| {
                lock(&reloader)
                    .session()
                    .failures()
                    .find(|(k, _)| *k == key)
                    .map(|(_, faults)| faults.to_vec())
                    .unwrap_or_default()
            }))
        };
        let running = Rc::new(Cell::new(lock(&reloader).session().generation()));
        let warnings_of = {
            let reloader = reloader.clone();
            let running = running.clone();
            WarningsOf(Rc::new(move |keys| {
                // The answer to a patch reaches the session later: until
                // it does, the session's own warnings may be a build's the
                // application has not taken. A module's warning is one of
                // each file that reaches it, so it goes by that file's key.
                let reloader = lock(&reloader);
                let session = reloader.session();
                let asked = |key: &str| keys.iter().any(|k| k == key);
                // What a file was read in the place of goes with it.
                let left_out = session.left_out();
                once(
                    session
                        .running_warnings(running.get())
                        .filter(|(key, _)| asked(key))
                        .map(|(_, w)| w.clone())
                        .chain(
                            left_out
                                .into_iter()
                                .filter(|w| key_of(&w.file).is_some_and(asked)),
                        ),
                )
            }))
        };
        let (inbox, handle) = UiInbox::channel_with_wake(INBOX, wake);
        inbox.observe_as("reload", Some(DevMsg::kind));
        let pictures: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let saved = pictures.clone();
        let data_files: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let saved_data = data_files.clone();
        let watcher = Watcher::spawn_shared(reloader, crate::debounce::QUIET, move |msg| {
            let (key, msg) = match msg {
                DevMsg::Idle => (IDLE_KEY, msg),
                DevMsg::LeftOut(_) => (LEFT_OUT_KEY, msg),
                DevMsg::Theme { .. } | DevMsg::ThemeFailed(_) => (THEME_KEY, msg),
                DevMsg::Pictures(paths) => {
                    lock(&saved).extend(paths);
                    (PICTURES_KEY, DevMsg::Pictures(Vec::new()))
                }
                DevMsg::DataFiles(paths) => {
                    lock(&saved_data).extend(paths);
                    (DATA_KEY, DevMsg::DataFiles(Vec::new()))
                }
                _ => (DEV_KEY, msg),
            };
            !handle
                .send_coalesced(key, msg)
                .is_err_and(|e| e.is_disconnected())
        })?;
        let follower = watcher.follower();
        ljos_engine::FollowedFiles::of(engine).set_sink(move |path| follower.follow(path));
        Ok(Self {
            watcher,
            inbox,
            entries,
            entry,
            runs,
            failures_of,
            warnings_of,
            running,
            warnings: Vec::new(),
            // Unknown until the compiler has spoken on a file that runs.
            warnings_changed: false,
            loaded,
            properties,
            root,
            settling: false,
            told: HashMap::new(),
            left_out: Vec::new(),
            more_errors,
            reloads: 0,
            flushed: false,
            texts,
            pictures,
            data_files,
            aliases,
            set_aliases,
            project: roots[0].clone(),
            places,
            theme_fault,
        })
    }

    /// The application's root; None while the project has never
    /// compiled.
    pub fn root(&self) -> Option<ObjectId> {
        self.root
    }

    /// The key the root is made of: the first of the entries that
    /// compiled and could be made at the last reload.
    pub fn entry(&self) -> &str {
        &self.entry
    }

    pub fn watcher(&self) -> &Watcher {
        &self.watcher
    }

    /// Reads the files and builds now, however recent the save, for a
    /// person or an agent who asked for a reload. What it brings is
    /// applied by [`pump`](Self::pump) as any save is; when everything
    /// that was asked for has been, [`take_flushed`](Self::take_flushed)
    /// says so. A watcher that has stopped cannot: the engine's reload
    /// error then says so, and `take_flushed` answers at once.
    pub fn reload_now(&mut self, engine: &Engine) {
        if !self.watcher.flush() {
            engine.set_last_reload_error(Some(ReloadFault {
                file: String::new(),
                line: 0,
                column: 0,
                message: "the file watcher has stopped, so saves are no longer read; \
                          start the application again"
                    .to_owned(),
            }));
            self.flushed = true;
        }
    }

    /// The modules imported from a directory of their own, by module.
    pub fn aliases(&self) -> &Aliases {
        &self.aliases
    }

    /// Imports `module` from `dir`, or from the import path again for
    /// None, and reloads as [`reload_now`](Self::reload_now) does: the
    /// application keeps its state as a reload keeps it, and a build that
    /// fails leaves it as it was. A relative `dir` is from the project's
    /// directory. The directory has to describe the module, and be inside
    /// the project or one the session started with.
    ///
    /// # Errors
    /// Why the alias was not taken; nothing is reloaded then.
    pub fn set_alias(
        &mut self,
        engine: &Engine,
        module: &str,
        dir: Option<&Path>,
    ) -> Result<(), AliasError> {
        let mut aliases = self.aliases.clone();
        match dir {
            Some(dir) => {
                // Refused by its words before anything is looked up: what
                // is outside is not the agent's to learn about, not even
                // whether it is there. The session checks again with
                // links followed.
                let wanted = lexical(&self.project.join(dir));
                if !self.places.iter().any(|p| wanted.starts_with(p)) {
                    return Err(AliasError::Outside {
                        dir: dir.to_owned(),
                    });
                }
                aliases.set(Alias::new(module, &wanted)?);
            }
            None => {
                aliases.remove(module);
            }
        }
        (self.set_aliases.0)(aliases.clone())?;
        self.aliases = aliases;
        self.reload_now(engine);
        Ok(())
    }

    /// True once after a [`reload_now`](Self::reload_now) was answered and
    /// its result applied by `pump`.
    pub fn take_flushed(&mut self) -> bool {
        std::mem::take(&mut self.flushed)
    }

    /// The compiler's warnings on the files the program loaded, as they
    /// run now: some the first time, and once after each change. They are
    /// all of them, where a [`Report`] has those not told before: those
    /// the last reload made first, then the others by place. Only the
    /// compiler writes them: nothing the application logs is among them.
    pub fn take_warnings(&mut self) -> Option<&[CompileFault]> {
        std::mem::take(&mut self.warnings_changed).then_some(self.warnings.as_slice())
    }

    /// How many reloads were applied.
    pub fn reloads(&self) -> u64 {
        self.reloads
    }

    /// How many errors the last failed build had beside the one
    /// [`Engine::last_reload_error`] holds.
    pub fn more_errors(&self) -> usize {
        self.more_errors
    }

    /// Takes what the watcher sent: applies a patch, or notes that the
    /// files do not compile. Call it at the start of a frame, outside any
    /// batch.
    pub fn pump(&mut self, engine: &Engine, clock: &dyn Clock, host: &mut dyn Host) -> Vec<Report> {
        if std::mem::take(&mut self.settling) {
            // The frame after the reload has run: what it made late (a
            // delegate, a Loader's item) has been matched.
            engine.finish_reload();
        }
        let mut messages = Vec::new();
        self.inbox
            .drain(DrainBudget::count(INBOX), clock, |m| messages.push(m));
        let mut out = Vec::new();
        if let Some(report) = self.tell_loaded() {
            out.push(report);
        }
        if !messages.is_empty() {
            // Every message follows a save.
            self.texts.changed();
        }
        for message in messages {
            match message {
                DevMsg::Idle => self.flushed = true,
                DevMsg::LeftOut(files) => out.extend(self.tell_left_out(files)),
                DevMsg::Pictures(_) => {
                    let mut paths = std::mem::take(&mut *lock(&self.pictures));
                    paths.sort();
                    paths.dedup();
                    let shown = ljos_quick::ImageStore::of(engine).files_changed(engine, &paths);
                    if shown > 0 {
                        out.push(Report::Pictures { shown });
                    }
                }
                DevMsg::DataFiles(_) => {
                    let mut paths = std::mem::take(&mut *lock(&self.data_files));
                    paths.sort();
                    paths.dedup();
                    let readers =
                        ljos_engine::FollowedFiles::of(engine).files_changed(engine, &paths);
                    if readers > 0 {
                        out.push(Report::DataFiles { readers });
                    }
                }
                DevMsg::Theme { theme, generation } => {
                    out.push(self.set_theme(engine, theme.as_deref(), generation));
                }
                DevMsg::ThemeFailed(faults) => {
                    let Some(first) = faults.first() else {
                        continue;
                    };
                    let fault = fault_of(first);
                    self.theme_fault = Some(fault.clone());
                    engine.set_last_reload_error(Some(fault.clone()));
                    out.push(Report::Failed {
                        fault,
                        more: faults.len() - 1,
                    });
                }
                DevMsg::Cleared => {
                    self.more_errors = 0;
                    // An entry before this one was mended back to what
                    // the application has: it takes the window again.
                    let runs = self.runs.0.clone();
                    match self.choose(engine, host, &*runs, true) {
                        Ok(()) => {
                            // A theme that was refused is still wrong.
                            engine.set_last_reload_error(self.theme_fault.clone());
                            out.push(Report::Cleared);
                        }
                        // The files are what the application runs, and
                        // that is still no window: why stands, whatever
                        // was told since.
                        Err(fault) => {
                            engine.set_last_reload_error(Some(fault.clone()));
                            out.push(Report::Failed {
                                fault,
                                more: self.more_errors,
                            });
                        }
                    }
                }
                DevMsg::Failed(faults) => {
                    let Some(first) = faults.first() else {
                        continue;
                    };
                    let fault = fault_of(first);
                    engine.set_last_reload_error(Some(fault.clone()));
                    out.push(Report::Failed {
                        fault,
                        more: faults.len() - 1,
                    });
                    // The entry no longer compiles: the next one that
                    // does takes the window, while this one is mended.
                    let broken = |key: &str| faults.iter().any(|f| key_of(&f.file) == Some(key));
                    if self.entries.len() > 1 && broken(&self.entry) {
                        let live = self.runs.0.clone();
                        let runs = |key: &str| live(key) && !broken(key);
                        let _ = self.choose(engine, host, &runs, false);
                        // The overlay says why the entry was left.
                        engine.set_last_reload_error(Some(fault_of(first)));
                    }
                    self.more_errors = faults.len() - 1;
                }
                DevMsg::Reload {
                    patch,
                    warnings,
                    build,
                    saved,
                    quiet,
                } => out.push(self.reload(engine, host, &patch, warnings, build, (saved, quiet))),
            }
        }
        out
    }

    /// The warnings of the files loaded since the last pump that were not
    /// told yet.
    fn tell_loaded(&mut self) -> Option<Report> {
        let keys = std::mem::take(&mut *lock(&self.loaded));
        if keys.is_empty() {
            return None;
        }
        let current = (self.warnings_of.0)(&keys);
        // A reload loads its files again: those told stay in their order.
        self.warnings.retain(|w| {
            current.contains(w) || !key_of(&w.file).is_some_and(|key| keys.iter().any(|k| k == key))
        });
        let mut joined: Vec<CompileFault> = current
            .iter()
            .filter(|w| !self.warnings.contains(w))
            .cloned()
            .collect();
        by_place(&mut joined);
        self.warnings.extend(joined);
        self.warnings_changed = true;
        let (new, now) = untold(&self.told, current);
        for (place, n) in now {
            let told = self.told.entry(place).or_insert(0);
            *told = (*told).max(n);
        }
        (!new.is_empty()).then_some(Report::Warnings(new))
    }

    /// Tells of the files another is read in the place of from now on, as
    /// the warnings of the files that are read are told. One that is read
    /// again, or gone, is told of again if it comes back.
    fn tell_left_out(&mut self, files: Vec<CompileFault>) -> Option<Report> {
        let before = std::mem::replace(&mut self.left_out, files);
        for file in before.iter().filter(|f| !self.left_out.contains(f)) {
            self.told.remove(&(file.file.clone(), file.message.clone()));
        }
        lock(&self.loaded).extend(
            before
                .iter()
                .chain(&self.left_out)
                .filter_map(|f| key_of(&f.file).map(str::to_owned)),
        );
        self.tell_loaded()
    }

    /// Makes the root of the first entry `has` that can be made and puts
    /// it in the window, in place of the root there; `keep` when the
    /// root there may stay, as its entry still runs: an entry after it
    /// is not tried. When none could be made and no root stays, the fault
    /// of the first entry that could not be, as the start reports it, with
    /// its count of further mistakes in `more_errors`.
    fn choose(
        &mut self,
        engine: &Engine,
        host: &mut dyn Host,
        has: &dyn Fn(&str) -> bool,
        keep: bool,
    ) -> Result<(), ReloadFault> {
        let mut first: Option<(ReloadFault, usize)> = None;
        for key in self.entries.clone() {
            if keep && self.root.is_some() && key == self.entry {
                return Ok(());
            }
            if !has(&key) {
                // An entry passed over because it does not compile is still
                // tried in its place at the start: its mistake comes before
                // whatever an entry after it does.
                if first.is_none() {
                    let faults = (self.failures_of.0)(&key);
                    if let Some(fault) = faults.first() {
                        first = Some((fault_of(fault), faults.len() - 1));
                    }
                }
                continue;
            }
            match engine.create_from_url(&key, None, self.properties.clone()) {
                Ok(made) => {
                    let old = self.root.replace(made);
                    host.show(engine, old, made);
                    if let Some(old) = old {
                        engine.destroy(old);
                    }
                    self.entry = key;
                    return Ok(());
                }
                Err(e) if first.is_none() => {
                    let fault = engine.reload_fault(&e);
                    // As the start counts them: the mistakes of the file at
                    // fault, when it is one that did not compile.
                    let more = key_of(&fault.file)
                        .map_or(0, |k| (self.failures_of.0)(k).len().saturating_sub(1));
                    first = Some((fault, more));
                }
                Err(_) => {}
            }
        }
        // What was shown stays until an entry can be made.
        if self.root.is_some() {
            return Ok(());
        }
        let (fault, more) = first.unwrap_or_else(|| {
            let fault = ReloadFault {
                // No file has the entry's name, so it is named as Qt's.
                file: format!("{}.qml", self.entries[0]),
                line: 0,
                column: 0,
                message: "no entry has a file".to_owned(),
            };
            (fault, 0)
        });
        self.more_errors = more;
        Err(fault)
    }

    fn set_theme(&mut self, engine: &Engine, theme: Option<&Theme>, generation: u64) -> Report {
        let started = Instant::now();
        match set_theme(engine, theme, generation) {
            Ok(()) => {
                self.running.set(generation);
                self.watcher.ack(generation);
                let was = self.theme_fault.take();
                if was.is_some() && engine.last_reload_error() == was {
                    engine.set_last_reload_error(None);
                }
                Report::Theme {
                    generation,
                    apply: started.elapsed(),
                }
            }
            Err(faults) => {
                self.watcher.reject(generation);
                let fault = fault_of(&faults[0]);
                self.theme_fault = Some(fault.clone());
                engine.set_last_reload_error(Some(fault.clone()));
                Report::Failed {
                    fault,
                    more: faults.len() - 1,
                }
            }
        }
    }

    fn reload(
        &mut self,
        engine: &Engine,
        host: &mut dyn Host,
        patch: &ReloadPatch,
        warnings: Vec<(String, CompileFault)>,
        build: Duration,
        (saved, quiet): (Instant, Duration),
    ) -> Report {
        let started = Instant::now();
        let waited = started.duration_since(saved).saturating_sub(quiet + build);
        let live = self.runs.0.clone();
        let has = |key: &str| {
            patch.files.iter().any(|f| f.file.file == key)
                || (live(key) && !patch.removed.iter().any(|r| r == key))
        };
        let staying = self.root.is_some() && has(&self.entry);
        let wanted = self.entries.iter().find(|e| has(e)).cloned();
        // The root is made again only when its entry stays; one that goes
        // leaves its place to the entry chosen below.
        let roots: Vec<ObjectId> = self.root.filter(|_| staying).into_iter().collect();
        let window = host.window();
        let applied = apply(engine, patch, &roots, window, &mut |e, old, new| {
            host.show(e, Some(old), new);
        });
        self.more_errors = 0;
        let done = match applied {
            Ok(done) => done,
            Err(e) => {
                self.watcher.reject(patch.generation);
                let fault = match e {
                    ReloadError::Failed(fault) => fault,
                    other => ReloadFault {
                        file: String::new(),
                        line: 0,
                        column: 0,
                        message: other.to_string(),
                    },
                };
                engine.set_last_reload_error(Some(fault.clone()));
                return Report::Failed { fault, more: 0 };
            }
        };
        self.running.set(patch.generation);
        self.watcher.ack(patch.generation);
        self.settling = true;
        if let Some((_, new)) = done.roots.first() {
            self.root = Some(*new);
        }
        let chosen = if !staying || wanted.as_deref() != Some(self.entry.as_str()) {
            // The project compiles for the first time, its root could not
            // be made from the files before, or another entry is wanted.
            self.choose(engine, host, &has, staying)
        } else {
            Ok(())
        };
        // The session compiles every file of the project, so that a save
        // to any is one patch; the developer hears of the ones the program
        // reached, as Qt never compiles the others. The patch runs by now,
        // so these replace the warnings before even when no root was made.
        // A module's are those of the files that reach it.
        let warnings = once(
            warnings
                .into_iter()
                .filter(|(key, _)| engine.has_loaded(key))
                .map(|(_, w)| w),
        );
        self.warnings = new_first(&self.warnings, warnings.clone());
        self.warnings_changed = true;
        if let Err(fault) = chosen {
            engine.set_last_reload_error(Some(fault.clone()));
            return Report::Failed {
                fault,
                more: self.more_errors,
            };
        }
        // The roots were made again, so what a fault no boundary took had
        // left half done is gone, and its overlay with it.
        engine.clear_application_fault();
        if let Some(fault) = &self.theme_fault {
            // The reload cleared the error, but the QML was all it mended.
            engine.set_last_reload_error(Some(fault.clone()));
        }
        self.reloads += 1;
        let (warnings, now) = untold(&self.told, warnings);
        self.told = now;
        Report::Reloaded(ReloadStats {
            generation: done.generation,
            build,
            apply: started.elapsed(),
            kept: done.kept,
            fresh: done.fresh,
            remounted: done.remounted,
            warnings,
            saved,
            quiet,
            waited,
            shown: None,
        })
    }
}

/// The name of the file a theme is read from when none is named
/// ([`ljos_design::theme::find`]).
pub const THEME_FILE: &str = ljos_design::theme::FILE;

/// The theme file to read and watch: `named`, else the nearest
/// [`THEME_FILE`] from the entry `entry` (a key in `root`) up to `root`,
/// else the one `root` would have, where a new theme is written first. With
/// it, every other place the nearest is looked for (none when `named`), so
/// that a theme made nearer the entry, or the one in use removed, is seen.
fn theme_path(named: Option<&Path>, root: &Path, entry: &str) -> (PathBuf, Vec<PathBuf>) {
    match named {
        // Absolute, as the watcher is told absolute paths; a file that is
        // not there yet keeps the path as given, made absolute.
        Some(p) => (
            std::fs::canonicalize(p)
                .unwrap_or_else(|_| std::path::absolute(p).unwrap_or_else(|_| p.to_owned())),
            Vec::new(),
        ),
        None => {
            let main = root.join(entry);
            let dir = main.parent().unwrap_or(root);
            let mut candidates = ljos_design::theme::candidates(dir, root);
            let chosen = candidates
                .iter()
                .find(|file| file.is_file())
                .cloned()
                .unwrap_or_else(|| root.join(THEME_FILE));
            // Where a new theme is written first is a place to look too.
            if !candidates.contains(&root.join(THEME_FILE)) {
                candidates.push(root.join(THEME_FILE));
            }
            (chosen, candidates)
        }
    }
}

/// The warnings of `warnings` not in `told`, and how often each place
/// (file and message) warns now: a warning is told again when it is
/// there more often than it was told.
fn untold(
    told: &HashMap<(String, String), usize>,
    warnings: impl IntoIterator<Item = CompileFault>,
) -> (Vec<CompileFault>, HashMap<(String, String), usize>) {
    let mut now: HashMap<(String, String), usize> = HashMap::new();
    let mut new = Vec::new();
    for w in warnings {
        let place = (w.file.clone(), w.message.clone());
        let before = told.get(&place).copied().unwrap_or(0);
        let seen = now.entry(place).or_insert(0);
        *seen += 1;
        if *seen > before {
            new.push(w);
        }
    }
    (new, now)
}

/// `warnings` with each told once: a module reached by two files is
/// warned of by both.
pub(crate) fn once(warnings: impl IntoIterator<Item = CompileFault>) -> Vec<CompileFault> {
    let mut out: Vec<CompileFault> = Vec::new();
    for w in warnings {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

fn by_place(warnings: &mut [CompileFault]) {
    warnings.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
}

/// `warnings` with those that are new since `before` first, as a list of
/// them is cut from its end, and the others after them by place. A line
/// moves with an edit above it, so a warning is new when its file has more
/// of its message than before, as [`untold`] counts. Which of those is the
/// new one can't be known: the ones where none stood come first, then the
/// rest of them.
fn new_first(before: &[CompileFault], mut warnings: Vec<CompileFault>) -> Vec<CompileFault> {
    let (_, counts) = untold(&HashMap::new(), before.iter().cloned());
    let (more, _) = untold(&counts, warnings.iter().cloned());
    by_place(&mut warnings);
    warnings.sort_by_key(|w| {
        let grew = more
            .iter()
            .any(|m| m.file == w.file && m.message == w.message);
        (!grew, grew && before.contains(w))
    });
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning(line: u32, message: &str) -> CompileFault {
        CompileFault {
            file: "Main.qml".to_owned(),
            line,
            column: 5,
            message: message.to_owned(),
        }
    }

    fn lines(warnings: &[CompileFault]) -> Vec<u32> {
        warnings.iter().map(|w| w.line).collect()
    }

    #[test]
    fn a_new_warning_is_first_and_moved_ones_follow_by_place() {
        let before = [warning(3, "a"), warning(5, "b")];
        let now = vec![warning(8, "b"), warning(4, "a"), warning(9, "c")];
        assert_eq!(lines(&new_first(&before, now)), [9, 4, 8]);
    }

    #[test]
    fn one_more_of_the_same_message_is_first() {
        let before = [warning(3, "a"), warning(4, "b"), warning(5, "a")];
        let now = vec![
            warning(3, "a"),
            warning(4, "b"),
            warning(5, "a"),
            warning(9, "a"),
        ];
        assert_eq!(lines(&new_first(&before, now)), [9, 3, 5, 4]);
    }
}
