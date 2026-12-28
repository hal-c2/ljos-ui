//! Scenario state. One [`LjosWorld`] per scenario; `!Send` is fine.

use std::collections::BTreeMap;

use cucumber::World;

use crate::backend::testrun::{TestReport, TestRun};
use crate::backend::{Backend, BackendError, BackendMode, QmlFile};

/// File the `Given the QML:` doc string is written to.
pub const MAIN_FILE: &str = "Scenario.qml";
/// The scenario's own file when it is written in Ljós's API (`"""ljos`).
pub const MAIN_LJOS_FILE: &str = "Scenario.ljos";

#[derive(Debug, World)]
#[world(init = Self::new)]
pub struct LjosWorld {
    mode: BackendMode,
    backends: Vec<Box<dyn Backend>>,
    files: BTreeMap<String, String>,
    /// The files staged as bytes that are no text.
    bytes: BTreeMap<String, Vec<u8>>,
    /// What each backend's test runner said, for the scenarios that run
    /// `tst_*.qml` files.
    test_reports: Vec<(&'static str, TestReport)>,
    /// The authoring tools and the command line, for the scenarios that
    /// ask them and no running application.
    author: crate::author::Slot,
    /// The scenario's web server, started by the first step that serves a
    /// file or by QML that names it.
    web: Option<crate::web::WebServer>,
    /// Why the application refused what a step asked of it, from each
    /// backend that did.
    refusals: Vec<String>,
    /// Files the editor of a language server scenario has open before the
    /// session's own, each with the text it has not saved, if it changed it.
    editor: Vec<(String, Option<String>)>,
    /// The side streams the scenario made and fed.
    side_streams: crate::side_streams::SideStreams,
    /// The feature file the scenario is written in, which the steps that
    /// name files beside it resolve their paths from.
    feature: Option<std::path::PathBuf>,
    /// An assistive technology listens: the tree is read as soon as
    /// something is loaded, and from then on follows every change.
    listening: bool,
    /// Something was loaded, so a listener can read its tree now.
    loaded: bool,
    /// When the scenario began, on the machine's clock: what a step that
    /// bounds real time measures from.
    began: std::time::Instant,
}

impl LjosWorld {
    fn new() -> Self {
        Self {
            mode: BackendMode::from_env(),
            backends: Vec::new(),
            files: BTreeMap::new(),
            bytes: BTreeMap::new(),
            test_reports: Vec::new(),
            author: crate::author::Slot::default(),
            web: None,
            refusals: Vec::new(),
            editor: Vec::new(),
            side_streams: crate::side_streams::SideStreams::default(),
            feature: None,
            listening: false,
            loaded: false,
            began: std::time::Instant::now(),
        }
    }

    /// A world with `backend` already picked, for the steps' own tests.
    #[cfg(test)]
    pub(crate) fn with_backend(backend: Box<dyn Backend>) -> Self {
        let mut world = Self::new();
        world.backends = vec![backend];
        world
    }

    /// An assistive technology listens from here on: the tree is read
    /// now, or, with nothing loaded yet, once something is.
    ///
    /// # Errors
    /// A backend cannot give its tree.
    pub fn listen(&mut self) -> Result<(), String> {
        self.listening = true;
        if self.loaded {
            self.read_tree()
        } else {
            Ok(())
        }
    }

    fn read_tree(&mut self) -> Result<(), String> {
        self.each(|b| b.a11y_tree().map(drop))
    }

    /// Called from the `before` hook with the feature file's path.
    pub fn set_feature(&mut self, path: Option<std::path::PathBuf>) {
        self.feature = path;
    }

    /// How much of the machine's time has gone by since the scenario
    /// began, its backends' start and every step so far.
    pub fn real_time_taken(&self) -> std::time::Duration {
        self.began.elapsed()
    }

    /// The directory of the feature file the scenario is written in.
    pub fn feature_dir(&self) -> Option<&std::path::Path> {
        self.feature.as_deref().and_then(std::path::Path::parent)
    }

    pub fn side_streams(&mut self) -> &mut crate::side_streams::SideStreams {
        &mut self.side_streams
    }

    pub fn set_refusals(&mut self, refusals: Vec<String>) {
        self.refusals = refusals;
    }

    /// What [`set_refusals`](Self::set_refusals) kept.
    pub fn refusals(&self) -> &[String] {
        &self.refusals
    }

    /// The authoring side of the scenario, with the files staged so far:
    /// it writes them into its project before it is asked anything.
    pub fn author(&mut self) -> (&mut crate::author::Slot, &BTreeMap<String, String>) {
        (&mut self.author, &self.files)
    }

    /// Called from the `before` hook: picks the backends this scenario runs on.
    pub fn prepare(&mut self, qt_parity: bool, surface: crate::backend::Surface) {
        self.backends = self.mode.backends_for(qt_parity, surface);
    }

    /// Called from the `before` hook for a scenario that changes files
    /// while the application runs: the backends note what a reload needs
    /// from the first load on.
    pub fn watch_files(&mut self) {
        for b in &mut self.backends {
            if let Some(reload) = b.as_reload() {
                reload.watch_files();
            }
        }
    }

    /// Called from the `before` hook for the second run of an
    /// `@also-lowered` scenario, as `Given Qt QML is lowered to the Ljós
    /// API` does.
    ///
    /// # Panics
    /// When a backend cannot lower: the run would say that something holds
    /// of lowered files that ran as written.
    pub fn lower_files(&mut self) {
        if let Err(why) = self.each(|b| b.environment()?.qt_qml_lowered()) {
            panic!("the scenario's files cannot be lowered: {why}");
        }
    }

    /// Called from the `after` hook: each backend puts back what the
    /// scenario changed around its application ([`Backend::put_back`]).
    ///
    /// # Errors
    /// One line per backend that could not.
    pub fn put_back(&mut self) -> Result<(), String> {
        let failures: Vec<String> = self
            .backends
            .iter_mut()
            .filter_map(|b| b.put_back().err().map(|e| format!("[{}] {e}", b.name())))
            .collect();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("\n"))
        }
    }

    /// A file of the running application is saved with new text, or
    /// removed (`None`). A later `load` sees the files as they are now.
    ///
    /// # Errors
    /// A backend cannot change files under a running application.
    pub fn change_file(&mut self, name: &str, source: Option<&str>) -> Result<(), String> {
        match source {
            Some(text) => self.files.insert(name.to_owned(), text.to_owned()),
            None => self.files.remove(name),
        };
        self.each(|b| b.reloading()?.change_file(name, source))
    }

    /// As [`change_file`](Self::change_file), by an editor that closes
    /// the file it wrote: the save is whole.
    ///
    /// # Errors
    /// A backend cannot change files under a running application.
    pub fn save_file_whole(&mut self, name: &str, source: &str) -> Result<(), String> {
        self.change_file(name, Some(source))?;
        self.each(|b| b.reloading()?.finish_save(name))
    }

    /// A file of the running application is emptied by a save that has not
    /// finished.
    ///
    /// # Errors
    /// A backend cannot change files under a running application.
    pub fn empty_file(&mut self, name: &str) -> Result<(), String> {
        self.files.insert(name.to_owned(), String::new());
        self.each(|b| b.reloading()?.empty_file(name))
    }

    /// The scenario's web server, started if it is not yet.
    ///
    /// # Errors
    /// It cannot listen.
    pub fn web(&mut self) -> Result<&crate::web::WebServer, String> {
        if self.web.is_none() {
            let web = crate::web::WebServer::start()?;
            for backend in &mut self.backends {
                backend.served_by(&web);
            }
            self.web = Some(web);
        }
        self.web
            .as_ref()
            .ok_or_else(|| "the scenario's web server did not start".to_owned())
    }

    /// Stage a source file for the next `load`.
    pub fn stage(&mut self, name: &str, source: &str) {
        self.files.insert(name.to_owned(), source.to_owned());
    }

    /// Stage a source file that is not text: a check and a test run find
    /// it among their files, and each backend and the author's project
    /// have it as [`resource`](Self::resource) gives it.
    ///
    /// # Errors
    /// A backend cannot take it.
    pub fn stage_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.files.remove(name);
        self.bytes.insert(name.to_owned(), bytes.to_vec());
        self.resource(name, bytes)
    }

    /// A file of bytes beside the QML (a font, a picture), on every
    /// backend and in the author's project.
    ///
    /// # Errors
    /// A backend cannot take it.
    pub fn resource(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.author.give(name, bytes);
        self.each(|b| b.files()?.resource(name, bytes))
    }

    /// A text file beside the QML that is not a source (a settings file),
    /// on every backend and in the author's project.
    ///
    /// # Errors
    /// A backend cannot take it.
    pub fn text_file(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.author.give(name, text.as_bytes());
        self.each(|b| b.files()?.text_file(name, text))
    }

    /// Instantiate `entry` (staged earlier) on every backend.
    ///
    /// # Errors
    /// The entry is unknown or a backend fails.
    pub fn load(&mut self, entry: &str) -> Result<(), String> {
        let files = self.files_for(entry)?;
        self.each(|b| b.load(&files, entry))?;
        self.loaded = true;
        if self.listening {
            self.read_tree()?;
        }
        Ok(())
    }

    /// Like [`Self::load`], but the load must fail with an error of the application's own
    /// (a "not implemented yet" backend does not count as rejecting).
    ///
    /// # Errors
    /// The entry is unknown, or some backend accepted it or could not answer.
    pub fn load_rejected(&mut self, entry: &str) -> Result<(), String> {
        let files = self.files_for(entry)?;
        let mut refusals = Vec::new();
        self.each(|b| match b.load(&files, entry) {
            Err(BackendError::Failed(why)) => {
                refusals.push(why);
                Ok(())
            }
            Err(other) => Err(other),
            Ok(()) => Err(BackendError::Failed(format!(
                "{entry:?} loaded without an error"
            ))),
        })?;
        // What each backend said, for `the message mentions`.
        self.refusals = refusals;
        Ok(())
    }

    /// Run every staged file with each backend's test runner and keep
    /// what the runners said.
    ///
    /// # Errors
    /// A runner could not be run. A failing test is not an error.
    pub fn run_tests(&mut self, run: &TestRun) -> Result<(), String> {
        let files = self.staged()?;
        let run = TestRun {
            bytes: self.bytes.clone(),
            ..run.clone()
        };
        let mut reports = Vec::new();
        let ran = self.each(|b| {
            reports.push((b.name(), b.tooling()?.run_tests(&files, &run)?));
            Ok(())
        });
        self.test_reports = reports;
        ran
    }

    /// An editor's session with `ljos lsp` on the staged files; what it
    /// was told is kept as a report, with the files as the session left
    /// them.
    ///
    /// # Errors
    /// The server could not be run, or broke the protocol.
    pub fn language_server(
        &mut self,
        session: &crate::backend::lsp::Session,
    ) -> Result<(), String> {
        let files = self.staged()?;
        let session = crate::backend::lsp::Session {
            before: self.editor.clone(),
            ..session.clone()
        };
        let report = crate::backend::lsp::run(&files, self.author.given(), &session)
            .map_err(|e| e.to_string())?;
        self.test_reports = vec![("ljos", report)];
        Ok(())
    }

    /// The editor of the next language server session has `file` open,
    /// changed to `text`, which it has not saved, or as it is on disk.
    pub fn editor_has(&mut self, file: String, text: Option<String>) {
        self.editor.push((file, text));
    }

    /// Keeps what a program of Ljós's own said, as the report the
    /// `Then the check …` steps read: nothing of Qt's says the same.
    pub fn ljos_report(&mut self, report: TestReport) {
        self.test_reports = vec![("ljos", report)];
    }

    /// The authoring side, about to act on its own project: from here on a
    /// file is read from that project, not from what a check before it
    /// left, which the author's command did not touch.
    pub fn author_acts(&mut self) -> (&mut crate::author::Slot, &BTreeMap<String, String>) {
        for (_, report) in &mut self.test_reports {
            report.files.clear();
        }
        self.author()
    }

    /// The text of a project file as the last check left it, when a check
    /// ran and nothing of the author's acted after it: `None` otherwise, so
    /// the author's project is read instead.
    #[must_use]
    pub fn checked_file(&self, name: &str) -> Option<Result<&str, String>> {
        let (_, report) = self
            .test_reports
            .iter()
            .find(|(_, report)| !report.files.is_empty())?;
        Some(report.files.get(name).map(String::as_str).ok_or_else(|| {
            format!(
                "the check left no file {name:?}; it left {}",
                report.files.keys().cloned().collect::<Vec<_>>().join(", ")
            )
        }))
    }

    /// Check what each runner said; the failures are labelled with the
    /// backend, as [`Self::each`] labels them.
    ///
    /// # Errors
    /// No tests were run, or one line per backend whose report fails `f`.
    pub fn each_test_report(
        &self,
        f: impl Fn(&TestReport) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.test_reports.is_empty() {
            return Err("no tests were run; use `When the tests are run`".into());
        }
        let failures: Vec<String> = self
            .test_reports
            .iter()
            .filter_map(|(name, report)| f(report).err().map(|e| format!("[{name}] FAILED: {e}")))
            .collect();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("\n"))
        }
    }

    fn files_for(&mut self, entry: &str) -> Result<Vec<QmlFile>, String> {
        if !self.files.contains_key(entry) {
            return Err(format!(
                "no file named {entry:?}; add it with `Given the file {entry:?}:`"
            ));
        }
        self.staged()
    }

    /// Every staged file, with `$SERVER` and `$WS_SERVER` the scenario's
    /// web server.
    ///
    /// # Errors
    /// The scenario's web server could not be started.
    pub fn staged(&mut self) -> Result<Vec<QmlFile>, String> {
        let names_server = self
            .files
            .values()
            .any(|s| s.contains(crate::web::PLACEHOLDER) || s.contains(crate::web::WS_PLACEHOLDER));
        let addresses = if names_server {
            let web = self.web()?;
            Some((web.ws_address(), web.address()))
        } else {
            None
        };
        Ok(self
            .files
            .iter()
            .map(|(name, source)| QmlFile {
                name: name.clone(),
                source: match &addresses {
                    Some((ws, http)) => source
                        .replace(crate::web::WS_PLACEHOLDER, ws)
                        .replace(crate::web::PLACEHOLDER, http),
                    None => source.clone(),
                },
            })
            .collect())
    }

    /// Whether a backend of the scenario runs everything again for each
    /// question (see [`Backend::replays`]).
    #[must_use]
    pub fn replays(&self) -> bool {
        self.backends.iter().any(|b| b.replays())
    }

    /// Whether the scenario's time is the machine's: an application the
    /// author started, or a backend on a real clock (see
    /// [`Backend::clock_is_real`]).
    #[must_use]
    pub fn clock_is_real(&self) -> bool {
        self.author.started() || self.backends.iter().any(|b| b.clock_is_real())
    }

    /// Run `f` on every backend of the scenario and gather the failures, each
    /// labelled with the backend that produced it. A scenario passes only if
    /// every backend passes.
    ///
    /// # Errors
    /// One line per failing backend.
    pub fn each(
        &mut self,
        mut f: impl FnMut(&mut dyn Backend) -> Result<(), BackendError>,
    ) -> Result<(), String> {
        if self.backends.is_empty() {
            return Err("no backend selected for this scenario (see LJOS_BDD_BACKEND)".into());
        }
        let mut failures = Vec::new();
        for b in &mut self.backends {
            if let Err(e) = f(b.as_mut()) {
                let tag = if matches!(e, BackendError::NotImplemented(_)) {
                    "PENDING"
                } else {
                    "FAILED"
                };
                failures.push(format!("[{}] {tag}: {e}", b.name()));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("\n"))
        }
    }
}
