//! A file's new text, written whole beside it before the file is touched,
//! then put in its place: the file holds its old text or the new, never
//! part of one, even when the disk fills part way. What was there can be
//! put back, so a command that writes several files can write all of them
//! or none (`ljos migrate --write`).

use std::{
    fs::{File, OpenOptions, Permissions},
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
}

impl Staged {
    /// Writes `text` beside the file at `path`, there or not, with the
    /// permissions of the one there.
    ///
    /// DECISION: the file is replaced, not written in place, so a hard link
    /// to it keeps the old text; a file that is not writable is refused, as
    /// a write in place would refuse it, rather than replaced.
    ///
    /// # Errors
    /// The file is read-only, or `text` cannot be written beside it.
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
        let permissions = writable(path)?;
        let path = match permissions {
            Some(_) => std::fs::canonicalize(path)?,
            None => path.to_owned(),
        };
        let (staged, mut file) = beside(&path, |new| made(new, permissions.as_ref()))?;
        // Before the write, so one that fails takes what it wrote away.
        let staged = Self {
            named,
            path,
            beside: Some(staged),
            there: permissions.is_some(),
        };
        write(&staged.named, &mut file, text)?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
        Ok(staged)
    }

    /// The file, as it was named.
    pub fn named(&self) -> &Path {
        &self.named
    }

    /// Puts the text in the file's place.
    ///
    /// # Errors
    /// It cannot be, or a file that was not there is now. The file is then
    /// as it was.
    pub fn place(mut self) -> Result<Placed> {
        let was = if self.there {
            Some(kept(&self.path)?)
        } else if self.path.symlink_metadata().is_ok() {
            return Err(Error::from(ErrorKind::AlreadyExists));
        } else {
            None
        };
        let placed = Placed {
            named: self.named.clone(),
            path: self.path.clone(),
            was,
        };
        // Dropped on a failure, `placed` takes the old file's copy away.
        if let Some(beside) = &self.beside {
            std::fs::rename(beside, &self.path)?;
        }
        self.beside = None;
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

/// A text put in a file's place, with what was there kept beside it until
/// this is dropped.
#[derive(Debug)]
pub struct Placed {
    named: PathBuf,
    path: PathBuf,
    was: Option<PathBuf>,
}

impl Placed {
    /// The file, as it was named.
    pub fn named(&self) -> &Path {
        &self.named
    }

    /// Puts back what was there: the file as it was, or none.
    ///
    /// # Errors
    /// It cannot be; the old text is then kept where the error says.
    pub fn undo(mut self) -> Result<()> {
        let Some(was) = self.was.take() else {
            return std::fs::remove_file(&self.path);
        };
        std::fs::rename(&was, &self.path).map_err(|e| {
            Error::new(
                e.kind(),
                format!("{e}; what it held is in {}", was.display()),
            )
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

/// The permissions of the file at `path`, or none where there is no file.
///
/// # Errors
/// The file is read-only.
pub fn writable(path: &Path) -> Result<Option<Permissions>> {
    match std::fs::metadata(path) {
        Ok(there) if there.permissions().readonly() => Err(Error::new(
            ErrorKind::PermissionDenied,
            "the file is read-only",
        )),
        Ok(there) => Ok(Some(there.permissions())),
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
    let mut from = File::open(path)?;
    let permissions = from.metadata()?.permissions();
    let (was, mut to) = beside(path, |new| made(new, Some(&permissions)))?;
    let copied = std::io::copy(&mut from, &mut to)
        .and_then(|_| to.set_permissions(permissions))
        .and_then(|()| to.sync_all());
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&was);
        return Err(e);
    }
    Ok(was)
}

/// A new file at `path`, open to write: never one that is there, nor what
/// a link there leads to. It is for no more to read than `permissions`
/// let, from the start.
fn made(path: &Path, permissions: Option<&Permissions>) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(permissions) = permissions {
        use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
        options.mode(permissions.mode() & 0o777);
    }
    #[cfg(not(unix))]
    let _ = permissions;
    options.open(path)
}

/// How many names are tried for a file beside another. A name is taken
/// where a run that was stopped left its file, or where someone put one.
const NAMES: u32 = 1000;

/// What `make` makes at a name of its own beside `path`, which no walk
/// takes for a file of the project's, with that name. `make` refuses a
/// name that is taken with [`ErrorKind::AlreadyExists`], and is then given
/// another: what is there is not this run's to write or take away.
fn beside<T>(path: &Path, make: impl Fn(&Path) -> Result<T>) -> Result<(PathBuf, T)> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut tried = 0;
    loop {
        let new = path.with_file_name(format!(
            ".{name}.{}.{}.ljos-staged",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match make(&new) {
            Ok(made) => return Ok((new, made)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && tried < NAMES => tried += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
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
}
