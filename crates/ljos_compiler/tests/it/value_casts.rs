//! The value types a script names, and what each name is compiled to.

use crate::oracle;

use ljos_compiler::{Project, compile_file};
use oracle::Runtime;

/// The module of a file whose one function returns `value`.
fn module(head: &str, value: &str) -> String {
    let source =
        format!("{head}\nItem {{ property int size; function f(o) {{ return {value} }} }}\n");
    let mut project = Project::new(Runtime::new());
    project.add("Main", &source);
    let compiled = compile_file(&project, "Main").expect("compiles");
    compiled.file.js.source.to_string()
}

#[track_caller]
fn has(module: &str, part: &str) {
    assert!(module.contains(part), "no {part} in {module}");
}

#[test]
fn a_file_that_says_so_names_the_value_types() {
    let named = "pragma ValueTypeBehavior: Addressable\nimport QtQuick";
    has(
        &module(named, "o as int"),
        "__ljos_as(o, __ljos_valueTypes.int)",
    );
    has(
        &module(named, "o instanceof size"),
        "o instanceof __ljos_valueTypes.size",
    );
    // The strict cast, wherever the word is in the pragma.
    has(
        &module(
            "pragma ValueTypeBehavior: Assertable, Addressable\nimport QtQuick",
            "o as color",
        ),
        "__ljos_as(o, __ljos_valueTypesAsserted.color)",
    );
    // A name of the script's own is the script's.
    let own = module(named, "(size => size as int)(o)");
    has(&own, "__ljos_as(size, __ljos_valueTypes.int)");
    // Without the pragma, `size` is the property.
    assert!(!module("import QtQuick", "o as size").contains("__ljos_valueTypes"));
}

#[test]
fn a_value_type_is_named_through_its_module_in_any_file() {
    has(
        &module("import QtQuick\nimport QtQuick as Q", "o as Q.int"),
        "__ljos_as(o, __ljos_valueTypes.int)",
    );
    has(
        &module("import QtQuick\nimport QtQml as M", "o as M.point"),
        "__ljos_as(o, __ljos_valueTypes.point)",
    );
    // `QtQml` has no colour, and no other module has a value type.
    for (import, cast) in [
        ("import QtQml as M", "o as M.color"),
        ("import QtQuick.Layouts as M", "o as M.int"),
    ] {
        let made = module(&format!("import QtQuick\n{import}"), cast);
        assert!(!made.contains("__ljos_valueTypes"), "{made}");
    }
}
