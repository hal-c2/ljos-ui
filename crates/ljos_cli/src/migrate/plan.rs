//! What `ljos migrate --write` does to the disk.
//!
//! Files that use one another are lowered to match, so one of them written
//! without the others is a program that does not run. What each file needs
//! is therefore tried before any is touched: its new text and the modules
//! it imports are written beside where they go, and what its rename would
//! rewrite is looked at. A file that fails there is left as it is, and the
//! files that use it or that it uses are lowered again beside it as Qt's.
//! Then everything is put in its place, through one [`Journal`] of the
//! whole run: the `.ts` modules it renames and the project's
//! `tsconfig.json` first, then the texts, then the names, as a name is
//! written in the texts that give it. If something fails even so, all of
//! it is undone, but for a file someone else changed in the meantime: that
//! one is left as they have it, and named.
//!
//! A text is put only over the one it was made from, so an edit someone
//! saves while the run goes on is such a failure, and stays.
//!
//! DECISION: the whole run is undone for it, as for a write that fails,
//! and not only the file left out: the others are lowered to match it.
//!
//! The journal is noted on the disk as it goes ([`Record`]), so a run that
//! is stopped is undone too: by itself on Ctrl-C and SIGTERM
//! ([`Journal::stop`]), and else by the next run ([`super::record::recover`]).
//!
//! A file the run says it leaves as another has its `.ljos` name is not
//! written at all, so what it names is left with its name.
//!
//! What is not in the journal is `.ljos/`, which is generated and written
//! only once everything is in its place, and the `--json` report.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use ljos_compiler::{
    rename::{LjosPlan, LtsRename, QtImports, plan_ljos, plan_ljos_with},
    roots::absolute,
    staged::{Placed, Staged, Step, name_back, writable},
};
use qml_compat::{Lowering, Outcome};

use super::record::{Did, Record, Stopped};

/// A file the command writes or renames, with where it goes.
pub(super) struct Planned<'a> {
    pub file: &'a Path,
    /// Where what names the file is looked for ([`super::base_of`]).
    pub base: PathBuf,
    /// As it was.
    pub text: &'a str,
    pub becomes: Becomes<'a>,
}

/// What a file is written as before it is renamed.
pub(super) enum Becomes<'a> {
    /// What the pass made of it.
    Lowered(&'a qml_compat::Lowered),
    /// Ljós's API already, this text of it with its imports of Qt's modules
    /// rewritten, and its comparisons as for [`Same`](Self::Same).
    Rewritten(&'a str),
    /// Ljós's API already, as it is, but for a comparison of a `.qml` file
    /// that TypeScript reads type arguments in.
    Same,
}

impl Planned<'_> {
    /// The file's new text: of one the pass lowered typed, or its scripts
    /// JavaScript. `None` where it keeps the one it has.
    fn written(&self, typed: bool) -> Option<String> {
        // Its new name says its scripts are TypeScript. One that has the name
        // has TypeScript's type arguments, and is as it is.
        let named = self.file.extension().is_some_and(|e| e == "ljos");
        let typescript = |text: &str| {
            if named {
                None
            } else {
                qml_compat::for_typescript(text)
            }
        };
        match self.becomes {
            Becomes::Lowered(done) => Some(qml_compat::migrated(self.text, &done.text, typed)),
            Becomes::Rewritten(text) => Some(typescript(text).unwrap_or_else(|| text.to_owned())),
            Becomes::Same => typescript(self.text),
        }
    }

    /// Each module the lowered file imports, where it goes.
    fn modules(&self) -> impl Iterator<Item = (PathBuf, &str)> {
        let modules = match self.becomes {
            Becomes::Lowered(done) => done.modules.as_slice(),
            Becomes::Rewritten(_) | Becomes::Same => &[],
        };
        let dir = self.file.parent().unwrap_or(Path::new("."));
        (modules.iter()).map(move |(name, text)| (dir.join(name), text.as_str()))
    }

    /// The modules to write. Only one that is not there is free to: one
    /// there already is the module to the byte, and stays as it is; any
    /// other is someone's, and so is one that cannot be read.
    fn new_modules(&self) -> Result<Vec<(PathBuf, &str)>, String> {
        let mut new = Vec::new();
        for (path, text) in self.modules() {
            match std::fs::read(&path) {
                Ok(there) if there == text.as_bytes() => {}
                Err(e) if e.kind() == ErrorKind::NotFound => new.push((path, text)),
                _ => {
                    return Err(format!(
                        "{}: is there already, and is not the module {} would import; neither is written",
                        path.display(),
                        self.file.display()
                    ));
                }
            }
        }
        Ok(new)
    }
}

/// What one file puts on the disk.
pub(super) struct Ready {
    /// The modules it imports that are not there yet.
    pub modules: Vec<PathBuf>,
    /// Its rename to `.ljos`, with what names it: as made, once it is
    /// [`put`](Journal::put).
    pub rename: Option<Renamed>,
    /// Its modules' texts, then its own where it has a new one; none in a
    /// dry run.
    staged: Vec<Staged>,
}

/// What is said of a rename once the run is over: its plan without the
/// texts. A `qmldir` is in the plan of every file it lists, so the texts of
/// all of them are as many copies of it.
pub(super) struct Renamed {
    /// The file's key below the directory what names it was looked for in,
    /// and its new name.
    pub from: String,
    pub to: String,
    /// The key and path of each file that names it.
    pub importers: Vec<(String, PathBuf)>,
}

impl From<LtsRename> for Renamed {
    fn from(plan: LtsRename) -> Self {
        Self {
            to: plan.to_name().to_owned(),
            from: plan.from,
            importers: (plan.importers.into_iter())
                .map(|importer| (importer.key, importer.path))
                .collect(),
        }
    }
}

/// The files of `shown` to write or rename, by their keys: those `lowering`
/// lowers, and those of `own`, in Ljós's API already, whose imports let
/// them be `.ljos` files. `left` says which of the latter are left as they
/// are.
pub(super) fn planned<'s: 'a, 'a>(
    lowering: &'a Lowering,
    shown: &'s BTreeMap<String, &'s PathBuf>,
    own: &'a BTreeMap<String, QtImports>,
    left: impl Fn(&str) -> bool,
    base: impl Fn(&str) -> PathBuf,
) -> BTreeMap<&'s str, Planned<'a>> {
    (shown.iter())
        .filter_map(|(key, file)| {
            let becomes = if let Outcome::Lowered(done) = lowering.lowering(key)? {
                Becomes::Lowered(done)
            } else {
                match own.get(key)? {
                    _ if left(key) => return None,
                    QtImports::None => Becomes::Same,
                    QtImports::Lowered { text, .. } => Becomes::Rewritten(text),
                    _ => return None,
                }
            };
            let planned = Planned {
                file,
                base: base(key),
                text: lowering.written(key)?,
                becomes,
            };
            Some((key.as_str(), planned))
        })
        .collect()
}

/// The files the run leaves exactly as they are, by where they are, each
/// with the name of the file that has its `.ljos` name.
pub(super) type Taken = HashMap<PathBuf, String>;

/// Tries what each of `files` needs, writing only beside where it goes, as
/// `journal` notes, and in a dry run, which has none, nothing.
///
/// # Errors
/// Each file that cannot be had, with why.
pub(super) fn ready<'a>(
    files: &BTreeMap<&'a str, Planned<'_>>,
    taken: &Taken,
    journal: Option<&Journal>,
) -> Result<BTreeMap<&'a str, Ready>, Vec<(&'a str, String)>> {
    let texts: HashMap<PathBuf, String> = if journal.is_some() {
        // Read as they will be written: the pragma names no file.
        (files.values())
            .filter_map(|planned| Some((absolute(planned.file), planned.written(false)?)))
            .collect()
    } else {
        HashMap::new()
    };
    let disk = Disk::default();
    let mut ready = BTreeMap::new();
    let mut refused = Vec::new();
    for (key, planned) in files {
        let one = || -> Result<Ready, String> {
            let modules = planned.new_modules()?;
            let mut staged = Vec::new();
            if let Some(journal) = journal
                && let Some(own) = texts.get(&absolute(planned.file))
            {
                for (path, text) in &modules {
                    staged.push(journal.stage(path, text, None)?);
                }
                staged.push(journal.stage(planned.file, own, Some(planned.text))?);
            } else if journal.is_none() && planned.written(false).is_some() {
                writable(planned.file).map_err(|e| said(planned.file, &e))?;
            }
            Ok(Ready {
                rename: renames(planned, &texts, &disk, taken, journal)?.map(Renamed::from),
                modules: modules.into_iter().map(|(path, _)| path).collect(),
                staged,
            })
        };
        match one() {
            Ok(one) => {
                ready.insert(*key, one);
            }
            Err(why) => refused.push((*key, why)),
        }
    }
    if refused.is_empty() {
        Ok(ready)
    } else {
        Err(refused)
    }
}

/// The files read and tried for one rename, which the next has too.
#[derive(Default)]
struct Disk {
    read: RefCell<HashMap<PathBuf, String>>,
    /// Each file a rename rewrites, with why it cannot be written.
    tried: RefCell<HashMap<PathBuf, Option<String>>>,
}

/// The rename of `planned`'s file to `.ljos` once `texts` are written, or
/// why it, or a file that names it, cannot be had.
fn renames(
    planned: &Planned<'_>,
    texts: &HashMap<PathBuf, String>,
    disk: &Disk,
    taken: &Taken,
    journal: Option<&Journal>,
) -> Result<Option<LtsRename>, String> {
    let read = |path: &Path| {
        if let Some(text) = texts.get(&absolute(path)) {
            return Ok(text.clone());
        }
        if let Some(text) = disk.read.borrow().get(path) {
            return Ok(text.clone());
        }
        let text = std::fs::read_to_string(path)?;
        disk.read.borrow_mut().insert(path.to_owned(), text.clone());
        Ok(text)
    };
    let file = planned.file.display();
    let plan = match plan_ljos_with(&planned.base, planned.file, read) {
        Ok(LjosPlan::Rename(plan)) => plan,
        Ok(LjosPlan::NotQml | LjosPlan::Outside) => return Ok(None),
        Ok(LjosPlan::InTheWay { to }) => return Err(in_the_way(planned.file, &to)),
        Err(e) => {
            return Err(format!(
                "{e}; {file} is left as it is, as what cannot be read may name it"
            ));
        }
    };
    // One of the files written is tried as it is staged.
    let staged = |at: &Path| texts.contains_key(&absolute(at));
    rewrites(&plan, planned.file, staged, disk, taken, journal)?;
    Ok(Some(plan))
}

/// Looks at the files the rename `plan` of the `.ts` module `module`
/// rewrites, before any is touched. A write is not tried: one that fails is
/// a disk with no room, say, which is the whole run's to fail on.
///
/// # Errors
/// Why one of them is not to be rewritten. The module then keeps its name.
pub(super) fn module_rewrites(
    plan: &LtsRename,
    module: &Path,
    taken: &Taken,
) -> Result<(), String> {
    rewrites(plan, module, |_| false, &Disk::default(), taken, None)
}

/// Whether each file the rename `plan` of `file` rewrites may be, and can
/// be written, but for those `staged` says are tried otherwise.
///
/// DECISION: a file the run says it leaves as another has its `.ljos` name
/// is not rewritten for a rename either: what it names keeps its name.
fn rewrites(
    plan: &LtsRename,
    file: &Path,
    staged: impl Fn(&Path) -> bool,
    disk: &Disk,
    taken: &Taken,
    journal: Option<&Journal>,
) -> Result<(), String> {
    let names = |why: &str| {
        let file = file.display();
        format!("{why}; {file}, which it names, is left as it is")
    };
    for importer in &plan.importers {
        // A file that names itself has its old name still.
        let at = if importer.path == plan.target {
            file
        } else {
            importer.path.as_path()
        };
        if let Some(to) = taken.get(&absolute(at)) {
            let why = format!("{}: it is not written, as {to} is in the way", at.display());
            return Err(names(&why));
        }
        if staged(at) {
            continue;
        }
        let mut tried = disk.tried.borrow_mut();
        let why = tried.entry(at.to_owned()).or_insert_with(|| {
            let tried = if let Some(journal) = journal {
                journal.stage(at, &importer.renamed, None).map(drop)
            } else {
                writable(at).map(drop).map_err(|e| said(at, &e))
            };
            tried.err()
        });
        if let Some(why) = why {
            return Err(names(why));
        }
    }
    Ok(())
}

/// Why something could not be done, which itself left nothing behind but
/// the files `stuck` says could not be put back.
pub(super) struct Failed {
    pub why: String,
    pub stuck: Vec<String>,
}

impl Failed {
    /// What stderr says of the run once the rest of it is undone, or of a
    /// dry one (`write` false).
    pub fn told(&self, write: bool) -> impl Iterator<Item = &str> {
        let end = if !write {
            "no file would be lowered"
        } else if self.stuck.is_empty() {
            "no file is lowered: what was written is put back as it was"
        } else {
            "no file is lowered, but the files named above are not as they were"
        };
        std::iter::once(self.why.as_str())
            .chain(self.stuck.iter().map(String::as_str))
            .chain([end])
    }
}

impl From<String> for Failed {
    fn from(why: String) -> Self {
        let stuck = Vec::new();
        Self { why, stuck }
    }
}

/// What a run did to the disk, in order, so it can be undone. The files it
/// replaced are kept beside the new ones until it is [`done`](Self::done),
/// which is to be before the first line on stdout: a pipe closed there ends
/// the process, and leaves them.
///
/// Whatever touches the project's files goes through it, one step at a time
/// and each noted first, so a signal's thread finds none half made.
///
/// By [`default`](Default::default) nothing is noted on the disk.
#[derive(Default)]
pub(super) struct Journal(Mutex<Steps>);

#[derive(Default)]
struct Steps {
    did: Vec<Did>,
    /// The files kept already, by where they are, each with its place in
    /// `did`. A `qmldir` is written again for each file it lists, and only
    /// what it held first is put back in the end.
    kept: HashMap<PathBuf, usize>,
    /// Where the run is noted on the disk, once it is.
    record: Option<Record>,
    /// What is kept of a file a step that failed could not put back, which
    /// was told with where that is.
    stuck: Vec<PathBuf>,
}

impl Journal {
    /// Puts what is `ready` in its place, `first` before any, and then
    /// renames each file. `typed` says which files are written typed.
    ///
    /// # Errors
    /// What failed; what was done before it is still to be undone.
    pub fn put<'a>(
        &self,
        files: &BTreeMap<&'a str, Planned<'_>>,
        ready: &mut BTreeMap<&'a str, Ready>,
        first: Option<Staged>,
        typed: impl Fn(&str) -> bool,
    ) -> Result<(), Failed> {
        if let Some(first) = first {
            self.place(first)?;
        }
        for (key, planned) in files {
            let Some(ready) = ready.get_mut(key) else {
                continue;
            };
            let mut staged = std::mem::take(&mut ready.staged);
            // Staged with its scripts JavaScript, as which of them are
            // typed is known only once every file has its text.
            if typed(key)
                && let Some(text) = planned.written(true)
            {
                staged.pop();
                staged.push(self.stage(planned.file, &text, Some(planned.text))?);
            }
            for staged in staged {
                self.place(staged)?;
            }
        }
        // Every file has its new text by now, so a name one rename writes
        // in a file is not written over.
        for (key, planned) in files {
            let plan = match plan_ljos(&planned.base, planned.file) {
                Ok(LjosPlan::Rename(plan)) => plan,
                Ok(LjosPlan::NotQml | LjosPlan::Outside) => continue,
                Ok(LjosPlan::InTheWay { to }) => return Err(in_the_way(planned.file, &to).into()),
                Err(e) => return Err(e.to_string().into()),
            };
            self.is_as_put(planned.file, None)?;
            for importer in &plan.importers {
                self.is_as_put(&importer.path, Some(&importer.text))?;
            }
            self.rename(&plan)?;
            if let Some(ready) = ready.get_mut(key) {
                ready.rename = Some(plan.into());
            }
        }
        Ok(())
    }

    /// Notes the run on the disk from here on, in the first of `places` that
    /// takes a file, if it is not already.
    ///
    /// # Errors
    /// It cannot be, and nothing is to be written.
    pub fn begin(&self, places: &[PathBuf]) -> Result<(), String> {
        let mut steps = self.steps();
        if steps.record.is_none() {
            steps.record = Some(Record::begin(places)?);
        }
        Ok(())
    }

    /// The journal of a run that was stopped, made again from its note.
    pub fn of(stopped: Stopped) -> Self {
        let mut steps = Steps::default();
        for did in stopped.did {
            match did {
                Did::Placed(noted) if noted.kept().is_some_and(|kept| !is_file(kept)) => {
                    // What it held is in what is kept of the same file from
                    // before, or it is put back already.
                    if let Some(Did::Placed(first)) = steps.first(noted.path()) {
                        first.and_gone(&noted);
                    }
                }
                Did::Placed(noted) => steps.keep(noted.placed()),
                Did::Renamed(was, is) => steps.did.push(Did::Renamed(was, is)),
            }
        }
        steps.record = Some(stopped.record);
        Self(Mutex::new(steps))
    }

    /// The steps, for one more: a thread that panicked in the middle of one
    /// leaves those before it, which are to be undone all the same.
    fn steps(&self) -> MutexGuard<'_, Steps> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `text` written beside the file at `path`, to be put over `read`,
    /// which the file held, or over none.
    ///
    /// # Errors
    /// It cannot be written.
    pub fn stage(&self, path: &Path, text: &str, read: Option<&str>) -> Result<Staged, String> {
        let mut steps = self.steps();
        // Where a link leads, as that is where the text is written.
        let at = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let dir = at.parent().filter(|dir| !dir.as_os_str().is_empty());
        steps
            .note(Step::Beside(dir.unwrap_or(Path::new("."))))
            .and_then(|()| Staged::new(path, text))
            .map(|staged| staged.over(read))
            .map_err(|e| said(path, &e))
    }

    /// Whether the file at `path`, where this run put a text in its place,
    /// still holds it, or `read`, what it was just read as, is it.
    ///
    /// # Errors
    /// Someone wrote the file since.
    fn is_as_put(&self, path: &Path, read: Option<&str>) -> Result<(), String> {
        let at = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let mut steps = self.steps();
        let Some(Did::Placed(placed)) = steps.first(&at) else {
            return Ok(());
        };
        let is_ours = match read {
            Some(read) => Ok(placed.is_of(read)),
            None => placed.holds(),
        };
        match is_ours {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!(
                "{}: it was changed after it was written, and is left with that change; run this again",
                path.display()
            )),
            Err(e) => Err(said(path, &e)),
        }
    }

    /// Makes the rename `plan`, with the files it rewrites.
    ///
    /// # Errors
    /// What failed. The rename is then undone.
    pub fn rename(&self, plan: &LtsRename) -> Result<(), Failed> {
        let mut steps = self.steps();
        let importers = steps.noting(|note| plan.apply_noting(note));
        let importers = importers.map_err(|failed| {
            let mut failed = failed.iter();
            Failed {
                why: (failed.next()).map_or_else(String::new, |(path, e)| said(path, e)),
                stuck: failed.map(|(path, e)| stuck(path, e)).collect(),
            }
        })?;
        (steps.did).push(Did::Renamed(plan.module.clone(), plan.target.clone()));
        for placed in importers {
            steps.keep(placed);
        }
        Ok(())
    }

    /// Puts `staged` in its place.
    ///
    /// # Errors
    /// What failed. The file is then as it was.
    pub fn place(&self, staged: Staged) -> Result<(), String> {
        let mut steps = self.steps();
        let path = staged.named().to_owned();
        let placed = steps.noting(|note| staged.place_noting(note));
        steps.keep(placed.map_err(|e| said(&path, &e))?);
        Ok(())
    }

    /// Ends the run with everything in its place: what was there is kept no
    /// longer. A line for each file that has its old name again: someone
    /// saved it there after it was renamed.
    ///
    /// # Errors
    /// That it is done cannot be noted, and it is still to be undone.
    pub fn done(&self) -> Result<Vec<String>, String> {
        let mut steps = self.steps();
        if let Some(record) = &mut steps.record {
            record.done().map_err(|e| e.to_string())?;
        }
        steps.kept.clear();
        let did = std::mem::take(&mut steps.did);
        let again = did.iter().filter_map(|did| match did {
            Did::Renamed(was, is) if was.symlink_metadata().is_ok() => Some(format!(
                "{}: it was saved again after it was renamed; {} is made from what it held before",
                was.display(),
                is.display()
            )),
            _ => None,
        });
        let again = again.collect();
        drop(did);
        if let Some(record) = steps.record.take() {
            record.end(&[]);
        }
        Ok(again)
    }

    /// Undoes what was done, the last first: what could not be.
    pub fn undo(&self) -> Vec<String> {
        self.steps().undo()
    }

    /// Undoes what was done for the signal `name`, which is about to end the
    /// process, and says so where anything was: no step is made after it for
    /// as long as what this returns is held.
    pub fn stop(&self, name: &str) -> MutexGuard<'_, impl Sized> {
        let mut steps = self.steps();
        if !steps.did.is_empty() {
            let mut failure = Failed::from(format!("stopped by {name}"));
            failure.stuck = steps.undo();
            for line in failure.told(true) {
                eprintln!("{line}");
            }
        } else if let Some(record) = steps.record.take() {
            record.end(&steps.stuck);
        }
        steps
    }
}

impl Steps {
    fn note(&mut self, step: Step<'_>) -> std::io::Result<()> {
        (self.record.as_mut()).map_or(Ok(()), |record| record.note(step))
    }

    /// What `step` does, with each part of it noted before it is made. Where
    /// it fails, what is still kept is what it could not put back.
    fn noting<T, E>(
        &mut self,
        step: impl FnOnce(&mut dyn FnMut(Step<'_>) -> std::io::Result<()>) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut held = Vec::new();
        let done = step(&mut |step| {
            if let Step::Placed(placed) = step {
                held.extend(placed.kept().map(Path::to_owned));
            }
            self.note(step)
        });
        if done.is_err() {
            (self.stuck).extend(held.into_iter().filter(|kept| is_file(kept)));
        }
        done
    }

    /// What was put first in the place of the file at `path`, whole.
    fn first(&mut self, path: &Path) -> Option<&mut Did> {
        self.did.get_mut(*self.kept.get(path)?)
    }

    /// Notes that `placed` was put in its file's place, with the texts put
    /// there before it, unless someone else wrote the file between them.
    fn keep(&mut self, placed: Placed) {
        let file = placed.named();
        let file = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
        let placed = match self.first(&file) {
            Some(Did::Placed(first)) => match first.then(placed) {
                Ok(()) => return,
                Err(placed) => placed,
            },
            _ => placed,
        };
        self.kept.insert(file, self.did.len());
        self.did.push(Did::Placed(placed));
    }

    fn undo(&mut self) -> Vec<String> {
        let mut failed: Vec<(PathBuf, std::io::Error)> = Vec::new();
        // What is kept of a file that could not be put back stays.
        let mut kept = std::mem::take(&mut self.stuck);
        self.kept.clear();
        for did in std::mem::take(&mut self.did).into_iter().rev() {
            match did {
                Did::Placed(placed) => {
                    let path = placed.named().to_owned();
                    let held = placed.kept().map(Path::to_owned);
                    if let Err(e) = placed.undo() {
                        failed.push((path, e));
                        kept.extend(held);
                    }
                }
                // Noted, and stopped before it was done.
                Did::Renamed(was, is)
                    if is.symlink_metadata().is_err() && was.symlink_metadata().is_ok() => {}
                Did::Renamed(was, is) => match name_back(&is, &was) {
                    // What could not be put back in it is where it is now.
                    Ok(()) => (failed.iter_mut())
                        .filter(|(path, _)| *path == is)
                        .for_each(|(path, _)| path.clone_from(&was)),
                    Err(e) => failed.push((is, e)),
                },
            }
        }
        if let Some(record) = self.record.take() {
            record.end(&kept);
        }
        failed.iter().map(|(path, e)| stuck(path, e)).collect()
    }
}

/// Whether there is a file at `path`, and no link.
fn is_file(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|there| there.is_file())
}

pub(super) fn said(path: &Path, e: &std::io::Error) -> String {
    format!("{}: {e}", path.display())
}

fn stuck(path: &Path, e: &std::io::Error) -> String {
    format!("{}: could not be put back: {e}", path.display())
}

fn in_the_way(file: &Path, to: &str) -> String {
    format!(
        "{}: it would be renamed to {to}, but {to} is in the way",
        file.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One file that cannot be put back is named, with where what it held
    /// is; the others are put back all the same.
    #[test]
    fn a_file_that_cannot_be_put_back_is_named_with_where_it_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let [first, stuck, new] = ["First.qml", "Stuck.qml", "New.lts"].map(|n| dir.path().join(n));
        std::fs::write(&first, "first").unwrap();
        std::fs::write(&stuck, "old").unwrap();
        let journal = Journal::default();
        for file in [&first, &stuck, &new] {
            journal.place(Staged::new(file, "new").unwrap()).unwrap();
        }
        // No file is renamed over a directory with something in it.
        std::fs::remove_file(&stuck).unwrap();
        std::fs::create_dir(&stuck).unwrap();
        std::fs::write(stuck.join("in the way"), "").unwrap();

        let mut failure = Failed::from("Last.qml: no room".to_owned());
        failure.stuck.extend(journal.undo());
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "first");
        assert!(!new.exists());

        let told: Vec<&str> = failure.told(true).collect();
        let [why, line, end] = told[..] else {
            panic!("{told:?}");
        };
        assert_eq!(why, "Last.qml: no room");
        let named = format!("{}: could not be put back: ", stuck.display());
        assert!(line.starts_with(&named), "{line}");
        let (_, kept) = line.split_once("; what it held is in ").unwrap();
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "old");
        assert_eq!(
            end,
            "no file is lowered, but the files named above are not as they were"
        );
    }

    /// What someone writes in a file between its rewrite and the undoing is
    /// left as they have it, and named with where what it held is; the
    /// rename and the others it rewrote are undone all the same.
    #[test]
    fn a_file_edited_before_the_run_is_undone_keeps_the_edit() {
        use ljos_compiler::rename::{LtsPlan, plan_lts};
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let read = |name: &str| std::fs::read_to_string(at(name)).unwrap();
        let module = "export const k: number = match (1) { default: 2 }\n";
        let qml = "import \"size.ts\" as Size\nItem {}\n";
        std::fs::write(at("size.ts"), module).unwrap();
        for name in ["A.qml", "B.qml"] {
            std::fs::write(at(name), qml).unwrap();
        }
        let plan = plan_lts(dir.path(), &at("size.ts"), module);
        let Ok(LtsPlan::Rename(plan)) = plan else {
            panic!("a rename");
        };
        let journal = Journal::default();
        assert!(journal.rename(&plan).is_ok());
        let edited = format!("{}// mine\n", read("A.qml"));
        std::fs::write(at("A.qml"), &edited).unwrap();

        let stuck = journal.undo();
        let [line] = &stuck[..] else {
            panic!("{stuck:?}");
        };
        let why = "could not be put back: it was changed since it was written";
        let named = format!("{}: {why}; what it held is in ", at("A.qml").display());
        let kept = line
            .strip_prefix(&named)
            .unwrap_or_else(|| panic!("{line}"));
        assert_eq!(std::fs::read_to_string(kept).unwrap(), qml);
        assert_eq!(read("A.qml"), edited);
        assert_eq!(read("B.qml"), qml);
        assert_eq!(read("size.ts"), module);
        assert!(!at("size.lts").exists());
    }

    /// A `qmldir` is written again for each file it lists, and what is kept
    /// of a run is still no more than its files held: each once, as it was
    /// first, whether its own text was put in its place before or not.
    #[test]
    fn a_file_many_renames_rewrite_is_kept_once() {
        const FILES: usize = 100;
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let names: Vec<String> = (0..FILES).map(|n| format!("Part{n:03}")).collect();
        let list = |to: &str| -> String {
            (names.iter())
                .map(|n| format!("{n} 1.0 {n}.{to}\n"))
                .collect()
        };
        std::fs::write(at("qmldir"), list("qml")).unwrap();
        // The first names itself, so what it holds follows its own name.
        let text = "Loader { source: \"Part000.qml\" }\n";
        for name in &names {
            std::fs::write(at(&format!("{name}.qml")), text).unwrap();
        }
        let files = || {
            let mut files: Vec<_> = std::fs::read_dir(dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            files.sort();
            files
        };
        let before = files();

        let journal = Journal::default();
        let lowered = Staged::new(&at("Part001.qml"), &format!("// lowered\n{text}"));
        journal.place(lowered.unwrap()).unwrap();
        for name in &names {
            let plan = plan_ljos(dir.path(), &at(&format!("{name}.qml"))).unwrap();
            let LjosPlan::Rename(plan) = plan else {
                panic!("{name}: {plan:?}");
            };
            assert!(journal.rename(&plan).is_ok(), "{name}");
        }
        assert_eq!(std::fs::read_to_string(at("qmldir")).unwrap(), list("ljos"));
        let kept: Vec<_> = files().into_iter().filter(|f| f.starts_with('.')).collect();
        let of = |name: &str| kept.iter().filter(|f| f.starts_with(name)).count();
        assert_eq!(of(".qmldir."), 1, "{kept:?}");
        assert_eq!(kept.len(), 1 + FILES, "{kept:?}");
        let held: u64 = (kept.iter())
            .map(|f| std::fs::metadata(at(f)).unwrap().len())
            .sum();
        let had = list("qml").len() + FILES * text.len();
        assert_eq!(usize::try_from(held).unwrap(), had);

        assert_eq!(journal.undo(), [""; 0]);
        assert_eq!(files(), before);
        assert_eq!(std::fs::read_to_string(at("qmldir")).unwrap(), list("qml"));
        for name in &names {
            let now = std::fs::read_to_string(at(&format!("{name}.qml"))).unwrap();
            assert_eq!(now, text, "{name}");
        }
    }

    /// An editor that has a file open saves it under its old name once it is
    /// renamed: both are there, and the run says so.
    #[test]
    fn a_file_saved_again_at_its_old_name_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let [was, is] = ["Main.qml", "Main.ljos"].map(|name| dir.path().join(name));
        std::fs::write(&was, "Item {}\n").unwrap();
        let Ok(LjosPlan::Rename(plan)) = plan_ljos(dir.path(), &was) else {
            panic!("a rename");
        };
        let journal = Journal::default();
        assert!(journal.rename(&plan).is_ok());
        std::fs::write(&was, "Item {} // mine\n").unwrap();
        let again = journal.done().unwrap();
        let [line] = &again[..] else {
            panic!("{again:?}");
        };
        assert!(line.starts_with(&was.display().to_string()), "{line}");
        assert!(line.contains(&is.display().to_string()), "{line}");
        assert_eq!(std::fs::read_to_string(&was).unwrap(), "Item {} // mine\n");
    }
}
