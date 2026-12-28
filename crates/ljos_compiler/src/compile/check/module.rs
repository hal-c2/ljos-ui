//! The TypeScript modules a file imports (docs/DIALECT.md §4.4), read by
//! the checker: what each exports, with its types, for the file that
//! reaches it through its import's name, and the module itself checked by
//! the same rules as any script of Ljós's API, its findings at its own
//! lines.
//!
//! A module is read once, the first time it is reached, in the checker of
//! the file that reaches it, so its types are of the file's own arena.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use ljos_front::{
    TypeOracle,
    names::Target,
    project::{self, Source},
    types::Types,
};
use ljos_syntax::{
    Allocator, GetSpan, JsText as _, Span,
    ast::{LjosDocument, LjosImportSource},
    js::{
        BindingPattern, Class, Declaration, ImportDeclaration, ImportDeclarationSpecifier,
        ImportOrExportKind, Program, Statement, TSEnumDeclaration, TSInterfaceDeclaration,
        TSNamespaceDeclaration, TSTypeAliasDeclaration, TSTypeName, TSTypeParameter, TSTypeQuery,
        TSTypeQueryExprName, VariableDeclarationKind,
    },
};

use oxc_ast_visit::{Visit, walk};
use oxc_span::SourceType;

use super::constants::Constant;
use super::flow::Writes;
use super::signatures::Places;
use super::ty::{Field, Index, Indexed, Keys, Kind, Ty};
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
    /// What those of the values that are untyped `const`s are worth, where
    /// it is known: a key made of one names a member.
    constants: Vec<(&'a str, Constant)>,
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
    let written = document
        .imports
        .iter()
        .filter_map(|import| match &import.source {
            LjosImportSource::Path(path) if project::is_script(path) => {
                Some(project.front().import_dir(key, path))
            }
            _ => None,
        });
    // One a `qmldir` lists is the file's as one it imports by path is, once
    // its text names it: what the text means by the name is not known yet,
    // and a module too many is only checked.
    let text = project.source(key).unwrap_or_default();
    let listed = Types::new(project.front(), &project.oracle, key)
        .listed_scripts()
        .into_iter()
        .filter(|(name, _)| text.contains(name.as_str()))
        .map(|(_, script)| script.to_owned());
    for key in written.chain(listed) {
        if dialect
            && let Some(declarations) = erase::declarations_of(&key)
            && project.declaration(&declarations).is_some()
            && !keys.contains(&declarations)
        {
            keys.push(declarations);
        }
        let list = if erase::is_module(&key) {
            &mut keys
        } else {
            &mut scripts
        };
        if !list.contains(&key) {
            list.push(key);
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
        for key in crate::script::imported_scripts(&script, source, project.front()) {
            let list = if erase::is_module(&key) {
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
                    (import.source.value.path(), import.source.span)
                }
                Statement::ExportFromDeclaration(export) => {
                    (export.source.value.path(), export.source.span)
                }
                _ => continue,
            };
            // A module past the project's directory is never read, and
            // one that cannot be read is not there to check: what this one
            // takes from it would go unchecked.
            if let Some(key) = reached(directory, path)
                && project.script(&key).is_none()
                && project.declaration(&key).is_none()
                && let Some(why) = crate::compile::why_not_read(project, &key)
            {
                said.push((
                    Code::ScriptUnavailable,
                    format!("the module \"{path}\" is unavailable: {why}"),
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
        let key = self.script_key(path)?;
        self.module_at(&key)
    }

    /// The key of the module the script the file imports as `path` is read
    /// as.
    fn script_key(&self, path: &str) -> Option<String> {
        let key = self.c.project.front().import_dir(self.c.key, path);
        match erase::is_module(path) {
            true => Some(key),
            false => erase::declarations_of(&key),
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

    /// What the `const` the module at `index` exports as `name` is worth.
    pub(super) fn exported_constant(&self, index: usize, name: &str) -> Option<Constant> {
        let Read::Done(exports) = &self.read[index] else {
            return None;
        };
        let found = exports.constants.iter().find(|(own, _)| *own == name)?;
        Some(found.1.clone())
    }

    /// `script_module` of a script that is read already.
    pub(super) fn script_read(&self, path: &str) -> Option<usize> {
        let key = self.script_key(path)?;
        let index = self.modules.iter().position(|module| module.key == key)?;
        matches!(self.read[index], Read::Done(_)).then_some(index)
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
        let ty = self.declared_module_type(parts, span)?;
        Some(self.arena.instantiate(ty, &[]))
    }

    /// `module_type` as the module declares it: a generic one still takes
    /// its type arguments.
    pub(super) fn declared_module_type(&mut self, parts: &[&str], span: Span) -> Option<Ty> {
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

    /// The type `name` the script at `key` exports, which another file of
    /// the project's writes (`signal picked(row: Rows.Row)`).
    ///
    /// DECISION: a module this file does not reach itself is not read for
    /// it, and what it does not export is told in the file that writes it:
    /// both are let by here.
    pub(super) fn script_type(&mut self, key: &str, name: &str) -> Ty {
        let declared = if erase::is_module(key) {
            Some(key.to_owned())
        } else {
            erase::declarations_of(key)
        };
        declared
            .and_then(|key| self.module_at(&key))
            .and_then(|index| self.exported(index, name).1)
            .map_or(Ty::ERROR, |ty| self.arena.instantiate(ty, &[]))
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
        let circles = self.arena.set_aside();
        let locals = std::mem::take(&mut self.locals);
        let facts = std::mem::take(&mut self.facts);
        let floor = std::mem::take(&mut self.floor);
        let hoisted = std::mem::take(&mut self.hoisted);
        let inside = std::mem::take(&mut self.inside);
        let writes = self.writes.take();
        let frames = std::mem::take(&mut self.frames);
        let labels = std::mem::take(&mut self.labels);
        let laps = std::mem::take(&mut self.laps);
        let dead = std::mem::take(&mut self.dead);
        let inline = std::mem::take(&mut self.inline);
        let ended = self.ended.take();
        let assigned = std::mem::take(&mut self.assigned);
        let fns = std::mem::take(&mut self.fns);
        let fresh = std::mem::take(&mut self.fresh);
        let nested = std::mem::take(&mut self.nested);
        let indexed = self.indexed.take();
        // Named by place or for the type being read, which the module's own
        // would be mistaken for.
        let apart = std::mem::take(&mut self.apart);
        let let_by = self.let_by.take();
        let keeps_returned = self.keeps_returned.take();
        let returned_fresh = std::mem::take(&mut self.returned_fresh);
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
        self.arena.take_up(circles);
        self.locals = locals;
        self.facts = facts;
        self.floor = floor;
        self.hoisted = hoisted;
        self.inside = inside;
        self.writes = writes;
        self.frames = frames;
        self.labels = labels;
        self.laps = laps;
        self.dead = dead;
        self.inline = inline;
        self.ended = ended;
        self.assigned = assigned;
        self.fns = fns;
        self.fresh = fresh;
        self.nested = nested;
        self.indexed = indexed;
        self.apart = apart;
        self.let_by = let_by;
        self.keeps_returned = keeps_returned;
        self.returned_fresh = returned_fresh;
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
        self.writes = Some(Writes::of(|writes| {
            for statement in body {
                writes.visit_statement(statement);
            }
        }));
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
                self.worker_javascript(export.source.value.path(), export.source.span);
            }
            if let Statement::ImportDeclaration(import) = statement {
                let path = import.source.value.path();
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
        for ahead in &ahead {
            if !is_value(ahead.declaration) && self.bind_ahead_reading(ahead) {
                pending.push(ahead);
            }
            if module.declarations {
                self.bind_declared(ahead.declaration);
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
                    let id = self.bind(local, value.unwrap_or(Ty::ERROR), Binding::Import);
                    self.keep_constant(id, self.exported_constant(from, imported.as_str()));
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
    pub(super) fn bind_values_ahead(&mut self, ahead: &[Ahead<'_, 'a>]) {
        for ahead in ahead {
            if is_value(ahead.declaration) {
                self.bind_ahead(ahead);
            }
        }
    }

    /// `bind_ahead`, true where it is a type that reads `typeof` a `let`
    /// or `const` not yet bound, which is bound again once that is
    /// (`rebind_ahead`): tsc reads `type T = typeof value` as `value`'s
    /// type wherever `value` is declared in the scope.
    pub(super) fn bind_ahead_reading(&mut self, ahead: &Ahead<'_, 'a>) -> bool {
        let before = std::mem::replace(&mut self.dead_query, false);
        self.bind_ahead(ahead);
        let reads = std::mem::replace(&mut self.dead_query, before);
        reads && is_type(ahead.declaration)
    }

    /// Binds again each type of `pending` (`bind_ahead_reading`), now that
    /// a `let` or `const` has been bound. Where one of them reads it now,
    /// each type of `ahead` (the scope's, bases first) is bound again too,
    /// so that one naming it (`type Rows = T[]`) is what it is now. Those
    /// that still read one not yet bound stay. What a type says once it
    /// reads the value is said (tsc's TS2411 for `{ v: typeof n; [k:
    /// string]: string }`), but not again what it said when first bound.
    pub(super) fn rebind_ahead<'b, 'd>(
        &mut self,
        pending: &mut Vec<&'b Ahead<'d, 'a>>,
        ahead: &'b [Ahead<'d, 'a>],
    ) {
        if pending.is_empty() {
            return;
        }
        let said = (self.found.len(), self.module_found.len());
        let before = pending.len();
        pending.retain(|ahead| self.bind_ahead_reading(ahead));
        if pending.len() < before {
            pending.clear();
            for ahead in ahead {
                if is_type(ahead.declaration) && self.bind_ahead_reading(ahead) {
                    pending.push(ahead);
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

    /// Binds what `ahead` declares before it runs, as a block does: a
    /// function by its signature, a type by what it names, a `let` or
    /// `const` as not yet a value.
    fn bind_ahead(&mut self, ahead: &Ahead<'_, 'a>) {
        if let Some(with) = &ahead.with {
            let circle: Vec<_> = std::iter::once(ahead).chain(with).collect();
            return self.bind_circle(&circle);
        }
        self.bind_alone(ahead);
    }

    /// `bind_ahead`, apart from the types that go round in a circle with it.
    pub(super) fn bind_alone(&mut self, ahead: &Ahead<'_, 'a>) {
        match ahead.declaration {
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
                let ((params, defaults), alike) = self.type_generics(ahead);
                let ty = self.type_body(ahead, alike.then_some(&params[..]));
                let ty = self.arena.generic_alias(ty, params, defaults);
                self.bind(alias.id.name.as_str(), ty, Binding::Type);
            }
            Declaration::TSInterfaceDeclaration(first) => {
                let ((params, defaults), alike) = self.type_generics(ahead);
                let ty = self.type_body(ahead, alike.then_some(&params[..]));
                let name = first.id.name.as_str();
                let ty = self.arena.generic_interface(ty, name, params, defaults);
                self.bind(name, ty, Binding::Type);
            }
            _ => {}
        }
    }

    /// The members of `interface`, whose own are `own`, written at `places`:
    /// those of each of `extends`, which it and the other declarations of it
    /// name, and its own, which take the place of one of the same name. A
    /// base is read as declared, wherever in the scope it is: `bases_first`
    /// binds it before what extends it.
    pub(super) fn extended(
        &mut self,
        own: Ty,
        places: &Places,
        extends: &[Ty],
        interface: &TSInterfaceDeclaration<'a>,
    ) -> Ty {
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
        for &base in extends {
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
        self.inherited_fit(&members, &own, &bases, (interface, places));
        self.inherited_index_fit(&members, &own, &bases, (interface, places));
        self.arena.object(members)
    }

    /// tsc's TS2430 of an index signature, for `heritage_fit` to say: the
    /// interface `name`, whose members are `members`, is held to `inherited`,
    /// the members of `base`, which it extends, so what it reads by a key of
    /// each index signature of that base fits that signature, read as
    /// `pattern_indexes` and `indexes_of` read a key, all at once where it
    /// reads more than one. That signature is its own or another base's: one
    /// base that has both of a pair is where `inherited_index_fit` leaves the
    /// pair to this. The first that does not fit, in a message's words.
    pub(super) fn base_index_misfit(
        &mut self,
        members: &Indexed,
        base: Ty,
        inherited: &Indexed,
        name: &str,
    ) -> Option<String> {
        for (keys, index) in inherited.keyed_indexes() {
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
            // What it reads is named as tsc names it: the intersection.
            let got = match read.len() {
                1 => first.value,
                _ => self.arena.meet(values.iter().copied()),
            };
            let want = self.word(index.value);
            let (want, got) = self.told_apart(index.value, want, got);
            let (key, base) = (self.keys_text(&keys), self.word(base));
            return Some(format!(
                "a {key} key of `{name}` is {got}, and every {key} key of {base}, which it extends, is {want}"
            ));
        }
        None
    }

    /// tsc's TS2411 where a base is in it: each member of the interface
    /// `members` is held to each index signature that covers it, where one
    /// of the two is inherited. Said at its own member, else at its own
    /// index signature, else at its name, unless one base has both and has
    /// said so already. Both its own `record` said.
    ///
    /// DECISION: tsc says each member that is said at the interface's name;
    /// a check says one thing per place, so the first is said there, and
    /// none where `heritage_fit` has said something.
    fn inherited_fit(
        &mut self,
        members: &Indexed,
        own: &Indexed,
        bases: &[Indexed],
        (interface, places): (&TSInterfaceDeclaration<'a>, &Places),
    ) {
        for field in &members.fields {
            let local = own.fields.iter().any(|f| f.same_key(field));
            let owned = self.covering(own, field);
            let found: Vec<(String, Index)> = self
                .covering(members, field)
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
                    && self.covering(base, field).iter().any(|(at, _)| *at == key)
            });
            let span = if local {
                places.field(field)
            } else if owned.iter().any(|(own, _)| *own == key) {
                places.index(&key)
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
        (interface, places): (&TSInterfaceDeclaration<'a>, &Places),
    ) {
        let keyed = members.keyed_indexes();
        let owned: Vec<Keys<'_>> = own.keyed_indexes().into_iter().map(|(k, _)| k).collect();
        let mut found = Vec::new();
        for (narrow, narrow_index) in &keyed {
            for (wide, wide_index) in &keyed {
                if !wide.holds(narrow) {
                    continue;
                }
                let (own_narrow, own_wide) = (owned.contains(narrow), owned.contains(wide));
                if own_narrow && own_wide {
                    continue;
                }
                let span = if own_narrow {
                    places.index(&self.keys_text(narrow))
                } else if own_wide {
                    places.index(&self.keys_text(wide))
                } else if bases.iter().any(|base| {
                    // tsc's rule, not a claim that the pair is that base's:
                    // tsc says no TS2413 here even where the two signatures
                    // come from two other bases and do not fit each other.
                    // Its TS2430 (`base_index_misfit`) then holds each base's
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
                found.extend(self.index_misfit((narrow, *narrow_index), (wide, *wide_index), span));
            }
        }
        self.say_index_misfits(found);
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
                    let path = export.source.value.path();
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
                            let constant = self.exported_constant(from, local.as_str());
                            exports
                                .constants
                                .extend(constant.map(|worth| (exported, worth)));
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
            let constant = self.constants.get(&found.id).cloned();
            exports
                .constants
                .extend(constant.map(|worth| (name, worth)));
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

/// Whether `declaration` declares a `let` or `const`, which
/// `bind_values_ahead` binds.
pub(super) fn is_value(declaration: &Declaration<'_>) -> bool {
    matches!(declaration, Declaration::VariableDeclaration(it) if it.kind != VariableDeclarationKind::Var)
}

/// Whether `declaration` declares a type: one `bind_ahead` binds again
/// (`Checker::rebind_ahead`).
fn is_type(declaration: &Declaration<'_>) -> bool {
    matches!(
        declaration,
        Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_)
    )
}

/// A declaration bound ahead, and those after it of the same interface,
/// which are one type with it.
pub(super) struct Ahead<'d, 'a> {
    pub(super) declaration: &'d Declaration<'a>,
    pub(super) again: Vec<&'d TSInterfaceDeclaration<'a>>,
    /// Where it is a type that names itself, on its own or through others:
    /// those others, which are bound with it, all at once.
    with: Option<Vec<Ahead<'d, 'a>>>,
}

impl<'d, 'a> Ahead<'d, 'a> {
    /// The declarations of the interface it is; none for any other.
    pub(super) fn interfaces(&self) -> impl Iterator<Item = &'d TSInterfaceDeclaration<'a>> {
        let first = match self.declaration {
            Declaration::TSInterfaceDeclaration(first) => Some(&**first),
            _ => None,
        };
        first.into_iter().chain(self.again.iter().copied())
    }
}

/// Each of `declarations`, those of one interface as one.
fn merged<'d, 'a>(declarations: Vec<&'d Declaration<'a>>) -> Vec<Ahead<'d, 'a>> {
    let mut merged: Vec<Ahead<'d, 'a>> = Vec::with_capacity(declarations.len());
    let mut interfaces: HashMap<&str, usize> = HashMap::new();
    for declaration in declarations {
        if let Declaration::TSInterfaceDeclaration(interface) = declaration {
            match interfaces.entry(interface.id.name.as_str()) {
                Entry::Occupied(first) => {
                    merged[*first.get()].again.push(interface);
                    continue;
                }
                Entry::Vacant(first) => _ = first.insert(merged.len()),
            }
        }
        merged.push(Ahead {
            declaration,
            again: Vec::new(),
            with: None,
        });
    }
    merged
}

/// `declarations` in the order they are bound ahead: each after the types
/// and functions of the same scope it names, so that it reads them as
/// declared whichever comes first in the file, and else in its place.
/// Those that name each other in a circle have no such order: they stand
/// together, after all that any of them names. Of them an interface comes
/// after what it `extends`, and any other after those it names that are
/// written before it; and the types are one, bound at once (`Ahead::with`).
/// Those of one interface are one too.
pub(super) fn bases_first<'d, 'a>(declarations: Vec<&'d Declaration<'a>>) -> Vec<Ahead<'d, 'a>> {
    let declarations = merged(declarations);
    // Each declaration of a name: a function has one for each overload.
    let mut types: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut functions: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, ahead) in declarations.iter().enumerate() {
        let (space, name) = match ahead.declaration {
            Declaration::TSInterfaceDeclaration(it) => (&mut types, it.id.name.as_str()),
            Declaration::TSTypeAliasDeclaration(it) => (&mut types, it.id.name.as_str()),
            Declaration::FunctionDeclaration(it) => match &it.id {
                Some(id) => (&mut functions, id.name.as_str()),
                None => continue,
            },
            _ => continue,
        };
        space.entry(name).or_default().push(at);
    }
    if types.is_empty() {
        return declarations;
    }
    let mut bases: Vec<Vec<usize>> = Vec::with_capacity(declarations.len());
    let mut named: Vec<Vec<usize>> = Vec::with_capacity(declarations.len());
    for ahead in &declarations {
        let mut extended = Vec::new();
        for heritage in ahead.interfaces().flat_map(|it| &it.extends) {
            if let TSTypeName::IdentifierReference(base) = &heritage.type_name {
                extended.extend(types.get(base.name.as_str()).into_iter().flatten());
            }
        }
        let names = Names::of(ahead);
        let read = names.types.iter().filter_map(|name| types.get(name));
        let queried = names.values.iter().filter_map(|name| functions.get(name));
        bases.push(extended);
        named.push(read.chain(queried).flatten().copied().collect());
    }
    let all: Vec<Vec<usize>> = bases
        .iter()
        .zip(&named)
        .map(|(bases, named)| bases.iter().chain(named).copied().collect())
        .collect();
    let circles = circles(&all);
    // A circle goes by the first of it: `names` are the circles each names,
    // `inside` what each names of its own that comes before it.
    let mut first: HashMap<usize, usize> = HashMap::new();
    let of: Vec<usize> = circles
        .iter()
        .enumerate()
        .map(|(at, circle)| *first.entry(*circle).or_insert(at))
        .collect();
    let mut names: Vec<Vec<usize>> = vec![Vec::new(); all.len()];
    let mut inside: Vec<Vec<usize>> = Vec::with_capacity(all.len());
    for (at, to) in all.iter().enumerate() {
        names[of[at]].extend(to.iter().map(|&to| of[to]).filter(|&to| to != of[at]));
        let own = |to: &&usize| of[**to] == of[at] && **to != at;
        // Following one written later could bind what is extended after
        // what extends it.
        let before = named[at].iter().filter(|&&to| to < at);
        inside.push(
            bases[at]
                .iter()
                .chain(before)
                .filter(own)
                .copied()
                .collect(),
        );
    }
    let mut together: Vec<Vec<usize>> = vec![Vec::new(); all.len()];
    for at in depth_first(&inside) {
        together[of[at]].push(at);
    }
    let mut declarations: Vec<_> = declarations.into_iter().map(Some).collect();
    let mut order = Vec::with_capacity(declarations.len());
    for circle in depth_first(&names) {
        let members = std::mem::take(&mut together[circle]);
        let circular = members.len() > 1 || members.iter().any(|at| all[*at].contains(at));
        let mut types: Option<usize> = None;
        for ahead in members.into_iter().filter_map(|at| declarations[at].take()) {
            if !circular || !is_type(ahead.declaration) {
                order.push(ahead);
                continue;
            }
            match types {
                None => {
                    types = Some(order.len());
                    order.push(Ahead {
                        with: Some(Vec::new()),
                        ..ahead
                    });
                }
                Some(first) => order[first].with.get_or_insert_default().push(ahead),
            }
        }
    }
    order
}

/// The names a declaration's types refer to: those of types, and those
/// it asks the type of (`typeof name`).
#[derive(Default)]
struct Names<'a> {
    types: Vec<&'a str>,
    values: Vec<&'a str>,
}

impl<'a> Names<'a> {
    fn of(ahead: &Ahead<'_, 'a>) -> Self {
        let mut names = Names::default();
        for interface in ahead.interfaces() {
            names.visit_ts_interface_declaration(interface);
        }
        match ahead.declaration {
            Declaration::TSTypeAliasDeclaration(it) => names.visit_ts_type_alias_declaration(it),
            // What its body names it reads once it is walked.
            Declaration::FunctionDeclaration(it) => {
                if let Some(generics) = &it.type_parameters {
                    names.visit_ts_type_parameter_declaration(generics);
                }
                names.visit_formal_parameters(&it.params);
                if let Some(returned) = &it.return_type {
                    names.visit_ts_type_annotation(returned);
                }
            }
            _ => {}
        }
        names
    }
}

impl<'a> Visit<'a> for Names<'a> {
    fn visit_ts_type_name(&mut self, it: &TSTypeName<'a>) {
        if let TSTypeName::IdentifierReference(name) = it {
            self.types.push(name.name.as_str());
        }
        walk::walk_ts_type_name(self, it);
    }

    fn visit_ts_type_query(&mut self, it: &TSTypeQuery<'a>) {
        if let TSTypeQueryExprName::IdentifierReference(name) = &it.expr_name {
            self.values.push(name.name.as_str());
        }
        if let Some(arguments) = &it.type_arguments {
            self.visit_ts_type_parameter_instantiation(arguments);
        }
    }
}

/// Every node of the graph `edges`, each after those its edges lead to,
/// but where they lead back round to it. The walk keeps its own stack: a
/// chain of declarations may be any length.
fn depth_first(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; edges.len()];
    let mut order = Vec::with_capacity(edges.len());
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for start in 0..edges.len() {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        stack.push((start, 0));
        while let Some((at, next)) = stack.last_mut() {
            match edges[*at].get(*next) {
                Some(&to) => {
                    *next += 1;
                    if !std::mem::replace(&mut seen[to], true) {
                        stack.push((to, 0));
                    }
                }
                None => {
                    order.push(*at);
                    stack.pop();
                }
            }
        }
    }
    order
}

/// The circle each node of the graph `edges` is in, as a number: two
/// nodes have the same where each leads to the other.
fn circles(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut back: Vec<Vec<usize>> = vec![Vec::new(); edges.len()];
    for (at, to) in edges.iter().enumerate() {
        for &to in to {
            back[to].push(at);
        }
    }
    let mut circles = vec![usize::MAX; edges.len()];
    for start in depth_first(edges).into_iter().rev() {
        let mut stack = vec![start];
        while let Some(at) = stack.pop() {
            if circles[at] == usize::MAX {
                circles[at] = start;
                stack.extend(&back[at]);
            }
        }
    }
    circles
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

#[cfg(test)]
mod tests {
    use super::{circles, depth_first};

    #[test]
    fn what_a_declaration_names_comes_before_it_and_a_circle_is_told_apart() {
        // 0 names 2, 2 names 1; 3 and 4 name each other, and 4 names 0.
        let edges = [vec![2], vec![], vec![1], vec![4], vec![3, 0]];
        assert_eq!(depth_first(&edges), [1, 2, 0, 4, 3]);
        let circles = circles(&edges);
        assert_eq!(circles[3], circles[4]);
        for (one, other) in [(0, 1), (0, 2), (1, 2), (0, 3), (2, 4)] {
            assert_ne!(circles[one], circles[other], "{one} and {other}");
        }
    }

    #[test]
    fn a_long_chain_of_declarations_is_followed_without_the_stack() {
        let last = 200_000;
        let edges: Vec<Vec<usize>> = (0..=last)
            .map(|at| if at < last { vec![at + 1] } else { vec![] })
            .collect();
        assert_eq!(depth_first(&edges).first(), Some(&last));
        assert_eq!(circles(&edges).len(), last + 1);
    }
}
