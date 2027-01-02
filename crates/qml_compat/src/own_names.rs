//! The project's types whose names are JavaScript's globals (`Map.qml`), in
//! a file about to be a `.ljos` one.
//!
//! In a `.qml` file a script's `Map` is the project's type where there is
//! one, as in Qt. In a `.ljos` file it is JavaScript's
//! (docs/DIALECT.md §4.24), so the file's extension alone would change what
//! the script reads. A file whose scripts read such a type therefore gets
//! it under a name of its own: `import { Map as MapItem } from "./Map.qml"`
//! for a file of the project's, `import Shop as ShopTypes` and
//! `ShopTypes.Map` for a type of a module.
//!
//! A project makes no such edit as it loads a file: the file stays `.qml`.

use std::ops::Range;

use ljos_edit::{Change, compose, splice};
use ljos_syntax::{
    Allocator, JS_GLOBALS,
    ast::{LjosBindingValue, LjosDocument, LjosImport, LjosImportSource, LjosMember, LjosObject},
};
use oxc_ast::ast::{
    AssignmentTargetPropertyIdentifier, IdentifierReference, ObjectProperty, PropertyKey,
    TSTypeName, TSTypeReference,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;

use crate::{
    Cause, Imported, Kept, Locals, Lowered, Natives, OwnGlobal, ProjectName,
    bindings::{Bindings, Node},
    group::is_script,
    handlers::Handlers,
};

/// `lowered`, what the pass made of the file `source`, whose document is
/// `document`, with the project's types its scripts read by a global's name
/// under names of their own.
///
/// # Errors
/// What a script reads by a global's name is not to be had by another: the
/// file is kept.
pub(crate) fn in_lowered(
    source: &str,
    document: &LjosDocument<'_>,
    lowered: &mut Lowered,
    locals: &dyn Locals,
) -> Result<(), Kept> {
    let made = changes(source, document, &lowered.text, Place::Shared, locals)?;
    if let Some(changes) = made {
        lowered.changes = compose(source, &lowered.changes, &changes);
        lowered.text = splice(&lowered.text, &changes);
    }
    Ok(())
}

/// The same of `text`, what is made of `source`, a `.qml` file in Ljós's
/// API, before it is a `.ljos` file: with the number of edits, None where it
/// needs none.
///
/// # Errors
/// As [`in_lowered`]'s, with where in `source`.
pub(crate) fn in_ljos_api(
    source: &str,
    text: &str,
    locals: &dyn Locals,
) -> Result<Option<(String, usize)>, Kept> {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    if !parsed.is_ok() {
        return Ok(None);
    }
    let made = changes(source, &parsed.document, text, Place::Own, locals)?;
    Ok(made.map(|changes| (splice(text, &changes), changes.len())))
}

/// Where the import of a name goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// On the line that has the pragma the pass wrote and the imports it
    /// made, so that every line stays where it was. `ljos migrate` gives
    /// each its own as it writes the file.
    Shared,
    /// On a line of its own, below the last import.
    Own,
}

/// Where a type of the project's comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Home {
    /// The file a TC39 import names (`./parts/Map.qml`).
    File(String),
    /// The module of the project's.
    Module(String),
}

/// How a name stands in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum As {
    /// As the type of an object, a property or a parameter.
    Type,
    /// In a script.
    Script,
    /// In a script as `{ Map }`, which is `{ Map: Map }`.
    Shorthand,
}

/// A name of a global's, where the file has it.
struct Named {
    name: String,
    at: Range<usize>,
    how: As,
}

/// The changes of `text`, made of the file `source` whose document is
/// `document`, that give the project's types its scripts read by a global's
/// name names of their own: None where they read none.
fn changes(
    source: &str,
    document: &LjosDocument<'_>,
    text: &str,
    place: Place,
    locals: &dyn Locals,
) -> Result<Option<Vec<Change>>, Kept> {
    let read = homes(source, document, locals);
    if read.is_empty() {
        return Ok(None);
    }
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, text);
    if !parsed.is_ok() {
        return Ok(None);
    }
    let found = names(text, &parsed.document);
    let mut homes = Vec::new();
    for (first, home) in read {
        // `Map.Item` of `import QtQuick as Map` is `Item` by now: a name the
        // pass took away is nothing to keep the file for.
        let still = |n: &Named| n.name == first.name && n.how != As::Type;
        if !found.iter().any(still) {
            continue;
        }
        match home {
            Ok(home) => homes.push((first.name, home)),
            Err(what) => {
                return Err(Kept {
                    cause: Cause::NamedAsGlobal {
                        name: first.name,
                        what,
                    },
                    at: first.at.start,
                });
            }
        }
    }
    if homes.is_empty() {
        return Ok(None);
    }
    let changes = named(text, &parsed.document, &found, &homes, place, locals);
    Ok(Some(changes))
}

/// What of the project's the scripts of `document` read by a global's name:
/// where each name is read first, and where its type is from, or what it is
/// that no import can give another name.
fn homes(
    source: &str,
    document: &LjosDocument<'_>,
    locals: &dyn Locals,
) -> Vec<(Named, Result<Home, OwnGlobal>)> {
    let mut homes = Vec::new();
    let mut read: Vec<String> = Vec::new();
    for named in names(source, document) {
        if named.how == As::Type || read.contains(&named.name) {
            continue;
        }
        read.push(named.name.clone());
        if let Some(from) = home(document, &named.name, locals).transpose() {
            homes.push((named, from));
        }
    }
    homes
}

/// Where the file has `name` from, as a script of a `.qml` file finds it:
/// None where it is JavaScript's there too.
fn home(
    document: &LjosDocument<'_>,
    name: &str,
    locals: &dyn Locals,
) -> Result<Option<Home>, OwnGlobal> {
    // A name an import gives is the import's in a `.ljos` file as well.
    let imported = document.module_imports.iter().any(|import| {
        (import.namespace.as_ref()).is_some_and(|namespace| namespace.name == name)
            || import.names.iter().any(|one| one.local_name() == name)
    });
    if imported {
        return Ok(None);
    }
    if declares(&document.root, name) {
        return Err(OwnGlobal::InlineComponent);
    }
    let alias = |import: &LjosImport<'_>| {
        !import.lowered
            && import
                .alias
                .as_ref()
                .is_some_and(|alias| alias.name == name)
    };
    if document.imports.iter().any(alias) {
        return Err(OwnGlobal::Import);
    }

    // The last import that has a type of the name gives it (Some(None) for
    // one of the toolkit's or the program's), then the file's directory and
    // modules. Whatever gives a script, a script finds it before a type.
    let mut found: Option<Option<Home>> = None;
    for import in document.imports.iter().rev() {
        if import.alias.is_some() {
            continue;
        }
        let gives = match &import.source {
            LjosImportSource::Module(uri) => {
                let uri = uri.to_string();
                match locals.project_name(Some(Imported::Module(&uri)), name) {
                    None => has_builtin(&uri, name, locals).then_some(None),
                    given => from_project(given, "")?.map(Some),
                }
            }
            LjosImportSource::Path(path) if !is_script(path) => {
                from_project(locals.project_name(Some(Imported::Dir(path)), name), path)?.map(Some)
            }
            LjosImportSource::Path(_) => None,
        };
        found = found.or(gives);
    }
    // Of what the file has with no import, only a script its own directory
    // lists comes before an import's type.
    let beside = |from| locals.project_name(from, name);
    match found {
        Some(found) if beside(Some(Imported::Dir("."))) != Some(ProjectName::Script) => Ok(found),
        _ => from_project(beside(None), ""),
    }
}

/// What the project's `given` is, of the directory `dir` where it is a file.
fn from_project(given: Option<ProjectName>, dir: &str) -> Result<Option<Home>, OwnGlobal> {
    match given {
        Some(ProjectName::Script) => Err(OwnGlobal::Script),
        Some(ProjectName::File(file)) => Ok(Some(Home::File(below(dir, &file)))),
        Some(ProjectName::Module(uri)) => Ok(Some(Home::Module(uri))),
        None => Ok(None),
    }
}

/// Whether the module `uri`, none of the project's files, has a type `name`.
fn has_builtin(uri: &str, name: &str, locals: &dyn Locals) -> bool {
    let native = |natives: &dyn Natives| natives.module_type(uri, name).is_some();
    qt_types::module(uri).is_some_and(|module| module.type_named(name).is_some())
        || locals.natives().is_some_and(native)
}

/// `file` of the directory `dir`, as an import of the file writes it: a
/// path that starts with neither `./` nor `../` is none of a file's.
fn below(dir: &str, file: &str) -> String {
    match dir.trim_end_matches('/') {
        "" if dir.is_empty() && file.starts_with("../") => file.to_owned(),
        "" if dir.is_empty() => format!("./{file}"),
        dir if matches!(dir, "" | "." | "..")
            || dir.starts_with("./")
            || dir.starts_with("../")
            || dir.starts_with('/')
            || dir.contains(':') =>
        {
            format!("{dir}/{file}")
        }
        dir => format!("./{dir}/{file}"),
    }
}

/// The name the file at `path` gives its own component by: `Map` for
/// `./parts/Map.ui.qml`.
fn component_of(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split('.').next().unwrap_or(file)
}

/// Whether an inline component below `object` has the name `name`.
fn declares(object: &LjosObject<'_>, name: &str) -> bool {
    let in_value = |value: &LjosBindingValue<'_>| match value {
        LjosBindingValue::Object(object) => declares(object, name),
        LjosBindingValue::Objects(objects) => objects.iter().any(|object| declares(object, name)),
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => false,
    };
    object.members.iter().any(|member| match member {
        LjosMember::Object(child) => declares(child, name),
        LjosMember::Binding(binding) => in_value(&binding.value),
        LjosMember::Property(property) => property.value.as_ref().is_some_and(in_value),
        LjosMember::InlineComponent(component) => {
            component.name.name == name || declares(&component.object, name)
        }
        LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => false,
    })
}

/// The changes of `text`, whose document is `document`, that give each of
/// `homes` a name of its own wherever `found` has it, in order.
fn named(
    text: &str,
    document: &LjosDocument<'_>,
    found: &[Named],
    homes: &[(String, Home)],
    place: Place,
    locals: &dyn Locals,
) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut imports: Vec<String> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    // Two types of one module are read through one import of it.
    let mut modules: Vec<(&str, String)> = Vec::new();
    for (name, home) in homes {
        let mut free = |wanted: &str| {
            let name = free_name(text, document, wanted, &taken, locals);
            taken.push(name.clone());
            name
        };
        let new = match home {
            Home::File(file) => {
                let new = free(&format!("{name}Item"));
                // A `qmldir` may give the type another name than its file.
                let own = component_of(file);
                imports.push(format!("import {{ {own} as {new} }} from \"{file}\""));
                new
            }
            Home::Module(uri) => {
                let known = modules.iter().find(|(of, _)| of == uri);
                let qualifier = if let Some((_, qualifier)) = known {
                    qualifier.clone()
                } else {
                    let last = uri.rsplit('.').next().unwrap_or(uri);
                    let qualifier = free(&format!("{last}Types"));
                    imports.push(format!("import {uri} as {qualifier}"));
                    modules.push((uri, qualifier.clone()));
                    qualifier
                };
                format!("{qualifier}.{name}")
            }
        };
        changes.extend(found.iter().filter(|n| n.name == *name).map(|n| Change {
            range: n.at.clone(),
            replacement: match n.how {
                As::Type | As::Script => new.clone(),
                As::Shorthand => format!("{name}: {new}"),
            },
        }));
    }
    changes.push(imported(text, document, &imports, place));
    changes.sort_by_key(|change| change.range.start);
    changes
}

/// The change that writes `imports` into `text`.
fn imported(text: &str, document: &LjosDocument<'_>, imports: &[String], place: Place) -> Change {
    let line_end = |at: usize| text[at..].find('\n').map_or(text.len(), |i| at + i);
    let statements = || {
        let pragmas = document.pragmas.iter().map(|pragma| pragma.span);
        let modules = document.module_imports.iter().map(|import| import.span);
        (pragmas.chain(document.imports.iter().map(|import| import.span)))
            .chain(modules)
            .map(|span| span.start as usize..span.end as usize)
    };
    // The pragma is the pass's own where it is written as the pass does.
    let shared = (document.pragmas.iter())
        .map(|pragma| pragma.span.start as usize)
        .find(|start| place == Place::Shared && text[*start..].starts_with(crate::JAVASCRIPT));
    let last = match shared {
        Some(start) => {
            let line = line_end(start);
            (statements().filter(|s| s.start < line)).max_by_key(|s| s.end)
        }
        None => statements().max_by_key(|s| s.end),
    };
    let end = last.as_ref().map_or(0, |statement| {
        let written = text[statement.clone()].trim_end().trim_end_matches(';');
        statement.start + written.trim_end().len()
    });
    let (at, replacement) = if shared.is_some() {
        (end, format!("; {}", imports.join("; ")))
    } else {
        let line = line_end(end);
        let content = text[..line].trim_end_matches('\r').len();
        let newline = if text[content..line].is_empty() {
            "\n"
        } else {
            "\r\n"
        };
        if last.is_none() {
            (0, format!("{}{newline}", imports.join(newline)))
        } else if (document.root.span.start as usize) < line {
            // The root object starts on the import's own line.
            (end, format!("{newline}{}", imports.join(newline)))
        } else {
            (content, format!("{newline}{}", imports.join(newline)))
        }
    };
    Change {
        range: at..at,
        replacement,
    }
}

/// `wanted`, or it with the first number after it that makes it a name
/// `text`, JavaScript, the project and what `document`, `text`'s, imports
/// have not.
fn free_name(
    text: &str,
    document: &LjosDocument<'_>,
    wanted: &str,
    taken: &[String],
    locals: &dyn Locals,
) -> String {
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .collect();
    let free = |name: &str| {
        !words.contains(&name)
            && !JS_GLOBALS.contains(&name)
            && !taken.iter().any(|t| t == name)
            && locals.project_name(None, name).is_none()
            && !document.imports.iter().any(|i| gives(i, name, locals))
    };
    std::iter::once(wanted.to_owned())
        .chain((2_u32..).map(|n| format!("{wanted}{n}")))
        .find(|name| free(name))
        .unwrap_or_else(|| wanted.to_owned())
}

/// Whether `import` gives the file `name` bare. An import of that name
/// beside a module's is an error (`import-clash`), and beside a directory's
/// it would hide the directory's type.
fn gives(import: &LjosImport<'_>, name: &str, locals: &dyn Locals) -> bool {
    if import.alias.is_some() {
        return false;
    }
    let has = |from: Imported<'_>| {
        locals.project_name(Some(from), name).is_some()
            || locals.imports_type(from, name) == Some(true)
    };
    match &import.source {
        LjosImportSource::Module(uri) => {
            let uri = uri.to_string();
            has(Imported::Module(&uri)) || has_builtin(&uri, name, locals)
        }
        LjosImportSource::Path(path) => !is_script(path) && has(Imported::Dir(path)),
    }
}

/// Every name of a global's that starts with a capital, as a type's does,
/// where `document`, of `text`, has it as a type or a script reads it and
/// binds none of its own. In no order.
fn names(text: &str, document: &LjosDocument<'_>) -> Vec<Named> {
    let mut walk = Walk {
        text,
        handlers: Handlers::of(document),
        found: Vec::new(),
    };
    walk.object(&document.root);
    walk.found
}

struct Walk<'s> {
    text: &'s str,
    handlers: Handlers,
    found: Vec<Named>,
}

impl Walk<'_> {
    fn found(&mut self, name: &str, start: u32, how: As) {
        let start = start as usize;
        let at = start..start + name.len();
        // A name in what a `match` was read as is there once in the text.
        let written = self.text.get(at.clone()) == Some(name);
        if written && !self.found.iter().any(|n| n.at == at) {
            self.found.push(Named {
                name: name.to_owned(),
                at,
                how,
            });
        }
    }

    fn type_name(&mut self, name: &ljos_syntax::ast::LjosQualifiedName<'_>) {
        let first = name.parts[0];
        if is_global(first) {
            self.found(first, name.span.start, As::Type);
        }
    }

    fn object(&mut self, object: &LjosObject<'_>) {
        self.type_name(&object.type_name);
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.object(child),
                LjosMember::Binding(binding) => self.value(&binding.value),
                LjosMember::Property(property) => {
                    if let Some(ty) = &property.type_name {
                        self.type_name(&ty.name);
                    }
                    if let Some(value) = &property.value {
                        self.value(value);
                    }
                }
                LjosMember::Signal(signal) => {
                    for ty in signal.params.iter().filter_map(|p| p.type_name.as_ref()) {
                        self.type_name(&ty.name);
                    }
                }
                LjosMember::Function(function) => self.script(Node::Function(function)),
                LjosMember::InlineComponent(component) => self.object(&component.object),
                LjosMember::Enum(_) => {}
            }
        }
    }

    fn value(&mut self, value: &LjosBindingValue<'_>) {
        match value {
            LjosBindingValue::Expression(expression) => self.script(Node::Expression(expression)),
            LjosBindingValue::Statement(statement) => self.script(Node::Statement(statement)),
            LjosBindingValue::Object(object) => self.object(object),
            LjosBindingValue::Objects(objects) => objects.iter().for_each(|o| self.object(o)),
        }
    }

    fn script(&mut self, node: Node<'_, '_>) {
        node.visit(&mut Script {
            own: Bindings::of(node, self.handlers.declared_here(node)),
            walk: self,
        });
    }
}

/// Whether `name` is a global's that a type may have too.
fn is_global(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase()) && JS_GLOBALS.contains(&name)
}

struct Script<'w, 's> {
    walk: &'w mut Walk<'s>,
    own: Bindings,
}

impl Script<'_, '_> {
    fn read(&mut self, it: &IdentifierReference<'_>, how: As) {
        if is_global(&it.name) && !self.own.binds(&it.name, it.span.start) {
            self.walk.found(&it.name, it.span.start, how);
        }
    }
}

impl<'a> Visit<'a> for Script<'_, '_> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.read(it, As::Script);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if it.shorthand
            && let PropertyKey::StaticIdentifier(key) = &it.key
            && let Some(value) = it.value.get_identifier_reference()
            && key.span == value.span()
        {
            self.read(value, As::Shorthand);
            return;
        }
        walk::walk_object_property(self, it);
    }

    /// `({ Map } = o)` writes a global: no type is read by it.
    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        if let Some(init) = &it.init {
            self.visit_expression(init);
        }
    }

    /// `Map<string, number>` is JavaScript's: no type of a QML file takes
    /// another.
    fn visit_ts_type_reference(&mut self, it: &TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(_) = &it.type_name
            && let Some(of) = &it.type_arguments
        {
            self.visit_ts_type_parameter_instantiation(of);
            return;
        }
        walk::walk_ts_type_reference(self, it);
    }
}

#[cfg(test)]
mod tests;
