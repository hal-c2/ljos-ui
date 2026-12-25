//! `unknown-route` and `route-params`: a location written out in a file
//! is one a `Route` of the project matches (ARCHITECTURE.md §10.4).
//!
//! The routes are read from every file of the project, as written: a
//! `Route` whose `path` is not a string written out, or one that is not a
//! pattern, leaves the tree unknown, and then nothing is checked, since a
//! location a route computed while the application runs might match is
//! not wrong. Only what is written out is checked: a `Link`'s `to`, and
//! the first argument of `navigate` on a receiver known to be a `Router`
//! where the call is: a parameter typed `Router`, or the `id` of one in the
//! same file that no script around the call declares again. Parameters
//! are checked when they are written out with the location; options held
//! in a variable are the router's to check when it runs.
//!
//! This runs for every file that imports `Ljos`, in Qt's dialect too:
//! where a route is is the application's, whichever scripts it writes.

use std::collections::{HashMap, HashSet};

use ljos_front::TypeOracle;
use ljos_route::{Location, Pattern, Table};
use ljos_syntax::{
    GetSpan, Span,
    ast::{LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject},
};
use oxc_ast::ast::{
    Argument, BindingIdentifier, CallExpression, Expression, FormalParameter, Function,
    ObjectPropertyKind, PropertyKey, TSType, TSTypeName, VariableDeclaration,
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::{ScopeFlags, ScopeId};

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
        if ljos_front::project::is_script(key) {
            continue;
        }
        let Some(source) = project.source(key) else {
            continue;
        };
        let allocator = oxc_allocator::Allocator::default();
        let lowered =
            ljos_syntax::parse_lowered_as(&allocator, source, project.scripts_read_as(key));
        if lowered.parsed.panicked {
            continue;
        }
        declared(&lowered.parsed.document.root, None, &mut known);
    }
    known
}

fn declared(object: &LjosObject<'_>, parent: Option<usize>, known: &mut Known) {
    let mut below = None;
    if object.type_name.last() == "Route" {
        let path = object.members.iter().find_map(|m| match m {
            LjosMember::Binding(b) if b.name.as_simple() == Some("path") => Some(&b.value),
            _ => None,
        });
        match path {
            Some(LjosBindingValue::Expression(Expression::StringLiteral(s))) => {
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
            LjosMember::Object(child) => declared(child, below, known),
            LjosMember::InlineComponent(inline) => declared(&inline.object, None, known),
            LjosMember::Binding(binding) => {
                let to = if binding.name.as_simple() == Some("routes") {
                    below
                } else {
                    None
                };
                match &binding.value {
                    LjosBindingValue::Object(child) => declared(child, to, known),
                    LjosBindingValue::Objects(children) => {
                        for child in children {
                            declared(child, to, known);
                        }
                    }
                    _ => {}
                }
            }
            LjosMember::Property(property) => match &property.value {
                Some(LjosBindingValue::Object(child)) => declared(child, None, known),
                Some(LjosBindingValue::Objects(children)) => {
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
    document: &LjosDocument<'a>,
) {
    let imports_ljos = document.imports.iter().any(|import| {
        matches!(&import.source, LjosImportSource::Module(name) if name.to_string() == "Ljos")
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
    let mut scopes = Scopes::default();
    scripts(&document.root, &mut scopes);
    let mut found = Vec::new();
    links(&document.root, &known.table, &mut found);
    let mut calls = Calls {
        routers: &routers,
        scopes: &scopes.declared,
        open: Vec::new(),
        entered: 0,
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
fn router_ids(object: &LjosObject<'_>, out: &mut HashSet<String>) {
    let is_router = object.type_name.last() == "Router";
    each_object(object, &mut |child| router_ids(child, out));
    if is_router {
        for member in &object.members {
            if let LjosMember::Binding(b) = member
                && b.name.as_simple() == Some("id")
                && let LjosBindingValue::Expression(Expression::Identifier(id)) = &b.value
            {
                out.insert(id.name.to_string());
            }
        }
    }
}

fn each_object<'a>(object: &LjosObject<'a>, f: &mut dyn FnMut(&LjosObject<'a>)) {
    for member in &object.members {
        match member {
            LjosMember::Object(child) => f(child),
            LjosMember::InlineComponent(inline) => f(&inline.object),
            LjosMember::Binding(b) => match &b.value {
                LjosBindingValue::Object(child) => f(child),
                LjosBindingValue::Objects(children) => children.iter().for_each(&mut *f),
                _ => {}
            },
            LjosMember::Property(p) => match &p.value {
                Some(LjosBindingValue::Object(child)) => f(child),
                Some(LjosBindingValue::Objects(children)) => children.iter().for_each(&mut *f),
                _ => {}
            },
            _ => {}
        }
    }
}

/// Every `Link` whose `to` is written out.
fn links(object: &LjosObject<'_>, table: &Table, found: &mut Found) {
    if object.type_name.last() == "Link" {
        let binding = |name: &str| {
            object.members.iter().find_map(|m| match m {
                LjosMember::Binding(b) if b.name.as_simple() == Some(name) => match &b.value {
                    LjosBindingValue::Expression(e) => Some(e),
                    _ => None,
                },
                _ => None,
            })
        };
        if let Some(Expression::StringLiteral(to)) = binding("to") {
            let params = binding("params").map_or(Params::None, Params::Written);
            location(to.value.as_str(), to.span, params, table, found);
        }
    }
    each_object(object, &mut |child| links(child, table, found));
}

/// The parameters given with a location.
#[derive(Clone, Copy)]
enum Params<'e, 'a> {
    /// None are given.
    None,
    /// What is written here.
    Written(&'e Expression<'a>),
    /// What is given is not written out where the location is.
    Unknown,
}

/// Checks one location written out, at `span`, given `params`.
fn location(text: &str, span: Span, params: Params<'_, '_>, table: &Table, found: &mut Found) {
    let path = text.split(['?', '#']).next().unwrap_or_default();
    if path.split('/').any(|s| s.starts_with(':')) {
        let pattern = Pattern::parse(path).ok();
        let Some(route) = pattern.and_then(|p| table.patterns().find(|q| **q == p)) else {
            found.push((Code::UnknownRoute, unknown(text, table), span));
            return;
        };
        let written = match params {
            Params::None => None,
            Params::Written(e) => Some(e),
            Params::Unknown => return,
        };
        let given: Vec<String> = match written.map(Expression::without_parentheses) {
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
        let at = written.map_or(span, GetSpan::span);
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

/// Visits every script of `object` and the objects in it. A binding's
/// script is a function of its own, as a handler is: what it declares
/// with `var` is its own.
fn scripts<'a>(object: &LjosObject<'a>, v: &mut impl Visit<'a>) {
    let none = std::cell::Cell::new(None);
    for member in &object.members {
        let script = match member {
            LjosMember::Function(function) => {
                v.visit_function(function, ScopeFlags::Function);
                continue;
            }
            LjosMember::Binding(b) => Some(&b.value),
            LjosMember::Property(p) => p.value.as_ref(),
            _ => None,
        };
        match script {
            Some(LjosBindingValue::Expression(e)) => {
                v.enter_scope(ScopeFlags::Function, &none);
                v.visit_expression(e);
                v.leave_scope();
            }
            Some(LjosBindingValue::Statement(s)) => {
                v.enter_scope(ScopeFlags::Function, &none);
                v.visit_statement(s);
                v.leave_scope();
            }
            _ => {}
        }
    }
    each_object(object, &mut |child| scripts(child, v));
}

/// The names each scope of the scripts declares, in the order the scopes
/// are entered, each with whether it is a parameter typed `Router`. A
/// name is what the nearest scope declaring it says, wherever in the
/// scope that is: `var` and a function are hoisted, and `let` and `const`
/// are the scope's from its start.
#[derive(Default)]
struct Scopes {
    declared: Vec<HashMap<String, bool>>,
    /// The scopes entered, innermost last, each with whether it is a
    /// function's and whether a `var` was being declared outside it.
    open: Vec<(usize, bool, bool)>,
    /// A `var`'s names are being visited: they are the function's.
    var: bool,
}

impl Scopes {
    fn declare(&mut self, name: &str, router: bool) {
        let at = if self.var {
            self.open.iter().rev().find(|(_, function, _)| *function)
        } else {
            self.open.last()
        };
        let Some(&(at, _, _)) = at else {
            return;
        };
        let names = &mut self.declared[at];
        if router {
            names.insert(name.to_owned(), true);
        } else {
            names.entry(name.to_owned()).or_insert(false);
        }
    }
}

impl<'a> Visit<'a> for Scopes {
    fn enter_scope(&mut self, flags: ScopeFlags, _: &std::cell::Cell<Option<ScopeId>>) {
        self.open.push((
            self.declared.len(),
            flags.contains(ScopeFlags::Function),
            self.var,
        ));
        self.declared.push(HashMap::new());
        self.var = false;
    }

    fn leave_scope(&mut self) {
        if let Some((_, _, var)) = self.open.pop() {
            self.var = var;
        }
    }

    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        self.declare(it.name.as_str(), false);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        // A function declared is named in the scope around it.
        if it.is_declaration()
            && let Some(id) = &it.id
        {
            self.declare(id.name.as_str(), false);
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        for d in &it.declarations {
            let outside = std::mem::replace(&mut self.var, it.kind.is_var());
            self.visit_binding_pattern(&d.id);
            self.var = outside;
            if let Some(annotation) = &d.type_annotation {
                self.visit_ts_type_annotation(annotation);
            }
            if let Some(init) = &d.init {
                self.visit_expression(init);
            }
        }
    }

    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        walk::walk_formal_parameter(self, it);
        if let Some(annotation) = &it.type_annotation
            && let TSType::TSTypeReference(reference) = &annotation.type_annotation
            && let TSTypeName::IdentifierReference(id) = &reference.type_name
            && id.name == "Router"
            && let Some(name) = it.pattern.get_identifier_name()
        {
            self.declare(name.as_str(), true);
        }
    }
}

/// `router.navigate("<written out>", …)`, where `router` is, in the scope
/// of the call, a parameter typed `Router` or the `id` of one.
struct Calls<'s> {
    /// The ids of the file's `Router`s: what a name no script declares is.
    routers: &'s HashSet<String>,
    scopes: &'s [HashMap<String, bool>],
    /// The scopes the call is in, innermost last.
    open: Vec<usize>,
    entered: usize,
    table: &'s Table,
    found: &'s mut Found,
}

impl Calls<'_> {
    fn is_router(&self, name: &str) -> bool {
        self.open
            .iter()
            .rev()
            .find_map(|at| self.scopes.get(*at)?.get(name).copied())
            .unwrap_or_else(|| self.routers.contains(name))
    }
}

/// What a `navigate` call gives as its parameters.
fn call_params<'e, 'a>(options: Option<&'e Argument<'a>>) -> Params<'e, 'a> {
    let Some(options) = options else {
        return Params::None;
    };
    // Options held elsewhere (a variable, a call, a spread argument) are
    // known when it runs, and the router checks them then.
    let Some(Expression::ObjectExpression(o)) =
        options.as_expression().map(Expression::without_parentheses)
    else {
        return Params::Unknown;
    };
    let mut open = false;
    for p in &o.properties {
        match p {
            ObjectPropertyKind::ObjectProperty(p) => match &p.key {
                PropertyKey::StaticIdentifier(k) if k.name == "params" => {
                    return Params::Written(&p.value);
                }
                PropertyKey::StringLiteral(k) if k.value == "params" => {
                    return Params::Written(&p.value);
                }
                PropertyKey::StaticIdentifier(_) | PropertyKey::StringLiteral(_) => {}
                _ => open = true,
            },
            ObjectPropertyKind::SpreadProperty(_) => open = true,
        }
    }
    // `{ replace: true }` gives none; `{ ...more }` may.
    if open { Params::Unknown } else { Params::None }
}

impl<'a> Visit<'a> for Calls<'_> {
    fn enter_scope(&mut self, _: ScopeFlags, _: &std::cell::Cell<Option<ScopeId>>) {
        self.open.push(self.entered);
        self.entered += 1;
    }

    fn leave_scope(&mut self) {
        self.open.pop();
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(member) = it.callee.without_parentheses()
            && member.property.name == "navigate"
            && let Expression::Identifier(receiver) = member.object.without_parentheses()
            && self.is_router(receiver.name.as_str())
            && let Some(Argument::StringLiteral(to)) = it.arguments.first()
        {
            let params = call_params(it.arguments.get(1));
            location(to.value.as_str(), to.span, params, self.table, self.found);
        }
        walk::walk_call_expression(self, it);
    }
}
