//! `match`, `is` and the pipe `|>` written away (docs/DIALECT.md §4.21): one desugar,
//! which every reader of a script calls before it reads one.

use oxc_allocator::Allocator;
use oxc_ast::ast::Comment;
use oxc_ast_visit::VisitMut;
use oxc_parser::{
    Parser,
    qml::{
        ast::{
            LjosBindingValue, LjosDocument, LjosImport, LjosMember, LjosModuleImport, LjosObject,
            LjosQualifiedName, LjosTypeName,
        },
        sugar::{self, Edit},
    },
};
use oxc_span::{SourceType, Span};

pub use oxc_parser::qml::sugar::SpanMap;

use crate::{Diagnostic, Parsed, Scripts};

/// A script's text with `match`, `is` and `|>` written away.
#[derive(Debug, Clone)]
pub struct Desugared {
    /// Plain TypeScript: line N of it is line N of the input.
    pub text: String,
    /// From offsets in `text` to offsets in the input.
    pub map: SpanMap,
    /// The input's syntax errors, the desugar's among them, at the input's
    /// spans. `text` is still written where there are some: a pattern in
    /// error matches nothing.
    pub diagnostics: Vec<Diagnostic>,
    /// The keyword of each `match`, `is` and `|>` in the input, in order.
    pub uses: Vec<Span>,
}

/// `text`, a script or module, with `match`, `is` and `|>` written away. It is
/// read as a TypeScript module, which a QML file's script, an `.lts` module
/// and a `.ts` module all parse as.
pub fn desugar(text: &str) -> Desugared {
    let allocator = Allocator::default();
    let source_type = SourceType::ts().with_module(true);
    let (parsed, edits) = Parser::new(&allocator, text, source_type).parse_with_sugar();
    let (lowered, map) = lower(text, &edits);
    Desugared {
        text: lowered,
        map,
        diagnostics: parsed
            .diagnostics
            .into_iter()
            .map(Diagnostic::from)
            .collect(),
        uses: uses(&edits),
    }
}

fn lower(text: &str, edits: &[Edit]) -> (String, SpanMap) {
    if edits.is_empty() {
        (text.to_owned(), SpanMap::identity(text.len() as u32))
    } else {
        sugar::lower(text, edits)
    }
}

fn uses(edits: &[Edit]) -> Vec<Span> {
    let mut uses: Vec<Span> = edits.iter().filter_map(|e| e.keyword).collect();
    uses.sort_by_key(|s| s.start);
    uses
}

/// A QML document's desugared text, and its tree.
#[derive(Debug)]
pub struct Lowered<'a> {
    /// The document with `match` and `is` written away, and a comparison
    /// TypeScript would read type arguments in written in parentheses:
    /// `source` itself when it has none of them.
    pub text: &'a str,
    /// The tree of `text`, at `text`'s spans. Its diagnostics are the
    /// source's, at the source's spans.
    pub parsed: Parsed<'a>,
    /// From offsets in `text` to offsets in the source.
    pub map: SpanMap,
    /// The keyword of each `match` and `is` in the source, in order.
    pub uses: Vec<Span>,
}

/// Parses the QML document `source`, and parses it again desugared when it
/// uses `match` or `is`, or compares where TypeScript has type arguments.
pub fn parse_lowered<'a>(allocator: &'a Allocator, source: &'a str) -> Lowered<'a> {
    parse_lowered_as(allocator, source, Scripts::Qml)
}

/// [`parse_lowered`] for a document whose scripts are `scripts`. A typed
/// one is written with a `;` before a line that starts with `as` where QML
/// has a cast, so that its scripts read the same on their own.
pub fn parse_lowered_as<'a>(
    allocator: &'a Allocator,
    source: &'a str,
    scripts: Scripts,
) -> Lowered<'a> {
    let (first, edits) = crate::parse_first(allocator, source, scripts);
    if edits.is_empty() || first.panicked {
        return Lowered {
            text: source,
            parsed: first,
            map: SpanMap::identity(source.len() as u32),
            uses: uses(&edits),
        };
    }
    let (text, map) = sugar::lower(source, &edits);
    let text: &'a str = allocator.alloc_str(&text);
    let (mut parsed, more) = crate::parse_first(allocator, text, scripts);
    debug_assert!(
        more.is_empty(),
        "the desugared text has nothing to write away"
    );
    // What the source has wrong is said at its own spans; the desugared
    // text is wrong where the source is, or in no other place.
    parsed.diagnostics = first.diagnostics;
    Lowered {
        text,
        parsed,
        map,
        uses: uses(&edits),
    }
}

/// The QML document `source` with each comparison that TypeScript would read
/// type arguments in written in parentheses, `(a < b) > (c)`, and all else as
/// it is: what it says in QML, a document whose scripts are typed then says
/// too. None where it says so already, and where its scripts are JavaScript
/// whatever the file is, by `pragma Scripts: JavaScript`.
pub fn for_typescript(source: &str) -> Option<String> {
    let allocator = Allocator::default();
    let (parsed, mut edits) = crate::parse_first(&allocator, source, Scripts::Qml);
    if parsed.panicked || crate::pragma_says(&parsed.document, "Scripts", "JavaScript") {
        return None;
    }
    edits.retain(|edit| edit.comparison);
    (!edits.is_empty()).then(|| sugar::lower(source, &edits).0)
}

/// Moves every span of `parsed`, a desugared document's tree, to the
/// source's.
pub(crate) fn remap(parsed: &mut Parsed<'_>, map: &SpanMap) {
    let mut remap = Remap(map);
    let document: &mut LjosDocument<'_> = &mut parsed.document;
    document.span = map.span(document.span);
    for pragma in &mut document.pragmas {
        pragma.span = map.span(pragma.span);
        for value in &mut pragma.values {
            value.span = map.span(value.span);
        }
    }
    for import in &mut document.imports {
        remap.import(import);
    }
    for import in &mut document.module_imports {
        remap.module_import(import);
    }
    remap.object(&mut document.root);
    for comment in &mut parsed.comments {
        remap.comment(comment);
    }
}

struct Remap<'m>(&'m SpanMap);

impl Remap<'_> {
    fn import(&mut self, import: &mut LjosImport<'_>) {
        import.span = self.0.span(import.span);
        if let oxc_parser::qml::ast::LjosImportSource::Module(name) = &mut import.source {
            self.name(name);
        }
        if let Some(alias) = &mut import.alias {
            self.visit_identifier_name(alias);
        }
    }

    fn module_import(&mut self, import: &mut LjosModuleImport<'_>) {
        import.span = self.0.span(import.span);
        import.specifier_span = self.0.span(import.specifier_span);
        if let Some(namespace) = &mut import.namespace {
            self.visit_identifier_name(namespace);
        }
        for name in &mut import.names {
            name.span = self.0.span(name.span);
            self.visit_identifier_name(&mut name.imported);
            if let Some(local) = &mut name.local {
                self.visit_identifier_name(local);
            }
        }
    }

    fn name(&mut self, name: &mut LjosQualifiedName<'_>) {
        name.span = self.0.span(name.span);
    }

    fn type_name(&mut self, ty: &mut LjosTypeName<'_>) {
        ty.span = self.0.span(ty.span);
        self.name(&mut ty.name);
    }

    fn object(&mut self, object: &mut LjosObject<'_>) {
        object.span = self.0.span(object.span);
        self.name(&mut object.type_name);
        if let Some(on) = &mut object.on {
            self.name(on);
        }
        for member in &mut object.members {
            self.member(member);
        }
    }

    fn value(&mut self, value: &mut LjosBindingValue<'_>) {
        match value {
            LjosBindingValue::Expression(e) => self.visit_expression(e),
            LjosBindingValue::Statement(s) => self.visit_statement(s),
            LjosBindingValue::Object(o) => self.object(o),
            LjosBindingValue::Objects(list) => {
                for o in list {
                    self.object(o);
                }
            }
        }
    }

    fn member(&mut self, member: &mut LjosMember<'_>) {
        match member {
            LjosMember::Object(o) => self.object(o),
            LjosMember::Binding(b) => {
                b.span = self.0.span(b.span);
                self.name(&mut b.name);
                self.value(&mut b.value);
            }
            LjosMember::Property(p) => {
                p.span = self.0.span(p.span);
                if let Some(ty) = &mut p.type_name {
                    self.type_name(ty);
                }
                self.visit_identifier_name(&mut p.name);
                if let Some(value) = &mut p.value {
                    self.value(value);
                }
            }
            LjosMember::Signal(s) => {
                s.span = self.0.span(s.span);
                self.visit_identifier_name(&mut s.name);
                for param in &mut s.params {
                    self.visit_identifier_name(&mut param.name);
                    if let Some(ty) = &mut param.type_name {
                        self.type_name(ty);
                    }
                }
            }
            LjosMember::Function(f) => {
                self.visit_function(f, oxc_syntax::scope::ScopeFlags::Function)
            }
            LjosMember::InlineComponent(c) => {
                c.span = self.0.span(c.span);
                if let Some(export) = &mut c.export {
                    *export = self.0.span(*export);
                }
                self.visit_identifier_name(&mut c.name);
                self.object(&mut c.object);
            }
            LjosMember::Enum(e) => {
                e.span = self.0.span(e.span);
                self.visit_identifier_name(&mut e.name);
                for m in &mut e.members {
                    self.visit_identifier_name(&mut m.name);
                }
            }
        }
    }

    fn comment(&mut self, comment: &mut Comment) {
        comment.span = self.0.span(comment.span);
        comment.attached_to = self.0.start(comment.attached_to);
    }
}

impl<'a> VisitMut<'a> for Remap<'_> {
    fn visit_span(&mut self, it: &mut Span) {
        *it = self.0.span(*it);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lowered(text: &str) -> String {
        let out = desugar(text);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(
            out.text.lines().count(),
            text.lines().count(),
            "lines kept: {}",
            out.text
        );
        out.text
    }

    #[test]
    fn a_match_on_a_name_tests_the_name() {
        assert_eq!(
            lowered("const n = match (k) { when \"a\": 1; when \"b\" or \"c\": 2; default: 0; }\n"),
            "const n = (() => { if (k === \"a\") return 1; if ((k === \"b\" || k === \"c\")) return 2; return 0;})()\n"
        );
    }

    #[test]
    fn a_match_on_an_expression_reads_it_once() {
        assert_eq!(
            lowered("f(match (a.b) { when 1: \"one\"; })\n"),
            "f((() => { const $s = a.b; if ($s === 1) return \"one\"; return $nomatch($s as never);})())\n"
        );
    }

    #[test]
    fn a_binding_and_a_guard_nest() {
        assert_eq!(
            lowered(
                "x = match (p) { when { kind: \"c\", let r } and if (r > 0): r; default: 0; }\n"
            ),
            "x = (() => { { if (typeof p === \"object\" && p !== null && \"kind\" in p && p.kind === \"c\" && \"r\" in p) { const r = p.r; if ((r > 0)) { return r; } } } return 0;})()\n"
        );
    }

    /// The rest of the document is not lowered, and what is said of its
    /// scripts by a pragma is not of the file.
    #[test]
    fn a_comparison_is_written_for_a_typed_document() {
        let written = |body: &str| for_typescript(&format!("Item {{ {body} }}\n"));
        assert_eq!(
            written("a: match (low < mid > (high)) { when true: 1; default: 0; }").as_deref(),
            Some("Item { a: match ((low < mid) > (high)) { when true: 1; default: 0; } }\n")
        );
        assert_eq!(
            written("onA: {\n  f()\n  low < mid, high > (low)\n}").as_deref(),
            Some("Item { onA: {\n  f()\n  ;(low < mid), high > (low)\n} }\n")
        );
        for same in [
            "a: (low < mid) > (high)",
            "a: low < mid",
            "a: match (b) { when 1: 2; default: 0; }",
        ] {
            assert_eq!(written(same), None, "{same}");
        }
        let stays = "pragma Scripts: JavaScript\nItem { a: low < mid > (high) }\n";
        assert_eq!(for_typescript(stays), None);
    }

    #[test]
    fn lines_stay_where_they_are() {
        let text = "const n = match (k) {\n  when 1: 2;\n  default: 3;\n}\nconst m = n\n";
        let out = desugar(text);
        assert!(out.diagnostics.is_empty());
        let lines: Vec<&str> = out.text.lines().collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[4], "const m = n");
        // `return 2` is on the line of `2`.
        assert!(lines[1].contains("return 2"), "{lines:?}");
        let two = out.text.find("return 2").unwrap() as u32 + 7;
        assert_eq!(out.map.start(two), text.find("2;").unwrap() as u32);
    }

    #[test]
    fn a_value_on_the_line_after_its_colon_is_what_the_arm_returns() {
        // A `return` that ends its line returns nothing, so the line
        // break the lowering keeps is written before it.
        let out = lowered(
            "match (k) { when 1:\n  f(); when let x and if (x > 1):\n  g(x); default:\n  h(); }\n",
        );
        assert_eq!(
            out,
            ";(() => { if (k === 1)\n return f(); { const x = k; if ((x > 1)) {\n return g(x); } }\n return h();})()\n"
        );
        let out = lowered("const t = a.b is\n  1\n");
        assert!(!out.contains("return\n"), "{out}");
        assert!(out.contains("\n return $s === 1"), "{out}");
    }

    #[test]
    fn a_block_as_an_arm_s_value_is_an_error_at_it_and_an_object_is_not() {
        for text in [
            "match (v) { when 1: { f(); } default: g(); }\n",
            "match (v) { when 1: { n = 1 }; default: g(); }\n",
            "match (v) { when 1: g(); default: {\n  f();\n} }\n",
        ] {
            let out = desugar(text);
            let [error] = out.diagnostics.as_slice() else {
                panic!("{text}: {:?}", out.diagnostics);
            };
            assert!(error.to_string().contains("not a block"), "{error}");
            assert_eq!(
                out.text.lines().count(),
                text.lines().count(),
                "{}",
                out.text
            );
        }
        assert_eq!(
            lowered("x = match (v) { when 1: { a: 1 }; when 2: { b }.b; default: {}; }\n"),
            "x = (() => { if (v === 1) return { a: 1 }; if (v === 2) return { b }.b; return {};})()\n"
        );
    }

    #[test]
    fn an_object_missing_its_separator_is_said_as_the_missing_separator() {
        // `{ a: 1 }` reads cleanly as an object, so what is wrong is the
        // `;` after it, not a block.
        for text in [
            "match (v) { when 1: { a: 1 } default: g(); }\n",
            "match (v) { when 1: { b } when 2: g(); }\n",
        ] {
            let out = desugar(text);
            let [error] = out.diagnostics.as_slice() else {
                panic!("{text}: {:?}", out.diagnostics);
            };
            let said = error.to_string();
            assert!(!said.contains("not a block"), "{text}: {said}");
            assert!(said.contains("`;`"), "{text}: {said}");
        }
    }

    #[test]
    fn an_is_with_a_binding_declares_it_before_the_statement() {
        assert_eq!(
            lowered("if (v is [let a, ...]) use(a)\n"),
            "let a; if ((Array.isArray(v) && v.length >= 1 && ((a = v[0]), true))) use(a)\n"
        );
    }

    #[test]
    fn a_block_declares_a_name_once_however_many_is_bind_it() {
        assert_eq!(
            lowered("{ if (a is let x) f(x)\nif (b is let x) f(x) }\nif (c is let x) f(x)\n"),
            "{ let x; if ((((x = a), true))) f(x)\nif ((((x = b), true))) f(x) }\nlet x; if ((((x = c), true))) f(x)\n"
        );
    }

    #[test]
    fn a_switch_s_clauses_declare_what_an_is_binds_before_the_switch() {
        // A jump enters the clauses at any of them, so a `let` in one is in
        // its dead zone in the next.
        assert_eq!(
            lowered(
                "switch (v) { case 1: if (a is let x) f(x); break; case 2: if (b is let x) f(x) }\n"
            ),
            "let x; switch (v) { case 1: if ((((x = a), true))) f(x); break; case 2: if ((((x = b), true))) f(x) }\n"
        );
        // Before its label, a `switch` nested in a clause, and an `if`
        // whose body the `switch` is.
        assert_eq!(
            lowered("l: switch (v) { case 1: switch (w) { default: if (a is let x) break l; } }\n"),
            "let x; l: switch (v) { case 1: switch (w) { default: if ((((x = a), true))) break l; } }\n"
        );
        assert_eq!(
            lowered("if (c) switch (v) { default: if (a is let x) f(x) }\n"),
            "let x; if (c) switch (v) { default: if ((((x = a), true))) f(x) }\n"
        );
        // A block in a clause is a scope with one way in, and keeps its own.
        assert_eq!(
            lowered("switch (v) { case 1: { if (a is let x) f(x) } }\n"),
            "switch (v) { case 1: { let x; if ((((x = a), true))) f(x) } }\n"
        );
    }

    #[test]
    fn a_var_pattern_is_declared_with_var() {
        assert_eq!(
            lowered("if (v is [let a, var b]) use(a, b)\n"),
            "let a; var b; if ((Array.isArray(v) && v.length === 2 && ((a = v[0]), true) && ((b = v[1]), true))) use(a, b)\n"
        );
    }

    #[test]
    fn a_match_that_awaits_is_an_async_arrow_awaited() {
        assert_eq!(
            lowered("async function f() { return match (await g()) { when 1: 2; default: 3; } }\n"),
            "async function f() { return (await (async () => { const $s = await g(); if ($s === 1) return 2; return 3;})()) }\n"
        );
    }

    #[test]
    fn a_match_that_yields_is_a_generator_delegated_to() {
        assert_eq!(
            lowered("function* f() { return match (yield 1) { when 1: yield 2; default: 3; } }\n"),
            "function* f() { return (yield* (function* () { const $s = yield 1; if ($s === 1) return yield 2; return 3;}).apply(this, arguments)) }\n"
        );
    }

    #[test]
    fn an_is_that_yields_in_an_async_generator_is_an_async_generator() {
        assert_eq!(
            lowered("async function* f() { return (yield await a) is 1; }\n"),
            "async function* f() { return (yield* (async function* () { const $s = (yield await a); return $s === 1}).apply(this, arguments)); }\n"
        );
    }

    #[test]
    fn a_yield_of_a_function_inside_a_match_is_not_the_match_s() {
        assert_eq!(
            lowered(
                "function* f() { return match (a) { when 1: function* () { yield 2 }; default: 3; } }\n"
            ),
            "function* f() { return (() => { if (a === 1) return function* () { yield 2 }; return 3;})() }\n"
        );
    }

    #[test]
    fn a_super_in_a_match_that_yields_is_an_error_at_it() {
        let text = "class A extends B { *f() { return match (super.x) { when 1: yield 2; default: 3; } } }\n";
        let out = desugar(text);
        let [error] = out.diagnostics.as_slice() else {
            panic!("{:?}", out.diagnostics);
        };
        assert!(
            error.to_string().contains("no `super` or `new.target`"),
            "{error}"
        );
        // A `match` that does not yield is an arrow, which has the method's.
        let text = "class A extends B { *f() { return match (super.x) { when 1: 2; default: new.target; } } }\n";
        assert!(desugar(text).diagnostics.is_empty());
    }

    #[test]
    fn a_match_in_a_match_is_written_away_too() {
        let out = lowered(
            "y = match (a) { when 1: match (b) { when 2: 3; default: 4; }; default: 5; }\n",
        );
        assert!(!out.contains("match"), "{out}");
        assert!(!out.contains("when"), "{out}");
    }

    #[test]
    fn match_as_a_name_is_still_a_name() {
        let text = "const match = 1; match(2); match\n(3)\n";
        assert_eq!(lowered(text), text);
    }

    /// Between parentheses the parser does not know yet whether it reads a
    /// value, an arrow's parameters or a call's arguments, and may read what
    /// is there twice or by another way than elsewhere.
    #[test]
    fn what_is_in_parentheses_is_written_away_as_it_is_outside_them() {
        let values = [
            "match (k) { when 1: 2; default: 3 }",
            "match (a.b) { when 1: 2; default: 3 }",
            "match (k) { when 1: (c) => c; default: (d is 1) }",
            "k is 1",
            "k is 1 or 2",
            "a.b is 1",
            "a.b is { c: 1 }",
            "(k) is 1",
            "[k] is [1]",
            "k + 1 is 1 && c",
            "a |> f(%)",
            "a.b |> % + 1 |> g(%)",
            "[a] |> f(%)",
            // Names that are words of TypeScript in front of another name.
            "out is 1",
            "declare is 1",
            "readonly |> f(%)",
        ];
        let places = [
            ("(", ")"),
            ("((", "))"),
            ("(", ", 1)"),
            ("(1, ", ")"),
            ("([1], ", ")"),
            ("(y = ", ")"),
            ("([y] = ", ")"),
            ("(c ? ", " : 0)"),
            ("(c ? 0 : ", ")"),
            ("c ? (", ") : 0"),
            ("c ? (d) : (", ")"),
            ("f(", ")"),
            ("f<T>(", ")"),
            ("async(", ")"),
            ("async(1, ", ")"),
            ("(d = ", ") => d"),
            ("(d: T = ", "): T => d"),
            ("({ d = ", " }) => d"),
            ("({ d = ", " }: T) => d"),
            ("([d = ", "]) => d"),
            ("async (d = ", ") => d"),
            ("<T,>(d = ", ") => d"),
            ("({ d: ", " })"),
            ("({ d() { return ", " } })"),
            ("({ get d() { return ", " } })"),
            ("([", "])"),
            ("(`${", "}`)"),
            ("(d => ", ")"),
            ("((d) => (", "))"),
        ];
        for value in values {
            let alone = lowered(&format!("x = {value}\n"));
            let (declared, alone) = alone.split_once("x = ").expect("the assignment");
            let alone = alone.trim_end();
            for (before, after) in places {
                let text = format!("x = {before}{value}{after}\n");
                assert_eq!(
                    lowered(&text),
                    format!("{declared}x = {before}{alone}{after}\n"),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn what_the_proposal_leaves_out_is_an_error_at_it() {
        for (text, at) in [
            ("x = match (v) { when Some(let y: y; default: 0; }", ":"),
            ("x = match (v) { when < 3: 1; default: 0; }", "<"),
            ("x = match (v) { when 1 and 2 or 3: 1; default: 0; }", "or"),
            ("x = match (v) { when /a/g: 1; default: 0; }", "/a/g"),
            ("x = match (v) { when { ...let r }: 1; default: 0; }", "..."),
            ("x = match (v) { when not let y: 1; default: 0; }", "let"),
        ] {
            let out = desugar(text);
            let first = out.diagnostics.first().unwrap_or_else(|| panic!("{text}"));
            assert_eq!(
                first.span.start as usize,
                text.find(at).unwrap(),
                "{text}: {first:?}"
            );
        }
    }

    #[test]
    fn an_extractor_reads_its_list_into_a_temporary_declared_in_the_arrow() {
        assert_eq!(
            lowered("x = match (v) { when Some(let y): y; default: 0; }\n"),
            "x = (() => { let $x0; { if ((($x0 = $extract(v, Some, 1, 0)), true) && $x0 !== undefined) { const y = $x0[0]; return y; } } return 0;})()\n"
        );
    }

    #[test]
    fn an_is_with_an_extractor_declares_the_temporary_with_the_names() {
        assert_eq!(
            lowered("if (v is P(let a, ...)) use(a)\n"),
            "let a; let $x0; if (((($x0 = $extract(v, P, 1, 1)), true) && $x0 !== undefined && ((a = $x0[0]), true))) use(a)\n"
        );
        // Without a name to declare at the statement, the temporary is the
        // arrow's own.
        assert_eq!(
            lowered("ok = v is P(1)\n"),
            "ok = (() => { let $x0; return (($x0 = $extract(v, P, 1, 0)), true) && $x0 !== undefined && $x0[0] === 1})()\n"
        );
    }

    #[test]
    fn an_extractor_s_list_may_start_on_the_next_line_as_a_call_s_may() {
        assert_eq!(
            lowered("x = match (v) { when P\n(1): 1; default: 0; }\n"),
            "x = (() => { let $x0; if ((($x0 = $extract(v, P, 1, 0)), true) && $x0 !== undefined\n && $x0[0] === 1) return 1; return 0;})()\n"
        );
    }

    #[test]
    fn a_pipe_chain_is_one_arrow_whose_steps_are_consts() {
        assert_eq!(
            lowered("x = a |> f(%) |> g(%, %)\n"),
            "x = (() => { const $0 = a; const $1 = f($0); return g($1, $1);})()\n"
        );
    }

    // A file that writes `$0`, `$s` or `$$x` keeps reading its own names:
    // the lowering's start with one `$` more.
    #[test]
    fn the_lowering_declares_no_name_the_file_writes() {
        assert_eq!(
            lowered("x = a |> % + $0\n"),
            "x = (() => { const $$0 = a; return $$0 + $0;})()\n"
        );
        assert_eq!(
            lowered("x = match (a.b) { when 1: $s; default: $$t }\n"),
            "x = (() => { const $$$s = a.b; if ($$$s === 1) return $s; return $$t;})()\n"
        );
        // A name spelled with escapes is the name it spells.
        for written in [r"\u00240", r"\u{24}0", r"$\u0030", r"\u{0024}\u{30}"] {
            assert_eq!(
                lowered(&format!("x = a |> % + {written}\n")),
                format!("x = (() => {{ const $$0 = a; return $$0 + {written};}})()\n"),
                "{written}"
            );
        }
        // The escape's `}` is found among bytes, so a character of more than
        // one byte after it does not hide it.
        assert_eq!(
            lowered("x = a |> % + \\u{24}0/*€*/\n"),
            "x = (() => { const $$0 = a; return $$0 + \\u{24}0;})()/*€*/\n"
        );
        assert_eq!(
            lowered("x = match (a.b) { when 1: \\u0024s; default: 0 }\n"),
            "x = (() => { const $$s = a.b; if ($$s === 1) return \\u0024s; return 0;})()\n"
        );
    }

    #[test]
    fn a_pipe_in_a_body_has_its_own_topic_and_its_head_reads_the_outer_one() {
        assert_eq!(
            lowered("x = 3 |> (% + 1 |> % * 10) + %\n"),
            "x = (() => { const $0 = 3; return ((() => { const $1 = $0 + 1; return $1 * 10;})()) + $0;})()\n"
        );
    }

    #[test]
    fn a_pipe_keeps_its_lines_and_maps_the_topic_to_the_percent() {
        let text = "x = a\n  |> f(%)\n  |> g(%)\ny = 1\n";
        let out = lowered(text);
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[1].contains("f($0)"), "{lines:?}");
        assert!(lines[2].contains("g($1)"), "{lines:?}");
        assert_eq!(lines[3], "y = 1");
        let topic = desugar(text);
        let at = topic.text.find("g($1)").unwrap() as u32 + 2;
        assert_eq!(
            topic.map.span(Span::sized(at, 2)),
            Span::sized(text.rfind('%').unwrap() as u32, 1)
        );
        assert!(topic.map.is_written(at));
    }

    #[test]
    fn a_pipe_statement_after_a_line_with_no_semicolon_starts_with_one() {
        assert_eq!(
            lowered("f()\nx |> g(%)\n"),
            "f()\n;(() => { const $0 = x; return g($0);})()\n"
        );
    }

    #[test]
    fn a_pipe_that_awaits_is_an_async_arrow_awaited() {
        assert_eq!(
            lowered("async function f(p) { return await p |> % + 1 }\n"),
            "async function f(p) { return (await (async () => { const $0 = await p; return $0 + 1;})()) }\n"
        );
    }

    #[test]
    fn a_pipe_that_yields_is_a_generator_delegated_to() {
        assert_eq!(
            lowered("function* f() { return 1 |> (yield %) }\n"),
            "function* f() { return (yield* (function* () { const $0 = 1; return (yield $0);}).apply(this, arguments)) }\n"
        );
    }

    #[test]
    fn percent_after_an_operand_is_the_remainder() {
        assert_eq!(
            lowered("x = n |> % % 3\ny = n % 2\n"),
            "x = (() => { const $0 = n; return $0 % 3;})()\ny = n % 2\n"
        );
    }

    #[test]
    fn the_pipe_s_keyword_is_its_first_bar() {
        let out = desugar("x = a |> f(%) |> g(%)\n");
        assert_eq!(out.uses, vec![Span::sized(6, 2)]);
    }

    #[test]
    fn what_the_pipe_forbids_is_an_error_at_it() {
        for (text, at, says) in [
            ("x = n |> 1", "1", "does not use its topic"),
            ("x = n |> % |> 2", "2", "does not use its topic"),
            ("x = % + 1", "%", "there is no pipe here"),
            ("x = n |> () => %", "()", "arrow function"),
            ("x = n |> % ? 1 : 2", "% ?", "conditional"),
            ("x = n |> y = %", "y =", "assignment"),
            ("function* f() { n |> yield % }", "yield", "`yield`"),
            ("x = n |> (() => 1)()", "(", "does not use its topic"),
        ] {
            let out = desugar(text);
            let [first] = out.diagnostics.as_slice() else {
                panic!("{text}: {:?}", out.diagnostics);
            };
            assert_eq!(
                first.span.start as usize,
                text.find(at).unwrap(),
                "{text}: {first:?}"
            );
            assert!(first.to_string().contains(says), "{text}: {first}");
        }
        // The other pipes of other proposals are not read.
        for text in ["x = n |>> f(%)", "x = n |?> f(%)", "x = n +> f(%)"] {
            assert!(!desugar(text).diagnostics.is_empty(), "{text}");
        }
    }

    #[test]
    fn a_closure_in_a_body_reads_the_topic_of_its_own_evaluation() {
        // Each evaluation has its own `const`, so `% * 10` is the `n` it
        // was made for.
        assert_eq!(
            lowered("x = a.map(n => n |> (() => % * 10))\n"),
            "x = a.map(n => (() => { const $0 = n; return (() => $0 * 10);})())\n"
        );
    }

    // The checker drops a rule of style about what the desugar wrote, and a
    // member's name in a pattern is the author's.
    #[test]
    fn a_member_read_by_a_pattern_is_named_by_the_source() {
        let text = "x = p is { size: 3 }\n";
        let out = desugar(text);
        // The test that it is there, and the read of it.
        let named: Vec<_> = out.text.match_indices("size").collect();
        assert_eq!(named.len(), 2, "{}", out.text);
        for (at, _) in named {
            assert!(!out.map.is_written(at as u32), "{}", out.text);
            assert_eq!(out.map.start(at as u32), text.find("size").unwrap() as u32);
        }
    }

    #[test]
    fn a_document_parses_desugared_with_its_spans_as_written() {
        let allocator = Allocator::default();
        let source =
            "Item {\n    width: match (k) { when 1: 10; default: 20; }\n    height: 3\n}\n";
        let parsed = crate::parse(&allocator, source);
        assert!(parsed.is_ok(), "{:?}", parsed.diagnostics);
        let LjosMember::Binding(width) = &parsed.document.root.members[0] else {
            panic!()
        };
        let LjosBindingValue::Expression(e) = &width.value else {
            panic!()
        };
        let span = oxc_span::GetSpan::span(e);
        assert_eq!(
            crate::text(source, span),
            "match (k) { when 1: 10; default: 20; }"
        );
        let LjosMember::Binding(height) = &parsed.document.root.members[1] else {
            panic!()
        };
        assert_eq!(crate::text(source, height.span), "height: 3");
    }

    // The placeholder the parser leaves for a topic is built as every other
    // name it reads, so an AST read with hashes off has none hashed.
    #[test]
    fn a_topic_is_named_as_the_parser_names_any_identifier() {
        use oxc_ast::ast::{Expression, Ident, Statement};
        use oxc_parser::ParseOptions;

        fn argument<'a>(text: &'a str, allocator: &'a Allocator) -> Ident<'a> {
            let options = ParseOptions {
                enable_ident_hashes: false,
                ..ParseOptions::default()
            };
            let (parsed, _) = Parser::new(allocator, text, SourceType::ts())
                .with_options(options)
                .parse_with_sugar();
            let Some(Statement::ExpressionStatement(statement)) = parsed.program.body.first()
            else {
                panic!("{text}")
            };
            let Expression::CallExpression(call) = &statement.expression else {
                panic!("{text}")
            };
            let Some(Expression::Identifier(id)) = call.arguments[0].as_expression() else {
                panic!("{text}")
            };
            id.name
        }
        let allocator = Allocator::default();
        assert_eq!(
            argument("f(%)", &allocator),
            argument("f($topic)", &allocator)
        );
    }
}
