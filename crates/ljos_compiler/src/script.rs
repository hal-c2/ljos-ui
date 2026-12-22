//! A JavaScript file imported by path, as the engine runs it.
//!
//! The engine has no parser, so what it needs of the file is worked out
//! here: the names the file declares at its top level, which are the
//! members of the name it is imported as.

use std::collections::{HashMap, HashSet};

use ljos_ir::{Script, ScriptImport};
use oxc_allocator::Allocator;
use oxc_ast::ast::{BindingPattern, Statement};
use oxc_parser::Parser;
use oxc_span::{SourceType, Span};

use crate::compile::{HELD, PLACE, VALUE_AT, VALUE_HELD, VALUE_IN};
use crate::i18n::without_directives;
use crate::js::{Edit, ValueSource};

pub(crate) mod module;

pub(crate) use module::is_module;

/// `path` is the import's own, `key` where the file is from the root.
pub(crate) fn lower(path: &str, key: &str, source: &str) -> Script {
    // An ECMAScript module, by its name or by its syntax:
    // what it exports, not what it declares, is what its name reaches.
    if is_module(key) || module::is_javascript_module(key, source) {
        return lower_module(path, key, source);
    }
    let (text, _) = without_directives(source);
    let library = source.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with(".pragma") && line.split_whitespace().any(|word| word == "library")
    });
    let names = declared(&text);
    // Declared after the names are taken: what a script imports is its
    // own, not a member of the name it is imported as.
    let mut imports = Vec::new();
    let text = with_imports(source, &text, key, &mut imports);
    let text = in_context(&text, !library);
    // Read and written through, so that a `var` the script changes is what
    // the importer reads next.
    let members: Vec<String> = names
        .iter()
        .map(|n| format!("get {n}() {{ return {n}; }}, set {n}(v) {{ {n} = v; }}"))
        .collect();
    // A relative address the script writes is the script's own file's, as
    // Qt resolves it, library or not, whoever calls it: the runtime calls
    // this function with that file's address, and the script's `Qt` is
    // the one that knows it (`__ljos_qt`, incubator/dynamic.rs). Written on
    // the first line, so the text's own lines do not move.
    let qt = if ["createComponent", "createQmlObject", "resolvedUrl"]
        .iter()
        .any(|maker| text.contains(maker))
    {
        "const Qt = globalThis.__ljos_qt(__ljos_url);"
    } else {
        ""
    };
    let source = format!(
        "(function (__ljos_url, __ljos_imports, {SCOPE}) {{{qt}{text}\n;return {{ {} }};\n}})",
        members.join(", ")
    );
    Script {
        path: path.to_string(),
        key: key.to_string(),
        library,
        source,
        imports,
    }
}

/// What a script that is not a library is given for the names of the
/// document that imports it: its ids and the members of its root, looked up
/// as the document's own bindings look up a name they cannot place
/// (incubator/scripts.rs). A library is given `undefined`.
const SCOPE: &str = "__ljos_scope";

/// The script's text as it runs: a value type it reads off an object, or
/// holds in a variable, is written back there when the script writes one of
/// its members, as in a QML file (`var f = item.font; f.pixelSize = 31`).
/// With `scoped`, a name the script does not declare and no global has is
/// read and written through [`SCOPE`]. A script that does not parse is
/// left as it is: running it tells what is wrong with it. No edit makes a
/// line, so what the script throws is told at its own line.
fn in_context(text: &str, scoped: bool) -> String {
    let form = crate::js::Form::Statement;
    let Ok(analysis) = crate::js::analyze_with(text, form, &[], &[], crate::js::As::Cast) else {
        return text.to_string();
    };
    let mut edits = analysis.edits.clone();
    let through = |name: &str| {
        scoped
            && ljos_front::names::global(name).is_none()
            && !ljos_front::names::CORE_GLOBALS.contains(&name)
            && !name.starts_with("__ljos")
    };
    // The types a script sees are those it imports: a cast to another, which
    // its importer may have, leaves the value as it is.
    let mut unseen: HashSet<u32> = HashSet::new();
    for cast in &analysis.casts {
        let start = cast.name.start;
        let named = analysis.free.iter().find(|free| free.span.start == start);
        if named.is_some_and(|free| through(&free.name)) {
            unseen.insert(start);
            edits.push(cast.erased(text));
        } else {
            edits.extend(cast.edits(text));
        }
    }
    let value_bases: HashSet<u32> = analysis
        .member_writes
        .iter()
        .filter_map(|write| match write {
            ValueSource::Free(start) => Some(*start),
            _ => None,
        })
        .collect();
    for free in analysis.free.iter().filter(|free| through(&free.name)) {
        if unseen.contains(&free.span.start) {
            continue;
        }
        let name = &free.name;
        let text = if free.shorthand {
            format!("{name}: {SCOPE}.{name}")
        } else if free.asked {
            format!("({name:?} in {SCOPE} ? {SCOPE}.{name} : undefined)")
        } else if value_bases.contains(&free.span.start) {
            format!("{VALUE_AT}({SCOPE}, {name:?})")
        } else {
            format!("{SCOPE}.{name}")
        };
        edits.push(Edit {
            span: free.span,
            text,
        });
    }
    // `var f = o.font` of an `f` whose members are written: the variable
    // keeps where its value was read from beside it.
    let mut placed: HashSet<u32> = HashSet::new();
    for place in &analysis.places {
        let crosses = |at: u32| {
            edits
                .iter()
                .any(|edit| edit.span.start < at && edit.span.end > at)
        };
        let held = format!("{}{HELD}", place.name);
        let rest = format!(", {} = {held}.v", place.name);
        let made = match &place.source {
            ValueSource::Member { object, name, end } if !crosses(object.end) => vec![
                Edit {
                    span: Span::new(place.binding.start, object.start),
                    text: format!("{held} = {PLACE}("),
                },
                Edit {
                    span: Span::new(object.end, *end),
                    text: format!(", {name:?}){rest}"),
                },
            ],
            ValueSource::Element { object, key, end }
                if !crosses(object.end) && !crosses(key.start) && !crosses(key.end) =>
            {
                vec![
                    Edit {
                        span: Span::new(place.binding.start, object.start),
                        text: format!("{held} = {PLACE}("),
                    },
                    Edit {
                        span: Span::new(object.end, key.start),
                        text: ", ".into(),
                    },
                    Edit {
                        span: Span::new(key.end, *end),
                        text: format!("){rest}"),
                    },
                ]
            }
            // A name of the document's: it covers the edit made for the
            // name itself. A global has no place to go back to.
            ValueSource::Free(start) => analysis
                .free
                .iter()
                .find(|free| free.span.start == *start && through(&free.name))
                .map(|free| {
                    vec![Edit {
                        span: Span::new(place.binding.start, free.span.end),
                        text: format!("{held} = {PLACE}({SCOPE}, {:?}){rest}", free.name),
                    }]
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        if !made.is_empty() {
            edits.extend(made);
            placed.insert(place.symbol);
        }
    }
    for write in &analysis.member_writes {
        match write {
            ValueSource::Member { object, name, end } => {
                edits.push(Edit {
                    span: Span::new(object.start, object.start),
                    text: format!("{VALUE_AT}("),
                });
                edits.push(Edit {
                    span: Span::new(object.end, *end),
                    text: format!(", {name:?})"),
                });
            }
            ValueSource::Element { object, key, end } => {
                edits.push(Edit {
                    span: Span::new(object.start, object.start),
                    text: format!("{VALUE_AT}("),
                });
                edits.push(Edit {
                    span: Span::new(object.end, key.start),
                    text: ", ".into(),
                });
                edits.push(Edit {
                    span: Span::new(key.end, *end),
                    text: ")".into(),
                });
            }
            ValueSource::Local { span, name, symbol } => edits.push(Edit {
                span: *span,
                text: if placed.contains(symbol) {
                    format!("{VALUE_HELD}({name}, {name}{HELD}, ($v) => {name} = $v)")
                } else {
                    format!("{VALUE_IN}({name}, ($v) => {name} = $v)")
                },
            }),
            ValueSource::Free(_) => {}
        }
    }
    crate::js::apply(text, &edits)
}

/// A TypeScript module, its types erased. It is made once, whoever
/// imports it, as an ECMAScript module is, and its importers read what it
/// exports and write none of it.
fn lower_module(path: &str, key: &str, source: &str) -> Script {
    let erased = module::erase(key, source);
    let qt = if ["createComponent", "createQmlObject", "resolvedUrl"]
        .iter()
        .any(|maker| erased.text.contains(maker))
    {
        "const Qt = globalThis.__ljos_qt(__ljos_url);"
    } else {
        ""
    };
    // Every module has `controller` (docs/DIALECT.md §4.20): its spec is
    // the Controller's, which the file made of it reads.
    let maker = if crate::controller::uses_maker(key, source) {
        "const controller = (spec) => spec;"
    } else {
        ""
    };
    let source = module_function(
        "__ljos_url, __ljos_imports",
        &format!("{qt}{maker}"),
        &erased,
    );
    Script {
        path: path.to_string(),
        key: key.to_string(),
        library: true,
        source,
        imports: erased.imports,
    }
}

/// A TypeScript module run by itself rather than imported by a QML file
/// (a test file, a helper beside it): its types erased and made into a
/// function of what it imports that gives back what it exports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandaloneModule {
    /// `(function (__ljos_imports, __ljos_url) { … })`, with the module's
    /// lines where they were, so a line an error names is the module's
    /// own. `__ljos_url` is its address, which `import.meta.url` reads. A
    /// module that awaits at its top level is an `async function`, which
    /// gives a promise of what it exports.
    pub source: String,
    /// What it imports, in the order `__ljos_imports` hands it over: a
    /// file beside it by its key, or a name from `bare` as it is.
    pub imports: Vec<ScriptImport>,
}

/// Where a module cannot run as written, 1-based, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleFault {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// The module at `key` with the text `source`, erased to run by itself. It
/// may import files beside it, and the modules `bare` names by name.
///
/// # Errors
///
/// What in it does not parse or does not erase (an `enum`, a default
/// export, an import of a module that is neither beside it nor in `bare`).
pub fn standalone_module(
    key: &str,
    source: &str,
    bare: &[&str],
) -> Result<StandaloneModule, Vec<ModuleFault>> {
    let erased = module::erase_with(key, source, bare);
    if !erased.faults.is_empty() {
        return Err(erased
            .faults
            .iter()
            .map(|fault| {
                let before = &source[..(fault.span.start as usize).min(source.len())];
                let line = before.matches('\n').count() + 1;
                let column = before[before.rfind('\n').map_or(0, |at| at + 1)..]
                    .chars()
                    .count()
                    + 1;
                ModuleFault {
                    line: u32::try_from(line).unwrap_or(u32::MAX),
                    column: u32::try_from(column).unwrap_or(u32::MAX),
                    message: fault.message.clone(),
                }
            })
            .collect());
    }
    Ok(StandaloneModule {
        source: module_function("__ljos_imports, __ljos_url", "", &erased),
        imports: erased.imports,
    })
}

/// An erased module as the function that runs its top level: given
/// `params`, it gives back what the module exports. A module's code is
/// strict, as an ECMAScript module's is. What it is given before its own
/// text (`prelude`, and its `import.meta` when it reads it) is on the first
/// line with it, so the module's lines do not move.
///
/// A module that awaits at its top level is an `async` function: it gives
/// a promise of what it exports, which settles when its top level has
/// finished, and whoever imports it waits for that (an ECMAScript module's
/// importers wait for one that awaits). Every other module gives what it
/// exports at once.
fn module_function(params: &str, prelude: &str, erased: &module::Erased) -> String {
    let members: Vec<String> = erased
        .exports
        .iter()
        .map(|(name, read)| format!("get {}() {{ return {read}; }}", module_key(name)))
        .collect();
    let kind = if erased.awaits {
        "async function"
    } else {
        "function"
    };
    // `import.meta` is the module's own object: one, with no prototype,
    // that the host gives the module's address (HTML's `url`).
    let meta = if erased.meta {
        format!(
            "const {} = Object.assign(Object.create(null), {{ url: __ljos_url }});",
            module::META
        )
    } else {
        String::new()
    };
    format!(
        "({kind} ({params}) {{\"use strict\";{prelude}{meta}{}\n;return {{ {} }};\n}})",
        erased.text,
        members.join(", ")
    )
}

/// An exported name as a getter's name: quoted unless it is an identifier.
fn module_key(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        && !name.starts_with(|c: char| c.is_ascii_digit())
    {
        name.to_string()
    } else {
        format!("{name:?}")
    }
}

/// `text` with each `.import` line of `source` (blank in `text`) declaring
/// its name, on the line it was, so lines stay put. `.import Module as Name`
/// is the module's types, each read as a script reads a type, by its enums;
/// `.import "file.js" as Name` the object of that script, which the runtime
/// hands the script in the order of `imports`.
fn with_imports(source: &str, text: &str, key: &str, imports: &mut Vec<ScriptImport>) -> String {
    let directory = ljos_front::project::directory(key);
    source
        .split_inclusive('\n')
        .zip(text.split_inclusive('\n'))
        .map(|(line, blank)| {
            let Some((module, alias)) = import_line(line) else {
                return blank.to_string();
            };
            let end = if line.ends_with('\n') { "\n" } else { "" };
            if let Some(path) = script_path(module) {
                let index = imports.len();
                imports.push(ScriptImport {
                    path: path.to_string(),
                    key: ljos_front::project::join(directory, path),
                });
                return format!("const {alias} = __ljos_imports[{index}];{end}");
            }
            if module.starts_with('"') || !named(module) {
                return blank.to_string();
            }
            format!("const {alias}{MODULE_OF}{module}\");{end}")
        })
        .collect()
}

/// Between the name and the module of what [`with_imports`] writes for
/// `.import Module as Name`.
const MODULE_OF: &str = " = __ljos_module(\"";

/// The modules a compiled script imports (`.import Module as Name`), by the
/// name each has in it: the IR keeps only the imports of other scripts.
pub(crate) fn module_names(compiled: &str) -> HashMap<&str, &str> {
    compiled
        .match_indices(MODULE_OF)
        .filter_map(|(at, _)| {
            let alias = compiled[..at].rsplit(' ').next()?;
            let (module, _) = compiled[at + MODULE_OF.len()..].split_once('"')?;
            Some((alias, module))
        })
        .collect()
}

/// The paths of the scripts `source`'s `.import` lines import, as written:
/// a module a script imports is one the file that imports the script
/// reaches.
pub(crate) fn script_imports(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .filter_map(import_line)
        .filter_map(|(module, _)| script_path(module))
}

/// `.import <module> [version] as <alias>`, its module and alias.
fn import_line(line: &str) -> Option<(&str, &str)> {
    let words: Vec<&str> = line
        .trim_start()
        .strip_prefix(".import")?
        .split_whitespace()
        .collect();
    let (module, alias) = match words.as_slice() {
        [module, "as", alias] | [module, _, "as", alias] => (*module, *alias),
        _ => return None,
    };
    (named(alias) && !alias.contains('.')).then_some((module, alias))
}

/// A dotted name: `QtQuick.LocalStorage`.
fn named(word: &str) -> bool {
    !word.is_empty()
        && word
            .split('.')
            .all(|p| p.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

/// The path of a quoted script: `"file.js"`.
fn script_path(module: &str) -> Option<&str> {
    module
        .strip_prefix('"')
        .and_then(|m| m.strip_suffix('"'))
        .filter(|p| ljos_front::project::is_script(p))
}

/// Where and why a script does not parse: 1-based line and column (in
/// characters), and the parser's message. None when it parses. `key` says
/// how it is read: a TypeScript module (`.ts`), an ECMAScript one (`.mjs`,
/// or a `.js` file written as one), or a script.
pub(crate) fn syntax_error(source: &str, key: &str) -> Option<(u32, u32, String)> {
    if module::is_lts(key) {
        let desugared = ljos_syntax::desugar(source);
        let error = desugared.diagnostics.first()?;
        let (line, column) = error.position(source);
        return Some((line as u32, column as u32, error.message.clone()));
    }
    let allocator = Allocator::default();
    let (text, kind) = if is_module(key) {
        (without_directives(source).0, module::source_type())
    } else if module::is_javascript_module(key, source) {
        // A module has no directives: one is the error it is.
        (source.to_string(), SourceType::mjs())
    } else {
        (without_directives(source).0, SourceType::script())
    };
    let parsed = Parser::new(&allocator, &text, kind).parse();
    let error = parsed.diagnostics.first()?;
    let offset = error.labels.first().map_or(0, |label| label.offset());
    let (line, column) = ljos_syntax::position(&text, offset);
    Some((
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
        error.message.to_string(),
    ))
}

/// The names a script declares at its top level, in order.
fn declared(text: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, SourceType::script()).parse();
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    for statement in &parsed.program.body {
        match statement {
            Statement::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    add(id.name.as_str());
                }
            }
            Statement::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    add(id.name.as_str());
                }
            }
            Statement::VariableDeclaration(d) => {
                for declarator in &d.declarations {
                    if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                        add(id.name.as_str());
                    }
                }
            }
            _ => {}
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::{in_context, lower, standalone_module, syntax_error};

    #[test]
    fn an_mjs_file_is_lowered_as_a_module() {
        let made = lower(
            "clock.mjs",
            "clock.mjs",
            "export function now() { return 1 }\nconst hidden = 2\n",
        );
        assert!(made.library, "{}", made.source);
        assert!(!made.source.contains("export "), "{}", made.source);
        assert!(made.source.contains("get now()"), "{}", made.source);
        assert!(!made.source.contains("get hidden()"), "{}", made.source);
    }

    #[test]
    fn a_js_file_that_imports_or_exports_is_lowered_as_a_module() {
        let made = lower(
            "clock.js",
            "clock.js",
            "import { feet } from \"./units.js\"\nexport function now() { return feet }\nconst hidden = 2\n",
        );
        assert!(made.library, "{}", made.source);
        assert!(made.source.contains("get now()"), "{}", made.source);
        assert!(!made.source.contains("get hidden()"), "{}", made.source);
        // Only naming the words leaves it the classic script it is.
        let made = lower(
            "page.js",
            "page.js",
            "var export_ = \"import\"\nfunction f() { return export_ }\n",
        );
        assert!(!made.library, "{}", made.source);
    }

    #[test]
    fn a_module_that_awaits_at_its_top_level_is_an_async_function() {
        let text =
            "export const here = import.meta.url\nexport const a = await Promise.resolve(1)\n";
        let made = lower("ready.mjs", "ready.mjs", text);
        assert!(made.library, "{}", made.source);
        assert!(
            made.source
                .starts_with("(async function (__ljos_url, __ljos_imports) {"),
            "{}",
            made.source
        );
        assert!(made.source.contains("__ljos_meta = "), "{}", made.source);
        // The object is made on the first line, so the file's lines stay.
        assert!(
            made.source
                .lines()
                .nth(1)
                .is_some_and(|l| l.contains("await Promise.resolve(1)")),
            "{}",
            made.source
        );
        let made = standalone_module("ready.ts", text, &[]).expect("erases");
        assert!(
            made.source
                .starts_with("(async function (__ljos_imports, __ljos_url) {"),
            "{}",
            made.source
        );
        // One that does not await stays a plain function.
        let made = lower(
            "plain.mjs",
            "plain.mjs",
            "export async function f() { await 0 }\n",
        );
        assert!(made.source.starts_with("(function "), "{}", made.source);
        assert!(!made.source.contains("__ljos_meta"), "{}", made.source);
    }

    #[test]
    fn a_value_type_read_into_a_variable_is_written_back() {
        let text = "function grow(o) {\n  var f = o.font; f.pixelSize = 31\n}\n";
        for scoped in [false, true] {
            let made = in_context(text, scoped);
            assert!(made.contains("__ljos_place(o, \"font\")"), "{made}");
            assert!(made.contains("__ljos_vp(f, f$ljos,"), "{made}");
            assert_eq!(made.lines().count(), text.lines().count(), "{made}");
        }
        let made = in_context("function bold(o) { o.font.bold = true }", false);
        assert!(
            made.contains("__ljos_vt(o.font, \"bold\")") || made.contains("__ljos_vt(o, \"font\")"),
            "{made}"
        );
    }

    #[test]
    fn a_name_of_the_document_is_read_through_its_scope() {
        let text = "var n = 1\nfunction f(a) { label.text = a; count++; return typeof nope + Math.max(n, width) + ({ root }).root }\n";
        let made = in_context(text, true);
        assert!(
            made.contains("__ljos_vt(__ljos_scope, \"label\").text = a"),
            "{made}"
        );
        assert!(made.contains("__ljos_scope.count++"), "{made}");
        assert!(
            made.contains("(\"nope\" in __ljos_scope ? __ljos_scope.nope : undefined)"),
            "{made}"
        );
        assert!(made.contains("Math.max(n, __ljos_scope.width)"), "{made}");
        assert!(made.contains("{ root: __ljos_scope.root }"), "{made}");
        assert_eq!(made.lines().count(), text.lines().count(), "{made}");
        // A library sees no document.
        assert!(!in_context(text, false).contains("__ljos_scope"));
    }

    #[test]
    fn a_script_that_does_not_parse_says_where() {
        let (line, column, _) = syntax_error("let a = 1\nfunction f(n) { return n * }\n", "a.js")
            .expect("does not parse");
        assert_eq!((line, column), (2, 28));
        assert_eq!(
            syntax_error(".pragma library\nfunction f() {}\n", "a.js"),
            None
        );
        assert_eq!(syntax_error("export function f() {}\n", "a.mjs"), None);
        // A `.js` file that exports is a module, so `export` is no error in it.
        assert_eq!(syntax_error("export function f() {}\n", "a.js"), None);
        assert!(syntax_error("export function f() {\n", "a.js").is_some());
        assert_eq!(
            syntax_error(
                "export function f(n: number): number { return n }\n",
                "a.ts"
            ),
            None
        );
    }
}
