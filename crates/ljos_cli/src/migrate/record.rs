//! What a run of `ljos migrate --write` notes on the disk of what it does
//! there, so that a run that is stopped half way (Ctrl-C, `kill`, a machine
//! that goes down) leaves a project the next one can put back.
//!
//! The note is a file, [`NAME`], in the directory of the files the run was
//! given. Each step of the run's [`Journal`](super::plan::Journal) is a line
//! of it, on the disk before the step is made; what the files held is in
//! the files kept beside them. The run holds the file locked for as long as
//! it goes on, and takes it away at its end, so one that is there and not
//! locked is of a run that was stopped: the next run makes the journal
//! again from it and undoes it as the run itself would have.
//!
//! Each line is an array in JSON, its paths from the note's directory:
//!
//! | Line | Says |
//! |---|---|
//! | `["ljos-migrate", 1, PROCESS]` | The first: the version of this format, and the process. |
//! | `["in", DIR, N]` | Files numbered from N on are written beside others in DIR. |
//! | `["placed", FILE, N, HASH]` | FILE gets the text HASH is of. What it held is kept as number N, or there was no file, with `null`. |
//! | `["renamed", WAS, IS]` | The file WAS is named IS. |
//! | `["done"]` | Everything is in its place, and stays. |
//!
//! A note may come with a project someone else made, so what it says is
//! believed only of the project: a file outside the note's directory is put
//! back from the file kept beside it, but never taken away or renamed. Only
//! what a run left beside a file is taken away wherever it is.

use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions, TryLockError},
    io::{Error, ErrorKind, Read as _, Result, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
};

use ljos_compiler::staged::{Noted, Placed, Step, first_beside, sweep};
use serde_json::{Value, json};

use super::plan::{Journal, said};
use crate::walk::files_below;

/// The note's name. No walk takes it for a file of the project's.
pub(super) const NAME: &str = ".ljos-migrate";

/// The note of a run, open and locked.
#[derive(Debug)]
pub(super) struct Record {
    /// Where it is, as the disk has it.
    dir: PathBuf,
    file: File,
    /// How long it is: a line that is not written whole is cut off again.
    length: u64,
    /// The run's process, and the directories it writes files beside others
    /// in, each with the number of the first.
    process: u32,
    beside: BTreeMap<PathBuf, u32>,
}

impl Record {
    /// A new note in the first of `dirs` that takes one.
    ///
    /// # Errors
    /// None does, or another run has one there.
    pub fn begin(dirs: &[PathBuf]) -> std::result::Result<Self, String> {
        let mut why = None;
        for dir in dirs {
            match Self::create(dir) {
                Ok(record) => return Ok(record),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    return Err(running(&dir.join(NAME)));
                }
                Err(e) => {
                    why.get_or_insert_with(|| said(&dir.join(NAME), &e));
                }
            }
        }
        Err(format!(
            "{}; without this file a run that is stopped could not be put back",
            why.unwrap_or_else(|| format!("{NAME}: there is no directory for it"))
        ))
    }

    fn create(dir: &Path) -> Result<Self> {
        let dir = std::fs::canonicalize(dir)?;
        let path = dir.join(NAME);
        let mut options = OpenOptions::new();
        let file = options.write(true).create_new(true).open(&path)?;
        // Another run that found it before it was locked took it for one of
        // a stopped run's. A disk without locks has only the process to ask
        // ([`open`]).
        if matches!(file.try_lock(), Err(TryLockError::WouldBlock)) || !is_at(&file, &path) {
            return Err(Error::from(ErrorKind::AlreadyExists));
        }
        let mut record = Self {
            dir,
            file,
            length: 0,
            process: std::process::id(),
            beside: BTreeMap::new(),
        };
        let begun = record
            .line(&json!(["ljos-migrate", 1, record.process]))
            .and_then(|()| record.is_listed());
        if let Err(e) = begun {
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        Ok(record)
    }

    /// Has the disk know the note's name too, not only what is in it.
    fn is_listed(&self) -> Result<()> {
        #[cfg(unix)]
        File::open(&self.dir)?.sync_all()?;
        Ok(())
    }

    /// Notes `step`, on the disk once this returns.
    ///
    /// # Errors
    /// It cannot be, and the step is not to be made.
    pub fn note(&mut self, step: Step<'_>) -> Result<()> {
        let line = match step {
            Step::Beside(dir) => {
                let dir = std::fs::canonicalize(dir)?;
                if self.beside.contains_key(&dir) {
                    return Ok(());
                }
                let first = first_beside(&dir)?;
                let line = json!(["in", self.name(&dir)?, first]);
                self.beside.insert(dir, first);
                line
            }
            Step::Placed(placed) => json!([
                "placed",
                self.name(&whole(placed.path())?)?,
                placed.kept_as(),
                placed.wrote()
            ]),
            Step::Renamed { was, is } => {
                json!(["renamed", self.name(&whole(was)?)?, self.name(&whole(is)?)?])
            }
        };
        self.line(&line)
    }

    /// Notes that everything is in its place: what was kept may go.
    ///
    /// # Errors
    /// It cannot be noted.
    pub fn done(&mut self) -> Result<()> {
        self.line(&json!(["done"]))
    }

    /// Takes the note away, once what it says is undone or done, and with
    /// it what the run has left beside the files, but for `kept`.
    pub fn end(self, kept: &[PathBuf]) {
        for (dir, first) in &self.beside {
            sweep(dir, self.process, *first, kept);
        }
        let _ = std::fs::remove_file(self.dir.join(NAME));
    }

    fn line(&mut self, line: &Value) -> Result<()> {
        let line = format!("{line}\n");
        let wrote = (self.file.write_all(line.as_bytes())).and_then(|()| self.file.sync_data());
        if let Err(e) = wrote {
            // Part of a line would spoil the next.
            let _ = self.file.set_len(self.length);
            let _ = self.file.seek(SeekFrom::Start(self.length));
            return Err(Error::new(
                e.kind(),
                format!("{NAME} cannot be written: {e}"),
            ));
        }
        self.length += line.len() as u64;
        Ok(())
    }

    /// `path`, whole, as the note names it.
    fn name<'p>(&self, path: &'p Path) -> Result<&'p str> {
        let name = path.strip_prefix(&self.dir).unwrap_or(path);
        name.to_str().ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidData,
                format!("{NAME} cannot name {}: it is not Unicode", path.display()),
            )
        })
    }
}

/// `path` with its directory as the disk has it: the file itself may be a
/// link, or not be there.
fn whole(path: &Path) -> Result<PathBuf> {
    let dir = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
    Ok(std::fs::canonicalize(dir.unwrap_or(Path::new(".")))?.join(name))
}

/// Whether the file at `path` is still `file`, where the disk can say.
fn is_at(file: &File, path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let id = |of: std::fs::Metadata| (of.dev(), of.ino());
        let there = std::fs::symlink_metadata(path).map(id);
        matches!((file.metadata().map(id), there), (Ok(file), Ok(there)) if file == there)
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        path.exists()
    }
}

fn running(path: &Path) -> String {
    format!(
        "{}: another `ljos migrate --write` is running here; run this again once it is done",
        path.display()
    )
}

/// A step of a run: made by this one, or as a stopped one [`Noted`] it.
#[derive(Debug)]
pub(super) enum Did<P = Placed> {
    Placed(P),
    /// A file renamed, and what it is named now.
    Renamed(PathBuf, PathBuf),
}

/// The note of a run that was stopped, locked.
pub(super) struct Stopped {
    pub record: Record,
    /// What it did, or was about to when it was stopped.
    pub did: Vec<Did<Noted>>,
    /// Whether everything was in its place.
    done: bool,
    /// What it did that is not undone for it, with why.
    refused: Vec<String>,
}

/// Opens the note at `path`: none where it is gone by now.
///
/// # Errors
/// Its run goes on, it is not this user's, or it cannot be read.
fn open(path: &Path) -> std::result::Result<Option<Stopped>, String> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(said(path, &e)),
    };
    let is_locked = match file.try_lock() {
        Ok(()) => true,
        Err(TryLockError::WouldBlock) => return Err(running(path)),
        // No locks on this disk: the process is asked below.
        Err(TryLockError::Error(_)) => false,
    };
    if !is_at(&file, path) {
        return Ok(None);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let owner = file.metadata().map_err(|e| said(path, &e))?.uid();
        if ljos_mcp_core::effective_uid().is_some_and(|uid| uid != owner) {
            return Err(format!(
                "{}: a `ljos migrate --write` of another user was stopped here; have them run it again, which puts the files back",
                path.display()
            ));
        }
    }
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(|e| said(path, &e))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let dir = std::fs::canonicalize(dir).map_err(|e| said(path, &e))?;
    let stopped = read(dir, file, &text).ok_or_else(|| {
        format!(
            "{}: it is not a note this `ljos migrate` can read, so nothing is done; delete it if no run was stopped here",
            path.display()
        )
    })?;
    if !is_locked && ljos_mcp_core::process_alive(stopped.record.process) != Some(false) {
        return Err(running(path));
    }
    Ok(Some(stopped))
}

/// What `text`, a note in `dir`, says. None where it is no note.
fn read(dir: PathBuf, file: File, text: &str) -> Option<Stopped> {
    let mut stopped = Stopped {
        record: Record {
            dir,
            file,
            length: text.len() as u64,
            process: 0,
            beside: BTreeMap::new(),
        },
        did: Vec::new(),
        done: false,
        refused: Vec::new(),
    };
    // A last line without its end was being written when the run was
    // stopped: its step was not made.
    let lines = text
        .split_inclusive('\n')
        .filter_map(|line| line.strip_suffix('\n'));
    for (at, line) in lines.enumerate() {
        let line: Vec<Value> = serde_json::from_str(line).ok()?;
        let number = |value: &Value| u32::try_from(value.as_u64()?).ok();
        match (line.first()?.as_str()?, &line[1..]) {
            ("ljos-migrate", [version, process]) if at == 0 && version.as_u64() == Some(1) => {
                stopped.record.process = number(process)?;
            }
            _ if at == 0 => return None,
            ("in", [dir, first]) => {
                let dir = stopped.record.dir.join(dir.as_str()?);
                stopped.record.beside.insert(dir, number(first)?);
            }
            ("placed", [file, kept, wrote]) => {
                let path = stopped.record.dir.join(file.as_str()?);
                let kept = match kept {
                    Value::Null => None,
                    kept => Some((stopped.record.process, number(kept)?)),
                };
                let may = kept.is_some() || stopped.record.is_inside(&path);
                let noted = Noted::new(path, kept, wrote.as_str()?)?;
                if may {
                    stopped.did.push(Did::Placed(noted));
                } else if noted.path().symlink_metadata().is_ok() {
                    stopped.refused.push(outside(noted.path(), "taken away"));
                }
            }
            ("renamed", [was, is]) => {
                let was = stopped.record.dir.join(was.as_str()?);
                let is = stopped.record.dir.join(is.as_str()?);
                if stopped.record.is_inside(&was) && stopped.record.is_inside(&is) {
                    stopped.did.push(Did::Renamed(was, is));
                } else if is.symlink_metadata().is_ok() {
                    let out = [&is, &was].into_iter();
                    let out = out.filter(|path| !stopped.record.is_inside(path));
                    let told: Vec<_> = out.map(|path| outside(path, "renamed")).collect();
                    stopped.refused.extend(told);
                }
            }
            ("done", []) => stopped.done = true,
            _ => return None,
        }
    }
    Some(stopped)
}

/// What is said of a file outside the project that a note has this do more
/// to than put back what it held.
fn outside(path: &Path, not: &str) -> String {
    format!(
        "{}: it is outside the directory of {NAME}, so it is not {not}",
        path.display()
    )
}

impl Record {
    /// Whether `path` is of the note's directory, wherever the links on the
    /// way to it lead.
    fn is_inside(&self, path: &Path) -> bool {
        // A file whose directory is gone is gone too.
        whole(path).map_or_else(
            |e| e.kind() == ErrorKind::NotFound,
            |path| path.starts_with(&self.dir),
        )
    }
}

/// The directories of `paths`, files and directories: first the one that
/// holds them all, where there is one, which is where a run's note goes.
pub(super) fn places(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for path in paths {
        let path = ljos_compiler::roots::absolute(path);
        let dir = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(&path).to_owned()
        };
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    let shared = dirs.first().and_then(|first| {
        (first.ancestors())
            .find(|above| dirs.iter().all(|dir| dir.starts_with(above)))
            .map(Path::to_owned)
    });
    if let Some(shared) = shared
        && !dirs.contains(&shared)
    {
        dirs.insert(0, shared);
    } else {
        dirs.sort_by_key(|dir| dir.components().count());
    }
    dirs
}

/// The notes of runs that `places` are of, or are around or within.
fn notes(places: &[PathBuf]) -> Vec<PathBuf> {
    let is_note = |path: &Path| path.file_name().is_some_and(|name| name == NAME);
    let mut found = Vec::new();
    // Of the directories above, only this user's notes: anyone may write in
    // some, `/tmp` say.
    if let Some(first) = places.first() {
        for above in first.ancestors().skip(1) {
            let note = above.join(NAME);
            if is_own(&note) {
                found.push(note);
            }
        }
    }
    for dir in places {
        let mut below = Vec::new();
        // One that cannot be read is said where its files are looked for.
        let _ = files_below(dir, is_note, &mut below);
        for note in below {
            if !found.contains(&note) {
                found.push(note);
            }
        }
    }
    found
}

/// Whether there is a file at `path` that is this user's.
fn is_own(path: &Path) -> bool {
    let Ok(there) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        there.is_file() && ljos_mcp_core::effective_uid().is_none_or(|uid| uid == there.uid())
    }
    #[cfg(not(unix))]
    there.is_file()
}

/// Puts back what runs that were stopped did to the files of `places`, and
/// takes away what they left there: a line for each. A dry run (`write`
/// false) only finds them.
///
/// # Errors
/// A run is not to go on: another does, or what one did is not all undone.
/// Each line says what is so.
pub(super) fn recover(
    places: &[PathBuf],
    write: bool,
) -> std::result::Result<Vec<String>, Vec<String>> {
    let mut back = Vec::new();
    for path in notes(places) {
        let Some(mut stopped) = open(&path).map_err(|why| vec![why])? else {
            continue;
        };
        // Stopped before it did anything, or after it did everything.
        if stopped.done || (stopped.did.is_empty() && stopped.refused.is_empty()) {
            if write {
                stopped.record.end(&[]);
            }
            continue;
        }
        let what = format!(
            "{}: a `ljos migrate --write` was stopped here",
            path.display()
        );
        if !write {
            return Err(vec![format!(
                "{what}; run `ljos migrate --write` again, which puts the files back first"
            )]);
        }
        let refused = std::mem::take(&mut stopped.refused);
        let mut stuck = Journal::of(stopped).undo();
        stuck.extend(refused);
        if !stuck.is_empty() {
            stuck.insert(0, format!("{what}, and not all it did is undone"));
            stuck.push(
                "nothing else is done: see to the files named above, then run this again"
                    .to_owned(),
            );
            return Err(stuck);
        }
        back.push(format!("{what}; what it had written is put back as it was"));
    }
    Ok(back)
}

#[cfg(test)]
mod tests {
    use ljos_compiler::rename::{LjosPlan, plan_ljos};
    use ljos_compiler::staged::Staged;

    use super::*;

    const A: &str = "B {}\n";
    const B: &str = "Loader { source: \"A.qml\" }\n";
    const QMLDIR: &str = "A 1.0 A.qml\nB 1.0 B.qml\n";

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in [("A.qml", A), ("B.qml", B), ("qmldir", QMLDIR)] {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        dir
    }

    /// Every file of `dir`, the hidden ones too, with what it holds.
    fn held(dir: &Path) -> BTreeMap<String, String> {
        (std::fs::read_dir(dir).unwrap())
            .map(|entry| {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                (name, std::fs::read_to_string(path).unwrap())
            })
            .collect()
    }

    /// The first `steps` steps of a run on [`project`], five in all: each
    /// text put in its place, then each file renamed, which rewrites the
    /// files that name it.
    fn run(dir: &Path, steps: usize) -> Journal {
        let journal = Journal::default();
        journal.begin(&[dir.to_owned()]).unwrap();
        let texts = [
            ("A.qml", "// A\nB {}\n", Some(A)),
            ("B.qml", "// B\nLoader { source: \"A.qml\" }\n", Some(B)),
            ("New.lts", "export {}\n", None),
        ];
        for (name, text, read) in texts.into_iter().take(steps) {
            let staged = journal.stage(&dir.join(name), text, read).unwrap();
            journal.place(staged).unwrap();
        }
        for name in ["A.qml", "B.qml"].iter().take(steps.saturating_sub(3)) {
            let Ok(LjosPlan::Rename(plan)) = plan_ljos(dir, &dir.join(name)) else {
                panic!("{name} is renamed");
            };
            assert!(journal.rename(&plan).is_ok(), "{name}");
        }
        journal
    }

    /// Leaves `journal` as a process that is stopped does: nothing is
    /// dropped, and the note is locked no longer. `more` is written to it.
    fn stop(dir: &Path, journal: Journal, more: &str) {
        std::mem::forget(journal);
        let note = dir.join(NAME);
        let text = std::fs::read_to_string(&note).unwrap();
        // Another file by that name, as this process has the first locked.
        std::fs::remove_file(&note).unwrap();
        std::fs::write(&note, text + more).unwrap();
    }

    fn recovered(dir: &Path, write: bool) -> std::result::Result<Vec<String>, Vec<String>> {
        recover(&[dir.to_owned()], write)
    }

    /// Wherever a run is stopped, the files are put back as they were, and
    /// nothing it made is left.
    #[test]
    fn a_run_stopped_after_any_step_is_put_back() {
        for steps in 0..=5 {
            let dir = project();
            let before = held(dir.path());
            stop(dir.path(), run(dir.path(), steps), "");
            assert!(held(dir.path()).len() > before.len(), "{steps}");
            let back = recovered(dir.path(), true).unwrap();
            assert_eq!(back.len(), usize::from(steps > 0), "{steps}: {back:?}");
            assert_eq!(held(dir.path()), before, "after {steps} steps");
        }
    }

    /// A step is noted before it is made, so the last may not have been, and
    /// the last line may be there in part.
    #[test]
    fn a_step_that_was_noted_and_not_made_is_no_step() {
        let hash = "0".repeat(32);
        for more in [
            "[\"renamed\",\"B.qml\",\"B.ljos\"]\n".to_owned(),
            format!("[\"placed\",\"More.lts\",null,\"{hash}\"]\n"),
            format!("[\"placed\",\"B.qml\",99999,\"{hash}\"]\n"),
            "[\"renamed\",\"B.q".to_owned(),
        ] {
            let dir = project();
            let before = held(dir.path());
            stop(dir.path(), run(dir.path(), 4), &more);
            let back = recovered(dir.path(), true);
            assert!(back.is_ok(), "{more}: {back:?}");
            assert_eq!(held(dir.path()), before, "{more}");
        }
    }

    /// Everything was in its place: only what was kept is still to go.
    #[test]
    fn a_run_stopped_once_it_was_done_stays_done() {
        let dir = project();
        stop(dir.path(), run(dir.path(), 5), "[\"done\"]\n");
        assert_eq!(recovered(dir.path(), true).unwrap(), [""; 0]);
        let now = held(dir.path());
        let names: Vec<_> = now.keys().map(String::as_str).collect();
        assert_eq!(names, ["A.ljos", "B.ljos", "New.lts", "qmldir"]);
        assert_eq!(now["qmldir"], "A 1.0 A.ljos\nB 1.0 B.ljos\n");
    }

    #[test]
    fn a_dry_run_says_a_run_was_stopped_and_changes_nothing() {
        let dir = project();
        stop(dir.path(), run(dir.path(), 4), "");
        let before = held(dir.path());
        let why = recovered(dir.path(), false).unwrap_err();
        let [why] = &why[..] else { panic!("{why:?}") };
        assert!(why.contains("was stopped here; run"), "{why}");
        assert_eq!(held(dir.path()), before);
    }

    /// The note of a run that goes on is locked, and is no one else's.
    #[test]
    fn a_run_that_goes_on_is_left_alone() {
        let dir = project();
        let journal = run(dir.path(), 4);
        let before = held(dir.path());
        for write in [false, true] {
            let why = recovered(dir.path(), write).unwrap_err();
            let [why] = &why[..] else { panic!("{why:?}") };
            assert!(why.contains("is running here"), "{why}");
        }
        let second = Journal::default().begin(&[dir.path().to_owned()]);
        assert!(second.unwrap_err().contains("is running here"));
        assert_eq!(held(dir.path()), before);
        assert_eq!(journal.undo(), [""; 0]);
        assert_eq!(held(dir.path()), held(project().path()));
    }

    /// Someone who edits a file after the run was stopped keeps the edit,
    /// and is told where what it held before is. The rest is put back, and
    /// the next run goes on.
    #[test]
    fn an_edit_saved_after_the_run_was_stopped_stays() {
        let dir = project();
        stop(dir.path(), run(dir.path(), 3), "");
        std::fs::write(dir.path().join("A.qml"), "// mine\n").unwrap();
        let why = recovered(dir.path(), true).unwrap_err();
        let [_, stuck, _] = &why[..] else {
            panic!("{why:?}")
        };
        let (_, kept) = stuck.split_once("; what it held is in ").unwrap();
        assert_eq!(std::fs::read_to_string(kept).unwrap(), A);
        let now = held(dir.path());
        assert_eq!(now["A.qml"], "// mine\n");
        assert_eq!(now["B.qml"], B);
        assert_eq!(now.len(), 4, "{now:?}");
        assert_eq!(recovered(dir.path(), true).unwrap(), [""; 0]);
        assert_eq!(held(dir.path()), now);
    }

    /// A note that came with a project takes and renames nothing outside it.
    #[test]
    fn a_note_does_nothing_to_files_outside_its_directory() {
        let above = tempfile::tempdir().unwrap();
        let other = above.path().join("other.txt");
        let placed = Staged::new(&other, "theirs").unwrap().place().unwrap();
        let hash = placed.wrote();
        drop(placed);
        let dir = above.path().join("project");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("In.qml"), "in").unwrap();
        let note = format!(
            "[\"ljos-migrate\",1,1]\n[\"placed\",\"../other.txt\",null,\"{hash}\"]\n\
             [\"renamed\",\"../Out.qml\",\"In.qml\"]\n\
             [\"renamed\",\"New.qml\",\"../other.txt\"]\n"
        );
        std::fs::write(dir.join(NAME), note).unwrap();
        let why = recovered(&dir, true).unwrap_err();
        let told = why.iter().filter(|why| why.contains("it is outside the"));
        assert_eq!(told.count(), 3, "{why:?}");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "theirs");
        assert!(!above.path().join("Out.qml").exists());
        let names: Vec<_> = held(&dir).into_keys().collect();
        assert_eq!(names, ["In.qml"]);
    }

    /// A note of another version, or something else by that name, is not
    /// guessed at.
    #[test]
    fn what_is_no_note_stops_the_run_and_stays() {
        for text in [
            "mine\n",
            "[\"ljos-migrate\",2,1]\n",
            "[\"ljos-migrate\",1,1]\n[\"removed\",\"A.qml\"]\n",
        ] {
            let dir = project();
            std::fs::write(dir.path().join(NAME), text).unwrap();
            let before = held(dir.path());
            let why = recovered(dir.path(), true).unwrap_err();
            assert!(why[0].contains("not a note"), "{text}: {why:?}");
            assert_eq!(held(dir.path()), before);
        }
    }

    /// One that is damaged further on takes nothing away on the way there:
    /// what the files held may be kept nowhere else.
    #[test]
    fn a_damaged_note_takes_nothing_away() {
        let dir = project();
        stop(dir.path(), run(dir.path(), 4), "mine\n");
        let before = held(dir.path());
        for write in [false, true] {
            let why = recovered(dir.path(), write).unwrap_err();
            assert!(why[0].contains("not a note"), "{why:?}");
            assert_eq!(held(dir.path()), before);
        }
    }

    /// The note goes where all the files given are below.
    #[test]
    fn a_note_goes_in_the_directory_that_holds_all_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let [app, lib] = ["app", "lib"].map(|name| dir.path().join(name));
        for dir in [&app, &lib] {
            std::fs::create_dir(dir).unwrap();
        }
        let main = app.join("Main.qml");
        std::fs::write(&main, "").unwrap();
        let above = ljos_compiler::roots::absolute(dir.path());
        assert_eq!(places(&[main.clone(), lib])[0], above);
        assert_eq!(places(&[main]), [above.join("app")]);
    }
}
