//! The names `ljos check` reports that the type they are written on does
//! not have: `colr` on a `Rectangle`, `onClikced` on a `MouseArea`.
//!
//! The compiler leaves such a name to the run, where the file then fails
//! to load. The authoring server's front end finds it before that
//! (`qml_check`), from the same table of types the compiler reads, so a
//! finding has the same code here, there and in an editor. That table has
//! Ljós's own modules (`Ljos`, `QtTest`) beside Qt's. A type it does not
//! have (one of the program's `ljostypes.json`, of a module on the import
//! path, of a module that stands in) is known by its name, and nothing is
//! said here of what is written on it: the compiler has the program's types
//! and says what they lack.
//!
//! A finding is a warning: the front end says only what it is sure of, but
//! a type a style writes in QML is known by what it inherits alone, and
//! whether a project compiles is the compiler's to say.
//!
//! | Code | What is reported |
//! |---|---|
//! | `unknown-property` | A binding of a property the object's type does not have. |
//! | `unknown-signal` | A handler (`onFoo`) of a signal the object's type does not have. |

use std::path::Path;

use ljos_mcp_author::LjosFrontEnd;

/// What of the front end's findings is reported.
pub const CODES: [&str; 2] = ["unknown-property", "unknown-signal"];

/// The names in the project `front` reads, in `dir`, that are no member of
/// what they are written on, one line each in the form the compiler's
/// warnings have. `keys` are the project's files as the compiler names them
/// (the path below `dir`, with its extension), and `label` what their names
/// are put under in a report. Without a table of types there is nothing to say.
pub fn project(
    front: &LjosFrontEnd,
    dir: &Path,
    label: &str,
    keys: &[String],
) -> anyhow::Result<Vec<String>> {
    let (files, names) = super::project_files(dir, label, keys);
    // The compiler's findings are `ljos check`'s own already.
    let found = front.front_findings(&files, false);
    Ok(found
        .into_iter()
        .filter(|d| CODES.contains(&d.code.as_str()))
        .map(|d| {
            let name = names.get(&d.file).map_or(d.file.as_str(), String::as_str);
            format!(
                "{name}:{}:{}: warning: {} [{}]",
                d.line, d.column, d.message, d.code
            )
        })
        .collect())
}
