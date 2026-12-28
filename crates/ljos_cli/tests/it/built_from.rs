//! The revision an installed `ljos` has cargo fetch: that of the tree
//! cargo checked out for `cargo install --git`, as the build script reads
//! it.

use std::path::Path;

use crate::commit::commit_of;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba98";

fn git(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().expect("a directory")).expect("its directory");
        std::fs::write(path, text).expect("a file of the git directory");
    }
    dir
}

fn read(files: &[(&str, &str)]) -> Option<String> {
    commit_of(git(files).path())
}

/// What cargo leaves: its checkout is a clone, reset to the commit.
#[test]
fn head_on_a_branch_is_the_branchs_commit() {
    let commit = read(&[
        ("HEAD", "ref: refs/heads/main\n"),
        ("refs/heads/main", &format!("{COMMIT}\n")),
        // Older than the branch's own file.
        ("packed-refs", &format!("{OTHER} refs/heads/main\n")),
    ]);
    assert_eq!(commit.as_deref(), Some(COMMIT));
}

#[test]
fn a_packed_branch_is_found_by_its_whole_name() {
    let commit = read(&[
        ("HEAD", "ref: refs/heads/main\n"),
        (
            "packed-refs",
            &format!(
                "# pack-refs with: peeled fully-peeled sorted \n\
                 {OTHER} refs/heads/main-2\n\
                 {COMMIT} refs/heads/main\n"
            ),
        ),
    ]);
    assert_eq!(commit.as_deref(), Some(COMMIT));
}

#[test]
fn head_may_name_the_commit_itself() {
    let commit = read(&[("HEAD", &format!("{COMMIT}\n"))]);
    assert_eq!(commit.as_deref(), Some(COMMIT));
}

#[test]
fn what_names_no_commit_is_no_revision() {
    assert_eq!(read(&[("HEAD", "ref: refs/heads/main\n")]), None);
    assert_eq!(read(&[("HEAD", "0123456\n")]), None);
    assert_eq!(commit_of(Path::new("/there/is/no/git/directory")), None);
}
