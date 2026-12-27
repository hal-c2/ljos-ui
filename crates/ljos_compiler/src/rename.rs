//! A module given a new name in its directory, and the files that import
//! it saying the new one: what `ts-lts-syntax`'s fix does to a `.ts`
//! module that uses `match` (docs/DIALECT.md §4.4), and `ljos migrate`
//! with it.
//!
//! A file names a module in one of four ways, each read as what it is
//! rather than searched for as text, so a comment or string that happens
//! to hold the name is left alone: a QML file's `import "size.ts"`, a
//! script's `.import "size.ts" as Size`, a module's `import … from
//! "./size.ts"` (or `export … from`, `export * from`), and a `qmldir`'s `Size 1.0 size.ts`.

use std::{
    fs::File,
    path::{Path, PathBuf},
};

use ljos_front::project::{directory, join};
use ljos_syntax::ast::LjosImportSource;
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_parser::Parser;
use oxc_span::{SourceType, Span};

use crate::{
    script::{
        directives::{Kind, directives},
        module,
    },
    staged::{Placed, Staged, Step, name_back},
};

/// The name the module at `key`, a `.ts` one that uses Ljós syntax, is
/// renamed to: `size.ts` → `size.lts`.
pub fn lts_key(key: &str) -> String {
    module::lts_name(key)
}

/// The first `match` or `is` of `text`, a `.ts` module's: the syntax of an
/// `.lts` one, so the module is renamed. `None` where it has none, or does
/// not read even with it.
pub fn lts_syntax(text: &str) -> Option<Span> {
    let desugared = ljos_syntax::desugar(text);
    if !desugared.diagnostics.is_empty() {
        return None;
    }
    desugared.uses.first().copied()
}

/// Whether `text`, a `.qml` file's, is written in Ljós's API: it imports
/// `Ljos.Ui`, or uses `match` or `is`, or imports modules of Ljós's API
/// and none of Qt's whose place they take (a singleton or a file of
/// scripts that imports only `Ljos.Core`). Such a file is renamed to
/// `.ljos` (docs/DIALECT.md §4.23, `qml-ljos-syntax`). One that imports
/// `QtQuick` beside `Ljos.Core` is Qt's, which the pass lowers.
pub fn ljos_syntax(text: &str) -> bool {
    let allocator = Allocator::default();
    let lowered = ljos_syntax::parse_lowered(&allocator, text);
    let modules: Vec<String> = lowered
        .parsed
        .document
        .imports
        .iter()
        .filter_map(|import| match &import.source {
            LjosImportSource::Module(uri) => Some(uri.to_string()),
            LjosImportSource::Path(_) => None,
        })
        .collect();
    !lowered.uses.is_empty()
        || modules.iter().any(|uri| uri == "Ljos.Ui")
        || (modules.iter().any(|uri| qml_compat::is_ljos_api(uri))
            && !modules
                .iter()
                .any(|uri| qml_compat::ljos_module_for(uri).is_some()))
}

/// What `ljos migrate` makes of the imports of `text`, a `.qml` file in
/// Ljós's API, before it is a `.ljos` one: such a file imports no Qt module
/// whose place Ljós's API takes (docs/DIALECT.md §4.23, `ljos-qt-import`),
/// and its scripts read `Map` as JavaScript's, not the project's (§4.24).
#[derive(Debug, PartialEq, Eq)]
pub enum QtImports {
    /// It imports none of them, and its scripts read no type of the
    /// project's by the name of a global.
    None,
    /// Each one's types are a Ljós module's under the same names
    /// (`QtQuick.Effects`' `MultiEffect` is `Ljos.Ui`'s), so its import is
    /// taken out, or is that module's where the file did not import it. A
    /// type of the project's read by a global's name is imported under one
    /// of its own.
    Lowered { text: String, edits: usize },
    /// The import at `at` (where its line starts) is of `uri`, whose types
    /// Ljós's API names otherwise: what the file names of it is a person's
    /// to rewrite, so the file stays `.qml`. `ljos` is the module that
    /// takes its place.
    Kept {
        uri: String,
        ljos: &'static str,
        at: usize,
    },
    /// It imports `uri`, whose types `ljos` has under their own names, but
    /// not `name`, which the file names at `at`: with the import rewritten
    /// nothing would name it, so the file stays `.qml`, importing `uri`.
    /// `also` are the file's other imports that may as well be the one
    /// whose module lacks it, with theirs: where Qt's table describes none
    /// of them, which has `name` is not known, and `uri` is only the first.
    Lacks {
        uri: String,
        ljos: &'static str,
        name: String,
        at: usize,
        also: Vec<(String, &'static str)>,
    },
    /// It imports a module of Qt's under a name, `Q`, and names through it
    /// what the modules of Ljós's API it imports do not have as Qt's:
    /// `why` says what, at `at`.
    Aliased { why: String, at: usize },
    /// The import would become one of a Ljós module the file does not
    /// import yet, which has a type of the name of one of the project's
    /// that the file names: an import is found before the files beside it,
    /// so the name would be the module's. `why` says which, at `at`.
    FoundFirst { why: String, at: usize },
    /// A script reads by the name of a global of JavaScript's what no
    /// import can give another name. `why` says what, at `at`.
    NamedAsGlobal { why: String, at: usize },
}

/// [`QtImports`] of `text`, of a project `locals` says the imports of;
/// [`QtImports::None`] where it does not parse, which its check says.
pub fn qt_imports(text: &str, locals: &dyn qml_compat::Locals) -> QtImports {
    let imports = without_qt_imports(text, locals);
    let (now, edits) = match &imports {
        QtImports::None => (text, 0),
        QtImports::Lowered { text, edits } => (text.as_str(), *edits),
        _ => return imports,
    };
    match qml_compat::with_own_names(text, now, locals) {
        Ok(None) => imports,
        Ok(Some((text, more))) => QtImports::Lowered {
            text,
            edits: edits + more,
        },
        Err(kept) => QtImports::NamedAsGlobal {
            why: kept.cause.to_string(),
            at: kept.at,
        },
    }
}

/// [`qt_imports`] for the imports of Qt's modules alone.
fn without_qt_imports(text: &str, locals: &dyn qml_compat::Locals) -> QtImports {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, text);
    if !parsed.is_ok() {
        return QtImports::None;
    }
    let imports = &parsed.document.imports;
    // Under a name, `Q.Item` is `Item`, a type of Ljós's API where the file
    // imports it (docs/DIALECT.md §6): the import goes, and each `Q.`.
    let aliased = imports.iter().any(|import| {
        import.alias.is_some()
            && matches!(&import.source, LjosImportSource::Module(uri)
                if qml_compat::ljos_module_for(&uri.to_string()).is_some())
    });
    if aliased {
        match qml_compat::without_qt_names(text, locals) {
            Some(Ok((unnamed, named))) => {
                return match without_qt_imports(&unnamed, locals) {
                    QtImports::None => QtImports::Lowered {
                        text: unnamed,
                        edits: named,
                    },
                    QtImports::Lowered { text, edits } => QtImports::Lowered {
                        text,
                        edits: named + edits,
                    },
                    // What the file imports without a name is as it was,
                    // and is read below where it was written.
                    QtImports::Kept { .. }
                    | QtImports::Lacks { .. }
                    | QtImports::Aliased { .. }
                    | QtImports::FoundFirst { .. }
                    | QtImports::NamedAsGlobal { .. } => {
                        qt_imports_as_written(text, &parsed.document, locals)
                    }
                };
            }
            Some(Err(kept)) => {
                return QtImports::Aliased {
                    why: kept.cause.to_string(),
                    at: kept.at,
                };
            }
            None => {}
        }
    }
    qt_imports_as_written(text, &parsed.document, locals)
}

/// [`without_qt_imports`] of `text` as written, its `imports`, a module under a
/// name among them kept.
fn qt_imports_as_written(
    text: &str,
    document: &ljos_syntax::ast::LjosDocument<'_>,
    locals: &dyn qml_compat::Locals,
) -> QtImports {
    let imports = &document.imports;
    let mut imported: Vec<String> = imports
        .iter()
        .filter(|import| import.alias.is_none())
        .filter_map(|import| match &import.source {
            LjosImportSource::Module(uri) => Some(uri.to_string()),
            LjosImportSource::Path(_) => None,
        })
        .collect();
    let mut changes = Vec::new();
    for import in imports {
        let LjosImportSource::Module(uri) = &import.source else {
            continue;
        };
        let uri = uri.to_string();
        let Some(ljos) = qml_compat::ljos_module_for(&uri) else {
            continue;
        };
        let line_start = text[..import.span.start as usize]
            .rfind('\n')
            .map_or(0, |at| at + 1);
        let ours = qml_compat::ljos_module_as_is(&uri).filter(|_| import.alias.is_none());
        let Some(ours) = ours else {
            return QtImports::Kept {
                uri,
                ljos,
                at: line_start,
            };
        };
        if let Some((name, at)) = lacking(document, &uri, locals) {
            let also = may_lack(document, &uri, &name);
            return QtImports::Lacks {
                uri,
                ljos: ours,
                name,
                at,
                also,
            };
        }
        // The statement, with the `;` that ends it.
        let (start, end) = (import.span.start as usize, import.span.end as usize);
        let line_end = text[end..].find('\n').map_or(text.len(), |at| end + at + 1);
        let alone =
            text[line_start..start].trim().is_empty() && text[end..line_end].trim().is_empty();
        let replacement = if imported.iter().any(|m| m == ours) {
            String::new()
        } else {
            if let Some((name, at)) = found_first(document, ours, locals) {
                return QtImports::FoundFirst {
                    why: qml_compat::Cause::FoundFirst {
                        name,
                        is: Some(qml_compat::Owner::Project),
                        module: ours,
                    }
                    .to_string(),
                    at,
                };
            }
            imported.push(ours.to_owned());
            format!("import {ours}{}", qml_compat::semicolon_kept(text, end))
        };
        // An import on a line of its own takes its line with it.
        let range = if alone && replacement.is_empty() {
            line_start..line_end
        } else {
            start..end
        };
        changes.push((range, replacement));
    }
    if changes.is_empty() {
        return QtImports::None;
    }
    let mut lowered = String::with_capacity(text.len());
    let mut at = 0;
    for (range, replacement) in &changes {
        lowered.push_str(&text[at..range.start]);
        lowered.push_str(replacement);
        at = range.end;
    }
    lowered.push_str(&text[at..]);
    QtImports::Lowered {
        edits: changes.len(),
        text: lowered,
    }
}

/// Each type `document` names bare, with where it is named, and the names
/// of its own inline components.
fn named_types<'a>(
    document: &'a ljos_syntax::ast::LjosDocument<'a>,
) -> (Vec<(&'a str, usize)>, Vec<&'a str>) {
    use ljos_syntax::ast::{LjosBindingValue, LjosMember, LjosObject};

    fn walk<'a>(
        object: &'a LjosObject<'a>,
        named: &mut Vec<(&'a str, usize)>,
        own: &mut Vec<&'a str>,
    ) {
        // A file of components alone has a root with no type name.
        if let Some(name) = object.type_name.as_simple().filter(|name| !name.is_empty()) {
            named.push((name, object.span.start as usize));
        }
        for member in &object.members {
            match member {
                LjosMember::Object(object) => walk(object, named, own),
                LjosMember::Binding(binding) => match &binding.value {
                    LjosBindingValue::Object(object) => walk(object, named, own),
                    LjosBindingValue::Objects(objects) => {
                        for object in objects {
                            walk(object, named, own);
                        }
                    }
                    LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
                },
                LjosMember::Property(property) => {
                    // `property MediaRecorder recorder` names the type too;
                    // value types (`alias`, `double`) are lower case and not
                    // all in a table, so only an object type counts.
                    if let Some(ty) = &property.type_name
                        && let Some(name) = ty.name.as_simple()
                        && name.starts_with(|c: char| c.is_ascii_uppercase())
                    {
                        named.push((name, ty.span.start as usize));
                    }
                    match &property.value {
                        Some(LjosBindingValue::Object(object)) => walk(object, named, own),
                        Some(LjosBindingValue::Objects(objects)) => {
                            for object in objects {
                                walk(object, named, own);
                            }
                        }
                        _ => {}
                    }
                }
                LjosMember::InlineComponent(component) => {
                    own.push(component.name.name.as_str());
                    walk(&component.object, named, own);
                }
                _ => {}
            }
        }
    }

    let mut named = Vec::new();
    let mut own = Vec::new();
    walk(&document.root, &mut named, &mut own);
    (named, own)
}

/// The first type of the project's that `document` names bare, a file
/// beside it, and that `ljos`, which the file does not import yet, has
/// too, with where it is named.
fn found_first(
    document: &ljos_syntax::ast::LjosDocument<'_>,
    ljos: &str,
    locals: &dyn qml_compat::Locals,
) -> Option<(String, usize)> {
    let module = qt_types::module(ljos)?;
    let (named, own) = named_types(document);
    named
        .into_iter()
        .find(|(name, _)| {
            !own.contains(name) && locals.root(name).is_some() && module.type_named(name).is_some()
        })
        .map(|(name, at)| (name.to_owned(), at))
}

/// The first type `document` names bare that `uri`'s module of Ljós's
/// does not have ([`qml_compat::ljos_module_lacks`]), with where it is
/// named; none where the file's own components, a file beside it, or a
/// module or directory it imports that no table describes may name it
/// (the project tells which do).
fn lacking(
    document: &ljos_syntax::ast::LjosDocument<'_>,
    uri: &str,
    locals: &dyn qml_compat::Locals,
) -> Option<(String, usize)> {
    // A module or directory no table describes may have any name, so the
    // project says whether it has this one; what it cannot tell may. A Qt
    // module this pass lowers counts as described, by the Ljós module it
    // becomes: without Qt's table `QtMultimedia` itself has no entry, and
    // that would hide every type `Ljos.Media` lacks. `true` marks a
    // directory, `false` a module.
    let undescribed: Vec<(bool, String)> = document
        .imports
        .iter()
        .filter_map(|import| match &import.source {
            LjosImportSource::Module(module) => {
                let module = module.to_string();
                (qt_types::module(&module).is_none()
                    && qml_compat::ljos_module_for(&module).is_none())
                .then_some((false, module))
            }
            LjosImportSource::Path(path) => {
                import.alias.is_none().then(|| (true, (*path).to_owned()))
            }
        })
        .collect();
    let elsewhere = |name: &str| {
        undescribed.iter().any(|(dir, at)| {
            let from = if *dir {
                qml_compat::Imported::Dir(at)
            } else {
                qml_compat::Imported::Module(at)
            };
            locals.imports_type(from, name) != Some(false)
        })
    };
    let (named, own) = named_types(document);
    named
        .into_iter()
        .find(|(name, _)| {
            !own.contains(name)
                && locals.root(name).is_none()
                && !elsewhere(name)
                && qml_compat::ljos_module_lacks(uri, name)
        })
        .map(|(name, at)| (name.to_owned(), at))
}

/// The file's imports other than `uri`, each with its module of Ljós's,
/// that may as well be the one `name` is of, which that module lacks:
/// where Qt's table describes none of them, a name none of its modules has
/// may be any one's ([`qml_compat::ljos_module_lacks`]), so the first is
/// not said to be the one.
fn may_lack(
    document: &ljos_syntax::ast::LjosDocument<'_>,
    uri: &str,
    name: &str,
) -> Vec<(String, &'static str)> {
    let mut also: Vec<(String, &'static str)> = Vec::new();
    for import in document
        .imports
        .iter()
        .filter(|import| import.alias.is_none())
    {
        let LjosImportSource::Module(module) = &import.source else {
            continue;
        };
        let module = module.to_string();
        if module == uri || also.iter().any(|(seen, _)| *seen == module) {
            continue;
        }
        if let Some(ours) = qml_compat::ljos_module_as_is(&module)
            && qml_compat::ljos_module_lacks(&module, name)
        {
            also.push((module, ours));
        }
    }
    also
}

/// A `.ts` module's rename to `.lts`, with the files that import it, as
/// `ljos migrate`, the authoring tools and the language server make it.
#[derive(Debug)]
pub struct LtsRename {
    pub module: PathBuf,
    /// The module's new path, beside it.
    pub target: PathBuf,
    /// The module's key below the directory its importers were looked for
    /// in, and its new one.
    pub from: String,
    pub to: String,
    /// In the order of their keys.
    pub importers: Vec<Importer>,
}

/// A file that imports the module being renamed.
#[derive(Debug)]
pub struct Importer {
    /// Its key below the directory importers were looked for in, and its
    /// path, once the module is renamed: a module that imports itself is
    /// its own importer, at its new name.
    pub key: String,
    pub path: PathBuf,
    /// Its text now, and with the new name.
    pub text: String,
    pub renamed: String,
}

/// What renaming a `.ts` module to `.lts` would do.
#[derive(Debug)]
pub enum LtsPlan {
    /// The module has no `match`, `is` or `|>`: it stays `.ts`.
    NoSyntax,
    /// The module is not below the directory importers are looked for in.
    Outside,
    /// A file already has the new name, `to`.
    InTheWay {
        to: String,
    },
    Rename(LtsRename),
}

/// Something below the directory importers are looked for in that cannot
/// be read: a directory, or a file that may import the module. Whether it
/// does is not known, so there is no plan, rather than one that leaves it
/// naming the old path.
#[derive(Debug, thiserror::Error)]
#[error("{}: {error}", path.display())]
pub struct Unreadable {
    pub path: PathBuf,
    #[source]
    pub error: std::io::Error,
}

/// The plan for `module`, whose text is `text`, with its importers looked
/// for below `base`: every QML file, script, module and `qmldir` there
/// whose imports name it.
///
/// # Errors
/// A directory below `base`, or a file there that may import the module,
/// cannot be read (as text).
pub fn plan_lts(base: &Path, module: &Path, text: &str) -> Result<LtsPlan, Unreadable> {
    plan_lts_with(base, module, text, |path| std::fs::read_to_string(path))
}

/// [`plan_lts`], with each importer's text as `read` gives it: an editor
/// gives the text it has of a file it has open, which may not be saved.
///
/// # Errors
/// A directory below `base` cannot be read, or `read` fails for a file
/// there that may import the module.
pub fn plan_lts_with(
    base: &Path,
    module: &Path,
    text: &str,
    read: impl Fn(&Path) -> std::io::Result<String>,
) -> Result<LtsPlan, Unreadable> {
    if lts_syntax(text).is_none() {
        return Ok(LtsPlan::NoSyntax);
    }
    let Some(from) = key_below(base, module) else {
        return Ok(LtsPlan::Outside);
    };
    let to = lts_key(&from);
    let target = module.with_extension("lts");
    if target.exists() {
        return Ok(LtsPlan::InTheWay {
            to: to.rsplit('/').next().unwrap_or(&to).to_owned(),
        });
    }
    plan_with(
        base,
        module,
        from,
        to,
        target,
        imports_modules,
        imports,
        read,
    )
    .map(LtsPlan::Rename)
}

/// The rename of the file `module` to `target` (`from` and `to` are their
/// keys below `base`), with each file below `base` that `wanted` takes
/// and whose text `rewrite` changes rewritten.
#[allow(clippy::too_many_arguments)]
fn plan_with(
    base: &Path,
    module: &Path,
    from: String,
    to: String,
    target: PathBuf,
    wanted: fn(&Path) -> bool,
    rewrite: fn(&str, &str, &str, &str) -> Option<String>,
    read: impl Fn(&Path) -> std::io::Result<String>,
) -> Result<LtsRename, Unreadable> {
    let mut below = Vec::new();
    crate::files_below_naming(base, wanted, &mut below)
        .map_err(|(path, error)| Unreadable { path, error })?;
    let mut importers = Vec::new();
    for path in below {
        // DECISION: a link is not an importer, as the rename would write
        // through it to wherever it points, perhaps outside the project.
        // The file it names is an importer where it is, when that is below
        // the directory looked in.
        if path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            continue;
        }
        let Some(key) = key_below(base, &path) else {
            continue;
        };
        let text = read(&path).map_err(|error| Unreadable {
            path: path.clone(),
            error,
        })?;
        if let Some(renamed) = rewrite(&key, &text, &from, &to) {
            let (key, path) = if key == from {
                (to.clone(), target.clone())
            } else {
                (key, path)
            };
            importers.push(Importer {
                key,
                path,
                text,
                renamed,
            });
        }
    }
    importers.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(LtsRename {
        module: module.to_owned(),
        target,
        from,
        to,
        importers,
    })
}

/// What renaming a `.qml` file of Ljós's API to `.ljos` would do
/// (docs/DIALECT.md §4.23, `qml-ljos-syntax`).
#[derive(Debug)]
pub enum LjosPlan {
    /// The file is not a `.qml` file.
    NotQml,
    /// The file is not below the directory what names it is looked for in.
    Outside,
    /// A file already has the new name, `to`.
    InTheWay { to: String },
    /// The file, and what names it by its file name, renamed: `importers`
    /// are the files that name it, `qmldir` entries, `QML_FILES` entries
    /// and whole-string paths among them.
    Rename(LtsRename),
}

/// The name the file at `key`, a `.qml` one, is renamed to:
/// `Gauge.qml` → `Gauge.ljos`.
pub fn ljos_key(key: &str) -> String {
    let stem = key.strip_suffix(".qml").unwrap_or(key);
    format!("{stem}.ljos")
}

/// The plan for the component file `file`, with what names it looked for
/// below `base`.
///
/// # Errors
/// A directory below `base`, or a file there that may name the file,
/// cannot be read (as text).
pub fn plan_ljos(base: &Path, file: &Path) -> Result<LjosPlan, Unreadable> {
    plan_ljos_with(base, file, |path| std::fs::read_to_string(path))
}

/// [`plan_ljos`], with each file's text as `read` gives it.
///
/// # Errors
/// A directory below `base` cannot be read, or `read` fails for a file
/// there that may name the file.
pub fn plan_ljos_with(
    base: &Path,
    file: &Path,
    read: impl Fn(&Path) -> std::io::Result<String>,
) -> Result<LjosPlan, Unreadable> {
    if file.extension().is_none_or(|e| e != "qml") {
        return Ok(LjosPlan::NotQml);
    }
    let Some(from) = key_below(base, file) else {
        return Ok(LjosPlan::Outside);
    };
    let to = ljos_key(&from);
    let target = file.with_extension("ljos");
    if target.exists() {
        return Ok(LjosPlan::InTheWay {
            to: to.rsplit('/').next().unwrap_or(&to).to_owned(),
        });
    }
    plan_with(
        base,
        file,
        from,
        to,
        target,
        names_components,
        references,
        read,
    )
    .map(LjosPlan::Rename)
}

/// A file that may name a component file by its file name: a component
/// file, a script, a module, a `qmldir` or a `CMakeLists.txt`.
fn names_components(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == "qmldir" || name == "CMakeLists.txt")
        || path.extension().is_some_and(|e| {
            ["qml", "ljos", "js", "mjs", "ts", "lts"]
                .iter()
                .any(|x| e == *x)
        })
}

/// `text`, the file at `file` (a key from the project's root, as `from`
/// and `to` are), with each place that names the file `from` by its file
/// name naming `to`: a `qmldir` entry, a `QML_FILES` entry of a
/// `CMakeLists.txt`, or a string of a component file, script or module
/// that is the whole path, relative to `file`. `None` where it names no
/// such file.
pub fn references(file: &str, text: &str, from: &str, to: &str) -> Option<String> {
    let name = |key: &str| key.rsplit('/').next().unwrap_or(key).to_string();
    let (old, new) = (name(from), name(to));
    let named = |path: &str| path.ends_with(&old) && join(directory(file), path) == from;
    let spans: Vec<Span> = if file == "qmldir" || file.ends_with("/qmldir") {
        qmldir(text, &named)
    } else if file == "CMakeLists.txt" || file.ends_with("/CMakeLists.txt") {
        cmake_words(text, &named)
    } else {
        strings(text, &named)
    };
    put(text, spans, &old, &new)
}

/// `text` with the name `old` at the end of each of `spans` written `new`.
fn put(text: &str, mut spans: Vec<Span>, old: &str, new: &str) -> Option<String> {
    if spans.is_empty() {
        return None;
    }
    spans.sort_by_key(|span| span.start);
    let mut out = String::with_capacity(text.len() + spans.len());
    let mut at = 0;
    for span in spans {
        // Each span is the written path, whose last part is the name.
        let path = &text[span.start as usize..span.end as usize];
        out.push_str(&text[at..span.start as usize]);
        out.push_str(&path[..path.len() - old.len()]);
        out.push_str(new);
        at = span.end as usize;
    }
    out.push_str(&text[at..]);
    Some(out)
}

/// Each word of a `CMakeLists.txt` that `named` takes: a `QML_FILES`
/// entry, quoted or not. A comment's words are left alone.
fn cmake_words(text: &str, named: &dyn Fn(&str) -> bool) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let code = line.find('#').map_or(line, |hash| &line[..hash]);
        let mut at = 0;
        for word in code.split(|c: char| c.is_whitespace() || "()\"".contains(c)) {
            if !word.is_empty() && named(word) {
                spans.push(span_of(start + at, word));
            }
            at += word.len() + 1;
        }
        start += line.len();
    }
    spans
}

/// Each string of a QML file, script or module that `named` takes whole,
/// inside its quotes. A comment's text is left alone, and so is a string
/// with an escape in it, which no path needs.
fn strings(text: &str, named: &dyn Fn(&str) -> bool) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = text[i + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |end| i + 2 + end + 2);
            }
            quote @ (b'"' | b'\'' | b'`') => {
                let open = i + 1;
                let mut escaped = false;
                i = open;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        escaped = true;
                        i += 1;
                    }
                    if quote != b'`' && bytes[i.min(bytes.len() - 1)] == b'\n' {
                        break;
                    }
                    i += 1;
                }
                let close = i.min(bytes.len());
                let path = &text[open..close];
                if !escaped && !(quote == b'`' && path.contains("${")) && named(path) {
                    spans.push(span_of(open, path));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    spans
}

impl LtsRename {
    /// The module's new name, without its directory.
    pub fn to_name(&self) -> &str {
        self.to.rsplit('/').next().unwrap_or(&self.to)
    }

    /// Where a failure to write `importer` leaves it: the module that
    /// imports itself is put back at its old name.
    fn left_at<'a>(&'a self, importer: &'a Importer) -> &'a Path {
        if importer.path == self.target {
            &self.module
        } else {
            &importer.path
        }
    }

    /// Renames the module, then writes its importers in the order of their
    /// keys. When one cannot be written, those written get their text back
    /// and the module its name, so a failure leaves the files as they were.
    /// Each importer's new text is written beside it and put in its place
    /// only when whole, so one that cannot be written keeps its text. So does
    /// one that no longer holds what it held when this was planned: someone
    /// saved it since, and its new text is made from the old one.
    ///
    /// Each importer is returned as it was put in its place, with what it
    /// held kept beside it for as long as that is not dropped: undone, and
    /// then the module given its name, the rename is undone.
    ///
    /// # Errors
    /// Each file that could not be renamed or written, with why; the first
    /// is what failed, the rest what could not be put back.
    pub fn apply(&self) -> Result<Vec<Placed>, Vec<(PathBuf, std::io::Error)>> {
        self.apply_noting(|_| Ok(()))
    }

    /// [`apply`](Self::apply), with `note` told of each step before it is
    /// made. Where `note` fails, the step is not made, and fails for it.
    ///
    /// # Errors
    /// As [`apply`](Self::apply), or `note` fails.
    pub fn apply_noting(
        &self,
        note: impl FnMut(Step<'_>) -> std::io::Result<()>,
    ) -> Result<Vec<Placed>, Vec<(PathBuf, std::io::Error)>> {
        self.apply_with(note, crate::staged::synced)
    }

    /// [`apply`](Self::apply), with the bytes put on disk, and synced, by
    /// `write`, so a test can have a write fail part way, as on a full disk.
    fn apply_with(
        &self,
        mut note: impl FnMut(Step<'_>) -> std::io::Result<()>,
        write: impl Fn(&Path, &mut File, &str) -> std::io::Result<()>,
    ) -> Result<Vec<Placed>, Vec<(PathBuf, std::io::Error)>> {
        let (was, is) = (&self.module, &self.target);
        note(Step::Renamed { was, is })
            .and_then(|()| name_back(was, is))
            .map_err(|e| vec![(was.clone(), e)])?;
        let mut done: Vec<(&Importer, Placed)> = Vec::new();
        for importer in &self.importers {
            match replace(importer, &mut note, &write) {
                Ok(placed) => done.push((importer, placed)),
                Err(e) => {
                    let mut failed = vec![(self.left_at(importer).to_owned(), e)];
                    // The one that failed was not touched. What the others
                    // held is still there, so a full disk has room for it.
                    failed.extend(done.into_iter().filter_map(|(importer, placed)| {
                        let e = placed.undo().err()?;
                        Some((self.left_at(importer).to_owned(), e))
                    }));
                    if let Err(e) = name_back(&self.target, &self.module) {
                        failed.push((self.target.clone(), e));
                    }
                    return Err(failed);
                }
            }
        }
        Ok(done.into_iter().map(|(_, placed)| placed).collect())
    }
}

/// Puts the new text of `importer` in its file, which is there, whole or not
/// at all ([`Staged`]), and only over the text it is made from.
fn replace(
    importer: &Importer,
    mut note: impl FnMut(Step<'_>) -> std::io::Result<()>,
    write: impl Fn(&Path, &mut File, &str) -> std::io::Result<()>,
) -> std::io::Result<Placed> {
    let path = importer.path.as_path();
    std::fs::metadata(path)?;
    let at = std::fs::canonicalize(path)?;
    note(Step::Beside(at.parent().unwrap_or(&at)))?;
    Staged::with(path, &importer.renamed, write)?
        .over(Some(&importer.text))
        .place_noting(note)
}

/// A file that may import a module: a QML file, a script, a module or a
/// `qmldir`.
fn imports_modules(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "qmldir")
        || path.extension().is_some_and(|e| {
            ["qml", "ljos", "js", "mjs", "ts", "lts"]
                .iter()
                .any(|x| e == *x)
        })
}

/// The key of `file` below `root`, `/`-separated; both are made absolute.
fn key_below(root: &Path, file: &Path) -> Option<String> {
    let root = crate::roots::absolute(root);
    let file = crate::roots::absolute(file);
    let rest = file.strip_prefix(&root).ok()?;
    Some(
        rest.components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// `text`, the file at `file` (a key from the project's root, as `from`
/// and `to` are), with each import of the module `from` naming `to`
/// instead. `None` when it imports no such module, or cannot be read.
pub fn imports(file: &str, text: &str, from: &str, to: &str) -> Option<String> {
    let name = |key: &str| key.rsplit('/').next().unwrap_or(key).to_string();
    let (old, new) = (name(from), name(to));
    let named = |path: &str| join(directory(file), path) == from && path.ends_with(&old);
    let mut spans: Vec<Span> = if file == "qmldir" || file.ends_with("/qmldir") {
        qmldir(text, &named)
    } else if file.ends_with(".qml") || file.ends_with(".ljos") {
        qml(text, &named)
    } else if file.ends_with(".mjs")
        || module::is_module(file)
        || module::is_javascript_module(file, text)
    {
        es_module(file, text, &named)
    } else if file.ends_with(".js") {
        script(text, &named)
    } else {
        Vec::new()
    };
    if spans.is_empty() {
        return None;
    }
    spans.sort_by_key(|span| span.start);
    let mut out = String::with_capacity(text.len() + spans.len());
    let mut at = 0;
    for span in spans {
        // Each span is the written path, whose last part is the name.
        let path = &text[span.start as usize..span.end as usize];
        out.push_str(&text[at..span.start as usize]);
        out.push_str(&path[..path.len() - old.len()]);
        out.push_str(&new);
        at = span.end as usize;
    }
    out.push_str(&text[at..]);
    Some(out)
}

/// The written path of each `qmldir` line whose file is the module: its
/// last word (`Size 1.0 size.ts`, `singleton Size 1.0 size.ts`), and the
/// file of a `# block Name Version File …` line, which `Ljos.Blocks` reads
/// its catalogue from. Any other comment is left as it is.
fn qmldir(text: &str, named: &dyn Fn(&str) -> bool) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.trim_start().starts_with('#') {
            if let Some(file) = block_file(line)
                && named(file)
            {
                // `file` is a part of `line`, so where it is follows.
                let at = file.as_ptr() as usize - line.as_ptr() as usize;
                spans.push(span_of(start + at, file));
            }
        } else if words.len() >= 2
            && let Some(last) = words.last()
            && named(last)
            && let Some(at) = line.rfind(last)
        {
            spans.push(span_of(start + at, last));
        }
        start += line.len();
    }
    spans
}

/// The file of a `qmldir`'s `# block <Name> <Version> <File> [<Category>]
/// ["<summary>"]` line: its third word after `block`, before any quote.
fn block_file(line: &str) -> Option<&str> {
    let comment = line.trim_start().strip_prefix('#')?;
    let head = comment.split('"').next().unwrap_or(comment);
    let mut words = head.split_whitespace();
    (words.next()? == "block").then_some(())?;
    words.nth(2)
}

/// The written path of each `import "…"` of a QML file that is the module.
fn qml(text: &str, named: &dyn Fn(&str) -> bool) -> Vec<Span> {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, text);
    parsed
        .document
        .imports
        .iter()
        .filter_map(|import| {
            let LjosImportSource::Path(path) = &import.source else {
                return None;
            };
            if !named(path) {
                return None;
            }
            // The import's first quoted text is its path.
            let written = &text[import.span.start as usize..import.span.end as usize];
            let quote = written.find(['"', '\''])?;
            let at = import.span.start as usize + quote + 1;
            text[at..].starts_with(*path).then(|| span_of(at, path))
        })
        .collect()
}

/// The written path of each `.import "…" as Name` line of a script.
fn script(text: &str, named: &dyn Fn(&str) -> bool) -> Vec<Span> {
    directives(text)
        .into_iter()
        .filter_map(|directive| match directive.kind {
            Kind::Path { path, written, .. } if named(path) => {
                Some(span_of(written.start as usize, path))
            }
            _ => None,
        })
        .collect()
}

/// The written path of each `import … from`, `export … from` and
/// `export * from` of a module that is the module, read with Ljós's syntax where it has some.
fn es_module(file: &str, text: &str, named: &dyn Fn(&str) -> bool) -> Vec<Span> {
    let allocator = Allocator::default();
    let source_type = if file.ends_with(".mjs") || file.ends_with(".js") {
        SourceType::mjs()
    } else {
        module::source_type()
    };
    let (parsed, _) = Parser::new(&allocator, text, source_type).parse_with_sugar();
    if parsed.fatal_error {
        return Vec::new();
    }
    parsed
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => Some(&import.source),
            Statement::ExportFromDeclaration(export) => Some(&export.source),
            Statement::ExportAllDeclaration(export) => Some(&export.source),
            _ => None,
        })
        .filter(|source| source.value.as_str().is_some_and(&named))
        // Inside the quotes.
        .map(|source| Span::new(source.span.start + 1, source.span.end - 1))
        .collect()
}

fn span_of(at: usize, path: &str) -> Span {
    Span::new(at as u32, (at + path.len()) as u32)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    #[test]
    fn a_component_file_is_named_anew_where_its_file_name_is_written() {
        let qmldir = "module Gauges\nGauge 1.0 Gauge.qml\n# Gauge 1.0 Gauge.qml\n";
        assert_eq!(
            references("qmldir", qmldir, "Gauge.qml", "Gauge.ljos").as_deref(),
            Some("module Gauges\nGauge 1.0 Gauge.ljos\n# Gauge 1.0 Gauge.qml\n")
        );
        // A block's line names its file for `Ljos.Blocks`' catalogue.
        let blocks = "Gauge 1.0 Gauge.qml\n# block Gauge 1.0 Gauge.qml Parts \"A Gauge.qml\"\n\
                      #block Dial 1.0 Gauge.qml\n# block Gauge 1.0\n";
        assert_eq!(
            references("qmldir", blocks, "Gauge.qml", "Gauge.ljos").as_deref(),
            Some(
                "Gauge 1.0 Gauge.ljos\n# block Gauge 1.0 Gauge.ljos Parts \"A Gauge.qml\"\n\
                 #block Dial 1.0 Gauge.ljos\n# block Gauge 1.0\n"
            )
        );
        let cmake =
            "qt_add_qml_module(app\n  QML_FILES Main.qml \"parts/Gauge.qml\" # Gauge.qml\n)\n";
        assert_eq!(
            references(
                "CMakeLists.txt",
                cmake,
                "parts/Gauge.qml",
                "parts/Gauge.ljos"
            )
            .as_deref(),
            Some(
                "qt_add_qml_module(app\n  QML_FILES Main.qml \"parts/Gauge.ljos\" # Gauge.qml\n)\n"
            )
        );
        let qml = "Item {\n  // \"parts/Gauge.qml\"\n  Loader { source: \"parts/Gauge.qml\" }\n  \
                   Text { text: \"see parts/Gauge.qml\" }\n  property url u: Qt.resolvedUrl('parts/Gauge.qml')\n}\n";
        assert_eq!(
            references("Main.qml", qml, "parts/Gauge.qml", "parts/Gauge.ljos").as_deref(),
            Some(
                "Item {\n  // \"parts/Gauge.qml\"\n  Loader { source: \"parts/Gauge.ljos\" }\n  \
                 Text { text: \"see parts/Gauge.qml\" }\n  property url u: Qt.resolvedUrl('parts/Gauge.ljos')\n}\n"
            )
        );
        // Beside it, the path is its own name; from elsewhere, nothing.
        assert_eq!(
            references(
                "parts/Dial.ljos",
                "Loader { source: \"Gauge.qml\" }",
                "parts/Gauge.qml",
                "parts/Gauge.ljos"
            )
            .as_deref(),
            Some("Loader { source: \"Gauge.ljos\" }")
        );
        assert_eq!(
            references(
                "Main.qml",
                "Loader { source: \"Gauge.qml\" }",
                "parts/Gauge.qml",
                "parts/Gauge.ljos"
            ),
            None
        );
    }

    #[test]
    fn a_qml_file_a_script_a_module_and_a_qmldir_name_the_new_file() {
        let qml = "import Ljos.Ui\nimport \"size.ts\" as Size\nItem {}\n";
        assert_eq!(
            imports("Pad.qml", qml, "size.ts", "size.lts").as_deref(),
            Some("import Ljos.Ui\nimport \"size.lts\" as Size\nItem {}\n")
        );
        let script = ".pragma library\n.import \"../size.ts\" as Size\nfunction f() {}\n";
        assert_eq!(
            imports("js/a.js", script, "size.ts", "size.lts").as_deref(),
            Some(".pragma library\n.import \"../size.lts\" as Size\nfunction f() {}\n")
        );
        let module = "// \"./size.ts\" stays in a comment\nimport { half } from \"./size.ts\"\nexport { half } from './size.ts'\n";
        assert_eq!(
            imports("line.ts", module, "size.ts", "size.lts").as_deref(),
            Some(
                "// \"./size.ts\" stays in a comment\nimport { half } from \"./size.lts\"\nexport { half } from './size.lts'\n"
            )
        );
        // A `.js` file that imports is a module (#1472), so its `import` names the file too.
        let js = "import { half } from \"./size.ts\"\nexport const whole = half * 2\n";
        assert_eq!(
            imports("line.js", js, "size.ts", "size.lts").as_deref(),
            Some("import { half } from \"./size.lts\"\nexport const whole = half * 2\n")
        );
        assert_eq!(
            imports(
                "qmldir",
                "module Pads\nSize 1.0 size.ts\n",
                "size.ts",
                "size.lts"
            )
            .as_deref(),
            Some("module Pads\nSize 1.0 size.lts\n")
        );
    }

    /// A barrel's `export * from` and `export * as … from` name the
    /// module as an `export { … } from` does.
    #[test]
    fn an_export_of_everything_names_the_new_file() {
        let barrel = "export * from \"./size.ts\"\nexport * as Size from './size.ts'\n";
        assert_eq!(
            imports("index.ts", barrel, "size.ts", "size.lts").as_deref(),
            Some("export * from \"./size.lts\"\nexport * as Size from './size.lts'\n")
        );
    }

    /// A module that imports itself is its own importer: its import is
    /// rewritten in the renamed file, and nothing is left at the old name.
    #[test]
    fn a_module_that_imports_itself_says_its_new_name_in_its_new_file() {
        let project = tempfile::tempdir().unwrap();
        let module = project.path().join("size.ts");
        let text = "import * as Me from \"./size.ts\"\nexport const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        let LtsPlan::Rename(rename) = plan_lts(project.path(), &module, text).unwrap() else {
            panic!("the module is renamed");
        };
        // What a report of the rename lists: the module at its new name.
        assert_eq!(
            rename
                .importers
                .iter()
                .map(|i| (i.key.as_str(), i.path.as_path()))
                .collect::<Vec<_>>(),
            [("size.lts", rename.target.as_path())]
        );
        rename.apply().unwrap();
        assert!(!module.exists(), "nothing is left at the old name");
        assert_eq!(
            std::fs::read_to_string(project.path().join("size.lts")).unwrap(),
            "import * as Me from \"./size.lts\"\nexport const k: number = match (1) { default: 2 }\n"
        );
    }

    /// When an importer after it cannot be written, a module that imports
    /// itself is back at its old name with its old text.
    #[test]
    fn a_module_that_imports_itself_is_put_back_when_the_rename_fails() {
        let project = tempfile::tempdir().unwrap();
        let module = project.path().join("size.ts");
        let text = "import * as Me from \"./size.ts\"\nexport const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        let LtsPlan::Rename(mut rename) = plan_lts(project.path(), &module, text).unwrap() else {
            panic!("the module is renamed");
        };
        // An importer whose directory is gone cannot be written.
        rename.importers.push(Importer {
            key: "z/gone.ts".to_owned(),
            path: project.path().join("z/gone.ts"),
            text: String::new(),
            renamed: String::new(),
        });
        let failed = rename.apply().unwrap_err();
        // Only what failed: the module itself was put back.
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert_eq!(failed[0].0, project.path().join("z/gone.ts"));
        assert_eq!(std::fs::read_to_string(&module).unwrap(), text);
        assert!(!project.path().join("size.lts").exists());
    }

    /// A file that cannot be read may import the module, so the rename is
    /// refused rather than leave it naming the old path.
    #[test]
    fn a_file_that_cannot_be_read_refuses_the_rename() {
        let project = tempfile::tempdir().unwrap();
        let mut pad = b"import \"size.ts\" as Size\nItem { property string s: \"".to_vec();
        pad.extend([0xff, 0xfe]);
        pad.extend(b"\" }\n");
        std::fs::write(project.path().join("Pad.qml"), pad).unwrap();
        let module = project.path().join("size.ts");
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        let plan = plan_lts(project.path(), &module, text);
        let Err(Unreadable { path, error }) = plan else {
            panic!("the rename is refused: {plan:?}");
        };
        assert_eq!(path, project.path().join("Pad.qml"));
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    /// A write that fails part way, as on a full disk, leaves the file it
    /// was replacing as it was, even when putting it back fails too: the
    /// new text is written beside it and put in its place only when whole.
    #[test]
    fn a_write_that_fails_part_way_leaves_the_importer_as_it_was() {
        let project = tempfile::tempdir().unwrap();
        let module = project.path().join("size.ts");
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        let qml = "import \"size.ts\" as Size\nItem {}\n";
        for name in ["A.qml", "B.qml"] {
            std::fs::write(project.path().join(name), qml).unwrap();
        }
        let Ok(LtsPlan::Rename(rename)) = plan_lts(project.path(), &module, text) else {
            panic!("a rename");
        };
        // Every write of B's text fails after its first byte.
        let full = |path: &Path, file: &mut File, text: &str| {
            if path.ends_with("B.qml") {
                file.write_all(&text.as_bytes()[..1])?;
                return Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
            }
            file.write_all(text.as_bytes())
        };
        let failed = rename.apply_with(|_| Ok(()), full).unwrap_err();
        assert_eq!(failed[0].0, project.path().join("B.qml"));
        for name in ["A.qml", "B.qml"] {
            let now = std::fs::read_to_string(project.path().join(name)).unwrap();
            assert_eq!(now, qml, "{name}");
        }
        assert_eq!(std::fs::read_to_string(&module).unwrap(), text);
        let mut left: Vec<_> = std::fs::read_dir(project.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["A.qml", "B.qml", "size.ts"]);
    }

    /// The staged text is put in place without being opened again: only
    /// its writer holds it, as on Windows, where syncing a file needs a
    /// handle that may write it. Here, a file that may be written and not
    /// read stands in for that.
    #[cfg(unix)]
    #[test]
    fn the_staged_text_is_put_in_place_without_reading_it() {
        use std::os::unix::fs::PermissionsExt;
        let project = tempfile::tempdir().unwrap();
        let module = project.path().join("size.ts");
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        let pad = project.path().join("Pad.qml");
        std::fs::write(&pad, "import \"size.ts\" as Size\nItem {}\n").unwrap();
        let Ok(LtsPlan::Rename(rename)) = plan_lts(project.path(), &module, text) else {
            panic!("a rename");
        };
        let write_only = |_: &Path, file: &mut File, text: &str| {
            file.write_all(text.as_bytes())?;
            file.set_permissions(std::fs::Permissions::from_mode(0o200))
        };
        // One who may read anything (root) reads it anyway.
        if rename.apply_with(|_| Ok(()), write_only).is_ok() && File::open(&pad).is_ok() {
            let now = std::fs::read_to_string(&pad).unwrap();
            assert_eq!(now, "import \"size.lts\" as Size\nItem {}\n");
            return;
        }
        panic!("the rename is refused");
    }

    /// A directory that cannot be listed is named, not the directory the
    /// walk began at: that is the one to fix.
    #[cfg(unix)]
    #[test]
    fn a_directory_that_cannot_be_read_is_named_and_refuses_the_rename() {
        use std::os::unix::fs::PermissionsExt;
        let project = tempfile::tempdir().unwrap();
        let shut = project.path().join("lib/shut");
        std::fs::create_dir_all(&shut).unwrap();
        let module = project.path().join("size.ts");
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
        // One who may read anything (root) reads it anyway.
        let listable = std::fs::read_dir(&shut).is_ok();
        let plan = plan_lts(project.path(), &module, text);
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
        if listable {
            return;
        }
        let Err(Unreadable { path, error }) = plan else {
            panic!("the rename is refused: {plan:?}");
        };
        assert_eq!(path, shut);
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_file_that_names_another_module_of_the_name_is_left_alone() {
        let qml = "import \"other/size.ts\" as Size\nItem {}\n";
        assert_eq!(imports("Pad.qml", qml, "size.ts", "size.lts"), None);
        let module = "import { half } from \"./size.ts\"\n";
        assert_eq!(imports("lib/line.ts", module, "size.ts", "size.lts"), None);
    }

    /// A link below the project to a file outside it is not an importer:
    /// the rename writes each importer, and would write through the link.
    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_outside_the_project_is_not_an_importer() {
        let outside = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let pad = "import Ljos.Ui\nimport \"size.ts\" as Size\nItem {}\n";
        std::fs::write(outside.path().join("Pad.qml"), pad).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("Pad.qml"),
            project.path().join("Pad.qml"),
        )
        .unwrap();
        let module = project.path().join("size.ts");
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(&module, text).unwrap();
        let LtsPlan::Rename(rename) = plan_lts(project.path(), &module, text).unwrap() else {
            panic!("the module is renamed");
        };
        assert!(
            rename.importers.is_empty(),
            "{:?}",
            rename.importers.iter().map(|i| &i.path).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_module_with_ljos_syntax_is_still_read() {
        let module =
            "import { half } from \"./size.ts\"\nexport const k = match (1) { default: 2 }\n";
        assert_eq!(
            imports("line.lts", module, "size.ts", "size.lts").as_deref(),
            Some(
                "import { half } from \"./size.lts\"\nexport const k = match (1) { default: 2 }\n"
            )
        );
    }

    /// A file in Ljós's API, and every name a file of it imports is
    /// renamed with it: one that imports only `Ljos.Core` too.
    #[test]
    fn a_file_that_imports_a_module_of_ljos_api_is_in_it() {
        assert!(ljos_syntax("import Ljos.Core\nObject { }\n"));
        assert!(ljos_syntax(
            "pragma Scripts: JavaScript\nimport Ljos.Core\nObject { }\n"
        ));
        assert!(!ljos_syntax("import QtQuick\nItem { }\n"));
        assert!(!ljos_syntax("import QtQuick\nimport Ljos.Core\nItem { }\n"));
    }

    /// Each import of a line is replaced by itself, and what the `;` kept
    /// apart stays apart.
    #[test]
    fn imports_that_share_a_line_are_each_their_own() {
        for (text, now) in [
            (
                "import Ljos.Ui; import QtPositioning\nItem { }\n",
                "import Ljos.Ui; import Ljos.Positioning\nItem { }\n",
            ),
            (
                "import Ljos.Ui; import QtPositioning; import QtMultimedia; Item { }\n",
                "import Ljos.Ui; import Ljos.Positioning; import Ljos.Media; Item { }\n",
            ),
            (
                "import Ljos.Ui\nimport QtPositioning\n  1.15; Item { }\n",
                "import Ljos.Ui\nimport Ljos.Positioning; Item { }\n",
            ),
            (
                "import Ljos.Ui\nimport QtPositioning;\nItem { }\n",
                "import Ljos.Ui\nimport Ljos.Positioning\nItem { }\n",
            ),
        ] {
            let QtImports::Lowered { text: lowered, .. } = qt_imports(text, &qml_compat::no_locals)
            else {
                panic!("{text} is not lowered");
            };
            assert_eq!(lowered, now);
        }
    }

    /// `import QtMultimedia` in a file in Ljós's API is `Ljos.Media`'s,
    /// which has its types under their own names.
    #[test]
    fn a_media_import_in_ljos_api_is_ljos_media_s() {
        assert_eq!(
            qt_imports(
                "import Ljos.Ui\nimport QtMultimedia\nItem { MediaPlayer { } }\n",
                &qml_compat::no_locals
            ),
            QtImports::Lowered {
                text: "import Ljos.Ui\nimport Ljos.Media\nItem { MediaPlayer { } }\n".to_owned(),
                edits: 1
            }
        );
    }

    /// The project's `Map.qml` is read by a name of its own in the file's
    /// `.ljos` form, where `Map` is JavaScript's; the Qt import goes with it.
    #[test]
    fn a_type_named_as_a_global_is_imported_under_a_name_of_its_own() {
        struct Map(qml_compat::ProjectName);
        impl qml_compat::Locals for Map {
            fn root(&self, _: &str) -> Option<qml_compat::Root> {
                None
            }
            fn project_name(
                &self,
                from: Option<qml_compat::Imported<'_>>,
                name: &str,
            ) -> Option<qml_compat::ProjectName> {
                (from.is_none() && name == "Map").then(|| self.0.clone())
            }
        }
        let text = "import Ljos.Ui\nimport QtMultimedia\nItem { x: Map.N }\n";
        assert_eq!(
            qt_imports(
                text,
                &Map(qml_compat::ProjectName::File("Map.qml".to_owned()))
            ),
            QtImports::Lowered {
                text: "import Ljos.Ui\nimport Ljos.Media\nimport { Map as MapItem } from \"./Map.qml\"\nItem { x: MapItem.N }\n".to_owned(),
                edits: 3
            }
        );
        let QtImports::NamedAsGlobal { why, at } =
            qt_imports(text, &Map(qml_compat::ProjectName::Script))
        else {
            panic!("a script is not to be named otherwise");
        };
        assert!(why.contains("a script a `qmldir` lists"), "{why}");
        assert_eq!(at, text.find("Map").unwrap());
    }

    /// `Ljos.Media` has no `MediaRecorder`: the import stays `QtMultimedia`'s
    /// rather than leave the type named by nothing.
    #[test]
    fn a_type_of_the_project_the_new_module_has_keeps_the_import() {
        // `Qt.labs.synchronizer` becomes `Ljos.Core`, which has a `Task`:
        // imported, it would be found before the project's `Task.qml`.
        let text =
            "import Ljos.Ui\nimport Qt.labs.synchronizer\nItem { Task { } Synchronizer { } }\n";
        let tasks = |name: &str| (name == "Task").then(qml_compat::Root::default);
        assert_eq!(
            qt_imports(text, &tasks),
            QtImports::FoundFirst {
                why: qml_compat::Cause::FoundFirst {
                    name: "Task".into(),
                    is: Some(qml_compat::Owner::Project),
                    module: "Ljos.Core",
                }
                .to_string(),
                at: text.find("Task").unwrap(),
            }
        );
        // Without the file, `Task` is Core's in both.
        assert!(matches!(
            qt_imports(text, &qml_compat::no_locals),
            QtImports::Lowered { .. }
        ));
        // A file that imports `Ljos.Core` itself finds Core's `Task` already.
        assert!(matches!(
            qt_imports(
                "import Ljos.Ui\nimport Ljos.Core\nimport Qt.labs.synchronizer\nItem { Task { } Synchronizer { } }\n",
                &tasks
            ),
            QtImports::Lowered { .. }
        ));
    }

    #[test]
    fn a_media_type_ljos_media_lacks_keeps_the_media_import() {
        let text = "import Ljos.Ui\nimport QtMultimedia\nItem { MediaRecorder { } }\n";
        assert_eq!(
            qt_imports(text, &qml_compat::no_locals),
            QtImports::Lacks {
                uri: "QtMultimedia".to_owned(),
                ljos: "Ljos.Media",
                name: "MediaRecorder".to_owned(),
                at: text.find("MediaRecorder").unwrap(),
                also: Vec::new(),
            }
        );
        // A file beside it, or a component of its own, of that name is not
        // the media type.
        let beside = |name: &str| (name == "MediaRecorder").then(qml_compat::Root::default);
        assert!(matches!(
            qt_imports(text, &beside),
            QtImports::Lowered { .. }
        ));
        assert!(matches!(
            qt_imports(
                "import Ljos.Ui\nimport QtMultimedia\nItem { component MediaRecorder: Item { }\n MediaRecorder { } }\n",
                &qml_compat::no_locals
            ),
            QtImports::Lowered { .. }
        ));
        // A property's value is named as much as a child is.
        let held = "import Ljos.Ui\nimport QtMultimedia\nItem { property var recorder: MediaRecorder { } }\n";
        assert!(matches!(
            qt_imports(held, &qml_compat::no_locals),
            QtImports::Lacks { ref name, .. } if name == "MediaRecorder"
        ));
        // So is a property's type, and a list's.
        for typed in [
            "property MediaRecorder recorder",
            "property list<MediaRecorder> recorders",
        ] {
            let text = format!("import Ljos.Ui\nimport QtMultimedia\nItem {{ {typed} }}\n");
            assert!(matches!(
                qt_imports(&text, &qml_compat::no_locals),
                QtImports::Lacks { ref name, .. } if name == "MediaRecorder"
            ));
        }
        // A value type is not an object type a module could lack.
        assert!(matches!(
            qt_imports(
                "import Ljos.Ui\nimport QtMultimedia\nItem { property double level\n MediaPlayer { } }\n",
                &qml_compat::no_locals
            ),
            QtImports::Lowered { .. }
        ));
        // A directory the project knows has no `MediaRecorder`, so it
        // does not stand in for one; one that has it, or that it cannot
        // tell, does.
        struct Parts(Option<bool>);
        impl qml_compat::Locals for Parts {
            fn root(&self, _: &str) -> Option<qml_compat::Root> {
                None
            }
            fn imports_type(&self, from: qml_compat::Imported<'_>, name: &str) -> Option<bool> {
                match from {
                    qml_compat::Imported::Dir("parts") => self.0.map(|has| has || name == "Gauge"),
                    _ => None,
                }
            }
        }
        let parted = "import Ljos.Ui\nimport QtMultimedia\nimport \"parts\"\nItem { property MediaRecorder recorder\n Gauge { } }\n";
        assert!(matches!(
            qt_imports(parted, &Parts(Some(false))),
            QtImports::Lacks { ref name, .. } if name == "MediaRecorder"
        ));
        for parts in [Parts(Some(true)), Parts(None)] {
            assert!(!matches!(
                qt_imports(parted, &parts),
                QtImports::Lacks { .. }
            ));
        }
        // A file of components has no root type to lack.
        assert!(matches!(
            qt_imports(
                "import Ljos.Ui\nimport QtMultimedia\nexport component Tile: Item { MediaPlayer { } }\n",
                &qml_compat::no_locals
            ),
            QtImports::Lowered { .. }
        ));
    }

    /// What `Ljos.Net` and `Ljos.Sensors` have not built keeps its Qt
    /// import, as `MediaRecorder` keeps `QtMultimedia`'s.
    #[test]
    fn a_socket_or_sensor_type_ljos_lacks_keeps_its_import() {
        for (qt, ljos, ty) in [
            ("QtWebSockets", "Ljos.Net", "WebSocketServer"),
            ("QtSensors", "Ljos.Sensors", "ProximitySensor"),
        ] {
            let text = format!("import Ljos.Ui\nimport {qt}\nItem {{ {ty} {{ }} }}\n");
            assert_eq!(
                qt_imports(&text, &qml_compat::no_locals),
                QtImports::Lacks {
                    uri: qt.to_owned(),
                    ljos,
                    name: ty.to_owned(),
                    at: text.find(ty).unwrap(),
                    also: Vec::new(),
                },
                "{qt}"
            );
        }
    }

    /// A name no import's description has is not said to be the first
    /// import's: where Qt's table describes neither add-on, either may have
    /// `WebSocketServer`, so both are named, whichever is imported first;
    /// where it describes `QtWebSockets`, the server is that module's.
    #[test]
    fn a_name_two_undescribed_imports_may_have_names_both() {
        let undescribed = |uri| qt_types::module(uri).is_none_or(|module| module.is_own);
        for (first, second) in [("QtSensors", "QtWebSockets"), ("QtWebSockets", "QtSensors")] {
            let text = format!(
                "import Ljos.Ui\nimport {first}\nimport {second}\nItem {{ WebSocketServer {{ }} }}\n"
            );
            let QtImports::Lacks {
                uri,
                ljos,
                name,
                also,
                ..
            } = qt_imports(&text, &qml_compat::no_locals)
            else {
                panic!("{first} before {second}: the file is not kept");
            };
            assert_eq!(name, "WebSocketServer");
            let mut named = vec![(uri.as_str(), ljos)];
            named.extend(also.iter().map(|(uri, ljos)| (uri.as_str(), *ljos)));
            named.sort_unstable();
            let expected: Vec<(&str, &str)> =
                if undescribed("QtWebSockets") && undescribed("QtSensors") {
                    vec![("QtSensors", "Ljos.Sensors"), ("QtWebSockets", "Ljos.Net")]
                } else {
                    vec![("QtWebSockets", "Ljos.Net")]
                };
            assert_eq!(named, expected, "{first} before {second}");
        }
    }

    /// The socket, the sensors, the timeline, the storage, the Lottie
    /// player, the position source, the particles, QtCore's types, the PDF
    /// document and the system's menus are Ljós's own modules', as the player
    /// is `Ljos.Media`'s.
    #[test]
    fn an_import_of_a_module_ljos_has_under_its_own_name_is_that_module() {
        for (qt, ljos, ty) in [
            ("QtWebSockets", "Ljos.Net", "WebSocket"),
            ("QtSensors", "Ljos.Sensors", "Accelerometer"),
            ("QtQuick.Timeline", "Ljos.Timeline", "Timeline"),
            ("QtQuick.LocalStorage", "Ljos.LocalStorage", "LocalStorage"),
            ("Qt.labs.lottieqt", "Ljos.Lottie", "LottieAnimation"),
            ("QtPositioning", "Ljos.Positioning", "PositionSource"),
            ("QtQuick.Particles", "Ljos.Particles", "ParticleSystem"),
            ("QtCore", "Ljos.Platform", "Settings"),
            ("QtQuick.Pdf", "Ljos.Pdf", "PdfDocument"),
            ("Qt.labs.platform", "Ljos.Platform.Menus", "MenuBar"),
        ] {
            assert_eq!(
                qt_imports(
                    &format!("import Ljos.Ui\nimport {qt}\nItem {{ {ty} {{ }} }}\n"),
                    &qml_compat::no_locals
                ),
                QtImports::Lowered {
                    text: format!("import Ljos.Ui\nimport {ljos}\nItem {{ {ty} {{ }} }}\n"),
                    edits: 1
                },
                "{qt}"
            );
        }
    }

    /// Qt's 3D modules in a file in Ljós's API are the `Ljos.Scene3D`
    /// family's, which has each of their types under its own name.
    #[test]
    fn a_3d_import_in_ljos_api_is_the_scene3d_family_s() {
        for (qt, ljos, ty) in [
            ("QtQuick3D", "Ljos.Scene3D", "View3D"),
            ("QtQuick3D.Helpers", "Ljos.Scene3D.Helpers", "GridGeometry"),
            (
                "QtQuick3D.Particles3D",
                "Ljos.Scene3D.Particles",
                "ParticleSystem3D",
            ),
            ("QtQuick3D.Physics", "Ljos.Scene3D.Physics", "PhysicsWorld"),
            ("QtQuick3D.AssetUtils", "Ljos.Scene3D", "RuntimeLoader"),
            ("QtQuick3D.Effects", "Ljos.Scene3D.Effects", "ColorMaster"),
        ] {
            assert_eq!(
                qt_imports(
                    &format!("import Ljos.Ui\nimport {qt}\nItem {{ {ty} {{ }} }}\n"),
                    &qml_compat::no_locals
                ),
                QtImports::Lowered {
                    text: format!("import Ljos.Ui\nimport {ljos}\nItem {{ {ty} {{ }} }}\n"),
                    edits: 1
                },
                "{qt}"
            );
        }
    }

    /// `Qt.labs.synchronizer` in a file in Ljós's API is `Ljos.Core`'s,
    /// which has its `Synchronizer` as it is.
    #[test]
    fn a_synchronizer_import_in_ljos_api_is_ljos_core() {
        let body = "Item { Synchronizer { } }\n";
        assert_eq!(
            qt_imports(
                &format!("import Ljos.Ui\nimport Qt.labs.synchronizer\n{body}"),
                &qml_compat::no_locals
            ),
            QtImports::Lowered {
                text: format!("import Ljos.Ui\nimport Ljos.Core\n{body}"),
                edits: 1
            }
        );
    }

    /// `import QtQuick as Q` in a file in Ljós's API goes where each
    /// `Q.Name` is Qt's type in Ljós's API, and says the type it lacks
    /// where one is not (docs/DIALECT.md §6).
    #[test]
    fn a_qt_import_under_a_name_goes_where_ljos_api_has_its_types() {
        assert_eq!(
            qt_imports(
                "import Ljos.Ui\nimport QtQuick as Q\nItem { transformOrigin: Q.Item.TopLeft }\n",
                &qml_compat::no_locals
            ),
            QtImports::Lowered {
                text: "import Ljos.Ui\nItem { transformOrigin: Item.TopLeft }\n".to_owned(),
                edits: 2
            }
        );
        let wave =
            "import Ljos.Ui\nimport QtQuick as Q\nItem { property var mesh: Q.GridMesh { } }\n";
        assert_eq!(
            qt_imports(wave, &qml_compat::no_locals),
            QtImports::Aliased {
                why: "it names `Q.GridMesh`, which has no name in Ljós's API: a `ShaderItem`'s \
                      `grid` takes its place (`grid: size(4, 2)`); a `.qml` file of Qt's API \
                      of its own can hold it, for this file to name"
                    .to_owned(),
                at: wave.find("Q.GridMesh").unwrap()
            }
        );
    }

    /// Someone saves an importer between the plan and the rename: the edit
    /// stays, and as the import in it still names the module's old name, so
    /// does the module.
    #[test]
    fn an_importer_edited_since_the_plan_keeps_the_edit() {
        let project = tempfile::tempdir().unwrap();
        let at = |name: &str| project.path().join(name);
        let read = |name: &str| std::fs::read_to_string(at(name)).unwrap();
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(at("size.ts"), text).unwrap();
        let qml = "import \"size.ts\" as Size\nItem {}\n";
        for name in ["A.qml", "B.qml"] {
            std::fs::write(at(name), qml).unwrap();
        }
        let Ok(LtsPlan::Rename(rename)) = plan_lts(project.path(), &at("size.ts"), text) else {
            panic!("a rename");
        };
        let edited = format!("{qml}// mine\n");
        std::fs::write(at("B.qml"), &edited).unwrap();
        let failed = rename.apply().unwrap_err();
        let [(path, why)] = &failed[..] else {
            panic!("{failed:?}");
        };
        assert_eq!(*path, at("B.qml"));
        let why = why.to_string();
        assert!(why.starts_with("it was changed after it was read"), "{why}");
        assert_eq!((read("A.qml"), read("B.qml")), (qml.to_owned(), edited));
        assert_eq!(read("size.ts"), text);
        assert_eq!(std::fs::read_dir(project.path()).unwrap().count(), 3);
    }
}
