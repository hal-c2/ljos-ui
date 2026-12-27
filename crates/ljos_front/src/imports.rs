//! What a `.ljos` file's TC39 imports lead to, what a file exports, and
//! what is wrong with the imports themselves (docs/DIALECT.md §4.24,
//! §4.25).
//!
//! A specifier is relative to the importing file: a script with its
//! extension (`./logic.lts`), a file of components with its extension
//! (`./Kit.ljos`, `./Old.qml`), or a directory with a `/` at the end
//! (`./parts/`). Nothing here reads a disk: a specifier is resolved to a
//! key of the [`Project`], which is what keeps it whole on the web.

use std::collections::HashMap;

use crate::{
    Code, Error,
    oracle::TypeOracle,
    project::{Key, Project, Source, Summary, is_script},
    types::{Types, component_name},
};

/// The modules every `.ljos` file sees without importing them, in the
/// order they are looked in. `Ljos.Core` is last, so a name of the other
/// two is that one; its functions are the last names a script finds.
/// `ljos_ir::PRELUDE` is the engine's copy, which links no front end; a
/// test of `ljos_compiler` holds the two the same.
pub const PRELUDE: &[&str] = &["Ljos.Ui", "Ljos.Layout", "Ljos.Core"];

/// What a specifier leads to, as a key of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// A script, by the key it is added under (with its extension).
    Script(String),
    /// A file of components, by its key (without its extension).
    File(String),
    /// A directory, by the key its files are under.
    Directory(String),
}

/// What `specifier`, written in `file`, leads to.
pub fn resolve(project: &Project, file: &str, specifier: &str) -> Resolved {
    if is_script(specifier) {
        return Resolved::Script(project.import_dir(file, specifier));
    }
    if specifier.ends_with('/') {
        return Resolved::Directory(project.import_dir(file, specifier));
    }
    let key = project.import_dir(file, specifier);
    let key = key
        .strip_suffix(".ljos")
        .or_else(|| key.strip_suffix(".qml"))
        .map_or(key.clone(), str::to_string);
    Resolved::File(key)
}

/// `Badge` of `ui/Badge`, and `Badge.ui` of `ui/Badge.ui`: a file's name
/// without its extension. Its component's is [`component_name`].
fn stem(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// The file `key` as a person names it: `Kit.ljos`, `Old.qml`.
pub fn file_name(project: &Project, key: &str) -> String {
    let ljos = project.summary(key).is_some_and(|summary| summary.ljos);
    format!("{}.{}", stem(key), if ljos { "ljos" } else { "qml" })
}

/// What the file `key` gives another file by name, in the order it
/// declares them: its own component under the file's name (unless it has
/// no root), then its exported components. Every inline component of a
/// `.qml` file is given, as Qt reaches them all.
pub fn exports(project: &Project, key: &str) -> Vec<String> {
    let Some(summary) = project.summary(key) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    if !summary.rootless {
        names.push(component_name(key).to_string());
    }
    names.extend(
        summary
            .shapes
            .iter()
            .filter(|shape| shape.exported || !summary.ljos)
            .filter_map(|shape| shape.inline.clone()),
    );
    names
}

/// The component the file `key` gives by the name `name`, if it gives one.
pub fn export(project: &Project, key: &str, name: &str) -> Option<Key> {
    let summary = project.summary(key)?;
    if !summary.rootless && component_name(key) == name {
        return Some(Key {
            file: key.to_string(),
            inline: None,
        });
    }
    summary
        .shapes
        .iter()
        .find(|shape| shape.inline.as_deref() == Some(name))
        .filter(|shape| shape.exported || !summary.ljos)
        .map(|_| Key {
            file: key.to_string(),
            inline: Some(name.to_string()),
        })
}

/// `` `A` ``, `` `A` and `B` ``, `` `A`, `B` and `C` ``.
pub fn listed(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match quoted.as_slice() {
        [] => "nothing".to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What is wrong with the imports of the `.ljos` file `types.file`: two that
/// give one name ([`Code::ImportClash`]), and a name imported that the file
/// also declares ([`Code::ImportShadow`]). A `.qml` file has none of these
/// imports, and nothing here is said of it.
pub fn findings<O: TypeOracle>(types: &Types<'_, O>) -> Vec<Error> {
    let Some(summary) = types.project.summary(types.file) else {
        return Vec::new();
    };
    if !summary.ljos {
        return Vec::new();
    }
    let mut errors = clashes(types, summary);
    errors.extend(shadows(summary));
    errors
}

/// The module of those the file imports by its own line (`import Shop`)
/// that has a type called `name`. The prelude is left out: a name imported
/// hides the prelude's (§4.24), which is no clash.
fn module_giving<'s, O: TypeOracle>(
    types: &Types<'_, O>,
    summary: &'s Summary,
    name: &str,
) -> Option<&'s str> {
    summary
        .imports
        .iter()
        .filter(|import| import.alias.is_none() && !import.lowered)
        .filter_map(|import| match &import.source {
            Source::Module(uri) if !PRELUDE.contains(&uri.as_str()) => Some(uri.as_str()),
            Source::Module(_) | Source::Path(_) => None,
        })
        .find(|uri| {
            types.project.imported_type(types.file, uri, name).is_some()
                || types.oracle.module_type(uri, name).is_some()
        })
}

/// The second of two imports that give one name, at that name.
fn clashes<O: TypeOracle>(types: &Types<'_, O>, summary: &Summary) -> Vec<Error> {
    // The name, and what gives it as a message names it.
    let mut given: HashMap<&str, &str> = HashMap::new();
    // What the file writes QML's way gives its alias first.
    for import in summary.imports.iter().filter(|import| !import.lowered) {
        if let Some(alias) = &import.alias {
            let source = match &import.source {
                Source::Module(uri) | Source::Path(uri) => uri.as_str(),
            };
            given.entry(alias).or_insert(source);
        }
    }
    let mut errors = Vec::new();
    for import in &summary.module_imports {
        let names = import
            .namespace
            .iter()
            .map(|namespace| (namespace.as_str(), None))
            .chain(
                import
                    .names
                    .iter()
                    .map(|name| (name.local.as_str(), Some(name))),
            );
        for (local, name) in names {
            // A module imported unqualified gives every type it has: one of
            // them is as much the name as an alias is.
            let first = given
                .get(local)
                .copied()
                .or_else(|| module_giving(types, summary, local));
            match first {
                Some(first) => {
                    let span = name.map_or(import.span, |name| name.local_span);
                    let rename = match name {
                        Some(name) => format!(
                            "`import {{ {} as {} }}`",
                            name.imported,
                            renamed(&import.specifier, local)
                        ),
                        None => format!(
                            "`import * as {} from \"{}\"`",
                            renamed(&import.specifier, local),
                            import.specifier
                        ),
                    };
                    errors.push(Error::with_code(
                        Code::ImportClash,
                        format!(
                            "`{first}` and `{}` both give `{local}`; import one of them under another name ({rename})",
                            import.specifier
                        ),
                        span,
                    ));
                }
                None => {
                    given.insert(local, &import.specifier);
                }
            }
        }
    }
    errors
}

/// `ShopBadge` for `Badge` of `./Shop.ljos`, `shopTotal` for `total` of
/// `./shop.ts`: the name, after what gives it.
fn renamed(specifier: &str, local: &str) -> String {
    let trimmed = specifier.trim_end_matches('/');
    let file = trimmed.rsplit('/').next().unwrap_or(trimmed);
    let from = file.split('.').next().unwrap_or(file);
    let upper = |text: &str| {
        let mut chars = text.chars();
        chars.next().map_or(String::new(), |first| {
            first.to_uppercase().chain(chars).collect()
        })
    };
    let lower = |text: &str| {
        let mut chars = text.chars();
        chars.next().map_or(String::new(), |first| {
            first.to_lowercase().chain(chars).collect()
        })
    };
    if local.starts_with(|c: char| c.is_uppercase()) {
        format!("{}{local}", upper(from))
    } else {
        format!("{}{}", lower(from), upper(local))
    }
}

/// A name imported that the file also declares: a property or a function
/// of its root, an id of one of its objects, or a component it writes.
fn shadows(summary: &Summary) -> Vec<Error> {
    let root = summary.shapes.iter().find(|shape| shape.inline.is_none());
    let mut errors = Vec::new();
    for import in &summary.module_imports {
        let names = import
            .namespace
            .iter()
            .map(|namespace| (namespace.as_str(), import.span))
            .chain(
                import
                    .names
                    .iter()
                    .map(|name| (name.local.as_str(), name.local_span)),
            );
        for (local, span) in names {
            let what = if root.is_some_and(|root| root.properties.contains_key(local)) {
                "a property of the file"
            } else if root.is_some_and(|root| root.functions.contains_key(local)) {
                "a function of the file"
            } else if summary.shapes.iter().any(|shape| shape.ids.contains(local)) {
                "an id of the file"
            } else if summary
                .shapes
                .iter()
                .any(|shape| shape.inline.as_deref() == Some(local))
            {
                "a component of the file"
            } else {
                continue;
            };
            errors.push(Error::with_code(
                Code::ImportShadow,
                format!("`{local}` is imported, and is also {what}"),
                span,
            ));
        }
    }
    errors
}
