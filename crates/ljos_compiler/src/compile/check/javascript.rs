//! The JavaScript files a file of Ljós's API imports (docs/DIALECT.md
//! §5.1, `js-script`).
//!
//! A classic script is Qt's JavaScript, which the checker does not hold
//! to the subset: what it calls is typed only through the declarations
//! beside it (`ts-boundary`), and what it does is not looked at. So a
//! file of Ljós's API that imports one is told so where it imports it,
//! as a warning, since a script may be what a project has not rewritten
//! yet. What the subset leaves out because Ljós has its own way to do it
//! is still looked for in each script the file reaches, directly or
//! through another's `.import` or ECMAScript `import`: `XMLHttpRequest`,
//! whose way is `fetch`.
//! DECISION: that is an error, as it is in the file itself, so a request
//! moved into a script is not let by.

use ljos_front::{TypeOracle, project};
use ljos_syntax::{
    Allocator, Span,
    ast::{LjosDocument, LjosImportSource},
};
use oxc_ast::ast::{IdentifierReference, Statement};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::SourceType;

use super::super::{Compiler, Lines};
use crate::{CheckedModule, Code, Diagnostic, script::module as erase};

/// Says each classic script `document` imports, and holds each script it
/// reaches to what the subset leaves out.
pub(in crate::compile) fn javascript<'a, O: TypeOracle>(
    compiler: &mut Compiler<'_, 'a, '_, O>,
    document: &LjosDocument<'a>,
) {
    let project = compiler.project;
    let mut scripts: Vec<String> = Vec::new();
    for import in &document.imports {
        let LjosImportSource::Path(path) = &import.source else {
            continue;
        };
        if !project::is_script(path) || erase::is_module(path) {
            continue;
        }
        let at = quoted(compiler.source, import.span);
        let span = compiler.span(at);
        // In its place among the file's findings, which are in order.
        let at = compiler
            .diagnostics
            .iter()
            .position(|d| (d.span.line, d.span.column) > (span.line, span.column))
            .unwrap_or(compiler.diagnostics.len());
        compiler
            .diagnostics
            .insert(at, Diagnostic::warning(Code::JsScript, said(path), span));
        let key = project.front().import_dir(compiler.key, path);
        if !scripts.contains(&key) {
            scripts.push(key);
        }
    }
    let mut next = 0;
    while next < scripts.len() {
        let key = scripts[next].clone();
        next += 1;
        let Some(source) = project.script(&key) else {
            continue;
        };
        let directory = project::directory(&key);
        let (found, imported) = left_out(&key, source);
        let imports = crate::script::script_imports(source)
            .chain(imported.iter().map(String::as_str))
            .filter(|path| project::is_script(path) && !erase::is_module(path));
        for path in imports {
            let reached = project::join(directory, path);
            if !scripts.contains(&reached) {
                scripts.push(reached);
            }
        }
        // A script with nothing to say is not one more file of the report.
        if found.is_empty() || compiler.modules.iter().any(|m| m.key == key) {
            continue;
        }
        let lines = Lines::new(source);
        let diagnostics = found
            .into_iter()
            .map(|span| {
                Diagnostic::error(
                    Code::TsForbidden,
                    "`XMLHttpRequest` is not in Ljós's API: use `fetch`".to_owned(),
                    lines.at(source, span),
                )
            })
            .collect();
        compiler.modules.push(CheckedModule { key, diagnostics });
    }
}

/// What is said of an import of the script at `path`.
fn said(path: &str) -> String {
    let stem = path
        .strip_suffix(".mjs")
        .or_else(|| path.strip_suffix(".js"))
        .unwrap_or(path);
    format!(
        "`{path}` is JavaScript, which ljos check does not hold to Ljós's API: write it as \
         `{stem}.ts`, which it holds as it holds this file"
    )
}

/// The path of the import at `span`, from its opening quote: an import's
/// span starts at `import`.
fn quoted(source: &str, span: Span) -> Span {
    let text = source
        .get(span.start as usize..span.end as usize)
        .unwrap_or("");
    let offset = text.find(['"', '\'']).unwrap_or(0) as u32;
    Span::new(span.start + offset, span.end)
}

/// Where the script at `key` names `XMLHttpRequest` as nothing it
/// declares, and the paths its ECMAScript `import`s and `export … from`s
/// name. A script that does not parse is `script-syntax`'s.
fn left_out(key: &str, source: &str) -> (Vec<Span>, Vec<String>) {
    let (text, _) = crate::i18n::without_directives(source);
    let kind = if key.ends_with(".mjs") {
        SourceType::mjs()
    } else {
        SourceType::script()
    };
    let allocator = Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, &text, kind).parse();
    if !parsed.diagnostics.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let imported = parsed
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => Some(&import.source),
            Statement::ExportFromDeclaration(export) => Some(&export.source),
            Statement::ExportAllDeclaration(export) => Some(&export.source),
            _ => None,
        })
        .map(|source| source.value.as_str())
        // A URL is fetched, not one of the project's files.
        .filter(|path| !path.contains(':'))
        .map(str::to_owned)
        .collect();
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let mut finder = Finder {
        scoping: semantic.scoping(),
        found: Vec::new(),
    };
    finder.visit_program(&parsed.program);
    (finder.found, imported)
}

struct Finder<'s> {
    scoping: &'s Scoping,
    found: Vec<Span>,
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let free = it
            .reference_id
            .get()
            .is_some_and(|id| self.scoping.get_reference(id).symbol_id().is_none());
        if free && it.name == "XMLHttpRequest" {
            self.found.push(it.span);
        }
    }
}
