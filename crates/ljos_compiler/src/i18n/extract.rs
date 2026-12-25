//! Finds Ljós's own messages in a file: every `t`, `msg`, `plural`,
//! `select` and `selectOrdinal` of `Ljos.Core`, read by
//! [`message_of`](super::message::message_of), so a catalogue holds each
//! message under the key the running program asks for (docs/DIALECT.md
//! §4.13).
//!
//! The reading is of the syntax alone, as [`extract_qml`](super::extract_qml)
//! is: a QML file's macros are those of a file that sees `Ljos.Core`, by the
//! rule the compiler has (`ljos_front::project::Summary::sees`), a module's
//! those it imports from `@ljos/core` under their own names. It needs no
//! types, so a file the compiler cannot compile yet is still read.
//!
//! A macro, or a choice (`plural`, `select`, `selectOrdinal`) inside a
//! message, is one only where the name is the macro, as the compiler reads
//! it: in a module, where the name is the import; in a QML file, where
//! neither the script, an id, the object the script is on nor the root of a
//! component around it binds the name. A QML file's scripts are read by the
//! compiler's own reading of a script (`crate::js::analyze_with`), so a
//! `t` a script declares, or a parameter of that name, is the script's here
//! as it is there. So is a parameter of a signal the object declares, in
//! its handler. What a type gives its objects is not known without types:
//! a choice named as a member of the object's type (`TextInput`'s
//! `select`), or a parameter of a signal of the type's (a handler in
//! `Connections`, or of a type's own signal), is read as a macro here and
//! as the type's by the compiler.

use oxc_allocator::Allocator;
use std::collections::HashSet;

use ljos_ir::Dialect;
use ljos_syntax::ast::{LjosBindingValue, LjosMember, LjosObject};
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, ImportDeclarationSpecifier,
    ImportOrExportKind, ModuleDeclaration, TaggedTemplateExpression,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;

use crate::js::{self, Form};

use super::message::{MessageCall, MessageError, call_message_in, tagged_message_in};
use super::{Lines, Note};

/// One message as it stands in a source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundMessage {
    /// What the macro says. Its `key` is never `None`: a `t` of a message
    /// made elsewhere has nothing for a catalogue and is not found.
    pub call: MessageCall,
    /// The line of the macro, from 1.
    pub line: u32,
}

/// What one file holds of Ljós's messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Messages {
    /// In source order.
    pub messages: Vec<FoundMessage>,
    /// A macro that says no message: what the checker says of it.
    pub notes: Vec<Note>,
    /// How many places did not parse. What did parse is still searched, but
    /// a message that is not in `messages` may be in one of these.
    pub syntax_errors: usize,
}

/// The messages of a QML file, a `.ljos` or a `.qml` one as `dialect` says.
/// Only a file that sees `Ljos.Core` has the macros: it imports the module
/// itself, without `as` (docs/DIALECT.md §4.3), or is a `.ljos` file with
/// the prelude (§4.24).
pub fn messages_qml(source: &str, dialect: Dialect) -> Messages {
    let ljos = dialect == Dialect::Ljos;
    let allocator = Allocator::default();
    // `match` and `is` are read as the scripts they stand for, as the
    // compiler reads them, and each message put back where the file has it.
    let ljos_syntax::Lowered {
        text, parsed, map, ..
    } = ljos_syntax::parse_lowered_as(&allocator, source, ljos_syntax::Scripts::of(ljos));
    let core = ljos_front::project::summarize(&parsed.document, ljos).sees(ljos_front::names::CORE);
    let mut scripts = Scripts {
        source: text,
        found: Vec::new(),
        unread: 0,
    };
    if core && !parsed.panicked {
        let root = &parsed.document.root;
        scripts.object(root, &[Component::of(root)]);
    }
    let mut messages = finish(scripts.found, source, |span| map.span(span));
    messages.syntax_errors = super::syntax_errors(&parsed) + scripts.unread;
    messages
}

/// The messages of a `.ts` or `.lts` module, whose key (its path) says
/// which: an `.lts` module is desugared first, and its lines are its own.
pub fn messages_module(key: &str, source: &str) -> Messages {
    if !crate::script::module::is_lts(key) {
        return module_text(source, source, |span| span);
    }
    let desugared = ljos_syntax::desugar(source);
    if !desugared.diagnostics.is_empty() {
        return Messages {
            syntax_errors: desugared.diagnostics.len(),
            ..Messages::default()
        };
    }
    module_text(source, &desugared.text, |span| desugared.map.span(span))
}

fn module_text(source: &str, text: &str, map: impl Fn(Span) -> Span) -> Messages {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, crate::script::module::source_type()).parse();
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let mut symbols = HashSet::new();
    for statement in &parsed.program.body {
        let Some(ModuleDeclaration::ImportDeclaration(import)) = statement.as_module_declaration()
        else {
            continue;
        };
        // A type-only import brings no value, so no macro.
        if import.import_kind == ImportOrExportKind::Type
            || import.source.value != crate::script::module::CORE_MODULE
        {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(it) = specifier
                && it.import_kind != ImportOrExportKind::Type
                && it.imported.name() == it.local.name
                && MACROS.contains(&it.local.name.as_str())
            {
                symbols.insert(it.local.symbol_id());
            }
        }
    }
    let any = !symbols.is_empty();
    let mut finder = Finder {
        scoping: semantic.scoping(),
        symbols,
        found: Vec::new(),
    };
    if any {
        finder.visit_program(&parsed.program);
    }
    let mut messages = finish(finder.found, source, map);
    messages.syntax_errors = parsed.diagnostics.len();
    messages
}

const MACROS: &[&str] = super::message::MACROS;

/// The names an object declares as its members.
fn declared(object: &LjosObject<'_>) -> Vec<String> {
    object
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Property(property) => Some(property.name.name.to_string()),
            LjosMember::Signal(signal) => Some(signal.name.name.to_string()),
            LjosMember::Function(function) => function.id.as_ref().map(|id| id.name.to_string()),
            _ => None,
        })
        .collect()
}

/// A component around a script, as the compiler's scope has it: the
/// names its root declares, and its ids.
#[derive(Clone)]
struct Component {
    declared: Vec<String>,
    ids: HashSet<String>,
}

impl Component {
    fn of(root: &LjosObject<'_>) -> Self {
        let mut ids = HashSet::new();
        ids_of(root, &mut ids);
        Component {
            declared: declared(root),
            ids,
        }
    }
}

fn is_component(object: &LjosObject<'_>) -> bool {
    object.type_name.parts.last() == Some(&"Component")
}

/// The ids of the component `object` is in, from `object` down: an
/// object that starts a component inside it has ids of its own.
fn ids_of(object: &LjosObject<'_>, ids: &mut HashSet<String>) {
    ids.extend(ljos_front::scope::object_id(object).map(str::to_owned));
    let component = is_component(object);
    for member in &object.members {
        match member {
            LjosMember::Object(child) if !component => ids_of(child, ids),
            LjosMember::Binding(binding) => {
                let starts = binding
                    .name
                    .as_simple()
                    .is_some_and(|name| ljos_front::scope::takes_component(&[name]));
                values_of(&binding.value, starts, ids);
            }
            LjosMember::Property(property) => {
                if let Some(value) = &property.value {
                    values_of(value, starts_component(property), ids);
                }
            }
            LjosMember::Object(_)
            | LjosMember::InlineComponent(_)
            | LjosMember::Function(_)
            | LjosMember::Signal(_)
            | LjosMember::Enum(_) => {}
        }
    }
}

/// `starts` when an object given here is a component's root, whose ids are
/// its own; a `Component` given there is not one, but what is in it is.
fn values_of(value: &LjosBindingValue<'_>, starts: bool, ids: &mut HashSet<String>) {
    let objects = match value {
        LjosBindingValue::Object(object) => std::slice::from_ref(object),
        LjosBindingValue::Objects(objects) => &objects[..],
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => &[],
    };
    for object in objects {
        if !starts || is_component(object) {
            ids_of(object, ids);
        }
    }
}

/// `property Component row: Item { … }`.
fn starts_component(property: &ljos_syntax::ast::LjosPropertyDeclaration<'_>) -> bool {
    property.type_name.as_ref().is_some_and(|type_name| {
        type_name.name.as_simple() == Some("Component") && !type_name.is_list
    })
}

/// Walks a QML file's objects and reads each script as the compiler does.
struct Scripts<'s> {
    source: &'s str,
    found: Vec<Result<MessageCall, MessageError>>,
    /// How many scripts could not be read, whose messages are not known.
    unread: usize,
}

impl Scripts<'_> {
    /// `roots` are the components the object is in, the outermost first.
    /// A component's ids are in sight of the components inside it.
    fn object(&mut self, object: &LjosObject<'_>, roots: &[Component]) {
        let own = declared(object);
        // What a handler of a signal the object declares is given.
        let signals: Vec<(&str, Vec<String>)> = object
            .members
            .iter()
            .filter_map(|member| match member {
                LjosMember::Signal(signal) => Some((
                    signal.name.name.as_str(),
                    signal
                        .params
                        .iter()
                        .map(|param| param.name.name.to_string())
                        .collect(),
                )),
                _ => None,
            })
            .collect();
        self.members(object, &own, &signals, roots);
    }

    /// The members of `object`, whose owner declares `own` and `signals`:
    /// the object itself, or, for a group (`font { … }`), the object the
    /// group is of, as the compiler reads a group's bindings as its owner's.
    fn members(
        &mut self,
        object: &LjosObject<'_>,
        own: &[String],
        signals: &[(&str, Vec<String>)],
        roots: &[Component],
    ) {
        // A `Component` starts a component, whose root is its object.
        let component = is_component(object);
        for member in &object.members {
            match member {
                LjosMember::Object(child) if ljos_front::scope::is_group(child) => {
                    self.members(child, own, signals, roots);
                }
                LjosMember::Object(child) if component => {
                    let mut inner = roots.to_vec();
                    inner.push(Component::of(child));
                    self.object(child, &inner);
                }
                LjosMember::Object(child) => self.object(child, roots),
                LjosMember::Binding(binding) => {
                    // `delegate: Item { … }`: the object is a component's
                    // root, as the compiler's scope reads it without types.
                    let starts = binding
                        .name
                        .as_simple()
                        .is_some_and(|name| ljos_front::scope::takes_component(&[name]));
                    let args = binding
                        .name
                        .as_simple()
                        .and_then(ljos_front::scope::handled)
                        .and_then(|handled| {
                            signals.iter().find(|(name, _)| *name == handled.as_str())
                        })
                        .map_or(&[][..], |(_, params)| &params[..]);
                    self.value(&binding.value, own, roots, starts, args);
                }
                LjosMember::Property(property) => {
                    if let Some(value) = &property.value {
                        // `property Component row: Item { … }`.
                        self.value(value, own, roots, starts_component(property), &[]);
                    }
                }
                LjosMember::Function(function) => {
                    self.script(function.span, Form::Function, own, roots, &[]);
                }
                // An inline component sees nothing around it.
                LjosMember::InlineComponent(component) => {
                    self.object(&component.object, &[Component::of(&component.object)]);
                }
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    /// `starts` when an object given here is the root of a component;
    /// `args` what a handler's signal gives it.
    fn value(
        &mut self,
        value: &LjosBindingValue<'_>,
        own: &[String],
        roots: &[Component],
        starts: bool,
        args: &[String],
    ) {
        // A `Component` written out is no root: its object is, as
        // [`Self::object`] reads it.
        let root = |object: &LjosObject<'_>| {
            let mut inner = roots.to_vec();
            if starts && !is_component(object) {
                inner.push(Component::of(object));
            }
            inner
        };
        match value {
            LjosBindingValue::Expression(expression) => {
                self.script(expression.span(), Form::Expression, own, roots, args);
            }
            LjosBindingValue::Statement(statement) => {
                self.script(statement.span(), Form::Statement, own, roots, args);
            }
            LjosBindingValue::Object(object) => self.object(object, &root(object)),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.object(object, &root(object));
                }
            }
        }
    }

    /// Reads the script at `span` of the object whose members are `own`,
    /// as the compiler reads it: a macro the document binds where the
    /// script is (an id, a member of the object or of a component's root)
    /// is the document's, and one the script declares is the script's.
    fn script(
        &mut self,
        span: Span,
        form: Form,
        own: &[String],
        roots: &[Component],
        args: &[String],
    ) {
        let Some(text) = self.source.get(span.start as usize..span.end as usize) else {
            return;
        };
        if !MACROS.iter().any(|name| text.contains(name)) {
            return;
        }
        let bound: Vec<&str> = MACROS
            .iter()
            .copied()
            .filter(|name| {
                roots
                    .iter()
                    .any(|root| root.ids.contains(*name) || root.declared.iter().any(|d| d == name))
                    || own.iter().any(|declared| declared == name)
            })
            .collect();
        // A handler that is a function declares its own parameters, and a
        // name of the signal's it does not declare is the document's.
        let analysis =
            js::analyze_with(text, form, args, &bound, js::As::Assertion).and_then(|analysis| {
                if analysis.is_function_value && !args.is_empty() {
                    js::analyze_with(text, form, &[], &bound, js::As::Assertion)
                } else {
                    Ok(analysis)
                }
            });
        // What is wrong with the script is the compiler's to report; that
        // its messages are not known is said here.
        let Ok(analysis) = analysis else {
            self.unread += 1;
            return;
        };
        let shift = |local: Span| Span::new(span.start + local.start, span.start + local.end);
        self.found.extend(analysis.messages.into_iter().map(|site| {
            site.message
                .map(|call| call.map_spans(shift))
                .map_err(|error| error.map_spans(shift))
        }));
    }
}

/// Walks a module and lists the macros in it, outermost first: a macro
/// inside another's message is part of that message.
struct Finder<'s> {
    scoping: &'s Scoping,
    /// The symbols of its imports from `@ljos/core`.
    symbols: HashSet<SymbolId>,
    found: Vec<Result<MessageCall, MessageError>>,
}

impl Finder<'_> {
    fn is_macro(&self, id: &IdentifierReference<'_>) -> bool {
        id.reference_id
            .get()
            .and_then(|reference| self.scoping.get_reference(reference).symbol_id())
            .is_some_and(|symbol| self.symbols.contains(&symbol))
    }

    /// Whether the macro `callee` names, at `span`, is one to read: the
    /// file's, and not part of a message already read.
    fn wanted(&self, callee: &Expression<'_>, span: Span) -> bool {
        let Expression::Identifier(id) = callee else {
            return false;
        };
        self.is_macro(id)
            && !self.found.iter().any(|outer| match outer {
                Ok(outer) => outer.covers(span),
                Err(outer) => outer.span.start <= span.start && span.end <= outer.span.end,
            })
    }
}

fn finish(
    found: Vec<Result<MessageCall, MessageError>>,
    source: &str,
    map: impl Fn(Span) -> Span,
) -> Messages {
    let lines = Lines::new(source);
    let mut messages = Messages::default();
    for found in found {
        match found {
            Ok(call) => {
                let call = call.map_spans(&map);
                let Some(key) = call.key() else {
                    continue;
                };
                // A catalogue's entry of `msgid ""` is its header: an
                // empty message would be read back as a second one.
                if key.is_empty() {
                    messages.notes.push(Note {
                        line: lines.line(call.span.start),
                        message: "an empty message has nothing to translate".to_owned(),
                    });
                    continue;
                }
                let line = lines.line(call.span.start);
                messages.messages.push(FoundMessage { call, line });
            }
            Err(error) => {
                let error = error.map_spans(&map);
                messages.notes.push(Note {
                    line: lines.line(error.span.start),
                    message: error.message,
                });
            }
        }
    }
    messages.messages.sort_by_key(|found| found.call.span.start);
    messages
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if self.wanted(&it.callee, it.span)
            && let Some(found) = call_message_in(it, &|id| self.is_macro(id))
        {
            self.found.push(found);
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
        if self.wanted(&it.tag, it.span)
            && let Some(found) = tagged_message_in(it, &|id| self.is_macro(id))
        {
            self.found.push(found);
        }
        walk::walk_tagged_template_expression(self, it);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(messages: &Messages) -> Vec<(String, Option<String>, u32)> {
        messages
            .messages
            .iter()
            .map(|m| {
                (
                    m.call.key().unwrap().to_owned(),
                    m.call.context.clone(),
                    m.line,
                )
            })
            .collect()
    }

    #[test]
    fn a_qml_file_that_imports_core() {
        let source = "import Ljos.Ui\nimport Ljos.Core\nItem {\n  property string name: \"Ada\"\n  property string hello: t`Hello ${name}`\n  property string open: t({ message: \"Open\", context: \"menu\", comment: \"The File menu\" })\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(
            keys(&found),
            vec![
                ("Hello {name}".to_owned(), None, 5),
                ("Open".to_owned(), Some("menu".to_owned()), 6),
            ]
        );
        assert_eq!(
            found.messages[1].call.comment.as_deref(),
            Some("The File menu")
        );
    }

    #[test]
    fn a_qml_file_without_core_has_no_macros() {
        let found = messages_qml(
            "import QtQuick\nItem {\n  property string a: t`Open`\n}\n",
            Dialect::Qml,
        );
        assert!(found.messages.is_empty());
    }

    #[test]
    fn the_prelude_gives_a_ljos_file_the_macros() {
        let source = "Item {\n  property string a: t`Open`\n}\n";
        let open = vec![("Open".to_owned(), None, 2)];
        assert_eq!(keys(&messages_qml(source, Dialect::Ljos)), open);
        assert!(messages_qml(source, Dialect::Qml).messages.is_empty());

        // A file that turns the prelude off has them from the import, as a
        // `.qml` file has; one that imports the module `as` a name keeps
        // the prelude's.
        let off = format!("pragma Prelude: none\nimport Ljos.Ui\n{source}");
        assert!(messages_qml(&off, Dialect::Ljos).messages.is_empty());
        let on = off.replace("import Ljos.Ui", "import Ljos.Core");
        assert_eq!(messages_qml(&on, Dialect::Ljos).messages.len(), 1);
        let named = format!("import Ljos.Core as Core\n{source}");
        assert_eq!(messages_qml(&named, Dialect::Ljos).messages.len(), 1);
        assert!(messages_qml(&named, Dialect::Qml).messages.is_empty());
    }

    #[test]
    fn a_ljos_files_scripts_are_read_as_typed() {
        let source = "Item {\n  function name(value) {\n    const held = value\n    as(value)!.trim()\n    return t`Open`\n  }\n  function as(value) { return value }\n}\n";
        let found = messages_qml(source, Dialect::Ljos);
        assert_eq!(found.syntax_errors, 0);
        assert_eq!(keys(&found), vec![("Open".to_owned(), None, 5)]);
        // QML's script has a cast there, which a `!` cannot follow.
        let qml = format!("import Ljos.Core\n{source}");
        assert!(messages_qml(&qml, Dialect::Qml).syntax_errors > 0);
    }

    #[test]
    fn a_member_that_does_not_parse_is_counted() {
        let source = "Item {\n  property string a: t`Open`\n  property string b: t`Close` +\n}\n";
        let found = messages_qml(source, Dialect::Ljos);
        assert!(found.syntax_errors > 0);
    }

    #[test]
    fn a_script_that_cannot_be_analysed_is_counted() {
        // QML takes any name for a signal's parameter. The handler's script
        // is a function of it, which `in` cannot be a parameter of.
        let source = "Item {\n  signal moved(at: int, in: string)\n  onMoved: console.log(t`Moved`)\n  property string a: t`Open`\n}\n";
        let allocator = Allocator::default();
        let parsed = ljos_syntax::parse_as(&allocator, source, ljos_syntax::Scripts::Typed);
        assert_eq!(crate::i18n::syntax_errors(&parsed), 0);
        let found = messages_qml(source, Dialect::Ljos);
        assert_eq!(found.syntax_errors, 1);
        assert_eq!(keys(&found), vec![("Open".to_owned(), None, 4)]);
    }

    #[test]
    fn a_form_inside_a_message_is_part_of_it() {
        let source = "import Ljos.Core\nItem {\n  property string a: t`${name} has ${plural(n, { one: \"# file\", other: \"# files\" })}`\n  property string b: t`x ${t`inner`}`\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(
            keys(&found),
            vec![
                (
                    "{name} has {n, plural, one {# file} other {# files}}".to_owned(),
                    None,
                    3
                ),
                ("x {0}".to_owned(), None, 4),
                ("inner".to_owned(), None, 4),
            ]
        );
    }

    #[test]
    fn a_message_made_elsewhere_is_not_found_and_a_wrong_one_is_noted() {
        let source = "import Ljos.Core\nItem {\n  property var m\n  property string a: t(m)\n  property string b: plural(n, { one: \"# file\" })\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert!(found.messages.is_empty());
        assert_eq!(found.notes.len(), 1);
        assert_eq!(found.notes[0].line, 5);
    }

    #[test]
    fn an_empty_message_is_noted_and_not_found() {
        let source = "import Ljos.Core\nItem {\n  property string a: t``\n  property string b: t({ message: \"\" })\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert!(found.messages.is_empty());
        let lines: Vec<u32> = found.notes.iter().map(|n| n.line).collect();
        assert_eq!(lines, vec![3, 4]);
    }

    #[test]
    fn a_module_has_the_macros_it_imports() {
        let source = "import { t, msg as m } from \"@ljos/core\";\n\nexport const a: string = t`Save`;\nexport const b = m`Not read`;\nexport const c = msg`Nor this`;\n";
        let found = messages_module("app.ts", source);
        assert_eq!(keys(&found), vec![("Save".to_owned(), None, 3)]);
    }

    #[test]
    fn a_choice_imported_only_as_a_type_is_a_value() {
        let source = "import { type plural, t } from \"@ljos/core\";\nimport type { select } from \"@ljos/core\";\nexport const a = t`${plural(n, { other: \"#\" })}`;\nexport const b = t`${select(r, { other: \"x\" })}`;\n";
        let found = messages_module("app.ts", source);
        assert_eq!(
            keys(&found),
            vec![("{0}".to_owned(), None, 3), ("{0}".to_owned(), None, 4)]
        );
    }

    #[test]
    fn a_choice_a_module_does_not_import_is_a_value() {
        let source = "import { t, select } from \"@ljos/core\";\nfunction plural(n: number, f: object) { return String(n); }\nexport const a = t`${plural(n, { one: \"# file\", other: \"# files\" })}`;\nexport const b = t`${select(r, { other: \"Member\" })}`;\nexport function c(select: unknown) { return t`${select}`; }\n";
        let found = messages_module("app.ts", source);
        assert_eq!(
            keys(&found),
            vec![
                ("{0}".to_owned(), None, 3),
                ("{r, select, other {Member}}".to_owned(), None, 4),
                ("{select}".to_owned(), None, 5),
            ]
        );
    }

    #[test]
    fn a_choice_the_document_binds_itself_is_a_value() {
        let source = "import QtQuick\nimport Ljos.Core\nItem {\n  function select(role, forms) { return forms.other }\n  property string a: t`${select(\"admin\", { other: \"Member\" })}`\n  property string b: t`${plural(n, { one: \"# file\", other: \"# files\" })}`\n  Item {\n    property string c: t`${select(\"admin\", { other: \"Member\" })}`\n    property string d: { const plural = (n) => n; return t`${plural(n, { other: \"#\" })}` }\n  }\n  Component {\n    Item {\n      property string e: t`${select(\"admin\", { other: \"Member\" })}`\n    }\n  }\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(
            keys(&found),
            vec![
                ("{0}".to_owned(), None, 5),
                (
                    "{n, plural, one {# file} other {# files}}".to_owned(),
                    None,
                    6
                ),
                ("{0}".to_owned(), None, 8),
                ("{0}".to_owned(), None, 9),
                ("{0}".to_owned(), None, 13),
            ]
        );
    }

    #[test]
    fn a_choice_a_component_binds_is_a_value_only_inside_it() {
        let source = "import QtQuick\nimport Ljos.Core\nItem {\n  Component {\n    Item {\n      property string select\n    }\n  }\n  Item {\n    property string a: t`${select(r, { other: \"Member\" })}`\n  }\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(
            keys(&found),
            vec![("{r, select, other {Member}}".to_owned(), None, 10)]
        );
    }

    /// A delegate, or a `property Component`'s object, is a component's
    /// root too, as `ljos_front::scope` reads one without types.
    #[test]
    fn a_choice_a_delegate_binds_is_a_value_inside_it() {
        let source = "import QtQuick\nimport Ljos.Core\nItem {\n  ListView {\n    delegate: Item {\n      property string select\n      Text { text: t`${select(r, { other: \"Member\" })}` }\n    }\n  }\n  property Component row: Item {\n    function plural(n, forms) { return forms.other }\n    Text { text: t`${plural(n, { other: \"# rows\" })}` }\n  }\n  property string outside: t`${select(r, { other: \"Guest\" })}`\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(
            keys(&found),
            vec![
                ("{0}".to_owned(), None, 7),
                ("{0}".to_owned(), None, 12),
                ("{r, select, other {Guest}}".to_owned(), None, 14),
            ]
        );
    }

    #[test]
    fn a_macro_a_script_declares_is_its_own() {
        let source = "import Ljos.Core\nItem {\n  function f() { const t = (s) => s; return t`Not a message` }\n  function g(msg) { return msg`Nor this` }\n  property string a: t`Hello`\n  property string b: { let t = String.raw; return t`Not this either` }\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(keys(&found), vec![("Hello".to_owned(), None, 5)]);
    }

    /// A member or an id of the name is the document's, which the compiler
    /// does not lower either.
    #[test]
    fn a_macro_the_document_binds_is_its_own() {
        let source = "import Ljos.Core\nItem {\n  Item {\n    function t(parts) { return parts[0] }\n    property string a: t`Not a message`\n  }\n  Item { id: msg }\n  property string b: msg`Nor this`\n  property string c: t`Hello`\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(keys(&found), vec![("Hello".to_owned(), None, 9)]);
    }

    #[test]
    fn an_id_is_in_sight_of_its_component_and_those_inside_it() {
        let source = "import Ljos.Core\nItem {\n  Component { Item { id: t } }\n  ListView { delegate: Item { property string a: msg`Not a message` } }\n  Item { id: msg }\n  property string b: t`Outer`\n  component Row: Item { property string c: msg`Row` }\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        // The inner component's `t` is not the outer one's; the outer `msg`
        // is the delegate's too; an inline component sees nothing around it.
        assert_eq!(
            keys(&found),
            vec![("Outer".to_owned(), None, 6), ("Row".to_owned(), None, 7)]
        );
    }

    #[test]
    fn a_group_is_read_with_the_names_its_object_declares() {
        let grouped = "import Ljos.Core\nItem {\n  Text {\n    function select(r, forms) { return r }\n    property string role\n    font { family: t`${select(role, { other: \"Member\" })}` }\n  }\n}\n";
        let dotted = grouped
            .replace("font { family:", "font.family:")
            .replace("` }", "`");
        // `select` is the Text's own function, so the choice is a value.
        for source in [grouped, dotted.as_str()] {
            assert_eq!(
                keys(&messages_qml(source, Dialect::Qml)),
                vec![("{0}".to_owned(), None, 6)],
                "{source}"
            );
        }
    }

    #[test]
    fn a_component_written_out_for_a_delegate_is_not_its_root() {
        let source = "import Ljos.Core\nListView {\n  delegate: Component {\n    property string t\n    Item { property string a: t`Kept` }\n  }\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        // The delegate's root is the Item: the Component's `t` is no
        // member of it, so `t` there is the macro.
        assert_eq!(keys(&found), vec![("Kept".to_owned(), None, 5)]);
    }

    #[test]
    fn a_parameter_of_a_signal_the_object_declares_is_its_handlers() {
        let source = "import Ljos.Core\nItem {\n  signal picked(string t)\n  signal chosen(string t)\n  property string shown\n  onPicked: shown = t`Not a message`\n  onChosen: function (u) { shown = t`Chosen` }\n  onShownChanged: console.log(t`Shown`)\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        // A handler that is a function declares its own parameters: the
        // signal's `t` is not one of them, so `t` there is the macro.
        assert_eq!(
            keys(&found),
            vec![
                ("Chosen".to_owned(), None, 7),
                ("Shown".to_owned(), None, 8)
            ]
        );
    }

    #[test]
    fn a_message_beside_match_keeps_its_line() {
        let source = "import Ljos.Core\nItem {\n  property int n: 1\n  property string a: match (n) { when 1: t`One`; default: t`Many`; }\n  property string b: t`After`\n}\n";
        let found = messages_qml(source, Dialect::Qml);
        assert_eq!(
            keys(&found),
            vec![
                ("One".to_owned(), None, 4),
                ("Many".to_owned(), None, 4),
                ("After".to_owned(), None, 5),
            ]
        );
    }

    #[test]
    fn an_lts_module_keeps_its_lines() {
        let source = "import { t } from \"@ljos/core\";\nconst k = 1 |> String(%) |> String(%);\n\nexport const a = t({ id: \"nav.home\", message: \"Home\" });\n";
        let found = messages_module("app.lts", source);
        assert_eq!(keys(&found), vec![("nav.home".to_owned(), None, 4)]);
        assert_eq!(found.messages[0].call.message.as_deref(), Some("Home"));
    }
}
