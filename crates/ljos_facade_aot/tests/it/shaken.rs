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
fn a_script_with_no_export_runs_as_the_rust_the_program_registers() {
    let engine = Engine::new();
    modules::register(&engine);
    let root = made(&engine).unwrap();

    let stepped = engine.read_by_name(root, "stepped");

    let warnings = engine.take_warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(stepped.to_number(), 7.0);
    assert_ran_as_rust(&engine, 1);
}

#[test]
fn a_constant_of_a_script_read_alone_runs_as_rust() {
    let engine = Engine::new();
    modules::register(&engine);
    let root = made(&engine).unwrap();

    // A `var` keeps a script's array as the script made it.
    let names = engine.plain(&engine.read_by_name(root, "names"));

    let warnings = engine.take_warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
    let two = [Value::string("one"), Value::string("two")];
    assert_eq!(names.as_list(), Some(&two[..]));
    // It alone: a binding runs when it is read, and nothing reads `wide`.
    assert_ran_as_rust(&engine, 1);
}

#[test]
fn attached_objects_and_several_names_at_once_run_as_rust() {
    let engine = Engine::new();
    modules::register(&engine);
    let root = made(&engine).unwrap();
    assert_eq!(engine.read_by_name(root, "named"), Value::string("Logic"));

    engine.emit_by_name(root, "again", &[]).unwrap();

    assert_eq!(engine.read_by_name(root, "pressed").to_number(), 3.0);
    assert!(engine.take_warnings().is_empty());
    assert_ran_as_rust(&engine, 1);
}

#[test]
fn enum_keys_read_through_an_import_name_or_a_scope_are_numbers() {
    let engine = Engine::new();
    modules::register(&engine);
    let root = made(&engine).unwrap();
    assert_eq!(engine.read_by_name(root, "dark"), Value::Bool(true));

    engine.emit_by_name(root, "align", &[]).unwrap();

    assert_eq!(engine.read_by_name(root, "pressed").to_number(), 4.0);
    let warnings = engine.take_warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_ran_as_rust(&engine, 1);
}

#[test]
fn an_object_held_in_a_variable_is_written_to_without_javascript() {
    let engine = Engine::new();
    modules::register(&engine);
    let root = made(&engine).unwrap();

    // The compiler's own tier runs this one, so it needs no Rust.
    engine.emit_by_name(root, "widen", &[]).unwrap();
    assert_eq!(engine.read_by_name(root, "keptWidth").to_number(), 40.0);
    assert_ran_as_rust(&engine, 0);

    engine.emit_by_name(root, "heighten", &[]).unwrap();
    assert_eq!(engine.read_by_name(root, "keptHeight").to_number(), 30.0);
    assert_ran_as_rust(&engine, 1);
    let warnings = engine.take_warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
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
