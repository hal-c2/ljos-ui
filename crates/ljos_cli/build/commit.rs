//! The commit a git directory has checked out, read from its files: `git`
//! may not be installed where cargo builds. `tests/it/built_from.rs` reads
//! this file too, as a build script has no tests of its own.

use std::fs::read_to_string;
use std::path::Path;

/// `text`, if it is a revision's 40 hex digits.
pub fn whole(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    (text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())).then_some(text)
}

/// The commit `HEAD` names in the git directory `git`. Cargo leaves it on
/// a branch (`ref: refs/heads/main`), whose commit is in a file of the
/// branch's name or a line of `packed-refs`.
pub fn commit_of(git: &Path) -> Option<String> {
    let head = read_to_string(git.join("HEAD")).ok()?;
    let Some(branch) = head.strip_prefix("ref:").map(str::trim) else {
        return whole(&head);
    };
    if let Ok(commit) = read_to_string(git.join(branch)) {
        return whole(&commit);
    }
    let packed = read_to_string(git.join("packed-refs")).ok()?;
    packed
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(_, name)| *name == branch)
        .and_then(|(commit, _)| whole(commit))
}
