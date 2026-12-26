//! The checkout of this repository a run is of.
//!
//! A runner built in one checkout runs in another: CI builds it once for all
//! its shards, and `LJOS_BDD_FEATURES_BIN` names one a sibling worktree
//! built. What it was compiled in says nothing then of whose scenarios,
//! fixtures and tasks it is to read, and a path compiled in writes into a
//! tree that is someone else's. So the checkout is the one the program was
//! started in, and the one it was built from is only what a program started
//! outside any (an application's own suite, linked with this crate) reads.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// This crate's manifest, which only a checkout of this repository has here.
pub(crate) const MARK: &str = "crates/ljos_bdd/Cargo.toml";

/// The checkout to read from: the one the program was started in, else the
/// one it was built from. That is settled when this is first asked, which
/// the runner does as it starts: an application linked with a suite may
/// change its directory in the middle of the run.
#[must_use]
pub fn root() -> PathBuf {
    started_in().unwrap_or_else(|| built_from().to_path_buf())
}

/// The checkout to write into, which is never one the program merely was
/// built from.
///
/// # Errors
/// The program was started outside any checkout; the message names where it
/// was started and where it was built.
pub(crate) fn to_write(what: &str) -> Result<PathBuf, String> {
    let at = started_at().map_err(|e| {
        format!("{what} goes into the checkout the run is started in, which cannot be told: {e}")
    })?;
    around(at).ok_or_else(|| outside(what, at))
}

fn outside(what: &str, at: &Path) -> String {
    format!(
        "{what} goes into the checkout the run is started in, and {} is in none. \
         This program was built from {}, which is left as it is: start it in the \
         checkout to write into, as `mise run features:run` does",
        at.display(),
        built_from().display()
    )
}

fn started_in() -> Option<PathBuf> {
    around(started_at().ok()?)
}

/// The directory the program was in when this was first asked.
fn started_at() -> Result<&'static Path, &'static String> {
    static AT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    AT.get_or_init(|| std::env::current_dir().map_err(|e| e.to_string()))
        .as_deref()
}

/// The checkout `at` is in.
fn around(at: &Path) -> Option<PathBuf> {
    at.ancestors()
        .find(|dir| dir.join(MARK).is_file())
        .map(Path::to_path_buf)
}

fn built_from() -> &'static Path {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    package.ancestors().nth(2).unwrap_or(package)
}

/// A directory with what makes it a checkout, for a test to start a program
/// of this one in.
#[cfg(test)]
pub(crate) fn stand_in() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join(MARK);
    std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    std::fs::write(manifest, "").unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkout_is_found_from_anywhere_in_it() {
        let dir = stand_in();
        let deep = dir.path().join("crates/ljos_bdd/src/backend");
        std::fs::create_dir_all(&deep).unwrap();
        for at in [dir.path(), &dir.path().join("crates/ljos_bdd"), &deep] {
            assert_eq!(around(at).as_deref(), Some(dir.path()), "{}", at.display());
        }
    }

    #[test]
    fn a_checkout_inside_another_is_the_one_meant() {
        let dir = stand_in();
        let inner = dir.path().join("worktrees/inner");
        std::fs::create_dir_all(inner.join("crates/ljos_bdd")).unwrap();
        std::fs::write(inner.join(MARK), "").unwrap();
        assert_eq!(around(&inner.join("crates")).as_deref(), Some(&*inner));
    }

    #[test]
    fn a_run_started_in_no_checkout_is_refused_naming_both_places() {
        let said = outside("the code", Path::new("/some/where"));
        assert!(said.contains("/some/where is in none"), "{said}");
        assert!(
            said.contains(&format!("built from {}", built_from().display())),
            "{said}"
        );
    }

    #[test]
    fn this_program_was_built_from_a_checkout() {
        assert!(built_from().join(MARK).is_file());
    }
}
