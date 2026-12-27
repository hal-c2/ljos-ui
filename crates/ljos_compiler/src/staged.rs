//! A file's new text, written whole beside it before the file is touched,
//! then put in its place: the file holds its old text or the new, never
//! part of one, even when the disk fills part way. What was there can be
//! put back, so a command that writes several files can write all of them
//! or none (`ljos migrate --write`).
//!
//! What a file held when its new text was worked out can be told to the
//! text ([`Staged::over`]), which is then never put over anything else:
//! an edit someone saved in the meantime stays.

use std::{
    fs::{File, Metadata, OpenOptions},
    io::{Error, ErrorKind, Result},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

/// A text written beside the file it is for. Dropped, it is taken away.
#[derive(Debug)]
pub struct Staged {
    /// The file as it was named, and where it is: where a link leads, as a
    /// write through the link would have it.
    named: PathBuf,
    path: PathBuf,
    /// The file the text is in, which this made; none once it is placed.
    beside: Option<PathBuf>,
    /// Whether the file was there: a new one is never put over another.
    there: bool,
    /// What the file held when it was read, where that is known.
    over: Option<Wrote>,
    wrote: Wrote,
}

/// What is about to be done to a user's files, told before it is, so that
/// whoever is told can undo it even if this process is stopped half way.
#[derive(Debug, Clone, Copy)]
pub enum Step<'a> {
    /// Texts are about to be written in this directory, beside the files
    /// they are for.
    Beside(&'a Path),
    /// A text is about to be put in its file's place. What the file holds
    /// is kept already.
    Placed(&'a Placed),
    /// The file at `was` is about to be named `is`.
    Renamed {
        /// The name it has.
        was: &'a Path,
        /// The name it is given.
        is: &'a Path,
    },
}

impl Staged {
    /// Writes `text` beside the file at `path`, there or not, with the
    /// permissions and the group of the one there.
    ///
    /// DECISION: the file is replaced, not written in place, so a hard link
    /// to it keeps the old text; a file that is not writable is refused, as
    /// a write in place would refuse it, rather than replaced. So is one
    /// whose group the new file cannot be given, as another group could
    /// then read it. Its owner is kept only where whoever runs this may
    /// give files away.
    ///
    /// # Errors
    /// The file is read-only, its group cannot be kept, or `text` cannot be
    /// written beside it.
    pub fn new(path: &Path, text: &str) -> Result<Self> {
        Self::with(path, text, synced)
    }

    /// [`new`](Self::new), with the bytes put on disk, and synced, by
    /// `write`, so a test can have a write fail part way, as on a full disk.
    /// It is given `path` and the file staged for it, open: nothing is
    /// opened by the staged file's name.
    pub(crate) fn with(
        path: &Path,
        text: &str,
        write: impl Fn(&Path, &mut File, &str) -> Result<()>,
    ) -> Result<Self> {
        let named = path.to_owned();
        let there = writable(path)?;
        let path = match there {
            Some(_) => std::fs::canonicalize(path)?,
            None => path.to_owned(),
        };
        let (staged, mut file) = beside(&path, |new| made(new, there.as_ref()))?;
        // Before the write, so one that fails takes what it wrote away.
        let staged = Self {
            named,
            path,
            beside: Some(staged),
            there: there.is_some(),
            over: None,
            wrote: Wrote::of(text.as_bytes()),
        };
        write(&staged.named, &mut file, text)?;
        if let Some(there) = there {
            file.set_permissions(there.permissions())?;
        }
        Ok(staged)
    }

    /// The file, as it was named.
    pub fn named(&self) -> &Path {
        &self.named
    }

    /// Says what the file held when it was read to work this text out, or
    /// that there was none: the text is then put over nothing else. Without
    /// it, whatever the file holds is replaced.
    #[must_use]
    pub fn over(mut self, read: Option<&str>) -> Self {
        self.there = read.is_some();
        self.over = read.map(|read| Wrote::of(read.as_bytes()));
        self
    }

    /// Puts the text in the file's place.
    ///
    /// # Errors
    /// It cannot be, a file that was not there is now, or the file holds
    /// something else than what the text is to be put [`over`](Self::over).
    /// The file is then as it was.
    pub fn place(self) -> Result<Placed> {
        self.place_noting(|_| Ok(()))
    }

    /// [`place`](Self::place), with `note` told of it once what the file
    /// holds is kept, and before the file is touched. Where `note` fails,
    /// the file is not touched.
    ///
    /// The file is compared last of all, right before it is replaced, and
    /// what was kept is compared again after: the old file itself is kept
    /// where the disk can, so what an editor wrote into it in between is
    /// found there, and put back. An editor that saves by putting a file of
    /// its own in the place, between the comparison and this one's, is not
    /// seen: no disk offers a replacement that compares.
    ///
    /// # Errors
    /// As [`place`](Self::place), or `note` fails.
    pub fn place_noting(self, note: impl FnOnce(Step<'_>) -> Result<()>) -> Result<Placed> {
        self.place_with(note, || ())
    }

    /// [`place_noting`](Self::place_noting), with `compared` called between
    /// the comparison and the replacement, so a test can write there.
    fn place_with(
        mut self,
        note: impl FnOnce(Step<'_>) -> Result<()>,
        compared: impl FnOnce(),
    ) -> Result<Placed> {
        let was = if self.there {
            Some(kept(&self.path)?)
        } else if self.path.symlink_metadata().is_ok() {
            return Err(Error::new(
                ErrorKind::AlreadyExists,
                "a file was put there after it was looked for, and is left; run this again",
            ));
        } else {
            None
        };
        let placed = Placed {
            named: self.named.clone(),
            path: self.path.clone(),
            was,
            wrote: vec![self.wrote],
        };
        // Dropped on a failure, `placed` takes the old file's copy away.
        note(Step::Placed(&placed))?;
        if let Some(read) = self.over
            && !read.is_in(&self.path)?
        {
            return Err(changed());
        }
        compared();
        if let Some(beside) = &self.beside {
            std::fs::rename(beside, &self.path)?;
        }
        self.beside = None;
        if let (Some(read), Some(was)) = (self.over, &placed.was)
            && !read.is_in(was)?
        {
            return Err(placed.undo().err().unwrap_or_else(changed));
        }
        Ok(placed)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        // Left behind, it would be found by the next walk.
        if let Some(beside) = &self.beside {
            let _ = std::fs::remove_file(beside);
        }
    }
}

/// Puts `text` in the place of the file at `path`, whose text `read` it was
/// worked out from, or that there was no file: for a command that writes one
/// file and has nothing to put back if a later one fails.
///
/// # Errors
/// `text` cannot be written there, or the file holds something else than
/// `read` by now ([`Staged::over`]). It is then as it was.
pub fn rewrite(path: &Path, read: Option<&str>, text: &str) -> Result<()> {
    Staged::new(path, text)?.over(read).place().map(drop)
}

/// Why a text is not put over what a file holds by now.
fn changed() -> Error {
    Error::other("it was changed after it was read, and is left with that change; run this again")
}

/// A text put in a file's place, with what was there kept beside it until
/// this is dropped.
#[derive(Debug)]
pub struct Placed {
    named: PathBuf,
    path: PathBuf,
    was: Option<PathBuf>,
    /// The texts put there, one after the other: the last is there now.
    wrote: Vec<Wrote>,
}

impl Placed {
    /// Where the file is: where a link leads.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file what this one held is kept in, where it was there.
    pub fn kept(&self) -> Option<&Path> {
        self.was.as_deref()
    }

    /// The number that tells [`kept`](Self::kept) from the other files this
    /// process made beside this one.
    pub fn kept_as(&self) -> Option<u32> {
        let name = self.was.as_ref()?.file_name()?.to_str()?;
        Some(process_and_number(name)?.1)
    }

    /// What the text put there last is known by, as hexadecimal digits.
    pub fn wrote(&self) -> String {
        self.wrote.last().map_or_else(String::new, Wrote::digits)
    }

    /// Whether the file holds a text that was put there.
    ///
    /// # Errors
    /// The file cannot be read.
    pub fn holds(&self) -> Result<bool> {
        self.is_ours(&self.path)
    }

    /// Whether `text` is one that was put there.
    pub fn is_of(&self, text: &str) -> bool {
        self.wrote.contains(&Wrote::of(text.as_bytes()))
    }

    fn is_ours(&self, path: &Path) -> Result<bool> {
        Ok(self.wrote.contains(&Wrote::of(&std::fs::read(path)?)))
    }

    /// Takes `later` into this one where what it kept is gone: it was taken
    /// into this one before, by the process that noted both, or never put
    /// there.
    pub fn and_gone(&mut self, later: &Noted) {
        self.wrote.push(later.wrote);
    }

    /// The file, as it was named.
    pub fn named(&self) -> &Path {
        &self.named
    }

    /// Takes `later`, a text put in the same file's place after this one,
    /// into this one, which then puts back what was there before both.
    ///
    /// # Errors
    /// `later`, to be undone on its own and before this, where the file did
    /// not hold this one's text in between: someone else wrote it then, and
    /// what they wrote is what `later` puts back.
    pub fn then(&mut self, later: Self) -> std::result::Result<(), Self> {
        let between = later.was.as_ref().map(|was| self.is_ours(was));
        if !matches!(between, Some(Ok(true))) {
            return Err(later);
        }
        self.wrote.extend(&later.wrote);
        Ok(())
    }

    /// Puts back what was there: the file as it was, or none.
    ///
    /// DECISION: a file that holds anything but a text put there, or what it
    /// held before, was changed since, and is left as it is. One that is
    /// gone is put back, as nothing is lost by it. A change made while this
    /// runs, after the file is looked at, is not seen.
    ///
    /// # Errors
    /// It cannot be, or the file was changed since; the old text is then
    /// kept where the error says.
    pub fn undo(mut self) -> Result<()> {
        let held = self.was.as_ref().map(|was| same(was, &self.path));
        if let Some(Ok(true)) = held {
            // It was put back, or never replaced, and what is kept goes.
            return Ok(());
        }
        let was = self.was.take();
        let undone = match (self.holds(), &was) {
            (Ok(false), _) => Err(Error::other("it was changed since it was written")),
            (Err(e), None) if e.kind() == ErrorKind::NotFound => Ok(()),
            (Err(e), _) if e.kind() != ErrorKind::NotFound => Err(e),
            (_, Some(was)) => std::fs::rename(was, &self.path),
            (_, None) => std::fs::remove_file(&self.path),
        };
        undone.map_err(|e| match &was {
            Some(was) => Error::new(
                e.kind(),
                format!("{e}; what it held is in {}", was.display()),
            ),
            None => e,
        })
    }
}

impl Drop for Placed {
    fn drop(&mut self) {
        if let Some(was) = &self.was {
            let _ = std::fs::remove_file(was);
        }
    }
}

/// A text put in a file's place by a process that was stopped, as it noted
/// it. This only says so: dropped, it takes nothing away, as what the file
/// held may be kept nowhere else.
#[derive(Debug)]
pub struct Noted {
    path: PathBuf,
    was: Option<PathBuf>,
    wrote: Wrote,
}

impl Noted {
    /// One from where the file is, the process and the number of the file
    /// what it held is kept in ([`Placed::kept_as`]), or none where there was
    /// no file, and what the text is known by ([`Placed::wrote`]). None where
    /// `wrote` is not of a text.
    pub fn new(path: PathBuf, kept: Option<(u32, u32)>, wrote: &str) -> Option<Self> {
        let wrote = Wrote::read(wrote)?;
        let was = kept.map(|(process, number)| named_beside(&path, process, number));
        Some(Self { path, was, wrote })
    }

    /// Where the file is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file what this one held is kept in, where it was there.
    pub fn kept(&self) -> Option<&Path> {
        self.was.as_deref()
    }

    /// The text as this process's own, to undo: what is kept goes with it.
    pub fn placed(self) -> Placed {
        Placed {
            named: self.path.clone(),
            path: self.path,
            was: self.was,
            wrote: vec![self.wrote],
        }
    }
}

/// Whether two files hold the same.
fn same(one: &Path, other: &Path) -> Result<bool> {
    Ok(std::fs::read(one)? == std::fs::read(other)?)
}

/// What a text is known by later, without keeping it: a run may put
/// thousands in place. The same in every process, as another may be the one
/// that undoes what this one did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wrote(u128);

impl Wrote {
    fn of(text: &[u8]) -> Self {
        let mut half = [0; 16];
        half.copy_from_slice(&blake3::hash(text).as_bytes()[..16]);
        Self(u128::from_be_bytes(half))
    }

    fn digits(&self) -> String {
        format!("{:032x}", self.0)
    }

    fn read(digits: &str) -> Option<Self> {
        let whole = digits.len() == 32 && digits.bytes().all(|b| b.is_ascii_hexdigit());
        whole.then(|| u128::from_str_radix(digits, 16).ok().map(Self))?
    }

    /// Whether the file at `path` holds the text this is of.
    fn is_in(self, path: &Path) -> Result<bool> {
        Ok(Self::of(&std::fs::read(path)?) == self)
    }
}

/// Gives the file at `is` the name `was`: back, where it had it.
///
/// # Errors
/// It cannot be, or another file has that name by now.
pub fn name_back(is: &Path, was: &Path) -> Result<()> {
    if was.symlink_metadata().is_ok() {
        return Err(Error::new(
            ErrorKind::AlreadyExists,
            format!("another file is at {} now", was.display()),
        ));
    }
    std::fs::rename(is, was)
}

/// What the disk says of the file at `path`, or none where there is no
/// file.
///
/// # Errors
/// The file is read-only.
pub fn writable(path: &Path) -> Result<Option<Metadata>> {
    match std::fs::metadata(path) {
        Ok(there) if there.permissions().readonly() => Err(Error::new(
            ErrorKind::PermissionDenied,
            "the file is read-only",
        )),
        Ok(there) => Ok(Some(there)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Writes `text` to `file`, synced through the handle that wrote it:
/// Windows syncs only through one that may write.
pub(crate) fn synced(_: &Path, file: &mut File, text: &str) -> Result<()> {
    std::io::Write::write_all(file, text.as_bytes())?;
    file.sync_all()
}

/// The file at `path` kept beside it under a name of its own, which is
/// returned: as the file itself where the disk can, which needs no room on
/// a full one, else as a copy.
fn kept(path: &Path) -> Result<PathBuf> {
    if let Ok((was, ())) = beside(path, |new| std::fs::hard_link(path, new)) {
        return Ok(was);
    }
    copied(path)
}

/// A copy of the file at `path` beside it, for no others to read.
fn copied(path: &Path) -> Result<PathBuf> {
    let mut from = File::open(path)?;
    let there = from.metadata()?;
    let (was, mut to) = beside(path, |new| made(new, Some(&there)))?;
    let copied = std::io::copy(&mut from, &mut to)
        .and_then(|_| to.set_permissions(there.permissions()))
        .and_then(|()| to.sync_all());
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&was);
        return Err(e);
    }
    Ok(was)
}

/// A new file at `path`, open to write: never one that is there, nor what
/// a link there leads to. Where it is to stand in for the file `there` is
/// of, it has that one's group, and is for its owner alone until it is
/// given the permissions: a new file's group is this process's, or its
/// directory's.
fn made(path: &Path, there: Option<&Metadata>) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if there.is_some() {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    if let Some(there) = there
        && let Err(e) = given(&file, there)
    {
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    #[cfg(not(unix))]
    let _ = there;
    Ok(file)
}

/// Gives `file` the group of the file `there` is of, and its owner where
/// this process may.
#[cfg(unix)]
fn given(file: &File, there: &Metadata) -> Result<()> {
    use std::os::unix::fs::{MetadataExt as _, fchown};
    let now = file.metadata()?;
    // Asked for only where it differs: some disks refuse any change.
    if now.gid() != there.gid() {
        fchown(file, None, Some(there.gid())).map_err(|e| {
            Error::new(
                e.kind(),
                format!("its group ({}) cannot be kept: {e}", there.gid()),
            )
        })?;
    }
    if now.uid() != there.uid() {
        // Only root may. Another's file one may write becomes one's own,
        // for the same group and with the same permissions.
        let _ = fchown(file, Some(there.uid()), None);
    }
    Ok(())
}

/// How many names are tried for a file beside another. A name is taken
/// where a run that was stopped left its file, or where someone put one.
const NAMES: u32 = 1000;

/// What ends the name of every file made beside another here.
const ENDS: &str = ".ljos-staged";

/// The name of the file numbered `number` that the process `process` makes
/// beside `path`.
fn named_beside(path: &Path, process: u32, number: u32) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.{process}.{number}{ENDS}"))
}

/// The process and the number in a name [`named_beside`] gives, or none in
/// any other.
fn process_and_number(name: &str) -> Option<(u32, u32)> {
    let (rest, number) = name
        .strip_prefix('.')?
        .strip_suffix(ENDS)?
        .rsplit_once('.')?;
    let (_, process) = rest.rsplit_once('.')?;
    Some((process.parse().ok()?, number.parse().ok()?))
}

/// The number the next file made beside another has, at the least.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// The number from which on the files beside others in `dir` are this
/// process's. One with its number may have run before, in a container
/// always, and left what it kept there for someone.
///
/// # Errors
/// The directory cannot be read.
pub fn first_beside(dir: &Path) -> Result<u32> {
    let mut first = 0;
    for entry in std::fs::read_dir(dir)? {
        let made = (entry?.file_name().to_str()).and_then(process_and_number);
        if let Some((by, number)) = made
            && by == std::process::id()
        {
            first = first.max(number.saturating_add(1));
        }
    }
    Ok(NEXT.fetch_max(first, Ordering::Relaxed).max(first))
}

/// Takes away the files in `dir` that the process `process` made there
/// beside others, numbered from `first` on, and did not get to take away,
/// but for `kept`. A link by such a name is not one of them.
pub fn sweep(dir: &Path, process: u32, first: u32, kept: &[PathBuf]) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let made = name.to_str().and_then(process_and_number);
        if made.is_some_and(|(by, number)| by == process && number >= first)
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && !kept
                .iter()
                .any(|kept| kept.file_name() == Some(name.as_os_str()))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// What `make` makes at a name of its own beside `path`, which no walk
/// takes for a file of the project's, with that name. `make` refuses a
/// name that is taken with [`ErrorKind::AlreadyExists`], and is then given
/// another: what is there is not this run's to write or take away.
fn beside<T>(path: &Path, make: impl Fn(&Path) -> Result<T>) -> Result<(PathBuf, T)> {
    let mut tried = 0;
    loop {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let new = named_beside(path, std::process::id(), number);
        match make(&new) {
            Ok(made) => return Ok((new, made)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && tried < NAMES => tried += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::{fs::Permissions, os::unix::fs::MetadataExt as _};

    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_text_is_put_in_place_and_what_was_there_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("Old.qml"), dir.path().join("New.ts"));
        std::fs::write(&old, "old").unwrap();
        let staged = [
            Staged::new(&old, "changed").unwrap(),
            Staged::new(&new, "made").unwrap(),
        ];
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert!(!new.exists());
        let placed = staged.map(|staged| staged.place().unwrap());
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "changed");
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "made");
        for placed in placed {
            placed.undo().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(names(dir.path()), ["Old.qml"]);
    }

    /// What someone wrote in a file since is theirs: it is left, and what
    /// was there before is kept where the error says.
    #[test]
    fn a_file_changed_since_is_not_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("Old.qml"), dir.path().join("New.ts"));
        std::fs::write(&old, "old").unwrap();
        let placed = [&old, &new].map(|p| Staged::new(p, "ours").unwrap().place().unwrap());
        for file in [&old, &new] {
            // As long as what was written, so only its bytes differ.
            std::fs::write(file, "edit").unwrap();
        }
        let [of_old, of_new] = placed.map(|placed| placed.undo().unwrap_err().to_string());
        for file in [&old, &new] {
            assert_eq!(std::fs::read_to_string(file).unwrap(), "edit");
        }
        let changed = "it was changed since it was written";
        let (why, kept) = of_old.split_once("; what it held is in ").unwrap();
        assert_eq!(why, changed);
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "old");
        assert_eq!(of_new, changed);
    }

    /// Nothing is lost by putting back a file that is gone, and one that
    /// was new and is gone is as it was.
    #[test]
    fn a_file_gone_since_is_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("Old.qml"), dir.path().join("New.ts"));
        std::fs::write(&old, "old").unwrap();
        for file in [&old, &new] {
            let placed = Staged::new(file, "ours").unwrap().place().unwrap();
            std::fs::remove_file(file).unwrap();
            placed.undo().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(names(dir.path()), ["Old.qml"]);
    }

    /// Texts put in one file's place one after another are undone as one,
    /// unless someone else wrote the file between them: what they wrote is
    /// then what is put back.
    #[test]
    fn a_file_written_twice_is_put_back_to_what_only_this_run_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("qmldir");
        let place = |text: &str| Staged::new(&file, text).unwrap().place().unwrap();
        std::fs::write(&file, "old").unwrap();
        let mut first = place("one");
        assert!(first.then(place("two")).is_ok());
        // What it held first is all that is kept.
        assert_eq!(names(dir.path()).len(), 2);
        first.undo().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");

        let mut first = place("one");
        std::fs::write(&file, "edit").unwrap();
        let later = first.then(place("two")).unwrap_err();
        later.undo().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "edit");
        assert!(first.undo().is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "edit");
    }

    /// A file is not named back over one that took its name since.
    #[test]
    fn a_name_taken_since_is_not_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let (was, is) = (dir.path().join("size.ts"), dir.path().join("size.lts"));
        std::fs::write(&is, "ours").unwrap();
        std::fs::write(&was, "theirs").unwrap();
        let failed = name_back(&is, &was).unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&was).unwrap(), "theirs");
        std::fs::remove_file(&was).unwrap();
        name_back(&is, &was).unwrap();
        assert_eq!(names(dir.path()), ["size.ts"]);
        assert_eq!(std::fs::read_to_string(&was).unwrap(), "ours");
    }

    /// Whatever becomes of a text, nothing is left beside the file.
    #[test]
    fn nothing_is_left_beside_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        std::fs::write(&file, "old").unwrap();
        drop(Staged::new(&file, "never placed").unwrap());
        assert_eq!(names(dir.path()), ["Main.qml"]);
        drop(Staged::new(&file, "new").unwrap().place().unwrap());
        assert_eq!(names(dir.path()), ["Main.qml"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        let full = |_: &Path, _: &mut File, _: &str| Err(Error::from(ErrorKind::StorageFull));
        let failed = Staged::with(&file, "newer", full).unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::StorageFull);
        assert_eq!(names(dir.path()), ["Main.qml"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
    }

    /// A file made since the text was staged as a new one is another's.
    #[test]
    fn a_new_file_is_not_put_over_one_made_since() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.rows.ts");
        let staged = Staged::new(&file, "ours").unwrap();
        std::fs::write(&file, "theirs").unwrap();
        let failed = staged.place().unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs");
        assert_eq!(names(dir.path()), ["Main.rows.ts"]);
    }

    /// The names tried next may be known, and links put there: what they
    /// lead to is not written, and they are left where they are. A text and
    /// a file kept both get a name nothing has.
    #[cfg(unix)]
    #[test]
    fn a_name_that_is_taken_is_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let (app, away) = (dir.path().join("app"), dir.path().join("away"));
        std::fs::create_dir(&app).unwrap();
        std::fs::write(&away, "someone's").unwrap();
        let file = app.join("Main.qml");
        std::fs::write(&file, "old").unwrap();
        // A name is this process's, then a number counted up: the tests
        // that run beside this one take some of these first.
        let (first, ()) = beside(&file, |_| Ok(())).unwrap();
        let first = first.to_string_lossy().into_owned();
        let (head, number) = first
            .trim_end_matches(".ljos-staged")
            .rsplit_once('.')
            .unwrap();
        let number: u32 = number.parse().unwrap();
        let taken: Vec<PathBuf> = (number + 1..number + 200)
            .map(|n| PathBuf::from(format!("{head}.{n}.ljos-staged")))
            .collect();
        for link in &taken {
            std::os::unix::fs::symlink(&away, link).unwrap();
        }

        let staged = Staged::new(&file, "new").unwrap();
        // Those the text's own name was found past are behind the count:
        // the file kept is to find links before it too.
        let more: Vec<PathBuf> = (number + 200..number + 600)
            .map(|n| PathBuf::from(format!("{head}.{n}.ljos-staged")))
            .filter(|link| std::os::unix::fs::symlink(&away, link).is_ok())
            .collect();
        let placed = staged.place().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        placed.undo().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");

        assert_eq!(std::fs::read_to_string(&away).unwrap(), "someone's");
        for link in taken.iter().chain(&more) {
            assert!(link.symlink_metadata().unwrap().is_symlink(), "{link:?}");
        }
        assert_eq!(names(&app).len(), 1 + taken.len() + more.len());
    }

    /// A private file's new text is private while it is written, too.
    #[cfg(unix)]
    #[test]
    fn a_staged_text_is_for_no_more_to_read_than_the_file() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, Permissions::from_mode(0o600)).unwrap();
        let seen = |_: &Path, staged: &mut File, text: &str| {
            assert_eq!(staged.metadata()?.permissions().mode() & 0o777, 0o600);
            std::io::Write::write_all(staged, text.as_bytes())
        };
        drop(Staged::with(&file, "new", seen).unwrap().place().unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    /// The new text, and a copy of the old, are for the file's group, and
    /// not for the one a new file gets, before anything is written.
    #[cfg(unix)]
    #[test]
    fn a_staged_text_has_the_group_of_the_file() {
        use std::os::unix::fs::{PermissionsExt as _, chown};
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        std::fs::write(&file, "old").unwrap();
        let own = std::fs::metadata(&file).unwrap().gid();
        // Another group this process is in, or any for root. One in a
        // single group can give a file no other, so has none to lose.
        let groups = std::process::Command::new("id").arg("-G").output().unwrap();
        let groups = String::from_utf8(groups.stdout).unwrap();
        let mut others = (groups.split_whitespace())
            .filter_map(|group| group.parse().ok())
            .chain([own + 1])
            .filter(|group| *group != own);
        let Some(group) = others.find(|group| chown(&file, None, Some(*group)).is_ok()) else {
            return;
        };
        std::fs::set_permissions(&file, Permissions::from_mode(0o640)).unwrap();
        let of = |there: Metadata| (there.gid(), there.permissions().mode() & 0o777);
        let seen = |_: &Path, staged: &mut File, text: &str| {
            assert_eq!(of(staged.metadata()?), (group, 0o600));
            std::io::Write::write_all(staged, text.as_bytes())
        };
        let copy = copied(&file).unwrap();
        assert_eq!(of(std::fs::metadata(&copy).unwrap()), (group, 0o640));
        drop(Staged::with(&file, "new", seen).unwrap().place().unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(of(std::fs::metadata(&file).unwrap()), (group, 0o640));
    }

    /// Where the file's group cannot be kept, there is no file for another
    /// group to read, and none is left behind.
    #[cfg(unix)]
    #[test]
    fn a_group_that_cannot_be_kept_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let new = dir.path().join("Main.qml");
        // The root directory's group is one only root gives a file.
        let there = std::fs::metadata("/").unwrap();
        match made(&new, Some(&there)) {
            Ok(file) => assert_eq!(file.metadata().unwrap().gid(), there.gid()),
            Err(e) => {
                let why = format!("its group ({}) cannot be kept: ", there.gid());
                assert!(e.to_string().starts_with(&why), "{e}");
                assert_eq!(names(dir.path()), [""; 0]);
            }
        }
    }

    /// A read-only file is refused, and a link is written through: the
    /// file it leads to is replaced, and the link stays one.
    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_refused_and_a_link_is_followed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        std::fs::write(&file, "old").unwrap();
        let link = dir.path().join("Link.qml");
        std::os::unix::fs::symlink("Main.qml", &link).unwrap();
        drop(Staged::new(&link, "new").unwrap().place().unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert!(link.symlink_metadata().unwrap().is_symlink());

        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
        let failed = Staged::new(&file, "newer").unwrap_err();
        assert_eq!(failed.to_string(), "the file is read-only");
        assert_eq!(names(dir.path()), ["Link.qml", "Main.qml"]);
    }

    /// A text goes over what it was made from and nothing else: an edit
    /// saved since stays, whenever it was, and nothing is left beside it.
    #[test]
    fn a_text_is_not_put_over_an_edit_saved_since_it_was_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        let write = |text: &str| std::fs::write(&file, text).unwrap();
        let read = || std::fs::read_to_string(&file).unwrap();
        let staged = || Staged::new(&file, "ours").unwrap().over(Some("read"));

        write("read");
        let before = staged();
        write("edit");
        let why = before.place().unwrap_err().to_string();
        assert!(why.starts_with("it was changed after it was read"), "{why}");
        assert_eq!((read().as_str(), names(dir.path()).len()), ("edit", 1));

        // While the step is noted, which waits for the disk.
        write("read");
        let noted = staged().place_noting(|_| {
            write("edit");
            Ok(())
        });
        assert!(noted.is_err());
        assert_eq!((read().as_str(), names(dir.path()).len()), ("edit", 1));

        write("read");
        drop(staged().place().unwrap());
        assert_eq!((read().as_str(), names(dir.path()).len()), ("ours", 1));
    }

    /// An editor that writes in place right after the comparison writes in
    /// the file that is kept, where the disk can keep the file itself.
    #[cfg(unix)]
    #[test]
    fn an_edit_written_as_the_file_is_replaced_is_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        std::fs::write(&file, "read").unwrap();
        if std::fs::hard_link(&file, dir.path().join("link")).is_err() {
            return;
        }
        std::fs::remove_file(dir.path().join("link")).unwrap();
        let staged = Staged::new(&file, "ours").unwrap().over(Some("read"));
        let placed = staged.place_with(|_| Ok(()), || std::fs::write(&file, "edit").unwrap());
        let why = placed.unwrap_err().to_string();
        assert!(why.starts_with("it was changed after it was read"), "{why}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "edit");
        assert_eq!(names(dir.path()), ["Main.qml"]);
    }

    /// A file that was not there when the text was made is another's.
    #[test]
    fn a_text_for_a_file_that_was_not_there_goes_over_none() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("New.lts");
        std::fs::write(&file, "another's").unwrap();
        let staged = Staged::new(&file, "ours").unwrap().over(None);
        let failed = staged.place().unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "another's");
        assert_eq!(names(dir.path()), ["New.lts"]);
    }

    /// A command that writes one file leaves an edit, and a file that is
    /// there now, and nothing beside them.
    #[test]
    fn one_file_is_rewritten_over_the_text_it_was_read_with() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        let read = || std::fs::read_to_string(&file).unwrap();

        rewrite(&file, None, "first").unwrap();
        assert_eq!(read(), "first");
        rewrite(&file, Some("first"), "second").unwrap();
        assert_eq!(read(), "second");

        std::fs::write(&file, "edit").unwrap();
        for before in [Some("second"), None] {
            let why = rewrite(&file, before, "third").unwrap_err().to_string();
            assert!(why.ends_with("; run this again"), "{why}");
            assert_eq!(read(), "edit");
        }
        assert_eq!(names(dir.path()), ["Main.qml"]);
    }

    /// A step that cannot be noted is not made.
    #[test]
    fn a_step_that_cannot_be_noted_leaves_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Main.qml");
        std::fs::write(&file, "old").unwrap();
        let staged = Staged::new(&file, "new").unwrap();
        let full = staged.place_noting(|_| Err(Error::from(ErrorKind::StorageFull)));
        assert_eq!(full.unwrap_err().kind(), ErrorKind::StorageFull);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names(dir.path()), ["Main.qml"]);
    }

    /// Another process puts a file back from what the one that was stopped
    /// noted of it, whether it had got to replace it or not.
    #[test]
    fn a_text_put_in_place_is_undone_from_what_was_noted_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let (file, new) = (dir.path().join("Main.qml"), dir.path().join("New.ts"));
        let noted = |placed: &Placed| {
            let kept = placed.kept_as().map(|number| (std::process::id(), number));
            Noted::new(placed.path().to_owned(), kept, &placed.wrote()).unwrap()
        };
        std::fs::write(&file, "old").unwrap();
        for path in [&file, &new] {
            let placed = Staged::new(path, "ours").unwrap().place().unwrap();
            // One that is only read takes nothing away.
            drop(noted(&placed));
            assert!(placed.kept().is_none_or(Path::exists));
            let again = noted(&placed).placed();
            assert_eq!(again.kept(), placed.kept());
            // Stopped, a process drops nothing.
            std::mem::forget(placed);
            again.undo().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names(dir.path()), ["Main.qml"]);

        // Stopped right after the step was noted, before it was made.
        for path in [&file, &new] {
            let mut before = None;
            let staged = Staged::new(path, "ours").unwrap();
            let stopped = staged.place_noting(|step| {
                if let Step::Placed(placed) = step {
                    let kept = noted(placed);
                    if let Some(was) = kept.kept() {
                        std::fs::copy(was, dir.path().join("kept")).unwrap();
                    }
                    before = Some(kept);
                }
                Err(Error::other("stopped"))
            });
            assert!(stopped.is_err());
            let before = before.unwrap();
            if let Some(was) = before.kept() {
                std::fs::rename(dir.path().join("kept"), was).unwrap();
            }
            before.placed().undo().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names(dir.path()), ["Main.qml"]);
        assert!(Noted::new(file, None, "no text's").is_none());
    }

    /// Only what a stopped process left is swept: not what is kept for
    /// someone, another process's, an earlier run's, or a link.
    #[test]
    fn a_sweep_takes_only_what_the_run_left() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let left = [
            ".Main.qml.7.3.ljos-staged",
            ".Main.qml.7.12.ljos-staged",
            ".Kept.qml.7.4.ljos-staged",
            ".Main.qml.7.2.ljos-staged",
            ".Main.qml.17.3.ljos-staged",
            "Main.qml.7.3.ljos-staged",
            ".7.3.ljos-staged",
            "Main.qml",
        ];
        for name in left {
            std::fs::write(at(name), "").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink("Main.qml", at(".Link.qml.7.5.ljos-staged")).unwrap();
        let before = names(dir.path());
        sweep(dir.path(), 7, 3, &[at(left[2])]);
        let gone: Vec<_> = (before.into_iter())
            .filter(|name| at(name).symlink_metadata().is_err())
            .collect();
        assert_eq!(gone, [left[1], left[0]]);
    }

    /// A process with the number of one that ran before writes under none of
    /// the names that one left, so what is swept as its own is.
    #[test]
    fn a_directory_s_first_number_is_past_those_there() {
        let dir = tempfile::tempdir().unwrap();
        let own = std::process::id();
        let name = format!(".Main.qml.{own}.900000.ljos-staged");
        std::fs::write(dir.path().join(name), "").unwrap();
        std::fs::write(dir.path().join(".Main.qml.0.990000.ljos-staged"), "").unwrap();
        let first = first_beside(dir.path()).unwrap();
        assert!((900_001..990_000).contains(&first), "{first}");
        let staged = Staged::new(&dir.path().join("Main.qml"), "").unwrap();
        let made = staged.beside.as_ref().unwrap().file_name().unwrap();
        let (_, number) = process_and_number(made.to_str().unwrap()).unwrap();
        assert!(number >= first, "{number} < {first}");
    }
}
