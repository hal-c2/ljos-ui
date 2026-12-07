//! A shaken program started with a style its build left out is told so by
//! its own registration: `register_built` reads the style the program is
//! started with from the process's environment (docs/research/
//! 14-tree-shaking.md §6.4). The check itself is held in `built.rs`; this
//! holds the start-up path that hands it the build's record and the
//! environment.
//!
//! One test, in a process of its own: it sets the environment.

use ljos_controls::registration::{Built, register_built};
use ljos_engine::Engine;

/// The lines a program built for Basic alone logs as its controls are
/// registered.
fn started() -> Vec<String> {
    let engine = Engine::new();
    ljos_quick::register(&engine);
    register_built(
        &engine,
        Built {
            style: "Basic",
            styles: &["Basic"],
            pack: &[],
            styles_pack: &[],
        },
    );
    engine.take_log().iter().map(|e| e.line()).collect()
}

#[test]
fn a_program_started_with_a_style_its_build_left_out_logs_an_error_as_it_registers() {
    // SAFETY: the one test of this process sets the environment before
    // anything else reads it.
    unsafe {
        std::env::remove_var("QT_QUICK_CONTROLS_CONF");
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Universal");
    }
    let lines = started();
    let left_out: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("which this build left out"))
        .collect();
    assert_eq!(left_out.len(), 1, "{lines:?}");
    assert!(left_out[0].starts_with("error: "), "{lines:?}");
    assert!(
        left_out[0].contains("QT_QUICK_CONTROLS_STYLE names Universal"),
        "{lines:?}"
    );
    assert!(left_out[0].contains("--keep-style Universal"), "{lines:?}");

    // The style it was built for says nothing.
    // SAFETY: as above; nothing else in this process runs meanwhile.
    unsafe { std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic") };
    let lines = started();
    assert!(
        !lines.iter().any(|line| line.contains("left out")),
        "{lines:?}"
    );
}
