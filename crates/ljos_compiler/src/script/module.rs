//! A TypeScript module imported by path (`import "filter.ts" as Logic`), as
//! the engine runs it: its types erased, its imports and exports made into
//! what a script is given and gives.
//!
//! Erasure works on the parsed module, never on its text by pattern: each
//! piece that is only a type is blanked where it is, a space for each
//! character and the line breaks kept, so a line and column the engine
//! reports are the module's own. What TypeScript writes that is not only a
//! type (an `enum`, a `namespace`, a parameter property) has no blank to
//! leave and is refused, as `erasableSyntaxOnly` refuses it.

use std::collections::HashSet;

use ljos_ir::ScriptImport;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, CallExpression, Class, ClassElement, Declaration,
    Expression, ForOfStatement, FormalParameter, Function, IdentifierReference, ImportDeclaration,
    ImportDeclarationSpecifier, ImportMeta, ImportOrExportKind, MethodDefinitionType,
    PropertyDefinitionType, PropertyKey, Statement, TSAsExpression, TSNonNullExpression,
    TSSatisfiesExpression, TSThisParameter, TSTypeAnnotation, TSTypeAssertion,
    TSTypeParameterDeclaration, TSTypeParameterInstantiation, TaggedTemplateExpression,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::scope::ScopeFlags;
use oxc_syntax::symbol::SymbolId;

use crate::i18n::message::{self, MacroKind, MessageCall, MessageError};

/// The module a TypeScript module imports `Ljos.Core`'s names from.
pub const CORE_MODULE: &str = "@ljos/core";

/// Whether `path` names a TypeScript module, which is imported as a script
/// is: a `.ts` module, or an `.lts` one, which may use Ljós's syntax too. A
/// declaration file (`.d.ts`) is types alone and runs nothing.
pub(crate) fn is_module(path: &str) -> bool {
    is_lts(path) || (path.ends_with(".ts") && !path.ends_with(".d.ts"))
}

/// Whether `path` names an `.lts` module: TypeScript with Ljós's `match`,
/// `is` and `|>` (docs/DIALECT.md §4.4), which the desugar writes away
/// before anything reads it.
pub fn is_lts(path: &str) -> bool {
    path.ends_with(".lts")
}

/// The name `path`, a `.ts` module's, has as an `.lts` one.
pub fn lts_name(path: &str) -> String {
    format!("{}.lts", path.strip_suffix(".ts").unwrap_or(path))
}

/// Whether `path` names a JavaScript file, which Ljós's API reaches only
/// through the declarations beside it.
pub(crate) fn is_javascript(path: &str) -> bool {
    path.ends_with(".js") || path.ends_with(".mjs")
}

/// Whether the JavaScript file at `path`, whose text is `source`, is an
/// ECMAScript module: an `.mjs` file is by its name, and a `.js` file is
/// when it is written with what only a module may hold (#1472): an
/// `import` or `export` at its top level, `import.meta`, or an `await`
/// at its top level. That is how Node tells them apart, so a `.js` file
/// written for a bundler or for Node is read here as it is there, and a
/// classic script, which cannot have any of them, stays one. The rule is
/// `ljos_ir`'s, so a worker's thread, which links no parser, tells them
/// apart as the compiler does.
pub use ljos_ir::script::{has_module_syntax, is_javascript_module};

/// Whether `path` names the declarations of a JavaScript file:
/// `calc.d.ts`, `calc.d.mts`.
pub fn is_declarations(path: &str) -> bool {
    path.ends_with(".d.ts") || path.ends_with(".d.mts")
}

/// Where the declarations of the JavaScript file at `path` are, as
/// TypeScript looks for them: `calc.d.ts` beside `calc.js`, `calc.d.mts`
/// beside `calc.mjs`. None for what is no JavaScript file.
pub(crate) fn declarations_of(path: &str) -> Option<String> {
    if let Some(stem) = path.strip_suffix(".mjs") {
        return Some(format!("{stem}.d.mts"));
    }
    path.strip_suffix(".js").map(|stem| format!("{stem}.d.ts"))
}

/// What a module is that it cannot run as: a byte span of its text and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fault {
    pub span: Span,
    pub message: String,
}

/// A module with its types erased.
#[derive(Debug, Default)]
pub(crate) struct Erased {
    /// The module's statements as JavaScript, line for line the module's.
    pub text: String,
    /// What it exports to its importers: each name and the expression that
    /// reads it.
    pub exports: Vec<(String, String)>,
    /// What it imports, in the order the runtime hands it over.
    pub imports: Vec<ScriptImport>,
    pub faults: Vec<Fault>,
    /// Whether it reads `import.meta`, which the text reads as [`META`].
    pub meta: bool,
    /// Whether it awaits at its top level (`await`, `for await`), so its
    /// top level is an async function's body and those who import it wait
    /// for it to finish.
    pub awaits: bool,
}

/// What `import.meta` is written as once erased: as long as it, so a
/// column on its line stays the module's own.
pub(crate) const META: &str = "__ljos_meta";

/// The parsing a module is read with: TypeScript, as an ECMAScript module.
pub(crate) fn source_type() -> SourceType {
    SourceType::ts().with_module(true)
}

/// The parsing the module at `key` is read with: a JavaScript module
/// (`.mjs`, or a `.js` file written as one) is plain JavaScript,
/// where `a < b > (c)` compares and a type annotation is an error, so it is
/// not read as TypeScript.
fn source_type_of(key: &str) -> SourceType {
    if is_javascript(key) {
        SourceType::mjs()
    } else {
        source_type()
    }
}

/// The keys of the scripts that the module or the declarations at `key`,
/// whose text is `source`, imports or exports from. Those it takes types
/// alone from are among them: they are gone from what it runs
/// ([`Erased::imports`]), and what it says is held to them all the same.
pub(crate) fn written_imports(key: &str, source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let source_type = if is_declarations(key) {
        SourceType::d_ts()
    } else {
        source_type_of(key)
    };
    let mut parsed = Parser::new(&allocator, source, source_type).parse();
    // A `.ts` module with Ljós's syntax in it is refused for that alone,
    // and read on as the `.lts` module it is meant to be.
    if is_lts(key) || (is_module(key) && !parsed.diagnostics.is_empty()) {
        let text = allocator.alloc_str(&ljos_syntax::desugar(source).text);
        parsed = Parser::new(&allocator, text, source_type).parse();
    }
    let directory = ljos_front::project::directory(key);
    parsed
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => Some(import.source.value.as_str()),
            Statement::ExportFromDeclaration(export) => Some(export.source.value.as_str()),
            // `export type * from`: the plain one is refused.
            Statement::ExportAllDeclaration(export) => Some(export.source.value.as_str()),
            _ => None,
        })
        .filter(|path| path.starts_with("./") || path.starts_with("../"))
        .filter(|path| is_module(path) || is_javascript(path))
        .map(|path| ljos_front::project::join(directory, path))
        .collect()
}

/// `source`, the text of the module at `key`, erased: an `.lts` module's
/// desugared first. What is found in it is at `source`'s offsets.
pub(crate) fn erase(key: &str, source: &str) -> Erased {
    if !is_lts(key) {
        return erase_text(key, source);
    }
    let desugared = ljos_syntax::desugar(source);
    if let Some(error) = desugared.diagnostics.first() {
        return Erased {
            text: source.to_string(),
            faults: vec![Fault {
                span: Span::empty(error.span.start),
                message: error.message.clone(),
            }],
            ..Erased::default()
        };
    }
    let mut erased = erase_text(key, &desugared.text);
    for fault in &mut erased.faults {
        fault.span = desugared.map.span(fault.span);
    }
    erased
}

/// `source`, a module's text with no Ljós syntax left in it, erased.
pub(crate) fn erase_text(key: &str, source: &str) -> Erased {
    erase_with(key, source, &[])
}

/// `source` erased, where it may also import the modules named in `bare`
/// by name (`import { test } from "ljos:test"`), which whoever runs it
/// hands over under that name as their key.
pub(crate) fn erase_with(key: &str, source: &str, bare: &[&str]) -> Erased {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type_of(key)).parse();
    if let Some(error) = parsed.diagnostics.first() {
        let at = error.labels.first().map_or(0, |label| label.offset());
        return Erased {
            text: source.to_string(),
            faults: vec![Fault {
                span: Span::new(at, at),
                message: error.message.to_string(),
            }],
            ..Erased::default()
        };
    }
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let mut eraser = Eraser {
        source,
        directory: ljos_front::project::directory(key),
        bare,
        edits: Vec::new(),
        out: Erased::default(),
        types: HashSet::new(),
        scoping: semantic.scoping(),
        macros: HashSet::new(),
        lowered: Vec::new(),
        functions: 0,
    };
    // An import is bound before any statement runs, wherever it is
    // written, so a macro is one in a function written above its import.
    for statement in &parsed.program.body {
        if let Statement::ImportDeclaration(import) = statement {
            eraser.core_macros(import);
        }
    }
    // Names that are only types are not read at run time: an export of one
    // is the checker's, and gives an importer nothing.
    for statement in &parsed.program.body {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            other => match other.as_declaration() {
                Some(declaration) => declaration,
                None => continue,
            },
        };
        match declaration {
            Declaration::TSTypeAliasDeclaration(alias) => {
                eraser.types.insert(alias.id.name.as_str().to_string());
            }
            Declaration::TSInterfaceDeclaration(interface) => {
                eraser.types.insert(interface.id.name.as_str().to_string());
            }
            _ => {}
        }
    }
    for statement in &parsed.program.body {
        eraser.statement(statement);
    }
    let Eraser { edits, mut out, .. } = eraser;
    out.text = apply(source, edits);
    out
}

/// Replace `span` with `text`, or with blanks when `text` is None.
struct Edit {
    span: Span,
    text: Option<String>,
}

struct Eraser<'s> {
    source: &'s str,
    directory: &'s str,
    bare: &'s [&'s str],
    edits: Vec<Edit>,
    out: Erased,
    types: HashSet<String>,
    scoping: &'s Scoping,
    /// The bindings of the message macros the module imports from
    /// `@ljos/core` under their own names. A name is a macro where it reads
    /// one of these, not a parameter or local that shares its spelling.
    macros: HashSet<SymbolId>,
    /// The macro calls written as the runtime's calls, outermost first.
    lowered: Vec<MessageCall>,
    /// How many functions the visit is inside: an `await` at none is the
    /// module's own.
    functions: u32,
}

impl<'s> Eraser<'s> {
    fn blank(&mut self, start: u32, end: u32) {
        if start < end {
            self.edits.push(Edit {
                span: Span::new(start, end),
                text: None,
            });
        }
    }

    /// Blank a whole statement or class member, leaving a `;` where it
    /// began: without it, the line before could run on into the line
    /// after (`f` then `(1)` is `f(1)`), where TypeScript read two.
    fn blank_statement(&mut self, start: u32, end: u32) {
        if start < end {
            self.replace(Span::new(start, start + 1), ";".to_string());
            self.blank(start + 1, end);
        }
    }

    /// Blank a type that ends an expression, from `start` to `end`, with a
    /// `;` where a statement ends with it and the next line would go on
    /// with the statement.
    fn blank_last(&mut self, start: u32, end: u32) {
        if !crate::js::runs_on(self.source, end) {
            return self.blank(start, end);
        }
        let mut text = blanked(&self.source[start as usize..end as usize]);
        text.pop();
        self.replace(Span::new(start, end), format!(";{text}"));
    }

    /// Blank the types of an arrow function that go over lines. JavaScript
    /// lets no line end between `async` and the parentheses, nor between
    /// them and `=>`, so they take the places of the first and the last
    /// type, and the line breaks are inside them.
    fn blank_arrow(&mut self, it: &ArrowFunctionExpression<'_>) {
        let source = self.source;
        let over_lines = |span: Span| {
            let text = &source[span.start as usize..span.end as usize];
            text.contains(crate::js::LINE_ENDS)
                .then(|| (span, blanked(text)))
        };
        let (open, close) = (it.params.span.start, it.params.span.end - 1);
        if let Some(types) = &it.type_parameters
            && let Some((span, text)) = over_lines(Span::new(types.span.start, open + 1))
        {
            self.replace(span, format!("({}", &text[1..]));
        }
        if let Some(returns) = &it.return_type
            && let Some((span, mut text)) = over_lines(Span::new(close, returns.span.end))
        {
            text.pop();
            self.replace(span, format!("{text})"));
        }
    }

    fn replace(&mut self, span: Span, text: String) {
        self.edits.push(Edit {
            span,
            text: Some(text),
        });
    }

    fn fault(&mut self, span: Span, message: impl Into<String>) {
        self.out.faults.push(Fault {
            span,
            message: message.into(),
        });
    }

    /// The import at `path`, where the runtime hands it to the module.
    fn import(&mut self, path: &str) -> usize {
        let key = if self.bare.contains(&path) {
            path.to_string()
        } else {
            ljos_front::project::join(self.directory, path)
        };
        if let Some(at) = self.out.imports.iter().position(|i| i.key == key) {
            return at;
        }
        self.out.imports.push(ScriptImport {
            path: path.to_string(),
            key,
        });
        self.out.imports.len() - 1
    }

    /// Whether `path`, which a module imports from, is one it can reach: a
    /// file beside it, as a QML file reaches a script.
    fn reachable(&mut self, span: Span, path: &str) -> bool {
        if self.bare.contains(&path) {
            return true;
        }
        let relative = path.starts_with("./") || path.starts_with("../");
        let script = is_module(path) || path.ends_with(".js") || path.ends_with(".mjs");
        if relative && script {
            return true;
        }
        self.fault(
            span,
            format!(
                "`{path}` is not a file beside the module: import a `.ts`, `.lts` or `.js` file by its path from here (`./{path}`)"
            ),
        );
        false
    }

    fn statement(&mut self, statement: &Statement<'_>) {
        match statement {
            Statement::ImportDeclaration(import) => {
                if import.import_kind == ImportOrExportKind::Type {
                    return self.blank_statement(import.span.start, import.span.end);
                }
                let path = import.source.value.as_str();
                if path == CORE_MODULE {
                    return self.core_import(import);
                }
                if !self.reachable(import.source.span, path) {
                    return;
                }
                let mut names = Vec::new();
                let mut whole = None;
                let mut typed = 0;
                let specifiers: &[ImportDeclarationSpecifier<'_>] =
                    import.specifiers.as_ref().map_or(&[], |s| s.as_slice());
                for specifier in specifiers {
                    match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(it) => {
                            if it.import_kind == ImportOrExportKind::Type {
                                typed += 1;
                                continue;
                            }
                            let imported = it.imported.name();
                            let local = it.local.name.as_str();
                            names.push(if imported.as_str() == local {
                                local.to_string()
                            } else {
                                format!("{}: {local}", quoted_key(imported.as_str()))
                            });
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(it) => {
                            whole = Some(it.local.name.as_str().to_string());
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(it) => {
                            self.fault(
                                it.span,
                                "a module gives its names, not a default: import them by name (`import { name } from`)",
                            );
                            return;
                        }
                    }
                }
                if typed > 0 && typed == specifiers.len() {
                    return self.blank_statement(import.span.start, import.span.end);
                }
                let index = self.import(path);
                let from = format!("__ljos_imports[{index}]");
                let text = match (whole, names.is_empty()) {
                    (Some(whole), _) => format!("const {whole} = {from};"),
                    (None, false) => format!("const {{ {} }} = {from};", names.join(", ")),
                    (None, true) => format!("{from};"),
                };
                self.replace_keeping_lines(import.span, text);
            }
            Statement::ExportDeclaration(export) => {
                let declaration = &export.declaration;
                if self.type_only(declaration) {
                    return self.blank_statement(export.span.start, export.span.end);
                }
                self.blank(export.span.start, declaration.span().start);
                for name in declared_names(declaration) {
                    self.out.exports.push((name.clone(), name));
                }
                self.visit_declaration(declaration);
            }
            Statement::ExportNamedDeclaration(export) => {
                self.blank_statement(export.span.start, export.span.end);
                if export.export_kind == ImportOrExportKind::Type {
                    return;
                }
                for specifier in &export.specifiers {
                    let local = specifier.local.name();
                    if specifier.export_kind == ImportOrExportKind::Type
                        || self.types.contains(local.as_str())
                    {
                        continue;
                    }
                    self.out.exports.push((
                        specifier.exported.name().as_str().to_string(),
                        local.as_str().to_string(),
                    ));
                }
            }
            Statement::ExportFromDeclaration(export) => {
                self.blank_statement(export.span.start, export.span.end);
                let path = export.source.value.as_str();
                if export.export_kind == ImportOrExportKind::Type
                    || !self.reachable(export.source.span, path)
                {
                    return;
                }
                let specifiers: Vec<(String, String)> = export
                    .specifiers
                    .iter()
                    .filter(|s| s.export_kind != ImportOrExportKind::Type)
                    .map(|s| {
                        (
                            s.exported.name().as_str().to_string(),
                            s.local.name().as_str().to_string(),
                        )
                    })
                    .collect();
                if specifiers.is_empty() {
                    return;
                }
                let index = self.import(path);
                for (exported, local) in specifiers {
                    let read = format!("__ljos_imports[{index}][{}]", quoted(&local));
                    self.out.exports.push((exported, read));
                }
            }
            Statement::ExportAllDeclaration(export) => {
                if export.export_kind == ImportOrExportKind::Type {
                    return self.blank_statement(export.span.start, export.span.end);
                }
                self.fault(
                    export.span,
                    "`export *` gives names the importer cannot see here: export each by name (`export { name } from`)",
                );
            }
            Statement::ExportDefaultDeclaration(export) => {
                self.fault(
                    export.span,
                    "a module gives its names, not a default: export it by name (`export function name`)",
                );
            }
            Statement::TSExportAssignment(it) => {
                self.fault(
                    it.span,
                    "`export =` is CommonJS: export each name (`export const name`)",
                );
            }
            Statement::TSNamespaceExportDeclaration(it) => {
                self.blank_statement(it.span.start, it.span.end);
            }
            other => self.visit_statement(other),
        }
    }

    /// `import { t, later } from "@ljos/core"`: what `Ljos.Core` gives a QML
    /// file (docs/DIALECT.md §4.3), which the runtime holds for every
    /// module.
    fn core_import(&mut self, import: &ImportDeclaration<'_>) {
        let mut names = Vec::new();
        let specifiers: &[ImportDeclarationSpecifier<'_>] =
            import.specifiers.as_ref().map_or(&[], |s| s.as_slice());
        for specifier in specifiers {
            let ImportDeclarationSpecifier::ImportSpecifier(it) = specifier else {
                self.fault(
                    specifier.span(),
                    "`@ljos/core` gives its names, not a default nor a namespace: import them by name (`import { t } from \"@ljos/core\"`)",
                );
                return;
            };
            if it.import_kind == ImportOrExportKind::Type {
                continue;
            }
            let imported = it.imported.name();
            let local = it.local.name.as_str();
            if !ljos_front::names::CORE_GLOBALS.contains(&imported.as_str()) {
                self.fault(
                    it.imported.span(),
                    format!("`@ljos/core` has no `{imported}`"),
                );
                continue;
            }
            if imported.as_str() == local {
                names.push(local.to_string());
            } else {
                names.push(format!("{}: {local}", quoted_key(imported.as_str())));
            }
        }
        let text = if names.is_empty() {
            ";".to_string()
        } else {
            format!("const {{ {} }} = __ljos_core;", names.join(", "))
        };
        self.replace_keeping_lines(import.span, text);
    }

    /// The message macros `import` binds, when it is `@ljos/core`'s.
    fn core_macros(&mut self, import: &ImportDeclaration<'_>) {
        if import.import_kind == ImportOrExportKind::Type || import.source.value != CORE_MODULE {
            return;
        }
        let specifiers: &[ImportDeclarationSpecifier<'_>] =
            import.specifiers.as_ref().map_or(&[], |s| s.as_slice());
        for specifier in specifiers {
            if let ImportDeclarationSpecifier::ImportSpecifier(it) = specifier
                && it.import_kind != ImportOrExportKind::Type
                && it.imported.name() == it.local.name
                && ljos_front::names::CORE_GLOBALS.contains(&it.local.name.as_str())
                && MacroKind::named(&it.local.name).is_some()
            {
                self.macros.insert(it.local.symbol_id());
            }
        }
    }

    /// Whether `id` reads a macro `@ljos/core` gives.
    fn is_macro(&self, id: &IdentifierReference<'_>) -> bool {
        id.reference_id
            .get()
            .and_then(|reference| self.scoping.get_reference(reference).symbol_id())
            .is_some_and(|symbol| self.macros.contains(&symbol))
    }

    /// A macro call of a message, written where it is as the runtime's
    /// call that gives the text. One inside another's message is part of
    /// that one.
    fn message(&self, callee: &Expression<'_>, span: Span) -> bool {
        let Expression::Identifier(id) = callee else {
            return false;
        };
        self.is_macro(id) && !self.lowered.iter().any(|outer| outer.covers(span))
    }

    fn lower(&mut self, message: Result<MessageCall, MessageError>) {
        match message {
            Err(error) => self.fault(error.span, error.message),
            Ok(call) => {
                if let Some(lowering) = call.lowering() {
                    for (span, text) in lowering {
                        self.replace_keeping_lines(span, text);
                    }
                    self.lowered.push(call);
                }
            }
        }
    }

    /// A replacement on the first line of `span`, with its other lines kept
    /// as line breaks.
    fn replace_keeping_lines(&mut self, span: Span, text: String) {
        let breaks = self.source[span.start as usize..span.end as usize]
            .matches('\n')
            .count();
        self.replace(span, format!("{text}{}", "\n".repeat(breaks)));
    }

    /// A declaration that is only types, or only says what is elsewhere
    /// (`declare`), and leaves nothing to run.
    fn type_only(&self, declaration: &Declaration<'_>) -> bool {
        match declaration {
            Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_) => true,
            Declaration::VariableDeclaration(it) => it.declare,
            Declaration::FunctionDeclaration(it) => it.declare || it.body.is_none(),
            Declaration::ClassDeclaration(it) => it.declare,
            Declaration::TSEnumDeclaration(it) => it.declare,
            Declaration::TSNamespaceDeclaration(it) => it.declare,
            Declaration::TSExternalModuleDeclaration(it) => it.declare,
            Declaration::TSGlobalDeclaration(it) => it.declare,
            Declaration::TSImportEqualsDeclaration(_) => false,
        }
    }

    /// Blank each TypeScript modifier word between `start` and `end`, the
    /// text before a class member's name.
    fn blank_modifiers(&mut self, start: u32, end: u32) {
        const MODIFIERS: [&str; 7] = [
            "public",
            "private",
            "protected",
            "readonly",
            "override",
            "declare",
            "abstract",
        ];
        let text = &self.source[start as usize..end as usize];
        let mut at = 0usize;
        for word in text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')) {
            if MODIFIERS.contains(&word) {
                let from = start + at as u32;
                self.blank(from, from + word.len() as u32);
            }
            at += word.len() + 1;
        }
    }

    /// Blank the first `marks` character found between `start` and `end`:
    /// the `?` of an optional name, the `!` of a definite one.
    fn blank_mark(&mut self, start: u32, end: u32, marks: &[char]) {
        let text = &self.source[start as usize..end as usize];
        if let Some(at) = text.find(|c: char| marks.contains(&c)) {
            let at = start + at as u32;
            self.blank(at, at + 1);
        }
    }
}

impl<'a> Visit<'a> for Eraser<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if self.message(&it.callee, it.span)
            && let Some(message) = message::call_message_in(it, &|id| self.is_macro(id))
        {
            self.lower(message);
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
        if self.message(&it.tag, it.span)
            && let Some(message) = message::tagged_message_in(it, &|id| self.is_macro(id))
        {
            self.lower(message);
        }
        walk::walk_tagged_template_expression(self, it);
    }

    fn visit_import_meta(&mut self, it: &ImportMeta) {
        self.out.meta = true;
        self.replace_keeping_lines(it.span, META.to_string());
    }

    fn visit_await_expression(&mut self, it: &AwaitExpression<'a>) {
        self.out.awaits |= self.functions == 0;
        walk::walk_await_expression(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.out.awaits |= it.r#await && self.functions == 0;
        walk::walk_for_of_statement(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.functions += 1;
        walk::walk_function(self, it, flags);
        self.functions -= 1;
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        self.blank_arrow(it);
        self.functions += 1;
        walk::walk_arrow_function_expression(self, it);
        self.functions -= 1;
    }

    fn visit_declaration(&mut self, it: &Declaration<'a>) {
        if self.type_only(it) {
            let span = it.span();
            return self.blank_statement(span.start, span.end);
        }
        match it {
            Declaration::TSEnumDeclaration(it) => self.fault(
                it.span,
                "an `enum` is not only a type, and does not erase: write a union of strings (`type Mode = \"a\" | \"b\"`)",
            ),
            Declaration::TSNamespaceDeclaration(it) => self.fault(
                it.span,
                "a `namespace` is not only a type, and does not erase: write a module of its own",
            ),
            Declaration::TSExternalModuleDeclaration(it) => self.fault(
                it.span,
                "a `module` declaration is not only a type, and does not erase: write a module of its own",
            ),
            Declaration::TSGlobalDeclaration(it) => self.fault(
                it.span,
                "`global` is not only a type, and does not erase",
            ),
            Declaration::TSImportEqualsDeclaration(it) => self.fault(
                it.span,
                "`import =` is CommonJS: import by name (`import { name } from`)",
            ),
            other => walk::walk_declaration(self, other),
        }
    }

    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        if it.accessibility.is_some() || it.readonly || it.r#override {
            self.fault(
                it.span,
                "a parameter property is not only a type, and does not erase: assign the field in the constructor",
            );
        }
        if it.optional {
            let end = it
                .type_annotation
                .as_ref()
                .map_or(it.span.end, |annotation| annotation.span.start);
            self.blank_mark(it.pattern.span().end, end, &['?']);
        }
        walk::walk_formal_parameter(self, it);
    }

    fn visit_ts_this_parameter(&mut self, it: &TSThisParameter<'a>) {
        // `this: T, x` loses `this: T,`.
        let rest = &self.source[it.span.end as usize..];
        let comma = rest
            .find(|c: char| !c.is_whitespace())
            .filter(|at| rest[*at..].starts_with(','))
            .map_or(0, |at| at + 1);
        self.blank(it.span.start, it.span.end + comma as u32);
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        if it.r#abstract {
            let head = &self.source[it.span.start as usize..];
            if let Some(at) = head.find("abstract") {
                let at = it.span.start + at as u32;
                self.blank(at, at + "abstract".len() as u32);
            }
        }
        if let (Some(first), Some(last)) = (it.implements.first(), it.implements.last()) {
            let before = &self.source[..first.span.start as usize];
            let start = before
                .rfind("implements")
                .map_or(first.span.start, |at| at as u32);
            self.blank(start, last.span.end);
        }
        if let Some(parameters) = &it.type_parameters {
            self.visit_ts_type_parameter_declaration(parameters);
        }
        if let Some(heritage) = &it.heritage {
            self.visit_class_heritage(heritage);
        }
        self.visit_class_body(&it.body);
    }

    fn visit_class_element(&mut self, it: &ClassElement<'a>) {
        match it {
            ClassElement::MethodDefinition(method) => {
                if method.value.body.is_none()
                    || method.r#type == MethodDefinitionType::TSAbstractMethodDefinition
                {
                    return self.blank_statement(method.span.start, method.span.end);
                }
                self.blank_modifiers(method.span.start, key_start(&method.key));
                if method.optional {
                    self.blank_mark(
                        method.key.span().end,
                        method.value.params.span.start,
                        &['?'],
                    );
                }
            }
            ClassElement::PropertyDefinition(property) => {
                if property.declare
                    || property.r#type == PropertyDefinitionType::TSAbstractPropertyDefinition
                {
                    return self.blank_statement(property.span.start, property.span.end);
                }
                self.blank_modifiers(property.span.start, key_start(&property.key));
                if property.optional || property.definite {
                    let end = property
                        .type_annotation
                        .as_ref()
                        .map(|annotation| annotation.span.start)
                        .or_else(|| property.value.as_ref().map(|value| value.span().start))
                        .unwrap_or(property.span.end);
                    self.blank_mark(property.key.span().end, end, &['?', '!']);
                }
            }
            ClassElement::AccessorProperty(property) => {
                self.blank_modifiers(property.span.start, key_start(&property.key));
                if property.definite {
                    let end = property
                        .type_annotation
                        .as_ref()
                        .map_or(property.span.end, |annotation| annotation.span.start);
                    self.blank_mark(property.key.span().end, end, &['!']);
                }
            }
            ClassElement::TSIndexSignature(signature) => {
                return self.blank_statement(signature.span.start, signature.span.end);
            }
            ClassElement::StaticBlock(_) => {}
        }
        walk::walk_class_element(self, it);
    }

    fn visit_ts_type_annotation(&mut self, it: &TSTypeAnnotation<'a>) {
        self.blank(it.span.start, it.span.end);
    }

    fn visit_ts_type_parameter_declaration(&mut self, it: &TSTypeParameterDeclaration<'a>) {
        self.blank(it.span.start, it.span.end);
    }

    fn visit_ts_type_parameter_instantiation(&mut self, it: &TSTypeParameterInstantiation<'a>) {
        self.blank(it.span.start, it.span.end);
    }

    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        self.blank_last(it.expression.span().end, it.span.end);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_satisfies_expression(&mut self, it: &TSSatisfiesExpression<'a>) {
        self.blank_last(it.expression.span().end, it.span.end);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_non_null_expression(&mut self, it: &TSNonNullExpression<'a>) {
        self.blank(it.expression.span().end, it.span.end);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_type_assertion(&mut self, it: &TSTypeAssertion<'a>) {
        self.blank(it.span.start, it.expression.span().start);
        self.visit_expression(&it.expression);
    }
}

/// Where a class member's name starts, with the `[` of a computed one.
fn key_start(key: &PropertyKey<'_>) -> u32 {
    key.span().start
}

/// The names a declaration that runs binds at the module's top level.
fn declared_names(declaration: &Declaration<'_>) -> Vec<String> {
    match declaration {
        Declaration::VariableDeclaration(it) => it
            .declarations
            .iter()
            .flat_map(|d| d.id.get_binding_identifiers())
            .map(|id| id.name.as_str().to_string())
            .collect(),
        Declaration::FunctionDeclaration(it) => it
            .id
            .iter()
            .map(|id| id.name.as_str().to_string())
            .collect(),
        Declaration::ClassDeclaration(it) => it
            .id
            .iter()
            .map(|id| id.name.as_str().to_string())
            .collect(),
        _ => Vec::new(),
    }
}

fn quoted(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    out.push('"');
    for c in name.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A name as the key of an object pattern: bare when it is an identifier.
fn quoted_key(name: &str) -> String {
    let identifier = name
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    if identifier {
        name.to_string()
    } else {
        quoted(name)
    }
}

/// `text` with a space for every character but its line breaks.
fn blanked(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\n' || c == '\r' { c } else { ' ' })
        .collect()
}

/// `source` with the edits made, what is erased `blanked`. An edit inside
/// one already made is part of it.
fn apply(source: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|edit| (edit.span.start, std::cmp::Reverse(edit.span.end)));
    let mut out = String::with_capacity(source.len());
    let mut at = 0usize;
    for edit in edits {
        let (start, end) = (edit.span.start as usize, edit.span.end as usize);
        if end <= at || end > source.len() {
            continue;
        }
        let start = start.max(at);
        out.push_str(&source[at..start]);
        match edit.text {
            Some(text) => out.push_str(&text),
            None => out.push_str(&blanked(&source[start..end])),
        }
        at = end;
    }
    out.push_str(&source[at..]);
    out
}

#[cfg(test)]
mod differential;

#[cfg(test)]
mod tests {
    use super::*;

    fn erased(source: &str) -> Erased {
        erase("logic/filter.ts", source)
    }

    /// What oxc's parse of `source` says: whether, read as either, it is
    /// a module (an import or export declaration, `import.meta`, an await
    /// at its top level) or a script.
    fn parsed_as_module(source: &str) -> bool {
        parsed(source, SourceType::unambiguous()).0
    }

    /// Whether oxc's parse of `source` as `kind` reads a module, and
    /// whether it parses with no error.
    fn parsed(source: &str, kind: SourceType) -> (bool, bool) {
        let text = crate::script::without_directives(source);
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &text, kind).parse();
        (
            parsed.program.source_type.is_module(),
            parsed.diagnostics.is_empty(),
        )
    }

    /// Whether oxc reads `source` as a module, when its reading is one to
    /// hold the shared rule to: when it parses with no error, both
    /// unambiguously and as what that reads it as, or when the only error
    /// is a `for await` at the top level of a program that parses as a
    /// module, which oxc's unambiguous parse keeps a script
    /// (`a_top_level_for_await_is_a_module_where_oxc_refuses_a_script`).
    /// Of a program that is broken otherwise, it says nothing.
    pub(super) fn oxc_reads(source: &str) -> Option<bool> {
        let text = crate::script::without_directives(source);
        let allocator = Allocator::default();
        let result = Parser::new(&allocator, &text, SourceType::unambiguous()).parse();
        if result.diagnostics.is_empty() {
            // The unambiguous parse rewinds a statement it has read once it
            // meets a module's syntax, and its errors from before can be
            // lost with it (`function f() { await() }\nimport.meta`, or an
            // unclosed `{`, read clean). So its reading counts only where
            // a parse as what it read agrees.
            let module = result.program.source_type.is_module();
            let kind = if module {
                SourceType::mjs()
            } else {
                SourceType::script()
            };
            return parsed(source, kind).1.then_some(module);
        }
        let for_await = result.diagnostics.iter().all(|diagnostic| {
            diagnostic
                .message
                .starts_with("`for await` loops are only allowed")
        });
        (for_await && parsed(source, SourceType::mjs()) == (true, true)).then_some(true)
    }

    /// Whether `source` is a valid `kind`, its early errors counted: oxc's
    /// parser leaves some of them, an `await` in an async arrow function's
    /// parameters among them, to its semantic checks.
    fn valid(source: &str, kind: SourceType) -> bool {
        let text = crate::script::without_directives(source);
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &text, kind).parse();
        parsed.diagnostics.is_empty()
            && SemanticBuilder::new()
                .with_check_syntax_error(true)
                .build(&parsed.program)
                .diagnostics
                .is_empty()
    }

    /// Every `.js` and `.mjs` file in the checkout and every `js` block in
    /// a feature file, which are what the scanner is held to.
    fn javascript_sources() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name();
                if matches!(name.to_str(), Some("node_modules" | "target" | ".git")) {
                    continue;
                }
                if path.is_dir() {
                    walk(&path, out);
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let shown = path.display().to_string();
                match path.extension().and_then(|e| e.to_str()) {
                    Some("js" | "mjs") => out.push((shown, text)),
                    Some("feature") => {
                        for (n, block) in text.split("\"\"\"js\n").skip(1).enumerate() {
                            let body = block.split("\"\"\"").next().unwrap_or_default();
                            out.push((format!("{shown} js block {}", n + 1), body.to_owned()));
                        }
                    }
                    _ => {}
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut out = Vec::new();
        for dir in [
            "features", "crates", "corpus", "editors", "bench", "examples",
        ] {
            walk(&root.join(dir), &mut out);
        }
        out
    }

    /// Programs that tell a module from a script only where brackets,
    /// lines and regular expressions are read as a parser reads them. Each
    /// is valid as what oxc reads it as, so that the reading is the
    /// program's and not an error's.
    const PROGRAMS: &[&str] = &[
        // Declarations, and what only names them.
        "import { twice } from \"./helper.js\"\n",
        "export default 1",
        "const a = 1\nexport { a }",
        "if (a) { b() }\nexport const x = 1",
        "let r = /[/]import/g; export const x = r",
        "var x = i++ / 2; var s = '/'; export const y = x",
        ".pragma library\n.import \"other.js\" as Other\nvar a = Other.export",
        "var s = \"import x from 'y'\"",
        "// import x from 'y'\nvar a = 1",
        "var t = `${`export ${1}`}`",
        "var r = /import x from/",
        "import('./m.js').then(m => m)",
        "import('./m.js')\nawait f()",
        "const url = import.meta",
        "function here() { return import.meta.url }",
        "class C { import() {} export() {} }",
        "var o = { await: 1, import: 2 }\nvar x = o.await",
        "var o = { get await() { return 1 } }",
        "class C { await() {} }",
        // What may follow an `await` for it to be one.
        "const data = await load()",
        "if (ready) { await settle() }",
        "var await = 1; await + 1",
        "await(1)",
        "await\nf()",
        "await new Promise(r => r())",
        "await true",
        "await this",
        "await function () {}",
        "await class {}",
        "await typeof x",
        "var await = 1; await - 1",
        "var await = String; await`x`",
        "var await = 4, x = 2, g = 1; var y = await /x/g",
        "var caf\u{e9} = 1; await caf\u{e9}",
        "await: for (;;) break await",
        // `await using` is also two of a script's names, so it is not
        // what tells a module.
        "await using x = f()",
        // Where a line ends a statement, and where it does not.
        "const f = async () => 1\nawait f()",
        "const f = async () => 1\n{ await Promise.resolve(1) }",
        "const f = () => function() {}\nawait Promise.resolve(1)",
        "const f = () => {}\nawait f()",
        "function init() {}\ninit()\n{ await Promise.resolve(1) }",
        "let a = b\n(c)\nawait d()",
        "var x = y\n++z\nawait w",
        "x\n!await y",
        "x = { a: 1 }\n{ await f() }",
        "if (a) b()\nelse { await c() }",
        "const f = async x => x\n  .then(async y => await y)",
        "const f = async () => g\n`${await 1}`",
        "const f = async () => 1\n[await 1]",
        "const f = async () => function () {}\n(await g())",
        "var async = 1\nasync\nfunction f() {}\n/await x/.exec(y)",
        // A `/` after `)`, `}` or a keyword: a division or a regular
        // expression.
        "if (a) /await b/.test(c)",
        "function read() { if (true) /import.meta/.test(\"\") }\nvar count = 2",
        "function read() { if (true) /await foo/.test(\"\") }\nvar count = 2",
        "while (a) /export {}/.exec(b)",
        "for (;;) /await x/.exec(b)",
        "if (a) {} /await b/g.exec(c)",
        "var f = function () {} / 2; export const x = f",
        "var f = function () {}\n/await x/g.exec(y)",
        "function f() {}\n/await x/.exec(y)",
        "async function f() {}\n/await x/.exec(y)",
        "const C = class {}\n/await x/g.exec(y)",
        "class C {}\n/await x/.exec(y)",
        "var x = a\n/await b/g.exec(c)",
        "x = y\n/import.meta/g.test(z)",
        "var r = a / await / b",
        "let s = typeof /await x/",
        "do /await x/.exec(y); while (0)",
        "switch (a) { case /await b/.source: }",
        "throw /await x/",
        "a = b ? /await x/ : /await y/",
        "a: /await b/.exec(c)",
        // Computed keys are read where their class or object is.
        "class C { [await Promise.resolve(\"x\")]() {} }",
        "class C { static [await k] = 1 }",
        "class C { get [await k]() { return 1 } }",
        "class C { m() {} [await k]() {} }",
        "class C extends (await base()) {}",
        "const C = class { [await k] = function () {} }",
        "const o = { [await k]: 1 }",
        "class C { async [k]() { await this.n() } }",
        "const o = { async [k]() { await x } }",
        "class C { static async m() { await 1 } }",
        "class C { static { var a = 1 } }",
        "class C { x = () => 1\n async m() { await this.n() } }",
        // Arrow functions' bodies.
        "async function f() { await g() }",
        "const f = async () => await g()",
        "const f = async x =>\n  await g(x)",
        "const f = async x => await g(x), y = await h()",
        "const f = c ? async x => await x : await g()",
        "const f = c ? async x => await x : 1",
        "const f = async (a = 1) => { await a }",
        "const f = async x => x ? await x : 0",
        "f(async () => await g())\nawait h()",
        "const f = async () => ({ a: await g() })",
        "p.then(async () => { await x })",
        // Classes and objects.
        "class C { async m() { await this.n() } }",
        "class C {}\nawait C.load()",
        "const C = class { async m() { await 1 } }\nvar x = 1",
        "var o = { async m() { await this.n() } }",
        "var o = c ? 1 : { async m() { await this.n() } }",
        "class C extends D { async m() { for await (const x of y) {} } }",
        // Labels and blocks.
        "outer: for (const x of xs) { await x }",
        "a: { await b }",
        "switch (a) { case 1: { await b() } }",
        "do { await a() } while (b)",
        // Templates.
        "const t = `${await f()}`",
        "const t = `${`${await f()}`}`",
        "const t = `await ${x} import.meta`",
        "const t = `${x}` / await / y",
        "tag`a`\nawait f()",
        "const t = `${ function () { return 1 } }`\nawait f()",
        "const f = async () => `${1}`\nawait f()",
        // U+2028 and U+2029 end lines; U+00A0 and U+FEFF are spaces.
        "var await = 1; await \u{2028} f()",
        "var await = 1; await /* \u{2028} */ f()",
        "var await = 1; await // a comment\u{2028}f()",
        "var await = 1; await\u{a0}+ 1",
        "\u{feff}var await = 1; await\u{feff}- 1",
        "const f = async () => 1\u{2028}await f()",
        "var a = 1;\u{a0}await\u{a0}f()",
        "// a comment\u{2029}export const x = 1",
        "var s = '\u{2028}'; export const x = s",
        "var r = /a/\u{2028}await f()",
        // Parameters: `import.meta` is a module's in each of them, and an
        // async function's own `await` is no top level's.
        "const f = async (a = import.meta) => a",
        "const f = async ({ a = import.meta.url }) => a",
        "const f = async ({ [import.meta.url]: a }) => a",
        "const f = async (...[a = import.meta]) => a",
        "async function f(a = import.meta) {}",
        "var o = { async m({ a = import.meta }) {} }",
        "class C { static async m(...[a = import.meta]) {} }",
        "function f(a = import.meta) {}",
        "class C { static { function f(a = import.meta) {} } }",
        "const f = async a => await a",
        "async function f(a = async () => await b) {}",
        "const f = async (a = async () => { for await (const x of y) {} }) => a",
        "var async = f; async(a = await b)",
        "var async = f; async(await b)",
        "var o = { async: f }; o.async(a = await b)",
        // A class's heritage is read before its body: a class or a
        // function there has a body of its own.
        "class C extends (class {}) { async m() { await work() } }",
        "class C extends class {} { async m() { await work() } }",
        "class C extends function () {} { async m() { await work() } }",
        "class C extends (class extends function () {} {}) { m() { await\nx } }",
        // `let`, `of`, `yield` and `await` are names where they are read as
        // names, and a `/` after a name divides.
        "var let = 8; var n = let / /import.meta/.test(\"\")",
        "const of = 8; const n = of / import.meta.url.length",
        "var yield = 8; var n = yield / /import.meta/.test(\"\")",
        "function* g() { yield /import.meta/.test(\"\") }",
        "function f() { var await = 8; return await / /import.meta/.test(\"\") }",
        "async function f() { await /import.meta/.test(\"\") }",
        "for (let of of /import.meta/g) {}",
        "let\nx = /import.meta/",
        // A line after `return`, `break` or `continue` ends the statement,
        // as it does after a declared name with no initializer.
        "function f() { return\n{} /import.meta/.test(\"\") }",
        "function f() { return /import.meta/ }",
        "for (;;) { break\n/import.meta/.test(\"\") }",
        "for (;;) { continue\n/import.meta/.test(\"\") }",
        "l: for (;;) { break l\n/import.meta/.test(\"\") }",
        "var count\n/import.meta/.test(t);",
        "let a, b\n/import.meta/.test(t);",
        "var a = b\n/import.meta/g",
        // `of` starts a statement on a line of its own.
        "const f = () => 1\nof(await work())",
        "for (const x\nof /import.meta/g) {}",
        // A backslash and the line that ends after it go on with a string.
        "var s = \"abc\\\r\nimport.meta\"",
        "var s = 'abc\\\r\nawait x'",
        // Found by the made programs (`differential`): a declaration nested
        // in a block is a module's, if a broken one's, a `case`'s `:` ends
        // an arrow's body, and a prefix `++` is no value: `++let` names.
        "try { export { a } } catch (e) {}",
        "do { import d from './m.js' } while (a)",
        "function f() { export { a } }",
        "class C { static { export { a } } }",
        "switch (a) { case () => a: import d from './m.js' }",
        "switch (a) { case async () => a: await x }",
        "++let\nlet a\n/export {}/.test(s)",
    ];

    /// Programs that are errors both as a script and as a module, so that
    /// only what oxc's unambiguous parse makes of them is compared: an
    /// `await` or a `for await` in every place a parameter list has
    /// (defaults, destructuring's defaults and computed keys, a rest), of
    /// every kind of function. Where a function is async, its parameters'
    /// `await` is its own and no top level's; where it is not, oxc reads
    /// an `await b` there as a top-level await that makes a module, as it
    /// does in a class's field, which no `await` reaches.
    const BROKEN_PROGRAMS: &[&str] = &[
        // Async arrow functions.
        "const f = async (a = await b) => a",
        "const f = async ({ a = await b }) => a",
        "const f = async ([a = await b]) => a",
        "const f = async ({ [await k]: a }) => a",
        "const f = async (a, b = (await c)) => a",
        "const f = async (a = [await b]) => a",
        "f(async (a = await b) => a)",
        "const f = async (a = await b)\n=> a",
        "const f = async\n(a = await b) => a",
        "const f = async await => 1",
        "var async = f; async(x => await x)",
        // Async functions and methods.
        "async function f(a = await b) {}",
        "async function f({ a = await b }) {}",
        "async function f([a = await b]) {}",
        "async function f({ [await k]: a }) {}",
        "const f = async function (a = await b) {}",
        "async function* g(a = await b) {}",
        "var o = { async m(a = await b) {} }",
        "var o = { async *m({ a = await b }) {} }",
        "var o = { async 'm'(a = await b) {} }",
        "class C { async m(a = await b) {} }",
        "class C { static async m({ [await k]: a }) {} }",
        "class C { async #m(a = await b) {} }",
        "class C { async *m(a = await b) {} }",
        // Functions, methods, getters and setters that are not async.
        "function f(a = await b) {}",
        "function f({ a = await b }) {}",
        "function* g(...[a = await b]) {}",
        "const f = (a = await b) => a",
        "const f = ({ [await k]: a }) => a",
        "var o = { m(a = await b) {} }",
        "var o = { get x() { return 1 }, set x(a = await b) {} }",
        "class C { m({ a = await b }) {} }",
        "class C { static set x([a = await b]) {} }",
        "var o = { async(a = await b) {} }",
        "class C { async\n m(a = await b) {} }",
        "var async = f; async(a = await b",
        // One inside another.
        "const f = async (a = (b = await c) => b) => a",
        "const f = async (a = function (b = await c) {}) => a",
        "async function f(a = function (b = await c) {}) {}",
        "async function f(a = (b = await c) => b) {}",
        "var o = { async m(a = { n(b = await c) {} }) {} }",
        "const f = async (a = class { [await k] = 1 }) => a",
        "const f = async (a = class { x = await y }) => a",
        // A class's static block.
        "class C { static { function f(a = await b) {} } }",
        "class C { static { (a = await b) => a } }",
        "class C { static { async (a = await b) => a } }",
        "class C { static { var o = { m(a = await b) {} } } }",
        // `for await`, which a parameter list holds only in a body.
        "function f(a = () => { for await (const x of y) {} }) {}",
        "const f = async (a = () => { for await (const x of y) {} }) => a",
        "async function f({ a = function () { for await (const x of y) {} } }) {}",
        "var o = { async m({ [(() => { for await (const x of y) {} })()]: a }) {} }",
        "const f = (...[a = () => { for await (const x of y) {} }]) => a",
        // `import.meta` beside them.
        "const f = async (a = import.meta, b = await c) => a",
        "async function f({ [import.meta.url]: a }, b = await c) {}",
    ];

    #[test]
    fn the_shared_rule_reads_a_js_file_as_the_parser_does() {
        let sources = javascript_sources();
        // How many files there are depends on the checkout: CI's has no
        // corpus submodules. The features' blocks are always there.
        assert!(
            sources.iter().any(|(name, _)| name.contains(" js block ")),
            "found no `\"\"\"js` block in features/ among {} sources",
            sources.len()
        );
        let programs = PROGRAMS.iter().filter_map(|program| {
            let (module, clean) = parsed(program, SourceType::unambiguous());
            let reads = has_module_syntax(program);
            (reads != module || !clean).then(|| {
                format!("program: {program:?}: read as a module: {reads}, by oxc: {module}, clean: {clean}")
            })
        });
        let differ: Vec<_> = programs
            .chain(
                sources
                    .into_iter()
                    // A broken file is held to what oxc's parse makes of
                    // it, but for a top-level `for await`, which oxc keeps a
                    // script and a module reads.
                    .filter(|(_, text)| {
                        has_module_syntax(text)
                            != oxc_reads(text).unwrap_or_else(|| parsed_as_module(text))
                    })
                    .map(|(name, text)| format!("{name}: {text:?}")),
            )
            .collect();
        assert!(differ.is_empty(), "{differ:#?}");
    }

    /// More of them, where an `await` is in a rest element's pattern: as
    /// much an error (V8 refuses each, as a script and as a module), but
    /// one oxc's semantic checks let pass, so only the reading is held.
    const BROKEN_PROGRAMS_OXC_LETS_PASS: &[&str] = &[
        "const f = async (...[a = await b]) => a",
        "const f = async (...{ [await k]: a }) => a",
        "async function f(...[a = await b]) {}",
        "var o = { async [k](...[a = await b]) {} }",
        "var o = { async m(...[a = import.meta, b = await c]) {} }",
    ];

    #[test]
    fn the_shared_rule_reads_a_broken_program_as_the_parser_does() {
        let broken = BROKEN_PROGRAMS.iter().map(|program| (program, true));
        let passed = BROKEN_PROGRAMS_OXC_LETS_PASS
            .iter()
            .map(|program| (program, false));
        let differ: Vec<_> = broken
            .chain(passed)
            .filter_map(|(program, checked)| {
                let script = checked && valid(program, SourceType::script());
                let module = checked && valid(program, SourceType::mjs());
                let by_oxc = parsed_as_module(program);
                let reads = has_module_syntax(program);
                (reads != by_oxc || script || module).then(|| {
                    format!(
                        "program: {program:?}: read as a module: {reads}, by oxc: {by_oxc}, \
                         clean as a script: {script}, as a module: {module}"
                    )
                })
            })
            .collect();
        assert!(differ.is_empty(), "{differ:#?}");
    }

    /// A `for await` at the top level is valid only in a module, but oxc's
    /// unambiguous parse keeps the file a script and refuses it. Ljós
    /// reads it as a module, which it parses as.
    #[test]
    fn a_top_level_for_await_is_a_module_where_oxc_refuses_a_script() {
        let program = "for await (const x of xs) {}";
        assert!(has_module_syntax(program));
        assert_eq!(parsed(program, SourceType::unambiguous()), (false, false));
        assert_eq!(parsed(program, SourceType::mjs()), (true, true));
        // The corpus and the made programs exempt that one error alone.
        assert_eq!(oxc_reads(program), Some(true));
        assert_eq!(
            oxc_reads("function f() { for await (const x of xs) {} }"),
            None
        );
        assert_eq!(oxc_reads("for await (const x of xs) {}\nvar 1"), None);
    }

    #[test]
    fn import_meta_is_read_from_the_module_s_own_object() {
        let source = "export const here = import.meta.url\nfunction f() { return import.meta }\n";
        let out = erase("logic/place.mjs", source);
        assert!(out.faults.is_empty(), "{:?}", out.faults);
        assert!(out.meta);
        // The same width, so every column after it stays where it was.
        assert_eq!(META.len(), "import.meta".len());
        for (n, line) in source.lines().enumerate() {
            let erased = out.text.lines().nth(n).unwrap_or_default();
            assert_eq!(
                erased.find(META),
                line.find("import.meta"),
                "{:?}",
                out.text
            );
            assert_eq!(erased.len(), line.len(), "{:?}", out.text);
        }
        assert!(!erase("logic/plain.mjs", "export const a = 1\n").meta);
    }

    #[test]
    fn only_an_await_outside_every_function_makes_the_module_wait() {
        for (source, awaits) in [
            ("export const a = await Promise.resolve(1)\n", true),
            (
                "let n = 0\nfor await (const x of [1]) n += x\nexport { n }\n",
                true,
            ),
            ("if (true) { await 0 }\nexport const a = 1\n", true),
            ("export async function f() { await 0 }\n", false),
            (
                "export const f = async () => { for await (const x of []) {} }\n",
                false,
            ),
            ("export class C { async m() { await 0 } }\n", false),
            // A class's computed keys and heritage are read where the class
            // is; a field's arrow is a function of its own.
            (
                "export class C { [await Promise.resolve(\"m\")]() {} }\n",
                true,
            ),
            (
                "class B {}\nexport class C extends (await Promise.resolve(B)) {}\n",
                true,
            ),
            ("export class C { f = async () => { await 0 } }\n", false),
            ("export const o = { async [\"m\"]() { await 0 } }\n", false),
            ("export const a: number = await Promise.resolve(1)\n", true),
        ] {
            let key = if source.contains(": number") {
                "logic/a.ts"
            } else {
                "logic/a.mjs"
            };
            let out = erase(key, source);
            assert!(out.faults.is_empty(), "{source}: {:?}", out.faults);
            assert_eq!(out.awaits, awaits, "{source}");
        }
    }

    #[test]
    fn an_mjs_module_is_read_as_javascript() {
        // In TypeScript `a < b > (c)` is a call with a type argument; in
        // JavaScript it is two comparisons, and erasing must keep them.
        let source = "export const f = (a, b, c) => a < b > (c)\n";
        let out = erase("logic/compare.mjs", source);
        assert!(out.faults.is_empty(), "{:?}", out.faults);
        assert!(out.text.ends_with("=> a < b > (c)\n"), "{:?}", out.text);
    }

    #[test]
    fn typescript_in_an_mjs_module_is_a_fault() {
        let out = erase("logic/typed.mjs", "export const n: number = 1\n");
        assert_eq!(out.faults.len(), 1, "{:?}", out.faults);
        assert!(
            erase("logic/typed.ts", "export const n: number = 1\n")
                .faults
                .is_empty()
        );
    }

    #[test]
    fn types_erase_to_blanks_and_lines_stay_put() {
        let out = erased(
            "export interface Row { tag: string }\n\
             export type Tag = \"a\" | \"b\"\n\
             export function only<T>(tag: Tag, rows?: readonly Row[]): number {\n\
             \x20 return (rows ?? []).filter((r: Row) => r.tag === tag).length as number\n\
             }\n\
             export const label = \"x\" satisfies string\n\
             const n = label!\n",
        );
        assert!(out.faults.is_empty(), "{:?}", out.faults);
        let lines: Vec<&str> = out.text.lines().collect();
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[0].trim(), ";");
        assert_eq!(lines[1].trim(), ";");
        assert_eq!(
            lines[2].split_whitespace().collect::<Vec<_>>().join(" "),
            "function only (tag , rows ) {"
        );
        assert_eq!(lines[2].find("tag"), Some("export function only<T>(".len()));
        assert_eq!(
            lines[3].split_whitespace().collect::<Vec<_>>().join(" "),
            "return (rows ?? []).filter((r ) => r.tag === tag).length"
        );
        assert_eq!(lines[5].trim(), "const label = \"x\"");
        assert_eq!(lines[6].trim(), "const n = label");
        let exports: Vec<&str> = out.exports.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(exports, ["only", "label"]);
    }

    #[test]
    fn an_arrow_s_types_over_lines_leave_an_arrow() {
        for (written, runs) in [
            (
                "const f = (a: number): {\n  x: number\n} => ({ x: a })",
                "const f = (a············\n···········\n) => ({ x: a })",
            ),
            (
                "const f = async <\n  T\n>(a: T): Promise<T> => a",
                "const f = async (\n···\n··a···)············ => a",
            ),
            ("const f = (): T => 1", "const f = ()··· => 1"),
        ] {
            let out = erased(written);
            assert!(out.faults.is_empty(), "{:?}", out.faults);
            assert_eq!(out.text, runs.replace('·', " "));
            assert!(parsed(&out.text, SourceType::mjs()).1, "{}", out.text);
        }
    }

    #[test]
    fn a_statement_a_type_ends_does_not_run_on_into_the_next_line() {
        for next in ["[1].length", "(g)()", "`x`.length"] {
            for kind in ["as", "satisfies"] {
                assert_eq!(
                    erased(&format!("let b = a {kind} T // why\n{next}\n")).text,
                    format!("let b = a;{} // why\n{next}\n", " ".repeat(kind.len() + 2))
                );
            }
        }
        assert_eq!(
            erased("let b = a satisfies T\n+ 1\n").text,
            format!("let b = a{}\n+ 1\n", " ".repeat(12))
        );
    }

    #[test]
    fn imports_become_what_the_runtime_hands_over() {
        let out = erased(
            "import { only, type Row, label as name } from \"./other.ts\"\n\
             import * as Other from \"./other.ts\"\n\
             import type { Tag } from \"../types.ts\"\n\
             import \"./side.js\"\n\
             export { only as just }\n\
             export type { Row }\n\
             export { label } from \"./other.ts\"\n",
        );
        assert!(out.faults.is_empty(), "{:?}", out.faults);
        let lines: Vec<&str> = out.text.lines().collect();
        assert_eq!(lines[0], "const { only, label: name } = __ljos_imports[0];");
        assert_eq!(lines[1], "const Other = __ljos_imports[0];");
        assert_eq!(lines[2].trim(), ";");
        assert_eq!(lines[3], "__ljos_imports[1];");
        let keys: Vec<&str> = out.imports.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["logic/other.ts", "logic/side.js"]);
        assert_eq!(
            out.exports,
            [
                ("just".to_string(), "only".to_string()),
                (
                    "label".to_string(),
                    "__ljos_imports[0][\"label\"]".to_string()
                ),
            ]
        );
    }

    #[test]
    fn classes_lose_their_modifiers_and_signatures() {
        let out = erased(
            "export abstract class Box<T> implements Thing {\n\
             \x20 private readonly size?: number\n\
             \x20 count!: number\n\
             \x20 abstract area(): number\n\
             \x20 grow(this: Box<T>, by: number): void { this.count = by }\n\
             }\n",
        );
        assert!(out.faults.is_empty(), "{:?}", out.faults);
        let words = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
        let lines: Vec<&str> = out.text.lines().collect();
        assert_eq!(words(lines[0]), "class Box {");
        assert_eq!(words(lines[1]), "size");
        assert_eq!(words(lines[2]), "count");
        assert_eq!(words(lines[3]), ";");
        assert_eq!(words(lines[4]), "grow( by ) { this.count = by }");
    }

    #[test]
    fn a_statement_erased_does_not_join_its_neighbours() {
        // Without a semicolon, the line before a type would run on into the
        // line after it, `f(1)`, where TypeScript reads two statements.
        let out = erased(
            "const f = (n: number) => n\n\
             export const a = f\n\
             type T = number\n\
             (1)\n\
             interface I { n: number }\n\
             [a].length\n",
        );
        assert!(out.faults.is_empty(), "{:?}", out.faults);
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &out.text, SourceType::mjs()).parse();
        assert!(parsed.diagnostics.is_empty(), "{}", out.text);
        // `const f`, `const a`, `(1)` and `[a].length`, with the empty
        // statements the types left.
        let real: Vec<_> = parsed
            .program
            .body
            .iter()
            .filter(|s| !matches!(s, Statement::EmptyStatement(_)))
            .collect();
        assert_eq!(real.len(), 4, "{}", out.text);
        let lines: Vec<&str> = out.text.lines().collect();
        assert_eq!(lines[2].len(), "type T = number".len());
        assert_eq!(lines[2].trim(), ";");
    }

    #[test]
    fn what_does_not_erase_is_refused() {
        let out = erased(
            "export enum Mode { A }\n\
             namespace N { export const a = 1 }\n\
             export default function f() {}\n\
             import x from \"./x.ts\"\n\
             import { y } from \"lodash\"\n\
             class C { constructor(private n: number) {} }\n\
             declare enum Quiet { B }\n",
        );
        let messages: Vec<&str> = out.faults.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(messages.len(), 6, "{messages:?}");
        assert!(messages[0].contains("`enum`"));
        assert!(messages[1].contains("`namespace`"));
        assert!(messages[2].contains("not a default"));
        assert!(messages[3].contains("not a default"));
        assert!(messages[4].contains("`lodash`"));
        assert!(messages[5].contains("parameter property"));
    }
}
