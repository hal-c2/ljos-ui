//! `unknown-route` and `route-params`: a location written out in a file
//! is one a `Route` of the project matches (ARCHITECTURE.md §10.4).
//!
//! The routes are read from every file of the project, as written: a
//! `Route` whose `path` is not a string written out, or one that is not a
//! pattern, leaves the tree unknown, and then nothing is checked, since a
//! location a route computed while the application runs might match is
//! not wrong. Only what is written out is checked: a `Link`'s `to`, and
//! the first argument of `navigate` on a receiver known to be a `Router`
//! (the `id` of one in the same file, or a parameter typed `Router`).
//!
//! This runs for every file that imports `Ljos`, in Qt's dialect too:
//! where a route is is the application's, whichever scripts it writes.

use std::collections::HashSet;

use ljos_route::{Location, Pattern, Table};
use oxc_ast::ast::{
    Argument, CallExpression, Expression, FormalParameter, ObjectPropertyKind, PropertyKey,
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::ScopeFlags;
use qml_front::TypeOracle;
use qml_syntax::{
    GetSpan, Span,
    ast::{QmlBindingValue, QmlDocument, QmlImportSource, QmlMember, QmlObject},
};

use super::Compiler;
use crate::{Code, Diagnostic, Project};

/// The routes the files of a project declare.
#[derive(Debug, Default)]
pub(crate) struct Known {
    table: Table,
    /// Every `Route` was read: its path is written out and a pattern.
    complete: bool,
}

/// The routes of `project`, read from each file.
pub(crate) fn known<O: TypeOracle>(project: &Project<O>) -> Known {
    let mut known = Known {
        table: Table::new(),
        complete: true,
    };
    for key in project.files() {
        if qml_front::project::is_script(key) {
            continue;
        }
        let Some(source) = project.source(key) else {
            continue;
        };
        let allocator = oxc_allocator::Allocator::default();
        let lowered = qml_syntax::parse_lowered(&allocator, source);
        if lowered.parsed.panicked {
            continue;
        }
        declared(&lowered.parsed.document.root, None, &mut known);
    }
    known
}

fn declared(object: &QmlObject<'_>, parent: Option<usize>, known: &mut Known) {
    let mut below = None;
    if object.type_name.last() == "Route" {
        let path = object.members.iter().find_map(|m| match m {
            QmlMember::Binding(b) if b.name.as_simple() == Some("path") => Some(&b.value),
            _ => None,
        });
        match path {
            Some(QmlBindingValue::Expression(Expression::StringLiteral(s))) => {
                match known.table.add(parent, s.value.as_str()) {
                    Ok(id) => below = Some(id),
                    Err(_) => known.complete = false,
                }
            }
            // A route with no path is the root's index: `""`.
            None => match known.table.add(parent, "") {
                Ok(id) => below = Some(id),
                Err(_) => known.complete = false,
            },
            Some(_) => {
                known.complete = false;
                return;
            }
        }
    }
    // A `Route` in a route's own `routes` (or written inside it) is below
    // it; one anywhere else (a `Router`'s, another router's in a page) is
    // read from the top, which matches more, never less.
    for member in &object.members {
        match member {
            QmlMember::Object(child) => declared(child, below, known),
            QmlMember::InlineComponent(inline) => declared(&inline.object, None, known),
            QmlMember::Binding(binding) => {
                let to = if binding.name.as_simple() == Some("routes") {
                    below
                } else {
                    None
                };
                match &binding.value {
                    QmlBindingValue::Object(child) => declared(child, to, known),
                    QmlBindingValue::Objects(children) => {
                        for child in children {
                            declared(child, to, known);
                        }
                    }
                    _ => {}
                }
            }
            QmlMember::Property(property) => match &property.value {
                Some(QmlBindingValue::Object(child)) => declared(child, None, known),
                Some(QmlBindingValue::Objects(children)) => {
                    for child in children {
                        declared(child, None, known);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

/// Checks the locations `document` writes out against the project's
/// routes.
pub(super) fn check<'a, O: TypeOracle>(
    compiler: &mut Compiler<'_, 'a, '_, O>,
    document: &QmlDocument<'a>,
) {
    let imports_ljos = document.imports.iter().any(|import| {
        matches!(&import.source, QmlImportSource::Module(name) if name.to_string() == "Ljos")
    });
    if !imports_ljos {
        return;
    }
    let project = compiler.project;
    let known = project.routes();
    if !known.complete || known.table.is_empty() {
        return;
    }
    let mut routers = HashSet::new();
    router_ids(&document.root, &mut routers);
    let mut typed = Typed {
        names: &mut routers,
    };
    scripts(&document.root, &mut typed);
    let mut found = Vec::new();
    links(&document.root, &known.table, &mut found);
    let mut calls = Calls {
        routers: &routers,
        table: &known.table,
        found: &mut found,
    };
    scripts(&document.root, &mut calls);
    for (code, message, span) in found {
        let span = compiler.span(span);
        compiler
            .diagnostics
            .push(Diagnostic::error(code, message, span));
    }
}

type Found = Vec<(Code, String, Span)>;

/// The ids of the `Router`s `object` declares.
fn router_ids(object: &QmlObject<'_>, out: &mut HashSet<String>) {
    let is_router = object.type_name.last() == "Router";
    each_object(object, &mut |child| router_ids(child, out));
    if is_router {
        for member in &object.members {
            if let QmlMember::Binding(b) = member
                && b.name.as_simple() == Some("id")
                && let QmlBindingValue::Expression(Expression::Identifier(id)) = &b.value
            {
                out.insert(id.name.to_string());
            }
        }
    }
}

fn each_object<'a>(object: &QmlObject<'a>, f: &mut dyn FnMut(&QmlObject<'a>)) {
    for member in &object.members {
        match member {
            QmlMember::Object(child) => f(child),
            QmlMember::InlineComponent(inline) => f(&inline.object),
            QmlMember::Binding(b) => match &b.value {
                QmlBindingValue::Object(child) => f(child),
                QmlBindingValue::Objects(children) => children.iter().for_each(&mut *f),
                _ => {}
            },
            QmlMember::Property(p) => match &p.value {
                Some(QmlBindingValue::Object(child)) => f(child),
                Some(QmlBindingValue::Objects(children)) => children.iter().for_each(&mut *f),
                _ => {}
            },
            _ => {}
        }
    }
}

/// Every `Link` whose `to` is written out.
fn links(object: &QmlObject<'_>, table: &Table, found: &mut Found) {
    if object.type_name.last() == "Link" {
        let binding = |name: &str| {
            object.members.iter().find_map(|m| match m {
                QmlMember::Binding(b) if b.name.as_simple() == Some(name) => match &b.value {
                    QmlBindingValue::Expression(e) => Some(e),
                    _ => None,
                },
                _ => None,
            })
        };
        if let Some(Expression::StringLiteral(to)) = binding("to") {
            location(to.value.as_str(), to.span, binding("params"), table, found);
        }
    }
    each_object(object, &mut |child| links(child, table, found));
}

/// Checks one location written out, at `span`, given `params`.
fn location(
    text: &str,
    span: Span,
    params: Option<&Expression<'_>>,
    table: &Table,
    found: &mut Found,
) {
    let path = text.split(['?', '#']).next().unwrap_or_default();
    if path.split('/').any(|s| s.starts_with(':')) {
        let pattern = Pattern::parse(path).ok();
        let Some(route) = pattern.and_then(|p| table.patterns().find(|q| **q == p)) else {
            found.push((Code::UnknownRoute, unknown(text, table), span));
            return;
        };
        let given: Vec<String> = match params.map(Expression::without_parentheses) {
            None => Vec::new(),
            Some(Expression::ObjectExpression(o)) => {
                let mut keys = Vec::new();
                for p in &o.properties {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) => match &p.key {
                            PropertyKey::StaticIdentifier(id) => keys.push(id.name.to_string()),
                            PropertyKey::StringLiteral(s) => keys.push(s.value.to_string()),
                            // A computed name or a spread: what it gives is
                            // known when it runs.
                            _ => return,
                        },
                        ObjectPropertyKind::SpreadProperty(_) => return,
                    }
                }
                keys
            }
            // Made while the application runs: the router checks it then.
            Some(_) => return,
        };
        // A `*`'s rest may be given as `splat` and may be left out, as
        // `Pattern::fill` takes it.
        let names: Vec<&str> = route.params().collect();
        let missing: Vec<&str> = names
            .iter()
            .copied()
            .filter(|n| *n != ljos_route::SPLAT && !given.iter().any(|g| g == n))
            .collect();
        let extra: Vec<&str> = given
            .iter()
            .map(String::as_str)
            .filter(|g| !names.contains(g))
            .collect();
        if missing.is_empty() && extra.is_empty() {
            return;
        }
        let mut message = format!("\"{text}\"");
        if !missing.is_empty() {
            message.push_str(&format!(" needs {}", parameters(&missing)));
        }
        if !extra.is_empty() {
            if !missing.is_empty() {
                message.push_str(" and");
            }
            message.push_str(&format!(
                " has no {}",
                parameters(&extra).trim_start_matches("the ")
            ));
        }
        let at = params.map_or(span, GetSpan::span);
        found.push((Code::RouteParams, message, at));
    } else if table.find(&Location::parse(path)).is_none() {
        found.push((Code::UnknownRoute, unknown(text, table), span));
    }
}

/// `the parameter id`, `the parameters id and tab`.
fn parameters(names: &[&str]) -> String {
    match names {
        [one] => format!("the parameter {one}"),
        [rest @ .., last] => format!("the parameters {} and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

fn unknown(text: &str, table: &Table) -> String {
    let mut seen = Vec::new();
    for p in table.patterns() {
        let p = p.to_string();
        if !seen.contains(&p) {
            seen.push(p);
        }
    }
    format!(
        "No route matches \"{text}\"; the routes are {}",
        seen.join(", ")
    )
}

/// Visits every script of `object` and the objects in it.
fn scripts<'a>(object: &QmlObject<'a>, v: &mut impl Visit<'a>) {
    for member in &object.members {
        match member {
            QmlMember::Function(function) => v.visit_function(function, ScopeFlags::Function),
            QmlMember::Binding(b) => match &b.value {
                QmlBindingValue::Expression(e) => v.visit_expression(e),
                QmlBindingValue::Statement(s) => v.visit_statement(s),
                _ => {}
            },
            QmlMember::Property(p) => match &p.value {
                Some(QmlBindingValue::Expression(e)) => v.visit_expression(e),
                Some(QmlBindingValue::Statement(s)) => v.visit_statement(s),
                _ => {}
            },
            _ => {}
        }
    }
    each_object(object, &mut |child| scripts(child, v));
}

/// The parameters typed `Router`.
struct Typed<'s> {
    names: &'s mut HashSet<String>,
}

impl<'a> Visit<'a> for Typed<'_> {
    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        if let Some(annotation) = &it.type_annotation
            && let oxc_ast::ast::TSType::TSTypeReference(reference) = &annotation.type_annotation
            && let oxc_ast::ast::TSTypeName::IdentifierReference(id) = &reference.type_name
            && id.name == "Router"
            && let Some(name) = it.pattern.get_identifier_name()
        {
            self.names.insert(name.to_string());
        }
        walk::walk_formal_parameter(self, it);
    }
}

/// `router.navigate("<written out>", …)`.
struct Calls<'s> {
    routers: &'s HashSet<String>,
    table: &'s Table,
    found: &'s mut Found,
}

impl<'a> Visit<'a> for Calls<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(member) = it.callee.without_parentheses()
            && member.property.name == "navigate"
            && let Expression::Identifier(receiver) = member.object.without_parentheses()
            && self.routers.contains(receiver.name.as_str())
            && let Some(Argument::StringLiteral(to)) = it.arguments.first()
        {
            // `{ params: { … } }` written out is checked as a link's.
            let params = match it.arguments.get(1).and_then(Argument::as_expression) {
                Some(Expression::ObjectExpression(o)) => o.properties.iter().find_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p)
                        if matches!(&p.key, PropertyKey::StaticIdentifier(k) if k.name == "params") =>
                    {
                        Some(&p.value)
                    }
                    _ => None,
                }),
                _ => None,
            };
            location(to.value.as_str(), to.span, params, self.table, self.found);
        }
        walk::walk_call_expression(self, it);
    }
}
