//! A file's functions as the tree compiling it ahead of time reads
//! (`ljos_ir::aot`, ARCHITECTURE.md §5.4).
//!
//! The runtime never parses JavaScript, and neither does the generator:
//! this is where the module's text becomes a tree, through the same
//! unwrapping of each function tier 1 does (`tier1::shape`). A script the
//! file imports is lowered here too, when its top is only functions and
//! constants. What the tree has no node for (a closure that is not an
//! arrow, a class, `try`) is refused here, with the construct named; the
//! generator refuses what it cannot compile.

use std::collections::HashSet;

use ljos_front::{AnyOracle, TypeOracle};
use ljos_ir::aot::{BinaryOp, Body, Code, Expr, Module, Refused, ScriptModule, Stmt, UnaryOp};
use ljos_ir::{CompiledFile, Script};
use ljos_syntax::{JSStr, JsText as _};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, ArrowFunctionExpression, AssignmentTarget,
    BindingIdentifier, BindingPattern, ChainElement, Expression, ForStatementInit,
    ForStatementLeft, FormalParameters, Function, MemberExpression, ObjectPropertyKind, Program,
    PropertyKey, SimpleAssignmentTarget, Statement, TemplateLiteral, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan as _, SourceType, Span};
use oxc_syntax::operator::{
    AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator, UpdateOperator,
};
use oxc_syntax::scope::ScopeFlags;

use crate::compile::{ATTACHED, SINGLETON, VALUE_AT, VALUE_IN};
#[cfg(doc)]
use crate::js;
use crate::members::{Given, Member};
use crate::tier1::{self, Reason};

/// Files written as Rust a device reads in place, beside the code
/// [`generate_stripped`] makes for them.
pub use ljos_aot::{Unplaced, place};

fn refused(kind: &str, detail: impl Into<String>) -> Refused {
    Refused::new(kind, detail)
}

/// A name the code declares or assigns. `undefined`, `NaN` and `Infinity`
/// are read as the values they name wherever they appear, so code that
/// makes one a name of its own would read the wrong thing.
fn local(name: &str) -> Result<String, Refused> {
    match name {
        "undefined" | "NaN" | "Infinity" => Err(refused("name", format!("`{name}` declared"))),
        name => Ok(name.to_string()),
    }
}

impl From<Reason> for Refused {
    fn from(reason: Reason) -> Self {
        Refused::new(reason.kind, reason.detail)
    }
}

/// Whether the program the Rust is for has the JS engine too, which runs
/// the scripts themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// It may have it. What has no Rust runs there, on the engine's own copy
    /// of a script, whose variables it may write: Rust that has them as
    /// constants would read what they were.
    Beside,
    /// It has none: the Rust is all there is of a script, so a variable
    /// that no code writes is a constant.
    Without,
}

/// Every expression of the file as a tree, in [`ljos_ir::ExprId`] order.
pub fn lower(file: &CompiledFile, engine: Engine) -> Module {
    let scripts = || file.scripts.iter().map(|s| script(s, engine)).collect();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &file.js.source, SourceType::mjs()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        let why = refused("the module does not parse", error.message.to_string());
        return Module {
            functions: vec![Err(why); file.exprs.len()],
            context: None,
            scripts: scripts(),
        };
    }
    let module = tier1::Module::of(&parsed.program);
    let functions = file
        .exprs
        .iter()
        .map(|binding| {
            let function = file
                .js
                .functions
                .get(binding.js_fn.index())
                .and_then(|f| module.functions.get(f.export.as_str()))
                .ok_or_else(|| refused("function shape", "not in the module"))?;
            if engine == Engine::Without {
                no_value_write(function, Names::Settled)?;
            }
            let shape = tier1::shape(function, binding)?;
            if shape.own.is_some() {
                return Err(refused("function value", "its own name"));
            }
            let code = match shape.body {
                tier1::Body::Statements(list) => Code::Statements(statements(list, true)?),
                tier1::Body::Expression(e) => Code::Expression(expr(e)?),
            };
            Ok(Body {
                formals: shape
                    .formals
                    .iter()
                    .map(|f| local(f))
                    .collect::<Result<_, _>>()?,
                code,
            })
        })
        .collect();
    Module {
        functions,
        context: module.context,
        scripts: scripts(),
    }
}

/// Why each expression of the file needs the JavaScript engine for what it
/// writes, in [`ljos_ir::ExprId`] order: it writes a member of what is not
/// known to be an object. Tier 1 runs such a write, and it reaches an object;
/// a record or a `rect` the engine writes back to where it was read from,
/// which nothing does without it.
#[must_use]
pub fn value_writes(file: &CompiledFile) -> Vec<Option<Refused>> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &file.js.source, SourceType::mjs()).parse();
    let module = tier1::Module::of(&parsed.program);
    file.exprs
        .iter()
        .map(|binding| {
            let function = file.js.functions.get(binding.js_fn.index())?;
            let function = module.functions.get(function.export.as_str())?;
            no_value_write(function, Names::Settled).err()
        })
        .collect()
}

/// Refuses a function that writes a member of what is not known to be an
/// object ([`value_writes`]).
fn no_value_write(function: &Function<'_>, names: Names) -> Result<(), Refused> {
    let mut found = ValueWrites { first: None, names };
    found.visit_function(function, ScopeFlags::Function);
    match found.first {
        None => Ok(()),
        Some(name) => Err(refused(
            "write to a member of a value",
            format!("`{name}`, on what is not known to be an object"),
        )),
    }
}

/// What a name that a member is written on says of what it holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    /// An object: the compiler writes any other through `__ljos_vl`.
    Settled,
    /// Nothing. The compiler knows no type of a script's names, and marks
    /// nothing in its text as an object: a call that looks like a mark is of
    /// a function the script has under that name.
    Unknown,
}

/// Finds the members written on what may be a value.
struct ValueWrites {
    /// The first of them, by its name.
    first: Option<String>,
    names: Names,
}

impl ValueWrites {
    fn written(&mut self, member: &MemberExpression<'_>) {
        if self.first.is_none() && !self.is_object(member.object()) {
            let name = member.static_property_name();
            self.first =
                Some(name.map_or_else(|| "[]".to_string(), |name| name.text().into_owned()));
        }
    }

    /// Whether the compiler has settled that what a member is written on is
    /// no value: what is an object is marked so ([`js::On`]).
    fn is_object(&self, written_on: &Expression<'_>) -> bool {
        if self.names == Names::Unknown {
            return false;
        }
        match written_on.without_parentheses() {
            Expression::Identifier(_) => true,
            Expression::CallExpression(call) => match &call.callee {
                Expression::Identifier(id) if id.name == VALUE_AT || id.name == VALUE_IN => {
                    call.arguments.len() == 3
                }
                Expression::Identifier(id) => id.name == SINGLETON || id.name == ATTACHED,
                _ => false,
            },
            _ => false,
        }
    }
}

impl<'a> Visit<'a> for ValueWrites {
    // Every target of a write is one of these: of an assignment, `++`, a
    // pattern and a loop's head.
    fn visit_simple_assignment_target(&mut self, it: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = it.as_member_expression() {
            self.written(member);
        }
        walk::walk_simple_assignment_target(self, it);
    }
}

/// A script as its functions and constants. The compiler has wrapped it
/// (`(function (__ljos_url, __ljos_imports) { …; return { get name() {
/// return name; }, … }; })`, its TypeScript types blanked out): what is
/// inside is the script's own top.
///
/// A script with no `export`, Qt's own kind, gives a setter with each
/// getter, for whoever imports it may write its variables. With no engine
/// beside the Rust such a write has nothing to run it and is refused where
/// it is ([`Engine::Without`]), so the setters say nothing about the script.
pub fn script(script: &Script, engine: Engine) -> Result<ScriptModule, Refused> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &script.source, SourceType::script()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(refused(
            "the script does not parse",
            error.message.to_string(),
        ));
    }
    let wrapper = || refused("script shape", "not the compiler's wrapping");
    let [Statement::ExpressionStatement(it)] = &parsed.program.body[..] else {
        return Err(wrapper());
    };
    let Expression::FunctionExpression(function) = it.expression.without_parentheses() else {
        return Err(wrapper());
    };
    let body = function.body.as_ref().ok_or_else(wrapper)?;
    if engine == Engine::Without {
        constant(&parsed.program, &body.statements)?;
    }
    let mut out = ScriptModule {
        key: script.key.clone(),
        functions: Vec::new(),
        consts: Vec::new(),
        exports: Vec::new(),
    };
    let mut returned = false;
    for s in &body.statements {
        if returned {
            return Err(refused("script statement", "code after its return"));
        }
        match s {
            Statement::EmptyStatement(_) => {}
            Statement::FunctionDeclaration(f) => {
                let name = local(&f.id.as_ref().ok_or_else(wrapper)?.name)?;
                let written = match engine {
                    Engine::Beside => Ok(()),
                    Engine::Without => no_value_write(f, Names::Unknown),
                };
                let lowered = if f.r#async || f.generator {
                    Err(refused("function", "async or a generator"))
                } else if let Err(why) = written {
                    Err(why)
                } else {
                    match &f.body {
                        Some(b) => formals(&f.params).and_then(|formals| {
                            Ok(Body {
                                formals,
                                code: Code::Statements(statements(&b.statements, true)?),
                            })
                        }),
                        None => Err(refused("function shape", "no body")),
                    }
                };
                out.functions.push((name, lowered));
            }
            Statement::VariableDeclaration(it) => {
                if it.kind != VariableDeclarationKind::Const && engine == Engine::Beside {
                    // A variable of the script is state every caller shares.
                    return Err(refused("script statement", "a variable"));
                }
                for d in &it.declarations {
                    let BindingPattern::BindingIdentifier(id) = &d.id else {
                        return Err(refused("destructuring", ""));
                    };
                    let Some(init) = &d.init else {
                        return Err(refused("script statement", "a variable with no value"));
                    };
                    out.consts.push((local(&id.name)?, expr(init)));
                }
            }
            Statement::ReturnStatement(it) => {
                let Some(Expression::ObjectExpression(object)) =
                    it.argument.as_ref().map(Expression::without_parentheses)
                else {
                    return Err(wrapper());
                };
                for p in &object.properties {
                    let (key, getter) = match Member::of(p) {
                        Some(Member {
                            key,
                            given: Given::Getter(getter),
                            ..
                        }) => (key, getter),
                        Some(Member {
                            given: Given::Setter(_),
                            ..
                        }) if engine == Engine::Without => continue,
                        _ => return Err(wrapper()),
                    };
                    let name = ljos_syntax::key_name(key).ok_or_else(wrapper)?;
                    // `export { a as b }` is `get b() { return a; }`: a name
                    // exported as another is not one the code has under it.
                    if returned_name(getter).as_deref() != Some(&*name) {
                        return Err(refused(
                            "script export",
                            format!("`{name}`, exported under a name it is not declared as"),
                        ));
                    }
                    out.exports.push(name.to_string());
                }
                returned = true;
            }
            _ => return Err(refused("script statement", "one that runs")),
        }
    }
    let declared = |name: &String| {
        out.functions.iter().any(|(n, _)| n == name) || out.consts.iter().any(|(n, _)| n == name)
    };
    if let Some(name) = out.exports.iter().find(|n| !declared(n)) {
        return Err(refused("script export", name.clone()));
    }
    Ok(out)
}

/// Refuses a script one of whose names is not one value from its load on:
/// one its own code writes, one declared twice, and a variable a top-level
/// value reads before it has its own (`var a = b; var b = 1`, where `a` is
/// `undefined`). A function in such a value may read any name: it runs once
/// the script is loaded, as a value made by a call has no Rust. `top` is
/// what the script's wrapping holds, whose last statement gives the script's
/// names and is the compiler's.
fn constant(program: &Program<'_>, top: &[Statement<'_>]) -> Result<(), Refused> {
    // The references are found by where they are written.
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scoping = semantic.scoping();
    let own = top
        .iter()
        .find(|s| matches!(s, Statement::ReturnStatement(_)))
        .map_or(u32::MAX, |s| s.span().start);
    let mut values: Vec<Span> = Vec::new();
    // Each name with where its value is there, for a variable.
    let mut names: Vec<(&BindingIdentifier<'_>, Option<u32>)> = Vec::new();
    for s in top {
        match s {
            Statement::FunctionDeclaration(f) => names.extend(f.id.iter().map(|id| (id, None))),
            Statement::VariableDeclaration(it) => {
                values.extend(
                    it.declarations
                        .iter()
                        .filter_map(|d| Some(d.init.as_ref()?.span())),
                );
                // A `const` read too early throws, with Rust or without.
                let is_variable = it.kind != VariableDeclarationKind::Const;
                names.extend(it.declarations.iter().filter_map(|d| match &d.id {
                    BindingPattern::BindingIdentifier(id) => {
                        Some((&**id, is_variable.then_some(d.span.end)))
                    }
                    _ => None,
                }));
            }
            _ => {}
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for (id, there) in names {
        let name = id.name.as_str();
        if !seen.insert(name) {
            return Err(refused(
                "script statement",
                format!("`{name}` declared twice"),
            ));
        }
        let Some(symbol) = id.symbol_id.get() else {
            continue;
        };
        for reference in scoping.get_resolved_references(symbol) {
            let nodes = semantic.nodes();
            let at = nodes.get_node(reference.node_id()).span().start;
            if reference.is_write() && at < own {
                return Err(refused("script statement", format!("`{name}`, a variable")));
            }
            if there.is_some_and(|there| at < there)
                && values.iter().any(|v| {
                    v.start <= at
                        && at < v.end
                        && !nodes
                            .ancestor_kinds(reference.node_id())
                            .any(|k| k.is_function_like() && v.start <= k.span().start)
                })
            {
                return Err(refused(
                    "script statement",
                    format!("`{name}` read before its value"),
                ));
            }
        }
    }
    Ok(())
}

/// The name a getter returns, when its body is `return name;` alone.
fn returned_name(getter: &Function<'_>) -> Option<String> {
    let [Statement::ReturnStatement(r)] = &getter.body.as_ref()?.statements[..] else {
        return None;
    };
    match r.argument.as_ref()?.without_parentheses() {
        Expression::Identifier(id) => Some(id.name.to_string()),
        _ => None,
    }
}

/// The names of a function's parameters: plain names, with no default.
fn formals(params: &FormalParameters<'_>) -> Result<Vec<String>, Refused> {
    if params.rest.is_some() {
        return Err(refused("parameter", "rest"));
    }
    params
        .items
        .iter()
        .map(|item| match &item.pattern {
            BindingPattern::BindingIdentifier(id) if item.initializer.is_none() => local(&id.name),
            _ => Err(refused("parameter", "a pattern or a default value")),
        })
        .collect()
}

fn arrow(it: &ArrowFunctionExpression<'_>) -> Result<Expr, Refused> {
    if it.r#async {
        return Err(refused("function", "async or a generator"));
    }
    let code = match &it.body {
        ArrowFunctionBody::FunctionBody(body) => {
            Code::Statements(statements(&body.statements, true)?)
        }
        other => match other.as_expression() {
            Some(e) => Code::Expression(expr(e)?),
            None => return Err(refused("function shape", "arrow body")),
        },
    };
    Ok(Expr::Arrow(Box::new(Body {
        formals: formals(&it.params)?,
        code,
    })))
}

fn statements(list: &[Statement<'_>], outermost: bool) -> Result<Vec<Stmt>, Refused> {
    let mut out = Vec::with_capacity(list.len());
    for s in list {
        statement(s, outermost, &mut out)?;
    }
    Ok(out)
}

fn block(s: &Statement<'_>) -> Result<Vec<Stmt>, Refused> {
    match s {
        Statement::BlockStatement(b) => statements(&b.body, false),
        other => {
            let mut out = Vec::new();
            statement(other, false, &mut out)?;
            Ok(out)
        }
    }
}

/// Appends what `s` is to `out`: nothing for an empty statement, and a
/// statement for each name a declaration declares.
fn statement(s: &Statement<'_>, outermost: bool, out: &mut Vec<Stmt>) -> Result<(), Refused> {
    if let Statement::VariableDeclaration(it) = s {
        return declaration(it, outermost, out);
    }
    out.extend(single(s)?);
    Ok(())
}

/// `let a = 1, b = a` is `let a = 1; let b = a`: each name is there for
/// what comes after it, whichever way it is written.
fn declaration(
    it: &VariableDeclaration<'_>,
    outermost: bool,
    out: &mut Vec<Stmt>,
) -> Result<(), Refused> {
    let constant = match it.kind {
        // `var` belongs to the whole function: only at the top of one is it
        // the same as `let` there.
        VariableDeclarationKind::Var if !outermost => {
            return Err(refused("statement", "var in a block"));
        }
        VariableDeclarationKind::Var | VariableDeclarationKind::Let => false,
        VariableDeclarationKind::Const | VariableDeclarationKind::Using => true,
        VariableDeclarationKind::AwaitUsing => {
            return Err(refused("statement", "await using"));
        }
    };
    for one in &it.declarations {
        let BindingPattern::BindingIdentifier(id) = &one.id else {
            return Err(refused("destructuring", ""));
        };
        let name = local(&id.name)?;
        out.push(if it.kind == VariableDeclarationKind::Using {
            let Some(init) = &one.init else {
                return Err(refused("statement", "using without a value"));
            };
            Stmt::Using {
                name,
                init: expr(init)?,
            }
        } else {
            Stmt::Let {
                name,
                constant,
                init: one.init.as_ref().map(expr).transpose()?,
            }
        });
    }
    Ok(())
}

/// A statement that is one here too, or none.
fn single(s: &Statement<'_>) -> Result<Option<Stmt>, Refused> {
    let what = match s {
        Statement::EmptyStatement(_) => return Ok(None),
        Statement::ExpressionStatement(it) => return Ok(Some(Stmt::Expr(expr(&it.expression)?))),
        Statement::ReturnStatement(it) => {
            return Ok(Some(Stmt::Return(
                it.argument.as_ref().map(expr).transpose()?,
            )));
        }
        Statement::BlockStatement(it) => {
            return Ok(Some(Stmt::Block(statements(&it.body, false)?)));
        }
        Statement::IfStatement(it) => {
            return Ok(Some(Stmt::If {
                test: expr(&it.test)?,
                then: block(&it.consequent)?,
                otherwise: match &it.alternate {
                    Some(a) => block(a)?,
                    None => Vec::new(),
                },
            }));
        }
        Statement::SwitchStatement(it) => {
            let mut cases = Vec::with_capacity(it.cases.len());
            for case in &it.cases {
                let test = case.test.as_ref().map(expr).transpose()?;
                cases.push((test, statements(&case.consequent, false)?));
            }
            return Ok(Some(Stmt::Switch {
                on: expr(&it.discriminant)?,
                cases,
            }));
        }
        Statement::BreakStatement(it) => {
            if it.label.is_some() {
                return Err(refused("statement", "labelled break"));
            }
            return Ok(Some(Stmt::Break));
        }
        Statement::WhileStatement(it) => {
            return Ok(Some(Stmt::Loop {
                init: Vec::new(),
                test: Some(expr(&it.test)?),
                update: None,
                body: block(&it.body)?,
                after: false,
            }));
        }
        Statement::DoWhileStatement(it) => {
            return Ok(Some(Stmt::Loop {
                init: Vec::new(),
                test: Some(expr(&it.test)?),
                update: None,
                body: block(&it.body)?,
                after: true,
            }));
        }
        Statement::ForStatement(it) => {
            let init = match &it.init {
                None => Vec::new(),
                Some(ForStatementInit::VariableDeclaration(d)) => {
                    if d.kind == VariableDeclarationKind::Var {
                        return Err(refused("statement", "var in a loop"));
                    }
                    let mut out = Vec::new();
                    for one in &d.declarations {
                        let BindingPattern::BindingIdentifier(id) = &one.id else {
                            return Err(refused("destructuring", ""));
                        };
                        out.push(Stmt::Let {
                            name: local(&id.name)?,
                            constant: d.kind != VariableDeclarationKind::Let,
                            init: one.init.as_ref().map(expr).transpose()?,
                        });
                    }
                    out
                }
                Some(other) => match other.as_expression() {
                    Some(e) => vec![Stmt::Expr(expr(e)?)],
                    None => return Err(refused("statement", "a loop's start")),
                },
            };
            // A `let` of the loop is each pass's own, which only a closure
            // that outlives its pass could tell; an arrow runs where it is
            // written (`Expr::Arrow`), so one variable is the same.
            return Ok(Some(Stmt::Loop {
                init,
                test: it.test.as_ref().map(expr).transpose()?,
                update: it.update.as_ref().map(expr).transpose()?,
                body: block(&it.body)?,
                after: false,
            }));
        }
        Statement::ForOfStatement(it) => {
            if it.r#await {
                return Err(refused("statement", "for await"));
            }
            let ForStatementLeft::VariableDeclaration(d) = &it.left else {
                return Err(refused("statement", "for of without a declaration"));
            };
            if d.kind == VariableDeclarationKind::Var {
                return Err(refused("statement", "var in a loop"));
            }
            let [one] = &d.declarations[..] else {
                return Err(refused("statement", "more than one name declared at once"));
            };
            let BindingPattern::BindingIdentifier(id) = &one.id else {
                return Err(refused("destructuring", ""));
            };
            return Ok(Some(Stmt::ForOf {
                name: local(&id.name)?,
                iter: expr(&it.right)?,
                body: block(&it.body)?,
            }));
        }
        Statement::ForInStatement(_) => return Err(refused("loop", "for in")),
        Statement::ContinueStatement(it) => {
            if it.label.is_some() {
                return Err(refused("statement", "labelled continue"));
            }
            return Ok(Some(Stmt::Continue));
        }
        Statement::TryStatement(_) => "try",
        Statement::ThrowStatement(_) => "throw",
        Statement::LabeledStatement(_) => "label",
        Statement::FunctionDeclaration(_) => "function declaration",
        Statement::ClassDeclaration(_) => "class",
        Statement::DebuggerStatement(_) => "debugger",
        Statement::WithStatement(_) => "with",
        _ => "other",
    };
    Err(refused("statement", what))
}

fn binary(op: BinaryOperator) -> Result<BinaryOp, Refused> {
    Ok(match op {
        BinaryOperator::Addition => BinaryOp::Add,
        BinaryOperator::Subtraction => BinaryOp::Sub,
        BinaryOperator::Multiplication => BinaryOp::Mul,
        BinaryOperator::Division => BinaryOp::Div,
        BinaryOperator::Remainder => BinaryOp::Rem,
        BinaryOperator::Exponential => BinaryOp::Exp,
        BinaryOperator::Equality => BinaryOp::Eq,
        BinaryOperator::Inequality => BinaryOp::Ne,
        BinaryOperator::StrictEquality => BinaryOp::StrictEq,
        BinaryOperator::StrictInequality => BinaryOp::StrictNe,
        BinaryOperator::LessThan => BinaryOp::Lt,
        BinaryOperator::LessEqualThan => BinaryOp::Le,
        BinaryOperator::GreaterThan => BinaryOp::Gt,
        BinaryOperator::GreaterEqualThan => BinaryOp::Ge,
        BinaryOperator::BitwiseAnd => BinaryOp::BitAnd,
        BinaryOperator::BitwiseOR => BinaryOp::BitOr,
        BinaryOperator::BitwiseXOR => BinaryOp::BitXor,
        BinaryOperator::ShiftLeft => BinaryOp::Shl,
        BinaryOperator::ShiftRight => BinaryOp::Shr,
        BinaryOperator::ShiftRightZeroFill => BinaryOp::UShr,
        BinaryOperator::In => return Err(refused("operator", "in, as an operator")),
        BinaryOperator::Instanceof => return Err(refused("operator", "instanceof")),
    })
}

fn boxed(e: &Expression<'_>) -> Result<Box<Expr>, Refused> {
    expr(e).map(Box::new)
}

/// The object of a member, marked where the chain stops at it (`a?.`).
fn base(e: &Expression<'_>, optional: bool) -> Result<Box<Expr>, Refused> {
    let e = boxed(e)?;
    Ok(if optional {
        Box::new(Expr::Optional(e))
    } else {
        e
    })
}

/// `object[key]`: a key written out that may be an enum's is read as
/// `object.Key` is, whose value the compiler has.
fn element(object: Box<Expr>, key: &Expression<'_>) -> Result<Expr, Refused> {
    Ok(match tier1::type_key(key) {
        Some(name) => Expr::Member(object, name.to_string()),
        None => Expr::Index(object, boxed(key)?),
    })
}

fn call_expr(it: &oxc_ast::ast::CallExpression<'_>) -> Result<Expr, Refused> {
    if it.optional {
        return Err(refused("optional chaining", "a call"));
    }
    let mut args = Vec::with_capacity(it.arguments.len());
    for a in &it.arguments {
        if let Argument::SpreadElement(_) = a {
            return Err(refused("spread", ""));
        }
        let a = a.as_expression().ok_or_else(|| refused("spread", ""))?;
        args.push(expr(a)?);
    }
    Ok(Expr::Call {
        callee: boxed(&it.callee)?,
        args,
    })
}

/// A string of the script as Rust's, which has no half of a surrogate pair.
fn unicode(s: JSStr<'_>) -> Result<String, Refused> {
    s.as_str()
        .map(str::to_owned)
        .ok_or_else(|| refused("literal", "a string that is not Unicode"))
}

fn expr(e: &Expression<'_>) -> Result<Expr, Refused> {
    Ok(match e {
        Expression::ParenthesizedExpression(it) => expr(&it.expression)?,
        Expression::BooleanLiteral(it) => Expr::Bool(it.value),
        Expression::NullLiteral(_) => Expr::Null,
        Expression::NumericLiteral(it) => Expr::Number(it.value),
        Expression::StringLiteral(it) => Expr::String(unicode(it.value)?),
        Expression::TemplateLiteral(it) => template(it)?,
        Expression::Identifier(it) => match it.name.as_str() {
            "undefined" => Expr::Undefined,
            "NaN" => Expr::Number(f64::NAN),
            "Infinity" => Expr::Number(f64::INFINITY),
            name => Expr::Name(name.to_string()),
        },
        Expression::ThisExpression(_) => return Err(refused("this", "")),
        Expression::StaticMemberExpression(it) => {
            Expr::Member(base(&it.object, it.optional)?, it.property.name.to_string())
        }
        Expression::ComputedMemberExpression(it) => {
            element(base(&it.object, it.optional)?, &it.expression)?
        }
        Expression::ChainExpression(it) => {
            let inner = match &it.expression {
                ChainElement::CallExpression(call) => call_expr(call)?,
                ChainElement::StaticMemberExpression(m) => {
                    Expr::Member(base(&m.object, m.optional)?, m.property.name.to_string())
                }
                ChainElement::ComputedMemberExpression(m) => {
                    element(base(&m.object, m.optional)?, &m.expression)?
                }
                _ => return Err(refused("optional chaining", "")),
            };
            Expr::Chain(Box::new(inner))
        }
        Expression::UnaryExpression(it) => {
            let op = match it.operator {
                // What it is given is worked out for what that does, such as
                // the reads a binding depends on.
                UnaryOperator::Void => {
                    return Ok(Expr::Sequence(vec![expr(&it.argument)?, Expr::Undefined]));
                }
                UnaryOperator::Delete => return Err(refused("operator", "delete")),
                UnaryOperator::UnaryNegation => UnaryOp::Neg,
                UnaryOperator::UnaryPlus => UnaryOp::Plus,
                UnaryOperator::LogicalNot => UnaryOp::Not,
                UnaryOperator::BitwiseNot => UnaryOp::BitNot,
                UnaryOperator::Typeof => UnaryOp::Typeof,
            };
            Expr::Unary(op, boxed(&it.argument)?)
        }
        Expression::BinaryExpression(it) if it.operator == BinaryOperator::In => {
            Expr::In(boxed(&it.left)?, boxed(&it.right)?)
        }
        Expression::BinaryExpression(it) => {
            Expr::Binary(binary(it.operator)?, boxed(&it.left)?, boxed(&it.right)?)
        }
        Expression::LogicalExpression(it) => {
            let and = match it.operator {
                LogicalOperator::And => true,
                LogicalOperator::Or => false,
                LogicalOperator::Coalesce => {
                    return Ok(Expr::Nullish(boxed(&it.left)?, boxed(&it.right)?));
                }
            };
            Expr::Logical {
                and,
                a: boxed(&it.left)?,
                b: boxed(&it.right)?,
            }
        }
        Expression::ConditionalExpression(it) => Expr::Conditional {
            test: boxed(&it.test)?,
            then: boxed(&it.consequent)?,
            otherwise: boxed(&it.alternate)?,
        },
        Expression::CallExpression(it) => call_expr(it)?,
        Expression::AssignmentExpression(it) => {
            let op = match it.operator {
                AssignmentOperator::Assign => None,
                AssignmentOperator::Addition => Some(BinaryOp::Add),
                AssignmentOperator::Subtraction => Some(BinaryOp::Sub),
                AssignmentOperator::Multiplication => Some(BinaryOp::Mul),
                AssignmentOperator::Division => Some(BinaryOp::Div),
                AssignmentOperator::Remainder => Some(BinaryOp::Rem),
                AssignmentOperator::Exponential => Some(BinaryOp::Exp),
                AssignmentOperator::ShiftLeft => Some(BinaryOp::Shl),
                AssignmentOperator::ShiftRight => Some(BinaryOp::Shr),
                AssignmentOperator::ShiftRightZeroFill => Some(BinaryOp::UShr),
                AssignmentOperator::BitwiseOR => Some(BinaryOp::BitOr),
                AssignmentOperator::BitwiseXOR => Some(BinaryOp::BitXor),
                AssignmentOperator::BitwiseAnd => Some(BinaryOp::BitAnd),
                _ => return Err(refused("operator", "a logical assignment")),
            };
            let target = match &it.left {
                AssignmentTarget::AssignmentTargetIdentifier(id) => Expr::Name(local(&id.name)?),
                AssignmentTarget::StaticMemberExpression(m) => {
                    Expr::Member(boxed(&m.object)?, m.property.name.to_string())
                }
                AssignmentTarget::ComputedMemberExpression(m) => {
                    Expr::Index(boxed(&m.object)?, boxed(&m.expression)?)
                }
                _ => return Err(refused("destructuring", "")),
            };
            Expr::Assign {
                op,
                target: Box::new(target),
                value: boxed(&it.right)?,
            }
        }
        Expression::UpdateExpression(it) => {
            let target = match &it.argument {
                SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                    Expr::Name(local(&id.name)?)
                }
                SimpleAssignmentTarget::StaticMemberExpression(m) => {
                    Expr::Member(boxed(&m.object)?, m.property.name.to_string())
                }
                SimpleAssignmentTarget::ComputedMemberExpression(m) => {
                    Expr::Index(boxed(&m.object)?, boxed(&m.expression)?)
                }
                _ => return Err(refused("assignment", "to an expression")),
            };
            Expr::Update {
                increment: it.operator == UpdateOperator::Increment,
                prefix: it.prefix,
                target: Box::new(target),
            }
        }
        Expression::SequenceExpression(it) => {
            Expr::Sequence(it.expressions.iter().map(expr).collect::<Result<_, _>>()?)
        }
        Expression::ArrayExpression(it) => {
            let mut items = Vec::with_capacity(it.elements.len());
            for e in &it.elements {
                match e {
                    ArrayExpressionElement::SpreadElement(_) => {
                        return Err(refused("spread", ""));
                    }
                    ArrayExpressionElement::Elision(_) => {
                        return Err(refused("array", "with a hole"));
                    }
                    other => match other.as_expression() {
                        Some(e) => items.push(expr(e)?),
                        None => return Err(refused("array", "")),
                    },
                }
            }
            Expr::Array(items)
        }
        Expression::ObjectExpression(it) => {
            let mut fields: Vec<(String, Expr)> = Vec::with_capacity(it.properties.len());
            for p in &it.properties {
                let p = match p {
                    ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() => p,
                    ObjectPropertyKind::SpreadProperty(_) => {
                        return Err(refused("object literal", "spread"));
                    }
                    _ => return Err(refused("object literal", "a method or a computed key")),
                };
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(id) => id.name.to_string(),
                    PropertyKey::StaticStringLiteral(s) if !s.value.has_lone_surrogate() => {
                        unicode(s.value)?
                    }
                    _ => return Err(refused("object literal", "a key that is not a name")),
                };
                // A key written twice keeps its first place and its last
                // value.
                if fields.iter().any(|(k, _)| *k == key) || key == "__proto__" {
                    return Err(refused("object literal", "a key written twice"));
                }
                fields.push((key, expr(&p.value)?));
            }
            Expr::Object(fields)
        }
        Expression::ArrowFunctionExpression(it) => arrow(it)?,
        Expression::FunctionExpression(_) => return Err(refused("closure", "")),
        Expression::NewExpression(_) => return Err(refused("new", "")),
        Expression::RegExpLiteral(_) => return Err(refused("literal", "a regular expression")),
        Expression::BigIntLiteral(_) => return Err(refused("literal", "a BigInt")),
        Expression::TaggedTemplateExpression(_) => {
            return Err(refused("literal", "a tagged template"));
        }
        _ => return Err(refused("expression", "other")),
    })
}

/// `` `a${x}b` `` is `"a" + x + "b"`: for the strings, numbers and booleans
/// the generator lets through, the two convert alike.
fn template(it: &TemplateLiteral<'_>) -> Result<Expr, Refused> {
    let text = |i: usize| -> Result<Expr, Refused> {
        let cooked = it.quasis[i]
            .value
            .cooked
            .ok_or_else(|| refused("literal", "a template with an invalid escape"))?;
        Ok(Expr::String(unicode(cooked)?))
    };
    let mut out = text(0)?;
    for (i, e) in it.expressions.iter().enumerate() {
        out = Expr::Binary(BinaryOp::Add, Box::new(out), Box::new(expr(e)?));
        let next = text(i + 1)?;
        if next != Expr::String(String::new()) {
            out = Expr::Binary(BinaryOp::Add, Box::new(out), Box::new(next));
        }
    }
    Ok(out)
}

/// The types of a runtime as the generator asks for them: through the
/// oracle the file was compiled against.
struct OracleTypes<'o>(&'o AnyOracle);

impl ljos_aot::Types for OracleTypes<'_> {
    fn property(&self, ty: &ljos_ir::TypeRef, name: &str) -> Option<ljos_aot::PropertyType> {
        let ljos_ir::TypeRef::Native { module, name: ty } = ty else {
            return None;
        };
        let ty = self.0.module_type(module, ty)?;
        let property = self.0.property(ty, name)?;
        Some(ljos_aot::PropertyType {
            // A property whose type the oracle does not name is refused by
            // the generator as untyped.
            ty: self
                .0
                .property_type(ty, name)
                .unwrap_or_else(|| "unnamed".to_string()),
            readonly: property.is_readonly,
        })
    }
}

/// The file's bindings and handlers as Rust, for the runtime at `rt`
/// (`::ljos::aot`), typed against `oracle`.
pub fn generate(
    file: &CompiledFile,
    oracle: impl Into<AnyOracle>,
    rt: &str,
) -> ljos_aot::Generated {
    generate_without(file, oracle, rt, &[])
}

/// [`generate`] for an engine without JS: the Rust is made from `file`
/// and matched to `file` with its scripts' text dropped
/// ([`CompiledFile::strip_script_text`]), which is the file to ship
/// beside it, returned with it. Shipped whole, the text would be decoded
/// into the device's heap and never read there. A build chooses it:
/// [`generate`] keeps the file whole, for an engine without JS too.
///
/// The stripped file keeps a digest of the text ([`CompiledFile::stripped`]),
/// so its content key is another for each script body the code was made
/// from: code made from one build's scripts never matches another build's
/// file.
pub fn generate_stripped(
    file: &CompiledFile,
    oracle: impl Into<AnyOracle>,
    rt: &str,
) -> (ljos_aot::Generated, CompiledFile) {
    let mut stripped = file.clone();
    stripped.strip_script_text();
    let module = lower(file, Engine::Without);
    let generated = ljos_aot::generate_without(
        file,
        &module,
        ljos_ir::aot::content_key(&stripped),
        &OracleTypes(&oracle.into()),
        rt,
        &[],
    );
    (generated, stripped)
}

/// [`generate`], with no Rust for the expressions `left_out` marks, by
/// index: those of a component a shaken build left out
/// ([`ljos_aot::generate_without`]).
pub fn generate_without(
    file: &CompiledFile,
    oracle: impl Into<AnyOracle>,
    rt: &str,
    left_out: &[bool],
) -> ljos_aot::Generated {
    generate_for(file, &oracle.into(), rt, left_out, Engine::Beside)
}

/// [`generate_without`] for a program built without the JS engine
/// ([`Engine::Without`]), whose file is shipped whole.
pub fn generate_alone(
    file: &CompiledFile,
    oracle: impl Into<AnyOracle>,
    rt: &str,
    left_out: &[bool],
) -> ljos_aot::Generated {
    generate_for(file, &oracle.into(), rt, left_out, Engine::Without)
}

fn generate_for(
    file: &CompiledFile,
    oracle: &AnyOracle,
    rt: &str,
    left_out: &[bool],
    engine: Engine,
) -> ljos_aot::Generated {
    let module = lower(file, engine);
    ljos_aot::generate_without(
        file,
        &module,
        ljos_ir::aot::content_key(file),
        &OracleTypes(oracle),
        rt,
        left_out,
    )
}
