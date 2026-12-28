//! From saved files to a patch: what the watcher's thread does once the
//! quiet time has passed, without a thread or a clock of its own, so a
//! test (and the scenario runner, where time is virtual) drives the same
//! code.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use ljos_compiler::confine::{Refusal, UserDir};
use ljos_compiler::sources::PackSources;
use ljos_compiler::{AliasError, Aliases, CompileFault, FileSet, ReloadSession};
use ljos_design::theme::Theme;
use ljos_front::AnyOracle;
use ljos_ir::{CompiledFile, ReloadPatch};

use crate::fingerprint::{Fingerprints, Said};

/// What a build made of the saves since the last one.
#[derive(Debug, Clone, PartialEq)]
pub enum Build {
    /// No file says anything else than at the last build: nothing was
    /// compiled, and whatever error is showing still stands.
    NoChange,
    /// The files compile and say what the application already runs (an
    /// edit was undone): there is nothing to apply and nothing wrong.
    UpToDate,
    /// The application has to take this. [`Reloader::ack`] or
    /// [`Reloader::reject`] comes before the next build.
    Patch {
        patch: Box<ReloadPatch>,
        /// What the compiler could not settle, and the reload lint, each
        /// with the key of the file whose build found it: a module's are
        /// the warnings of each file that reaches it.
        warnings: Vec<(String, CompileFault)>,
    },
    /// A file does not compile: nothing of the change is offered.
    Failed(Vec<CompileFault>),
    /// A file that had text was found empty while a save of it is under
    /// way: an editor that saves in place empties the file first, and on a
    /// busy disk the writing can come seconds later. Nothing was compiled.
    /// The next event of the file brings the build again; the owner sets
    /// no timer for it.
    Waiting,
    /// A change does not compile, and is not told yet: an editor can write
    /// a file in parts with a pause longer than the quiet time between
    /// them. The owner waits the quiet time again and builds: the files
    /// are read again, and that build tells the error if there still is
    /// one, as [`Build::Failed`].
    Unsettled,
}

/// A project's files as they change, and the patches that follow.
#[derive(Debug)]
pub struct Reloader {
    session: ReloadSession,
    prints: Fingerprints,
    /// What [`take_left_out`](Self::take_left_out) last gave.
    left_out: Vec<CompileFault>,
    /// Saves given as text, by key; None is a file that is gone.
    staged: BTreeMap<String, Option<String>>,
    /// The extension of a file saved by [`save_as`](Self::save_as).
    named: BTreeMap<String, ljos_ir::Dialect>,
    /// Paths something happened to, read when the build starts: an editor
    /// is still writing when the first event comes.
    touched: BTreeSet<PathBuf>,
    rescan: bool,
    /// A `qmldir` or `CMakeLists.txt` changed: what a module has may
    /// differ although no QML file does.
    force: bool,
    /// The files a save is under way of: touched since their writer last
    /// closed them, or emptied by a save that has not finished.
    unfinished: BTreeSet<String>,
    /// Paths found empty while being written, read again at their next
    /// event.
    parked: BTreeSet<PathBuf>,
    /// A build that waited gave the session saves: the next one compiles
    /// although it may bring nothing new.
    carried: bool,
    /// Pictures saved since they were last taken, to be shown again.
    pictures: BTreeSet<PathBuf>,
    /// What each picture of the project was when last looked at: a read
    /// no event brought finds the pictures that changed by it.
    picture_prints: BTreeMap<PathBuf, PicturePrint>,
    /// The paths the last build read: read again by the build after a
    /// [`Build::Unsettled`].
    read: BTreeSet<PathBuf>,
    /// The faults of a [`Build::Unsettled`], told by the next build when
    /// the files still say the same.
    held: Option<Vec<CompileFault>>,
    /// A save the user's directory refused (a link that leads out): a
    /// fault the next build tells, as it tells a save that does not
    /// compile, keeping what runs.
    refused: bool,
    /// The theme file, when the application has one where it looks.
    theme: Option<ThemeFile>,
}

/// A theme file ([`ljos_design::theme`]): not QML, so not the session's,
/// but saved and reloaded beside it.
#[derive(Debug)]
struct ThemeFile {
    /// What errors call it: its path from the root, or as it was given.
    name: String,
    /// Where it is read; None for one given by [`Reloader::save_theme`].
    path: Option<PathBuf>,
    /// A save given as text; the inner None is a file that is gone.
    staged: Option<Option<String>>,
    /// Where else the application looks for it, nearest first (none when
    /// it was named): any of them made or removed can change which file is
    /// the theme.
    candidates: Vec<PathBuf>,
    /// Something happened to the file: it is read at the next build.
    touched: bool,
    /// What the file said when last read, so a save that says the same
    /// reloads nothing.
    seen: Option<String>,
}

/// What became of the theme file since the last build.
pub type ThemeChange = Result<Option<Theme>, Vec<CompileFault>>;

impl Reloader {
    /// Over files given by [`save`](Self::save).
    pub fn in_memory(oracle: impl Into<AnyOracle>) -> Self {
        Self::over(ReloadSession::in_memory(oracle))
    }

    /// Over every QML file under `root`.
    pub fn open(root: &Path, oracle: impl Into<AnyOracle>) -> Result<Self, ljos_compiler::Error> {
        Ok(Self::over(ReloadSession::open(root, oracle)?))
    }

    /// Over every QML file under each of `roots`, the import path of an
    /// application whose QML is spread over several trees:
    /// [`ReloadSession::open_roots`].
    pub fn open_roots(
        roots: &[&Path],
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, ljos_compiler::Error> {
        Ok(Self::over(ReloadSession::open_roots(roots, oracle)?))
    }

    /// Over the files under `root` that the file `entry` (a key) reaches:
    /// [`ReloadSession::open_reaching`].
    pub fn open_reaching(
        root: &Path,
        entry: &str,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, ljos_compiler::Error> {
        Ok(Self::over(ReloadSession::open_reaching(
            root, entry, oracle,
        )?))
    }

    /// As [`open_roots`](Self::open_roots), with each module of `aliases`
    /// imported from its directory: [`ReloadSession::open_roots_aliased`].
    pub fn open_roots_aliased(
        roots: &[&Path],
        aliases: Aliases,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, ljos_compiler::Error> {
        Ok(Self::over(ReloadSession::open_roots_aliased(
            roots, aliases, oracle,
        )?))
    }

    /// As [`open_reaching`](Self::open_reaching), with each module of
    /// `aliases` imported from its directory:
    /// [`ReloadSession::open_reaching_aliased`].
    pub fn open_reaching_aliased(
        root: &Path,
        entry: &str,
        aliases: Aliases,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, ljos_compiler::Error> {
        Ok(Self::over(ReloadSession::open_reaching_aliased(
            root, entry, aliases, oracle,
        )?))
    }

    /// Over an application's own files, `base`, with the files of its
    /// user's directory over them: [`ReloadSession::layered`]. Seed it
    /// with the files the application was built with
    /// ([`seed`](Self::seed)) and start it with
    /// [`start_seeded`](Self::start_seeded).
    pub fn layered(dir: UserDir, base: Arc<PackSources>, oracle: impl Into<AnyOracle>) -> Self {
        Self::over(ReloadSession::layered(dir, base, oracle))
    }

    /// As [`layered`](Self::layered) with none of the user's files read
    /// yet: the first build reads them, and its patch is what they
    /// change of what the application runs.
    pub fn layered_base(
        dir: UserDir,
        base: Arc<PackSources>,
        oracle: impl Into<AnyOracle>,
    ) -> Self {
        Self::over(ReloadSession::layered_base(dir, base, oracle))
    }

    /// [`ReloadSession::seed`].
    pub fn seed(&mut self, key: &str, source: &str, file: Arc<CompiledFile>) -> bool {
        self.session.seed(key, source, file)
    }

    /// As [`start`](Self::start) for a seeded session:
    /// [`ReloadSession::start_seeded`].
    pub fn start_seeded(&mut self) -> Vec<CompileFault> {
        self.take_saves(false);
        let faults = self.session.start_seeded();
        self.prints.replace(texts(&self.session));
        self.picture_prints = self.scan_pictures();
        faults
    }

    /// The files that are not read because another of their layer is
    /// ([`ReloadSession::left_out`]), all of them, when they are others
    /// than the last time this was asked. A save of one changes nothing
    /// that runs, so no build tells of it. None after a
    /// [`Build::Unsettled`]: what a file that may be half written brings
    /// is told by the build after it, as its error is.
    pub fn take_left_out(&mut self) -> Option<Vec<CompileFault>> {
        if self.held.is_some() {
            return None;
        }
        let now = self.session.left_out();
        (now != self.left_out).then(|| {
            self.left_out.clone_from(&now);
            now
        })
    }

    /// [`ReloadSession::take_refused`].
    pub fn take_refused(&mut self) -> Vec<CompileFault> {
        self.session.take_refused()
    }

    /// [`ReloadSession::compile_text`].
    pub fn compile_text(
        &mut self,
        key: &str,
        text: &str,
        beside: &[(String, String)],
    ) -> Result<ljos_compiler::Compiled, Vec<ljos_compiler::Diagnostic>> {
        self.session.compile_text(key, text, beside)
    }

    /// [`ReloadSession::refuse`].
    pub fn refuse(&mut self, why: Refusal) {
        self.session.refuse(why);
    }

    fn over(session: ReloadSession) -> Self {
        Self {
            session,
            prints: Fingerprints::new(),
            left_out: Vec::new(),
            staged: BTreeMap::new(),
            named: BTreeMap::new(),
            touched: BTreeSet::new(),
            rescan: false,
            force: false,
            unfinished: BTreeSet::new(),
            parked: BTreeSet::new(),
            carried: false,
            pictures: BTreeSet::new(),
            picture_prints: BTreeMap::new(),
            read: BTreeSet::new(),
            held: None,
            refused: false,
            theme: None,
        }
    }

    /// Watches the theme file the application started with: `name` is
    /// what errors call it, `path` where it is read (None when it is
    /// given by [`save_theme`](Self::save_theme)), `text` what it said at
    /// the start, None when there was none.
    pub fn watch_theme(&mut self, name: &str, path: Option<PathBuf>, text: Option<String>) {
        self.theme = Some(ThemeFile {
            name: name.to_owned(),
            path,
            staged: None,
            candidates: Vec::new(),
            touched: false,
            seen: text,
        });
    }

    /// Every place the theme file is looked for, nearest first, after
    /// [`watch_theme`](Self::watch_theme).
    pub fn watch_theme_candidates(&mut self, candidates: Vec<PathBuf>) {
        if let Some(t) = &mut self.theme {
            t.candidates = candidates;
        }
    }

    /// Every file whose making or removal can change the theme: where it
    /// is read and the places it is looked for.
    pub fn theme_paths(&self) -> Vec<PathBuf> {
        let Some(t) = &self.theme else {
            return Vec::new();
        };
        let mut paths = t.candidates.clone();
        if let Some(p) = &t.path
            && !paths.contains(p)
        {
            paths.push(p.clone());
        }
        paths
    }

    /// Where the theme file is read, to be watched.
    pub fn theme_path(&self) -> Option<&Path> {
        self.theme.as_ref()?.path.as_deref()
    }

    /// The theme file now says `text`; None: it is gone.
    pub fn save_theme(&mut self, text: Option<String>) {
        if let Some(t) = &mut self.theme {
            t.staged = Some(text);
        }
    }

    /// What the theme file says now, when it says something else than it
    /// did: `Ok(None)` when it is gone, `Err` when it cannot be read as a
    /// theme. None when nothing changed. The QML of the same saves is
    /// built by [`build`](Self::build).
    pub fn take_theme(&mut self) -> Option<ThemeChange> {
        let places = self.session.places();
        let t = self.theme.as_mut()?;
        if t.touched && !t.candidates.is_empty() {
            // The file in use is the nearest there is now.
            let path = t
                .candidates
                .iter()
                .find(|file| file.is_file())
                .or_else(|| t.candidates.last())
                .cloned();
            if path != t.path {
                if let Some(p) = &path {
                    t.name = crate::host::theme_name(&places, p);
                }
                t.path = path;
            }
        }
        let text = match (t.staged.take(), std::mem::take(&mut t.touched), &t.path) {
            (Some(text), ..) => text,
            // A user's theme is read as their QML is, confined to their
            // directory.
            (None, true, Some(path)) => match self.session.read_file(path) {
                Ok(text) => Some(text),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                // Refused: the theme that runs stays, and the build after
                // this tells why.
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    self.refused = true;
                    return None;
                }
                // Not readable now (being written): the event that ends the
                // write brings it back.
                Err(_) => return None,
            },
            _ => return None,
        };
        if text == t.seen {
            return None;
        }
        t.seen.clone_from(&text);
        Some(match text {
            None => Ok(None),
            Some(text) => crate::host::parse_theme(&t.name, &text),
        })
    }

    /// Takes the generation a theme reload is applied at, to be answered
    /// by [`ack`](Self::ack) or [`reject`](Self::reject) as a patch is.
    pub fn advance(&mut self) -> u64 {
        self.session.advance()
    }

    /// [`ReloadSession::set_controls_style`].
    pub fn set_controls_style(&mut self, style: Option<ljos_front::project::ControlsStyle>) {
        self.session.set_controls_style(style);
    }

    /// [`ReloadSession::set_compat`].
    pub fn set_compat(&mut self, lower: bool) {
        self.session.set_compat(lower);
    }

    pub fn session(&self) -> &ReloadSession {
        &self.session
    }

    /// The directory of a reloader made by [`open`](Self::open).
    pub fn root(&self) -> Option<&Path> {
        self.session.root()
    }

    /// Every directory the files are found in, earlier first.
    pub fn roots(&self) -> &[PathBuf] {
        self.session.roots()
    }

    /// Every directory a file of the project may be in, and so every one
    /// a watcher watches: [`ReloadSession::places`].
    pub fn places(&self) -> Vec<PathBuf> {
        self.session.places()
    }

    /// Imports each module of `aliases` from its directory from the next
    /// build on, which reads the directories again and compiles every
    /// file, as a changed `qmldir` does: [`ReloadSession::set_aliases`].
    ///
    /// # Errors
    /// A directory neither inside a root nor one the reloader started
    /// with; nothing changes then.
    pub fn set_aliases(&mut self, aliases: Aliases) -> Result<(), AliasError> {
        self.session.set_aliases(aliases)?;
        self.rescan = true;
        self.force = true;
        Ok(())
    }

    /// Whether the next build reads the directory again: there may be
    /// directories to watch that were not there before.
    pub fn rescan_pending(&self) -> bool {
        self.rescan
    }

    /// Compiles everything, with every save so far, as what the
    /// application starts from. A file that does not compile is not among
    /// them: [`ReloadSession::failures`] says why, and a build offers it
    /// once it compiles.
    pub fn start(&mut self) -> FileSet {
        self.take_saves(false);
        let files = self.session.start().clone();
        self.prints.replace(texts(&self.session));
        self.picture_prints = self.scan_pictures();
        files
    }

    /// The file `key` (its path from the root without `.qml`, or with its
    /// suffix for a JavaScript file) now has this text; None: it is gone.
    pub fn save(&mut self, key: &str, text: Option<String>) {
        self.unfinished.remove(key);
        self.staged.insert(key.to_owned(), text);
    }

    /// As [`save`](Self::save) for a file on no disk whose name says its
    /// extension: a `.ljos` file is Ljós's API whatever it imports.
    pub fn save_as(&mut self, key: &str, dialect: ljos_ir::Dialect, text: Option<String>) {
        self.named.insert(key.to_owned(), dialect);
        self.save(key, text);
    }

    /// The file `key` was emptied by a save that has not finished: its
    /// text comes with a later [`save`](Self::save).
    pub fn emptied(&mut self, key: &str) {
        self.unfinished.insert(key.to_owned());
        self.staged.insert(key.to_owned(), Some(String::new()));
    }

    /// Something happened to `path`. True when it is something a build
    /// has to look at; false for a path that is nothing to the project
    /// (an editor's swap file, build output), and then nobody needs to
    /// wait for the quiet time. A picture is no build's, but it waits for
    /// the quiet time too: [`take_pictures`](Self::take_pictures).
    pub fn touch(&mut self, path: &Path, is_dir: bool) -> bool {
        if let Some(t) = &mut self.theme
            && (t.path.as_deref() == Some(path) || t.candidates.iter().any(|c| c == path))
        {
            t.touched = true;
            return true;
        }
        let places = self.session.places();
        let Some(root) = root_of(&places, path) else {
            return false;
        };
        match classify(root, path, is_dir) {
            Touch::Ignore => return false,
            Touch::Picture => {
                match picture_print(path) {
                    Some(print) => self.picture_prints.insert(path.to_owned(), print),
                    None => self.picture_prints.remove(path),
                };
                self.pictures.insert(path.to_owned());
            }
            Touch::File => {
                if let Some(key) = self.session.key_of(path) {
                    self.unfinished.insert(key);
                }
                self.touched.insert(path.to_owned());
            }
            Touch::Rescan => self.rescan = true,
            Touch::Modules => {
                self.rescan = true;
                self.force = true;
            }
        }
        true
    }

    /// A writer closed `path` after writing it: what it holds now is the
    /// whole save, an empty file too. True as for [`touch`](Self::touch).
    pub fn closed(&mut self, path: &Path) -> bool {
        let touched = self.touch(path, false);
        if let Some(key) = self.session.key_of(path) {
            self.unfinished.remove(&key);
        }
        touched
    }

    /// The pictures saved since the last call: an application shows them
    /// again, and no build has anything to do with them.
    pub fn take_pictures(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.pictures).into_iter().collect()
    }

    /// The directory may have changed in ways no event told of: the
    /// pictures that changed since they were last looked at are among
    /// those [`take_pictures`](Self::take_pictures) gives.
    pub fn touch_all(&mut self) {
        self.rescan = true;
        if let Some(t) = &mut self.theme {
            t.touched = true;
        }
        let now = self.scan_pictures();
        let before = std::mem::take(&mut self.picture_prints);
        let changed = now
            .iter()
            .filter(|(path, print)| before.get(*path) != Some(print))
            .map(|(path, _)| path);
        let gone = before.keys().filter(|path| !now.contains_key(*path));
        self.pictures.extend(changed.chain(gone).cloned());
        self.picture_prints = now;
    }

    /// Every picture in the project's directories as it is now.
    fn scan_pictures(&self) -> BTreeMap<PathBuf, PicturePrint> {
        let mut out = BTreeMap::new();
        for place in self.session.places() {
            for dir in project_dirs(&place) {
                let Ok(read) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for entry in read.flatten() {
                    let path = entry.path();
                    if !entry.file_type().is_ok_and(|kind| kind.is_file())
                        || classify(&place, &path, false) != Touch::Picture
                    {
                        continue;
                    }
                    if let Some(print) = picture_print(&path) {
                        out.insert(path, print);
                    }
                }
            }
        }
        out
    }

    /// Whether a build would have anything to look at.
    pub fn has_saves(&self) -> bool {
        self.rescan
            || !self.staged.is_empty()
            || !self.touched.is_empty()
            || self
                .theme
                .as_ref()
                .is_some_and(|t| t.touched || t.staged.is_some())
    }

    /// Whether `text`, a save of `key`, is a file emptied by a save that
    /// has not finished.
    fn half_saved(&self, key: &str, text: &str) -> bool {
        text.is_empty()
            && self.unfinished.contains(key)
            && self.session.source(key).is_some_and(|s| !s.is_empty())
    }

    /// Reads what was touched and gives the session every save that says
    /// something new: whether one did, and whether a file was left for its
    /// save to finish ([`Build::Waiting`]). `may_wait` false takes every
    /// file as it is now.
    fn take_saves(&mut self, may_wait: bool) -> (bool, bool) {
        let mut changed = std::mem::take(&mut self.force) | std::mem::take(&mut self.carried);
        let mut waiting = false;
        if !may_wait {
            self.unfinished.clear();
            let parked = std::mem::take(&mut self.parked);
            self.touched.extend(parked);
        }
        if std::mem::take(&mut self.rescan) {
            // The directory is read whole, so what was touched is in it.
            self.touched.clear();
            let unread = self.session.unread().clone();
            if self.session.rescan().is_ok() {
                changed |= self.prints.replace(texts(&self.session));
                // One that cannot be read has no text to tell it by.
                changed |= *self.session.unread() != unread;
            }
        }
        self.read.clear();
        // The extension of the file each key was read from.
        let mut read_as = BTreeMap::new();
        for path in std::mem::take(&mut self.touched) {
            let Some(key) = self.session.key_of(&path) else {
                continue;
            };
            self.read.insert(path.clone());
            self.parked.remove(&path);
            // The file that has the key may be another root's, or the one
            // of the other extension beside this one.
            let (read, text) = self
                .session
                .read_saved(&key)
                .unwrap_or_else(|| (path.clone(), self.session.read_file(&path)));
            match text {
                Ok(text) if self.half_saved(&key, &text) => {
                    self.parked.insert(path);
                    waiting = true;
                }
                Ok(text) => {
                    // Mended with the text it had, it is a change all the
                    // same: the error is over.
                    changed |= self.session.read_again(&key);
                    if let Some(dialect) = ljos_ir::Dialect::of(&read.to_string_lossy()) {
                        read_as.insert(key.clone(), dialect);
                    }
                    self.staged.entry(key).or_insert(Some(text));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    changed |= self.session.read_again(&key);
                    self.staged.entry(key).or_insert(None);
                }
                // Refused by the user's directory, and not by the system:
                // what the file was stays (`read_file`).
                Err(e)
                    if e.kind() == std::io::ErrorKind::PermissionDenied
                        && e.raw_os_error().is_none() =>
                {
                    self.session.set_unread(&key, &read, &e);
                    self.refused |= self.session.is_layered();
                }
                // There and not readable now: it has its name all the same.
                // One being written is read again before it is told
                // (`Build::Unsettled`), and the event that follows the end
                // of the write brings it back.
                Err(e) if read.is_file() || read.is_symlink() => {
                    changed |= self.session.set_unread(&key, &read, &e);
                }
                Err(_) => {}
            }
        }
        let mut kept = BTreeMap::new();
        for (key, text) in std::mem::take(&mut self.staged) {
            if text.as_deref().is_some_and(|t| self.half_saved(&key, t)) {
                kept.insert(key, text);
                waiting = true;
                continue;
            }
            let named = self.named.get(&key).copied();
            let read_as = read_as.get(&key).copied();
            let dialect = read_as.unwrap_or_else(|| self.session.saved_dialect(&key, named));
            let said = text.as_deref().map(|text| (dialect, text));
            if !self.prints.differs(&key, said) {
                continue;
            }
            self.prints.record(&key, said);
            match text {
                Some(text) => match (read_as, named) {
                    (Some(dialect), _) => self.session.set_file_read(&key, dialect, text),
                    (None, Some(dialect)) => self.session.set_file_as(&key, dialect, text),
                    (None, None) => self.session.set_file(&key, text),
                },
                None => self.session.remove_file(&key),
            }
            changed = true;
        }
        // Nothing of a change is compiled while part of it is unwritten.
        self.staged.extend(kept);
        self.carried = waiting && changed;
        (changed, waiting)
    }

    /// Compiles what the saves since the last build changed.
    pub fn build(&mut self) -> Build {
        self.build_with(true)
    }

    /// As [`build`](Self::build), taking every file as it is now, an empty
    /// one whose save has not finished too: a reload was asked for.
    pub fn build_now(&mut self) -> Build {
        self.build_with(false)
    }

    fn build_with(&mut self, may_wait: bool) -> Build {
        let (changed, waiting) = self.take_saves(may_wait);
        if waiting {
            return Build::Waiting;
        }
        if !changed {
            // Nothing else to build: told here, as a save that does not
            // compile is, since nothing else wakes the application.
            let mut faults = if std::mem::take(&mut self.refused) {
                self.session.take_refused()
            } else {
                Vec::new()
            };
            // Read again, the files say what they said: the error stands.
            faults.extend(self.held.take().into_iter().flatten());
            return if faults.is_empty() {
                Build::NoChange
            } else {
                Build::Failed(faults)
            };
        }
        // What was refused beside the change is told with it.
        self.refused = false;
        let built = self.session.build();
        let held = self.held.take();
        match built {
            Ok(None) => Build::UpToDate,
            Ok(Some(patch)) => Build::Patch {
                patch: Box::new(patch),
                warnings: self
                    .session
                    .warnings()
                    .map(|(key, w)| (key.to_owned(), w.clone()))
                    .collect(),
            },
            // Once only, and not when a reload was asked for.
            Err(faults) if may_wait && held.is_none() => {
                let read = std::mem::take(&mut self.read);
                // What a rescan found is found by the next one.
                self.rescan |= read.is_empty() && !self.session.roots().is_empty();
                self.touched.extend(read);
                self.held = Some(faults);
                Build::Unsettled
            }
            Err(faults) => Build::Failed(faults),
        }
    }

    /// The file `key` for a program that makes an object of it although
    /// no file of the session imports it: [`ReloadSession::provide`].
    pub fn provide(&mut self, key: &str) -> Option<Result<Arc<CompiledFile>, String>> {
        let known = self.session.files().count();
        let file = self.session.provide(key);
        if self.session.files().count() != known {
            // What was read is what a save is told from.
            self.prints.replace(texts(&self.session));
        }
        file
    }

    /// The application applied the patch of this generation.
    pub fn ack(&mut self, generation: u64) {
        self.session.ack(generation);
    }

    /// The application refused the patch of this generation and runs what
    /// it ran.
    pub fn reject(&mut self, generation: u64) {
        self.session.reject(generation);
    }
}

/// Every file of the session by key with its extension and its text, the
/// JavaScript files too.
fn texts(session: &ReloadSession) -> impl Iterator<Item = (&str, Said<'_>)> {
    session
        .files()
        .filter_map(|key| Some((key, session.source(key)?)))
        .chain(session.scripts())
        .map(|(key, text)| (key, (session.dialect(key), text)))
}

/// What a path under a project's root is to a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// Nothing: an editor's swap file, build output.
    Ignore,
    /// A picture an image can show: it is shown again, not compiled.
    Picture,
    /// A QML or JavaScript file, to read again.
    File,
    /// A directory came or went: the files are found again.
    Rescan,
    /// A `qmldir` or a `CMakeLists.txt`: what a module has may differ
    /// although no QML file does.
    Modules,
}

/// The one of `roots` that `path` is under.
#[must_use]
pub fn root_of<'a>(roots: &'a [PathBuf], path: &Path) -> Option<&'a Path> {
    roots
        .iter()
        .find(|root| path.starts_with(root))
        .map(PathBuf::as_path)
}

/// Says what `path` is to the project under `root`. `is_dir` is what the
/// event knew; a path that is gone cannot be asked.
#[must_use]
pub fn classify(root: &Path, path: &Path, is_dir: bool) -> Touch {
    let Ok(relative) = path.strip_prefix(root) else {
        return Touch::Ignore;
    };
    let mut parts: Vec<String> = relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let Some(name) = parts.pop() else {
        // The root itself.
        return Touch::Rescan;
    };
    if parts.iter().any(|dir| skipped_dir(dir)) {
        return Touch::Ignore;
    }
    if is_dir || path.is_dir() {
        return if skipped_dir(&name) {
            Touch::Ignore
        } else {
            Touch::Rescan
        };
    }
    if name == "qmldir" || name == "CMakeLists.txt" {
        return Touch::Modules;
    }
    if name.starts_with('.') {
        return Touch::Ignore;
    }
    if ljos_ir::files::split(&name).is_some() || ljos_front::project::is_script(&name) {
        return Touch::File;
    }
    if ljos_quick::ImageStore::is_picture_file(path) {
        return Touch::Picture;
    }
    if !name.contains('.') && !skipped_dir(&name) && !path.exists() {
        // A directory that was moved away or removed looks like this; the
        // event does not always say which it was.
        return Touch::Rescan;
    }
    Touch::Ignore
}

/// What a picture file is, as far as telling that it changed goes: its
/// length and when it was last written, and on Unix which file it is and
/// when that last changed. A copy that keeps its source's time (`cp -p`,
/// `rsync -a`, an unpacked archive) cannot set those.
type PicturePrint = (u64, Option<std::time::SystemTime>, [i64; 4]);

fn picture_print(path: &Path) -> Option<PicturePrint> {
    let meta = std::fs::metadata(path).ok()?;
    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::MetadataExt as _;
        [
            meta.dev().cast_signed(),
            meta.ino().cast_signed(),
            meta.ctime(),
            meta.ctime_nsec(),
        ]
    };
    #[cfg(not(unix))]
    let file = [0; 4];
    Some((meta.len(), meta.modified().ok(), file))
}

/// Directories the compiler does not look into, so nothing in them is a
/// change: build output, version control, an editor's own.
pub use ljos_compiler::skipped_dir;

/// Every directory under `root` a project's files can be in, `root`
/// first: what a watcher has to watch.
pub fn project_dirs(root: &Path) -> Vec<PathBuf> {
    // More than this is not a QML project but a disk.
    const MAX_DIRS: usize = 4096;
    let mut out = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        if out.len() >= MAX_DIRS {
            break;
        }
        if let Ok(read) = std::fs::read_dir(&dir) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                // `file_type` does not follow links, so a link cannot
                // lead the walk out of the project.
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !skipped_dir(&name) {
                    stack.push(entry.path());
                }
            }
        }
        out.push(dir);
    }
    out.sort();
    out
}
