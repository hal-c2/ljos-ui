//! A shaken program without the JavaScript engine runs the script it
//! imports as the Rust its build wrote into `modules.rs`
//! (features/tooling/no-js-engine.feature).

use ljos::prelude::*;

/// As `examples/packed-app` includes it.
#[allow(dead_code, reason = "the kept set is for a program that takes updates")]
mod modules {
    include!(concat!(env!("OUT_DIR"), "/shaken/modules.rs"));
}

/// `shaken/Main.qml` made by `engine`, which has the toolkit, without
/// JavaScript.
fn made(engine: &Engine) -> Result<ObjectId, EngineError> {
    engine.set_without_js()?;
    engine.set_component_source(ljos::include_qml!("shaken/qml.pack"));
    engine.create_from_url("Main", None, Vec::new())
}

/// At least `runs` evaluations ended in compiled code. A count of runs alone
/// would not say that none was given up on the way.
fn assert_ran_as_rust(engine: &Engine, runs: u64) {
    let stats = engine.aot_stats();
    assert!(stats.runs >= runs, "{stats:?}");
    assert_eq!((stats.fallbacks, stats.thrown), (0, 0), "{stats:?}");
}

#[test]
fn a_script_runs_as_the_rust_the_program_registers() {
    let engine = Engine::new();
    modules::register(&engine);
    let root = made(&engine).unwrap();
    assert_eq!(engine.read_by_name(root, "wide").to_number(), 2.0);

    engine.emit_by_name(root, "press", &[]).unwrap();

    assert_eq!(engine.read_by_name(root, "pressed").to_number(), 3.0);
    assert_eq!(engine.read_by_name(root, "wide").to_number(), 6.0);
    // At least `wide` again, and the handler.
    assert_ran_as_rust(&engine, 2);
}

#[test]
fn without_its_rust_the_same_program_is_refused_and_told_why() {
    let refused = made(&ljos::engine()).expect_err("a script ran with nothing to run it");
    let refused = refused.to_string();
    assert!(refused.contains("script \"logic.js\""), "{refused}");
    assert!(
        refused.contains("no compiled code is registered"),
        "{refused}"
    );
}
