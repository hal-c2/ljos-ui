//! Dev reload on the compiler's side (ARCHITECTURE.md §12.1): what changed
//! between two compilations of a project, as a [`ReloadPatch`], and the
//! [`ReloadSession`] that keeps a project compiled while its files change.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use ljos_front::AnyOracle;
use ljos_front::project::{is_script, is_shader};
use ljos_ir::{CompiledFile, ReloadPatch};

use crate::alias::{self, AliasError, Aliases, Mount};
use crate::confine::{ReadError, Refusal, UserDir};
use crate::sources::PackSources;
use crate::{Diagnostic, Error, Project, Severity, compile_file, reload_lint};

/// The compiled files of a project, by key.
pub type FileSet = BTreeMap<String, Arc<CompiledFile>>;

mod diff;

pub use diff::{diff, diff_file};

/// Something wrong with a file, where a developer finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileFault {
    /// The file's path from the project's root, with `.qml` (or the
    /// script's own suffix).
    pub file: String,
    /// 1-based; 0 when the place is not known.
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl std::fmt::Display for CompileFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file, self.line, self.column, self.message
        )
    }
}

impl CompileFault {
    /// Why the file cannot be made, as a loader says it after the file's
    /// URL ([`crate::failure_reason`]).
    #[must_use]
    /// A fault in a module the file reaches is said after the module's
    /// path: `filter.ts:2:14: …`.
    pub fn reason(&self) -> String {
        if self.line == 0 {
            self.message.clone()
        } else if is_script(&self.file) {
            format!(
                "{}:{}:{}: {}",
                self.file, self.line, self.column, self.message
            )
        } else {
            format!("{}:{}: {}", self.line, self.column, self.message)
        }
    }

    fn of(file: &str, d: &Diagnostic) -> Self {
        Self {
            file: file.to_owned(),
            line: d.span.line,
            column: d.span.column,
            message: d.message.clone(),
        }
    }

    /// `d`, found in the module `module` (its key, with `.ts`).
    fn in_module(module: &str, d: &Diagnostic) -> Self {
        Self {
            file: module.to_owned(),
            line: d.span.line,
            column: d.span.column,
            message: d.message.clone(),
        }
    }
}

/// Each warning of `warnings` with the key of the file it is listed under.
fn keyed(
    warnings: &BTreeMap<String, Vec<CompileFault>>,
) -> impl Iterator<Item = (&str, &CompileFault)> {
    warnings
        .iter()
        .flat_map(|(key, faults)| faults.iter().map(move |f| (key.as_str(), f)))
}

/// A patch offered and not yet answered.
#[derive(Debug)]
struct Pending {
    generation: u64,
    files: FileSet,
    /// The files it runs without.
    failed: BTreeSet<String>,
    /// [`ReloadSession::unrun`] as it was when the patch was built.
    unrun: BTreeMap<String, String>,
    /// The warnings of its files, which run once it is taken.
    warnings: BTreeMap<String, Vec<CompileFault>>,
}

/// A project kept compiled while its files change.
///
/// It knows what the application runs (the set it was last told was
/// applied) and what the files now say, and gives the patch from the one to
/// the other. Only what a change can affect is compiled again: the changed
/// files and the files that name them.
///
/// A file that does not compile when the session starts does not stop it:
/// the application runs without it, as a program that never makes an object
/// of the file runs, and [`failures`](Self::failures) says why it is
/// missing. Such a file stops no later build until it is saved; a save that
/// does not compile is refused, as any other is.
#[derive(Debug)]
pub struct ReloadSession {
    oracle: AnyOracle,
    /// The import path the files are found on, earlier first: one
    /// directory, or the several an application's QML is spread over.
    roots: Vec<PathBuf>,
    /// The modules imported from a directory of their own.
    aliases: Aliases,
    /// The directories outside the roots an alias may name: the ones the
    /// session started with. Fixed, so a watcher watches them all.
    mounts: Vec<Mount>,
    sources: BTreeMap<String, String>,
    project: Project,
    /// What the application runs.
    live: FileSet,
    /// The files the application runs without, because they did not
    /// compile.
    live_failed: BTreeSet<String>,
    /// The files that do not compile now and are let be: they did not
    /// compile in what the application runs either, and were not saved
    /// since.
    failed: BTreeMap<String, Vec<CompileFault>>,
    /// What the sources say, for every file that is not dirty.
    compiled: FileSet,
    dirty: BTreeSet<String>,
    all_dirty: bool,
    /// The names only a running program resolves, at the last build: when
    /// the set changes, every file may compile differently.
    dynamic: Option<HashSet<String>>,
    generation: u64,
    last: u64,
    /// The patch offered and not yet answered: its generation, its
    /// files, the files it runs without, and [`unrun`](Self::unrun) as
    /// it was when it was built.
    pending: Option<Pending>,
    /// The files changed since what the application runs was compiled,
    /// each with the text it runs: what a text is compiled against
    /// ([`compile_text`](Self::compile_text)). A file it does not run, or
    /// one it is given as it is now when it asks, has none.
    unrun: BTreeMap<String, String>,
    warnings: BTreeMap<String, Vec<CompileFault>>,
    /// The warnings of what the application runs: [`warnings`](Self::warnings)
    /// holds a build's before the application takes it, and keeps them
    /// when it refuses it.
    live_warnings: BTreeMap<String, Vec<CompileFault>>,
    /// The scripts saved since the start that do not parse: no build is
    /// offered while one is.
    broken_scripts: BTreeMap<String, CompileFault>,
    /// The component files and the scripts a save since the start left
    /// unreadable ([`Project::unread_file`]): no build is offered while one
    /// is, and what ran of it stays.
    unread: BTreeSet<String>,
    /// The files of an earlier root that cannot be read while a later
    /// root's of the same key is ([`taken`]), by key: told, and holding no
    /// build.
    passed: BTreeMap<String, CompileFault>,
    /// For a session [`open_reaching`](Self::open_reaching): the files
    /// the program was found to reach, which a rescan reaches again. None:
    /// every file of the directory is the session's.
    reached: Option<BTreeSet<String>>,
    /// The files compiled before the session started, by key, which
    /// [`seed`](Self::seed) took for their text.
    seeds: BTreeMap<String, Arc<CompiledFile>>,
    /// The text each seed was compiled from where the session's differs,
    /// until the start: a file whose text does not compile runs its seed.
    seed_texts: BTreeMap<String, String>,
    /// The files whose saved text did not compile when the session
    /// started and which run their seed instead, until they are saved.
    reverted: BTreeSet<String>,
    /// For a session over an application's files with its user's over
    /// them ([`layered`](Self::layered)).
    layer: Option<Layer>,
    /// The extension a file given by [`set_file_as`](Self::set_file_as)
    /// has, for a file that is on no disk.
    named: BTreeMap<String, ljos_ir::Dialect>,
    /// Whether the files in Qt's QML are lowered to Ljós's API
    /// ([`set_compat`](Self::set_compat)). [`sources`](Self::sources) and
    /// what is noted of them are the files as they are written.
    lower: bool,
}

/// The file a key is read from, as the disk has it
/// ([`ReloadSession::on_disk`], [`ReloadSession::named_there`]).
struct OnDisk {
    path: PathBuf,
    /// A file of the other extension is beside it, or beside one passed
    /// over for it, and is not read.
    clashes: bool,
    /// The file of an earlier root that cannot be read, passed over for
    /// this one.
    passed: Option<CompileFault>,
    /// What reading it gave ([`Taken::read`]).
    read: Option<std::io::Result<String>>,
}

/// Which of the files that have one key is read ([`taken`]).
struct Taken {
    /// Its place among them.
    at: usize,
    /// Why the first of them was passed over for it, where it was.
    passed: Option<String>,
    /// What reading it gave, where it had to be read to be chosen: whoever
    /// wants its text has it here, and does not read the file again.
    read: Option<std::io::Result<String>>,
}

/// Which of the files that have one key is read, of `there`, one for each
/// root that has it, the earlier first: the first that can be, as
/// [`Project::load_roots`] finds it. The first where none can be read, or
/// there is one only, which is not read here: whoever reads it says what is
/// wrong with it.
fn taken(there: &[&Path]) -> Taken {
    let first_of_all = |read| Taken {
        at: 0,
        passed: None,
        read,
    };
    let [first, later @ ..] = there else {
        return first_of_all(None);
    };
    if later.is_empty() {
        return first_of_all(None);
    }
    let e = match crate::project::read_source(first) {
        Ok(text) => return first_of_all(Some(Ok(text))),
        Err(e) => e,
    };
    let next = later
        .iter()
        .enumerate()
        .find_map(|(at, path)| Some((at + 1, crate::project::read_source(path).ok()?)));
    match next {
        Some((at, text)) => Taken {
            at,
            passed: Some(crate::project::why_unread(&e)),
            read: Some(Ok(text)),
        },
        None => first_of_all(Some(Err(e))),
    }
}

/// What is wrong with a whole file.
fn whole_file(file: String, message: String) -> CompileFault {
    CompileFault {
        file,
        line: 0,
        column: 0,
        message,
    }
}

/// An application's own files with its user's directory over them.
#[derive(Debug)]
struct Layer {
    dir: UserDir,
    base: Arc<PackSources>,
    /// What was refused since [`ReloadSession::take_refused`] was last
    /// called.
    refused: Vec<Refusal>,
}

impl ReloadSession {
    /// A session over files given by [`set_file`](Self::set_file).
    pub fn in_memory(oracle: impl Into<AnyOracle>) -> Self {
        let oracle = oracle.into();
        Self {
            project: Project::new(oracle.clone()),
            oracle,
            roots: Vec::new(),
            aliases: Aliases::new(),
            mounts: Vec::new(),
            sources: BTreeMap::new(),
            live: FileSet::new(),
            live_failed: BTreeSet::new(),
            failed: BTreeMap::new(),
            compiled: FileSet::new(),
            dirty: BTreeSet::new(),
            all_dirty: true,
            dynamic: None,
            generation: 0,
            last: 0,
            pending: None,
            unrun: BTreeMap::new(),
            warnings: BTreeMap::new(),
            live_warnings: BTreeMap::new(),
            broken_scripts: BTreeMap::new(),
            unread: BTreeSet::new(),
            passed: BTreeMap::new(),
            reached: None,
            seeds: BTreeMap::new(),
            seed_texts: BTreeMap::new(),
            reverted: BTreeSet::new(),
            layer: None,
            named: BTreeMap::new(),
            lower: false,
        }
    }

    /// A session over an application's own files, `base` (what its pack
    /// carries), with the files of its user's directory `dir` over them:
    /// a file of the user's is the application's of the same key, or a
    /// new one. Nothing is read from the disk but the user's directory,
    /// and only through `dir` (`crate::confine`): what it refuses is told
    /// by [`take_refused`](Self::take_refused).
    ///
    /// Every file starts dirty; [`seed`](Self::seed) the ones the
    /// application was built with, and [`start_seeded`](Self::start_seeded)
    /// compiles only what the user's files change.
    pub fn layered(dir: UserDir, base: Arc<PackSources>, oracle: impl Into<AnyOracle>) -> Self {
        Self::layered_with(dir, base, oracle.into(), true)
    }

    /// As [`layered`](Self::layered) with none of the user's files read
    /// yet, for a program whose user's first file comes while it runs:
    /// the next [`rescan`](Self::rescan) reads them, and the build after
    /// it is what they change.
    pub fn layered_base(
        dir: UserDir,
        base: Arc<PackSources>,
        oracle: impl Into<AnyOracle>,
    ) -> Self {
        Self::layered_with(dir, base, oracle.into(), false)
    }

    fn layered_with(dir: UserDir, base: Arc<PackSources>, oracle: AnyOracle, users: bool) -> Self {
        let mut session = Self::in_memory(oracle);
        session.roots = vec![dir.root().to_owned()];
        session.layer = Some(Layer {
            dir,
            base,
            refused: Vec::new(),
        });
        session.all_dirty = false;
        session.rescan_layered(users);
        session
    }

    /// Compiles `text` as the file `key` would be compiled now, against
    /// the files the application runs, with the files `beside` it
    /// ([`crate::compile_text_beside`]): for QML a running program holds
    /// as text (`Qt.createQmlObject`), or a file of a directory it reads
    /// while it runs. A save it was not given, because it did not compile
    /// or the application refused it, is not what the text sees. The
    /// session is left as it was.
    pub fn compile_text(
        &mut self,
        key: &str,
        text: &str,
        beside: &[(String, String)],
    ) -> Result<crate::Compiled, Vec<Diagnostic>> {
        let mut held = Vec::new();
        let mut scripts = Vec::new();
        let unread = self.project.keep_unread_imports();
        // While a patch waits for its answer the application runs what it
        // ran before it: the texts the patch noted are older than the ones
        // noted since, and win.
        let mut runs: BTreeMap<&String, &String> = self.unrun.iter().collect();
        if let Some(pending) = &self.pending {
            runs.extend(&pending.unrun);
        }
        for (at, ran) in runs {
            if is_script(at) {
                let now = self.project.own_script(at).map(str::to_owned);
                if now.as_deref() != Some(ran.as_str()) {
                    self.project.add_script(at, ran.clone());
                    scripts.push((at.as_str(), now));
                }
            } else if self.sources.get(at) != Some(ran) {
                held.push(self.project.hold(at, ran));
            }
        }
        let compiled = crate::compile_text_beside(&mut self.project, key, text, beside);
        for held in held.into_iter().rev() {
            self.project.release(held);
        }
        for (at, now) in scripts.into_iter().rev() {
            match now {
                Some(now) => self.project.add_script(at, now),
                None => self.project.remove_script(at),
            }
        }
        self.project.put_unread_imports(unread);
        compiled
    }

    /// Keeps `ran`, the text of `key` before a change, as what the
    /// application runs of it, unless it changed already since the
    /// application last took a patch. A QML file it does not run is given
    /// as it is when it is asked for ([`provide`](Self::provide)).
    fn note(&mut self, key: &str, ran: Option<&str>) {
        let Some(ran) = ran else {
            return;
        };
        if self.unrun.contains_key(key) {
            return;
        }
        let runs = is_script(key)
            || self.live.contains_key(key)
            || self
                .pending
                .as_ref()
                .is_some_and(|p| p.files.contains_key(key));
        if runs {
            self.unrun.insert(key.to_owned(), ran.to_owned());
        }
    }

    /// Notes the text of the QML file `key` before it changes.
    fn note_source(&mut self, key: &str) {
        let ran = self.sources.get(key).cloned();
        self.note(key, ran.as_deref());
    }

    /// Notes the text of the script `key` before it changes.
    fn note_script(&mut self, key: &str) {
        let ran = self.project.own_script(key).map(str::to_owned);
        self.note(key, ran.as_deref());
    }

    /// Puts back what a patch that was not taken noted: the older text is
    /// the one the application runs.
    fn unrun_back(&mut self, pending: Pending) {
        self.unrun.extend(pending.unrun);
    }

    /// Whether the session is over an application's files with its
    /// user's over them.
    pub fn is_layered(&self) -> bool {
        self.layer.is_some()
    }

    /// The files a user's directory holds: QML, JavaScript and the
    /// `qmldir` that declares a module only the user has. Its other files
    /// (a theme) are not compiled.
    fn users_file(name: &str) -> bool {
        ljos_ir::files::is_component_file(name)
            || is_script(name)
            || name.rsplit('/').next() == Some("qmldir")
    }

    /// Reads the user's directory again over the application's files.
    /// Only what differs from what the session had is dirty, with the
    /// files that named a file that is gone.
    fn rescan_layered(&mut self, users: bool) {
        let Some(layer) = &mut self.layer else {
            return;
        };
        let mut texts = layer.base.files.clone();
        // The keys that have two files of the user's, one of them not read,
        // and the files not read that have their name all the same.
        let mut clashes = Vec::new();
        let mut unreadable = Vec::new();
        let mut unread = Vec::new();
        let mut unread_scripts = Vec::new();
        if users {
            let (mut user, refused) = layer.dir.list(Self::users_file);
            let mut users: BTreeSet<String> = user.keys().cloned().collect();
            let mut not_read = Vec::new();
            for why in &refused {
                let (Refusal::LinkOut(name) | Refusal::Unread(name, _)) = why else {
                    continue;
                };
                users.insert(name.clone());
                not_read.push((name, why));
            }
            not_read.retain(|(name, why)| {
                let Some((key, dialect)) = ljos_ir::files::split(name) else {
                    if is_script(name) {
                        unread_scripts.push(((*name).clone(), why.fault().message));
                        if matches!(why, Refusal::Unread(..)) {
                            unread.push((*name).clone());
                        }
                    }
                    return true;
                };
                if ljos_ir::files::gives_way_to(name, |other| users.contains(other)).is_some() {
                    // It would not be read if it could be.
                    clashes.push(key.to_owned());
                    return false;
                }
                if ljos_ir::files::give_way(&mut user, name) {
                    clashes.push(key.to_owned());
                }
                unreadable.push((key.to_owned(), dialect, why.fault().message));
                if matches!(why, Refusal::Unread(..)) {
                    unread.push(key.to_owned());
                }
                true
            });
            ljos_ir::files::lay_over(&mut texts, user);
            // A file of the running session that is refused now, or cannot
            // be read, keeps the text it ran, as a save that does not
            // compile does. At the start there is none, and the
            // application's file is used.
            for (name, _) in not_read {
                let ran = if is_script(name) {
                    let text = self.project.own_script(name);
                    text.map(|text| (name.clone(), text.to_owned()))
                } else {
                    // What ran may have the other extension.
                    let key = ljos_ir::files::stem(name);
                    let text = self.sources.get(key);
                    text.map(|text| (self.project.file_name(key), text.clone()))
                };
                ljos_ir::files::lay_over(&mut texts, ran);
            }
            // The build tells of those that cannot be read, as of any save
            // that does not compile.
            let refused = refused
                .into_iter()
                .filter(|why| !matches!(why, Refusal::Unread(..)));
            layer.refused.extend(refused);
        }
        let style = layer.base.style.clone();
        // The first scan compares with the application's scripts, which
        // its pack was compiled with: only the user's change anything.
        let old_scripts: BTreeMap<String, String> = if self.sources.is_empty() {
            layer
                .base
                .files
                .iter()
                .filter(|(k, _)| is_script(k))
                .map(|(k, t)| (k.clone(), t.clone()))
                .collect()
        } else {
            self.project
                .own_scripts()
                .map(|(k, t)| (k.to_owned(), t.to_owned()))
                .collect()
        };
        let ran = std::mem::replace(
            &mut self.project,
            Project::load_texts(&texts, style, self.oracle.clone()),
        );
        self.project.set_compat(self.lower);
        for key in clashes {
            self.project.set_clash(&key, true);
        }
        for (key, dialect, why) in unreadable {
            self.project.set_unreadable(&key, Some((dialect, why)));
        }
        for (key, why) in unread_scripts {
            self.project.set_unread_import(&key, Some(why));
        }
        self.note_unread(&ran, unread);
        let sources: BTreeMap<String, String> = self
            .project
            .files()
            .map(|key| {
                let text = self.project.written(key).unwrap_or_default().to_owned();
                (key.to_owned(), text)
            })
            .collect();
        let mut changed = Vec::new();
        for (key, text) in &sources {
            // The extension is the file's API, so the same text under the
            // other one is another file.
            if self.sources.get(key) != Some(text) || ran.dialect(key) != self.project.dialect(key)
            {
                self.dirty.insert(key.clone());
                changed.push(key.clone());
            }
        }
        let gone: Vec<String> = self
            .sources
            .keys()
            .filter(|key| !sources.contains_key(*key))
            .cloned()
            .collect();
        for key in changed.iter().chain(&gone) {
            self.note_source(key);
        }
        self.sources = sources;
        for key in gone {
            self.dirty_namers(&key);
        }
        let project = &self.project;
        self.broken_scripts.retain(|key, _| {
            project
                .script(key)
                .is_some_and(|text| crate::script::syntax_error(text, key).is_some())
        });
        let new_scripts: BTreeMap<String, String> = self
            .project
            .own_scripts()
            .map(|(k, t)| (k.to_owned(), t.to_owned()))
            .collect();
        let changed: BTreeSet<&String> = old_scripts
            .keys()
            .chain(new_scripts.keys())
            .filter(|k| old_scripts.get(*k) != new_scripts.get(*k))
            .collect();
        for key in changed {
            if let Some(text) = new_scripts.get(key) {
                self.check_script(key, text);
            }
            self.note(key, old_scripts.get(key).map(String::as_str));
            self.script_changed(key);
        }
    }

    /// The names of the scripts the user's files change from the
    /// application's, and of the scripts that import those, over and
    /// over: a file whose text names one runs other code than its pack's.
    fn changed_script_names(&self) -> BTreeSet<String> {
        let Some(layer) = &self.layer else {
            return BTreeSet::new();
        };
        let changed = self
            .project
            .own_scripts()
            .filter(|(k, t)| layer.base.files.get(*k).map(String::as_str) != Some(*t))
            .map(|(k, _)| script_name(k).to_owned())
            .collect();
        self.with_importing_scripts(changed)
    }

    /// `names`, scripts' names, with the names of the scripts that name
    /// one of them in their text, over and over. More than import them:
    /// what it finds is only compiled again, which a name too many costs
    /// time and nothing else; what is given up for a script that does not
    /// parse is found by [`importing_scripts`](Self::importing_scripts).
    fn with_importing_scripts(&self, mut changed: BTreeSet<String>) -> BTreeSet<String> {
        let name = |key: &str| script_name(key).to_owned();
        loop {
            let more: Vec<String> = self
                .project
                .scripts()
                .map(|(k, t)| (name(k), t))
                .filter(|(n, t)| {
                    !changed.contains(n) && changed.iter().any(|c| t.contains(c.as_str()))
                })
                .map(|(n, _)| n)
                .collect();
            if more.is_empty() {
                return changed;
            }
            changed.extend(more);
        }
    }

    /// `keys`, scripts' keys, with the keys of the scripts that import
    /// one of them, over and over: by the imports each script has, as
    /// the runtime hands them. A script that does not parse imports
    /// nothing.
    fn importing_scripts(&self, mut keys: BTreeSet<String>) -> BTreeSet<String> {
        let imports: Vec<(String, Vec<String>)> = self
            .project
            .scripts()
            .filter(|(key, _)| !self.broken_scripts.contains_key(*key))
            .map(|(key, text)| {
                let front = self.project.front();
                let imported = crate::script::lower("", key, text, front).imports;
                (
                    key.to_owned(),
                    imported.into_iter().map(|i| i.key).collect(),
                )
            })
            .collect();
        loop {
            let more: Vec<String> = imports
                .iter()
                .filter(|(key, imported)| {
                    !keys.contains(key) && imported.iter().any(|i| keys.contains(i))
                })
                .map(|(key, _)| key.clone())
                .collect();
            if more.is_empty() {
                return keys;
            }
            keys.extend(more);
        }
    }

    /// The keys of the scripts the QML file `key` imports by path, and of
    /// those a `qmldir` lists that it reads: as it compiles now, which may
    /// be another text than its seed's.
    fn scripts_of(&self, key: &str) -> Vec<String> {
        let front = self.project.front();
        let Some(summary) = front.summary(key) else {
            return Vec::new();
        };
        let compiled = self.compiled.get(key).into_iter();
        let listed = compiled
            .flat_map(|file| &file.scripts)
            .map(|script| script.key.clone())
            .filter(|script| front.lists_script(script));
        summary
            .imports
            .iter()
            .filter_map(|import| match &import.source {
                ljos_front::project::Source::Path(path) if is_script(path) => {
                    Some(front.import_dir(key, path))
                }
                _ => None,
            })
            .chain(listed)
            .collect()
    }

    /// Refuses the script `key` while `source` does not parse, as a save
    /// of it is refused.
    fn check_script(&mut self, key: &str, source: &str) {
        match crate::script::syntax_error(source, key) {
            Some((line, column, message)) => {
                let fault = CompileFault {
                    file: key.to_owned(),
                    line,
                    column,
                    message,
                };
                self.broken_scripts.insert(key.to_owned(), fault);
            }
            None => {
                self.broken_scripts.remove(key);
            }
        }
    }

    /// The files were read again where `ran` was read before, and `found`
    /// cannot be: the ones `ran` does not say it of are a save's.
    fn note_unread(&mut self, ran: &Project, found: Vec<String>) {
        let project = &self.project;
        self.unread.retain(|key| project.unread_file(key).is_some());
        let new = found
            .into_iter()
            .filter(|key| ran.unread_file(key) != project.unread_file(key));
        self.unread.extend(new);
    }

    /// The component files and the scripts a save since the start left
    /// unreadable, by key.
    pub fn unread(&self) -> &BTreeSet<String> {
        &self.unread
    }

    /// The faults of [`unread`](Self::unread).
    fn unread_faults(&self) -> impl Iterator<Item = CompileFault> {
        self.unread.iter().filter_map(|key| self.unread_fault(key))
    }

    fn unread_fault(&self, key: &str) -> Option<CompileFault> {
        let (file, why) = self.project.unread_file(key)?;
        Some(whole_file(file, why.to_owned()))
    }

    /// The file `path`, a component file which has the name `key` or the
    /// script `key`, is there and cannot be read, because of `e`: whether
    /// that is news, which the next build tells. What runs of the key stays,
    /// and the file of the other extension beside a component file is not
    /// read for it.
    pub fn set_unread(&mut self, key: &str, path: &Path, e: &std::io::Error) -> bool {
        let why = crate::project::why_unread(e);
        let known = if is_script(key) {
            let known = self.project.unread_import(key) == Some(why.as_str());
            self.project.set_unread_import(key, Some(why));
            known
        } else {
            let Some(dialect) = ljos_ir::Dialect::of(&path.to_string_lossy()) else {
                return false;
            };
            let plain = crate::project::plain_of(key);
            let dir = ljos_front::project::directory(plain.as_deref().unwrap_or(key));
            if !self.project.has_read(dir) {
                return false;
            }
            let known = self.project.unreadable(key) == Some((dialect, why.as_str()));
            self.project.set_unreadable(key, Some((dialect, why)));
            known
        };
        // A refusal is told by `take_refused`.
        let refused =
            e.kind() == std::io::ErrorKind::PermissionDenied && e.raw_os_error().is_none();
        !known && !refused && self.unread.insert(key.to_owned())
    }

    /// The file of `key` can be read again, or is gone: whether the build
    /// was held for it.
    pub fn read_again(&mut self, key: &str) -> bool {
        self.project.set_unreadable(key, None);
        self.project.set_unread_import(key, None);
        self.unread.remove(key)
    }

    /// Marks dirty every file whose text names the file `key`, which
    /// changed or is gone. A form is named without its `.ui`.
    fn dirty_namers(&mut self, key: &str) {
        let name = ljos_ir::files::component_name(key);
        for (other, source) in &self.sources {
            if source.contains(name) {
                self.dirty.insert(other.clone());
            }
        }
    }

    /// The text of the file at `path`, a path of the session's: through
    /// the user's directory's checks for a [`layered`](Self::layered)
    /// session, where what is refused is told by
    /// [`take_refused`](Self::take_refused) and reads as
    /// [`PermissionDenied`](std::io::ErrorKind::PermissionDenied). A
    /// refused save is a fault as a broken one is: what runs is kept, and
    /// only a file that is gone ([`NotFound`](std::io::ErrorKind::NotFound))
    /// gives way to the application's own. Any other session follows no
    /// link of a component file or a script, as its first reading did not;
    /// a theme, which is no part of the compile, may be one.
    pub fn read_file(&mut self, path: &Path) -> std::io::Result<String> {
        let Some(layer) = &mut self.layer else {
            return if crate::project::is_component_path(path) || is_script(&path.to_string_lossy())
            {
                crate::project::read_source(path)
            } else {
                std::fs::read_to_string(path)
            };
        };
        match layer.dir.read(path) {
            Ok(text) => Ok(text),
            Err(ReadError::Io(e)) => Err(e),
            Err(ReadError::Refused(why)) => {
                let message = why.to_string();
                layer.refused.push(why);
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    message,
                ))
            }
        }
    }

    /// What the user's directory refused since the last call, as faults
    /// a host tells.
    pub fn take_refused(&mut self) -> Vec<CompileFault> {
        self.layer
            .as_mut()
            .map(|layer| layer.refused.drain(..).map(|r| r.fault()).collect())
            .unwrap_or_default()
    }

    /// Records `why` as refused, for a host that refused an address
    /// itself (the engine's source); told with the rest.
    pub fn refuse(&mut self, why: Refusal) {
        if let Some(layer) = &mut self.layer {
            layer.refused.push(why);
        }
    }

    /// Takes `file`, compiled before the session started (an
    /// application's pack), as what `key` compiles to when its text is
    /// `source`: true when `file` was compiled from that text (its
    /// [`CompiledFile::source_hash`]). The session then compiles the key
    /// only once something it depends on changes. A file compiled from
    /// another text is not taken, and the key is compiled at the start.
    pub fn seed(&mut self, key: &str, source: &str, file: Arc<CompiledFile>) -> bool {
        if blake3::hash(source.as_bytes()).as_bytes() != &file.source_hash {
            return false;
        }
        self.seeds.insert(key.to_owned(), file.clone());
        if self.sources.get(key).map(String::as_str) != Some(source) {
            self.seed_texts.insert(key.to_owned(), source.to_owned());
        }
        // A file that imports a script the user changed is compiled
        // again, though its own text is the one its pack was built from. One
        // that reads a script a `qmldir` lists has it, and not its name.
        let changed = self.changed_script_names();
        let stale = changed.iter().any(|name| source.contains(name.as_str()))
            || file
                .scripts
                .iter()
                .any(|script| changed.contains(script_name(&script.key)));
        // The user's file may say the same under the other extension, which
        // is another API.
        let same = self.sources.get(key).map(String::as_str) == Some(source)
            && self.project.dialect(key) == file.dialect;
        if !stale && same {
            self.compiled.insert(key.to_owned(), file);
            self.dirty.remove(key);
        }
        true
    }

    /// Starts from the [`seed`](Self::seed)ed files, at generation 0:
    /// only the files without a seed of their text, and those that depend
    /// on them, are compiled. A seeded file whose text does not compile
    /// runs its seed until it is saved again; one with no seed is left
    /// out, as [`start`](Self::start) leaves it. Both are told in what
    /// comes back.
    pub fn start_seeded(&mut self) -> Vec<CompileFault> {
        let dynamic = self.project.front().dynamic_names(self.project.oracle());
        self.dynamic.get_or_insert(dynamic);
        self.all_dirty = false;
        if let Err(faults) = self.compile_dirty(true) {
            unreachable!("a start lets every file fail: {faults:?}");
        }
        let mut faults = Vec::new();
        for (key, errors) in &self.failed {
            tell(&mut faults, errors.iter().cloned());
            if let Some(seed) = self.seeds.get(key) {
                self.compiled.insert(key.clone(), seed.clone());
                self.reverted.insert(key.clone());
            }
        }
        // A user's script that does not parse: what imports it, itself or
        // through another script, runs its seed, with the application's
        // scripts, until it is saved again.
        // Found by what each file imports, not by the names its text
        // holds: a valid file of the user's is not given up for a comment.
        tell(&mut faults, self.broken_scripts.values().cloned());
        // A file that cannot be read has no text to run: the application's
        // is used, and holds no later build.
        tell(&mut faults, self.unread_faults());
        self.unread.clear();
        if !self.broken_scripts.is_empty() {
            let broken = self.importing_scripts(self.broken_scripts.keys().cloned().collect());
            let importers: Vec<String> = self
                .seeds
                .keys()
                .filter(|key| self.sources.contains_key(*key))
                .filter(|key| self.scripts_of(key).iter().any(|s| broken.contains(s)))
                .cloned()
                .collect();
            for key in importers {
                self.compiled.insert(key.clone(), self.seeds[&key].clone());
                self.reverted.insert(key);
            }
        }
        let reverted = &self.reverted;
        self.failed.retain(|key, _| !reverted.contains(key));
        self.live = self.compiled.clone();
        self.live_failed = self.failed.keys().cloned().collect();
        self.live_warnings = self.warnings.clone();
        self.pending = None;
        // A file that runs its seed runs the text the seed was built from,
        // and a broken script the application's own.
        self.unrun.clear();
        for (key, text) in std::mem::take(&mut self.seed_texts) {
            if self.reverted.contains(&key) {
                self.unrun.insert(key, text);
            }
        }
        if let Some(layer) = &self.layer {
            for key in self.broken_scripts.keys() {
                if let Some(text) = layer.base.files.get(key) {
                    self.unrun.insert(key.clone(), text.clone());
                }
            }
        }
        faults
    }

    /// Chooses the style behind `import QtQuick.Controls`, as a program
    /// chooses one when it starts: for a session whose files are given,
    /// which reads no configuration. Every file compiles again.
    pub fn set_controls_style(&mut self, style: Option<ljos_front::project::ControlsStyle>) {
        self.project.set_controls_style(style);
        self.all_dirty = true;
    }

    /// Lowers each file in Qt's QML to Ljós's API before it compiles, at
    /// the start and after every save ([`Project::set_compat`]): the
    /// session's files are what `ljos migrate` would write, and
    /// [`source`](Self::source) what they were given as. Every file
    /// compiles again.
    pub fn set_compat(&mut self, lower: bool) {
        self.lower = lower;
        self.project.set_compat(lower);
        self.all_dirty = true;
    }

    /// A session over every QML file under `root`, as [`Project::load`]
    /// finds them.
    pub fn open(root: &Path, oracle: impl Into<AnyOracle>) -> Result<Self, Error> {
        let mut session = Self::in_memory(oracle);
        session.roots = vec![root.to_owned()];
        session.rescan()?;
        Ok(session)
    }

    /// A session over every QML file under each of `roots`, as
    /// [`Project::load_roots`] finds them: a file of one root may import
    /// a module of another, and where two have a file of one key the
    /// earlier root's is the one compiled.
    pub fn open_roots(roots: &[&Path], oracle: impl Into<AnyOracle>) -> Result<Self, Error> {
        Self::open_roots_aliased(roots, Aliases::new(), oracle)
    }

    /// As [`open_roots`](Self::open_roots), with each module of `aliases`
    /// imported from its directory ([`set_aliases`](Self::set_aliases)).
    /// An aliased directory under none of the roots is read under a key of
    /// its own, and is one a later alias may name.
    pub fn open_roots_aliased(
        roots: &[&Path],
        aliases: Aliases,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, Error> {
        let mut session = Self::in_memory(oracle);
        session.roots = roots.iter().map(|r| (*r).to_owned()).collect();
        session.mounts = alias::mounts(&session.roots, &aliases);
        session.aliases = aliases;
        session.rescan()?;
        Ok(session)
    }

    /// A session over the files under `root` that the file `entry` (a
    /// key) reaches, as a program loads them ([`Project::reach`]): a file
    /// nothing reaches is not read, compiled or told of. A save that
    /// imports more reads more, and so does a file the program makes an
    /// object of when it runs ([`provide`](Self::provide)).
    pub fn open_reaching(
        root: &Path,
        entry: &str,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, Error> {
        Self::open_reaching_aliased(root, entry, Aliases::new(), oracle)
    }

    /// As [`open_reaching`](Self::open_reaching), with each module of
    /// `aliases` imported from its directory, as
    /// [`open_roots_aliased`](Self::open_roots_aliased).
    pub fn open_reaching_aliased(
        root: &Path,
        entry: &str,
        aliases: Aliases,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, Error> {
        let mut session = Self::in_memory(oracle);
        session.roots = vec![root.to_owned()];
        session.mounts = alias::mounts(&session.roots, &aliases);
        session.aliases = aliases;
        session.reached = Some(BTreeSet::from([entry.to_owned()]));
        session.rescan()?;
        Ok(session)
    }

    /// The modules imported from a directory of their own.
    pub fn aliases(&self) -> &Aliases {
        &self.aliases
    }

    /// Imports each module of `aliases` from its directory, and the rest
    /// from the import path, from the next [`rescan`](Self::rescan) on.
    /// A directory has to be inside a root, or one the session started
    /// with.
    ///
    /// # Errors
    /// [`AliasError::Outside`] for a directory that is neither; nothing
    /// changes then.
    pub fn set_aliases(&mut self, aliases: Aliases) -> Result<(), AliasError> {
        for (_, dir) in aliases.iter() {
            let mounted = self.mounts.iter().any(|m| m.dir == dir);
            if !mounted && alias::inside(&self.roots, dir).is_none() {
                return Err(AliasError::Outside {
                    dir: dir.to_owned(),
                });
            }
        }
        self.aliases = aliases;
        Ok(())
    }

    /// Every directory the session's files may be in: the roots, earlier
    /// first, then the directories outside them an alias may name.
    pub fn places(&self) -> Vec<PathBuf> {
        let mounts = self.mounts.iter().map(|m| m.dir.clone());
        self.roots.iter().cloned().chain(mounts).collect()
    }

    /// The directories outside the roots an alias may name, with the keys
    /// their files have while one does.
    pub fn mounts(&self) -> &[Mount] {
        &self.mounts
    }

    /// The mounts an alias names now.
    fn active_mounts(&self) -> impl Iterator<Item = &Mount> {
        self.mounts
            .iter()
            .filter(|m| self.aliases.iter().any(|(_, dir)| dir == m.dir))
    }

    /// The directory of a session made by [`open`](Self::open); the
    /// first of [`open_roots`](Self::open_roots)'.
    pub fn root(&self) -> Option<&Path> {
        self.roots.first().map(PathBuf::as_path)
    }

    /// Every directory the session's files are found in, earlier first.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Reads the directory again: for a file that was added or removed, and
    /// for a `qmldir` or a `CMakeLists.txt` that changed what a module has.
    pub fn rescan(&mut self) -> Result<(), Error> {
        if self.layer.is_some() {
            self.rescan_layered(true);
            return Ok(());
        }
        let Some(root) = self.roots.first().cloned() else {
            return Ok(());
        };
        let old_scripts: BTreeMap<String, String> = self
            .project
            .own_scripts()
            .map(|(k, t)| (k.to_owned(), t.to_owned()))
            .collect();
        let project = match &self.reached {
            Some(reached) => {
                let mut project =
                    Project::open_aliased(&root, &self.aliases, &self.mounts, self.oracle.clone())?;
                for key in reached {
                    project.reach(key);
                }
                project
            }
            None => {
                let roots: Vec<&Path> = self.roots.iter().map(PathBuf::as_path).collect();
                Project::load_roots_aliased(
                    &roots,
                    &self.aliases,
                    &self.mounts,
                    self.oracle.clone(),
                )?
            }
        };
        let ran = std::mem::replace(&mut self.project, project);
        self.project.set_compat(self.lower);
        // What a later root has a file for is told and holds no build.
        self.passed.clear();
        for key in self.passed_over() {
            self.look_beside(&key);
        }
        // A shader or declarations that cannot be read are said and hold
        // no build: no save of one is watched for, to say it is mended.
        let scripts = self.project.unread_imports().map(|(key, _)| key);
        let unread = self
            .project
            .unreadable_keys()
            .chain(scripts.filter(|key| is_script(key)))
            .map(str::to_owned)
            .collect();
        self.note_unread(&ran, unread);
        // A broken script stays refused until it is mended or gone.
        let project = &self.project;
        self.broken_scripts.retain(|key, _| {
            project
                .script(key)
                .is_some_and(|text| crate::script::syntax_error(text, key).is_some())
        });
        let sources: BTreeMap<String, String> = self
            .project
            .files()
            .map(|key| {
                let text = self.project.written(key).unwrap_or_default().to_owned();
                (key.to_owned(), text)
            })
            .collect();
        let old: Vec<(String, String)> = self
            .sources
            .iter()
            .filter(|(key, text)| sources.get(*key) != Some(*text))
            .map(|(k, t)| (k.clone(), t.clone()))
            .chain(
                old_scripts
                    .into_iter()
                    .filter(|(key, text)| self.project.own_script(key) != Some(text.as_str())),
            )
            .collect();
        for (key, text) in old {
            self.note(&key, Some(&text));
        }
        self.sources = sources;
        self.all_dirty = true;
        Ok(())
    }

    /// The key of a path under the session's root: its path from there
    /// without `.qml` or `.ljos`, or with its suffix for a JavaScript file.
    /// None for a path that is neither of the project.
    pub fn key_of(&self, path: &Path) -> Option<String> {
        self.key_at(path)
    }

    /// Which extension the file `key` has: `.ljos` for one read from a
    /// `.ljos` file (docs/DIALECT.md §4.23), else `.qml`.
    pub fn dialect(&self, key: &str) -> ljos_ir::Dialect {
        self.project.dialect(key)
    }

    fn key_at(&self, path: &Path) -> Option<String> {
        // A directory an alias does not name now is none of the project's.
        let text = match self.mounts.iter().find(|m| path.starts_with(&m.dir)) {
            Some(_) => self.active_mounts().find_map(|m| m.key_of(path))?,
            // A user's module is named from the modules' directory.
            None if self.layer.is_some() => {
                self.layer.as_ref().and_then(|l| l.dir.name_of(path).ok())?
            }
            None => {
                let relative = self
                    .roots
                    .iter()
                    .find_map(|root| path.strip_prefix(root).ok())?;
                relative.to_string_lossy().replace('\\', "/")
            }
        };
        if is_script(&text) {
            return Some(text);
        }
        ljos_ir::files::split(&text).map(|(key, _)| key.to_owned())
    }

    /// The file the text of `key` is read from: the one a run reads
    /// ([`ljos_ir::files`]) under the first root that has one of either
    /// extension, as the compiler finds it, so a save to a file another
    /// hides is no change, and the file that was hidden is what a key has
    /// once the one before it is gone. None for a session over files in
    /// memory.
    pub fn path_of(&self, key: &str) -> Option<PathBuf> {
        if is_script(key) {
            return self.path_named(key);
        }
        match self.on_disk(key) {
            Some(file) => Some(file.path),
            None => self.path_named(&self.project.file_name(key)),
        }
    }

    /// Where a file of this name may be, the place that is read first
    /// first.
    fn paths_named(&self, name: &str) -> Vec<PathBuf> {
        if let Some(path) = self.mounts.iter().find_map(|m| m.path_of(name)) {
            return vec![path];
        }
        if let Some(layer) = &self.layer {
            return vec![layer.dir.path_of(name)];
        }
        self.roots.iter().map(|root| root.join(name)).collect()
    }

    /// Whether a file is at `path`. A link is one wherever it leads, as it
    /// is not followed; a user's is, within their directory, so one that
    /// leads nowhere is no file.
    fn is_there(&self, path: &Path) -> bool {
        path.is_file() || (self.layer.is_none() && path.is_symlink())
    }

    /// The one of [`paths_named`](Self::paths_named) that is read
    /// ([`taken`]), else where it would be.
    fn named_there(&self, name: &str) -> Option<OnDisk> {
        let paths = self.paths_named(name);
        let there: Vec<&Path> = paths
            .iter()
            .map(PathBuf::as_path)
            .filter(|path| self.is_there(path))
            .collect();
        let taken = taken(&there);
        let path = there
            .get(taken.at)
            .copied()
            .or(paths.first().map(PathBuf::as_path))?;
        Some(OnDisk {
            path: path.to_owned(),
            clashes: false,
            passed: taken.passed.map(|why| whole_file(name.to_owned(), why)),
            read: taken.read,
        })
    }

    /// The path [`named_there`](Self::named_there) gives.
    fn path_named(&self, name: &str) -> Option<PathBuf> {
        self.named_there(name).map(|file| file.path)
    }

    /// The component file `key` as it is on the disk now: of the files of
    /// either extension, the one that is read in each place
    /// ([`ljos_ir::files`]), and of the places the one [`taken`].
    fn on_disk(&self, key: &str) -> Option<OnDisk> {
        let named = ljos_ir::Dialect::READ_ORDER
            .map(|dialect| (dialect, self.paths_named(&dialect.file_name(key))));
        // Each place's file, and whether one is left for it.
        let there: Vec<(ljos_ir::Dialect, &Path, bool)> = (0..named[0].1.len())
            .filter_map(|place| {
                let mut here = named
                    .iter()
                    .map(|(dialect, paths)| (*dialect, paths[place].as_path()))
                    .filter(|(_, path)| self.is_there(path));
                let (dialect, path) = here.next()?;
                Some((dialect, path, here.next().is_some()))
            })
            .collect();
        let paths: Vec<&Path> = there.iter().map(|(_, path, _)| *path).collect();
        let taken = taken(&paths);
        let (_, path, _) = *there.get(taken.at)?;
        Some(OnDisk {
            path: path.to_owned(),
            clashes: there[..=taken.at].iter().any(|(_, _, left)| *left),
            passed: taken
                .passed
                .map(|why| whole_file(there[0].0.file_name(key), why)),
            read: taken.read,
        })
    }

    /// The extension the file `key` has once it is saved: that of the file
    /// a run reads from the disk, else `named`, for a file on none, else
    /// the one [`set_file_as`](Self::set_file_as) last named, else what the
    /// session last had, for a file given by [`set_file`](Self::set_file)
    /// alone.
    pub fn saved_dialect(&self, key: &str, named: Option<ljos_ir::Dialect>) -> ljos_ir::Dialect {
        self.on_disk(key)
            .and_then(|file| ljos_ir::Dialect::of(&file.path.to_string_lossy()))
            .or(named)
            .or_else(|| self.named.get(key).copied())
            .unwrap_or_else(|| self.project.dialect(key))
    }

    /// The keys of the files that could not be read and that a later root
    /// has a file for, as the project was just read.
    fn passed_over(&self) -> Vec<String> {
        let project = &self.project;
        let components = project.unreadable_keys().filter(|key| project.holds(key));
        // An import a later root has is no longer unread.
        let imports = project
            .left_out()
            .filter(|(key, path, _)| {
                ljos_ir::Dialect::of(&path.to_string_lossy()).is_none()
                    && project.unread_import(key).is_none()
            })
            .map(|(key, ..)| key);
        components.chain(imports).map(str::to_owned).collect()
    }

    /// Looks at what else has the name of the file `key` on the disk, for a
    /// save that may be of a file no one reads: whether it is
    /// [`left_out`](Self::left_out) from here on.
    pub fn look_beside(&mut self, key: &str) {
        self.look(key);
    }

    /// The file a save of `key` is read from ([`path_of`](Self::path_of))
    /// and what reading it gives ([`read_file`](Self::read_file)), after
    /// [`look_beside`](Self::look_beside). To choose between the files of
    /// several roots is to read them, so whoever wants the text asks for it
    /// here, where each is read once. None for a session over files in
    /// memory.
    pub fn read_saved(&mut self, key: &str) -> Option<(PathBuf, std::io::Result<String>)> {
        let (path, read) = match self.look(key) {
            Some(file) => (file.path, file.read),
            None => (self.path_named(&self.project.file_name(key))?, None),
        };
        // One that is alone was not read: a user's is, through the checks
        // of their directory.
        let text = read.unwrap_or_else(|| self.read_file(&path));
        Some((path, text))
    }

    /// [`look_beside`](Self::look_beside), and the file it found.
    fn look(&mut self, key: &str) -> Option<OnDisk> {
        if is_script(key) || is_shader(key) || crate::is_declarations(key) {
            let file = self.named_there(key);
            self.pass_over(key, file.as_ref().and_then(|file| file.passed.clone()));
            return file;
        }
        let file = self.on_disk(key);
        self.look_at(key, file.as_ref());
        file
    }

    /// [`look_beside`](Self::look_beside) for a component file, `file` the
    /// one that has the key.
    fn look_at(&mut self, key: &str, file: Option<&OnDisk>) {
        let plain = crate::project::plain_of(key);
        let dir = ljos_front::project::directory(plain.as_deref().unwrap_or(key));
        if !self.project.has_read(dir) {
            return;
        }
        let passed = file.and_then(|file| file.passed.clone());
        if passed.is_some() {
            // The key has a file that can be read.
            self.project.set_unreadable(key, None);
        }
        self.pass_over(key, passed);
        let clashes = match (file, &self.layer) {
            (Some(file), _) => file.clashes,
            // The user has none: the application's own.
            (None, Some(layer)) => ljos_ir::Dialect::READ_ORDER
                .iter()
                .all(|dialect| layer.base.files.contains_key(&dialect.file_name(key))),
            (None, None) => false,
        };
        self.project.set_clash(key, clashes);
    }

    /// Says what of `key` is [`passed`](Self::passed) over now.
    fn pass_over(&mut self, key: &str, passed: Option<CompileFault>) {
        match passed {
            Some(fault) => self.passed.insert(key.to_owned(), fault),
            None => self.passed.remove(key),
        };
    }

    /// The files that are not read, each with why, for the host to say:
    /// `Card.qml` beside `Card.ljos` ([`ljos_ir::files`]), a file that could
    /// not be read when the session started, and one that cannot be while a
    /// later root's of its name is read. A layered session tells the second
    /// as faults ([`start_seeded`](Self::start_seeded)), and one a save left
    /// unreadable, with no other of its name, is a fault of the build.
    pub fn left_out(&self) -> Vec<CompileFault> {
        let beside = self.project.clashes().map(|key| {
            let read = ljos_ir::Dialect::Ljos.file_name(key);
            let unreadable = self.project.unreadable(key).map(|(_, why)| why);
            let passed = self.passed.get(key).filter(|fault| fault.file == read);
            let why = unreadable.or(passed.map(|fault| fault.message.as_str()));
            whole_file(
                ljos_ir::Dialect::Qml.file_name(key),
                ljos_ir::files::left_for(&read, why),
            )
        });
        let unread = self
            .project
            .unreadable_keys()
            .chain(self.project.unread_imports().map(|(key, _)| key))
            .filter(|key| self.layer.is_none() && !self.unread.contains(*key))
            .filter_map(|key| Some((key, self.unread_fault(key)?)));
        let passed = self
            .passed
            .iter()
            .map(|(key, fault)| (key.as_str(), fault.clone()));
        // The components first, then what they import.
        let whole: BTreeMap<(bool, &str), CompileFault> = unread
            .chain(passed)
            .map(|(key, fault)| ((ljos_ir::Dialect::of(&fault.file).is_none(), key), fault))
            .collect();
        beside.chain(whole.into_values()).collect()
    }

    /// As [`set_file`](Self::set_file) for a file on no disk whose name
    /// says its extension: `Main.ljos` is Ljós's API whatever it imports
    /// (docs/DIALECT.md §4.23). A file on disk keeps the extension it has
    /// there.
    pub fn set_file_as(&mut self, key: &str, dialect: ljos_ir::Dialect, source: impl Into<String>) {
        self.named.insert(key.to_owned(), dialect);
        self.set_file(key, source);
    }

    /// The file `key` now has this text. Whether it is new or not. A key
    /// ending in `.js` or `.mjs` is a JavaScript file.
    pub fn set_file(&mut self, key: &str, source: impl Into<String>) {
        self.set_text(key, None, source.into());
    }

    /// As [`set_file`](Self::set_file) for the text of a component file
    /// just read ([`read_saved`](Self::read_saved)), `dialect` the extension
    /// of the file it was read from: the disk is not asked for it again.
    pub fn set_file_read(
        &mut self,
        key: &str,
        dialect: ljos_ir::Dialect,
        source: impl Into<String>,
    ) {
        self.set_text(key, Some(dialect), source.into());
    }

    fn set_text(&mut self, key: &str, read_as: Option<ljos_ir::Dialect>, source: String) {
        self.read_again(key);
        if is_script(key) {
            if self.project.own_script(key) != Some(source.as_str()) {
                self.check_script(key, &source);
                self.note_script(key);
                self.project.add_script(key, source);
                self.script_changed(key);
            }
            return;
        }
        // Rederived on every change, as `Project::add_file` does: a file
        // renamed from `.qml` to `.ljos` keeps its key but not its API.
        let dialect = read_as.unwrap_or_else(|| self.saved_dialect(key, None));
        if self.sources.get(key) == Some(&source) && self.project.dialect(key) == dialect {
            return;
        }
        // A file in a selector's directory is compiled only as the file it
        // may be in the place of.
        let plain = crate::project::plain_of(key);
        if !self.project.has_read(ljos_front::project::directory(
            plain.as_deref().unwrap_or(key),
        )) {
            // Nothing reaches it: it is read from the disk when something
            // does.
            return;
        }
        if let Some(plain) = plain {
            self.note_source(&plain);
            self.project.add(key, source);
            if let Some(text) = self.project.written(&plain).map(str::to_owned) {
                self.sources.insert(plain.clone(), text);
                self.touch(&plain);
            }
            return;
        }
        if !self.sources.contains_key(key) {
            if self.layer.is_some() {
                // A user's new file: the files that name it are the ones
                // waiting for it.
                self.dirty_namers(key);
            } else {
                // Any file may have been waiting for a type of this name.
                self.all_dirty = true;
            }
        }
        self.note_source(key);
        self.project.add_as(key, dialect, source.as_str());
        self.sources.insert(key.to_owned(), source);
        self.touch(key);
        // It may import what nothing did before, and a file may have been
        // waiting for a type of a name read with it.
        for new in self.settle(key) {
            self.dirty.insert(new);
            self.all_dirty = true;
        }
    }

    /// Reads what `key` reaches that the session did not have: the keys
    /// read.
    fn settle(&mut self, key: &str) -> Vec<String> {
        let read = self.project.reach(key);
        for new in &read {
            let text = self.project.written(new).unwrap_or_default().to_owned();
            self.sources.insert(new.clone(), text);
        }
        read
    }

    /// The file `key` for a program that makes an object of it although
    /// nothing the session has imports it: a `Loader` or
    /// `Qt.createComponent` given its URL. It is read with what it
    /// reaches and compiled, and the application runs it from then on, so
    /// a save of it reloads. None when there is no such file, `Err` with
    /// why when it does not compile.
    pub fn provide(&mut self, key: &str) -> Option<Result<Arc<CompiledFile>, String>> {
        if let Some(file) = self.live.get(key) {
            return Some(Ok(file.clone()));
        }
        if self.live_failed.contains(key) {
            let first = self.failed.get(key).and_then(|f| f.first());
            return Some(Err(first.map_or_else(String::new, CompileFault::reason)));
        }
        // What runs was compiled without these files, as Qt's would be:
        // nothing is compiled again for them until a save.
        self.settle(key);
        if !self.sources.contains_key(key) {
            return None;
        }
        if let Some(reached) = &mut self.reached {
            reached.insert(key.to_owned());
        }
        // It runs as it is now from here on.
        self.unrun.remove(key);
        if let Some(pending) = &mut self.pending {
            pending.unrun.remove(key);
        }
        let compiled = self.compile_one(key);
        let pending = self
            .pending
            .as_mut()
            .map(|p| (&mut p.files, &mut p.failed, &mut p.warnings));
        match compiled {
            Ok((file, warnings)) => {
                self.live.insert(key.to_owned(), file.clone());
                self.compiled.insert(key.to_owned(), file.clone());
                // It runs from now, whether or not a patch is taken.
                self.live_warnings.insert(key.to_owned(), warnings.clone());
                if let Some((files, _, pending_warnings)) = pending {
                    files.insert(key.to_owned(), file.clone());
                    pending_warnings.insert(key.to_owned(), warnings.clone());
                }
                self.warnings.insert(key.to_owned(), warnings);
                Some(Ok(file))
            }
            Err(errors) => {
                let reason = errors
                    .first()
                    .map_or_else(String::new, CompileFault::reason);
                self.live_failed.insert(key.to_owned());
                self.failed.insert(key.to_owned(), errors);
                if let Some((_, failed, _)) = pending {
                    failed.insert(key.to_owned());
                }
                Some(Err(reason))
            }
        }
    }

    /// The file `key` is gone.
    pub fn remove_file(&mut self, key: &str) {
        self.read_again(key);
        if let Some(layer) = &self.layer {
            // The user's file is gone: the application's own is back.
            let names = if is_script(key) {
                vec![key.to_owned()]
            } else {
                ljos_ir::Dialect::READ_ORDER
                    .iter()
                    .map(|dialect| dialect.file_name(key))
                    .collect()
            };
            if let Some((name, text)) = names
                .iter()
                .find_map(|name| Some((name, layer.base.files.get(name)?)))
                .map(|(name, text)| (name.clone(), text.clone()))
            {
                // The application's file comes back with its own extension,
                // not the one the user's file had.
                match ljos_ir::files::split(&name) {
                    Some((_, dialect)) => self.set_file_as(key, dialect, text),
                    None => self.set_file(key, text),
                }
                return;
            }
        }
        // A file named again later takes the extension it is named with.
        self.named.remove(key);
        if is_script(key) {
            self.broken_scripts.remove(key);
            if self.project.own_script(key).is_some() {
                self.note_script(key);
                self.project.remove_script(key);
                self.script_changed(key);
            }
            return;
        }
        if let Some(plain) = crate::project::plain_of(key) {
            self.note_source(&plain);
            self.project.remove(key);
            if let Some(text) = self.project.written(&plain).map(str::to_owned) {
                self.sources.insert(plain.clone(), text);
                self.touch(&plain);
            }
            return;
        }
        if !self.sources.contains_key(key) {
            return;
        }
        self.note_source(key);
        self.sources.remove(key);
        if self.layer.is_some() {
            self.project.remove(key);
            self.dirty_namers(key);
            self.all_dirty |= self.lower;
            return;
        }
        if self.reached.is_some() || !self.roots.is_empty() {
            // What its tree or its directories say of the modules is kept.
            self.project.remove(key);
            self.all_dirty = true;
            return;
        }
        // A project cannot forget a file, so it is made again without it.
        // A module's types come from the directory, which a session over
        // files in memory does not have.
        let mut project = Project::new(self.oracle.clone());
        project.set_controls_style(self.project.front().controls_style().cloned());
        for (key, source) in self.project.variants() {
            project.add_as(key, self.project.dialect(key), source);
        }
        for (key, source) in &self.sources {
            project.add_as(key, self.project.dialect(key), source.as_str());
        }
        for (path, text) in self.project.own_scripts() {
            project.add_script(path, text);
        }
        for (path, text) in self.project.declarations() {
            project.add_declarations(path, text);
        }
        project.set_compat(self.lower);
        self.project = project;
        self.all_dirty = true;
    }

    /// The text of a file as the session was given it, a JavaScript file's
    /// too.
    pub fn source(&self, key: &str) -> Option<&str> {
        if is_script(key) {
            return self.project.own_script(key);
        }
        self.sources.get(key).map(String::as_str)
    }

    /// The JavaScript files the session was given: their keys and their
    /// text.
    pub fn scripts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.project.own_scripts()
    }

    /// The file `key` is another text now, and is compiled again. Where
    /// the files are lowered it says how the files that name it, those it
    /// names and those named with them are lowered too, so then every file
    /// is: one that compiles to what it did is not in the patch.
    fn touch(&mut self, key: &str) {
        self.dirty.insert(key.to_owned());
        self.all_dirty |= self.lower;
    }

    /// The script `key` changed: a QML file that names it is compiled
    /// again, as the script is part of what it compiles to. A script may
    /// import another, so when one names it every file is; and so where a
    /// `qmldir` lists it, since the files that read it say its name there
    /// and not its file's.
    fn script_changed(&mut self, key: &str) {
        let name = key.rsplit('/').next().unwrap_or(key);
        // Where the files are lowered, a script may be where the rows of a
        // file's table would go, which no file names.
        if self.lower || self.project.front().lists_script(key) {
            self.all_dirty = true;
            return;
        }
        if self
            .project
            .scripts()
            .any(|(other, text)| other != key && text.contains(name))
        {
            self.all_dirty = true;
            return;
        }
        for (file, source) in &self.sources {
            if source.contains(name) {
                self.dirty.insert(file.clone());
            }
        }
    }

    /// The keys of the files, in order.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.sources.keys().map(String::as_str)
    }

    /// What the application runs: the files of the last acknowledged build.
    pub fn live(&self) -> &FileSet {
        &self.live
    }

    /// The files that do not compile, with why, which the application runs
    /// without: whatever makes an object of one is told the first reason.
    pub fn failures(&self) -> impl Iterator<Item = (&str, &[CompileFault])> {
        self.failed.iter().map(|(k, f)| (k.as_str(), f.as_slice()))
    }

    /// The generation the application is at.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Warnings of the files as they now are: what the compiler could not
    /// settle, and the reload lint. Each comes with the key of the file
    /// whose build found it: a module's are found by every file that
    /// reaches the module, which only the key tells.
    pub fn warnings(&self) -> impl Iterator<Item = (&str, &CompileFault)> {
        keyed(&self.warnings)
    }

    /// The warnings of what runs once the application is at `generation`:
    /// those of the patch of that generation while its answer is on its
    /// way, else those of what it took last. A build not yet taken, or one
    /// refused, is never among them: [`warnings`](Self::warnings) has it.
    /// Keyed as [`warnings`](Self::warnings) are.
    pub fn running_warnings(&self, generation: u64) -> impl Iterator<Item = (&str, &CompileFault)> {
        let taken = self
            .pending
            .as_ref()
            .filter(|p| p.generation == generation && generation != self.generation)
            .map_or(&self.live_warnings, |p| &p.warnings);
        keyed(taken)
    }

    /// Compiles what changed. `Ok(None)` when the files say what the
    /// application already runs; `Err` with every error when a file does
    /// not compile, and then nothing of the change is offered.
    pub fn build(&mut self) -> Result<Option<ReloadPatch>, Vec<CompileFault>> {
        // What imports a broken script would run without its functions, and
        // what makes an object of a file that cannot be read without it.
        let broken = self.broken_scripts.values().cloned();
        let faults: Vec<CompileFault> = broken.chain(self.unread_faults()).collect();
        if !faults.is_empty() {
            return Err(faults);
        }
        self.compile_dirty(false)?;
        let failed: BTreeSet<String> = self.failed.keys().cloned().collect();
        if failed == self.live_failed
            && self.compiled.len() == self.live.len()
            && self
                .compiled
                .iter()
                .zip(&self.live)
                .all(|((ka, a), (kb, b))| ka == kb && (Arc::ptr_eq(a, b) || a == b))
        {
            // The files compile to what runs: a text compiled against them
            // is what it would be against what runs, but for a file that
            // runs its seed, whose saved text does not compile.
            self.pending = None;
            let reverted = &self.reverted;
            self.unrun.retain(|key, _| reverted.contains(key));
            return Ok(None);
        }
        self.last += 1;
        let mut patch = diff(&self.live, &self.compiled, self.generation, self.last);
        // A file that never compiled and is gone now: the application
        // forgets why it was missing.
        for key in self.live_failed.difference(&failed) {
            if !self.compiled.contains_key(key) && !patch.removed.contains(key) {
                patch.removed.push(key.clone());
            }
        }
        if let Some(before) = self.pending.take() {
            self.unrun_back(before);
        }
        // A file that runs its seed still does once the patch is taken.
        let reverted = &self.reverted;
        let still: BTreeMap<String, String> = self
            .unrun
            .iter()
            .filter(|(key, _)| reverted.contains(*key))
            .map(|(k, t)| (k.clone(), t.clone()))
            .collect();
        let unrun = std::mem::replace(&mut self.unrun, still);
        self.pending = Some(Pending {
            generation: self.last,
            files: self.compiled.clone(),
            failed,
            unrun,
            warnings: self.warnings.clone(),
        });
        Ok(Some(patch))
    }

    /// Compiles everything and takes it as what the application runs, at
    /// generation 0: how a session starts. A file that does not compile is
    /// left out and told by [`failures`](Self::failures).
    pub fn start(&mut self) -> &FileSet {
        self.all_dirty = true;
        if let Err(faults) = self.compile_dirty(true) {
            unreachable!("a start lets every file fail: {faults:?}");
        }
        self.live = self.compiled.clone();
        self.live_failed = self.failed.keys().cloned().collect();
        self.live_warnings = self.warnings.clone();
        self.pending = None;
        self.unrun.clear();
        self.unread.clear();
        &self.live
    }

    /// Takes a generation for a reload of no file the session compiles (a
    /// theme), to be acknowledged or refused as a patch is: the next patch
    /// is computed against it once acknowledged. Call it with no patch
    /// waiting for an answer.
    pub fn advance(&mut self) -> u64 {
        self.last += 1;
        self.pending = Some(Pending {
            generation: self.last,
            files: self.live.clone(),
            failed: self.live_failed.clone(),
            unrun: BTreeMap::new(),
            warnings: self.live_warnings.clone(),
        });
        self.last
    }

    /// The application applied the patch of this generation.
    pub fn ack(&mut self, generation: u64) {
        if let Some(pending) = self.pending.take() {
            if pending.generation == generation {
                self.live = pending.files;
                self.live_failed = pending.failed;
                self.live_warnings = pending.warnings;
                self.generation = generation;
            } else {
                self.pending = Some(pending);
            }
        }
    }

    /// The application refused the patch of this generation: the next build
    /// starts again from what it runs.
    pub fn reject(&mut self, generation: u64) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.generation == generation)
            && let Some(pending) = self.pending.take()
        {
            self.unrun_back(pending);
        }
    }

    /// `tolerate`: every file may fail, as at the start. Otherwise only a
    /// file the application already runs without, and which was not saved
    /// since, may.
    fn compile_dirty(&mut self, tolerate: bool) -> Result<(), Vec<CompileFault>> {
        let dynamic = self.project.front().dynamic_names(self.project.oracle());
        if self.dynamic.as_ref() != Some(&dynamic) {
            self.all_dirty = true;
        }
        let todo: BTreeSet<String> = if self.all_dirty {
            self.sources.keys().cloned().collect()
        } else {
            self.affected()
        };
        let mut faults = Vec::new();
        let mut done: Vec<(String, Arc<CompiledFile>, Vec<CompileFault>)> = Vec::new();
        let mut let_be: Vec<(String, Vec<CompileFault>)> = Vec::new();
        for key in &todo {
            let errors = match self.compile_one(key) {
                Ok((file, warnings)) => {
                    done.push((key.clone(), file, warnings));
                    continue;
                }
                Err(errors) => errors,
            };
            if !tolerate && self.reverted.contains(key) && !self.dirty.contains(key) {
                // It runs its seed, and was not saved since.
                continue;
            }
            if tolerate || (self.live_failed.contains(key) && !self.dirty.contains(key)) {
                let_be.push((key.clone(), errors));
            } else {
                tell(&mut faults, errors);
            }
        }
        if !faults.is_empty() {
            // What is dirty stays dirty: the next build tries all of it again.
            return Err(faults);
        }
        for (key, file, warnings) in done {
            self.failed.remove(&key);
            self.reverted.remove(&key);
            self.compiled.insert(key.clone(), file);
            self.warnings.insert(key, warnings);
        }
        for (key, errors) in let_be {
            self.compiled.remove(&key);
            self.warnings.remove(&key);
            self.failed.insert(key, errors);
        }
        self.compiled
            .retain(|key, _| self.sources.contains_key(key));
        self.failed.retain(|key, _| self.sources.contains_key(key));
        self.warnings
            .retain(|key, _| self.sources.contains_key(key));
        for key in &todo {
            let Some(file) = self.compiled.get(key) else {
                continue;
            };
            let lint = reload_lint::lint(file, &|other| self.compiled.get(other).map(Arc::as_ref));
            let lint = lint
                .iter()
                .map(|d| CompileFault::of(&self.project.file_name(key), d));
            self.warnings.entry(key.clone()).or_default().extend(lint);
        }
        self.dirty.clear();
        self.all_dirty = false;
        self.dynamic = Some(dynamic);
        Ok(())
    }

    /// The file `key` compiled, with its warnings; or its errors.
    fn compile_one(
        &self,
        key: &str,
    ) -> Result<(Arc<CompiledFile>, Vec<CompileFault>), Vec<CompileFault>> {
        match compile_file(&self.project, key) {
            Err(diagnostics) => {
                let mut errors: Vec<CompileFault> = diagnostics
                    .iter()
                    .map(|d| CompileFault::of(&self.project.file_name(key), d))
                    .collect();
                if errors.is_empty() {
                    errors.push(CompileFault {
                        file: self.project.file_name(key),
                        line: 0,
                        column: 0,
                        message: "the file does not compile".to_owned(),
                    });
                }
                Err(errors)
            }
            Ok(c) => {
                // A module the file reaches is part of what it runs: its
                // error refuses the file, at the module's line.
                let (errors, warnings): (Vec<_>, Vec<_>) = c
                    .all_diagnostics()
                    .map(|(module, d)| match module {
                        None => CompileFault::of(&self.project.file_name(key), d),
                        Some(module) => CompileFault::in_module(module, d),
                    })
                    .zip(c.all_diagnostics().map(|(_, d)| d.severity))
                    .partition(|(_, severity)| *severity == Severity::Error);
                if errors.is_empty() {
                    let warnings = warnings.into_iter().map(|(f, _)| f).collect();
                    Ok((Arc::new(c.file), warnings))
                } else {
                    Err(errors.into_iter().map(|(f, _)| f).collect())
                }
            }
        }
    }

    /// The dirty files and every file that may compile differently because
    /// of them: a file names another by its type, so one that does not have
    /// the type's name in its text cannot depend on it. A file that is a
    /// type of a module may go by another name there, so then every file
    /// is taken.
    fn affected(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        let mut todo: Vec<String> = self.dirty.iter().cloned().collect();
        while let Some(key) = todo.pop() {
            if !self.sources.contains_key(&key) || !out.insert(key.clone()) {
                continue;
            }
            if !self.project.front().modules_of(&key).is_empty() {
                return self.sources.keys().cloned().collect();
            }
            let name = ljos_ir::files::component_name(&key);
            for (other, source) in &self.sources {
                if !out.contains(other) && source.contains(name) {
                    todo.push(other.clone());
                }
            }
        }
        out
    }
}

/// Adds the faults `more` to `faults`, each once: a script's own fault is
/// found again for each file that imports it.
fn tell(faults: &mut Vec<CompileFault>, more: impl IntoIterator<Item = CompileFault>) {
    for fault in more {
        if !faults.contains(&fault) {
            faults.push(fault);
        }
    }
}

/// The name a file imports the script `key` by: its last path part.
fn script_name(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}
