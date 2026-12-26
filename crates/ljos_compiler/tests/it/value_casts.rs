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
fn a_name_is_the_type_where_it_is_read_and_the_property_where_it_is_written() {
    let named = "pragma ValueTypeBehavior: Addressable\nimport QtQuick";
    let made = |script: &str| module(named, &format!("(() => {{ {script} }})()"));
    let read = "o(__ljos_valueTypes.size)";
    for script in [
        "o(size); size = 8",
        "size = 8; o(size)",
        "o(size); size = 8; o(size); size = 8",
        "o(size); [size] = [8]",
        "o(size); for (size of o);",
        "[1].map(() => o(size)); size = 8",
        "o(size); [1].map(() => { size = 8 })",
    ] {
        let made = made(script);
        assert_eq!(
            made.matches(read).count(),
            script.matches("o(size)").count(),
            "{made}"
        );
        assert_eq!(
            made.matches("__ljos_valueTypes").count(),
            made.matches(read).count(),
            "{made}"
        );
    }
    // What is changed by what it was is read as the type.
    for script in ["o(size); size += 8", "size++; o(size)"] {
        let made = made(script);
        has(&made, read);
        has(&made, "get v() { return __ljos_valueTypes.size }");
        assert!(!made.contains("__ljos_valueTypes.size ="), "{made}");
    }
    // Without the pragma it is the property in both.
    let plain = module("import QtQuick", "(() => { o(size); size += 8 })()");
    assert!(
        !plain.contains("__ljos_valueTypes") && !plain.contains("new class"),
        "{plain}"
    );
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
