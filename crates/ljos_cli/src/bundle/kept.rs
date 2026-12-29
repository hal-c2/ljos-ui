//! The builds kept between runs, in the user's cache: one directory for
//! each revision of Ljós, which every application's build uses. Compiling
//! the toolkit takes minutes and gigabytes, and what two applications
//! compile of it is nearly all the same.

use std::fs::{File, TryLockError};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long a revision nobody builds with keeps its directory.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

const LOCK: &str = "lock";

/// The file in a directory that says a build made it: only such a one is
/// removed.
const MARK: &str = ".ljos-bundle";

/// What keeps a directory out of backups (<https://bford.info/cachedir/>).
const TAG: &str = "CACHEDIR.TAG";
const TAGGED: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55\n\
    # Ljos itself, compiled by `ljos bundle`. Made again when it is missing.\n";

/// Where the directories are; none where this user has no cache that
/// builds can share.
pub fn place() -> Option<PathBuf> {
    usable(home()?)
}

/// Whether `dir` is one of those in [`place`].
pub fn shared(dir: &Path) -> bool {
    dir.parent()
        .is_some_and(|place| home().as_deref() == Some(place))
}

fn home() -> Option<PathBuf> {
    let cache = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|dir| !dir.is_empty())?)
    } else {
        ljos_platform::PathEnv::for_process().cache_home()
    };
    Some(cache.join("ljos").join("bundle"))
}

/// `place`, made where it is missing, if this user can write there, nobody
/// else can read there, and it has the locks a [`Turn`] needs.
fn usable(place: PathBuf) -> Option<PathBuf> {
    std::fs::create_dir_all(&place).ok()?;
    // An application's own files are compiled in here too, and the
    // directory they come from may be closed to others.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&place, std::fs::Permissions::from_mode(0o700)).ok()?;
    }
    let mut tag = open(&place.join(TAG)).ok()?;
    match tag.try_lock() {
        Ok(()) => tag.write_all(TAGGED).ok()?,
        // Another run is writing it.
        Err(TryLockError::WouldBlock) => {}
        Err(TryLockError::Error(_)) => return None,
    }
    Some(place)
}

/// One build's turn at a revision's directory. Cargo holds its own lock
/// only until it has built, and another application's build would then
/// replace the libraries this one still lays out.
#[derive(Debug)]
pub struct Turn {
    lock: File,
}

impl Turn {
    /// The turn at `dir`, which is made where it is missing, after calling
    /// `waiting` where another build has it.
    pub fn at(dir: &Path, waiting: impl FnOnce()) -> io::Result<Self> {
        if let Some(place) = dir.parent() {
            std::fs::create_dir_all(place)?;
        }
        // Beside the directory, so that the directory can be removed while
        // this is held. It stays when the directory goes: a build waiting
        // for it would otherwise hold a lock no other build sees.
        let lock = open(&dir.with_added_extension(LOCK))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                waiting();
                lock.lock()?;
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
        std::fs::create_dir_all(dir)?;
        File::create(dir.join(MARK))?;
        // When the directory was last used. Without it the directory is
        // only removed, and built again, sooner.
        let _ = lock.set_modified(SystemTime::now());
        Ok(Self { lock })
    }
}

impl Drop for Turn {
    /// Closing the file gives the lock back only with its last copy, and a
    /// process another thread is starting has one until it runs its own
    /// program.
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

/// `path` to write to, made where it is missing.
fn open(path: &Path) -> io::Result<File> {
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
}

/// Removes the directories in `place` of revisions not built with for
/// [`KEPT`], and gives them.
pub fn sweep(place: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(place) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == LOCK))
        .filter_map(|path| {
            let dir = path.with_extension("");
            if !dir.join(MARK).is_file() {
                return None;
            }
            let lock = File::options().write(true).open(&path).ok()?;
            lock.try_lock().ok()?;
            // Read while it is held: a build may have just had its turn.
            let used = lock.metadata().and_then(|there| there.modified()).ok()?;
            let old = SystemTime::now()
                .duration_since(used)
                .is_ok_and(|age| age > KEPT);
            (old && remove(&dir).is_ok()).then_some(dir)
        })
        .collect()
}

/// Removes `dir`, its mark last: the rest of one whose removal was stopped
/// halfway can still be removed.
fn remove(dir: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        } else if entry.file_name() != MARK {
            std::fs::remove_file(entry.path())?;
        }
    }
    std::fs::remove_dir_all(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(place: &Path, revision: &str) -> PathBuf {
        let dir = place.join(revision);
        std::fs::create_dir_all(dir.join("small/deps")).unwrap();
        dir
    }

    fn turn_at(dir: &Path) -> Turn {
        Turn::at(dir, || panic!("nobody else builds")).unwrap()
    }

    fn last_used(dir: &Path, ago: Duration) {
        let lock = File::options()
            .write(true)
            .open(dir.with_added_extension(LOCK))
            .unwrap();
        lock.set_modified(SystemTime::now() - ago).unwrap();
    }

    #[test]
    fn a_revision_nobody_builds_with_goes_after_a_month() {
        let place = tempfile::tempdir().unwrap();
        let [old, recent, busy] = ["1a", "2b", "3c"].map(|name| built(place.path(), name));
        for dir in [&old, &recent, &busy] {
            drop(turn_at(dir));
        }
        let day = Duration::from_secs(24 * 60 * 60);
        last_used(&recent, day * 29);
        last_used(&old, day * 31);
        let turn = turn_at(&busy);
        last_used(&busy, day * 31);

        assert_eq!(sweep(place.path()), std::slice::from_ref(&old));
        assert!(!old.exists() && recent.is_dir() && busy.is_dir());

        // Only its build kept that one.
        drop(turn);
        assert_eq!(sweep(place.path()), [busy]);
        assert!(sweep(place.path()).is_empty());
    }

    /// As a process started by another thread does for a moment.
    #[test]
    fn a_turn_is_over_though_something_else_has_its_file() {
        let place = tempfile::tempdir().unwrap();
        let dir = place.path().join("1a");
        let turn = turn_at(&dir);
        let _copy = turn.lock.try_clone().unwrap();
        drop(turn);
        drop(turn_at(&dir));
    }

    /// What this program did not put there is not its to remove, whatever
    /// lies beside it.
    #[test]
    fn a_directory_no_build_had_a_turn_at_stays() {
        let place = tempfile::tempdir().unwrap();
        let dir = built(place.path(), "photos");
        File::create(dir.with_added_extension(LOCK)).unwrap();
        last_used(&dir, KEPT * 2);
        assert!(sweep(place.path()).is_empty());
        assert!(dir.join("small/deps").is_dir());
    }

    #[test]
    fn a_turn_that_cannot_be_had_is_an_error() {
        let place = tempfile::tempdir().unwrap();
        let dir = place.path().join("1a");
        std::fs::create_dir(dir.with_added_extension(LOCK)).unwrap();
        assert!(Turn::at(&dir, || panic!("nobody else builds")).is_err());
    }

    #[test]
    fn a_cache_that_cannot_be_written_is_not_used() {
        let home = tempfile::tempdir().unwrap();
        let place = home.path().join("ljos/bundle");
        assert_eq!(usable(place.clone()), Some(place.clone()));
        assert!(place.join(TAG).is_file());

        let file = home.path().join("file");
        File::create(&file).unwrap();
        assert_eq!(usable(file.join("bundle")), None);
        std::fs::remove_file(place.join(TAG)).unwrap();
        std::fs::create_dir(place.join(TAG)).unwrap();
        assert_eq!(usable(place), None);
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_can_read_the_cache() {
        use std::os::unix::fs::PermissionsExt as _;
        let place = tempfile::tempdir().unwrap();
        std::fs::set_permissions(place.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        usable(place.path().to_owned()).unwrap();
        let mode = place.path().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn a_second_build_with_the_same_ljos_waits_and_says_so() {
        let place = tempfile::tempdir().unwrap();
        let dir = place.path().join("1a");
        let first = turn_at(&dir);
        let (says, said) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let second = scope.spawn(|| Turn::at(&dir, move || says.send(()).unwrap()).unwrap());
            said.recv().unwrap();
            assert!(!second.is_finished());
            drop(first);
            second.join().unwrap();
        });
    }
}
