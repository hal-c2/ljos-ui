//! The runtime's side of a shipped application its users change while it
//! runs (ARCHITECTURE.md §12.1): where the user's files are
//! ([`UserQml`]), and the seam the compiler plugs into ([`UserLayer`]).
//!
//! The runtime knows nothing of QML source (CLAUDE.md rule 5): what reads
//! and compiles the user's files is a [`UserLayer`] installed on the
//! engine ([`UserLayers`]). A program linked with the compiler installs
//! it before its root is made; a program of a set loads the library that
//! provides it (`Engine::load_capability("compiler")`) when the user's
//! first file comes, and not before
//! (docs/research/15-runtime-modules.md, step D4). The configuration
//! lives here so that a program without the compiler can name the
//! directory, and wait for it.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use ljos_ir::CompiledFile;
#[cfg(feature = "js")]
use ljos_js::Bytecode;
use ljos_runtime::{Clock, WakeHook};

use crate::{ComponentSource, Engine, ObjectId, OnDisk, ReloadFault};

/// What a fault is told to.
type FaultHandler = Box<dyn FnMut(&ReloadFault)>;

/// The capability a program of a set loads to read a user's directory.
pub const COMPILER_CAPABILITY: &str = "compiler";

/// Where an application's users' files are, and what is done with them.
pub struct UserQml {
    dir: PathBuf,
    on_fault: Option<FaultHandler>,
    watch: bool,
    when_asked: bool,
    modules: Option<String>,
    theme: bool,
    loads_from: Vec<PathBuf>,
}

/// A [`UserQml`] taken apart, for the layer that reads the files.
pub struct UserQmlParts {
    pub dir: PathBuf,
    pub on_fault: Option<FaultHandler>,
    pub watch: bool,
    pub when_asked: bool,
    pub modules: Option<String>,
    pub theme: bool,
    pub loads_from: Vec<PathBuf>,
}

impl core::fmt::Debug for UserQmlParts {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("UserQmlParts")
            .field("dir", &self.dir)
            .field("on_fault", &self.on_fault.is_some())
            .finish_non_exhaustive()
    }
}

impl core::fmt::Debug for UserQml {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("UserQml")
            .field("dir", &self.dir)
            .field("on_fault", &self.on_fault.is_some())
            .field("watch", &self.watch)
            .field("when_asked", &self.when_asked)
            .field("modules", &self.modules)
            .field("theme", &self.theme)
            .field("loads_from", &self.loads_from)
            .finish()
    }
}

impl UserQml {
    /// The files of `path` over the application's own. A relative path is
    /// from the working directory when the application starts. The
    /// directory need not be there yet: the first file made in it is
    /// loaded as it comes.
    pub fn dir(path: impl Into<PathBuf>) -> Self {
        Self {
            dir: path.into(),
            on_fault: None,
            watch: true,
            when_asked: true,
            modules: None,
            theme: true,
            loads_from: Vec::new(),
        }
    }

    /// A directory the application itself loads QML from while it runs,
    /// as plugins it fetched: a file there is compiled when a script asks
    /// for it (`Qt.createComponent`, a `Loader`), against the
    /// application's types with the user's over them and the other files
    /// of its directory beside it, and a text placed there
    /// (`Qt.createQmlObject`) is not refused. A file there is read as a
    /// user's file is: a link in it that leads out of it is refused and
    /// told. A file that compiled is kept until the user's files change: a
    /// version fetched again in the meantime is not read until then, and
    /// is from then on. One that did not compile is read again the next
    /// time a script asks for it.
    #[must_use]
    pub fn loads_from(mut self, dir: impl Into<PathBuf>) -> Self {
        self.loads_from.push(dir.into());
        self
    }

    /// Called on the UI thread for every fault of the user's files: one
    /// that does not compile, a theme that cannot be read, an address
    /// that was refused, a compiler that cannot be loaded.
    /// [`Engine::last_reload_error`] holds the first of the latest too.
    #[must_use]
    pub fn on_fault(mut self, f: impl FnMut(&ReloadFault) + 'static) -> Self {
        self.on_fault = Some(Box::new(f));
        self
    }

    /// Whether a save is applied while the application runs (the
    /// default). Without, no watch is kept: the files are read when the
    /// application starts and when it asks to read them again.
    #[must_use]
    pub fn watch(mut self, watch: bool) -> Self {
        self.watch = watch;
        self
    }

    /// Whether the files are read again when the application asks (a
    /// `ShellLoader`'s `reload()`, `ljos_quick::Rereads`), as a save is
    /// applied (the default). Without, and without a
    /// [`watch`](Self::watch), they are read once, when it starts, and
    /// what a reload needs to keep the state across a save is not kept:
    /// an ask is answered as unchanged, and a `ShellLoader` only tries
    /// its source again.
    #[must_use]
    pub fn reads_when_asked(mut self, when_asked: bool) -> Self {
        self.when_asked = when_asked;
        self
    }

    /// `dir`, a directory in the user's (`/`-separated), holds the
    /// user's modules: its files have the names they would have on the
    /// application's import path, so `qml/Lib/Badge.qml` under
    /// `modules("qml")` is the application's `Lib/Badge.qml`, which
    /// `import Lib` finds. The user's other files keep their names from
    /// the user's directory; of two that come to one name, the one among
    /// the modules is read. For an application whose users already keep
    /// their modules there.
    #[must_use]
    pub fn modules(mut self, dir: impl Into<String>) -> Self {
        self.modules = Some(dir.into());
        self
    }

    /// Whether the directory's `theme.json` is a theme of `Ljos.Design`
    /// (the default), read at the start and followed while the
    /// application runs. Without, it is no file of the user's to Ljós:
    /// for an application that reads a theme of its own there.
    #[must_use]
    pub fn theme(mut self, theme: bool) -> Self {
        self.theme = theme;
        self
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }

    pub fn watches(&self) -> bool {
        self.watch
    }

    /// Whether the files are read while the application runs: watched,
    /// or when it asks.
    pub fn reads(&self) -> bool {
        self.watch || self.when_asked
    }

    /// Whether the directory's `theme.json` is a file of the user's.
    pub fn reads_theme(&self) -> bool {
        self.theme
    }

    /// The directories the application loads QML from while it runs
    /// ([`loads_from`](Self::loads_from)).
    pub fn loads_from_dirs(&self) -> &[PathBuf] {
        &self.loads_from
    }

    /// The directory of the user's modules ([`modules`](Self::modules)).
    pub fn modules_dir(&self) -> Option<&str> {
        self.modules.as_deref()
    }

    /// Tells `fault` as a fault of the user's files is told: the engine
    /// holds it, the log has it, and the application's handler hears it.
    /// For a host that cannot hand the files to a layer at all.
    pub fn tell(&mut self, engine: &Engine, fault: &ReloadFault) {
        engine.set_last_reload_error(Some(fault.clone()));
        engine.log(crate::LogLevel::Warning, "ljos.user", fault.to_string());
        if let Some(f) = &mut self.on_fault {
            f(fault);
        }
    }

    /// Takes the configuration apart, for the layer that reads the files.
    pub fn into_parts(self) -> UserQmlParts {
        let Self {
            dir,
            on_fault,
            watch,
            when_asked,
            modules,
            theme,
            loads_from,
        } = self;
        UserQmlParts {
            dir,
            on_fault,
            watch,
            when_asked,
            modules,
            theme,
            loads_from,
        }
    }
}

/// What a reload needs of whoever shows the application: what only a
/// host knows.
pub trait ReloadHost {
    /// The root item of the window, where the keyboard focus is looked
    /// up before a reload. None when nothing is shown.
    fn window(&self) -> Option<ObjectId>;

    /// `new` stands and takes the place of `old`, which is destroyed
    /// when this returns. `old` is None for the first root of a project
    /// that did not compile when it was opened.
    fn show(&mut self, engine: &Engine, old: Option<ObjectId>, new: ObjectId);
}

/// How a [`UserLayer`] is started.
pub struct UserStart {
    /// The application's compiled files.
    pub pack: crate::MapSource,
    pub config: UserQml,
    /// Asks the host for a frame, from any thread.
    pub wake: WakeHook,
    /// `None` before the root is made: the layer is the engine's
    /// component source from here on, and the root is made of the user's
    /// file of its key when there is one. `Some` once the application
    /// runs: the layer goes into the slot the host made the engine's
    /// source at the start, and the files the user has are applied as a
    /// save is, over what runs. Swapping the engine's own source then
    /// would drop what it has loaded.
    pub late: Option<Rc<SourceSlot>>,
}

impl core::fmt::Debug for UserStart {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("UserStart")
            .field("config", &self.config)
            .field("late", &self.late.is_some())
            .finish_non_exhaustive()
    }
}

/// What reads, compiles and applies a user's files: the compiler's side
/// of the seam. Installed on the engine ([`UserLayers`]) by a program
/// linked with the compiler, or by the library that provides it when a
/// program of a set loads that.
pub trait UserLayer {
    fn start(&self, engine: &Engine, start: UserStart) -> Box<dyn UserRun>;
}

/// A user's directory, read and applied as the application runs.
pub trait UserRun {
    /// Takes what came since the last call: a save to apply, a fault to
    /// tell, the user's first file. At the start of a frame, outside any
    /// batch.
    fn pump(&mut self, engine: &Engine, clock: &dyn Clock, host: &mut dyn ReloadHost);
    /// The root the application made, which a reload replaces when it
    /// has to.
    fn set_root(&mut self, root: ObjectId);
    /// The root a reload replaces: the last one given, or the last one a
    /// reload made.
    fn root(&self) -> Option<ObjectId>;
    /// Reads every file again and applies what changed, as a save is.
    fn read_again(&mut self, engine: &Engine);
    /// How many reloads were applied.
    fn reloads(&self) -> u64;
    /// Whether the user's files are compiled and run.
    fn is_active(&self) -> bool;
    /// For a host linked with the layer, which may know its type.
    fn as_any_mut(&mut self) -> &mut dyn core::any::Any;
}

/// The [`UserLayer`] of an engine, once one is installed.
#[derive(Default)]
pub struct UserLayers {
    layer: RefCell<Option<Rc<dyn UserLayer>>>,
}

impl core::fmt::Debug for UserLayers {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("UserLayers")
            .field("installed", &self.layer.borrow().is_some())
            .finish()
    }
}

impl UserLayers {
    /// The one of `engine`.
    pub fn of(engine: &Engine) -> Rc<Self> {
        engine.extension::<Self>()
    }

    /// `layer` reads the user's files from now on.
    pub fn install(&self, layer: Rc<dyn UserLayer>) {
        *self.layer.borrow_mut() = Some(layer);
    }

    pub fn get(&self) -> Option<Rc<dyn UserLayer>> {
        self.layer.borrow().clone()
    }
}

/// A component source that forwards to another, which can be swapped
/// while the application runs: a host that may load the compiler late
/// makes it the engine's source at the start, and the layer that comes
/// later goes into it ([`UserStart::late`]). The engine keeps what it
/// loaded from the first: the user's files reach what runs as a save
/// does.
pub struct SourceSlot {
    inner: RefCell<Rc<dyn ComponentSource>>,
}

impl core::fmt::Debug for SourceSlot {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SourceSlot").finish_non_exhaustive()
    }
}

impl SourceSlot {
    pub fn new(source: impl ComponentSource + 'static) -> Rc<Self> {
        Rc::new(Self {
            inner: RefCell::new(Rc::new(source)),
        })
    }

    /// What the slot forwards to from now on.
    pub fn set(&self, source: impl ComponentSource + 'static) {
        *self.inner.borrow_mut() = Rc::new(source);
    }

    // Out of the borrow: what is forwarded to may load a file, which asks
    // this slot again, or swap what it holds.
    fn get(&self) -> Rc<dyn ComponentSource> {
        self.inner.borrow().clone()
    }
}

/// The engine's own handle on a [`SourceSlot`] the host keeps too.
#[derive(Debug)]
pub struct SlotSource(pub Rc<SourceSlot>);

impl ComponentSource for SlotSource {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        self.0.get().load(key)
    }

    fn contains(&self, key: &str) -> bool {
        self.0.get().contains(key)
    }

    fn failure(&self, key: &str) -> Option<String> {
        self.0.get().failure(key)
    }

    fn url(&self, key: &str) -> String {
        self.0.get().url(key)
    }

    fn key(&self, url: &str) -> String {
        self.0.get().key(url)
    }

    #[cfg(feature = "js")]
    fn bytecode(&self, key: &str) -> Option<Bytecode> {
        self.0.get().bytecode(key)
    }

    fn on_disk(&self, key: &str, url: &str) -> OnDisk {
        self.0.get().on_disk(key, url)
    }

    fn refuse_step_up(&self, base: &str, rel: &str) -> Option<String> {
        self.0.get().refuse_step_up(base, rel)
    }
}
