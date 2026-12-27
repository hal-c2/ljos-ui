//! `ljos new` where it is told to write in a directory that is there. What
//! it writes is run, tested and bundled in features/tooling/ljos-new.feature.

use std::path::Path;
use std::process::{Command, Output};

fn new_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ljos"))
        .arg("new")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("ljos runs")
}

#[test]
fn an_empty_directory_becomes_the_application_and_names_it() {
    let above = tempfile::tempdir().unwrap();
    let dir = above.path().join("notes");
    std::fs::create_dir(&dir).unwrap();
    let out = new_in(&dir, &["."]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(said.contains("ljos run --watch"), "{said}");
    // The author is there already.
    assert!(!said.contains("cd "), "{said}");
    let main = std::fs::read_to_string(dir.join("Main.ljos")).unwrap();
    assert!(main.contains("title: \"notes\""), "{main}");

    // A second time it is not empty.
    let out = new_in(&dir, &["."]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        std::fs::read_to_string(dir.join("Main.ljos")).unwrap(),
        main
    );
}

#[test]
fn a_file_in_the_place_of_the_directory_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes"), "mine").unwrap();
    let out = new_in(dir.path(), &["notes"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let kept = std::fs::read_to_string(dir.path().join("notes")).unwrap();
    assert_eq!(kept, "mine");
}

#[test]
fn a_directory_whose_name_a_shell_would_split_is_quoted_in_what_to_do_next() {
    let dir = tempfile::tempdir().unwrap();
    let out = new_in(dir.path(), &["my notes"]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("cd my\\ notes\n"), "{said}");
}
