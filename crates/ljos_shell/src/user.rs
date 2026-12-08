//! A shipped application its users change while it runs (feature
//! `user-qml-module`, ARCHITECTURE.md §12.1): the user's files over the
//! application's, each save applied between two frames with the state of
//! the application kept. Nothing is drawn for it: a fault is the
//! application's to tell (`UserQml::on_fault`), never an overlay.
//!
//! What reads and compiles the files is the engine's [`UserLayer`]. A
//! program linked with the compiler (feature `user-qml`) installs it
//! before the root is made ([`Setup::link_user_compiler`]); a program of
//! a set links none, and loads the set's `compiler` module the first time
//! the user has a file (docs/research/15-runtime-modules.md, step D4).
//! Until then it runs the application's own files, keeps one watch on the
//! user's directory, and answers what asks for the files to be read
//! again; nothing runs while nothing comes.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ljos_egui::LjosView;
use ljos_engine::{
    COMPILER_CAPABILITY, ComponentSource, ComponentText, ComponentTextCompiler, ComponentTextError,
    Engine, MapSource, ObjectId, OnDisk, ReloadFault, ReloadHost, SlotSource, SourceSlot,
    UserLayer, UserLayers, UserQml, UserRun, UserStart, WeakEngine,
};
use ljos_ir::CompiledFile;
use ljos_js::Bytecode;
use ljos_quick::{Reread, Rereads};
use ljos_runtime::{Clock, WakeHook};
use notify::{RecursiveMode, Watcher as _};

use crate::{Setup, ShellApp};

#[cfg(feature = "user-qml")]
type ReportHandler = Box<dyn FnMut(&ljos_dev::Report)>;

/// What `Setup` holds for the feature.
pub(crate) struct UserSetup {
    wake: WakeHook,
    user: Option<Rc<UserShared>>,
    #[cfg(feature = "user-qml")]
    on_report: Option<ReportHandler>,
}

impl UserSetup {
    pub(crate) fn new(wake: WakeHook) -> Self {
        Self {
            wake,
            user: None,
            #[cfg(feature = "user-qml")]
            on_report: None,
        }
    }

    /// The user's files, told of the root the setup made.
    pub(crate) fn finish(self, root: ObjectId) -> Option<User> {
        let shared = self.user?;
        shared.root.set(Some(root));
        #[cfg(feature = "user-qml")]
        {
            *shared.on_report.borrow_mut() = self.on_report;
        }
        if let Phase::Running(run) = &mut *shared.phase.borrow_mut() {
            run.set_root(root);
            #[cfg(feature = "user-qml")]
            shared.give_reports(&mut **run);
        }
        Some(User { shared })
    }
}

/// The user's files in a [`ShellApp`].
pub(crate) struct User {
    shared: Rc<UserShared>,
}

/// How far the user's files have come.
enum Phase {
    /// No compiler yet: the application runs its own files and waits for
    /// the user's first.
    Waiting(Box<Waiting>),
    /// The compiler's layer reads the files.
    Running(Box<dyn UserRun>),
    /// No compiler could be had, and why was told: the application runs
    /// as built.
    Off,
}

/// The user's files, shared with what may bring the compiler while the
/// application runs: a script's text, a file loaded from a directory the
/// application loads from.
struct UserShared {
    phase: RefCell<Phase>,
    root: Cell<Option<ObjectId>>,
    /// The engine's source while the compiler is not there, which the
    /// layer's source goes into when it comes.
    slot: RefCell<Weak<SourceSlot>>,
    #[cfg(feature = "user-qml")]
    on_report: RefCell<Option<ReportHandler>>,
}

/// The configuration kept for the compiler, and the one watch.
struct Waiting {
    pack: MapSource,
    config: UserQml,
    slot: Rc<SourceSlot>,
    wake: WakeHook,
    watch: Option<FirstFileWatch>,
    /// Set by the watch: something changed where the first file would
    /// come.
    woke: Arc<AtomicBool>,
    /// What the waiting source refused, told at the next pump.
    refusals: Rc<Refusals>,
    serving: Serving,
}

/// The asks to read the files again while they are served for the
/// waiting program: let go with it, as a linked session lets them go when
/// it is dropped, unless the compiler's layer took them over. Else a
/// program that drops its shell and keeps its engine leaves a host that
/// no one pumps, and every ask after it waits for ever.
struct Serving(Option<Rc<Rereads>>);

impl Serving {
    /// The layer serves them from here on.
    fn hand_off(&mut self) {
        self.0 = None;
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        if let Some(rereads) = self.0.take() {
            rereads.stop_serving();
        }
    }
}

/// Addresses the waiting source refused. The engine asks for a file
/// from inside whatever loads it, a handler of the application's among
/// them: what was refused is told at the next pump, once for each
/// address, as the compiler's layer tells it.
struct Refusals {
    queued: RefCell<Vec<String>>,
    told: RefCell<HashSet<String>>,
    wake: WakeHook,
}

impl Refusals {
    fn refuse(&self, url: &str) {
        if self.told.borrow_mut().insert(url.to_owned()) {
            self.queued.borrow_mut().push(url.to_owned());
            (self.wake)();
        }
    }

    fn tell(&self, engine: &Engine, config: &mut UserQml) {
        let queued = std::mem::take(&mut *self.queued.borrow_mut());
        for url in queued {
            // Worded as the compiler's layer words it
            // (`ljos_compiler::confine::Refusal::Outside`), which this
            // program does not link: one fault, whichever is there.
            let message = format!(
                "refused: {url}: names a place outside the application and its user's directory"
            );
            config.tell(
                engine,
                &ReloadFault {
                    file: url,
                    line: 0,
                    column: 0,
                    message,
                },
            );
        }
    }
}

/// The watch kept while the user has no file.
struct FirstFileWatch {
    _fs: notify::RecommendedWatcher,
    /// The directory, or the nearest one above it that is there.
    target: PathBuf,
    /// Set by the watch when what it watches is removed or moved away
    /// (or it fails): a directory made again at the same path is another,
    /// which this watch does not see.
    gone: Arc<AtomicBool>,
}

impl<M> Setup<'_, M> {
    /// Gives the engine the application's compiled files `pack` with the
    /// files of its user's directory over them: the root made after this
    /// is made of the user's file of its key when there is one.
    ///
    /// The files are compiled by the engine's [`UserLayer`]: the one a
    /// program linked with the compiler installs first
    /// ([`link_user_compiler`](Self::link_user_compiler), which
    /// `App::user_qml` does), or the set's `compiler` module, loaded when
    /// the user first has a file (now, or later while the application
    /// runs). A program with neither runs as built, and says why through
    /// [`UserQml::on_fault`] once the user has a file.
    ///
    /// The pack must carry its sources (`build::Options::with_sources`)
    /// for a user's file to compile; one without runs as built, and says
    /// why through [`UserQml::on_fault`].
    pub fn user_qml(&mut self, pack: MapSource, config: UserQml) {
        let user = UserShared::begin(self.engine, pack, config, Arc::clone(&self.user.wake));
        self.user.user = Some(user);
    }

    /// The compiler, linked into this program, as what reads the user's
    /// files ([`user_qml`](Self::user_qml)). `oracle` gives what knows the
    /// types the program registers; it is called when the user first has
    /// a file. Call it before `user_qml`.
    #[cfg(feature = "user-qml")]
    pub fn link_user_compiler<O>(&mut self, oracle: impl Fn(&Engine) -> O + 'static)
    where
        O: ljos_dev::TypeOracle + Clone + Send + 'static,
        ljos_dev::Reloader<O>: Send,
    {
        ljos_dev::install_layer(self.engine, oracle);
    }

    /// Runs on the UI thread for what the user's files brought: a save
    /// that was applied, one that failed, a fault that went away.
    #[cfg(feature = "user-qml")]
    pub fn on_user_report(&mut self, f: impl FnMut(&ljos_dev::Report) + 'static) {
        self.user.on_report = Some(Box::new(f));
    }
}

impl UserShared {
    fn begin(engine: &Engine, pack: MapSource, mut config: UserQml, wake: WakeHook) -> Rc<Self> {
        let user = Rc::new(Self {
            phase: RefCell::new(Phase::Off),
            root: Cell::new(None),
            slot: RefCell::new(Weak::new()),
            #[cfg(feature = "user-qml")]
            on_report: RefCell::new(None),
        });
        let layer = match UserLayers::of(engine).get() {
            // Linked: as the program always did.
            Some(layer) => Some(Ok(layer)),
            // The set's compiler, at the start only for a file that is
            // there now: the root is made of it.
            None if has_user_file(config.path(), config.reads_theme()) => Some(compiler(engine)),
            None => None,
        };
        let phase = match layer {
            Some(Ok(layer)) => Phase::Running(layer.start(
                engine,
                UserStart {
                    pack,
                    config,
                    wake,
                    late: None,
                },
            )),
            Some(Err(why)) => {
                config.tell(engine, &fault(why));
                engine.set_component_source(pack);
                Phase::Off
            }
            None => Phase::Waiting(Box::new(Waiting::begin(engine, &user, pack, config, wake))),
        };
        *user.phase.borrow_mut() = phase;
        user
    }

    /// Brings the compiler and hands it the user's files, which come in
    /// over what runs as a save does. True once its layer reads them.
    /// False when it cannot be had (why is told once), or while the
    /// files are busy elsewhere: something the layer itself runs brought
    /// this here.
    fn start(&self, engine: &Engine) -> bool {
        let Ok(mut phase) = self.phase.try_borrow_mut() else {
            return false;
        };
        let waiting = match std::mem::replace(&mut *phase, Phase::Off) {
            Phase::Waiting(waiting) => waiting,
            running @ Phase::Running(_) => {
                *phase = running;
                return true;
            }
            Phase::Off => return false,
        };
        // The watch goes with it: the layer keeps its own.
        let Waiting {
            pack,
            mut config,
            slot,
            wake,
            refusals,
            mut serving,
            ..
        } = *waiting;
        refusals.tell(engine, &mut config);
        match compiler(engine) {
            Ok(layer) => {
                // Before it starts: it serves the asks itself, and what
                // it serves stays.
                serving.hand_off();
                let mut run = layer.start(
                    engine,
                    UserStart {
                        pack,
                        config,
                        wake,
                        late: Some(slot),
                    },
                );
                if let Some(root) = self.root.get() {
                    run.set_root(root);
                }
                #[cfg(feature = "user-qml")]
                self.give_reports(&mut *run);
                *phase = Phase::Running(run);
                true
            }
            Err(why) => {
                // The slot keeps the application's files: what runs stays.
                config.tell(engine, &fault(why));
                if config.reads() {
                    // Nothing reads the files from here on. The ask that
                    // brought this (taken, or still waiting) is answered
                    // as one that failed, which lets its loaders go; a
                    // later one is answered at once, as where no host
                    // reads, and its loader tries its source again.
                    drop(serving);
                    Rereads::of(engine).answered(engine, Reread::Failed);
                }
                false
            }
        }
    }

    /// The application's handler of reports, to the run of the linked
    /// compiler: the only one whose reports this program can read.
    #[cfg(feature = "user-qml")]
    fn give_reports(&self, run: &mut dyn UserRun) {
        let Some(run) = run.as_any_mut().downcast_mut::<ljos_dev::LayerRun>() else {
            return;
        };
        if let Some(f) = self.on_report.borrow_mut().take() {
            run.set_on_report(Some(f));
        }
    }

    fn pump(&self, engine: &Engine, clock: &dyn Clock, host: &mut dyn ReloadHost) {
        if let Some(asked) = self.look(engine)
            && self.start(engine)
            && asked
            && let Phase::Running(run) = &mut *self.phase.borrow_mut()
        {
            // The layer answers the ask that brought it.
            run.read_again(engine);
        }
        let Ok(mut phase) = self.phase.try_borrow_mut() else {
            return;
        };
        if let Phase::Running(run) = &mut *phase {
            run.pump(engine, clock, host);
        }
    }

    /// While waiting: whether the user now has a file, after the watch
    /// woke or the files were asked to be read again (Some, with whether
    /// they were asked). An ask that finds none is answered: the files
    /// are as they were.
    fn look(&self, engine: &Engine) -> Option<bool> {
        let mut phase = self.phase.try_borrow_mut().ok()?;
        let Phase::Waiting(waiting) = &mut *phase else {
            return None;
        };
        let Waiting {
            refusals, config, ..
        } = &mut **waiting;
        refusals.tell(engine, config);
        let asked = waiting.config.reads() && Rereads::of(engine).take_asked();
        let woke = waiting.woke.swap(false, Ordering::AcqRel);
        if !asked && !woke {
            return None;
        }
        if woke {
            waiting.rearm(engine);
        }
        let found = has_user_file(waiting.config.path(), waiting.config.reads_theme());
        // Out of the borrow: the answer runs the application's handlers.
        drop(phase);
        if found {
            return Some(asked);
        }
        if asked {
            Rereads::of(engine).answered(engine, Reread::Unchanged);
        }
        None
    }

    /// Reads the files again as asked: the compiler comes for a first
    /// file, and an ask that finds none changes nothing.
    fn read_again(&self, engine: &Engine) {
        let waiting = matches!(&*self.phase.borrow(), Phase::Waiting(_));
        if waiting {
            let found = match &*self.phase.borrow() {
                Phase::Waiting(w) => has_user_file(w.config.path(), w.config.reads_theme()),
                _ => false,
            };
            if !found || !self.start(engine) {
                return;
            }
        }
        if let Ok(mut phase) = self.phase.try_borrow_mut()
            && let Phase::Running(run) = &mut *phase
        {
            run.read_again(engine);
        }
    }

    /// The roots the application put in its window in place of the one
    /// shown: each `(old, new)` shown, in turn, `last` shown in the end,
    /// and `gone` destroyed. A root a reload would replace that went is
    /// followed to what took its place, else a reload would replace a
    /// root that is no more, and leave the one shown.
    fn roots_swapped(&self, last: ObjectId, shown: &[(ObjectId, ObjectId)], gone: &[ObjectId]) {
        let Ok(mut phase) = self.phase.try_borrow_mut() else {
            return;
        };
        let root = match &*phase {
            Phase::Running(run) => run.root(),
            Phase::Waiting(_) | Phase::Off => self.root.get(),
        };
        let Some(root) = root else {
            return;
        };
        let now = standing(root, last, shown, gone);
        if now == root {
            return;
        }
        self.root.set(Some(now));
        if let Phase::Running(run) = &mut *phase {
            run.set_root(now);
        }
    }

    fn reloads(&self) -> u64 {
        match &*self.phase.borrow() {
            Phase::Running(run) => run.reloads(),
            Phase::Waiting(_) | Phase::Off => 0,
        }
    }

    fn is_active(&self) -> bool {
        matches!(&*self.phase.borrow(), Phase::Running(run) if run.is_active())
    }
}

impl Waiting {
    fn begin(
        engine: &Engine,
        user: &Rc<UserShared>,
        pack: MapSource,
        config: UserQml,
        wake: WakeHook,
    ) -> Self {
        // From the root, as the address of a file in one is.
        let loads: Rc<[PathBuf]> = config
            .loads_from_dirs()
            .iter()
            .map(|d| std::path::absolute(d).unwrap_or_else(|_| d.clone()))
            .collect();
        let refusals = Rc::new(Refusals {
            queued: RefCell::new(Vec::new()),
            told: RefCell::new(HashSet::new()),
            wake: Arc::clone(&wake),
        });
        // The engine's source stays the slot from now on: the compiler's
        // source goes into it, and what the engine loaded is kept.
        let slot = SourceSlot::new(WaitingSource {
            pack: pack.clone(),
            loads,
            user_root: std::path::absolute(config.path())
                .unwrap_or_else(|_| config.path().to_owned()),
            refusals: Rc::clone(&refusals),
            user: Rc::downgrade(user),
            engine: engine.downgrade(),
        });
        *user.slot.borrow_mut() = Rc::downgrade(&slot);
        engine.set_component_source(SlotSource(Rc::clone(&slot)));
        // What a reload carries over is tracked from before the root is
        // made, as the linked compiler's session does, whether or not the
        // files are read again: a script's text or a file from a
        // directory the application loads from brings the compiler later
        // in any program that waits, and the user's files then come in
        // as a reload of what runs.
        ljos_quick::reload_state::prepare(engine);
        let serving = if config.reads() {
            // Asks are taken only where the files are read again.
            let rereads = Rereads::of(engine);
            rereads.serve(Arc::clone(&wake));
            Serving(Some(rereads))
        } else {
            Serving(None)
        };
        // DECISION: a text compiled while the program runs
        // (`Qt.createQmlObject`) brings the compiler too, though the user
        // has no file yet: it is the only thing that compiles one.
        engine.set_component_text_compiler(Some(waiting_texts(
            Rc::downgrade(user),
            engine.downgrade(),
        )));
        let mut waiting = Self {
            pack,
            config,
            slot,
            wake,
            watch: None,
            woke: Arc::new(AtomicBool::new(false)),
            refusals,
            serving,
        };
        waiting.rearm(engine);
        waiting
    }

    /// Puts the one watch where it has to be: on the directory, or on the
    /// nearest one above it that is there.
    fn rearm(&mut self, engine: &Engine) {
        if !self.config.watches() {
            return;
        }
        let path = self.config.path();
        let root = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        // A directory made on the way down moves the watch nearer.
        let Some(target) = root.ancestors().find(|p| p.is_dir()).map(Path::to_owned) else {
            return;
        };
        if self
            .watch
            .as_ref()
            .is_some_and(|w| w.target == target && !w.gone.load(Ordering::Acquire))
        {
            return;
        }
        let on_dir = target == root;
        let below = root.clone();
        let gone = Arc::new(AtomicBool::new(false));
        let lost = Arc::clone(&gone);
        let woke = Arc::clone(&self.woke);
        let wake = Arc::clone(&self.wake);
        let watched = target.clone();
        let made = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if left(&event, &watched) {
                // Before the wake, so that the wake finds it.
                lost.store(true, Ordering::Release);
            }
            if wakes(&event, &below) {
                woke.store(true, Ordering::Release);
                wake();
            }
        })
        .and_then(|mut fs| {
            let mode = if on_dir {
                // A file may be made in a directory made after the watch.
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            fs.watch(&target, mode)?;
            Ok(fs)
        });
        match made {
            Ok(fs) => {
                // What came between the look for the target and the watch
                // is seen by neither: a directory made on the way down, a
                // first file written in it.
                let missed = missed(&root, &target, on_dir, self.config.reads_theme());
                self.watch = Some(FirstFileWatch {
                    _fs: fs,
                    target,
                    gone,
                });
                if missed {
                    self.woke.store(true, Ordering::Release);
                    (self.wake)();
                }
            }
            Err(e) => {
                let why = format!("cannot watch {}: {e}", target.display());
                self.config.tell(engine, &fault(why));
            }
        }
    }
}

/// What stands for `root` after swaps of roots: `root` while it lasts,
/// else the root that took its place (`shown`, each `(old, new)` in
/// turn), else `last`, the root shown in the end. A root the swaps
/// destroyed without one in its place (the window of one that stood for
/// it) gives way to what the window shows.
fn standing(
    root: ObjectId,
    last: ObjectId,
    shown: &[(ObjectId, ObjectId)],
    gone: &[ObjectId],
) -> ObjectId {
    let mut at = root;
    // Each swap is followed once at most.
    for _ in 0..=shown.len() {
        if !gone.contains(&at) {
            return at;
        }
        match shown.iter().find(|(old, _)| *old == at) {
            Some(&(_, new)) => at = new,
            None => return last,
        }
    }
    last
}

/// Whether a watch put on `target` for the user's directory `root` came
/// too late: the directory nearer it is there now, or (on the directory
/// itself) a first file is.
fn missed(root: &Path, target: &Path, on_dir: bool, theme: bool) -> bool {
    root.ancestors().find(|p| p.is_dir()) != Some(target) || (on_dir && has_user_file(root, theme))
}

/// The engine's layer that reads a user's files: the program's own, or
/// the one the set's `compiler` module installs as it loads.
fn compiler(engine: &Engine) -> Result<Rc<dyn UserLayer>, String> {
    let layers = UserLayers::of(engine);
    if let Some(layer) = layers.get() {
        return Ok(layer);
    }
    match engine.load_capability(COMPILER_CAPABILITY) {
        Ok(true) => layers.get().ok_or_else(|| {
            format!(
                "the user's files are not read: the `{COMPILER_CAPABILITY}` module loaded and \
                 installed no layer"
            )
        }),
        Ok(false) => Err(format!(
            "the user's files are not read: this program links no QML compiler, and its set \
             has no `{COMPILER_CAPABILITY}` module"
        )),
        Err(e) => Err(format!("the user's files are not read: {e}")),
    }
}

fn fault(message: String) -> ReloadFault {
    ReloadFault {
        file: String::new(),
        line: 0,
        column: 0,
        message,
    }
}

/// The texts' compiler while the compiler is not there: the first text
/// brings it, and is compiled by what it installs.
fn waiting_texts(user: Weak<UserShared>, engine: WeakEngine) -> ComponentTextCompiler {
    // Its own address, only compared: a layer that starts and leaves
    // this one in place would have it call itself for ever.
    let me = Rc::new(Cell::new(std::ptr::null::<()>()));
    let this = Rc::clone(&me);
    let compiler: ComponentTextCompiler = Rc::new(move |text: ComponentText<'_>| {
        let unloaded = |message: String| {
            vec![ComponentTextError {
                line: 0,
                column: 0,
                message,
            }]
        };
        let engine = engine
            .upgrade()
            .ok_or_else(|| unloaded("the application has stopped".to_owned()))?;
        let user = user
            .upgrade()
            .ok_or_else(|| unloaded("the user's files are closed".to_owned()))?;
        if !user.start(&engine) {
            return Err(unloaded(format!(
                "no QML compiler: the program links none, and no `{COMPILER_CAPABILITY}` module \
                 could be loaded"
            )));
        }
        // The layer put its own in place of this one as it started.
        let compile = engine
            .component_text_compiler()
            .filter(|c| !std::ptr::addr_eq(Rc::as_ptr(c), this.get()))
            .ok_or_else(|| unloaded("the compiler installed no texts' compiler".to_owned()))?;
        compile(text)
    });
    me.set(Rc::as_ptr(&compiler).cast::<()>());
    compiler
}

/// The application's files while the compiler is not there. A file the
/// application loads from one of its directories (`UserQml::loads_from`)
/// brings it: that file is compiled, and the pack has none.
struct WaitingSource {
    pack: MapSource,
    /// [`UserQml::loads_from_dirs`], absolute.
    loads: Rc<[PathBuf]>,
    /// The user's directory, absolute.
    user_root: PathBuf,
    refusals: Rc<Refusals>,
    user: Weak<UserShared>,
    engine: WeakEngine,
}

impl WaitingSource {
    /// The compiler's source, once `key` (at `url`, when the engine
    /// said) brought it: a file the pack lacks, under a directory the
    /// application loads from.
    fn started(&self, key: &str, url: Option<&str>) -> Option<SlotSource> {
        if self.loads.is_empty() || self.pack.contains(key) {
            return None;
        }
        let path = match url {
            Some(url) => ljos_engine::url_path(url)?,
            None => ljos_engine::url_path(&self.pack.url(key))?,
        };
        if !self.loads.iter().any(|dir| path.starts_with(dir)) {
            return None;
        }
        let user = self.user.upgrade()?;
        let engine = self.engine.upgrade()?;
        if !user.start(&engine) {
            return None;
        }
        let slot = user.slot.borrow().upgrade()?;
        Some(SlotSource(slot))
    }

    /// Why the file `key` is not loaded when the pack lacks it: a file on
    /// the disk that is neither under the user's directory nor under one
    /// the application loads from is refused, as the compiler's layer
    /// refuses it. Else the engine finds nothing, and says so.
    fn missing(&self, key: &str) -> Option<String> {
        if self.pack.contains(key) {
            return None;
        }
        let url = self.pack.url(key);
        let path = ljos_engine::url_path(&url)?;
        if !self.outside(&path) || !path.is_file() {
            return None;
        }
        self.refusals.refuse(&url);
        Some(REFUSED_WHY.to_owned())
    }

    fn outside(&self, path: &Path) -> bool {
        !path.starts_with(&self.user_root) && !self.loads.iter().any(|dir| path.starts_with(dir))
    }
}

/// Why a refused address is not loaded, after it, as the compiler's layer
/// says it. It does not end in "No such file", which would have the
/// engine read the file from the disk.
const REFUSED_WHY: &str = "refused: not a file of the application or of its user's directory";

impl ComponentSource for WaitingSource {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        match self.started(key, None) {
            Some(source) => source.load(key),
            None => self.pack.load(key),
        }
    }

    fn contains(&self, key: &str) -> bool {
        match self.started(key, None) {
            Some(source) => source.contains(key),
            None => self.pack.contains(key),
        }
    }

    fn failure(&self, key: &str) -> Option<String> {
        match self.started(key, None) {
            Some(source) => source.failure(key),
            None => self.pack.failure(key).or_else(|| self.missing(key)),
        }
    }

    fn url(&self, key: &str) -> String {
        self.pack.url(key)
    }

    fn key(&self, url: &str) -> String {
        self.pack.key(url)
    }

    fn bytecode(&self, key: &str) -> Option<Bytecode> {
        self.pack.bytecode(key)
    }

    fn on_disk(&self, key: &str, url: &str) -> OnDisk {
        if let Some(source) = self.started(key, Some(url)) {
            return source.on_disk(key, url);
        }
        // Nothing is read from the disk, as once the compiler is there:
        // the engine would compile what it read with the texts' compiler,
        // which brings the compiler for it. A user's file comes through
        // the compiler's layer, and a file of a directory the application
        // loads from through `started`.
        match self.pack.on_disk(key, url) {
            OnDisk::Read(path) => {
                if self.outside(&path) && path.is_file() {
                    self.refusals.refuse(url);
                }
                OnDisk::Missing(path)
            }
            other => other,
        }
    }

    fn refuse_step_up(&self, base: &str, rel: &str) -> Option<String> {
        self.pack.refuse_step_up(base, rel)
    }
}

/// How many directories the look for a first file walks, as the
/// compiler's own walk of the directory stops.
const MAX_DIRS: usize = 4096;

/// Whether the directory has a file of the user's in it, as the
/// compiler's layer finds them: only names are read. It may say yes to a
/// file the layer then hides (one a module stands for): the compiler is
/// loaded, and waits for the next.
fn has_user_file(dir: &Path, theme: bool) -> bool {
    let mut stack = vec![dir.to_owned()];
    let mut dirs = 0;
    while let Some(at) = stack.pop() {
        dirs += 1;
        if dirs > MAX_DIRS {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&at) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !skipped_dir(name) {
                    stack.push(entry.path());
                }
                continue;
            }
            if !name.starts_with('.') && is_user_file(name, theme) {
                return true;
            }
        }
    }
    false
}

/// What the compiler's walk of a tree of files does not enter
/// (`ljos_compiler::skipped_dir`, which this program does not link).
fn skipped_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(name, "target" | "node_modules" | "build")
        || name.starts_with("build-")
        || name.starts_with("cmake-build")
}

/// Whether `name` is a file a user may change an application with, as
/// the compiler's layer reads them: QML or Ljós, a script, and the
/// directory's theme while that is read.
fn is_user_file(name: &str, theme: bool) -> bool {
    ljos_ir::files::split(name).is_some()
        || name.ends_with(".js")
        || name.ends_with(".mjs")
        || name.ends_with(".lts")
        || (name.ends_with(".ts") && !name.ends_with(".d.ts"))
        || (theme && name == "theme.json")
}

/// Whether what the watch saw removed or moved away what it watches, or
/// broke the watch.
fn left(event: &notify::Result<notify::Event>, watched: &Path) -> bool {
    match event {
        Ok(event) => {
            matches!(
                event.kind,
                notify::EventKind::Remove(_)
                    | notify::EventKind::Modify(notify::event::ModifyKind::Name(_))
            ) && event.paths.iter().any(|p| p == watched)
        }
        Err(_) => true,
    }
}

/// Whether what the watch saw is worth a look for the user's first file
/// in the directory `below`.
fn wakes(event: &notify::Result<notify::Event>, below: &Path) -> bool {
    let Ok(event) = event else {
        return true;
    };
    // The kernel dropped events: what they were is not known.
    if event.need_rescan() {
        return true;
    }
    match event.kind {
        notify::EventKind::Access(notify::event::AccessKind::Close(
            notify::event::AccessMode::Write,
        )) => {}
        // Reading is no change, and each look lists the directory: a wake
        // for a read would wake it again for ever.
        notify::EventKind::Access(_) => return false,
        _ => {}
    }
    // Above the directory, only what makes it (or a directory on the way
    // to it) counts.
    event
        .paths
        .iter()
        .any(|p| p.starts_with(below) || below.starts_with(p))
}

/// Where a reload of the user's files shows a new root.
struct ViewHost<'a> {
    view: &'a mut LjosView,
}

impl ReloadHost for ViewHost<'_> {
    fn window(&self) -> Option<ObjectId> {
        self.view.scene().root()
    }

    fn show(&mut self, engine: &Engine, _: Option<ObjectId>, new: ObjectId) {
        crate::roots::show_root(self.view, engine, new);
    }
}

impl<M> ShellApp<M> {
    /// The roots [`swap_roots`](Self::swap_roots) swapped, for the user's
    /// files.
    pub(crate) fn user_roots_swapped(
        &self,
        last: ObjectId,
        shown: &[(ObjectId, ObjectId)],
        gone: &[ObjectId],
    ) {
        if let Some(User { shared }) = &self.user {
            shared.roots_swapped(last, shown, gone);
        }
    }

    /// How many saves of the user's files were applied; None without a
    /// user's directory.
    pub fn user_reloads(&self) -> Option<u64> {
        self.user.as_ref().map(|u| u.shared.reloads())
    }

    /// Whether the user's files are compiled and run (not only the
    /// application's).
    pub fn user_files_active(&self) -> bool {
        self.user.as_ref().is_some_and(|u| u.shared.is_active())
    }

    /// Reads the user's files again and applies what changed, as a save
    /// the watch saw is applied: for a save it did not see, or none is
    /// kept (`UserQml::watch`). In a program that links the compiler,
    /// what came of it is reported at a later frame
    /// (`Setup::on_user_report`), with `Report::Unchanged` when the files
    /// are as they were. A program waiting for the set's compiler loads it
    /// for a first file, and does nothing without one. False without a
    /// user's directory. QML asks the same with a `ShellLoader`'s
    /// `reload()`, and code that holds only the engine with
    /// `ljos_quick::Rereads::of(engine).ask()`.
    pub fn read_user_files_again(&mut self) -> bool {
        let Self { view, user, .. } = self;
        let Some(User { shared }) = user else {
            return false;
        };
        let engine = Rc::clone(view.engine());
        shared.read_again(&engine);
        true
    }

    pub(crate) fn pump_user(&mut self) {
        let Self { view, user, .. } = self;
        let Some(User { shared }) = user else {
            return;
        };
        view.without_wake(|view| {
            let engine = Rc::clone(view.engine());
            let clock = Arc::clone(view.clock());
            let mut host = ViewHost { view };
            shared.pump(&engine, &*clock, &mut host);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::mpsc::{Receiver, channel};

    use ljos_runtime::SystemClock;

    /// Long enough for the compiler's thread to read a directory of a
    /// file.
    #[cfg(feature = "user-qml")]
    const PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);

    fn engine() -> Engine {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        engine
    }

    fn compiled(files: &[(&str, &str)]) -> MapSource {
        use ljos_compiler::{Project, compile_file};
        let mut project = Project::new(ljos_front::QtTypeOracle);
        for (key, text) in files {
            project.add(key, *text);
        }
        let mut pack = MapSource::new();
        for (key, _) in files {
            let c = compile_file(&project, key).unwrap_or_else(|d| panic!("{key}: {d:?}"));
            assert!(!c.has_errors(), "{key}: {:?}", c.diagnostics);
            pack.insert(*key, c.file);
        }
        pack
    }

    fn find(engine: &Engine, root: ObjectId, name: &str) -> ObjectId {
        let mut stack = vec![root];
        while let Some(o) = stack.pop() {
            if engine.read_by_name(o, "objectName").to_js_string().as_str() == name {
                return o;
            }
            stack.extend(engine.children(o));
        }
        panic!("no {name}");
    }

    fn wake() -> (WakeHook, Receiver<()>) {
        let (tx, woke) = channel();
        let wake: WakeHook = Arc::new(move || {
            let _ = tx.send(());
        });
        (wake, woke)
    }

    /// The roots a reload shows.
    #[derive(Default)]
    struct Shown(Vec<ObjectId>);

    impl ReloadHost for Shown {
        fn window(&self) -> Option<ObjectId> {
            None
        }

        fn show(&mut self, _: &Engine, _: Option<ObjectId>, new: ObjectId) {
            self.0.push(new);
        }
    }

    const LOADS: &str = "import QtQuick\nimport Ljos.Blocks\nItem {\n    ShellLoader { \
                         objectName: \"loader\"; fallback: \"Light\" }\n}\n";
    const LIGHT: &str = "import QtQuick\nItem { objectName: \"light\" }\n";
    /// The user's file: a root of another type than the application's
    /// is made anew, and shown.
    const USERS: &str = "import QtQuick\nRectangle { objectName: \"users\" }\n";

    #[test]
    fn an_ask_that_finds_a_first_file_no_compiler_can_read_is_answered_failed_and_lets_its_loader_go()
     {
        let dir = tempfile::tempdir().expect("a directory");
        let engine = engine();
        let told = Rc::new(RefCell::new(Vec::new()));
        let config = UserQml::dir(dir.path())
            .watch(false)
            .reads_when_asked(true)
            .on_fault({
                let told = Rc::clone(&told);
                move |f| told.borrow_mut().push(f.message.clone())
            });
        let (wake, _woke) = wake();
        // No compiler is linked, and the test's program is in no set.
        let user = UserShared::begin(
            &engine,
            compiled(&[("Main", LOADS), ("Light", LIGHT)]),
            config,
            wake,
        );
        assert!(matches!(&*user.phase.borrow(), Phase::Waiting(_)));
        let root = engine
            .create_from_url("Main", None, Vec::new())
            .expect("the application's root");
        let loader = find(&engine, root, "loader");
        std::fs::write(dir.path().join("Main.qml"), USERS).expect("written");
        engine
            .invoke_by_name(loader, "reload", &[])
            .expect("reload()");
        let rereads = Rereads::of(&engine);
        assert_eq!(rereads.waiting(), 1, "the loader waits for the answer");

        user.pump(&engine, &SystemClock::new(), &mut Shown::default());

        assert!(matches!(&*user.phase.borrow(), Phase::Off));
        assert_eq!(
            told.borrow().len(),
            1,
            "why is told once: {:?}",
            told.borrow()
        );
        assert!(
            told.borrow()[0].contains("no QML compiler"),
            "{:?}",
            told.borrow()
        );
        assert_eq!(rereads.waiting(), 0, "the loader that asked is let go");
        assert!(!rereads.is_asked());
        assert!(
            !rereads.ask(),
            "nothing reads the files: a later ask is answered at once"
        );
        let _ = engine.take_log();
    }

    /// A compiler's layer that compiles nothing: what each start was,
    /// and the root it was given.
    #[derive(Default)]
    struct Layer {
        starts: Rc<Cell<u32>>,
        root: Rc<Cell<Option<ObjectId>>>,
    }

    struct Run {
        root: Rc<Cell<Option<ObjectId>>>,
    }

    impl UserLayer for Layer {
        fn start(&self, _: &Engine, _: UserStart) -> Box<dyn UserRun> {
            self.starts.set(self.starts.get() + 1);
            Box::new(Run {
                root: Rc::clone(&self.root),
            })
        }
    }

    impl UserRun for Run {
        fn pump(&mut self, _: &Engine, _: &dyn Clock, _: &mut dyn ReloadHost) {}

        fn set_root(&mut self, root: ObjectId) {
            self.root.set(Some(root));
        }

        fn root(&self) -> Option<ObjectId> {
            self.root.get()
        }

        fn read_again(&mut self, _: &Engine) {}

        fn reloads(&self) -> u64 {
            0
        }

        fn is_active(&self) -> bool {
            false
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    type Told = Rc<RefCell<Vec<(String, String)>>>;

    fn telling(config: UserQml) -> (UserQml, Told) {
        let told = Told::default();
        let config = config.on_fault({
            let told = Rc::clone(&told);
            move |f| told.borrow_mut().push((f.file.clone(), f.message.clone()))
        });
        (config, told)
    }

    #[test]
    fn a_file_outside_the_application_and_its_users_directory_is_refused_while_waiting() {
        let root = tempfile::tempdir().expect("a directory");
        let (users, plugins) = (root.path().join("user"), root.path().join("plugins"));
        std::fs::create_dir_all(&users).expect("made");
        std::fs::create_dir_all(&plugins).expect("made");
        let elsewhere = root.path().join("Elsewhere.qml");
        std::fs::write(&elsewhere, LIGHT).expect("written");
        let engine = engine();
        let (config, told) = telling(UserQml::dir(&users).watch(false).loads_from(&plugins));
        let (wake, _woke) = wake();
        let user = UserShared::begin(&engine, compiled(&[("Main", LIGHT)]), config, wake);
        assert!(matches!(&*user.phase.borrow(), Phase::Waiting(_)));
        // A compiler a set's module installed: a file read from the disk
        // would be compiled by it.
        let layer = Rc::new(Layer::default());
        UserLayers::of(&engine).install(Rc::clone(&layer) as Rc<dyn UserLayer>);

        let url = ljos_engine::file_url(&elsewhere);
        for _ in 0..2 {
            let made = engine.create_from_url(&url, None, Vec::new());
            let why = made.expect_err("refused").to_string();
            assert!(why.contains("refused"), "{why}");
            user.pump(&engine, &SystemClock::new(), &mut Shown::default());
        }

        assert_eq!(layer.starts.get(), 0, "the compiler was not brought");
        assert!(matches!(&*user.phase.borrow(), Phase::Waiting(_)));
        let told = told.borrow();
        assert_eq!(told.len(), 1, "told once: {told:?}");
        assert_eq!(told[0].0, url);
        assert!(
            told[0].1.starts_with("refused: ") && told[0].1.contains("Elsewhere.qml"),
            "{told:?}"
        );
        let _ = engine.take_log();
    }

    #[test]
    fn a_waiting_program_dropped_stops_serving_asks_and_one_that_starts_hands_them_on() {
        let dir = tempfile::tempdir().expect("a directory");
        let config = || UserQml::dir(dir.path()).watch(false).reads_when_asked(true);
        let pack = || compiled(&[("Main", LIGHT)]);

        let engine = engine();
        let user = UserShared::begin(&engine, pack(), config(), wake().0);
        let rereads = Rereads::of(&engine);
        assert!(rereads.is_served());
        drop(user);
        assert!(!rereads.is_served(), "an ask is answered at once");

        let engine = self::engine();
        let user = UserShared::begin(&engine, pack(), config(), wake().0);
        UserLayers::of(&engine).install(Rc::new(Layer::default()));
        assert!(user.start(&engine));
        let rereads = Rereads::of(&engine);
        assert!(rereads.is_served(), "the layer serves them");
        drop(user);
        assert!(rereads.is_served(), "they are the layer's");
    }

    #[test]
    fn a_compiler_that_leaves_the_waiting_texts_compiler_in_place_is_told_not_called_again() {
        let dir = tempfile::tempdir().expect("a directory");
        let engine = engine();
        let user = UserShared::begin(
            &engine,
            compiled(&[("Main", LIGHT)]),
            UserQml::dir(dir.path()).watch(false),
            wake().0,
        );
        let layer = Rc::new(Layer::default());
        UserLayers::of(&engine).install(Rc::clone(&layer) as Rc<dyn UserLayer>);
        let compile = engine
            .component_text_compiler()
            .expect("the waiting program's texts' compiler");
        let errors = compile(ComponentText {
            key: "Main",
            url: "Main.qml",
            text: LIGHT,
        })
        .expect_err("nothing compiles it");
        assert!(
            errors[0].message.contains("installed no texts' compiler"),
            "{errors:?}"
        );
        assert_eq!(layer.starts.get(), 1);
        assert!(matches!(&*user.phase.borrow(), Phase::Running(_)));
    }

    #[test]
    fn a_watch_put_after_the_directory_or_its_first_file_came_looks_again() {
        let root = tempfile::tempdir().expect("a directory");
        let users = root.path().join("a/user");
        assert!(!missed(&users, root.path(), false, false), "nothing came");
        std::fs::create_dir_all(&users).expect("made");
        assert!(
            missed(&users, root.path(), false, false),
            "the directory came: the watch goes on it"
        );
        assert!(!missed(&users, &users, true, false), "it is empty");
        std::fs::write(users.join("Main.qml"), USERS).expect("written");
        assert!(missed(&users, &users, true, false), "its first file came");
    }

    #[test]
    fn a_root_put_in_place_of_the_one_a_reload_replaces_is_what_it_replaces_from_then() {
        let dir = tempfile::tempdir().expect("a directory");
        let engine = engine();
        let layer = Rc::new(Layer::default());
        UserLayers::of(&engine).install(Rc::clone(&layer) as Rc<dyn UserLayer>);
        let user = UserShared::begin(
            &engine,
            compiled(&[("Main", LIGHT)]),
            UserQml::dir(dir.path()).watch(false),
            wake().0,
        );
        // What a layer started before the root is made does.
        engine.set_component_source(compiled(&[("Main", LIGHT)]));
        let made = || {
            engine
                .create_from_url("Main", None, Vec::new())
                .expect("a root")
        };
        let (first, second) = (made(), made());
        if let Phase::Running(run) = &mut *user.phase.borrow_mut() {
            run.set_root(first);
        }
        let swaps = ljos_quick::roots::RootSwaps::of(&engine);
        swaps.shows(&engine, None, first);
        ljos_quick::roots::replace_root(&engine, first, second).expect("asked");
        let mut shown = Vec::new();
        let (last, gone) = swaps.swap_in(&engine, first, &mut |old, new| {
            shown.push((old, new));
            true
        });
        assert_eq!(last, second);
        assert!(gone.contains(&first), "{gone:?}");

        user.roots_swapped(last, &shown, &gone);

        assert_eq!(layer.root.get(), Some(second));
        assert_eq!(user.root.get(), Some(second));
        // One that lasts stays, and one gone with nothing in its place
        // gives way to what is shown.
        assert_eq!(standing(second, first, &[], &[]), second);
        assert_eq!(standing(first, second, &[], &[first]), second);
        let _ = engine.take_log();
    }

    #[cfg(feature = "user-qml")]
    fn with_sources(pack: MapSource) -> MapSource {
        let sources = ljos_compiler::sources::PackSources {
            files: Default::default(),
            style: None,
        };
        let bytes = pack
            .to_pack_with_trailer(&sources.encode(true))
            .expect("packed");
        MapSource::from_pack(&bytes).expect("unpacked")
    }

    #[cfg(feature = "user-qml")]
    #[test]
    fn a_text_brings_the_compiler_where_files_are_not_read_again_and_the_users_first_file_shows() {
        let dir = tempfile::tempdir().expect("a directory");
        let engine = engine();
        let told = Rc::new(RefCell::new(Vec::new()));
        let config = UserQml::dir(dir.path())
            .watch(false)
            .reads_when_asked(false)
            .on_fault({
                let told = Rc::clone(&told);
                move |f| told.borrow_mut().push(f.message.clone())
            });
        assert!(!config.reads());
        let (wake, woke) = wake();
        let user = UserShared::begin(
            &engine,
            with_sources(compiled(&[(
                "Main",
                "import QtQuick\nItem { objectName: \"app\" }\n",
            )])),
            config,
            wake,
        );
        assert!(matches!(&*user.phase.borrow(), Phase::Waiting(_)));
        let root = engine
            .create_from_url("Main", None, Vec::new())
            .expect("the application's root");
        user.root.set(Some(root));
        std::fs::write(dir.path().join("Main.qml"), USERS).expect("written");
        // What the set's module does as it loads.
        ljos_dev::install_layer(&engine, |_| ljos_dev::QtTypeOracle);

        let compile = engine
            .component_text_compiler()
            .expect("the waiting program's texts' compiler");
        compile(ComponentText {
            key: "Main",
            url: "Main.qml",
            text: "import QtQuick\nItem {}\n",
        })
        .expect("the text compiles");
        assert!(matches!(&*user.phase.borrow(), Phase::Running(_)));

        let clock = SystemClock::new();
        let mut shown = Shown::default();
        loop {
            user.pump(&engine, &clock, &mut shown);
            if !shown.0.is_empty() || !told.borrow().is_empty() {
                break;
            }
            woke.recv_timeout(PATIENCE)
                .expect("the user's first file is applied");
        }
        assert_eq!(*told.borrow(), Vec::<String>::new(), "no fault");
        let users: Vec<_> = shown
            .0
            .iter()
            .map(|&o| {
                engine
                    .read_by_name(o, "objectName")
                    .to_js_string()
                    .to_string()
            })
            .collect();
        assert_eq!(users, ["users"]);
        let faults: Vec<_> = engine
            .take_log()
            .into_iter()
            .filter(|e| e.level >= ljos_engine::LogLevel::Warning)
            .map(|e| e.message)
            .collect();
        assert!(
            !faults
                .iter()
                .any(|m| m.contains("NotTracking") || m.contains("tracked")),
            "{faults:?}"
        );
    }
}
