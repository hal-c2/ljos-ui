//! A property Qt's table writes with a C++ name: what the checker lets it
//! be given. PR CI builds without Qt's table, where such a property is
//! `var`, so only the oracle's names hold this on every change.

use crate::oracle;

use ljos_compiler::{Project, Severity, compile_file};
use oracle::Runtime;

/// The errors the checker says of a `Text` that holds `binding`.
fn errors(binding: &str) -> Vec<String> {
    let mut project = Project::new(Runtime::new());
    let source = format!("import QtQuick\nText {{\n    {binding}\n}}\n");
    project.add("Main", &source);
    let diagnostics = match compile_file(&project, "Main") {
        Ok(compiled) => compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    };
    diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message)
        .collect()
}

#[test]
fn a_qvariantmap_takes_an_object() {
    assert_eq!(
        errors(r#"font.features: { "tnum": 1 }"#),
        Vec::<String>::new()
    );
}

#[test]
fn a_qvariantlist_takes_an_array_of_anything() {
    assert_eq!(
        errors(r#"font.fallbacks: [1, "two"]"#),
        Vec::<String>::new()
    );
}

/// The control: a property of a primitive the table names still refuses
/// what it is not, so the two above pass for their names, not because
/// nothing is checked.
#[test]
fn a_bool_still_refuses_a_string() {
    assert_eq!(errors(r#"font.bold: "yes""#).len(), 1);
}

/// What `source` compiles to, or the errors the checker says of it.
fn compiled(source: &str) -> Result<ljos_ir::Literal, Vec<String>> {
    let mut project = Project::new(Runtime::new());
    project.add("Main", source);
    let (compiled, diagnostics) = match compile_file(&project, "Main") {
        Ok(compiled) => {
            let diagnostics = compiled.diagnostics.clone();
            (Some(compiled), diagnostics)
        }
        Err(diagnostics) => (None, diagnostics),
    };
    let errors: Vec<String> = diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message)
        .collect();
    let compiled = match compiled {
        Some(compiled) if errors.is_empty() => compiled,
        _ => return Err(errors),
    };
    let root = &compiled.file.components[0].objects[0];
    Ok(root.members.assignments[0].value.clone())
}

/// A `QStringList` (Qt's table: `QString`, a list) takes one string as the
/// list of it, as qml6 does.
#[test]
fn a_string_list_takes_one_string_as_the_list_of_it() {
    assert_eq!(
        compiled("import QtQuick\nDropArea { keys: \"text/plain\" }\n"),
        Ok(ljos_ir::Literal::List(vec![ljos_ir::Literal::String(
            "text/plain".into()
        )]))
    );
}

#[test]
fn a_string_list_refuses_a_number_a_bool_and_null() {
    for written in ["7", "true", "null"] {
        assert_eq!(
            compiled(&format!("import QtQuick\nDropArea {{ keys: {written} }}\n")),
            Err(vec![
                "Invalid property assignment: string or string list expected".to_string()
            ]),
            "{written}"
        );
    }
}

/// The control: a `list<string>` a file declares is no `QStringList`, and
/// qml6 refuses a string written for it.
#[test]
fn a_declared_list_of_strings_still_refuses_a_string() {
    assert_eq!(
        compiled("import QtQuick\nItem { property list<string> l: \"x\" }\n"),
        Err(vec!["Cannot assign primitives to lists".to_string()])
    );
}
