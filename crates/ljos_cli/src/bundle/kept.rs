//! The builds kept between runs, in the user's cache: one directory for
//! each revision of Ljós, which every application's build uses. Compiling
//! the toolkit takes minutes and gigabytes, and what two applications
//! compile of it is nearly all the same.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long a revision nobody builds with keeps its directory.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

const LOCK: &str = "lock";

/// Where the directories are; none where this user has no cache to write in.
pub fn place() -> Option<PathBuf> {
    let cache = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|dir| !dir.is_empty())?)
    } else {
        ljos_platform::PathEnv::for_process().cache_home()
    };
    let place = cache.join("ljos").join("bundle");
    std::fs::create_dir_all(&place).ok()?;
    Some(place)
}

/// One build's turn at a revision's directory. Cargo holds its own lock
/// only until it has built, and another application's build would then
/// replace the libraries this one still lays out.
#[derive(Debug)]
pub struct Turn {
    _lock: Option<File>,
}

impl Turn {
    /// The turn at `dir`, after calling `waiting` where another build has
    /// it.
    pub fn at(dir: &Path, waiting: impl FnOnce()) -> Self {
        // Beside the directory, so that the directory can be removed while
        // this is held. It stays when the directory goes: a build waiting
        // for it would otherwise hold a lock no other build sees.
        let lock = open(&dir.with_added_extension(LOCK)).filter(|file| match file.try_lock() {
            Ok(()) => true,
            Err(TryLockError::WouldBlock) => {
                waiting();
                file.lock().is_ok()
            }
            // Some shared file systems have no locks.
            Err(TryLockError::Error(_)) => false,
        });
        if let Some(file) = &lock {
            // When the directory was last used. Without it the directory
            // is only removed, and built again, sooner.
            let _ = file.set_modified(SystemTime::now());
        }
        Self { _lock: lock }
    }
}

/// Makes the lock file where it is missing.
fn open(path: &Path) -> Option<File> {
    std::fs::create_dir_all(path.parent()?).ok()?;
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .ok()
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
            if !dir.is_dir() {
                return None;
            }
            let lock = File::options().write(true).open(&path).ok()?;
            lock.try_lock().ok()?;
            // Read while it is held: a build may have just had its turn.
            let used = lock.metadata().and_then(|there| there.modified()).ok()?;
            let old = SystemTime::now()
                .duration_since(used)
                .is_ok_and(|age| age > KEPT);
            (old && std::fs::remove_dir_all(&dir).is_ok()).then_some(dir)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(place: &Path, revision: &str) -> PathBuf {
        let dir = place.join(revision);
        std::fs::create_dir_all(dir.join("small/deps")).unwrap();
        dir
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
            drop(Turn::at(dir, || panic!("nobody else builds")));
        }
        let day = Duration::from_secs(24 * 60 * 60);
        last_used(&recent, day * 29);
        last_used(&old, day * 31);
        let turn = Turn::at(&busy, || panic!("nobody else builds"));
        last_used(&busy, day * 31);

        assert_eq!(sweep(place.path()), std::slice::from_ref(&old));
        assert!(!old.exists() && recent.is_dir() && busy.is_dir());

        // Only its build kept that one.
        drop(turn);
        assert_eq!(sweep(place.path()), [busy]);
        assert!(sweep(place.path()).is_empty());
    }

    /// What this program did not put there is not its to remove.
    #[test]
    fn a_directory_no_build_had_a_turn_at_stays() {
        let place = tempfile::tempdir().unwrap();
        let dir = built(place.path(), "photos");
        assert!(sweep(place.path()).is_empty());
        assert!(dir.is_dir());
    }

    #[test]
    fn a_second_build_with_the_same_ljos_waits_and_says_so() {
        let place = tempfile::tempdir().unwrap();
        let dir = place.path().join("1a");
        let first = Turn::at(&dir, || panic!("nobody else builds"));
        let (says, said) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let second = scope.spawn(|| Turn::at(&dir, move || says.send(()).unwrap()));
            said.recv().unwrap();
            assert!(!second.is_finished());
            drop(first);
            second.join().unwrap();
        });
    }
}
