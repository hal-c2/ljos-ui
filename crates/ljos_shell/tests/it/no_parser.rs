//! CLAUDE.md rule 5: an application that does not let its users change it
//! links no parser. The shell takes the watcher and the reload driver,
//! and with them the compiler, only behind its `user-qml` feature (which
//! `dev` builds on); this asks cargo what a build without them links.

use crate::common;

use common::linked;

/// Crates that parse or compile QML, and what only the dev loop needs.
const DEV_ONLY: [&str; 5] = [
    "ljos_syntax",
    "ljos_front",
    "ljos_compiler",
    "ljos_dev",
    "notify",
];

#[test]
fn the_shell_links_no_parser_without_the_dev_feature() {
    let crates = linked(&[]);
    assert!(
        crates.iter().any(|c| c == "ljos_engine"),
        "the list is the shell's: {crates:?}"
    );
    for name in DEV_ONLY {
        assert!(
            !crates.iter().any(|c| c == name),
            "ljos_shell links {name} without the `dev` feature"
        );
    }
}

#[test]
fn the_dev_feature_is_what_brings_the_parser_in() {
    // So that the test above cannot pass because the names went stale.
    let crates = linked(&["dev"]);
    for name in DEV_ONLY {
        assert!(
            crates.iter().any(|c| c == name),
            "{name} is not linked with the `dev` feature either"
        );
    }
}

#[test]
fn the_user_qml_feature_brings_the_compiler_and_no_inspector() {
    // A shipped application its users change: the compiler and the
    // watcher, and nothing a development build adds.
    let crates = linked(&["user-qml"]);
    for name in DEV_ONLY {
        assert!(
            crates.iter().any(|c| c == name),
            "{name} is not linked with the `user-qml` feature"
        );
    }
    for name in ["rmcp", "ljos_mcp_core", "hyper", "ljos_drive", "ljos_audit"] {
        assert!(
            !crates.iter().any(|c| c == name),
            "the `user-qml` feature links {name}"
        );
    }
}

#[test]
fn the_user_qml_module_feature_watches_and_links_no_parser() {
    // A program of a set its users change: it watches the directory for
    // the first file, and loads the set's `compiler` module for it
    // (docs/research/15-runtime-modules.md, D4).
    let crates = linked(&["user-qml-module"]);
    assert!(
        crates.iter().any(|c| c == "notify"),
        "`user-qml-module` does not watch: {crates:?}"
    );
    for name in DEV_ONLY.iter().filter(|&&name| name != "notify") {
        assert!(
            !crates.iter().any(|c| c == name),
            "the `user-qml-module` feature links {name}"
        );
    }
}
