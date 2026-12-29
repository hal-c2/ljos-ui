//! What a shaken build leaves out of the files it carries
//! (docs/research/14-tree-shaking.md §7, S7): the inline components
//! nothing reaches, and the exports of a TypeScript module nothing reads.
//!
//! A file's components, objects, expressions and functions are found by
//! their index, in the IR and in the code compiled ahead of time for it,
//! so nothing is renumbered. A component left out keeps its place, name
//! and kind with nothing in it; an expression of it keeps its place with
//! nothing to look up and nothing to run. What goes is what they held: the objects, the
//! functions only they call, and their descriptions.
//!
//! Only a build that links no compiler does this: nothing it runs can name
//! a component or an export the build did not see named (ARCHITECTURE.md
//! goal 1 keeps everything for one that can).

use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};

use ljos_ir::{CompIdx, CompiledFile, ComponentKind, ObjIdx, ObjectDef, Script, Tier1};
use ljos_syntax::key_name;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Declaration, Expression, Function, IdentifierReference, ObjectExpression, ObjectPropertyKind,
    Program, Statement,
};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};

use crate::members::{Given, Member};
use crate::script::is_module;

/// A module nothing reads, as a build carries it: its top level does not
/// run (docs/DIALECT.md §4.4), and it exports nothing. The parameters are
/// those every module's function is called with.
pub const SKIPPED_MODULE: &str =
    "(function (__ljos_url, __ljos_imports) {\"use strict\";\n;return {};\n})";

/// Leaves out of `file` the inline components `names` names, with the
/// templates written in them (a delegate of one, a `Component { }` in one).
/// Each keeps its place, name, kind and signature, and of its objects its
/// root's type alone; its ids go. Its expressions keep their place with
/// nothing to look up and an empty tier-1 program, the functions only they
/// call are cut from the file's module, and its descriptions go. The inline
/// components it left out come back, in the file's order.
pub fn hollow_components(file: &mut CompiledFile, names: &BTreeSet<String>) -> Vec<String> {
    let dropped = written_in(file, names);
    if !dropped.contains(&true) {
        return Vec::new();
    }
    let mut hollowed = Vec::new();
    for (component, &dropped) in file.components.iter_mut().zip(&dropped) {
        if !dropped {
            continue;
        }
        if component.kind == ComponentKind::Inline {
            hollowed.push(component.name.clone());
        }
        // The root stays: a component is looked up by its root's type, and
        // everything that indexes objects finds object 0 there.
        let hollow = component
            .objects
            .first()
            .map(|root| ObjectDef {
                ty: root.ty.clone(),
                key: root.key.clone(),
                span: root.span,
                ..ObjectDef::default()
            })
            .unwrap_or_default();
        component.objects = vec![hollow];
        component.ids.clear();
    }
    let is_dropped = |at: CompIdx| dropped.get(at.index()).copied().unwrap_or(false);
    file.through.retain(|place| !is_dropped(place.at.component));
    // A function is cut only when no expression kept calls it: the
    // compiler gives two expressions of the same text one function.
    let mut kept_fns = HashSet::new();
    let mut hollow_fns = HashSet::new();
    for binding in &mut file.exprs {
        if !is_dropped(binding.scope.component) {
            kept_fns.insert(binding.js_fn);
            continue;
        }
        hollow_fns.insert(binding.js_fn);
        binding.scope.object = ObjIdx(0);
        binding.params.clear();
        binding.args.clear();
        binding.refs.clear();
        // Nothing makes the component, so nothing runs this. A program that
        // does nothing says so to a load without the JS engine, which
        // refuses a file with an expression that has none.
        binding.tier1 = Some(Tier1::default());
    }
    let cut: HashSet<&str> = hollow_fns
        .difference(&kept_fns)
        .filter_map(|f| file.js.functions.get(f.index()))
        .map(|f| f.export.as_str())
        .collect();
    if let Some(source) = without_functions(&file.js.source, &cut) {
        file.js.source = source;
    }
    let left_out: HashSet<&str> = hollowed.iter().map(String::as_str).collect();
    file.docs.entries.retain(|doc| {
        doc.component
            .as_deref()
            .is_none_or(|c| !left_out.contains(c))
    });
    file.note_facts();
    hollowed
}

/// Of each component of `file`, whether it is one of the inline components
/// `names` names or a template written in one: what
/// [`hollow_components`] leaves out of it for `names`.
pub fn written_in(file: &CompiledFile, names: &BTreeSet<String>) -> Vec<bool> {
    (0..file.components.len())
        .map(|at| {
            let at = CompIdx(u32::try_from(at).unwrap_or(u32::MAX));
            crate::reach::owner(file, at).is_some_and(|owner| names.contains(owner))
        })
        .collect()
}

/// What [`prune_module`] did to a module.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Pruned {
    /// Nothing reads it: it is [`SKIPPED_MODULE`].
    Skipped,
    /// The exports it no longer has, which nothing read.
    Exports(BTreeSet<String>),
}

/// Leaves out of the TypeScript module `script` the exports nothing reads
/// (`read`, as [`Reach::scripts`](crate::reach::Reach::scripts) has them),
/// and the functions only they named. A module nothing reads is
/// [`SKIPPED_MODULE`]: its top level does not run, which DIALECT §4.4 says
/// no program may rely on. Returns None, the module as it was, when it is
/// a script of JavaScript (whose importers write its names through), when
/// `read` has `*`, when everything it exports is read, or when its text is
/// not the shape the compiler writes.
pub fn prune_module(script: &mut Script, read: &BTreeSet<String>) -> Option<Pruned> {
    if !is_module(&script.key) || read.contains("*") {
        return None;
    }
    if read.is_empty() {
        script.source = SKIPPED_MODULE.to_owned();
        // Nothing in it reads what it imported: the modules it would have
        // made are not made for it.
        script.imports.clear();
        return Some(Pruned::Skipped);
    }
    let (source, dropped, named) = without_exports(&script.source, read)?;
    let named: HashSet<&str> = named.iter().map(String::as_str).collect();
    script.source = without_declarations(&source, &named).unwrap_or(source);
    Some(Pruned::Exports(dropped))
}

/// `source` without the exported functions `names` names, each with the
/// `// File.qml:L:C` line above it and the blank line before that, as the
/// compiler writes them. A name written anywhere else in the module keeps
/// its function. None when nothing is cut or the module does not parse.
fn without_functions(source: &str, names: &HashSet<&str>) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let mut cuts = Vec::new();
    for statement in &parsed.program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        let Declaration::FunctionDeclaration(function) = &export.declaration else {
            continue;
        };
        let Some(id) = &function.id else {
            continue;
        };
        let name = id.name.as_str();
        if !names.contains(name) || written(source, name) != 1 {
            continue;
        }
        let (start, end) = (export.span.start as usize, export.span.end as usize);
        let line = source[..start].rfind('\n').map_or(0, |at| at + 1);
        let mut from = line;
        if line > 0 {
            let above = source[..line - 1].rfind('\n').map_or(0, |at| at + 1);
            if source[above..line - 1].starts_with("// ") {
                from = above;
            }
        }
        // The compiler puts a blank line before each function: it goes
        // with the function, so the next one's stays.
        if from > 0 && source.as_bytes()[from - 1] == b'\n' {
            from -= 1;
        }
        let to = if source.as_bytes().get(end) == Some(&b'\n') {
            end + 1
        } else {
            end
        };
        cuts.push((from, to));
    }
    if cuts.is_empty() {
        return None;
    }
    // The module's lines are read from the line above each function
    // (`// File.qml:L:C`), not counted from the top: a function cut whole
    // moves no other function's place in its file.
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    for (from, to) in cuts {
        out.push_str(&source[at..from]);
        at = to;
    }
    out.push_str(&source[at..]);
    Some(out)
}

/// `source`, a module as [`crate::script`] writes it, with the getters of
/// the exports `read` does not name taken out of the object it returns:
/// the new text, the exports taken out, and the names their getters read.
fn without_exports(
    source: &str,
    read: &BTreeSet<String>,
) -> Option<(String, BTreeSet<String>, BTreeSet<String>)> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let object = returned_object(&parsed.program)?;
    let mut kept = Vec::new();
    let mut dropped = BTreeSet::new();
    let mut named = BTreeSet::new();
    for property in &object.properties {
        let (name, getter) = export(property)?;
        if read.contains(&*name) {
            kept.push(text(source, property.span()));
            continue;
        }
        // `get n() { return n; }`: the name read is a candidate to cut.
        if let Some(getter) = &getter.body
            && let [Statement::ReturnStatement(returned)] = &getter.statements[..]
            && let Some(Expression::Identifier(local)) = &returned.argument
        {
            named.insert(local.name.as_str().to_owned());
        }
        dropped.insert(name.into_owned());
    }
    if dropped.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(source.len());
    out.push_str(&source[..object.span.start as usize]);
    out.push_str("{ ");
    out.push_str(&kept.join(", "));
    out.push_str(" }");
    out.push_str(&source[object.span.end as usize..]);
    Some((out, dropped, named))
}

/// The names a module the compiler wrote exports, as a build carries it:
/// [`SKIPPED_MODULE`] exports none. None when `source` is not such a
/// module's text (a script of JavaScript, whose names are written through,
/// has setters too).
pub fn exports(source: &str) -> Option<BTreeSet<String>> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    returned_object(&parsed.program)?
        .properties
        .iter()
        .map(|property| export(property).map(|(name, _)| name.into_owned()))
        .collect()
}

/// An export of a module the compiler wrote, `get name() { … }`: its name
/// and its getter.
fn export<'p, 'a>(
    property: &'p ObjectPropertyKind<'a>,
) -> Option<(Cow<'a, str>, &'p Function<'a>)> {
    match Member::of(property)? {
        Member {
            key,
            given: Given::Getter(getter),
            ..
        } if !key.is_computed() => Some((key_name(key)?, getter)),
        _ => None,
    }
}

/// The object a module the compiler wrote returns, `(function (…) { …
/// return { get name() { … }, … }; })`: its exports. None for any other
/// text.
fn returned_object<'p, 'a>(program: &'p Program<'a>) -> Option<&'p ObjectExpression<'a>> {
    let [Statement::ExpressionStatement(outer)] = &program.body[..] else {
        return None;
    };
    let mut expression = &outer.expression;
    while let Expression::ParenthesizedExpression(inner) = expression {
        expression = &inner.expression;
    }
    let Expression::FunctionExpression(function) = expression else {
        return None;
    };
    let body = function.body.as_ref()?;
    let Some(Statement::ReturnStatement(returned)) = body.statements.last() else {
        return None;
    };
    let Some(Expression::ObjectExpression(object)) = &returned.argument else {
        return None;
    };
    Some(&**object)
}

/// `source`, a module, without the top-level declarations of `names`
/// written nowhere else: a `function`, or a `const`/`let` of a function.
/// Anything else may run something as the module starts, which a
/// declaration of a function does not. Each is replaced by a `;` and its
/// line breaks, so a line an error names is still the module's own and
/// the statements either side stay two (`1` then `[0].length` is not
/// `1[0].length`).
fn without_declarations(source: &str, names: &HashSet<&str>) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let [Statement::ExpressionStatement(outer)] = &parsed.program.body[..] else {
        return None;
    };
    let mut expression = &outer.expression;
    while let Expression::ParenthesizedExpression(inner) = expression {
        expression = &inner.expression;
    }
    let Expression::FunctionExpression(function) = expression else {
        return None;
    };
    let body = function.body.as_ref()?;
    // The names the module reads, as it means them: `\u0068elper` is
    // `helper`, which its text does not spell.
    let mut read = References::default();
    read.visit_function_body(body);
    let mut cuts: Vec<Span> = Vec::new();
    for statement in &body.statements {
        let name = match statement {
            Statement::FunctionDeclaration(function) => {
                function.id.as_ref().map(|id| id.name.as_str())
            }
            Statement::VariableDeclaration(declaration) => match &declaration.declarations[..] {
                [declarator]
                    if matches!(
                        declarator.init,
                        Some(
                            Expression::ArrowFunctionExpression(_)
                                | Expression::FunctionExpression(_)
                        )
                    ) =>
                {
                    declarator
                        .id
                        .get_identifier_name()
                        .map(|name| name.as_str())
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(name) = name
            && names.contains(name)
            && written(source, name) == 1
            && !read.0.contains(name)
        {
            cuts.push(statement.span());
        }
    }
    if cuts.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    for span in cuts {
        let (from, to) = (span.start as usize, span.end as usize);
        out.push_str(&source[at..from]);
        out.push(';');
        out.extend(std::iter::repeat_n(
            '\n',
            source[from..to].matches('\n').count(),
        ));
        at = to;
    }
    out.push_str(&source[at..]);
    Some(out)
}

/// Every name a program reads, by what it names, however it is spelled.
#[derive(Default)]
struct References(HashSet<String>);

impl<'a> Visit<'a> for References {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.0.insert(it.name.to_string());
    }
}

fn text(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

/// How many times `name` is written in `text` as a word of its own. Text,
/// not scope: a name in a string or a comment, or another of the same
/// spelling, counts too, which only ever keeps what could have gone.
fn written(text: &str, name: &str) -> usize {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    text.match_indices(name)
        .filter(|&(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + name.len()..].chars().next();
            !before.is_some_and(word) && !after.is_some_and(word)
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn module(source: &str) -> Script {
        Script {
            path: "./logic.lts".to_owned(),
            key: "logic.lts".to_owned(),
            library: true,
            source: source.to_owned(),
            imports: Vec::new(),
            names: Vec::new(),
        }
    }

    const LOGIC: &str = "(function (__ljos_url, __ljos_imports) {\"use strict\";function square(n) {\n  return n * n;\n}\nconst cube = (n) => n * n * n;\nconst count = 3;\n;return { get square() { return square; }, get cube() { return cube; }, get count() { return count; } };\n})";

    #[test]
    fn a_word_is_counted_where_it_stands_alone() {
        assert_eq!(written("f1(f12, f1) // f1", "f1"), 3);
        assert_eq!(written("$f1 f1_ af1", "f1"), 0);
    }

    #[test]
    fn an_export_nothing_reads_goes_with_its_function() {
        let mut script = module(LOGIC);
        let pruned = prune_module(&mut script, &set(&["count"]));
        assert_eq!(pruned, Some(Pruned::Exports(set(&["cube", "square"]))));
        assert!(script.source.contains("get count()"), "{}", script.source);
        assert!(!script.source.contains("get square()"), "{}", script.source);
        assert!(
            !script.source.contains("function square"),
            "{}",
            script.source
        );
        assert!(!script.source.contains("const cube"), "{}", script.source);
        // The lines stay where they were.
        assert_eq!(
            script.source.matches('\n').count(),
            LOGIC.matches('\n').count(),
            "{}",
            script.source
        );
    }

    #[test]
    fn a_cut_declaration_leaves_the_statements_either_side_apart() {
        let source = "(function (__ljos_url, __ljos_imports) {\"use strict\";const n = 1\nfunction dead() {\n  return 2;\n}\n[0].length\nfunction live() {\n  return n;\n}\n;return { get live() { return live; }, get dead() { return dead; } };\n})";
        let mut script = module(source);
        let pruned = prune_module(&mut script, &set(&["live"]));
        assert_eq!(pruned, Some(Pruned::Exports(set(&["dead"]))));
        assert!(
            script.source.contains("const n = 1\n;\n\n\n[0].length"),
            "{}",
            script.source
        );
    }

    #[test]
    fn a_function_read_by_an_escaped_name_stays() {
        let source = "(function (__ljos_url, __ljos_imports) {\"use strict\";function helper() {\n  return 2;\n}\nfunction kept() {\n  return \\u0068elper();\n}\n;return { get kept() { return kept; }, get helper() { return helper; } };\n})";
        let mut script = module(source);
        let pruned = prune_module(&mut script, &set(&["kept"]));
        assert_eq!(pruned, Some(Pruned::Exports(set(&["helper"]))));
        assert!(!script.source.contains("get helper()"), "{}", script.source);
        assert!(
            script.source.contains("function helper()"),
            "{}",
            script.source
        );
    }

    #[test]
    fn a_module_s_exports_are_its_getters() {
        assert_eq!(exports(LOGIC), Some(set(&["count", "cube", "square"])));
        let mut script = module(LOGIC);
        prune_module(&mut script, &set(&["count"]));
        assert_eq!(exports(&script.source), Some(set(&["count"])));
        assert_eq!(exports(SKIPPED_MODULE), Some(set(&[])));
        // A script of JavaScript writes its names through.
        let script = "(function (__ljos_url, __ljos_imports, __ljos_scope) {var n = 1;\n;return { get n() { return n; }, set n(v) { n = v; } };\n})";
        assert_eq!(exports(script), None);
    }

    #[test]
    fn a_function_a_kept_export_calls_stays() {
        let source = "(function (__ljos_url, __ljos_imports) {\"use strict\";function square(n) {\n  return n * n;\n}\nfunction area(n) {\n  return square(n);\n}\n;return { get square() { return square; }, get area() { return area; } };\n})";
        let mut script = module(source);
        let pruned = prune_module(&mut script, &set(&["area"]));
        assert_eq!(pruned, Some(Pruned::Exports(set(&["square"]))));
        assert!(
            script.source.contains("function square"),
            "{}",
            script.source
        );
        assert!(!script.source.contains("get square()"), "{}", script.source);
    }

    #[test]
    fn a_module_nothing_reads_is_not_run() {
        let mut script = module(LOGIC);
        assert_eq!(prune_module(&mut script, &set(&[])), Some(Pruned::Skipped));
        assert_eq!(script.source, SKIPPED_MODULE);
    }

    #[test]
    fn a_module_read_whole_or_a_script_is_as_it_was() {
        let mut script = module(LOGIC);
        assert_eq!(prune_module(&mut script, &set(&["*"])), None);
        assert_eq!(
            prune_module(&mut script, &set(&["square", "cube", "count"])),
            None
        );
        assert_eq!(script.source, LOGIC);
        let mut js = module(LOGIC);
        js.key = "logic.js".to_owned();
        assert_eq!(prune_module(&mut js, &set(&[])), None);
        assert_eq!(js.source, LOGIC);
    }

    #[test]
    fn a_function_only_a_hollow_expression_calls_is_cut_with_its_line() {
        let source = "// Main.qml, compiled by ljos_compiler: a function per binding, handler and method.\n\n// Main.qml:4:12 Item.width\nexport function f0() {\n  return (1);\n}\n\n// Main.qml:7:16 Rectangle.width\nexport function f1() {\n  return (2);\n}\n\n// Main.qml:8:16 Rectangle.height\nexport function f2() {\n  return (3);\n}\n";
        let out = without_functions(source, &HashSet::from(["f1"])).expect("cut");
        assert_eq!(
            out,
            "// Main.qml, compiled by ljos_compiler: a function per binding, handler and method.\n\n// Main.qml:4:12 Item.width\nexport function f0() {\n  return (1);\n}\n\n// Main.qml:8:16 Rectangle.height\nexport function f2() {\n  return (3);\n}\n"
        );
    }
}
