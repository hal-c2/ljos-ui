//! TC39's imports of a `.ljos` file (docs/DIALECT.md §4.25), lowered to the
//! QML imports that compile to the same thing, so that what reads a file's
//! scripts through its imports (the compiler, the checker, the IR) reads
//! these too and gains nothing new.

use oxc_parser::qml::ast::{LjosDocument, LjosImport, LjosImportSource};

/// Adds to `document.imports`, each marked [`LjosImport::lowered`]:
///
/// - `import * as L from "./l.ts"` as `import "./l.ts" as L`, and
///   `import * as P from "./parts/"` as `import "./parts/" as P`;
/// - `import { a } from "./l.ts"` as `import "./l.ts"`, which reads the
///   script; `ljos_front` binds `a` to it.
///
/// A component imported by name (`import { Badge } from "./Kit.ljos"`, or
/// from a directory) is a type, not an import: `ljos_front` resolves it.
pub(crate) fn lower(document: &mut LjosDocument<'_>) {
    let mut read: Vec<&str> = Vec::new();
    for import in &document.module_imports {
        let specifier = import.specifier;
        let script = is_script(specifier);
        let alias = match &import.namespace {
            Some(namespace) if script || specifier.ends_with('/') => Some(namespace.clone()),
            _ => None,
        };
        // One script read once: two named imports of one module, or a
        // named one beside its namespace, are one script of the file.
        if alias.is_none() && (!script || read.contains(&specifier)) {
            continue;
        }
        if script {
            read.push(specifier);
        }
        document.imports.push(LjosImport {
            span: import.span,
            source: LjosImportSource::Path(specifier),
            version: None,
            alias,
            lowered: true,
        });
    }
}

/// A script, not a component file or a directory. `ljos_front::project::is_script`
/// says the same; this crate is below it.
fn is_script(path: &str) -> bool {
    path.ends_with(".js")
        || path.ends_with(".mjs")
        || path.ends_with(".lts")
        || (path.ends_with(".ts") && !path.ends_with(".d.ts"))
}
