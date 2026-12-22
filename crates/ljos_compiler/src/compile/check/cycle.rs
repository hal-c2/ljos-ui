//! What a module's functions with no return type written return through
//! themselves, as TypeScript finds it (TS7023, TS7022, TS7024).
//!
//! TypeScript reads such a function's return type from its returns when
//! something needs it. A return that needs it again before it is known
//! makes it `any`, and TypeScript says so of each function, variable and
//! function argument on the way round. What a return needs is the return
//! type of each function it calls, the type of each variable with no type
//! written that it reads (from its value), and the return type of each
//! function it passes to a call or calls where it is written. A function
//! it only names or writes needs nothing, as `function f() { return f }`
//! and `const r = { m() { return r } }` are fine, and neither does a
//! statement that is not a `return`. A return that is just the function's
//! own call adds nothing to what it returns, so it needs nothing either.

use std::collections::HashMap;

use ljos_syntax::{
    Span,
    js::{
        ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, CallExpression, Class,
        Expression, Function, FunctionBody, IdentifierReference, Program, ReturnStatement,
        Statement,
    },
};
use oxc_ast::AstKind;
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_syntax::{scope::ScopeFlags, symbol::SymbolId};

/// What is on a cycle, and how TypeScript says it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Circular {
    /// A function, or a variable holding one, written with no return type
    /// (TS7023), by its name.
    Function(String),
    /// A variable with no type written whose value needs itself (TS7022).
    Variable(String),
    /// A function with no name, passed to a call or called in place
    /// (TS7024).
    Anonymous,
}

/// Each function and variable of `program` on a cycle of what returns
/// need, with where TypeScript says it, in the order they are written.
pub(super) fn circular<'p>(program: &'p Program<'p>) -> Vec<Found> {
    // The walk below reads the tree as nodes, which are kept only when asked.
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let mut graph = Graph {
        scoping: semantic.scoping(),
        nodes: Vec::new(),
        by_symbol: HashMap::new(),
        by_start: HashMap::new(),
    };
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::Function(function) => graph.function(function, None),
            AstKind::VariableDeclarator(declarator) => {
                let (BindingPattern::BindingIdentifier(id), Some(init), None) = (
                    &declarator.id,
                    &declarator.init,
                    &declarator.type_annotation,
                ) else {
                    continue;
                };
                let Some(symbol) = id.symbol_id.get() else {
                    continue;
                };
                let name = Some(id.name.as_str());
                // A variable holding a function is that function, said by
                // the function's own name where it has one.
                match init.without_parentheses() {
                    Expression::FunctionExpression(function) if function.id.is_some() => {
                        graph.function(function, Some(symbol));
                    }
                    Expression::FunctionExpression(function) => {
                        if let Some(body) = Body::function(function, None) {
                            graph.add(body, name, id.span, Some(symbol));
                        }
                    }
                    Expression::ArrowFunctionExpression(arrow) => {
                        if arrow.return_type.is_none() {
                            graph.add(Body::Arrow(arrow), name, id.span, Some(symbol));
                        }
                    }
                    value => {
                        graph.add(Body::Value(value), name, id.span, Some(symbol));
                    }
                }
            }
            AstKind::CallExpression(call) => {
                let arguments = call
                    .arguments
                    .iter()
                    .filter_map(|argument| argument.as_expression());
                for e in std::iter::once(&call.callee).chain(arguments) {
                    match e.without_parentheses() {
                        Expression::ArrowFunctionExpression(arrow)
                            if arrow.return_type.is_none() =>
                        {
                            graph.add(Body::Arrow(arrow), None, arrow.span, None);
                        }
                        Expression::FunctionExpression(function) if function.id.is_none() => {
                            if let Some(body) = Body::function(function, None) {
                                graph.add(body, None, function.span, None);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let edges: Vec<Vec<usize>> = (0..graph.nodes.len()).map(|at| graph.needs(at)).collect();
    let mut found = on_cycles(&edges);
    found.sort_unstable_by_key(|&at| graph.nodes[at].span.start);
    found
        .into_iter()
        .map(|at| {
            let node = &graph.nodes[at];
            let said = match (&node.name, node.body) {
                (None, _) => Circular::Anonymous,
                (Some(name), Body::Value(_)) => Circular::Variable(name.clone()),
                (Some(name), _) => Circular::Function(name.clone()),
            };
            let function = match node.body {
                Body::Function(function, _) => Some(function.span.start),
                Body::Arrow(arrow) => Some(arrow.span.start),
                Body::Value(_) => None,
            };
            Found {
                said,
                at: node.span,
                function,
            }
        })
        .collect()
}

/// What is on a cycle, where TypeScript says it, and where the function it
/// is starts, if it is one.
pub(super) struct Found {
    pub(super) said: Circular,
    pub(super) at: Span,
    pub(super) function: Option<u32>,
}

/// What a node's returns are.
#[derive(Clone, Copy)]
enum Body<'p> {
    /// A function's `return`s, but those of its own call where it is
    /// declared or named (`own`).
    Function(&'p Function<'p>, Option<SymbolId>),
    Arrow(&'p ArrowFunctionExpression<'p>),
    /// A variable's value.
    Value(&'p Expression<'p>),
}

impl<'p> Body<'p> {
    /// `None` where its return type is written, or it has no body, or it
    /// is a generator, which returns its generator whatever it returns.
    fn function(function: &'p Function<'p>, own: Option<SymbolId>) -> Option<Self> {
        (function.return_type.is_none() && function.body.is_some() && !function.generator)
            .then_some(Body::Function(function, own))
    }
}

struct Node<'p> {
    body: Body<'p>,
    /// Its name, or `None` for a function with none.
    name: Option<String>,
    span: Span,
}

struct Graph<'s, 'p> {
    scoping: &'s Scoping,
    nodes: Vec<Node<'p>>,
    by_symbol: HashMap<SymbolId, usize>,
    /// A function with no name, by where it starts.
    by_start: HashMap<u32, usize>,
}

impl<'p> Graph<'_, 'p> {
    fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        let reference = id.reference_id.get()?;
        self.scoping.get_reference(reference).symbol_id()
    }

    fn add(
        &mut self,
        body: Body<'p>,
        name: Option<&str>,
        span: Span,
        symbol: Option<SymbolId>,
    ) -> usize {
        let at = self.nodes.len();
        match symbol {
            Some(symbol) => self.by_symbol.insert(symbol, at),
            None => self.by_start.insert(span.start, at),
        };
        self.nodes.push(Node {
            body,
            name: name.map(str::to_owned),
            span,
        });
        at
    }

    /// A function with a name, once, under its own name's symbol and under
    /// `held`, the variable holding it.
    fn function(&mut self, function: &'p Function<'p>, held: Option<SymbolId>) {
        let Some(id) = &function.id else {
            return;
        };
        let own = id.symbol_id.get();
        let at = match own.and_then(|own| self.by_symbol.get(&own)) {
            Some(&at) => at,
            None => match Body::function(function, own) {
                Some(body) => self.add(body, Some(id.name.as_str()), id.span, own),
                None => return,
            },
        };
        if let Some(held) = held {
            self.by_symbol.insert(held, at);
        }
    }

    /// The node of the function written at `e`, if it is one.
    fn written(&self, e: &Expression<'_>) -> Option<usize> {
        match e.without_parentheses() {
            Expression::ArrowFunctionExpression(arrow) => {
                self.by_start.get(&arrow.span.start).copied()
            }
            Expression::FunctionExpression(function) => match &function.id {
                Some(id) => id
                    .symbol_id
                    .get()
                    .and_then(|own| self.by_symbol.get(&own).copied()),
                None => self.by_start.get(&function.span.start).copied(),
            },
            _ => None,
        }
    }

    /// The nodes what node `at` returns needs.
    fn needs(&self, at: usize) -> Vec<usize> {
        let mut needs = Needs {
            graph: self,
            found: Vec::new(),
        };
        match self.nodes[at].body {
            Body::Function(function, own) => {
                if let Some(body) = &function.body {
                    needs.returns(body, own, function.r#async);
                }
            }
            Body::Arrow(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => needs.returns(body, None, arrow.r#async),
                e => needs.visit_expression(e.to_expression()),
            },
            Body::Value(e) => needs.visit_expression(e),
        }
        let mut found = needs.found;
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// What returns need, into `found`.
struct Needs<'g, 's, 'p> {
    graph: &'g Graph<'s, 'p>,
    found: Vec<usize>,
}

impl Needs<'_, '_, '_> {
    /// What the returns of `body` need, but those of its own call (`own`).
    fn returns(&mut self, body: &FunctionBody<'_>, own: Option<SymbolId>, asynchronous: bool) {
        for statement in return_statements(body) {
            let Some(argument) = &statement.argument else {
                continue;
            };
            let own_call = own.is_some()
                && matches!(called(argument, asynchronous), Expression::CallExpression(call)
                    if matches!(&call.callee, Expression::Identifier(id) if self.graph.symbol(id) == own));
            if !own_call {
                self.visit_expression(argument);
            }
        }
    }
}

/// The `return`s of `body`, but those of the functions written in it. The
/// walk keeps its own stack: a body may nest any number of blocks.
fn return_statements<'b, 'a>(body: &'b FunctionBody<'a>) -> Vec<&'b ReturnStatement<'a>> {
    let mut found = Vec::new();
    let mut stack: Vec<&'b Statement<'a>> = body.statements.iter().rev().collect();
    while let Some(statement) = stack.pop() {
        match statement {
            Statement::ReturnStatement(it) => found.push(&**it),
            Statement::BlockStatement(it) => stack.extend(it.body.iter().rev()),
            Statement::IfStatement(it) => {
                stack.extend(&it.alternate);
                stack.push(&it.consequent);
            }
            Statement::ForStatement(it) => stack.push(&it.body),
            Statement::ForInStatement(it) => stack.push(&it.body),
            Statement::ForOfStatement(it) => stack.push(&it.body),
            Statement::WhileStatement(it) => stack.push(&it.body),
            Statement::DoWhileStatement(it) => stack.push(&it.body),
            Statement::LabeledStatement(it) => stack.push(&it.body),
            Statement::WithStatement(it) => stack.push(&it.body),
            Statement::SwitchStatement(it) => {
                stack.extend(it.cases.iter().flat_map(|case| &case.consequent).rev());
            }
            Statement::TryStatement(it) => {
                stack.extend(
                    it.finalizer
                        .iter()
                        .flat_map(|finalizer| &finalizer.body)
                        .rev(),
                );
                stack.extend(
                    it.handler
                        .iter()
                        .flat_map(|handler| &handler.body.body)
                        .rev(),
                );
                stack.extend(it.block.body.iter().rev());
            }
            _ => {}
        }
    }
    found
}

/// What a return gives before an async function awaits it.
fn called<'b, 'a>(argument: &'b Expression<'a>, asynchronous: bool) -> &'b Expression<'a> {
    match argument.without_parentheses() {
        Expression::AwaitExpression(awaited) if asynchronous => {
            awaited.argument.without_parentheses()
        }
        e => e,
    }
}

/// What the returns of a function of a `.ljos` object call, by name, for
/// the file's scope to say which functions they are: each callee read bare,
/// and each read as a member of a name or of `this`. A return of its own
/// call, bare or off `this`, adds nothing, as in a module. A generator's
/// returns need nothing: its call gives its generator.
///
/// DECISION: only calls are followed between an object's functions, not
/// the bindings they read nor the functions they pass (TS7022 and TS7024
/// are said of modules only).
pub(super) fn returned_calls(function: &Function<'_>) -> super::Names {
    let mut calls = Calls(super::Names::default());
    let (Some(body), false) = (&function.body, function.generator) else {
        return calls.0;
    };
    let own = function.id.as_ref().map(|id| id.name.as_str());
    for statement in return_statements(body) {
        let Some(argument) = &statement.argument else {
            continue;
        };
        let own_call = matches!(called(argument, function.r#async), Expression::CallExpression(call)
        if own.is_some() && match call.callee.without_parentheses() {
            Expression::Identifier(id) => Some(id.name.as_str()) == own,
            Expression::StaticMemberExpression(member) => {
                matches!(member.object, Expression::ThisExpression(_))
                    && Some(member.property.name.as_str()) == own
            }
            _ => false,
        });
        if !own_call {
            calls.visit_expression(argument);
        }
    }
    calls.0
}

/// The callees `returned_calls` collects.
struct Calls(super::Names);

impl<'a> Visit<'a> for Calls {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        match it.callee.without_parentheses() {
            Expression::Identifier(id) => self.0.bare.push((id.name.to_string(), id.span.start)),
            Expression::StaticMemberExpression(member) => {
                let on = match &member.object {
                    Expression::Identifier(id) => Some(Some((id.name.to_string(), id.span.start))),
                    Expression::ThisExpression(_) => Some(None),
                    _ => None,
                };
                if let Some(on) = on {
                    self.0.members.push((on, member.property.name.to_string()));
                }
            }
            _ => {}
        }
        oxc_ast_visit::walk::walk_call_expression(self, it);
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_class(&mut self, _: &Class<'a>) {}
}

impl<'a> Visit<'a> for Needs<'_, '_, '_> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        // A variable's value is what it is; a function named is its
        // signature, whose return is read only where it is called.
        let at = self
            .graph
            .symbol(it)
            .and_then(|symbol| self.graph.by_symbol.get(&symbol).copied());
        if let Some(at) = at.filter(|&at| matches!(self.graph.nodes[at].body, Body::Value(_))) {
            self.found.push(at);
        }
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        match it.callee.without_parentheses() {
            Expression::Identifier(id) => {
                let at = self
                    .graph
                    .symbol(id)
                    .and_then(|symbol| self.graph.by_symbol.get(&symbol).copied());
                self.found.extend(at);
            }
            callee => match self.graph.written(callee) {
                Some(at) => self.found.push(at),
                None => self.visit_expression(callee),
            },
        }
        for argument in &it.arguments {
            match argument.as_expression().and_then(|e| self.graph.written(e)) {
                Some(at) => self.found.push(at),
                None => self.visit_argument(argument),
            }
        }
    }

    // A function written here is a value, whose returns nothing reads.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_class(&mut self, _: &Class<'a>) {}
}

/// The nodes on a cycle of `edges`: each of a strongly connected component
/// of more than one, or one that needs itself (Tarjan's, with a stack of
/// its own: a module may chain any number of functions).
pub(super) fn on_cycles(edges: &[Vec<usize>]) -> Vec<usize> {
    const NONE: usize = usize::MAX;
    let n = edges.len();
    let mut index = vec![NONE; n];
    let mut low = vec![0; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::new();
    let mut next = 0;
    let mut found = Vec::new();
    for root in 0..n {
        if index[root] != NONE {
            continue;
        }
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        let mut calls = vec![(root, 0usize)];
        while let Some(&(at, edge)) = calls.last() {
            if let Some(&to) = edges[at].get(edge) {
                if let Some(top) = calls.last_mut() {
                    top.1 += 1;
                }
                if index[to] == NONE {
                    index[to] = next;
                    low[to] = next;
                    next += 1;
                    stack.push(to);
                    on_stack[to] = true;
                    calls.push((to, 0));
                } else if on_stack[to] {
                    low[at] = low[at].min(index[to]);
                }
                continue;
            }
            calls.pop();
            if let Some(&(parent, _)) = calls.last() {
                low[parent] = low[parent].min(low[at]);
            }
            if low[at] == index[at] {
                let mut component = Vec::new();
                while let Some(top) = stack.pop() {
                    on_stack[top] = false;
                    component.push(top);
                    if top == at {
                        break;
                    }
                }
                if component.len() > 1 || edges[at].contains(&at) {
                    found.extend(component);
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Circular, circular, on_cycles};
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    fn said(source: &str) -> Vec<Circular> {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts().with_module(true)).parse();
        circular(&parsed.program)
            .into_iter()
            .map(|found| found.said)
            .collect()
    }

    #[test]
    fn a_function_whose_return_calls_itself_beside_a_value_is_on_a_cycle() {
        assert_eq!(
            said("function loop(n: number) { return n > 0 ? loop(n - 1) : 0 }\n"),
            vec![Circular::Function("loop".into())]
        );
        assert_eq!(
            said("function f() { return f }\nfunction g() { return 1 }\n"),
            vec![]
        );
    }

    #[test]
    fn a_cycle_and_a_node_that_needs_itself_are_found_and_a_chain_is_not() {
        let edges = vec![vec![1], vec![0], vec![2], vec![0], vec![]];
        let mut found = on_cycles(&edges);
        found.sort_unstable();
        assert_eq!(found, vec![0, 1, 2]);
    }
}
