//! What a `.ljos` file reads off the scripts it imports the TC39 way
//! (docs/DIALECT.md §4.25), at run time: the value the checker typed.

use ljos::prelude::*;

/// `files` in a directory, `Main.ljos` among them, compiled and made.
fn run(files: &[(&str, &str)]) -> (Engine, ObjectId) {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let engine = ljos::engine();
    let source = ljos::dev::compile(dir.path(), Some(&engine), ljos::dev::OnError::Fail)
        .unwrap_or_else(|e| panic!("{e}"));
    let root = ljos::create_root(&engine, source, "Main").unwrap_or_else(|e| panic!("{e}"));
    (engine, root)
}

fn warnings(engine: &Engine) -> Vec<String> {
    engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect()
}

fn seen(files: &[(&str, &str)]) -> f64 {
    let (engine, root) = run(files);
    let seen = engine.read_by_name(root, "seen").to_number();
    let log = warnings(&engine);
    assert!(log.is_empty(), "{log:?}");
    seen
}

const LOGIC: (&str, &str) = ("logic.ts", "export const total: number = 3\n");

#[test]
fn a_script_written_two_ways_is_read_by_either() {
    let main = "import * as Logic from \"./logic.ts\"\n\
                import * as Same from \"./sub/../logic.ts\"\n\
                Item {\n    property int seen: Logic.total + Same.total\n}\n";
    assert_eq!(seen(&[LOGIC, ("Main.ljos", main)]), 6.0);
}

#[test]
fn a_parameter_of_the_file_s_own_name_hides_no_import() {
    let main = "import { total } from \"./logic.ts\"\n\
                Item {\n    \
                function read($import0: number): number { return total + $import0 }\n    \
                property int seen: read(2)\n}\n";
    assert_eq!(seen(&[LOGIC, ("Main.ljos", main)]), 5.0);
}

#[test]
fn a_namespace_in_lower_case_is_read() {
    let main = "import * as logic from \"./logic.ts\"\n\
                Item {\n    property int seen: logic.total\n}\n";
    assert_eq!(seen(&[LOGIC, ("Main.ljos", main)]), 3.0);
}
