//! `Worker` (docs/DIALECT.md §4.28): typed from the module it names. The
//! module exports `onMessage(message: In): Out | void`, and may post more
//! with the global `postMessage(out)`. The file's `postMessage` takes an
//! `In`; its `onMessage` handler hears what `onMessage` returns, a Promise
//! settled, and what the module posts.
//!
//! A message is copied from one thread to the other, so what it holds is
//! data: a function or a `Map` in it is `worker-message`. The module runs
//! on a thread with no QML objects, no `Qt`, no `fetch` and nothing of
//! `@ljos/core` (`worker-scope`), and the checker reads it only when the
//! file writes its path in place on a `Worker` (`worker-module`).
//!
//! A component whose root is such a Worker is typed so in every file that
//! uses it, as its other members are: its own file reads and ships the
//! module, and a file that uses it reads the module for its types alone.

use std::collections::HashSet;

use ljos_front::scope::is_group;
use ljos_front::{
    TypeOracle,
    project::Key,
    types::{Kind as QKind, Types},
};
use ljos_syntax::{
    GetSpan, JsText as _, Span,
    ast::{LjosBindingValue, LjosDocument, LjosMember, LjosObject},
    js::{
        Argument, BindingPattern, CallExpression, Declaration, Expression, FormalParameter,
        Statement, TSTypeAnnotation,
    },
};

use super::ty::{Kind, Sig, Ty, Web};
use super::web;
use super::{Checker, Obj, Own, param};
use crate::{Code, script::module as erase};

/// The type's name, as `Ljos.Core` has it.
const WORKER: &str = "Worker";
const MODULE: &str = "Ljos.Core";

/// The path a fix names, for a message that has no module to name.
const EXAMPLE: &str = "./work.lts";

/// A type as the module writes it: where, and its text.
pub(super) type Written<'a> = (Span, &'a str);

/// Where a module writes `onMessage`'s message type and return type,
/// where it names `onMessage`, and whether it writes the return type, where
/// it is a function the module declares.
type OnMessageAt<'a> = (
    Option<Written<'a>>,
    Option<Written<'a>>,
    Option<Span>,
    Option<bool>,
);

/// What the file's Worker is typed by: the module named on it, as
/// written, what it is sent, and what it posts back. A component's Worker
/// has no path here: its own file names and ships the module.
#[derive(Clone, Copy)]
pub(super) struct Contract<'a> {
    path: Option<&'a str>,
    incoming: Ty,
    outgoing: Ty,
}

/// What `on_message_at` says for a type not written: as TypeScript names
/// it, what `onMessage` is given or what calling it gives.
const GIVEN: &str = "Parameters<typeof onMessage>[0]";
const GIVES: &str = "ReturnType<typeof onMessage>";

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

/// Whether the file writes an object `Worker`, with a module or not: a
/// file in Qt's QML has its Workers checked only then, as the rest of it
/// is not.
pub(in crate::compile) fn writes_worker(document: &LjosDocument<'_>) -> bool {
    fn any(object: &LjosObject<'_>) -> bool {
        let value = |value: &LjosBindingValue<'_>| match value {
            LjosBindingValue::Object(object) => any(object),
            LjosBindingValue::Objects(objects) => objects.iter().any(any),
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => false,
        };
        object.type_name.parts.last() == Some(&WORKER)
            || object.members.iter().any(|member| match member {
                LjosMember::Object(child) => any(child),
                LjosMember::Binding(binding) => value(&binding.value),
                LjosMember::Property(declaration) => declaration.value.as_ref().is_some_and(value),
                LjosMember::InlineComponent(inline) => any(&inline.object),
                LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => false,
            })
    }
    any(&document.root)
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

/// The module the component `key` runs, where its root, through the
/// components it is built on, is an object its own file writes `Worker`
/// with `module` bound to a relative module path: that path, as written,
/// and the module's key. A file that uses the component reads the module
/// for its types; the component's own file ships it.
fn component_module<O: TypeOracle>(
    project: &crate::Project<O>,
    key: &Key,
) -> Option<(String, String)> {
    let worker = project.oracle.module_type(MODULE, WORKER)?;
    let front = project.front();
    let mut key = key.clone();
    for _ in 0..64 {
        let shape = front.shape(&key)?;
        let types = Types::new(front, &project.oracle, &key.file);
        let parts: Vec<&str> = shape.root.iter().map(String::as_str).collect();
        match types.find(&parts)?.kind {
            QKind::Component(next) => key = next,
            QKind::Builtin(ty) => {
                let path = shape.strings.get("module")?;
                let runs = ty == worker
                    && parts.last() == Some(&WORKER)
                    && relative(path)
                    && erase::is_module(path);
                return runs.then(|| (path.clone(), front.import_dir(&key.file, path)));
            }
        }
    }
    None
}

/// The modules run by the Workers of the components `document` makes or
/// declares a property of, each once ([`component_module`]): the file
/// reads them to type what it sends those Workers and hears from them.
///
/// DECISION: a component named only in a script's type (`s: Sorter`) is
/// not looked for; its Worker takes and gives what the table says unless
/// the file also makes one or declares a property of it.
pub(super) fn component_modules<O: TypeOracle>(
    project: &crate::Project<O>,
    types: &Types<'_, O>,
    document: &LjosDocument<'_>,
) -> Vec<String> {
    fn names<'a>(object: &LjosObject<'a>, found: &mut Vec<Vec<&'a str>>) {
        let value = |value: &LjosBindingValue<'a>, found: &mut Vec<Vec<&'a str>>| match value {
            LjosBindingValue::Object(object) => names(object, found),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    names(object, found);
                }
            }
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
        };
        found.push(object.type_name.parts.to_vec());
        for member in &object.members {
            match member {
                LjosMember::Object(child) => names(child, found),
                LjosMember::Binding(binding) => value(&binding.value, found),
                LjosMember::Property(declaration) => {
                    if let Some(type_name) = &declaration.type_name {
                        found.push(type_name.name.parts.to_vec());
                    }
                    if let Some(written) = &declaration.value {
                        value(written, found);
                    }
                }
                LjosMember::InlineComponent(inline) => names(&inline.object, found),
                LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => {}
            }
        }
    }
    let mut written = Vec::new();
    names(&document.root, &mut written);
    let mut keys: Vec<Key> = Vec::new();
    for parts in &written {
        if let Some(found) = types.find(parts)
            && let QKind::Component(key) = found.kind
            && !keys.contains(&key)
        {
            keys.push(key);
        }
    }
    let mut modules = Vec::new();
    for key in &keys {
        if let Some((_, module)) = component_module(project, key)
            && !modules.contains(&module)
        {
            modules.push(module);
        }
    }
    modules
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

    /// Types the Worker `index` from the module its `module` names. A
    /// component built on a Worker binds its module in its own file, and
    /// an instance of it is typed from that module: a Worker with no
    /// module there is typed as the table has it, taking and giving `var`.
    fn declare_worker(&mut self, object: &LjosObject<'a>, index: usize) {
        let Some(value) = object.members.iter().find_map(|member| match member {
            LjosMember::Binding(binding) if binding.name.as_simple() == Some("module") => {
                Some(&binding.value)
            }
            _ => None,
        }) else {
            if let Some(QKind::Component(key)) = self.c.tree.objects[index].kind.clone()
                && let Some(contract) = self.component_contract(&key)
            {
                self.type_worker(index, contract);
            }
            return;
        };
        let (path, span) = match value {
            LjosBindingValue::Expression(Expression::StringLiteral(text)) => {
                (text.value.path(), text.span)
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
        // The module is read and shipped where the object is written
        // `Worker` ([`written_modules`]): a component built on one is
        // given its module in its own file.
        if object.type_name.parts.last() != Some(&WORKER) {
            let written = object.type_name.parts.join(".");
            self.report(
                Code::WorkerModule,
                format!(
                    "`{written}` is built on Worker, and its module is read and shipped only where the object is written `Worker`: bind `module` in `{written}`'s own file, or write `Worker {{ module: \"{path}\" }}` here"
                ),
                span,
            );
            return;
        }
        let key = self.c.project.front().import_dir(self.c.key, path);
        let Some(module) = self.module_at(&key) else {
            if !self.modules.iter().any(|m| m.key == key) {
                let message = match crate::compile::why_not_read(self.c.project, &key) {
                    Some(why) => format!("the worker module \"{path}\" is unavailable: {why}"),
                    None => format!("there is no module at \"{path}\" for the Worker to run"),
                };
                self.report(Code::WorkerModule, message, span);
            }
            return;
        };
        // What does not parse is said in the module, once.
        if self.modules[module].broken {
            return;
        }
        let Some((incoming, outgoing)) = self.contract(module, path, span) else {
            return;
        };
        let contract = Contract {
            path: Some(path),
            incoming,
            outgoing,
        };
        self.type_worker(index, contract);
    }

    /// Gives the Worker `index` of the file the members `contract` types.
    fn type_worker(&mut self, index: usize, contract: Contract<'a>) {
        self.workers_typed.insert(index, contract);
        for name in ["postMessage", "message"] {
            if let Some(ty) = self.worker_member(contract, name) {
                self.own.insert(
                    (index, name),
                    Own {
                        ty,
                        written: None,
                        property: false,
                        resets: false,
                        readonly: false,
                    },
                );
            }
        }
    }

    /// The type of the member `name` of a Worker typed by `contract`:
    /// `postMessage` takes what the module is sent, and `message` gives
    /// what it posts. None for any other member, which the table types.
    fn worker_member(&mut self, contract: Contract<'a>, name: &str) -> Option<Ty> {
        match name {
            "postMessage" => Some(self.arena.function(Sig {
                generics: Box::new([]),
                params: vec![param("message", contract.incoming)].into_boxed_slice(),
                rest: None,
                ret: Ty::VOID,
                guard: None,
            })),
            "message" => Some(self.signal_ty(vec![param("message", contract.outgoing)])),
            _ => None,
        }
    }

    /// The member `name` of an object of the component `key` that its
    /// Worker's module types, where the component is built on one.
    pub(super) fn component_worker_member(&mut self, key: &Key, name: &str) -> Option<Ty> {
        if !matches!(name, "postMessage" | "message") {
            return None;
        }
        let contract = self.component_contract(key)?;
        self.worker_member(contract, name)
    }

    /// What the Worker the component `key` is built on is typed by: the
    /// module its own file binds on it, read here for its types. What the
    /// module's own findings are is said in the module, as from any file
    /// that reaches it; what the component's file says of its `module`
    /// is said there.
    fn component_contract(&mut self, key: &Key) -> Option<Contract<'a>> {
        if let Some(known) = self.component_workers.get(key) {
            return *known;
        }
        // Noted before the module is read, which may reach the component
        // again.
        self.component_workers.insert(key.clone(), None);
        let contract = self.read_component_contract(key);
        self.component_workers.insert(key.clone(), contract);
        contract
    }

    fn read_component_contract(&mut self, key: &Key) -> Option<Contract<'a>> {
        let (path, at) = component_module(self.c.project, key)?;
        let module = self.module_at(&at)?;
        if self.modules[module].broken {
            return None;
        }
        let saved = self.module.take();
        self.quiet += 1;
        let contract = self.contract(module, &path, Span::default());
        self.quiet -= 1;
        self.module = saved;
        let (incoming, outgoing) = contract?;
        Some(Contract {
            path: None,
            incoming,
            outgoing,
        })
    }

    /// What the module at `index`, which the file names `path` at `span`,
    /// is sent and what it posts back: from what its `onMessage` takes
    /// and returns, and what it and the modules it imports post. None
    /// when it exports no `onMessage`, said at `span`.
    fn contract(&mut self, module: usize, path: &str, span: Span) -> Option<(Ty, Ty)> {
        let on_message = self.exported(module, "onMessage").0;
        let Some(Kind::Function(sig)) = on_message.map(|ty| self.arena.kind(ty).clone()) else {
            self.report(
                Code::WorkerModule,
                format!("\"{path}\" exports no `onMessage(message)` for a Worker to call"),
                span,
            );
            return None;
        };
        // DECISION: an `onMessage` that takes nothing is sent anything:
        // what it is sent is not read.
        let incoming = sig.params.first().map_or(Ty::UNKNOWN, |p| p.ty);
        let (param_at, return_at, named, returns_written) = self.on_message_at(module);
        // The worker calls `onMessage` with the message alone: a
        // parameter after it that the function needs is never given.
        if let Some(extra) = sig.params.iter().skip(1).find(|p| !p.optional)
            && let Some(at) = named
        {
            let message = format!(
                "a Worker calls `onMessage` with the message alone, and `{}` is a parameter it needs after it: make it optional, or send it in the message",
                extra.name
            );
            self.module_found
                .push((module, Code::WorkerMessage, message, at));
        }
        // What a function with no return type written returns is read from
        // its body, as TypeScript infers it; a Worker's message is not: it
        // is what the module and the file agree on, so it is asked for, and
        // lets anything be heard meanwhile. Where `onMessage` is a `const`
        // or another module's, only a return type read as nothing is known
        // unwritten: a `const` is typed as its value is.
        // An `.lts` module's export says so already (`lts-export-type`).
        let unwritten = returns_written.map_or(sig.ret == Ty::ERROR, |written| !written);
        let ret = if unwritten { Ty::ERROR } else { sig.ret };
        if unwritten
            && !erase::is_lts(&self.modules[module].key)
            && let Some((at, GIVES)) = return_at
        {
            self.module_found.push((
                module,
                Code::WorkerMessage,
                "a Worker's `message` is typed by what `onMessage` returns: write its return type, `onMessage(message: In): Out`".to_string(),
                at,
            ));
        }
        // A Promise is settled before it is posted, as one in a union is.
        let returned = web::awaited(&mut self.arena, ret);
        // What is returned is posted unless it is nothing.
        let returned = self.arena.filter(returned, |arena, ty| {
            !matches!(arena.kind(ty), Kind::Void | Kind::Undefined)
        });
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
        Some((incoming, self.arena.union(outgoing)))
    }

    /// The Worker an object of type `object` is, typed from its module.
    fn typed_worker(&self, object: Ty) -> Option<&Contract<'a>> {
        let Kind::Object(o) = *self.arena.kind(object) else {
            return None;
        };
        match &self.objs[o as usize] {
            Obj::Instance(index) => self.workers_typed.get(index),
            Obj::Component(key) => self.component_workers.get(key)?.as_ref(),
            Obj::Native(_) => None,
        }
    }

    /// Whether `object.name(…)` sends to a Worker typed from its module.
    pub(super) fn worker_sends(&self, object: Ty, name: &str) -> bool {
        name == "postMessage" && self.typed_worker(object).is_some()
    }

    /// Reports what the file sends a Worker, `given` for `arguments`,
    /// that is not copied: the module's type may take more than a copy
    /// gives (`unknown`), and the file's value is what is copied.
    pub(super) fn worker_sent(&mut self, given: &[Ty], arguments: &[Argument<'a>]) {
        for (ty, argument) in given.iter().zip(arguments) {
            let Some((name, what)) = self.uncopied(*ty, String::new(), &mut HashSet::new()) else {
                continue;
            };
            let span = argument.span();
            let written = self.text(span);
            self.report(
                Code::WorkerMessage,
                format!(
                    "a worker's message is copied, and `{written}{name}` is {what}, which is not"
                ),
                span,
            );
        }
    }

    /// A script's `worker.module = path` on a Worker typed from its
    /// module: the Worker keeps that type, so the module changed to is one
    /// the file ships, written in place, and takes and gives what the
    /// first one does. A pattern takes the module from a value, so there is
    /// no `value`, and it is said at `target`, the member written. True when
    /// what is given is said here.
    pub(super) fn worker_module_write(
        &mut self,
        object: Ty,
        name: &str,
        value: Option<&Expression<'a>>,
        target: Span,
    ) -> bool {
        if name != "module" {
            return false;
        }
        // DECISION: a component's Worker changes its module as the table
        // has it: the module is its own file's to name and ship.
        let Some(&Contract {
            path: Some(was),
            incoming,
            outgoing,
        }) = self.typed_worker(object)
        else {
            return false;
        };
        let Some(Expression::StringLiteral(literal)) = value.map(Expression::without_parentheses)
        else {
            self.report(
                Code::WorkerModule,
                format!(
                    "a Worker typed from \"{was}\" changes `module` to a relative path written in place, so the checker can read it: `module = \"{EXAMPLE}\"`"
                ),
                value.map_or(target, |value| value.span()),
            );
            return true;
        };
        let path = literal.value.path();
        let span = literal.span;
        let key = self.c.project.front().import_dir(self.c.key, path);
        let module = (relative(path) && erase::is_module(path))
            .then(|| self.module_at(&key))
            .flatten();
        let Some(module) = module else {
            self.report(
                Code::WorkerModule,
                format!(
                    "\"{path}\" is not a module the file ships: a Worker changes `module` to one another Worker of the file names, `Worker {{ module: \"{path}\" }}`"
                ),
                span,
            );
            return true;
        };
        if self.modules[module].broken {
            return true;
        }
        let saved = self.module.take();
        let contract = self.contract(module, path, span);
        self.module = saved;
        if let Some((now_in, now_out)) = contract
            && (now_in != incoming || now_out != outgoing)
        {
            let message = format!(
                "a Worker keeps the types of \"{was}\", which takes {} and posts {}, and \"{path}\" takes {} and posts {}",
                self.word(incoming),
                self.word(outgoing),
                self.word(now_in),
                self.word(now_out),
            );
            self.report(Code::WorkerModule, message, span);
        }
        true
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
    /// was read as. A type that is not written there is said where the
    /// module names `onMessage`, as TypeScript would name it: what
    /// calling it gives, or what it is given. However the module exports
    /// it: a function, a `const` bound to one, a name exported by
    /// `export { }`, or one exported from another module.
    /// The third is where the module names `onMessage`.
    fn on_message_at(&self, index: usize) -> OnMessageAt<'a> {
        let module = &self.modules[index];
        let source: &'a str = module.source;
        let text = |span: Span| &source[span.start as usize..span.end as usize];
        let at = |handler: Handler<'_, 'a>| {
            let param = match handler.first.and_then(|p| p.type_annotation.as_ref()) {
                Some(a) => (a.type_annotation.span(), text(a.type_annotation.span())),
                None => (handler.first.map_or(handler.name, |p| p.span), GIVEN),
            };
            let ret = match handler.returns {
                Some(a) => (a.type_annotation.span(), text(a.type_annotation.span())),
                None => (handler.name, GIVES),
            };
            (Some(param), Some(ret), Some(handler.name), handler.written)
        };
        let body = &module.program.body;
        // The local name `export { }` gives as `onMessage`, and where.
        let mut exported: Option<(&str, Span)> = None;
        for statement in body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    if let Some(handler) = handler(&export.declaration, "onMessage") {
                        return at(handler);
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        if specifier.exported.name().as_str() == "onMessage" {
                            exported =
                                Some((specifier.local.name().as_str(), specifier.exported.span()));
                        }
                    }
                }
                // What the other module writes is read there; here it is
                // what the Worker is sent and given.
                Statement::ExportFromDeclaration(export) => {
                    if let Some(specifier) = export
                        .specifiers
                        .iter()
                        .find(|s| s.exported.name().as_str() == "onMessage")
                    {
                        let span = specifier.exported.span();
                        return (Some((span, GIVEN)), Some((span, GIVES)), Some(span), None);
                    }
                }
                _ => {}
            }
        }
        let Some((local, span)) = exported else {
            return (None, None, None, None);
        };
        body.iter()
            .filter_map(|statement| statement.as_declaration())
            .find_map(|declaration| handler(declaration, local))
            .map_or(
                (Some((span, GIVEN)), Some((span, GIVES)), Some(span), None),
                at,
            )
    }

    /// Reports, in the module at `index`, what of a message of type `ty`,
    /// written at `at` (with its text), is not copied to the other thread.
    fn copied(&mut self, index: usize, ty: Ty, at: Option<(Span, &'a str)>) {
        let Some((span, written)) = at else {
            return;
        };
        let Some(path) = self.uncopied(ty, String::new(), &mut HashSet::new()) else {
            return;
        };
        let (name, what) = path;
        let message =
            format!("a worker's message is copied, and `{written}{name}` is {what}, which is not");
        self.module_found
            .push((index, Code::WorkerMessage, message, span));
    }

    /// The first part of `ty` that a message does not copy: where it is,
    /// after the type's name (`.then`), and what it is. A type in `seen`
    /// is all copied, as far as it is looked into: one may refer to itself.
    fn uncopied(
        &self,
        ty: Ty,
        at: String,
        seen: &mut HashSet<Ty>,
    ) -> Option<(String, &'static str)> {
        if !seen.insert(ty) {
            return None;
        }
        match self.arena.kind(ty) {
            Kind::Function(_) | Kind::Method(..) => Some((at, "a function")),
            Kind::Promise(_) => Some((at, "a Promise")),
            Kind::Object(_) | Kind::Type(_) => Some((at, "a QML object")),
            // Copied as Qt copies a message (worker-script.feature): a Map
            // and an ArrayBuffer come out `{}`, a typed array an object of
            // its indexes. The data goes as an array or a record.
            Kind::Map { .. } => Some((at, "a Map")),
            Kind::Web(Web::ArrayBuffer) => Some((at, "an ArrayBuffer")),
            Kind::Web(Web::Uint8Array) => Some((at, "a Uint8Array")),
            Kind::Web(_) => Some((at, "an object of the page's")),
            Kind::Module(_) | Kind::Namespace(_) | Kind::Script(_) => Some((at, "a module")),
            Kind::Global(_) => Some((at, "a global object")),
            Kind::Record(fields) => fields
                .iter()
                .find_map(|field| self.uncopied(field.ty, format!("{at}.{}", field.name), seen)),
            Kind::Indexed(indexed) => indexed
                .fields
                .iter()
                .find_map(|field| self.uncopied(field.ty, format!("{at}.{}", field.name), seen))
                .or_else(|| {
                    let keyed = [
                        (indexed.string, "string".to_string()),
                        (indexed.number, "number".to_string()),
                        (indexed.symbol, "symbol".to_string()),
                    ];
                    let patterns = indexed
                        .patterns
                        .iter()
                        .map(|(pattern, index)| (Some(*index), self.pattern_text(pattern)));
                    keyed.into_iter().chain(patterns).find_map(|(index, key)| {
                        self.uncopied(index?.value, format!("{at}[{key}]"), seen)
                    })
                }),
            Kind::Array { elem, .. } => self.uncopied(*elem, format!("{at}[number]"), seen),
            Kind::Union(parts) | Kind::Meet(parts) => parts
                .iter()
                .find_map(|part| self.uncopied(*part, at.clone(), seen)),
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

    /// A name a worker module reads that only the file's thread has
    /// (`Qt`, `fetch` and the page's classes), or the worker's own
    /// `postMessage` named as a value. None for the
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
            // The page's network and what comes with it are the file's
            // thread's (ljos_platform's web_fetch); the worker's has the
            // language's own classes only, bytes and stacks among them.
            "fetch" | "Response" | "Request" | "Headers" | "AbortController" | "AbortSignal"
            | "DOMException" => {
                self.report(
                    Code::WorkerScope,
                    format!(
                        "a worker module runs on a thread of its own, without `{name}`; fetch on the file's thread and pass what it gives in the message"
                    ),
                    span,
                );
                Some(Ty::ERROR)
            }
            // What is posted is heard by the Worker's `message`, so the
            // checker reads each post where it is called by its name; a
            // post through another name would be heard untyped.
            "postMessage" => {
                self.report(
                    Code::WorkerMessage,
                    "a worker module calls `postMessage(value)` by its name, so the Worker's `message` is typed by what it posts".to_string(),
                    span,
                );
                Some(Ty::ERROR)
            }
            _ => None,
        }
    }
}

/// A function a module declares: its first parameter, the type it says
/// it returns, and where it is named.
#[derive(Clone, Copy)]
struct Handler<'b, 'a> {
    first: Option<&'b FormalParameter<'a>>,
    returns: Option<&'b TSTypeAnnotation<'a>>,
    name: Span,
    /// Whether the function writes its return type, where only that
    /// leaves it unknown: a function declared with none has it read from
    /// its body. A `const` is typed as its value is, by the type written
    /// on it or what its function is read to return, so it is `None`.
    written: Option<bool>,
}

/// The function `name` that `declaration` declares: a function, or a
/// `const` bound to an arrow or a function expression. A `const` bound
/// to anything else is said at its name.
fn handler<'b, 'a>(declaration: &'b Declaration<'a>, name: &str) -> Option<Handler<'b, 'a>> {
    match declaration {
        Declaration::FunctionDeclaration(function) => {
            let id = function.id.as_ref()?;
            (id.name.as_str() == name).then(|| Handler {
                first: function.params.items.first(),
                returns: function.return_type.as_deref(),
                name: id.span,
                written: Some(function.return_type.is_some()),
            })
        }
        Declaration::VariableDeclaration(declaration) => {
            declaration.declarations.iter().find_map(|declarator| {
                let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                    return None;
                };
                if id.name.as_str() != name {
                    return None;
                }
                let (first, returns) = match &declarator.init {
                    // A type written on the `const` is what it is: its
                    // value's own annotations are not looked at.
                    _ if declarator.type_annotation.is_some() => (None, None),
                    Some(Expression::ArrowFunctionExpression(arrow)) => {
                        (arrow.params.items.first(), arrow.return_type.as_deref())
                    }
                    Some(Expression::FunctionExpression(function)) => (
                        function.params.items.first(),
                        function.return_type.as_deref(),
                    ),
                    _ => (None, None),
                };
                Some(Handler {
                    first,
                    returns,
                    name: id.span,
                    written: None,
                })
            })
        }
        _ => None,
    }
}
