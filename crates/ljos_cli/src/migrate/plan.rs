//! What `ljos migrate` does to the disk for the files it lowers.
//!
//! Files that use one another are lowered to match, so one of them written
//! without the others is a program that does not run. What each file needs
//! is therefore tried before any is touched: its new text and the modules
//! it imports are written beside where they go, and what its rename would
//! rewrite is looked at. A file that fails there is kept, and the files
//! that use it or that it uses are lowered again beside it as Qt's. Then
//! everything is put in its place, and if something fails even so, all of
//! it is undone.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    io::ErrorKind,
    path::{Path, PathBuf},
    rc::Rc,
};

use ljos_compiler::{
    rename::{LjosPlan, LtsRename, plan_ljos, plan_ljos_with},
    roots::absolute,
    staged::{Placed, Staged, writable},
};
use qml_compat::{Lowering, Outcome};

/// A file the pass lowered, with where it goes.
pub(super) struct Lowered<'a> {
    pub file: &'a Path,
    /// Where what names the file is looked for ([`super::base_of`]).
    pub base: PathBuf,
    /// As it was, and as the pass made it.
    pub text: &'a str,
    pub done: &'a qml_compat::Lowered,
}

impl Lowered<'_> {
    /// The file's new text: typed, or its scripts JavaScript.
    pub fn migrated(&self, typed: bool) -> String {
        qml_compat::migrated(self.text, &self.done.text, typed)
    }

    /// Each module the lowered file imports, where it goes.
    fn modules(&self) -> impl Iterator<Item = (PathBuf, &str)> {
        let dir = self.file.parent().unwrap_or(Path::new("."));
        (self.done.modules.iter()).map(move |(name, text)| (dir.join(name), text.as_str()))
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

/// What one file's lowering puts on the disk.
pub(super) struct Ready {
    /// The modules it imports that are not there yet.
    pub modules: Vec<PathBuf>,
    /// Its rename to `.ljos`, with what names it: as made, once it is
    /// [`put`].
    pub rename: Option<Rc<LtsRename>>,
    /// Its modules' texts, then its own; none in a dry run.
    staged: Vec<Staged>,
}

/// The files `lowering` lowers of `shown`, by their keys.
pub(super) fn lowered<'s: 'a, 'a>(
    lowering: &'a Lowering,
    shown: &'s BTreeMap<String, &'s PathBuf>,
    base: impl Fn(&str) -> PathBuf,
) -> BTreeMap<&'s str, Lowered<'a>> {
    (shown.iter())
        .filter_map(|(key, file)| {
            let Some(Outcome::Lowered(done)) = lowering.lowering(key) else {
                return None;
            };
            let lowered = Lowered {
                file,
                base: base(key),
                text: lowering.written(key)?,
                done,
            };
            Some((key.as_str(), lowered))
        })
        .collect()
}

/// Tries what each of `files` needs, writing only beside where it goes,
/// and in a dry run (`write` false) nothing.
///
/// # Errors
/// Each file that cannot be had, with why.
pub(super) fn ready<'a>(
    files: &BTreeMap<&'a str, Lowered<'_>>,
    write: bool,
) -> Result<BTreeMap<&'a str, Ready>, Vec<(&'a str, String)>> {
    let texts: HashMap<PathBuf, String> = if write {
        // Read as they will be written: the pragma names no file.
        (files.values())
            .map(|lowered| (absolute(lowered.file), lowered.migrated(false)))
            .collect()
    } else {
        HashMap::new()
    };
    let disk = Disk::default();
    let mut ready = BTreeMap::new();
    let mut refused = Vec::new();
    for (key, lowered) in files {
        let one = || -> Result<Ready, String> {
            let modules = lowered.new_modules()?;
            let mut staged = Vec::new();
            if let Some(own) = texts.get(&absolute(lowered.file)) {
                let own = (lowered.file.to_owned(), own.as_str());
                for (path, text) in modules.iter().cloned().chain([own]) {
                    staged.push(Staged::new(&path, text).map_err(|e| said(&path, &e))?);
                }
            } else {
                writable(lowered.file).map_err(|e| said(lowered.file, &e))?;
            }
            Ok(Ready {
                rename: renames(lowered, &texts, &disk, write)?.map(Rc::new),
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

/// The rename of `lowered`'s file to `.ljos` once `texts` are written, or
/// why it, or a file that names it, cannot be had.
fn renames(
    lowered: &Lowered<'_>,
    texts: &HashMap<PathBuf, String>,
    disk: &Disk,
    write: bool,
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
    let file = lowered.file.display();
    let plan = match plan_ljos_with(&lowered.base, lowered.file, read) {
        Ok(LjosPlan::Rename(plan)) => plan,
        Ok(LjosPlan::NotQml | LjosPlan::Outside) => return Ok(None),
        Ok(LjosPlan::InTheWay { to }) => return Err(in_the_way(lowered.file, &to)),
        Err(e) => {
            return Err(format!(
                "{e}; {file} is left as it is, as what cannot be read may name it"
            ));
        }
    };
    for importer in &plan.importers {
        // One of the files lowered is tried as it is staged.
        if importer.path == plan.target || texts.contains_key(&absolute(&importer.path)) {
            continue;
        }
        let mut tried = disk.tried.borrow_mut();
        let why = tried.entry(importer.path.clone()).or_insert_with(|| {
            let tried = if write {
                Staged::new(&importer.path, &importer.renamed).map(drop)
            } else {
                writable(&importer.path).map(drop)
            };
            tried.err().map(|e| said(&importer.path, &e))
        });
        if let Some(why) = why {
            return Err(format!("{why}; {file}, which it names, is left as it is"));
        }
    }
    Ok(Some(plan))
}

/// Puts what is `ready` in its place and renames each file, `first` before
/// any. `typed` says which files are written typed.
///
/// # Errors
/// What failed, and what then could not be put back. All else is as it
/// was.
pub(super) fn put<'a>(
    files: &BTreeMap<&'a str, Lowered<'_>>,
    ready: &mut BTreeMap<&'a str, Ready>,
    first: Option<Staged>,
    typed: impl Fn(&str) -> bool,
) -> Result<(), Vec<String>> {
    let mut journal = Journal::default();
    journal
        .put(files, ready, first, typed)
        .map_err(|mut failed| {
            failed.extend(journal.undo());
            failed
        })
}

/// What was done to the disk, in order, so it can be undone.
#[derive(Default)]
struct Journal(Vec<Did>);

enum Did {
    Placed(Placed),
    Renamed(Rc<LtsRename>),
}

impl Journal {
    fn put<'a>(
        &mut self,
        files: &BTreeMap<&'a str, Lowered<'_>>,
        ready: &mut BTreeMap<&'a str, Ready>,
        first: Option<Staged>,
        typed: impl Fn(&str) -> bool,
    ) -> Result<(), Vec<String>> {
        if let Some(first) = first {
            self.place(first)?;
        }
        for (key, lowered) in files {
            let Some(ready) = ready.get_mut(key) else {
                continue;
            };
            let mut staged = std::mem::take(&mut ready.staged);
            // Staged with its scripts JavaScript, as which of them are
            // typed is known only once every file has its text.
            if typed(key) {
                staged.pop();
                let typed = Staged::new(lowered.file, &lowered.migrated(true));
                staged.push(typed.map_err(|e| vec![said(lowered.file, &e)])?);
            }
            for staged in staged {
                self.place(staged)?;
            }
        }
        // Every file has its new text by now, so a name one rename writes
        // in a file is not written over.
        for (key, lowered) in files {
            let plan = match plan_ljos(&lowered.base, lowered.file) {
                Ok(LjosPlan::Rename(plan)) => Rc::new(plan),
                Ok(LjosPlan::NotQml | LjosPlan::Outside) => continue,
                Ok(LjosPlan::InTheWay { to }) => return Err(vec![in_the_way(lowered.file, &to)]),
                Err(e) => return Err(vec![e.to_string()]),
            };
            plan.apply().map_err(all_said)?;
            self.0.push(Did::Renamed(plan.clone()));
            if let Some(ready) = ready.get_mut(key) {
                ready.rename = Some(plan);
            }
        }
        Ok(())
    }

    fn place(&mut self, staged: Staged) -> Result<(), Vec<String>> {
        let path = staged.named().to_owned();
        let placed = staged.place().map_err(|e| vec![said(&path, &e)])?;
        self.0.push(Did::Placed(placed));
        Ok(())
    }

    /// Undoes what was done, the last first: what could not be.
    fn undo(self) -> Vec<String> {
        let mut failed = Vec::new();
        for did in self.0.into_iter().rev() {
            match did {
                Did::Placed(placed) => {
                    let path = placed.named().to_owned();
                    failed.extend(placed.undo().err().map(|e| (path, e)));
                }
                Did::Renamed(plan) => {
                    failed.extend(plan.undo().err().into_iter().flatten());
                }
            }
        }
        (failed.iter())
            .map(|(path, e)| format!("{}: could not be put back: {e}", path.display()))
            .collect()
    }
}

fn said(path: &Path, e: &std::io::Error) -> String {
    format!("{}: {e}", path.display())
}

fn all_said(failed: Vec<(PathBuf, std::io::Error)>) -> Vec<String> {
    failed.iter().map(|(path, e)| said(path, e)).collect()
}

fn in_the_way(file: &Path, to: &str) -> String {
    format!(
        "{}: it would be renamed to {to}, but {to} is in the way",
        file.display()
    )
}
