//! What a document's pragmas say, for the tools that act on them.

use crate::ast::LjosDocument;

/// Whether `document` has the pragma `name` with the value `value`: a name
/// or a string (`ComponentBehavior: Bound`, `ComponentBehavior: "Bound"`).
pub fn pragma_says(document: &LjosDocument<'_>, name: &str, value: &str) -> bool {
    // Qt 6.11: the last of a list counts: `Unbound, Bound` is bound.
    document
        .pragmas
        .iter()
        .filter(|pragma| pragma.name == name)
        .any(|pragma| pragma.values.last().is_some_and(|last| last.text == value))
}

/// `pragma Translator: Name`, or `"A name"`: the context of the file's
/// `qsTr` calls, instead of the file's own.
pub fn translator<'a>(document: &LjosDocument<'a>) -> Option<&'a str> {
    // Qt 6.11: the first of a list counts, but the last of two pragmas, and
    // `""` leaves the file its own context.
    let pragma = document
        .pragmas
        .iter()
        .rfind(|pragma| pragma.name == "Translator")?;
    let context = pragma.values.first()?.text;
    (!context.is_empty()).then_some(context)
}
