//! What the compiler says of the files of a call, beside what the front end
//! says: `qml_check` reports what `ljos check` does. The compiler finds
//! what only compiling does (a member of an id an expression names, an
//! enumeration a binding cannot hold, a script that does not parse).
//!
//! Where both say something at one place, the front end's finding stands
//! for both, as in `ljos check`: it has a code and may name what was meant.
//! It is an error when the compiler's was one. Where the front end held
//! back (a type some C++ registers, or a file importing a module it does not
//! know, which may provide any name), the compiler's findings are held back
//! too: it cannot know either. So are those for a file that a type reaches
//! of which only the name is known ([`named`]), but that a script does not
//! parse, which is so whatever its types are. What only the compiler says
//! has the compiler's code for its kind (`ljos_compiler::Code`), as
//! `ljos check` shows it.
//!
//! The project is compiled with the front end's import path, so that a
//! module both know is the same files to both.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use ljos_compiler::{Project, compile_file};
use ljos_front::{Code, QtTypeOracle};

use super::{LjosFrontEnd, load, named};
use crate::{Diagnostic, Severity, lint};

/// The project as the program reads it: the files under its root, and those
/// under each root of its import path. A root that cannot be read has no
/// module to give, and the front end says so of the files that import one.
fn load(front: &LjosFrontEnd) -> Option<Project<QtTypeOracle>> {
    let import_path = front
        .import_path
        .iter()
        .filter(|root| std::fs::read_dir(root).is_ok());
    let roots: Vec<&Path> = std::iter::once(&front.root)
        .chain(import_path)
        .map(PathBuf::as_path)
        .collect();
    let mut project = Project::load_roots(&roots, QtTypeOracle).ok()?;
    project.set_only_checked(true);
    Some(project)
}

/// The files and scripts of `project`, by key, of which the compiler can
/// say nothing for certain.
fn unverifiable(front: &LjosFrontEnd, project: &Project<QtTypeOracle>) -> HashSet<String> {
    named::reached(
        &load::named_types(&front.types, &front.import_path),
        project,
    )
}

/// `found` (the front end's findings for `files`, in their order) with the
/// compiler's added in, each file's sorted by place. `held` are the places
/// the front end held back on.
pub(super) fn merge(
    front: &LjosFrontEnd,
    files: &[PathBuf],
    found: Vec<Diagnostic>,
    held: &[Diagnostic],
) -> Vec<Diagnostic> {
    let compiled = compile(front, files);
    let mut by_file: HashMap<String, Vec<Diagnostic>> = HashMap::new();
    for d in found {
        by_file.entry(d.file.clone()).or_default().push(d);
    }
    let mut out = Vec::new();
    for (path, said) in files.iter().zip(compiled) {
        let name = path.to_string_lossy().into_owned();
        let mut mine = by_file.remove(&name).unwrap_or_default();
        let own = mine.len();
        let unverifiable = mine.iter().any(|f| f.code == Code::UnknownModule.as_str());
        for d in said.into_iter().filter(|_| !unverifiable) {
            if held
                .iter()
                .any(|h| (h.file.as_str(), h.line, h.column) == (name.as_str(), d.line, d.column))
            {
                continue;
            }
            // A lint at the place is about something else.
            match mine[..own]
                .iter_mut()
                .find(|f| (f.line, f.column) == (d.line, d.column) && lint(&f.code).is_none())
            {
                Some(f) => {
                    if d.severity == Severity::Error {
                        f.severity = Severity::Error;
                    }
                }
                None => mine.push(d),
            }
        }
        mine.sort_by(|a, b| {
            (a.line, a.column, &a.code, &a.message).cmp(&(b.line, b.column, &b.code, &b.message))
        });
        mine.dedup();
        out.extend(mine);
    }
    out
}

/// What the compiler says of each of `files`, compiled as the project
/// compiles it. A file it cannot read was the front end's to report.
fn compile(front: &LjosFrontEnd, files: &[PathBuf]) -> Vec<Vec<Diagnostic>> {
    let Some(mut project) = load(front) else {
        return vec![Vec::new(); files.len()];
    };
    let keys: Vec<Option<String>> = files
        .iter()
        .map(|path| {
            let key = key(&front.root, path)?;
            let text = std::fs::read_to_string(path).ok()?;
            // A walk of the project leaves build output and hidden
            // directories out; a file that is named is checked wherever
            // it is.
            if project.source(&key) != Some(text.as_str()) {
                // Its extension says its mode (docs/DIALECT.md §4.23).
                let dialect =
                    ljos_ir::Dialect::of(&path.to_string_lossy()).unwrap_or(ljos_ir::Dialect::Qml);
                project.add_as(&key, dialect, text);
            }
            Some(key)
        })
        .collect();
    let unverifiable = unverifiable(front, &project);
    files
        .iter()
        .zip(keys)
        .map(|(path, key)| {
            let Some(key) = key.filter(|key| !unverifiable.contains(key)) else {
                return Vec::new();
            };
            let (failed, diagnostics) = match compile_file(&project, &key) {
                Ok(compiled) => (false, compiled.diagnostics),
                Err(diagnostics) => (true, diagnostics),
            };
            let file = path.to_string_lossy();
            diagnostics
                .into_iter()
                .map(|d| Diagnostic {
                    file: file.clone().into_owned(),
                    line: d.span.line,
                    column: d.span.column,
                    // A file the parser gave up on has errors, whatever
                    // they are marked as.
                    severity: if failed || d.severity == ljos_compiler::Severity::Error {
                        Severity::Error
                    } else {
                        Severity::Warning
                    },
                    code: d.code.as_str().to_owned(),
                    message: d.message,
                    fix: None,
                    guide: None,
                })
                .collect()
        })
        .collect()
}

/// What the compiler says of the `.ts` and `.lts` modules at `paths`, as
/// `ljos check` says it: each read with Ljós's syntax compiled away, and
/// each finding at its place in the module as written.
pub(super) fn modules(front: &LjosFrontEnd, paths: &[PathBuf]) -> Vec<Diagnostic> {
    if paths.is_empty() {
        return Vec::new();
    }
    let root = &front.root;
    let Some(mut project) = load(front) else {
        return Vec::new();
    };
    let keys: Vec<(String, &PathBuf)> = paths
        .iter()
        .filter_map(|path| Some((module_key(root, path)?, path)))
        .collect();
    // A module named that the project's walk skips, as one in `build/` or
    // a directory starting with `.`, is checked all the same: it was asked
    // for by name.
    for (key, path) in &keys {
        if project.script(key).is_none()
            && let Ok(text) = std::fs::read_to_string(root.join(path))
        {
            project.add_script(key, text);
        }
    }
    let unverifiable = unverifiable(front, &project);
    let wanted: Vec<String> = keys.iter().map(|(key, _)| key.clone()).collect();
    let mut checked = ljos_compiler::check_modules(&project, &wanted);
    checked.sort_by(|a, b| a.key.cmp(&b.key));
    let mut out = Vec::new();
    for module in checked {
        let Some((_, path)) = keys.iter().find(|(key, _)| *key == module.key) else {
            continue;
        };
        let certain = !unverifiable.contains(&module.key);
        let mut said: Vec<Diagnostic> = module
            .diagnostics
            .into_iter()
            .filter(|d| certain || d.code == ljos_compiler::Code::Syntax)
            .map(|d| Diagnostic {
                file: path.to_string_lossy().into_owned(),
                line: d.span.line,
                column: d.span.column,
                severity: if d.severity == ljos_compiler::Severity::Error {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                code: d.code.as_str().to_owned(),
                message: d.message,
                fix: None,
                guide: None,
            })
            .collect();
        said.sort_by(|a, b| {
            (a.line, a.column, &a.code, &a.message).cmp(&(b.line, b.column, &b.code, &b.message))
        });
        said.dedup();
        out.extend(said);
    }
    out
}

/// A module's key: its path below `root`, with its extension.
fn module_key(root: &Path, path: &Path) -> Option<String> {
    let below = path.strip_prefix(root).ok()?;
    let parts: Vec<_> = below
        .components()
        .map(|c| c.as_os_str().to_str())
        .collect::<Option<_>>()?;
    Some(parts.join("/"))
}

/// The compiler's name of the file at `path`: its path below `root`
/// without `.qml`.
fn key(root: &Path, path: &Path) -> Option<String> {
    let below = path.strip_prefix(root).ok()?.with_extension("");
    let parts: Vec<_> = below
        .components()
        .map(|c| c.as_os_str().to_str())
        .collect::<Option<_>>()?;
    Some(parts.join("/"))
}
