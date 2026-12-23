//! Dev hot reload in the shell (feature `dev`, ARCHITECTURE.md §12.1):
//! the QML files are compiled when the window opens, watched while it is
//! open, and every save is applied between two frames with the state of
//! the application kept. A change that cannot be applied leaves the
//! application as it was and is shown in an overlay until it is mended.
//!
//! This is the one place where the shell links the compiler, and so the
//! parser. A shipped application builds without the feature and links
//! neither (`tests/it/no_parser.rs`).

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ljos_dev::{
    Aliases, DevOptions, DevSession, Host, Overlay, QtTypeOracle, Reloader, Report, TypeOracle,
};
use ljos_egui::LjosView;
use ljos_engine::{Engine, ObjectId, Value};
use ljos_quick::Item;
use ljos_runtime::WakeHook;

use crate::{Setup, SetupError, ShellApp};

type ReportHandler = Box<dyn FnMut(&Report)>;

/// What `Setup` holds for the feature: how the watcher wakes the window,
/// and what [`Setup::watch`] made.
pub(crate) struct DevSetup {
    wake: WakeHook,
    /// Set by the watcher's wake, before it wakes the window.
    edited: Arc<AtomicBool>,
    /// The application's import path, as [`Setup::set_qml_dirs`] gave it.
    qml_dirs: Vec<PathBuf>,
    /// How the project is read.
    options: DevOptions,
    dev: Option<Dev>,
    on_report: Option<ReportHandler>,
}

impl DevSetup {
    pub(crate) fn new(wake: WakeHook) -> Self {
        let edited = Arc::new(AtomicBool::new(false));
        let wake: WakeHook = {
            let edited = Arc::clone(&edited);
            Arc::new(move || {
                edited.store(true, Ordering::Release);
                wake();
            })
        };
        Self {
            wake,
            edited,
            qml_dirs: Vec::new(),
            options: DevOptions::default(),
            dev: None,
            on_report: None,
        }
    }

    /// The watched application, when the setup closure asked for one.
    pub(crate) fn finish(self) -> Option<Dev> {
        let mut dev = self.dev?;
        dev.on_report = self.on_report;
        Some(dev)
    }
}

/// A watched application in a [`ShellApp`].
pub(crate) struct Dev {
    session: DevSession,
    /// Shown while the project has never compiled, so that there is a
    /// window to show why.
    placeholder: Option<ObjectId>,
    on_report: Option<ReportHandler>,
    /// Reloads applied in this pass, told once the frame that shows them
    /// is painted, with the time from the save to it.
    unshown: Vec<Report>,
    /// The watcher woke the window since [`ShellApp::take_edited`] last
    /// looked.
    edited: Arc<AtomicBool>,
}

impl Dev {
    /// The modules imported from a directory of the caller's choosing.
    #[cfg(feature = "mcp")]
    pub(crate) fn aliases(&self) -> &Aliases {
        self.session.aliases()
    }

    /// The compiler's warnings on what runs, when they changed.
    #[cfg(feature = "mcp")]
    pub(crate) fn take_warnings(&mut self) -> Option<&[ljos_dev::CompileFault]> {
        self.session.take_warnings()
    }
}

impl<M> Setup<'_, M> {
    /// Compiles the directory of `main` (the entry file, such as
    /// `ui/Main.qml`), makes its root and watches the directory: from
    /// here on a save is applied to the running application. Returns the
    /// root for the setup closure to return.
    ///
    /// A file that does not compile only matters when an object of it is
    /// made. An entry that cannot be made opens an empty window with the
    /// error overlay; the first save that compiles fills it.
    ///
    /// # Errors
    /// `main` is not a `.qml` file that can be read, or its directory
    /// cannot be watched.
    pub fn watch(&mut self, main: &Path) -> Result<ObjectId, SetupError> {
        self.watch_in(main, None)
    }

    /// As [`watch`](Self::watch), with the project in `project` when the
    /// entry is below it (`App/Main.qml` beside the modules it imports);
    /// None: the entry's directory. The whole project is watched.
    ///
    /// # Errors
    /// As [`watch`](Self::watch), and `main` is not under `project`.
    pub fn watch_in(
        &mut self,
        main: &Path,
        project: Option<&Path>,
    ) -> Result<ObjectId, SetupError> {
        self.watch_with(main, project, Vec::new(), QtTypeOracle)
    }

    /// As [`watch_in`](Self::watch_in), the root given `properties` as it
    /// is made and again each time a reload makes it, and the files
    /// compiled against `oracle`: one that knows the types the program
    /// registers on the engine, where it registers any.
    ///
    /// # Errors
    /// As [`watch_in`](Self::watch_in).
    pub fn watch_with<O>(
        &mut self,
        main: &Path,
        project: Option<&Path>,
        properties: Vec<(String, Value)>,
        oracle: O,
    ) -> Result<ObjectId, SetupError>
    where
        O: TypeOracle + Clone + Send + 'static,
        Reloader<O>: Send,
    {
        let session = DevSession::open_configured(
            self.engine,
            main,
            project,
            properties,
            self.dev.options.clone(),
            oracle,
            Arc::clone(&self.dev.wake),
        )?;
        self.watched(session)
    }

    /// Watches every one of `roots`, the import path of an application
    /// whose QML is spread over several trees, earlier roots first: a
    /// file of one may import a module of another, and where two have a
    /// file of one key the earlier root's is used, as
    /// `ljos::App::qml_dirs` compiles them. A file added to any root is
    /// part of the next reload.
    ///
    /// The root is made of the first of `entries` (keys, such as
    /// `["override", "Main"]`) that compiles and can be made, when the
    /// window opens and again at every reload: an entry that appears takes
    /// the window from those after it, and when it goes or no longer
    /// compiles the next one takes it back. The new root is put in the
    /// same window at its size. A reload that keeps the entry keeps the
    /// application's state.
    ///
    /// # Errors
    /// A root cannot be read or watched, or `entries` is empty.
    pub fn watch_roots(
        &mut self,
        roots: &[&Path],
        entries: &[&str],
    ) -> Result<ObjectId, SetupError> {
        self.watch_roots_with(roots, entries, Vec::new(), QtTypeOracle)
    }

    /// As [`watch_roots`](Self::watch_roots), with `properties` and an
    /// `oracle` as for [`watch_with`](Self::watch_with).
    ///
    /// # Errors
    /// As [`watch_roots`](Self::watch_roots).
    pub fn watch_roots_with<O>(
        &mut self,
        roots: &[&Path],
        entries: &[&str],
        properties: Vec<(String, Value)>,
        oracle: O,
    ) -> Result<ObjectId, SetupError>
    where
        O: TypeOracle + Clone + Send + 'static,
        Reloader<O>: Send,
    {
        let session = DevSession::open_roots_configured(
            self.engine,
            roots,
            entries,
            properties,
            self.dev.options.clone(),
            oracle,
            Arc::clone(&self.dev.wake),
        )?;
        self.watched(session)
    }

    /// Imports each module of `aliases` from its directory in what the
    /// `watch` calls after this one compile (`ljos run --alias`). A
    /// directory outside the project is watched with it, and an agent
    /// may alias a module to it again later.
    pub fn set_aliases(&mut self, aliases: Aliases) {
        self.dev.options.aliases = aliases;
    }

    /// Lowers files in Qt's QML to Ljós's API in what the `watch` calls
    /// after this one compile, at the start and at every save
    /// (`ljos run --compat lower`).
    pub fn set_compat(&mut self, lower: bool) {
        self.dev.options.lower = lower;
    }

    /// Reads the roles of `Ljos.Design` from `theme` in what the `watch`
    /// calls after this one start (`ljos run --theme`), in place of
    /// the `theme.json` nearest the entry. The file is watched: an edit sets
    /// the roles again without making anything again.
    pub fn set_theme_file(&mut self, theme: impl Into<PathBuf>) {
        self.dev.options.theme = Some(theme.into());
    }

    /// Tells the setup the directories the application's QML is
    /// compiled from, earlier ones first, as `ljos::App::qml_dirs` does
    /// before the setup closure runs: [`watch_qml_dirs`](Self::watch_qml_dirs)
    /// follows them without the closure naming them again.
    pub fn set_qml_dirs(&mut self, dirs: impl IntoIterator<Item = impl Into<PathBuf>>) {
        self.dev.qml_dirs = dirs.into_iter().map(Into::into).collect();
    }

    /// The directories [`set_qml_dirs`](Self::set_qml_dirs) gave, earlier
    /// ones first; empty when none were given.
    pub fn qml_dirs(&self) -> &[PathBuf] {
        &self.dev.qml_dirs
    }

    /// [`watch_roots`](Self::watch_roots) over the application's own
    /// directories, those of [`set_qml_dirs`](Self::set_qml_dirs).
    ///
    /// # Errors
    /// No directories were given, or as [`watch_roots`](Self::watch_roots).
    pub fn watch_qml_dirs(&mut self, entries: &[&str]) -> Result<ObjectId, SetupError> {
        self.watch_qml_dirs_with(entries, Vec::new(), QtTypeOracle)
    }

    /// As [`watch_qml_dirs`](Self::watch_qml_dirs), with `properties` and
    /// an `oracle` as for [`watch_with`](Self::watch_with).
    ///
    /// # Errors
    /// As [`watch_qml_dirs`](Self::watch_qml_dirs).
    pub fn watch_qml_dirs_with<O>(
        &mut self,
        entries: &[&str],
        properties: Vec<(String, Value)>,
        oracle: O,
    ) -> Result<ObjectId, SetupError>
    where
        O: TypeOracle + Clone + Send + 'static,
        Reloader<O>: Send,
    {
        if self.dev.qml_dirs.is_empty() {
            return Err("the application gave no QML directories to watch".into());
        }
        let dirs = self.dev.qml_dirs.clone();
        let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
        self.watch_roots_with(&dirs, entries, properties, oracle)
    }

    fn watched(&mut self, session: DevSession) -> Result<ObjectId, SetupError> {
        let engine = self.engine;
        let (root, placeholder) = match session.root() {
            Some(root) => (root, None),
            None => {
                let empty = engine
                    .create_native_incomplete(Item::default(), None)
                    .map_err(|e| e.to_string())?;
                engine.complete(empty).map_err(|e| e.to_string())?;
                (empty, Some(empty))
            }
        };
        self.dev.dev = Some(Dev {
            session,
            placeholder,
            on_report: None,
            unshown: Vec::new(),
            edited: Arc::clone(&self.dev.edited),
        });
        Ok(root)
    }

    /// Runs on the UI thread for everything the watcher brought: a reload
    /// that was applied (with how long it took), one that failed, an
    /// error that went away. For a host that tells the developer.
    pub fn on_reload(&mut self, f: impl FnMut(&Report) + 'static) {
        self.dev.on_report = Some(Box::new(f));
    }
}

/// The view as a reload sees it: where the keyboard focus is looked up,
/// and where a new root is shown.
struct ViewHost<'a> {
    view: &'a mut LjosView,
    placeholder: &'a mut Option<ObjectId>,
}

impl Host for ViewHost<'_> {
    fn window(&self) -> Option<ObjectId> {
        self.view.scene().root()
    }

    fn show(&mut self, engine: &Engine, _: Option<ObjectId>, new: ObjectId) {
        let placeholder = self.placeholder.take();
        let shown = crate::roots::show_root(self.view, engine, new);
        // The placeholder is what the window shows until a root is.
        match placeholder {
            Some(empty) if shown => {
                engine.destroy(empty);
            }
            kept => *self.placeholder = kept,
        }
    }
}

impl<M> ShellApp<M> {
    /// How many reloads were applied since the window opened; None when
    /// the application is not watched.
    pub fn reloads(&self) -> Option<u64> {
        self.dev.as_ref().map(|d| d.session.reloads())
    }

    /// Whether the files of the application are watched.
    pub fn is_watched(&self) -> bool {
        self.dev.is_some()
    }

    /// Asks the watcher to read the files and build now, for an agent
    /// that asked for a reload. What it brings is applied by the next
    /// [`pump_dev`](Self::pump_dev), which the watcher's wake causes.
    #[cfg(feature = "mcp")]
    pub(crate) fn reload_now(&mut self) {
        if let Some(dev) = &mut self.dev {
            dev.session.reload_now(self.view.engine());
        }
    }

    /// Imports `module` from `dir` (relative to the project), or from
    /// where the import path finds it when `dir` is None, and asks for a
    /// reload as [`reload_now`](Self::reload_now) does.
    #[cfg(feature = "mcp")]
    pub(crate) fn set_alias(
        &mut self,
        module: &str,
        dir: Option<&Path>,
    ) -> Result<(), ljos_dev::AliasError> {
        match &mut self.dev {
            Some(dev) => dev.session.set_alias(self.view.engine(), module, dir),
            None => Ok(()),
        }
    }

    /// True once after the watcher answered a [`reload_now`](Self::reload_now)
    /// and the result was applied.
    #[cfg(feature = "mcp")]
    pub(crate) fn take_flushed(&mut self) -> bool {
        self.dev
            .as_mut()
            .is_some_and(|dev| dev.session.take_flushed())
    }

    /// What the error overlay says; None when it is not shown.
    pub fn reload_overlay(&self) -> Option<Overlay> {
        let dev = self.dev.as_ref()?;
        Overlay::current(self.view.engine(), dev.session.more_errors())
    }

    /// Whether the watcher woke the window since this last looked: what
    /// it brings is the developer's, which the window shows as soon as it
    /// can (a save, a reload an agent asked for).
    pub(crate) fn take_edited(&self) -> bool {
        self.dev
            .as_ref()
            .is_some_and(|dev| dev.edited.swap(false, Ordering::AcqRel))
    }

    /// Pipeline step 1, after the inbox: applies what the watcher brought.
    /// The view's waker is held, as for the inbox: the pass that follows
    /// shows the result.
    pub(crate) fn pump_dev(&mut self) {
        let Self { view, dev, .. } = self;
        let Some(dev) = dev else {
            return;
        };
        let Dev {
            session,
            placeholder,
            on_report,
            unshown,
            ..
        } = dev;
        let reports = view.without_wake(|view| {
            let engine = Rc::clone(view.engine());
            let clock = Arc::clone(view.clock());
            let mut host = ViewHost { view, placeholder };
            session.pump(&engine, &*clock, &mut host)
        });
        for report in reports {
            if matches!(report, Report::Reloaded(_)) {
                unshown.push(report);
            } else if let Some(f) = on_report.as_mut() {
                f(&report);
            }
        }
    }

    /// At the end of a pass: the reloads it applied are painted now.
    pub(crate) fn tell_shown(&mut self) {
        let Some(dev) = &mut self.dev else {
            return;
        };
        for mut report in dev.unshown.drain(..) {
            if let Report::Reloaded(stats) = &mut report {
                stats.shown = Some(stats.saved.elapsed());
            }
            if let Some(f) = dev.on_report.as_mut() {
                f(&report);
            }
        }
    }

    /// Paints the error overlay over the application: a sheet along the
    /// bottom of the window, so that the application, which runs on as it
    /// was, stays in view and in use.
    pub(crate) fn show_dev(&self, ui: &mut egui::Ui) {
        let Some(overlay) = self.reload_overlay() else {
            return;
        };
        let window = ui.max_rect();
        egui::Area::new(egui::Id::unique("ljos-reload-error"))
            .order(egui::Order::Foreground)
            .fixed_pos(window.left_bottom())
            .pivot(egui::Align2::LEFT_BOTTOM)
            // Clicks go to the application underneath.
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(SHEET)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(window.width() - 24.0);
                        let line = |text: &str, color, strong: bool| {
                            let text = egui::RichText::new(text).color(color);
                            egui::Label::new(if strong { text.strong() } else { text })
                                .wrap()
                                .selectable(false)
                        };
                        ui.add(line(&overlay.title, TITLE, true));
                        if !overlay.location.is_empty() {
                            ui.add(line(&overlay.location, PLACE, false));
                        }
                        ui.add(line(&overlay.message, TEXT, false));
                        ui.add(line(&overlay.hint, HINT, false));
                    });
            });
    }
}

const SHEET: egui::Color32 = egui::Color32::from_rgb(0x2b, 0x12, 0x14);
const TITLE: egui::Color32 = egui::Color32::from_rgb(0xff, 0x8a, 0x80);
const PLACE: egui::Color32 = egui::Color32::from_rgb(0xff, 0xd1, 0x80);
const TEXT: egui::Color32 = egui::Color32::WHITE;
const HINT: egui::Color32 = egui::Color32::from_rgb(0xb0, 0xb0, 0xb0);
