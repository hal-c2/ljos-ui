//! What a document's pragmas say, for the tools that act on them.

use crate::{Diagnostic, ast::LjosDocument};

/// The errors of a document that says one behavior in two pragmas, at each
/// after the first.
pub(crate) fn said_again(document: &LjosDocument<'_>) -> Vec<Diagnostic> {
    // Qt 6.11: such a file is refused, also where both say the same. Two
    // lines of any other pragma (`Translator`, `Strict`) load.
    let behavior = |name: &str| match name {
        "ComponentBehavior" => Some("component behavior"),
        "FunctionSignatureBehavior" => Some("function signature behavior"),
        "ListPropertyAssignBehavior" => Some("list property assign behavior"),
        "NativeMethodBehavior" => Some("native method behavior"),
        "ValueTypeBehavior" => Some("value type behavior"),
        _ => None,
    };
    let pragmas = &document.pragmas;
    pragmas
        .iter()
        .enumerate()
        .filter(|(at, pragma)| {
            pragmas[..*at]
                .iter()
                .any(|before| before.name == pragma.name)
        })
        .filter_map(|(_, pragma)| {
            let what = behavior(pragma.name)?;
            let message = format!("Multiple {what} pragmas found");
            Some(Diagnostic::new(message, pragma.span))
        })
        .collect()
}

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

/// Whether the list of `document`'s pragma `name` says `on`, which `off`
/// takes back (`Addressable` and `Inaddressable` of `ValueTypeBehavior`).
pub fn pragma_sets(document: &LjosDocument<'_>, name: &str, on: &str, off: &str) -> bool {
    // Qt 6.11: the later of the two counts, whatever else the list says.
    document
        .pragmas
        .iter()
        .filter(|pragma| pragma.name == name)
        .flat_map(|pragma| &pragma.values)
        .rfind(|value| value.text == on || value.text == off)
        .is_some_and(|value| value.text == on)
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
