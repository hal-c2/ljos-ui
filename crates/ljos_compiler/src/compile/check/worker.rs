//! `Worker` (docs/DIALECT.md §4.28): typed from the module it names. The
//! module exports `onMessage(message: In): Out | void`, and may post more
//! with the global `postMessage(out)`. The file's `postMessage` takes an
//! `In`; its `onMessage` handler hears what `onMessage` returns, a Promise
//! settled, and what the module posts.
//!
//! A message is copied from one thread to the other, so what it holds is
//! data: a function in it is `worker-message`. The module runs on a thread
//! with no QML objects and no `Qt` (`worker-scope`), and the checker reads
//! it only when the file writes its path in place (`worker-module`).

use ljos_front::TypeOracle;
use ljos_front::scope::is_group;
use ljos_syntax::{
    GetSpan, Span,
    ast::{LjosBindingValue, LjosDocument, LjosMember, LjosObject},
    js::{Argument, CallExpression, Declaration, Expression, Statement},
};

use super::ty::{Kind, Sig, Ty, Web};
use super::{Checker, Own, param};
use crate::{Code, script::module as erase};

/// The type's name, as `Ljos.Core` has it.
const WORKER: &str = "Worker";
const MODULE: &str = "Ljos.Core";

/// The path a fix names, for a message that has no module to name.
const EXAMPLE: &str = "./work.lts";

/// How deep a message's type is looked into for what is not copied: the
/// subset's types are not recursive, so this only bounds a mistake.
const DEPTH: u32 = 16;

/// A type as the module writes it: where, and its text.
pub(super) type Written<'a> = (Span, &'a str);

fn relative(path: &str) -> bool {
    path.starts_with("./") || path.starts_with("../")
}

/// The modules the file's Workers name, as written, and where: each
/// `module:` bound to a relative `.lts` or `.ts` path on an object
/// written `Worker`. Read before the file's types are known, for the
/// checker to read them and the compiler to ship them, so it goes by the
/// name as written.
///
/// DECISION: an object of another module's type named `Worker` that
/// binds such a `module` has it read and shipped too; it is only ever a
/// module the file names, and the checker types a Worker by its type.
pub(in crate::compile) fn written_modules<'a>(document: &LjosDocument<'a>) -> Vec<(&'a str, Span)> {
    let mut found = Vec::new();
    written_in(&document.root, &mut found);
    found
}

fn written_in<'a>(object: &LjosObject<'a>, found: &mut Vec<(&'a str, Span)>) {
    if object.type_name.parts.last() == Some(&WORKER)
        && let Some(Some((path, span))) = super::string_binding(object, "module")
        && relative(path)
        && erase::is_module(path)
        && !found.iter().any(|(p, _)| *p == path)
    {
        found.push((path, span));
    }
    for member in &object.members {
        match member {
            LjosMember::Object(child) => written_in(child, found),
            LjosMember::Binding(binding) => written_value(&binding.value, found),
            LjosMember::Property(declaration) => {
                if let Some(value) = &declaration.value {
                    written_value(value, found);
                }
            }
            LjosMember::InlineComponent(inline) => written_in(&inline.object, found),
            LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => {}
        }
    }
}

fn written_value<'a>(value: &LjosBindingValue<'a>, found: &mut Vec<(&'a str, Span)>) {
    match value {
        LjosBindingValue::Object(object) => written_in(object, found),
        LjosBindingValue::Objects(objects) => {
            for object in objects {
                written_in(object, found);
            }
        }
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
    }
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Gives each Worker of the file the members its module types. Before
    /// `functions` and the bindings, which call its `postMessage` and
    /// handle its `message`.
    pub(super) fn workers(&mut self, object: &LjosObject<'a>, owner: Option<usize>) {
        let index = if is_group(object) {
            owner
        } else {
            self.c.tree.index_of(object)
        };
        if let Some(index) = index
            && !is_group(object)
            && self.is_worker(index)
        {
            self.declare_worker(object, index);
        }
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.workers(child, index),
                LjosMember::Binding(binding) => self.workers_value(&binding.value, index),
                LjosMember::Property(declaration) => {
                    if let Some(value) = &declaration.value {
                        self.workers_value(value, index);
                    }
                }
                LjosMember::InlineComponent(inline) => self.workers(&inline.object, None),
                LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    fn workers_value(&mut self, value: &LjosBindingValue<'a>, owner: Option<usize>) {
        match value {
            LjosBindingValue::Object(object) => self.workers(object, owner),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.workers(object, owner);
                }
            }
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
        }
    }

    /// Whether the object `index` of the file is a `Worker`.
    fn is_worker(&self, index: usize) -> bool {
        let types = self.c.types;
        let Some(worker) = types.oracle.module_type(MODULE, WORKER) else {
            return false;
        };
        self.c.tree.objects[index]
            .kind
            .as_ref()
            .and_then(|kind| types.base(kind))
            == Some(worker)
    }

    /// Whether the script walked is a worker module's, or one a worker
    /// module imports: it runs on the worker's thread.
    pub(super) fn in_worker(&self) -> bool {
        self.module.is_some_and(|index| self.modules[index].worker)
    }

    /// Types the Worker `index` from the module its `module` names.
    ///
    /// DECISION: a Worker whose `module` is not written on it (a component
    /// built on Worker, given its module where it is used) is typed as
    /// the table has it: it takes and gives `var`.
    fn declare_worker(&mut self, object: &LjosObject<'a>, index: usize) {
        let Some(value) = object.members.iter().find_map(|member| match member {
            LjosMember::Binding(binding) if binding.name.as_simple() == Some("module") => {
                Some(&binding.value)
            }
            _ => None,
        }) else {
            return;
        };
        let (path, span) = match value {
            LjosBindingValue::Expression(Expression::StringLiteral(text)) => {
                (text.value.as_str(), text.span)
            }
            LjosBindingValue::Expression(expression) => {
                self.report(
                    Code::WorkerModule,
                    format!(
                        "a Worker's `module` is a relative path written in place, so the checker can read it: `module: \"{EXAMPLE}\"`"
                    ),
                    expression.span(),
                );
                return;
            }
            LjosBindingValue::Statement(statement) => {
                self.report(
                    Code::WorkerModule,
                    format!(
                        "a Worker's `module` is a relative path written in place, so the checker can read it: `module: \"{EXAMPLE}\"`"
                    ),
                    statement.span(),
                );
                return;
            }
            LjosBindingValue::Object(_) | LjosBindingValue::Objects(_) => return,
        };
        if !relative(path) || !erase::is_module(path) {
            self.report(
                Code::WorkerModule,
                format!(
                    "a Worker's `module` is a relative path to a `.lts` or `.ts` module, and \"{path}\" is not one: `module: \"{EXAMPLE}\"`"
                ),
                span,
            );
            return;
        }
        let key = self.c.project.front().import_dir(self.c.key, path);
        let Some(module) = self.module_at(&key) else {
            if !self.modules.iter().any(|m| m.key == key) {
                self.report(
                    Code::WorkerModule,
                    format!("there is no module at \"{path}\" for the Worker to run"),
                    span,
                );
            }
            return;
        };
        // What does not parse is said in the module, once.
        if self.modules[module].broken {
            return;
        }
        let on_message = self.exported(module, "onMessage").0;
        let Some(Kind::Function(sig)) = on_message.map(|ty| self.arena.kind(ty).clone()) else {
            self.report(
                Code::WorkerModule,
                format!("\"{path}\" exports no `onMessage(message)` for a Worker to call"),
                span,
            );
            return;
        };
        // DECISION: an `onMessage` that takes nothing is sent anything:
        // what it is sent is not read.
        let incoming = sig.params.first().map_or(Ty::UNKNOWN, |p| p.ty);
        let returned = match self.arena.kind(sig.ret) {
            Kind::Promise(value) => *value,
            _ => sig.ret,
        };
        // What is returned is posted unless it is nothing.
        let returned = self.arena.filter(returned, |arena, ty| {
            !matches!(arena.kind(ty), Kind::Void | Kind::Undefined)
        });
        let (param_at, return_at) = self.on_message_at(module);
        self.copied(module, incoming, param_at);
        self.copied(module, returned, return_at);
        let mut outgoing = vec![returned];
        for reached in self.reached_from(module) {
            let posted = self.posted.get(&reached).cloned().unwrap_or_default();
            for (ty, at) in posted {
                self.copied(reached, ty, Some(at));
                outgoing.push(ty);
            }
        }
        let outgoing = self.arena.union(outgoing);
        let post = self.arena.function(Sig {
            generics: Box::new([]),
            params: vec![param("message", incoming)].into_boxed_slice(),
            rest: None,
            ret: Ty::VOID,
            guard: None,
        });
        let message = self.signal_ty(vec![param("message", outgoing)]);
        for (name, ty) in [("postMessage", post), ("message", message)] {
            self.own.insert(
                (index, name),
                Own {
                    ty,
                    written: None,
                    property: false,
                },
            );
        }
    }

    /// The module at `index` and those it imports, each once: what posts
    /// to the worker whose module it is.
    fn reached_from(&self, index: usize) -> Vec<usize> {
        let mut reached = vec![index];
        let mut next = 0;
        while next < reached.len() {
            let at = reached[next];
            next += 1;
            for key in &self.modules[at].reaches {
                if let Some(found) = self.modules.iter().position(|m| m.key == *key)
                    && !reached.contains(&found)
                {
                    reached.push(found);
                }
            }
        }
        reached
    }

    /// Where the module at `index` writes the type of `onMessage`'s
    /// message, and the type it returns, at the offsets of the text it
    /// was read as. A result whose type is inferred is said at the
    /// function's name, as what calling it gives.
    fn on_message_at(&self, index: usize) -> (Option<Written<'a>>, Option<Written<'a>>) {
        let module = &self.modules[index];
        for statement in &module.program.body {
            let Statement::ExportDeclaration(export) = statement else {
                continue;
            };
            let Declaration::FunctionDeclaration(function) = &export.declaration else {
                continue;
            };
            if function.id.as_ref().map(|id| id.name.as_str()) != Some("onMessage") {
                continue;
            }
            let source: &'a str = module.source;
            let text = |span: Span| &source[span.start as usize..span.end as usize];
            let param = function
                .params
                .items
                .first()
                .and_then(|p| p.type_annotation.as_ref())
                .map(|a| (a.type_annotation.span(), text(a.type_annotation.span())));
            let ret = match (&function.return_type, &function.id) {
                (Some(a), _) => Some((a.type_annotation.span(), text(a.type_annotation.span()))),
                (None, Some(id)) => Some((id.span, "ReturnType<typeof onMessage>")),
                (None, None) => None,
            };
            return (param, ret);
        }
        (None, None)
    }

    /// Reports, in the module at `index`, what of a message of type `ty`,
    /// written at `at` (with its text), is not copied to the other thread.
    fn copied(&mut self, index: usize, ty: Ty, at: Option<(Span, &'a str)>) {
        let Some((span, written)) = at else {
            return;
        };
        let Some(path) = self.uncopied(ty, String::new(), 0) else {
            return;
        };
        let (name, what) = path;
        let message =
            format!("a worker's message is copied, and `{written}{name}` is {what}, which is not");
        self.module_found
            .push((index, Code::WorkerMessage, message, span));
    }

    /// The first part of `ty` that a message does not copy: where it is,
    /// after the type's name (`.then`), and what it is.
    fn uncopied(&self, ty: Ty, at: String, depth: u32) -> Option<(String, &'static str)> {
        if depth > DEPTH {
            return None;
        }
        match self.arena.kind(ty) {
            Kind::Function(_) | Kind::Method(..) => Some((at, "a function")),
            Kind::Promise(_) => Some((at, "a Promise")),
            Kind::Object(_) | Kind::Type(_) => Some((at, "a QML object")),
            Kind::Web(Web::ArrayBuffer | Web::Uint8Array) => None,
            Kind::Web(_) => Some((at, "an object of the page's")),
            Kind::Record(fields) => fields.iter().find_map(|field| {
                self.uncopied(field.ty, format!("{at}.{}", field.name), depth + 1)
            }),
            Kind::Array { elem, .. } => self.uncopied(*elem, format!("{at}[number]"), depth + 1),
            Kind::Map { key, value } => self
                .uncopied(*key, at.clone(), depth + 1)
                .or_else(|| self.uncopied(*value, at, depth + 1)),
            Kind::Union(parts) => parts
                .iter()
                .find_map(|part| self.uncopied(*part, at.clone(), depth + 1)),
            _ => None,
        }
    }

    /// The module's `postMessage(out)`: what it posts is kept for the
    /// Worker's `message`, which hears it. None for any other call.
    pub(super) fn worker_post(&mut self, call: &CallExpression<'a>) -> Option<Ty> {
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        if id.name.as_str() != "postMessage"
            || !self.in_worker()
            || self.local("postMessage").is_some()
        {
            return None;
        }
        let mut posted = None;
        for argument in &call.arguments {
            let ty = match argument {
                Argument::SpreadElement(spread) => {
                    self.expr(&spread.argument, None);
                    Ty::ERROR
                }
                other => self.expr(other.to_expression(), None),
            };
            posted.get_or_insert((ty, argument.span()));
        }
        if call.arguments.len() != 1 {
            self.report(
                Code::TsAssignType,
                format!(
                    "`postMessage` posts one message, and is given {}",
                    call.arguments.len()
                ),
                call.span,
            );
        }
        // Read again for a fact, it was kept the first time.
        if let (Some(index), Some((ty, span))) = (self.module, posted)
            && self.quiet == 0
        {
            // A variable is given what is posted, as TypeScript widens a
            // literal there: `"done"` is heard as a string.
            let ty = self.arena.widen(ty);
            let source: &'a str = self.source;
            let written = &source[span.start as usize..span.end as usize];
            self.posted
                .entry(index)
                .or_default()
                .push((ty, (span, written)));
        }
        Some(Ty::VOID)
    }

    /// A name a worker module reads that only a QML file has (`Qt`), or
    /// the worker's own `postMessage` named as a value. None for the
    /// rest, which are found as any module's.
    pub(super) fn worker_name(&mut self, name: &str, span: Span) -> Option<Ty> {
        if !self.in_worker() {
            return None;
        }
        match name {
            "Qt" => {
                self.report(
                    Code::WorkerScope,
                    "a worker module runs on a thread of its own, without `Qt` or QML objects; pass what it needs in the message".to_string(),
                    span,
                );
                Some(Ty::ERROR)
            }
            "postMessage" => {
                let post = self.arena.function(Sig {
                    generics: Box::new([]),
                    params: vec![param("message", Ty::UNKNOWN)].into_boxed_slice(),
                    rest: None,
                    ret: Ty::VOID,
                    guard: None,
                });
                Some(post)
            }
            _ => None,
        }
    }
}
