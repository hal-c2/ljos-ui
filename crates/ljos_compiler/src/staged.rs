//! A file's new text, written whole beside it before the file is touched,
//! then put in its place: the file holds its old text or the new, never
//! part of one, even when the disk fills part way. What was there can be
//! put back, so a command that writes several files can write all of them
//! or none (`ljos migrate --write`).

use std::{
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
    beside: PathBuf,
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
    pub(crate) fn with(
        path: &Path,
        text: &str,
        write: impl Fn(&Path, &str) -> Result<()>,
    ) -> Result<Self> {
        let named = path.to_owned();
        let permissions = writable(path)?;
        let path = match permissions {
            Some(_) => std::fs::canonicalize(path)?,
            None => path.to_owned(),
        };
        // Made first, so a write that fails takes what it wrote away.
        let staged = Self {
            named,
            beside: beside(&path),
            there: permissions.is_some(),
            path,
        };
        write(&staged.beside, text)?;
        if let Some(permissions) = permissions {
            std::fs::set_permissions(&staged.beside, permissions)?;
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
    pub fn place(self) -> Result<Placed> {
        let was = if self.there {
            // Kept as the file itself where the disk can, which needs no
            // room on a full one.
            let was = beside(&self.path);
            let kept = std::fs::hard_link(&self.path, &was)
                .or_else(|_| std::fs::copy(&self.path, &was).map(drop));
            if let Err(e) = kept {
                let _ = std::fs::remove_file(&was);
                return Err(e);
            }
            Some(was)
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
        std::fs::rename(&self.beside, &self.path)?;
        Ok(placed)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        // Not there once it is placed. Left behind, it would be found by
        // the next walk.
        let _ = std::fs::remove_file(&self.beside);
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
pub fn writable(path: &Path) -> Result<Option<std::fs::Permissions>> {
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

/// Writes `text` to a new file at `path`, synced through the handle that
/// wrote it: Windows syncs only through one that may write.
pub(crate) fn synced(path: &Path, text: &str) -> Result<()> {
    let mut file = std::fs::File::create(path)?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    file.sync_all()
}

/// A name of its own beside `path`, which no walk takes for a file of the
/// project's.
fn beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(
        ".{name}.{}.{}.ljos-staged",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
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
        let full = |path: &Path, _: &str| {
            std::fs::File::create(path)?;
            Err(Error::from(ErrorKind::StorageFull))
        };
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
