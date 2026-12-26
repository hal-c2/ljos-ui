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
//!
//! A script each file reaches must also be one that runs. A `.js` file
//! written with a module's syntax (a top-level `import` or `export`,
//! `import.meta`, a top-level `await`) is an ECMAScript module, as it is to
//! Node, and runs as one (#1472, #1496); so it is read as one here, and
//! what it imports is reached as a script's `.import` is.
//!
//! That a script parses is asked for a file in Qt's QML too, and nothing
//! else is: such a file may import any JavaScript, but a script that does
//! not parse gives it none of its names, and Qt refuses the file.
//!
//! DECISION: that follows from what the file holds, not only from its
//! name, rather than check refusing the module: a `.js` file written for a
//! bundler or for Node is what a project brings, and a classic script can
//! have neither `import` nor `export`, so no script changes what it is.

use ljos_front::{TypeOracle, project};
use ljos_syntax::{
    Allocator, JsText as _, Span,
    ast::{LjosDocument, LjosImportSource},
};
use oxc_ast::ast::{IdentifierReference, Statement};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SemanticBuilder};

use super::super::{Compiler, Lines};
use crate::{CheckedModule, Code, Diagnostic, script::module as erase};

/// Holds each script `document` reaches to being one that runs. Where the
/// document is in Ljós's API, says each script it imports too, and holds
/// each it reaches to what the subset leaves out.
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
        let key = project.front().import_dir(compiler.key, path);
        if !scripts.contains(&key) {
            scripts.push(key);
        }
        if !compiler.dialect {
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
    }
    // One a `qmldir` lists is not this file's to have written in TypeScript,
    // so that is not said here; what the subset leaves out still is.
    for (path, _) in &compiler.listed {
        let key = project.front().import_dir(compiler.key, path);
        if !erase::is_module(path) && !scripts.contains(&key) {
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
        let read = project.javascript(&key, source);
        let written = read
            .imports
            .iter()
            .map(|path| project::join(directory, path));
        let imports = crate::script::imported_scripts(&key, source, project.front())
            .into_iter()
            .chain(written)
            .filter(|key| project::is_script(key) && !erase::is_module(key));
        for reached in imports {
            if !scripts.contains(&reached) {
                scripts.push(reached);
            }
        }
        let requests = if compiler.dialect {
            read.requests.as_slice()
        } else {
            &[]
        };
        // A script with nothing to say is not one more file of the report.
        if (read.fault.is_none() && requests.is_empty())
            || compiler.modules.iter().any(|m| m.key == key)
        {
            continue;
        }
        let lines = Lines::new(source);
        let fault = read.fault.as_ref().map(|(at, message)| {
            let at = Span::new(*at, *at);
            Diagnostic::error(Code::ScriptSyntax, message.clone(), lines.at(source, at))
        });
        let diagnostics = fault
            .into_iter()
            .chain(requests.iter().map(|&span| {
                Diagnostic::error(
                    Code::TsForbidden,
                    "`XMLHttpRequest` is not in Ljós's API: use `fetch`".to_owned(),
                    lines.at(source, span),
                )
            }))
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

/// What is looked for in a JavaScript file, whichever file reaches it.
#[derive(Debug, Default)]
pub(crate) struct JavaScript {
    /// Why it does not run, if it does not, and where.
    fault: Option<(u32, String)>,
    /// Where it names `XMLHttpRequest` as nothing it declares.
    requests: Vec<Span>,
    /// The paths its ECMAScript `import`s and `export … from`s name.
    imports: Vec<String>,
}

/// Reads the JavaScript file at `key`.
pub(crate) fn read(key: &str, source: &str) -> JavaScript {
    let allocator = Allocator::default();
    let parsed = crate::script::parse_javascript(&allocator, key, source);
    let fault = crate::script::javascript_error(&parsed);
    if fault.is_some() {
        return JavaScript {
            fault,
            ..JavaScript::default()
        };
    }
    let imports = parsed
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => Some(&import.source),
            Statement::ExportFromDeclaration(export) => Some(&export.source),
            Statement::ExportAllDeclaration(export) => Some(&export.source),
            _ => None,
        })
        .map(|source| source.value.path())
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
    JavaScript {
        fault: None,
        requests: finder.found,
        imports,
    }
}

struct Finder<'s> {
    scoping: &'s Scoping,
    found: Vec<Span>,
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        // By its name: a cast's type is read where the script runs, but as a
        // type it does not refer to a function or a variable of the script's.
        let free = it.reference_id.get().is_some_and(|id| {
            let scope = self.scoping.get_reference(id).scope_id();
            let name = it.name.as_str().into();
            self.scoping.find_binding(scope, name).is_none()
        });
        if free && it.name == "XMLHttpRequest" {
            self.found.push(it.span);
        }
    }
}
