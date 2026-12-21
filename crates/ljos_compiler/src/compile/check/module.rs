//! The TypeScript modules a file imports (docs/DIALECT.md §4.4), read by
//! the checker: what each exports, with its types, for the file that
//! reaches it through its import's name, and the module itself checked by
//! the same rules as any script of Ljós's API, its findings at its own
//! lines.
//!
//! A module is read once, the first time it is reached, in the checker of
//! the file that reaches it, so its types are of the file's own arena.

use std::collections::HashSet;

use ljos_front::{
    TypeOracle,
    names::Target,
    project::{self, Source},
    types::Types,
};
use ljos_syntax::{
    Allocator, GetSpan, Span,
    ast::{LjosDocument, LjosImportSource},
    js::{
        BindingPattern, Class, Declaration, ImportDeclaration, ImportDeclarationSpecifier,
        ImportOrExportKind, Program, PropertyKey, Statement, TSEnumDeclaration,
        TSInterfaceDeclaration, TSNamespaceDeclaration, TSSignature, TSType,
        TSTypeAliasDeclaration, TSTypeName, TSTypeParameter, VariableDeclarationKind,
    },
};

use oxc_ast_visit::{Visit, walk};
use oxc_span::SourceType;

use super::expr::covering;
use super::ty::{Field, Index, IndexKey, Indexed, Keys, Kind, Ty, number_key};
use super::{Binding, Checker};
use crate::{
    CONTEXT_DECLARATIONS, Code, Project,
    script::module::{self as erase, Fault},
};

/// A module a file reaches, parsed.
pub(in crate::compile) struct Module<'a> {
    pub(super) key: String,
    /// The text the checker reads: an `.lts` module's with `match` and
    /// `is` lowered.
    pub(super) source: &'a str,
    /// `source`'s offsets to the module's own.
    pub(super) map: ljos_syntax::SpanMap,
    /// The module as written.
    pub(super) original: &'a str,
    pub(super) program: Program<'a>,
    /// What its erasure refuses: what is not only types and does not
    /// erase. A module that does not parse has its syntax error here, alone.
    faults: Vec<Fault>,
    pub(super) broken: bool,
    /// The declarations of a JavaScript file (`calc.d.ts`): types alone,
    /// with nothing that runs.
    declarations: bool,
    /// The type names it declares anywhere in it, collected once: every
    /// type name it writes that the checker has not bound is looked up.
    types: HashSet<&'a str>,
    /// What is found in it before it is read, at `original`'s offsets: a
    /// `.ts` module's `match`, which is the syntax of an `.lts` one.
    pub(super) said: Vec<(Code, String, Span)>,
    /// Whether it runs on a Worker's thread: a module a Worker names, or
    /// one such a module imports (docs/DIALECT.md §4.28).
    pub(super) worker: bool,
    /// The keys of the modules it imports.
    pub(super) reaches: Vec<String>,
}

impl Module<'_> {
    /// Whether it declares a type `name` anywhere in it.
    pub(super) fn declares_type(&self, name: &str) -> bool {
        self.types.contains(name)
    }
}

/// What a module gives its importers: the names it exports, as values and
/// as types, and the names it keeps, each with the word that declares it,
/// for a message that names the fix.
#[derive(Default)]
pub(super) struct Exports<'a> {
    values: Vec<(&'a str, Ty)>,
    types: Vec<(&'a str, Ty)>,
    own: Vec<(&'a str, &'static str)>,
    /// The values an ambient file (the context's declarations) declares,
    /// each with the word that declares it: whether a script may assign it.
    ambient: Vec<(&'a str, &'static str)>,
}

/// How far a module is read.
pub(super) enum Read<'a> {
    Not,
    /// Being read: an import back to it is a cycle, whose names are let by.
    Reading,
    Done(Exports<'a>),
}

/// Where a name is looked for among what a module exports.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Space {
    Value,
    Type,
    /// An import names either.
    Either,
}

fn relative(path: &str) -> bool {
    path.starts_with("./") || path.starts_with("../")
}

/// The key of the module an import at `path`, relative to `directory`,
/// reaches: a TypeScript module, or the declarations of a JavaScript file,
/// whether or not the project has them.
/// The message macro `specifier` of an `@ljos/core` import binds: one the
/// runtime reads as the macro, which keeps its own name
/// (`script::module`'s `core_macros`).
fn core_macro<'a>(specifier: &ImportDeclarationSpecifier<'a>) -> Option<&'a str> {
    match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(it)
            if it.import_kind != ImportOrExportKind::Type
                && it.imported.name() == it.local.name
                && crate::i18n::message::MACROS.contains(&it.local.name.as_str()) =>
        {
            Some(it.local.name.as_str())
        }
        _ => None,
    }
}

fn reached(directory: &str, path: &str) -> Option<String> {
    if !relative(path) {
        return None;
    }
    let key = project::join(directory, path);
    if erase::is_module(path) {
        Some(key)
    } else {
        erase::declarations_of(&key)
    }
}

/// The modules `document`, the file at `key`, reaches: those it imports
/// and those its Workers run, then those they import, each once. A file
/// in Ljós's API, `dialect`, reaches the JavaScript files it imports
/// through their declarations too.
pub(in crate::compile) fn modules<'a, O: TypeOracle>(
    allocator: &'a Allocator,
    project: &'a Project<O>,
    key: &str,
    document: &LjosDocument<'a>,
    dialect: bool,
) -> Vec<Module<'a>> {
    let mut keys: Vec<String> = Vec::new();
    // What the program puts in the root context is in scope in every file
    // of Ljós's API, as the declarations at the project's root say.
    if dialect && project.declaration(CONTEXT_DECLARATIONS).is_some() {
        keys.push(CONTEXT_DECLARATIONS.to_owned());
    }
    // The scripts the file imports, and those they import: a module one
    // of them imports runs as the file does.
    let mut scripts: Vec<String> = Vec::new();
    for import in &document.imports {
        if let LjosImportSource::Path(path) = &import.source
            && project::is_script(path)
        {
            let key = project.front().import_dir(key, path);
            if dialect
                && let Some(declarations) = erase::declarations_of(&key)
                && project.declaration(&declarations).is_some()
                && !keys.contains(&declarations)
            {
                keys.push(declarations);
            }
            let list = if erase::is_module(path) {
                &mut keys
            } else {
                &mut scripts
            };
            if !list.contains(&key) {
                list.push(key);
            }
        }
    }
    // What a Worker runs is read as an imported module is, and marked to
    // run on the worker's thread.
    let mut workers: Vec<String> = Vec::new();
    for (path, _) in super::worker::written_modules(document) {
        let at = project.front().import_dir(key, path);
        if !keys.contains(&at) {
            keys.push(at.clone());
        }
        if !workers.contains(&at) {
            workers.push(at);
        }
    }
    // What the Worker a component used here is built on runs is read for
    // its types, as its own file reads it to run it.
    if dialect {
        let types = Types::new(project.front(), &project.oracle, key);
        for at in super::worker::component_modules(project, &types, document) {
            if !keys.contains(&at) {
                keys.push(at.clone());
            }
            if !workers.contains(&at) {
                workers.push(at);
            }
        }
    }
    let mut next = 0;
    while next < scripts.len() {
        let script = scripts[next].clone();
        next += 1;
        let Some(source) = project.script(&script) else {
            continue;
        };
        let directory = project::directory(&script);
        for path in crate::script::script_imports(source) {
            let key = project::join(directory, path);
            let list = if erase::is_module(path) {
                &mut keys
            } else {
                &mut scripts
            };
            if !list.contains(&key) {
                list.push(key);
            }
        }
    }
    let mut modules: Vec<Module<'a>> = Vec::new();
    let mut next = 0;
    while next < keys.len() {
        let key = keys[next].clone();
        next += 1;
        let declarations = !erase::is_module(&key);
        let source = if declarations {
            project.declaration(&key)
        } else {
            project.script(&key)
        };
        let Some(source) = source else {
            continue;
        };
        let source_type = if declarations {
            SourceType::d_ts()
        } else {
            erase::source_type()
        };
        let mut parsed = oxc_parser::Parser::new(allocator, source, source_type).parse();
        let mut broken = !parsed.diagnostics.is_empty();
        let mut text = source;
        let mut map = ljos_syntax::SpanMap::identity(source.len() as u32);
        let mut said = Vec::new();
        // An `.lts` module is read as the TypeScript its `match` and `is`
        // stand for, and so is a `.ts` module that has them, which is
        // the one finding said of it, so the rest of what it says is
        // found too.
        let desugared = if erase::is_lts(&key) || (broken && !declarations) {
            Some(ljos_syntax::desugar(source))
        } else {
            None
        };
        if let Some(desugared) = desugared
            && desugared.diagnostics.is_empty()
            && (erase::is_lts(&key) || !desugared.uses.is_empty())
        {
            if let Some(&keyword) = desugared.uses.first()
                && !erase::is_lts(&key)
            {
                said.push((
                    Code::TsLtsSyntax,
                    lts_syntax(
                        project,
                        &key,
                        &source[keyword.start as usize..keyword.end as usize],
                    ),
                    keyword,
                ));
            }
            text = allocator.alloc_str(&desugared.text);
            map = desugared.map;
            parsed = oxc_parser::Parser::new(allocator, text, source_type).parse();
            broken = !parsed.diagnostics.is_empty();
        }
        // Stock TypeScript reads an `.lts` module through its declaration,
        // which needs each export's type written (docs/DIALECT.md §4.21).
        if erase::is_lts(&key) && !broken {
            for (span, message) in crate::lts::untyped_exports(source) {
                said.push((Code::LtsExportType, message, span));
            }
        }
        // Declarations run nothing, so there is nothing to erase. The
        // faults of what was read are where it has them, as the
        // checker's own findings are.
        // A broken one says where, as its parser found it: erased as a
        // script it would read as one (`let scale = 1;` runs there), and
        // say nothing.
        let faults = if declarations {
            parsed
                .diagnostics
                .first()
                .map(|error| {
                    let at = error.labels.first().map_or(0, |label| label.offset());
                    Fault {
                        span: Span::new(at, at),
                        message: error.message.to_string(),
                    }
                })
                .into_iter()
                .collect()
        } else if text != source {
            erase::erase_text(&key, text).faults
        } else {
            erase::erase(&key, source).faults
        };
        let directory = project::directory(&key);
        let mut reaches = Vec::new();
        for statement in &parsed.program.body {
            let (path, at) = match statement {
                Statement::ImportDeclaration(import) => {
                    (import.source.value.as_str(), import.source.span)
                }
                Statement::ExportFromDeclaration(export) => {
                    (export.source.value.as_str(), export.source.span)
                }
                _ => continue,
            };
            // A module past the project's directory is never read, so
            // what this one takes from it would go unchecked.
            if let Some(key) = reached(directory, path)
                && crate::compile::outside_project(&key)
                && project.script(&key).is_none()
                && project.declaration(&key).is_none()
            {
                said.push((
                    Code::ScriptUnavailable,
                    format!(
                        "the module \"{path}\" is unavailable: {}",
                        crate::compile::OUTSIDE_PROJECT
                    ),
                    map.span(at),
                ));
            }
            if let Some(key) = reached(directory, path)
                && (erase::is_module(&key) || project.declaration(&key).is_some())
            {
                if !keys.contains(&key) {
                    keys.push(key.clone());
                }
                reaches.push(key);
            }
        }
        let types = declared_types(&parsed.program);
        modules.push(Module {
            key,
            map,
            original: source,
            source: text,
            program: parsed.program,
            faults,
            broken,
            declarations,
            types,
            said,
            worker: false,
            reaches,
        });
    }
    // A module a worker module imports runs on its thread too, whichever
    // other file imports it as well.
    let mut marked: Vec<usize> = modules
        .iter()
        .enumerate()
        .filter(|(_, module)| workers.contains(&module.key))
        .map(|(index, _)| index)
        .collect();
    let mut next = 0;
    while next < marked.len() {
        let at = marked[next];
        next += 1;
        for key in modules[at].reaches.clone() {
            if let Some(found) = modules.iter().position(|module| module.key == key)
                && !marked.contains(&found)
            {
                marked.push(found);
            }
        }
    }
    for index in marked {
        modules[index].worker = true;
    }
    modules
}

/// What is said of the `.ts` module at `key` that has `keyword`, the
/// syntax of an `.lts` one: why it is an error, and the rename that ends
/// it, unless a file is where the rename would put it (`module-clash`).
fn lts_syntax<O: TypeOracle>(project: &Project<O>, key: &str, keyword: &str) -> String {
    let name = key.rsplit('/').next().unwrap_or(key);
    let renamed = erase::lts_name(name);
    let why = format!(
        "`{keyword}` is Ljós syntax, which stock TypeScript tools cannot read in a `.ts` file"
    );
    if project.script(&erase::lts_name(key)).is_some() {
        format!("{why}; it would be renamed to `{renamed}`, but `{renamed}` is in the way")
    } else {
        format!("{why}; rename `{name}` to `{renamed}`")
    }
}

/// The words for a list: "`a`", "`a` and `b`", "`a`, `b` and `c`".
pub(super) fn listed(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

impl<'c, 't, 'a, 'p, O: TypeOracle> Checker<'c, 't, 'a, 'p, O> {
    /// The module at `key`, read: None when the file reaches no module
    /// there, or it is being read.
    pub(super) fn module_at(&mut self, key: &str) -> Option<usize> {
        let index = self.modules.iter().position(|m| m.key == key)?;
        if matches!(self.read[index], Read::Not) {
            self.read_module(index);
        }
        matches!(self.read[index], Read::Done(_)).then_some(index)
    }

    /// The type of the module at `index` as a value: what `import * as`
    /// and a file's `import "x.ts" as` name.
    pub(super) fn module_value(&mut self, index: usize) -> Ty {
        let key = self.modules[index].key.as_str();
        self.arena.intern(Kind::Module(key.into()))
    }

    /// The module whose value `ty` is.
    pub(super) fn module_of(&self, ty: Ty) -> Option<usize> {
        match self.arena.kind(ty) {
            Kind::Module(key) => self.modules.iter().position(|m| *m.key == **key),
            _ => None,
        }
    }

    /// The module a QML import of the file names `as` `name`, at `at`.
    pub(super) fn imported_module(&mut self, name: &str, at: u32) -> Option<usize> {
        if self.module.is_some() {
            return None;
        }
        let Some(Target::Namespace(Source::Path(path))) = self.c.lookup(name, at)?.target else {
            return None;
        };
        self.script_module(&path)
    }

    /// The module the script the file imports as `path` is read as: the
    /// module itself, or the declarations beside a JavaScript file.
    pub(super) fn script_module(&mut self, path: &str) -> Option<usize> {
        let key = self.c.project.front().import_dir(self.c.key, path);
        if erase::is_module(path) {
            self.module_at(&key)
        } else {
            self.module_at(&erase::declarations_of(&key)?)
        }
    }

    /// The script and the name in it that the `.ljos` file imports by name
    /// as `local` (`import { type Filter } from "./logic.lts"`), if it does.
    pub(super) fn named_import(&self, local: &str) -> Option<(String, String)> {
        if self.module.is_some() {
            return None;
        }
        let front = self.c.project.front();
        let (import, name) = front.summary(self.c.key)?.named(local)?;
        let script = matches!(
            ljos_front::imports::resolve(front, self.c.key, &import.specifier),
            ljos_front::imports::Resolved::Script(_)
        );
        script.then(|| (import.specifier.clone(), name.imported.clone()))
    }

    /// The JavaScript file at `key` as a value: the module its
    /// declarations are, or, with none beside it, a value whose members
    /// are each `ts-boundary`.
    pub(super) fn javascript_value(&mut self, key: &str) -> Ty {
        let Some(declarations) = erase::declarations_of(key) else {
            return Ty::ERROR;
        };
        if !self.reaches(&declarations) {
            return self.arena.intern(Kind::Script(key.into()));
        }
        match self.module_at(&declarations) {
            Some(index) => self.module_value(index),
            // DECISION: declarations being read, reached again through a
            // cycle, are let by, as a module is.
            None => Ty::ERROR,
        }
    }

    /// What the `.ljos` file reads as `name` of `import { name } from
    /// specifier`, written at `span`: what the module exports as `name`.
    /// A JavaScript file with no declarations beside it gives `ts-boundary`,
    /// as `Util.add` of `import * as Util` does, and a name the module does
    /// not export is said.
    pub(super) fn imported_value(&mut self, specifier: &str, name: &str, span: Span) -> Ty {
        if !erase::is_module(specifier) {
            let key = self.c.project.front().import_dir(self.c.key, specifier);
            let declared = erase::declarations_of(&key).is_some_and(|d| self.reaches(&d));
            if !declared {
                self.boundary(&key, name, span);
                return Ty::ERROR;
            }
        }
        // DECISION: a module that is not there, or one being read, is let
        // by here, as a namespace's is.
        let Some(index) = self.script_module(specifier) else {
            return Ty::ERROR;
        };
        match self.exported(index, name).0 {
            Some(ty) => ty,
            None => {
                self.not_exported(index, name, Space::Value, span);
                Ty::ERROR
            }
        }
    }

    /// Whether `name` is the namespace of the file's `import type * as`,
    /// which is no value.
    pub(super) fn type_only_namespace(&self, name: &str) -> bool {
        if self.module.is_some() {
            return false;
        }
        self.c
            .project
            .front()
            .summary(self.c.key)
            .is_some_and(|summary| {
                summary
                    .module_imports
                    .iter()
                    .any(|import| import.type_only && import.namespace.as_deref() == Some(name))
            })
    }

    /// What the program puts in the root context as `name`, as the
    /// project's [`CONTEXT_DECLARATIONS`] declare it.
    pub(super) fn context_value(&mut self, name: &str) -> Option<Ty> {
        let index = self.module_at(CONTEXT_DECLARATIONS)?;
        self.exported(index, name).0
    }

    /// The word the project's [`CONTEXT_DECLARATIONS`] declare the root
    /// context's `name` with: `const`, `let`, `var` or `function`.
    pub(super) fn context_word(&mut self, name: &str) -> Option<&'static str> {
        let index = self.module_at(CONTEXT_DECLARATIONS)?;
        let Read::Done(exports) = &self.read[index] else {
            return None;
        };
        exports
            .ambient
            .iter()
            .find(|(own, _)| *own == name)
            .map(|(_, word)| *word)
    }

    /// Whether the file reaches a module at `key`.
    fn reaches(&self, key: &str) -> bool {
        self.modules.iter().any(|m| m.key == key)
    }

    /// Reports `name`, read off the JavaScript file at `key`, which has no
    /// declarations, at `span`.
    pub(super) fn boundary(&mut self, key: &str, name: &str, span: Span) {
        let name = [format!("`{name}`")];
        self.boundary_of(key, &name, &name, span);
    }

    /// Reports what a declaration reads off the JavaScript file at `key`,
    /// which has no declarations, once at `span`: `read` is each name it
    /// reads, `declaring` what the declarations beside the file would have
    /// to say for it, each written out. tsc says such a file once per
    /// import or re-export, however many names it picks (TS7016), so every
    /// name is said there, not only the first.
    fn boundary_of(&mut self, key: &str, read: &[String], declaring: &[String], span: Span) {
        let declarations = erase::declarations_of(key).unwrap_or_default();
        let declarations = declarations.rsplit('/').next().unwrap_or_default();
        let what = match read {
            [] => format!("{key} has"),
            [_] => format!("{} of {key} has", listed(read)),
            _ => format!("{} of {key} have", listed(read)),
        };
        let declaring = if declaring.is_empty() {
            "what it exports".to_string()
        } else {
            listed(declaring)
        };
        self.report(
            Code::TsBoundary,
            format!(
                "{what} no type: {key} has no declarations; write {declarations} beside it, \
                 declaring {declaring} (and what has no fixed shape as `unknown`, for a decoder \
                 to narrow)"
            ),
            span,
        );
    }

    /// The module a name of the script names: a module's `import * as`,
    /// or a file's `import "x.ts" as`.
    pub(super) fn named_module(&mut self, name: &str, at: u32) -> Option<usize> {
        if let Some(local) = self.local(name) {
            return self.module_of(local.ty);
        }
        self.imported_module(name, at)
    }

    /// What the module at `index` exports as `name`: its value and its
    /// type.
    pub(super) fn exported(&self, index: usize, name: &str) -> (Option<Ty>, Option<Ty>) {
        let Read::Done(exports) = &self.read[index] else {
            return (None, None);
        };
        let find = |list: &[(&str, Ty)]| list.iter().find(|(n, _)| *n == name).map(|(_, ty)| *ty);
        (find(&exports.values), find(&exports.types))
    }

    /// The type the module at `index` exports as `name`, written at
    /// `span`: an error, reported, when it exports none.
    pub(super) fn exported_type(&mut self, index: usize, name: &str, span: Span) -> Ty {
        if let Some(ty) = self.exported(index, name).1 {
            return ty;
        }
        self.not_exported(index, name, Space::Type, span);
        Ty::ERROR
    }

    /// The type a declaration of the file writes as `parts`, at `span`,
    /// when its first part names a module the file imports
    /// (`property Logic.Row picked`).
    pub(super) fn module_type(&mut self, parts: &[&str], span: Span) -> Option<Ty> {
        let (index, name, at) = match parts {
            [namespace, name] => (
                self.imported_module(namespace, span.start)?,
                (*name).to_string(),
                Span::new(span.end - name.len() as u32, span.end),
            ),
            // `property Filter working` of `import { type Filter } from`.
            [local] => {
                let (specifier, name) = self.named_import(local)?;
                (self.script_module(&specifier)?, name, span)
            }
            _ => return None,
        };
        Some(self.exported_type(index, &name, at))
    }

    /// Reports `name`, written at `span`, as one the module at `index`
    /// does not export in `space`.
    pub(super) fn not_exported(&mut self, index: usize, name: &str, space: Space, span: Span) {
        let Read::Done(exports) = &self.read[index] else {
            return;
        };
        let key = &self.modules[index].key;
        let own = exports.own.iter().find(|(own, word)| {
            *own == name && (space == Space::Either || (space == Space::Type) == is_type_word(word))
        });
        let fix = match own {
            Some((_, word)) => format!("export it there (`export {word} {name}`)"),
            None => {
                let mut names: Vec<String> = Vec::new();
                if space != Space::Type {
                    names.extend(exports.values.iter().map(|(n, _)| format!("`{n}`")));
                }
                if space != Space::Value {
                    names.extend(exports.types.iter().map(|(n, _)| format!("`{n}`")));
                }
                names.dedup();
                match (space, names.is_empty()) {
                    (_, true) => "it exports nothing of the kind".to_string(),
                    (Space::Type, false) => format!("it exports the types {}", listed(&names)),
                    _ => format!("it exports {}", listed(&names)),
                }
            }
        };
        let (what, code) = match space {
            Space::Type => ("a type", Code::UnknownType),
            _ => ("", Code::UnknownMember),
        };
        let message = if what.is_empty() {
            format!("`{name}` is not exported by {key}: {fix}")
        } else {
            format!("`{name}` is not {what} {key} exports: {fix}")
        };
        self.report(code, message, span);
    }

    /// Reads the module at `index`: checks it, with its findings at its
    /// own lines, and keeps what it exports.
    fn read_module(&mut self, index: usize) {
        let modules = self.modules;
        let module = &modules[index];
        self.read[index] = Read::Reading;
        // The module is walked as a script of its own: nothing of the place
        // it was reached from holds in it.
        let source = std::mem::replace(&mut self.source, module.source);
        let map = std::mem::replace(&mut self.map, &module.map);
        let original = std::mem::replace(&mut self.original, module.original);
        let this = self.this.take();
        let reading = self.module.replace(index);
        let quiet = std::mem::take(&mut self.quiet);
        let locals = std::mem::take(&mut self.locals);
        let facts = std::mem::take(&mut self.facts);
        let floor = std::mem::take(&mut self.floor);
        let assigned = std::mem::take(&mut self.assigned);
        let fns = std::mem::take(&mut self.fns);
        let fresh = std::mem::take(&mut self.fresh);
        let nested = std::mem::take(&mut self.nested);
        let indexed = self.indexed.take();
        let code = if module.broken {
            Code::Syntax
        } else {
            Code::TsForbidden
        };
        for fault in &module.faults {
            self.report(code, fault.message.clone(), fault.span);
        }
        let exports = if module.broken {
            Exports::default()
        } else {
            self.module_body(module)
        };
        self.source = source;
        self.map = map;
        self.original = original;
        self.this = this;
        self.module = reading;
        self.quiet = quiet;
        self.locals = locals;
        self.facts = facts;
        self.floor = floor;
        self.assigned = assigned;
        self.fns = fns;
        self.fresh = fresh;
        self.nested = nested;
        self.indexed = indexed;
        self.read[index] = Read::Done(exports);
    }

    /// Reports a worker module's import of a JavaScript file. One is
    /// shipped as a script of the file's thread, which the worker's does
    /// not call as it is called there, and the checker does not read it
    /// for what that thread lacks.
    fn worker_javascript(&mut self, path: &str, span: Span) {
        if relative(path) && erase::is_javascript(path) {
            self.report(
                Code::WorkerScope,
                format!("a worker module imports only `.lts` and `.ts` modules, and \"{path}\" is JavaScript: write it as a module beside this one"),
                span,
            );
        }
    }

    fn module_body(&mut self, module: &'c Module<'a>) -> Exports<'a> {
        let directory = project::directory(&module.key);
        let body = &module.program.body;
        for statement in body {
            // A value re-exported from JavaScript is imported all the
            // same: the erased module ships the file with it.
            if let Statement::ExportFromDeclaration(export) = statement
                && module.worker
                && export.export_kind != ImportOrExportKind::Type
                && export
                    .specifiers
                    .iter()
                    .any(|s| s.export_kind != ImportOrExportKind::Type)
            {
                self.worker_javascript(export.source.value.as_str(), export.source.span);
            }
            if let Statement::ImportDeclaration(import) = statement {
                let path = import.source.value.as_str();
                // What `@ljos/core` gives is the file's thread's: the
                // runtime holds it there only (docs/DIALECT.md §4.28).
                if module.worker && path == erase::CORE_MODULE && imports_values(import) {
                    self.report(
                        Code::WorkerScope,
                        "a worker module runs on a thread of its own, without what `@ljos/core` gives; pass what it needs in the message".to_string(),
                        import.span,
                    );
                }
                if module.worker {
                    self.worker_javascript(path, import.source.span);
                }
                let reached = reached(directory, path);
                if let Some(script) = self.bare_javascript(directory, path, reached.as_deref()) {
                    // `import "./x.js"` reads nothing off the file, and
                    // tsc says nothing of it; `import {} from` it does.
                    if let Some(specifiers) = &import.specifiers {
                        self.import_bare(specifiers, &script, import.source.span);
                    }
                    continue;
                }
                let from = reached.and_then(|key| self.module_at(&key));
                let types_only = import.import_kind == ImportOrExportKind::Type;
                for specifier in import.specifiers.iter().flatten() {
                    self.import_specifier(specifier, from, types_only);
                    if path == erase::CORE_MODULE
                        && !types_only
                        && let Some(name) = core_macro(specifier)
                        && let Some(local) = self.local(name)
                    {
                        self.core_macros.push(local.id);
                    }
                }
            }
        }
        let declarations: Vec<&Declaration<'a>> = body
            .iter()
            .filter(|statement| {
                !matches!(statement, Statement::VariableDeclaration(d) if self.declared_by_is(d))
            })
            .filter_map(|statement| match statement {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                other => other.as_declaration(),
            })
            .collect();
        let ahead = bases_first(declarations);
        let mut pending = Vec::new();
        let from = self.locals.len();
        self.bind_values_ahead(&ahead);
        for &declaration in &ahead {
            if !is_value(declaration) && self.bind_ahead_reading(declaration) {
                pending.push(declaration);
            }
            if module.declarations {
                self.bind_declared(declaration);
            }
        }
        // What an `is` at the top declares is the module's, beside what it
        // imports and declares.
        self.is_declared_twice(body, 0, None);
        // Declarations run nothing: what they say is bound above.
        if module.declarations {
            return self.exports(module);
        }
        let mut circular = Vec::new();
        for found in super::cycle::circular(&module.program) {
            circular.extend(found.function);
            let message = match found.said {
                super::cycle::Circular::Function(name) => format!(
                    "`{name}` has no return type, and what it returns depends on itself: write its return type"
                ),
                super::cycle::Circular::Variable(name) => format!(
                    "`{name}` has no type, and its value depends on itself: write its type"
                ),
                // The arrow a `match` is lowered to is the compiler's: the
                // function it is in is said.
                super::cycle::Circular::Anonymous if self.desugared(found.at.start) => continue,
                super::cycle::Circular::Anonymous => {
                    "this function has no return type, and what it returns depends on itself: write its return type".to_string()
                }
            };
            self.report(Code::TsNoAny, message, found.at);
        }
        let outer = std::mem::replace(&mut self.circular, circular);
        self.walk_scope(body, from, |checker, statement| {
            match statement {
                Statement::ExportDeclaration(export) => {
                    checker.walk_declaration(&export.declaration);
                }
                Statement::ImportDeclaration(_)
                | Statement::ExportNamedDeclaration(_)
                | Statement::ExportFromDeclaration(_)
                | Statement::ExportAllDeclaration(_)
                | Statement::ExportDefaultDeclaration(_)
                | Statement::TSExportAssignment(_)
                | Statement::TSNamespaceExportDeclaration(_) => {}
                other => {
                    checker.statement(other);
                }
            }
            let binds = match statement {
                Statement::ExportDeclaration(export) => {
                    matches!(export.declaration, Declaration::VariableDeclaration(_))
                }
                other => matches!(other, Statement::VariableDeclaration(_)),
            };
            if binds {
                checker.rebind_ahead(&mut pending, &ahead);
            }
            true
        });
        self.circular = outer;
        self.exports(module)
    }

    fn import_specifier(
        &mut self,
        specifier: &ImportDeclarationSpecifier<'a>,
        from: Option<usize>,
        types_only: bool,
    ) {
        match specifier {
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(it) => {
                let ty = from.map_or(Ty::ERROR, |index| self.module_value(index));
                self.bind(it.local.name.as_str(), ty, Binding::Import);
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(it) => {
                self.bind(it.local.name.as_str(), Ty::ERROR, Binding::Import);
            }
            ImportDeclarationSpecifier::ImportSpecifier(it) => {
                let local = it.local.name.as_str();
                let Some(from) = from else {
                    self.bind(local, Ty::ERROR, Binding::Import);
                    return;
                };
                let imported = it.imported.name();
                let (value, ty) = self.exported(from, imported.as_str());
                if value.is_none() && ty.is_none() {
                    self.not_exported(from, imported.as_str(), Space::Either, it.imported.span());
                }
                if let Some(ty) = ty {
                    self.bind(local, ty, Binding::Type);
                }
                if !types_only && it.import_kind != ImportOrExportKind::Type {
                    self.bind(local, value.unwrap_or(Ty::ERROR), Binding::Import);
                }
            }
        }
    }

    /// The key of the JavaScript file a module's import at `path` names,
    /// when the file reaches no declarations of it: `reached` is where
    /// they would be.
    fn bare_javascript(
        &self,
        directory: &str,
        path: &str,
        reached: Option<&str>,
    ) -> Option<String> {
        if !relative(path)
            || !erase::is_javascript(path)
            || reached.is_some_and(|k| self.reaches(k))
        {
            return None;
        }
        Some(project::join(directory, path))
    }

    /// Binds what a module imports from the JavaScript file `script`, which
    /// has no declarations, each name as nothing known, and says the
    /// import once at `from`, the file named, where tsc says a file
    /// without declarations is: a namespace too, which is said there and
    /// not again at each member read of it.
    fn import_bare(
        &mut self,
        specifiers: &[ImportDeclarationSpecifier<'a>],
        script: &str,
        from: Span,
    ) {
        let mut read = Vec::new();
        let mut declaring = Vec::new();
        for specifier in specifiers {
            match specifier {
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(it) => {
                    read.push(format!("`{}`", it.local.name));
                    declaring.push(format!("what `{}` reads", it.local.name));
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {
                    read.push("`default`".to_string());
                    declaring.push("`default`".to_string());
                }
                ImportDeclarationSpecifier::ImportSpecifier(it) => {
                    let name = format!("`{}`", it.imported.name());
                    declaring.push(name.clone());
                    read.push(name);
                }
            }
            self.bind(specifier.local().name.as_str(), Ty::ERROR, Binding::Import);
        }
        self.boundary_of(script, &read, &declaring, from);
    }

    /// Binds what a declaration of a JavaScript file's declarations says
    /// is there: a `const` or `let` of the type written. What it leaves
    /// untyped is `any` to TypeScript, so it is `ts-no-any` here.
    fn bind_declared(&mut self, declaration: &Declaration<'a>) {
        match declaration {
            Declaration::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                        continue;
                    };
                    let ty = match &declarator.type_annotation {
                        Some(annotation) => self.annot(&annotation.type_annotation),
                        None => {
                            self.untyped(id.name.as_str(), "write its type", id.span);
                            Ty::ERROR
                        }
                    };
                    self.bind(id.name.as_str(), ty, Binding::Const);
                }
            }
            Declaration::FunctionDeclaration(function) => {
                for param in &function.params.items {
                    if param.type_annotation.is_none() {
                        let name = param.pattern.span();
                        let text = self.text(name).to_string();
                        self.untyped(&text, "write its type", name);
                    }
                }
                if function.return_type.is_none()
                    && let Some(id) = &function.id
                {
                    self.untyped(id.name.as_str(), "write the type it returns", id.span);
                }
            }
            _ => {}
        }
    }

    /// Binds each `let` and `const` of `ahead` as not yet a value, before
    /// any of its types: a type may read `typeof` one written after it,
    /// as tsc reads `interface I { v: typeof n }` before `const n = 1`.
    pub(super) fn bind_values_ahead(&mut self, ahead: &[&Declaration<'a>]) {
        for &declaration in ahead {
            if is_value(declaration) {
                self.bind_ahead(declaration);
            }
        }
    }

    /// `bind_ahead`, true where it is a type that reads `typeof` a `let`
    /// or `const` not yet bound, which is bound again once that is
    /// (`rebind_ahead`): tsc reads `type T = typeof value` as `value`'s
    /// type wherever `value` is declared in the scope.
    pub(super) fn bind_ahead_reading(&mut self, declaration: &Declaration<'a>) -> bool {
        let before = std::mem::replace(&mut self.dead_query, false);
        self.bind_ahead(declaration);
        let reads = std::mem::replace(&mut self.dead_query, before);
        reads && is_type(declaration)
    }

    /// Binds again each type of `pending` (`bind_ahead_reading`), now that
    /// a `let` or `const` has been bound. Where one of them reads it now,
    /// each type of `ahead` (the scope's, bases first) is bound again too,
    /// so that one naming it (`type Rows = T[]`) is what it is now. Those
    /// that still read one not yet bound stay. What a type says once it
    /// reads the value is said (tsc's TS2411 for `{ v: typeof n; [k:
    /// string]: string }`), but not again what it said when first bound.
    pub(super) fn rebind_ahead<'b>(
        &mut self,
        pending: &mut Vec<&'b Declaration<'a>>,
        ahead: &[&'b Declaration<'a>],
    ) {
        if pending.is_empty() {
            return;
        }
        let said = (self.found.len(), self.module_found.len());
        let before = pending.len();
        pending.retain(|declaration| self.bind_ahead_reading(declaration));
        if pending.len() < before {
            pending.clear();
            for declaration in ahead {
                if is_type(declaration) && self.bind_ahead_reading(declaration) {
                    pending.push(declaration);
                }
            }
        }
        self.said_once(said);
    }

    /// Drops what was reported since `said` (the lengths of `found` and
    /// `module_found` then) that repeats a report from before it.
    fn said_once(&mut self, (found, module_found): (usize, usize)) {
        once_since(&mut self.found, found);
        once_since(&mut self.module_found, module_found);
    }

    /// Binds what `declaration` declares before it runs, as a block does:
    /// a function by its signature, a type by what it names, a `let` or
    /// `const` as not yet a value.
    pub(super) fn bind_ahead(&mut self, declaration: &Declaration<'a>) {
        match declaration {
            Declaration::VariableDeclaration(declaration)
                if declaration.kind != VariableDeclarationKind::Var =>
            {
                for declarator in &declaration.declarations {
                    self.bind_dead(&declarator.id);
                }
            }
            Declaration::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    let ty = self.signature(
                        function.type_parameters.as_deref(),
                        &function.params,
                        function.return_type.as_deref(),
                    );
                    self.bind(id.name.as_str(), ty, Binding::Function);
                }
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                let locals = self.locals.len();
                let (params, defaults) = self.declared_generics(alias.type_parameters.as_deref());
                let ty = self.annot(&alias.type_annotation);
                self.locals.truncate(locals);
                self.arena.generic_alias(ty, params, defaults);
                self.bind(alias.id.name.as_str(), ty, Binding::Type);
            }
            Declaration::TSInterfaceDeclaration(interface) => {
                let locals = self.locals.len();
                let (params, defaults) =
                    self.declared_generics(interface.type_parameters.as_deref());
                let own = self.record(&interface.body.body);
                let ty = self.extended(own, interface);
                self.locals.truncate(locals);
                let name = interface.id.name.as_str();
                let ty = self.arena.generic_interface(ty, name, params, defaults);
                self.bind(name, ty, Binding::Type);
            }
            _ => {}
        }
    }

    /// The members of an interface whose own are `own`: those of each
    /// interface it `extends`, and its own, which take the place of one of
    /// the same name. A base is read as declared, wherever in the scope it
    /// is: `bases_first` binds it before what extends it.
    fn extended(&mut self, own: Ty, interface: &TSInterfaceDeclaration<'a>) -> Ty {
        let extends = &interface.extends;
        if extends.is_empty() {
            return own;
        }
        let Some(own) = self.arena.indexed(own) else {
            return own;
        };
        let mut members = own.clone();
        let mut fields: Vec<Field> = Vec::new();
        let mut bases = Vec::new();
        let mut base_types = Vec::new();
        for heritage in extends {
            let arguments: &[TSType<'a>] = match &heritage.type_arguments {
                Some(arguments) => &arguments.params,
                None => &[],
            };
            let base = self.reference(&heritage.type_name, arguments);
            // DECISION: a base whose members the checker does not list
            // (a name it does not know, #969, or a class of the web) gives
            // nothing, and the interface's own members are still held to,
            // as before bases were read. A member only such a base has is
            // then said to be missing where it is read, as it was.
            let Some(inherited) = self.arena.indexed(base) else {
                continue;
            };
            for field in &inherited.fields {
                if !fields.iter().any(|f| f.same_key(field)) {
                    fields.push(field.clone());
                }
            }
            members.inherit(&inherited);
            bases.push(inherited);
            base_types.push(base);
        }
        fields.retain(|field| !own.fields.iter().any(|f| f.same_key(field)));
        fields.extend(own.fields.iter().cloned());
        members.fields = fields.into_boxed_slice();
        if !self.heritage_fit(&members, &own, (&base_types, &bases), interface) {
            return self.arena.object(members);
        }
        self.inherited_fit(&members, &own, &bases, interface);
        self.inherited_index_fit(&members, &own, &bases, interface);
        self.base_index_fit(&members, &bases, &base_types, interface);
        self.arena.object(members)
    }

    /// tsc's TS2430 of an index signature: the interface `members` is held
    /// to each base it extends, so what it reads by a key of each index
    /// signature of a base fits that signature, read as `pattern_indexes`
    /// and `indexes_of` read a key, all at once where it reads more than
    /// one. That signature is its own or another base's: one base that has
    /// both of a pair is where `inherited_index_fit` leaves the pair to
    /// this. Said at its name, once for each base, as tsc says it.
    fn base_index_fit(
        &mut self,
        members: &Indexed,
        bases: &[Indexed],
        named: &[Ty],
        interface: &TSInterfaceDeclaration<'a>,
    ) {
        for (base, &ty) in bases.iter().zip(named) {
            for (keys, index) in base.keyed_indexes() {
                let read: Vec<Index> = match keys {
                    Keys::String => members.string.into_iter().collect(),
                    Keys::Number => members.number.or(members.string).into_iter().collect(),
                    Keys::Symbol => members.symbol.into_iter().collect(),
                    Keys::Pattern(pattern) => members.pattern_indexes(pattern),
                };
                let Some(first) = read.first().copied() else {
                    continue;
                };
                // The interface reads a key of `keys` as every index that
                // covers it gives at once: their intersection, which fits
                // where all of it goes into the base's.
                let values: Vec<Ty> = read.iter().map(|own| own.value).collect();
                if self.all_take(index.value, &values, true, &mut Vec::new()) {
                    continue;
                }
                // What it reads is named as tsc names it: the intersection
                // where more than one object type is in it at once.
                let (want, got) = match self.intersection(&values).as_slice() {
                    [term] if term.len() > 1 => {
                        let parts: Vec<String> = term
                            .iter()
                            .map(|&part| self.arena.display(part, &|o| self.obj_name(o)))
                            .collect();
                        (self.word(index.value), format!("`{}`", parts.join(" & ")))
                    }
                    _ => {
                        let want = self.word(index.value);
                        self.told_apart(index.value, want, first.value)
                    }
                };
                let (key, name, base) = (keys.name(), interface.id.name.as_str(), self.word(ty));
                self.report(
                    Code::TsAssignType,
                    format!(
                        "a {key} key of `{name}` is {got}, and every {key} key of {base}, which it extends, is {want}"
                    ),
                    interface.id.span,
                );
                break;
            }
        }
    }

    /// tsc's TS2411 where a base is in it: each member of the interface
    /// `members` is held to each index signature that covers it, where one
    /// of the two is inherited. Said at its own member, else at its own
    /// index signature, else at its name, unless one base has both and has
    /// said so already. Both its own `record` said.
    fn inherited_fit(
        &mut self,
        members: &Indexed,
        own: &Indexed,
        bases: &[Indexed],
        interface: &TSInterfaceDeclaration<'a>,
    ) {
        for field in &members.fields {
            let local = own.fields.iter().any(|f| f.same_key(field));
            let owned = covering(own, field);
            let found: Vec<(String, Index)> = covering(members, field)
                .into_iter()
                .filter(|(key, _)| !(local && owned.iter().any(|(own, _)| own == key)))
                .collect();
            let Some((key, _)) = found
                .iter()
                .find(|(_, index)| !self.takes(index.value, field.ty))
                .cloned()
            else {
                continue;
            };
            let said = bases.iter().any(|base| {
                base.fields.iter().any(|f| f.same_key(field))
                    && covering(base, field).iter().any(|(at, _)| *at == key)
            });
            let span = if local {
                self.member_span(&interface.body.body, field)
            } else if owned.iter().any(|(own, _)| *own == key) {
                self.index_span(&interface.body.body, &key)
            } else if said {
                continue;
            } else {
                Some(interface.id.span)
            };
            let Some(message) = self.misfit(field, found) else {
                continue;
            };
            self.report(
                Code::TsAssignType,
                message,
                span.unwrap_or(interface.id.span),
            );
        }
    }

    /// tsc's TS2413 where a base is in it: each index signature of the
    /// interface `members` is held to each wider one, where one of the two
    /// is inherited. Said where `inherited_fit` says a member's, with the
    /// narrower signature in the member's place.
    fn inherited_index_fit(
        &mut self,
        members: &Indexed,
        own: &Indexed,
        bases: &[Indexed],
        interface: &TSInterfaceDeclaration<'a>,
    ) {
        let keyed = members.keyed_indexes();
        let owned: Vec<Keys<'_>> = own.keyed_indexes().into_iter().map(|(k, _)| k).collect();
        for (narrow, narrow_index) in &keyed {
            // The nearest wider one first, as `index_members_fit` says it,
            // and one finding at a place: each wider one written in this
            // interface is a place of its own.
            let mut said: Vec<Span> = Vec::new();
            for (wide, wide_index) in keyed.iter().rev() {
                if !wide.holds(narrow) {
                    continue;
                }
                let (own_narrow, own_wide) = (owned.contains(narrow), owned.contains(wide));
                if own_narrow && own_wide {
                    continue;
                }
                let span = if own_narrow {
                    self.index_span(&interface.body.body, &narrow.name())
                } else if own_wide {
                    self.index_span(&interface.body.body, &wide.name())
                } else if bases.iter().any(|base| {
                    // tsc's rule, not a claim that the pair is that base's:
                    // tsc says no TS2413 here even where the two signatures
                    // come from two other bases and do not fit each other.
                    // Its TS2430 (`base_index_fit`) then holds each base's
                    // signatures alone, and nothing holds the pair.
                    let theirs: Vec<Keys<'_>> =
                        base.keyed_indexes().into_iter().map(|(k, _)| k).collect();
                    theirs.contains(narrow) && theirs.contains(wide)
                }) {
                    continue;
                } else {
                    Some(interface.id.span)
                };
                let span = span.unwrap_or(interface.id.span);
                if said.contains(&span) {
                    continue;
                }
                let Some(message) = self.index_misfit((narrow, *narrow_index), (wide, *wide_index))
                else {
                    continue;
                };
                said.push(span);
                self.report(Code::TsAssignType, message, span);
            }
        }
    }

    /// Where the interface body `body` writes the member `field`: by its
    /// name, or, for a member keyed by a well-known symbol, by that symbol,
    /// never by a name spelled as it is.
    fn member_span(&self, body: &[TSSignature<'a>], field: &Field) -> Option<Span> {
        body.iter().find_map(|member| {
            let (key, span) = match member {
                TSSignature::TSPropertySignature(property) => (&property.key, property.span),
                TSSignature::TSMethodSignature(method) => (&method.key, method.span),
                _ => return None,
            };
            if field.symbol {
                return (self.symbol_key(key) == Some(&*field.name)).then_some(span);
            }
            let name = match key {
                PropertyKey::StaticIdentifier(id) => id.name.to_string(),
                PropertyKey::StringLiteral(s) => s.value.to_string(),
                PropertyKey::NumericLiteral(n) => number_key(n.value),
                _ => return None,
            };
            (*name == *field.name).then_some(span)
        })
    }

    /// Where the interface body `body` writes the index signature whose
    /// key is said as `key` (`string`, `` `data-${string}` ``), by the keys
    /// it reads as: an alias or a union of keys is the signature of each.
    fn index_span(&mut self, body: &[TSSignature<'a>], key: &str) -> Option<Span> {
        body.iter().find_map(|member| {
            let TSSignature::TSIndexSignature(index) = member else {
                return None;
            };
            let written = &index.parameter.type_annotation.type_annotation;
            let mut keys = Vec::new();
            // Read once more only to be named, so said nothing of again.
            self.quiet += 1;
            let typed = self.index_keys(written, &mut keys);
            self.quiet -= 1;
            let named = keys.iter().any(|keys| {
                let name = match keys {
                    IndexKey::String => Keys::String.name(),
                    IndexKey::Number => Keys::Number.name(),
                    IndexKey::Symbol => Keys::Symbol.name(),
                    IndexKey::Pattern(pattern) => Keys::Pattern(pattern).name(),
                    IndexKey::Literal(_) | IndexKey::Numeral(_) => return false,
                };
                name == key
            });
            (named || (!typed && self.text(written.span()) == key)).then_some(index.span)
        })
    }

    /// Walks what an `export` declares. What does not erase is the
    /// erasure's fault, said already.
    fn walk_declaration(&mut self, declaration: &Declaration<'a>) {
        match declaration {
            Declaration::VariableDeclaration(declaration) => self.declaration(declaration),
            Declaration::FunctionDeclaration(function) => {
                self.nested += 1;
                self.function(function, None);
                self.nested -= 1;
            }
            Declaration::ClassDeclaration(class) => {
                let start = class.span.start;
                self.forbidden(
                    "class",
                    "write a function, or a component",
                    Span::new(start, start + 5),
                );
            }
            _ => {}
        }
    }

    /// What the module, its body walked, exports.
    fn exports(&mut self, module: &'c Module<'a>) -> Exports<'a> {
        let directory = project::directory(&module.key);
        let mut exports = Exports::default();
        for statement in &module.program.body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    for (name, word) in declared(&export.declaration) {
                        self.export_local(&mut exports, name, name, !is_type_word(word));
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        let values = export.export_kind != ImportOrExportKind::Type
                            && specifier.export_kind != ImportOrExportKind::Type;
                        let local = specifier.local.name().as_str();
                        let exported = specifier.exported.name().as_str();
                        self.export_local(&mut exports, exported, local, values);
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    let path = export.source.value.as_str();
                    let reached = reached(directory, path);
                    if let Some(script) = self.bare_javascript(directory, path, reached.as_deref())
                    {
                        let read: Vec<String> = export
                            .specifiers
                            .iter()
                            .map(|specifier| format!("`{}`", specifier.local.name()))
                            .collect();
                        self.boundary_of(&script, &read, &read, export.source.span);
                        continue;
                    }
                    let from = reached.and_then(|key| self.module_at(&key));
                    let Some(from) = from else { continue };
                    for specifier in &export.specifiers {
                        let local = specifier.local.name();
                        let exported = specifier.exported.name().as_str();
                        let (value, ty) = self.exported(from, local.as_str());
                        if value.is_none() && ty.is_none() {
                            self.not_exported(
                                from,
                                local.as_str(),
                                Space::Either,
                                specifier.local.span(),
                            );
                        }
                        let values = export.export_kind != ImportOrExportKind::Type
                            && specifier.export_kind != ImportOrExportKind::Type;
                        if let Some(value) = value.filter(|_| values) {
                            exports.values.push((exported, value));
                        }
                        if let Some(ty) = ty {
                            exports.types.push((exported, ty));
                        }
                    }
                }
                // The context's declarations are ambient, as TypeScript
                // reads a `.d.ts` without an import or export: what it
                // declares is the files'.
                other if module.key == CONTEXT_DECLARATIONS => {
                    if let Some(declaration) = other.as_declaration() {
                        for (name, word) in declared(declaration) {
                            let value = !is_type_word(word);
                            self.export_local(&mut exports, name, name, value);
                            // A type of the name is of the other namespace:
                            // it says nothing of how the value is assigned.
                            if value {
                                exports.ambient.push((name, word));
                            }
                        }
                    }
                }
                other => {
                    if let Some(declaration) = other.as_declaration() {
                        exports.own.extend(declared(declaration));
                    }
                }
            }
        }
        exports
    }

    /// Exports the module's own `local` as `name`: its type if it is one,
    /// and its value if `values` and it is one.
    fn export_local(&self, exports: &mut Exports<'a>, name: &'a str, local: &str, values: bool) {
        if let Some(ty) = self.type_local(local) {
            exports.types.push((name, ty));
        }
        if values && let Some(found) = self.local(local) {
            exports.values.push((name, found.ty));
        }
    }
}

/// Whether the word that declares a name declares a type.
fn is_type_word(word: &str) -> bool {
    matches!(word, "type" | "interface")
}

/// The names `declaration` declares at a module's top, each with the word
/// that declares it.
fn declared<'a>(declaration: &Declaration<'a>) -> Vec<(&'a str, &'static str)> {
    match declaration {
        Declaration::VariableDeclaration(it) => {
            let word = match it.kind {
                VariableDeclarationKind::Const => "const",
                VariableDeclarationKind::Var => "var",
                _ => "let",
            };
            it.declarations
                .iter()
                .flat_map(|d| d.id.get_binding_identifiers())
                .map(|id| (id.name.as_str(), word))
                .collect()
        }
        Declaration::FunctionDeclaration(it) => it
            .id
            .iter()
            .map(|id| (id.name.as_str(), "function"))
            .collect(),
        Declaration::TSTypeAliasDeclaration(it) => vec![(it.id.name.as_str(), "type")],
        Declaration::TSInterfaceDeclaration(it) => vec![(it.id.name.as_str(), "interface")],
        _ => Vec::new(),
    }
}

/// `declarations` in the order they are bound ahead: each in its place,
/// but an interface after the interfaces and type aliases of the same
/// scope it `extends`, so that it reads them as declared whichever comes
/// first in the file. A base moved ahead of its place takes along the
/// interfaces and type aliases written before it that it names, which in
/// its place it read as declared. A cycle, which TypeScript refuses for
/// `extends`, is broken where it closes.
/// Whether `declaration` declares a type: one `bind_ahead` binds again
/// (`Checker::rebind_ahead`).
/// Whether `declaration` declares a `let` or `const`, which
/// `bind_values_ahead` binds.
pub(super) fn is_value(declaration: &Declaration<'_>) -> bool {
    matches!(declaration, Declaration::VariableDeclaration(it) if it.kind != VariableDeclarationKind::Var)
}

fn is_type(declaration: &Declaration<'_>) -> bool {
    matches!(
        declaration,
        Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_)
    )
}

pub(super) fn bases_first<'d, 'a>(
    declarations: Vec<&'d Declaration<'a>>,
) -> Vec<&'d Declaration<'a>> {
    fn named<'a>(declaration: &Declaration<'a>) -> Option<&'a str> {
        match declaration {
            Declaration::TSInterfaceDeclaration(interface) => Some(interface.id.name.as_str()),
            Declaration::TSTypeAliasDeclaration(alias) => Some(alias.id.name.as_str()),
            _ => None,
        }
    }
    fn visit<'d, 'a>(
        at: usize,
        declarations: &[&'d Declaration<'a>],
        seen: &mut [bool],
        order: &mut Vec<&'d Declaration<'a>>,
    ) {
        if seen[at] {
            return;
        }
        seen[at] = true;
        let position = |name: &str| declarations.iter().position(|d| named(d) == Some(name));
        if let Declaration::TSInterfaceDeclaration(interface) = declarations[at] {
            for heritage in &interface.extends {
                let TSTypeName::IdentifierReference(base) = &heritage.type_name else {
                    continue;
                };
                if let Some(base) = position(base.name.as_str()) {
                    visit(base, declarations, seen, order);
                }
            }
        }
        // Only those written before it: one written after was not
        // declared yet in its place either, and following it could turn
        // a cycle of members, which TypeScript allows, the other way.
        let mut names = Names(Vec::new());
        match declarations[at] {
            Declaration::TSInterfaceDeclaration(interface) => {
                names.visit_ts_interface_body(&interface.body);
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                names.visit_ts_type(&alias.type_annotation);
            }
            _ => {}
        }
        for name in names.0 {
            if let Some(earlier) = position(name).filter(|earlier| *earlier < at) {
                visit(earlier, declarations, seen, order);
            }
        }
        order.push(declarations[at]);
    }
    /// The names a declaration's types refer to.
    struct Names<'a>(Vec<&'a str>);
    impl<'a> Visit<'a> for Names<'a> {
        fn visit_ts_type_name(&mut self, it: &TSTypeName<'a>) {
            if let TSTypeName::IdentifierReference(name) = it {
                self.0.push(name.name.as_str());
            }
            walk::walk_ts_type_name(self, it);
        }
    }
    if !declarations.iter().any(|declaration| {
        matches!(declaration, Declaration::TSInterfaceDeclaration(interface) if !interface.extends.is_empty())
    }) {
        return declarations;
    }
    let mut seen = vec![false; declarations.len()];
    let mut order = Vec::with_capacity(declarations.len());
    for at in 0..declarations.len() {
        visit(at, &declarations, &mut seen, &mut order);
    }
    order
}

/// The type names `program` declares anywhere: an interface, a type
/// alias, an enum, a class or a namespace, a type parameter of any of its
/// declarations, or an import's local name, whether the import was read or
/// not. A name it declares is one the checker bound out of reach or let by
/// already, so it is never reported as unknown.
fn declared_types<'a>(program: &Program<'a>) -> HashSet<&'a str> {
    struct Declared<'a>(HashSet<&'a str>);
    impl<'a> Visit<'a> for Declared<'a> {
        fn visit_ts_interface_declaration(&mut self, it: &TSInterfaceDeclaration<'a>) {
            self.0.insert(it.id.name.as_str());
            walk::walk_ts_interface_declaration(self, it);
        }
        fn visit_ts_type_alias_declaration(&mut self, it: &TSTypeAliasDeclaration<'a>) {
            self.0.insert(it.id.name.as_str());
            walk::walk_ts_type_alias_declaration(self, it);
        }
        fn visit_ts_enum_declaration(&mut self, it: &TSEnumDeclaration<'a>) {
            self.0.insert(it.id.name.as_str());
            walk::walk_ts_enum_declaration(self, it);
        }
        fn visit_class(&mut self, it: &Class<'a>) {
            if let Some(id) = &it.id {
                self.0.insert(id.name.as_str());
            }
            walk::walk_class(self, it);
        }
        fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
            self.0.insert(it.id.name.as_str());
            walk::walk_ts_namespace_declaration(self, it);
        }
        fn visit_ts_type_parameter(&mut self, it: &TSTypeParameter<'a>) {
            self.0.insert(it.name.name.as_str());
            walk::walk_ts_type_parameter(self, it);
        }
        fn visit_import_declaration_specifier(&mut self, it: &ImportDeclarationSpecifier<'a>) {
            self.0.insert(it.local().name.as_str());
        }
    }
    let mut declared = Declared(HashSet::new());
    declared.visit_program(program);
    declared.0
}

/// Whether `name` is a global type of the TypeScript library a module is
/// checked against (`lib: es2022, esnext.disposable, es2024.promise`),
/// which the checker may not model but tsc knows.
pub(super) fn lib_type(name: &str) -> bool {
    matches!(
        name,
        "PropertyKey"
            | "PropertyDescriptor"
            | "PropertyDescriptorMap"
            | "Object"
            | "ObjectConstructor"
            | "Function"
            | "FunctionConstructor"
            | "CallableFunction"
            | "NewableFunction"
            | "ThisParameterType"
            | "OmitThisParameter"
            | "IArguments"
            | "String"
            | "StringConstructor"
            | "Boolean"
            | "BooleanConstructor"
            | "Number"
            | "NumberConstructor"
            | "Symbol"
            | "SymbolConstructor"
            | "BigInt"
            | "BigIntConstructor"
            | "TemplateStringsArray"
            | "ImportMeta"
            | "ImportCallOptions"
            | "ImportAttributes"
            | "Math"
            | "Date"
            | "DateConstructor"
            | "RegExp"
            | "RegExpConstructor"
            | "RegExpMatchArray"
            | "RegExpExecArray"
            | "RegExpIndicesArray"
            | "Error"
            | "ErrorConstructor"
            | "ErrorOptions"
            | "EvalError"
            | "RangeError"
            | "ReferenceError"
            | "SyntaxError"
            | "TypeError"
            | "URIError"
            | "AggregateError"
            | "SuppressedError"
            | "JSON"
            | "Array"
            | "ArrayConstructor"
            | "ReadonlyArray"
            | "ConcatArray"
            | "ArrayLike"
            | "TypedPropertyDescriptor"
            | "PromiseLike"
            | "PromiseConstructorLike"
            | "Promise"
            | "PromiseConstructor"
            | "Awaited"
            | "Partial"
            | "Required"
            | "Readonly"
            | "Pick"
            | "Record"
            | "Exclude"
            | "Extract"
            | "Omit"
            | "NonNullable"
            | "Parameters"
            | "ConstructorParameters"
            | "ReturnType"
            | "InstanceType"
            | "Uppercase"
            | "Lowercase"
            | "Capitalize"
            | "Uncapitalize"
            | "NoInfer"
            | "ThisType"
            | "WeakKey"
            | "WeakKeyTypes"
            | "ArrayBuffer"
            | "ArrayBufferLike"
            | "ArrayBufferTypes"
            | "ArrayBufferView"
            | "SharedArrayBuffer"
            | "DataView"
            | "Int8Array"
            | "Uint8Array"
            | "Uint8ClampedArray"
            | "Int16Array"
            | "Uint16Array"
            | "Int32Array"
            | "Uint32Array"
            | "Float32Array"
            | "Float64Array"
            | "BigInt64Array"
            | "BigUint64Array"
            | "Map"
            | "MapConstructor"
            | "ReadonlyMap"
            | "WeakMap"
            | "Set"
            | "SetConstructor"
            | "ReadonlySet"
            | "WeakSet"
            | "WeakRef"
            | "FinalizationRegistry"
            | "Iterator"
            | "Iterable"
            | "IterableIterator"
            | "IteratorResult"
            | "IteratorYieldResult"
            | "IteratorReturnResult"
            | "IteratorObject"
            | "BuiltinIteratorReturn"
            | "ArrayIterator"
            | "MapIterator"
            | "SetIterator"
            | "StringIterator"
            | "Generator"
            | "GeneratorFunction"
            | "AsyncIterable"
            | "AsyncIterator"
            | "AsyncIterableIterator"
            | "AsyncIteratorObject"
            | "AsyncGenerator"
            | "AsyncGeneratorFunction"
            | "PromiseSettledResult"
            | "PromiseFulfilledResult"
            | "PromiseRejectedResult"
            | "PromiseWithResolvers"
            | "ProxyHandler"
            | "Proxy"
            | "Reflect"
            | "Intl"
            | "Atomics"
            | "Disposable"
            | "AsyncDisposable"
            | "DisposableStack"
            | "AsyncDisposableStack"
            | "ClassDecorator"
            | "PropertyDecorator"
            | "MethodDecorator"
            | "ParameterDecorator"
            | "DecoratorContext"
            | "DecoratorMetadata"
            | "DecoratorMetadataObject"
            | "ClassDecoratorContext"
            | "ClassMethodDecoratorContext"
            | "ClassGetterDecoratorContext"
            | "ClassSetterDecoratorContext"
            | "ClassAccessorDecoratorContext"
            | "ClassAccessorDecoratorTarget"
            | "ClassAccessorDecoratorResult"
            | "ClassFieldDecoratorContext"
    )
}

/// Whether `import` binds a value: a name not marked `type`, under an
/// import not marked `type`.
fn imports_values(import: &ImportDeclaration<'_>) -> bool {
    import.import_kind != ImportOrExportKind::Type
        && import
            .specifiers
            .iter()
            .flatten()
            .any(|specifier| match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(it) => {
                    it.import_kind != ImportOrExportKind::Type
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_)
                | ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => true,
            })
}

/// Drops each of `list` from `since` on that one before it repeats.
fn once_since<T: PartialEq>(list: &mut Vec<T>, since: usize) {
    let mut at = since;
    while at < list.len() {
        if list[..at].contains(&list[at]) {
            list.remove(at);
        } else {
            at += 1;
        }
    }
}
