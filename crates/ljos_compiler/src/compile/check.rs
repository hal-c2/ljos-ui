//! The checker of a file written in Ljós's own API (docs/DIALECT.md §5).
//!
//! A file that imports `Ljos.Ui` has its scripts held to the strict
//! TypeScript subset, unless it says they are still JavaScript (`pragma
//! Scripts: JavaScript`, which the compat pass and `ljos migrate` write).
//! Each rule broken is an error, said in the file's terms, with the rule's
//! name as its [`Code`].
//!
//! The checker gives every value a script makes a type ([`ty`]): literals,
//! names (a script's own locals first, then what QML's scope has), members
//! of QML objects through their prototypes, of TypeScript records, arrays
//! and the built-ins [`builtins`] lists, calls, operators, functions and
//! arrows, object, array and template literals, narrowed by `typeof`, a
//! comparison with `undefined` or a literal, and `?.`. It walks each script
//! once. What it cannot type is an error type that goes anywhere, so one
//! mistake is said once and what the checker does not know is let by.
//!
//! DECISION: a finding at the place the compiler already reported
//! something (a literal of the wrong type for its property, say) is not
//! said again.

mod builtins;
mod circular;
mod constants;
mod controller;
mod cycle;
mod duplicates;
mod expr;
mod flow;
mod interface;
mod javascript;
mod joined;
mod mcp;
mod members;
mod messages;
mod module;
mod patterns;
mod shader;
mod shadow;
mod signatures;
mod spread;
mod taken;
mod task;
mod ty;
mod web;
mod worker;

pub(super) use javascript::javascript;
pub(crate) use javascript::{JavaScript, read as read_javascript};
pub(super) use module::{Module, modules};
pub(super) use worker::{writes_worker, written_modules};

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use ljos_front::{
    Special, TypeOracle,
    names::Target,
    project::Key,
    scope::{CHANGES, alias_target, handled, is_group},
    types::{Kind as QKind, Types, component_name},
};
use ljos_ir::files::Dialect;
use ljos_syntax::{
    GetSpan, Span,
    ast::{LjosBindingValue, LjosDocument, LjosMember, LjosObject},
    js::{BindingIdentifier, Expression},
};

use oxc_ast_visit::Visit;

use super::Compiler;
use crate::{Code, Diagnostic};
use expr::Given;
use flow::{Alias as ReadOf, Fact, Frame, Paths, Writes};
use taken::Taken;
use ty::{
    Arena, Field, Index, Kind, Param, Pattern, Piece, Sig, Tuple, Ty, article, is_number_name,
    number_key, takes_text,
};

/// The module of Ljós's items. A `.qml` file that imports it is written
/// for Ljós, which is `qml-ljos-syntax`; the import makes no file one of
/// Ljós's API (docs/DIALECT.md §4.23).
pub(crate) const MODULE: &str = "Ljos.Ui";

/// The module of Ljós's API that arranges children.
pub(crate) const LAYOUT: &str = "Ljos.Layout";

/// Whether `document` says its scripts are Qt's JavaScript, not yet the
/// subset: `pragma Scripts: JavaScript`.
pub(crate) fn scripts_are_javascript(document: &LjosDocument<'_>) -> bool {
    ljos_syntax::pragma_says(document, "Scripts", "JavaScript")
}

/// Holds the scripts of a dialect file, and the modules it reaches, to
/// the checker's rules.
pub(super) fn document<'a, O: TypeOracle>(
    compiler: &mut Compiler<'_, 'a, '_, O>,
    document: &LjosDocument<'a>,
    modules: &[Module<'a>],
) {
    let (mut found, in_modules, context_reads, schemas) = {
        let mut checker = Checker::new(compiler, modules);
        checker.kept =
            super::parents::kept_children(&document.root, compiler.tree, &compiler.types);
        checker.roots(&document.root, None);
        checker.declare(&document.root, None);
        checker.tasks(&document.root, None);
        checker.workers(&document.root, None);
        // Before the functions' bodies, which read through aliases too.
        checker.aliases();
        checker.functions(&document.root, None);
        checker.object(&document.root);
        checker.read_all();
        (
            checker.found,
            checker.module_found,
            checker.context_reads,
            checker.mcp_schemas,
        )
    };
    for schema in schemas {
        compiler.give(schema.object, schema.name, schema.value, schema.span);
    }
    // The project declares these names, so they are in sight.
    for span in context_reads {
        let at = compiler.lines.map.start(span.start);
        compiler
            .diagnostics
            .retain(|d| !(d.code == Code::UnresolvedName && d.span.start == at));
    }
    compiler.modules = checked_modules(modules, in_modules);
    let map = &compiler.lines.map;
    // A rule of style is about what was written: the text a `match` was
    // lowered to is the compiler's, and a subject it repeats in each arm
    // is one place of the file.
    found.retain(|(code, _, span)| !(is_style(*code) && map.is_written(span.start)));
    // A sum's `i18n-concat` starts where its first value does, a renamed
    // member's write where the write does, and a member a spread writes
    // over, or one written twice, where the member does, which may have a
    // finding of its own; each is said.
    let at = |code: &Code, span: &Span| (map.start(span.start), beside(*code));
    found.sort_by_key(|(code, _, span)| at(code, span));
    found.dedup_by_key(|(code, _, span)| at(code, span));
    for (code, message, span) in found {
        let at = compiler.lines.map.start(span.start);
        // A name not in sight is the compiler's warning in Qt's QML; in
        // Ljós's API it has no type, or is left out of the subset, which is
        // the checker's error.
        if matches!(code, Code::TsNoAny | Code::TsForbidden) {
            compiler
                .diagnostics
                .retain(|d| !(d.code == Code::UnresolvedName && d.span.start == at));
        }
        if beside(code) == 0 && compiler.diagnostics.iter().any(|d| d.span.start == at) {
            continue;
        }
        let span = compiler.span(span);
        compiler.diagnostics.push(diagnostic(code, message, span));
    }
}

/// Which of the findings at one place `code` is: one of each number is
/// told. What is wrong with the value there is 0. A sum's `i18n-concat`
/// starts at its first value, a renamed member's write at the write, and a
/// member a spread writes over (TS2783) at the member, which may be wrong in
/// its own right too (TS2322 at the same key); a member written twice
/// (TS1117) may be both.
fn beside(code: Code) -> u8 {
    match code {
        Code::I18nConcat | Code::RenamedMember | Code::TsOverwritten => 1,
        Code::TsDuplicateMember => 2,
        _ => 0,
    }
}

/// The rules about how a script is written rather than what it does.
fn is_style(code: Code) -> bool {
    matches!(
        code,
        Code::TsNoNull | Code::TsForbidden | Code::TsNoVar | Code::TsNoCast
    )
}

/// Holds the modules a file in Qt's QML reaches to the checker's rules:
/// they are Ljós code, whichever file imports them. So is what a Worker
/// of `document` runs: its module is checked as it is from a file in the
/// dialect, and the file is told what its Workers name wrongly, as the
/// rest of the file, Qt's JavaScript, is not.
pub(super) fn modules_only<'a, O: TypeOracle>(
    compiler: &mut Compiler<'_, 'a, '_, O>,
    document: Option<&LjosDocument<'a>>,
    modules: &[Module<'a>],
) {
    let (found, in_modules) = {
        let mut checker = Checker::new(compiler, modules);
        if let Some(document) = document {
            checker.workers(&document.root, None);
        }
        checker.read_all();
        (checker.found, checker.module_found)
    };
    compiler.modules = checked_modules(modules, in_modules);
    for (code, message, span) in found {
        let span = compiler.span(span);
        compiler.diagnostics.push(diagnostic(code, message, span));
    }
}

/// What the checker finds in `modules`: each finding as it is made, at the
/// offsets of the text it read, before [`checked_modules`] says one a place.
#[cfg(test)]
pub(super) fn module_findings<'a, O: TypeOracle>(
    compiler: &mut Compiler<'_, 'a, '_, O>,
    modules: &[Module<'a>],
) -> Vec<(usize, Code, String, Span)> {
    let mut checker = Checker::new(compiler, modules);
    checker.read_all();
    checker.module_found
}

/// Where `functions` is in reading a function.
#[derive(Clone, Copy, PartialEq)]
enum Reading {
    New,
    Open,
    Read,
}

/// Puts the function `at` in `order` after those it calls that say what
/// they return only by their bodies (`after`), each once; one already
/// open is a cycle, read in the order written. The walk keeps its own
/// stack: a file may chain any number of functions.
fn read_first(at: usize, after: &[Vec<usize>], state: &mut [Reading], order: &mut Vec<usize>) {
    if state[at] != Reading::New {
        return;
    }
    state[at] = Reading::Open;
    let mut open = vec![(at, 0)];
    while let Some(top) = open.last_mut() {
        let (at, next) = *top;
        match after[at].get(next) {
            Some(&before) => {
                top.1 += 1;
                if state[before] == Reading::New {
                    state[before] = Reading::Open;
                    open.push((before, 0));
                }
            }
            None => {
                state[at] = Reading::Read;
                order.push(at);
                open.pop();
            }
        }
    }
}

/// What a function's body may call of the file's functions: each name it
/// reads bare, with where it reads it, and each member it reads off a name
/// (with where) or off `this` (`None`). Which function each is, the file's
/// scope says.
#[derive(Default)]
struct Names {
    bare: Vec<(String, u32)>,
    members: Vec<(Option<(String, u32)>, String)>,
}

impl<'a> oxc_ast_visit::Visit<'a> for Names {
    fn visit_identifier_reference(&mut self, it: &ljos_syntax::js::IdentifierReference<'a>) {
        self.bare.push((it.name.to_string(), it.span.start));
    }

    fn visit_static_member_expression(&mut self, it: &ljos_syntax::js::StaticMemberExpression<'a>) {
        let on = match &it.object {
            Expression::Identifier(id) => Some(Some((id.name.to_string(), id.span.start))),
            Expression::ThisExpression(_) => Some(None),
            _ => None,
        };
        if let Some(on) = on {
            self.members.push((on, it.property.name.to_string()));
        }
        oxc_ast_visit::walk::walk_static_member_expression(self, it);
    }
}

/// What the checker found, as a diagnostic: an error, but for what is
/// only likely wrong.
fn diagnostic(code: Code, message: String, span: ljos_ir::SourceSpan) -> Diagnostic {
    match code {
        Code::I18nConcat | Code::RenamedMember => Diagnostic::warning(code, message, span),
        _ => Diagnostic::error(code, message, span),
    }
}

/// Each module, with what was found in it at its own lines, once each.
fn checked_modules(
    modules: &[Module<'_>],
    found: Vec<(usize, Code, String, Span)>,
) -> Vec<crate::CheckedModule> {
    modules
        .iter()
        .enumerate()
        .map(|(index, module)| {
            // Found in what was read, put back where the module has it, as
            // a file's are (`document`), then what was said of it as
            // written.
            let mut here: Vec<(Code, String, Span)> = found
                .iter()
                .filter(|(at, code, _, span)| {
                    *at == index && !(is_style(*code) && module.map.is_written(span.start))
                })
                .map(|(_, code, message, span)| (*code, message.clone(), module.map.span(*span)))
                .chain(module.said.iter().cloned())
                .collect();
            here.sort_by_key(|(code, _, span)| (span.start, beside(*code)));
            here.dedup_by_key(|(code, _, span)| (span.start, beside(*code)));
            let lines = super::Lines::new(module.original);
            let diagnostics = here
                .into_iter()
                .map(|(code, message, span)| {
                    diagnostic(code, message, lines.at(module.original, span))
                })
                .collect();
            crate::CheckedModule {
                key: module.key.clone(),
                diagnostics,
            }
        })
        .collect()
}

/// An object the checker's types name: by its place in [`Checker::objs`].
#[derive(Clone, PartialEq)]
enum Obj<T> {
    /// Of a type the oracle has.
    Native(T),
    /// Of a component a file declares.
    Component(Key),
    /// The object of this file's tree, by its index.
    Instance(usize),
}

/// The string `object` binds `name` to: `Some(None)` when it is bound to
/// something other than a string written out.
fn string_binding<'a>(object: &LjosObject<'a>, name: &str) -> Option<Option<(&'a str, Span)>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(binding) if binding.name.as_simple() == Some(name) => {
            Some(match &binding.value {
                LjosBindingValue::Expression(Expression::StringLiteral(text)) => {
                    text.value.as_str().map(|written| (written, text.span))
                }
                _ => None,
            })
        }
        _ => None,
    })
}

/// What a name a script declares is bound to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Binding {
    Const,
    /// `using` or `await using`: a `const` whose value is disposed of when
    /// its block ends.
    Using,
    /// A name an `import` binds: the module's, which the importer reads
    /// and does not assign.
    Import,
    Let,
    Param,
    Function,
    /// A `let` or `const` before its declaration runs.
    Dead,
    /// A TypeScript type, `type T = …` or `interface T {}`.
    Type,
    /// A type parameter while the default of one before it, or its own, is
    /// read: there it is not declared yet.
    Later,
    /// A name an `is` binds (`x is { let y }`): the desugar declares it
    /// with `var` before the statement, and it holds a value only where
    /// the `is` was true. Its type is what the `is` gives it.
    IsBound,
}

impl Binding {
    /// Whether it is a name of types, which no value is read by.
    fn is_type(self) -> bool {
        matches!(self, Binding::Type | Binding::Later)
    }
}

#[derive(Clone, Copy, Debug)]
struct Local<'a> {
    name: &'a str,
    ty: Ty,
    binding: Binding,
    id: u32,
    /// Where it is declared, for `Writes`; 0 where that is not known.
    at: u32,
}

/// Where an optional chain may have ended: at a `?.` that met undefined.
struct Ended {
    /// How many facts there were at the first.
    facts: usize,
    /// The facts since then at each.
    ends: Vec<Vec<Fact>>,
}

/// Why what `x[key]` reads may be undefined.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Undefined {
    /// An index signature covers the key: the object may not have it.
    Key,
    /// An array's or a string's index may be past its end.
    Past,
    /// The members the key names are optional, said as "`a` is optional".
    Optional(String),
}

/// What gave undefined to a read by `x[key]`, part by part.
#[derive(Default)]
struct Reads {
    key: bool,
    past: bool,
    optional: Vec<Box<str>>,
    /// The member or the element is declared to hold undefined itself
    /// (`(number | undefined)[]`), which a write by the key may give it.
    holds: bool,
}

impl Reads {
    fn optional(&mut self, name: &str) {
        if !self.optional.iter().any(|known| &**known == name) {
            self.optional.push(name.into());
        }
    }

    /// The reason the read is told: `noUncheckedIndexedAccess`'s, where it
    /// gave undefined to any part, as without it the read would be
    /// defined there.
    fn why(self) -> Option<Undefined> {
        if self.key {
            return Some(Undefined::Key);
        }
        if self.past {
            return Some(Undefined::Past);
        }
        let names: Vec<String> = self.optional.iter().map(|n| format!("`{n}`")).collect();
        let (last, rest) = names.split_last()?;
        Some(Undefined::Optional(if rest.is_empty() {
            format!("{last} is optional")
        } else {
            format!("{} and {last} are optional", rest.join(", "))
        }))
    }
}

/// The function whose body is being walked.
#[derive(Clone)]
struct FnCtx {
    /// What it is declared, or expected, to return.
    ret: Option<Ty>,
    /// What the place it is called at wants of what it returns, which
    /// types its returns without holding them to it: a `match`'s arms.
    hint: Option<Ty>,
    returns: Vec<Ty>,
    /// The words of a return of the wrong type: a binding's block says it
    /// of its property.
    target: Option<(String, String)>,
    /// Whether it is `async`: what it returns is awaited.
    asynchronous: bool,
    /// Whether `ret` is written on the function, so that an object it
    /// returns is held to it key by key (tsc's excess property check); a
    /// return type the function only takes from where it goes is not.
    written: bool,
    /// The local a declared function is bound to: a `return` of its own
    /// call adds nothing to what it returns, as TypeScript infers it, and
    /// `recurs` says one was seen.
    own: Option<u32>,
    recurs: bool,
    /// What a generator yields, each `yield` and `yield*`; `None` for a
    /// function that is no generator.
    yields: Option<Vec<Ty>>,
    /// The literals its returns and a generator's yields write, which widen
    /// where one alone is what it yields or returns (tsc's fresh unit
    /// types): `yield 2` yields `number`, `yield 1; yield 2` yields `1 | 2`.
    fresh: Vec<Ty>,
    /// The object and array literals its returns and yields write, which
    /// another of them may take in (`joined`).
    literals: Vec<joined::Literal>,
    /// Its `return []` and `yield []` where nothing says of what, and
    /// whether each yields: tsc's `never[]`, which needs another return, or
    /// yield, to say what it is an array of. None where nothing asks that
    /// at the end of the body, so that each is said to have no type.
    empties: Option<Vec<(Span, bool)>>,
    /// Whether a generator's return type is written, or wanted where it
    /// goes, which says what `next` passes in and so what a `yield` gives.
    next_typed: bool,
    /// Whether a `return` with no value was seen: as TypeScript infers
    /// it, that adds `undefined` beside a value returned, and a function
    /// that returns none returns `void`.
    bare: bool,
    /// Whether a `return` of any kind can be come to: its end may then give
    /// the `undefined` its return type has.
    returned: bool,
    /// How a literal it returns is read: with its own strings where a
    /// generic call reads its type parameters from them (`Keep::Infer`).
    keep: Keep,
    /// Whether a `switch` in it was told of a case it leaves out, or is on
    /// a QML enum, which is not held to name every key: the end it leaves
    /// open is not told again.
    uncovered: bool,
}

/// Whether a literal keeps its own type where a type is wanted of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Keep {
    /// It is what is wanted, where that takes it.
    #[default]
    No,
    /// What `satisfies` is given: its own type, with a literal where one is
    /// wanted.
    Satisfies,
    /// What stands right of `??` or `||`, where nothing but the left says
    /// what is wanted: its own type as under `satisfies`, and it is held to
    /// nothing, as tsc only types it by the left.
    Hint,
    /// What a generic call reads its type parameters from: that too, with
    /// the literals where `unknown` stands for a type parameter.
    Infer,
}

impl Keep {
    /// How a function reads what it returns: `satisfies` says nothing of
    /// that.
    fn returned(self) -> Self {
        match self {
            Self::Infer | Self::Hint => self,
            Self::No | Self::Satisfies => Self::No,
        }
    }
}

/// What `callable` is to know of the function it walks next, which only
/// its caller sees.
#[derive(Clone, Copy, Default)]
pub(super) struct NextFn {
    /// The local a function declaration is bound to (`FnCtx::own`).
    pub(super) own: Option<u32>,
    /// Whether it is a declaration, which may be called before it.
    pub(super) declared: bool,
    /// Whether what it returns needs itself (`cycle`): TypeScript makes it
    /// `any`, as the walk does.
    pub(super) circular: bool,
    /// Whether it is a generator: its call gives the generator.
    pub(super) generator: bool,
    /// Whether it is called where it is written, in a place that wants
    /// what the call gives: TypeScript reads that as its return type, which
    /// types what a `yield` in it gives.
    pub(super) called_wanted: bool,
    /// Whether a generic call reads its type parameters from what it
    /// returns (`FnCtx::keep`).
    keep: Keep,
}

/// When a function's body runs, by where it starts in the text.
#[derive(Clone, Copy)]
enum Runs {
    /// Where it is written, as one called at once does: all that is known
    /// there holds in it, and what it finds out holds after it.
    Here,
    Later(u32),
    /// At any time, as one declared may be called before what is known
    /// where it is written.
    Declared(u32),
}

/// A function written with no return type, whose one `return` of a
/// boolean may say what it keeps of a parameter (`v is string`), as
/// TypeScript 5.5 infers a type predicate.
#[derive(Clone)]
struct Refine<'a> {
    /// The length of `fns` while its body is walked.
    depth: usize,
    /// Each parameter written as a name: its index, name, local and type.
    params: Vec<(usize, &'a str, u32, Ty)>,
    returns: usize,
    /// A `return` with no value, which returns no boolean.
    bare: bool,
    /// The guard its one return says, with the local it narrows.
    guard: Option<(ty::Guard, u32)>,
}

/// A member a QML object declares, with its type and, for a property, the
/// type as written.
#[derive(Clone)]
struct Own {
    ty: Ty,
    written: Option<String>,
    /// Whether it is a property, which `onIcon:` sets, rather than a
    /// signal or a method, which `onIcon:` never names (Qt handles `icon`).
    property: bool,
    /// Whether `undefined` resets it: a native property its table marks
    /// `reset` (a size, an anchor) is given `undefined` as well as its
    /// type. What is read from it is still its type.
    resets: bool,
    /// Whether a script reads it and never writes it: a property declared
    /// `readonly`, one a native type has no setter for, and a function.
    readonly: bool,
}

/// `property alias name: id.path` of the object `owner`.
struct Alias<'a> {
    owner: usize,
    name: &'a str,
    id: &'a str,
    /// The property path after the id, dotted; empty for an alias of the
    /// object itself.
    path: String,
    /// It is declared `readonly`, whatever it leads to.
    readonly: bool,
}

/// A call whose type parameters are being inferred: where it puts what it
/// finds, and the types wanted and given it was asked for.
type Inferring = (usize, HashSet<(Ty, Ty)>);

pub(super) struct Checker<'c, 't, 'a, 'p, O: TypeOracle> {
    c: &'c Compiler<'t, 'a, 'p, O>,
    /// The text of what is walked: the file's, or a module's.
    source: &'a str,
    /// `source`'s offsets to the text as written, which `match` and `is`
    /// were lowered from.
    map: &'c ljos_syntax::SpanMap,
    /// The text as written.
    original: &'a str,
    /// The modules the file reaches, how far each is read, and the one
    /// being walked.
    modules: &'c [Module<'a>],
    read: Vec<module::Read<'a>>,
    module: Option<usize>,
    arena: Arena,
    objs: Vec<Obj<O::Type>>,
    found: Vec<(Code, String, Span)>,
    /// What was found in the modules, by module.
    module_found: Vec<(usize, Code, String, Span)>,
    /// Where the file reads a name `context.d.ts` declares: the compiler
    /// cannot see the declaration, and says the name is not in sight.
    context_reads: Vec<Span>,
    /// Above 0, nothing is reported: a path is read again for a fact.
    quiet: u32,
    /// Whether a type read since it was cleared is `typeof` a `let` or
    /// `const` not yet bound (`Checker::bind_ahead_reading`).
    dead_query: bool,
    /// Where the value being read goes, said as tsc says it: the name
    /// declared, the target, the member's name. An optional member set
    /// to `undefined` is said there (TS2375), not at its value.
    pub(super) exact_at: Option<Span>,
    /// Whether what is elaborated is what `satisfies` is given, which is
    /// held to what it is and goes into no place (`check_satisfies`).
    pub(super) satisfying: bool,
    /// Whether the literal being elaborated is one a later spread writes
    /// over, so that its members are what the whole gives them, as tsc
    /// reads them (`elaborate_object`).
    pub(super) spread_over: bool,
    /// What `callable` is to know of the function it walks next.
    next_fn: NextFn,
    /// Where the functions of the module being read whose returns need
    /// themselves start (`cycle`).
    circular: Vec<u32>,
    /// What `report` left unsaid while `quiet`: a quiet read that adds to
    /// it found an error.
    hushed: u32,
    /// Where the `yield` about to be read starts, whose value nothing
    /// reads (`expr_unused`).
    unused_yield: Option<u32>,
    /// The generic function the last call of one was made, by the module
    /// and span of the call: what its guard narrows to is what its
    /// arguments made of it as they were read, not as reading them again
    /// would, after what they assign.
    generic_call: Option<(Option<usize>, Span, Ty)>,
    locals: Vec<Local<'a>>,
    next_local: u32,
    /// The `let`s and `const`s declared with no written type, by id:
    /// TypeScript narrows by an assertion only through names that have one
    /// (TS2775).
    inferred: Vec<u32>,
    paths: Paths<'a>,
    facts: Vec<Fact>,
    /// The facts below it were found outside the function being walked:
    /// only those of a name nothing assigns from there on hold inside it.
    floor: usize,
    /// The facts below it were found outside a function declared, which may
    /// be called before them: none holds inside it.
    hoisted: usize,
    /// Where the function being walked starts in the text.
    inside: u32,
    /// What the function, or the module, being walked assigns.
    writes: Option<Writes<'a>>,
    /// What a jump may go to the end of, outermost first.
    frames: Vec<Frame<'a>>,
    /// The labels of the statement walked next.
    labels: Vec<&'a str>,
    /// How many loops are being walked only for what they leave known.
    laps: u32,
    /// Above 0 in code that is never come to, whose jumps say nothing.
    dead: u32,
    /// Whether the function walked next is called where it is written.
    inline: bool,
    /// The objects untyped `const`s were read of, by the `const`'s id.
    read_of: HashMap<u32, ReadOf<'a>>,
    /// What an untyped `const` of a condition says where it is true, and
    /// where it is false.
    implied: HashMap<u32, (Vec<Fact>, Vec<Fact>)>,
    /// Where the parameters of the function being walked start in
    /// `locals`, until its body's statements are walked: what an `is` in
    /// that block declares may not be one of them.
    params: Option<usize>,
    /// The facts assignments made, for what a `try` may have run of them.
    assigned: Vec<Fact>,
    fns: Vec<FnCtx>,
    /// The functions being walked that may infer a type predicate.
    refines: Vec<Refine<'a>>,
    /// The locals written while one is: a parameter that is written is
    /// not one a predicate says anything of.
    written_locals: Vec<u32>,
    /// The spans of the `satisfies` (and casts) read within the one being
    /// read: what one of them finds is its own, and leaves the type the
    /// outer one checks.
    levels: Vec<Span>,
    /// How many `satisfies` are being read, within which a level is kept.
    level_reads: u32,
    own: HashMap<(usize, &'a str), Own>,
    /// The file's `property alias`es, typed once every member they may
    /// name is declared.
    aliases: Vec<Alias<'a>>,
    /// The aliases of other components being followed, by component and
    /// name.
    following: Vec<(Key, String)>,
    /// The types `declare_states` gave the file's `state`s.
    states: Vec<Ty>,
    /// The element read by `x[key]` last, and why what it gives may be
    /// undefined.
    indexed: Option<(Span, Undefined)>,
    /// The name a `match` or `is` pattern is, being typed: one not in
    /// scope there was likely meant to bind the value.
    pattern_name: Option<Span>,
    /// What is wanted of the `match` whose arrow is checked next.
    arm_want: Option<Ty>,
    /// What is wanted of the call checked next: what a `Promise.resolve`
    /// is written for says what it gives a promise of, as tsc infers it.
    call_want: Option<Ty>,
    /// Where the function expression starts that a call with a wanted type
    /// calls where it is written (`NextFn::called_wanted`).
    called_wanted: Option<u32>,
    /// The QML object whose scope a script runs in: `this`.
    this: Option<usize>,
    /// The objects that are the roots of the file's components, with the
    /// component each is: the file's own type, or an inline one's.
    roots: HashMap<usize, Key>,
    /// Above 0, a script is in a `function` of its own, where `this` is
    /// whatever calls it.
    nested: u32,
    /// The `const`s without a written type whose value has literals
    /// written there, with those literals' types: a variable given one
    /// widens them, as given the literals.
    fresh: Vec<(u32, Ty)>,
    /// The file's Tasks whose `run` is typed, by object.
    tasks_typed: HashMap<usize, task::TaskSig>,
    /// The schemas written from the types of the file's `McpTool`s.
    mcp_schemas: Vec<mcp::Written>,
    /// The file's Workers typed from their modules, by object.
    workers_typed: HashMap<usize, worker::Contract<'a>>,
    /// The components used here that are built on a Worker, typed from
    /// the module their own file binds on it, or None where it is not
    /// read.
    component_workers: HashMap<Key, Option<worker::Contract<'a>>>,
    /// What each worker module posts with its global `postMessage`, by
    /// module: the type, and where it is written, with its text.
    posted: HashMap<usize, Vec<(Ty, worker::Written<'a>)>>,
    /// The sums `+` reads as part of a sum around them.
    summed: Vec<Span>,
    /// The locals a module's `import { t } from "@ljos/core"` binds: the
    /// message macros the module has, as the runtime gives them only so.
    core_macros: Vec<u32>,
    /// Above 0, the walk is in a `ListElement`, whose `qsTr` stays Qt's
    /// with its `ListModel` (docs/DIALECT.md §4.13).
    listed: u32,
    /// The objects written straight inside an item that keeps its
    /// children, with that item: what a script reads as their `parent`.
    kept: HashMap<usize, usize>,
    /// The object types `meets` compared a value with in the check being
    /// made, and the functions `fits` compared by their signatures, with
    /// the verdict: one met again further down, as an object type naming
    /// another twice meets it, or a function taking two of another, is
    /// compared once.
    met: HashMap<(Ty, Ty), bool>,
    /// Set by `satisfies` for the literal it is given, and passed by an
    /// object or array literal to its own values: an empty array there is
    /// its own `never[]`, whatever it is to satisfy, as TypeScript types it.
    /// `expr_of` takes it, so nothing further down sees it. A literal a
    /// generic call reads its type parameters from is read so too.
    own_literal: Keep,
    /// Where each array starts that is written in the value a pattern takes
    /// apart, and that an array's pattern does (`taken_apart`).
    apart: Vec<u32>,
    /// The type of lib's a type name just read is, where the checker has no
    /// type for it and lets it by (`builtins::LET_BY`).
    let_by: Option<&'static str>,
    /// The literal read next is one `as const` keeps as it is written: a
    /// template there is of the strings it can make.
    const_literal: bool,
    /// Where the parameters start of the function whose returned literals
    /// are kept as they are written, for the call it is given to to widen
    /// or not (`group_by`, `iterator_map`).
    keeps_returned: Option<u32>,
    /// The literals that function writes in what it returns, which that
    /// call takes: those of a type it was given never widen.
    returned_fresh: Vec<Ty>,
    /// How many arrays `satisfies` was given were read as tsc's tuples
    /// (`array_as_object`), which keep their own array type: `satisfies`
    /// reads its value again for its check where one was
    /// (`tuples_as_objects`).
    tuples_read: u32,
    /// Set while `satisfies` reads its value again for its check: an array
    /// read as a tuple is the object type it fits (`[1]` given `{ 0:
    /// number }`), as where it is assigned, and not the array it keeps,
    /// which no other array of its type is (`[[1], xs]`).
    tuples_as_objects: bool,
    /// What `takes_in` settled for two functions, object types or arrays
    /// with no type parameter standing for anything: one taking three of
    /// another, nested, would otherwise be compared three times at each
    /// level (`(a: F, b: F, c: F) => void`).
    taken: RefCell<Taken>,
    /// What `infer` was given for each type wanted, for each call under
    /// way, told by where it puts what it finds.
    inferring: RefCell<Vec<Inferring>>,
    /// What each `const` given a string or a number is worth, by local.
    constants: HashMap<u32, constants::Constant>,
    /// The members of object literals a spread after them always writes
    /// again, by the module and where the key starts: that is all
    /// TypeScript says of one (`excess_object`).
    overwritten: HashSet<(Option<usize>, u32)>,
    /// The object literals that spread a type parameter's value in each
    /// object type they make, by the module and where they start: TypeScript
    /// does not hold one to the names of the type wanted (`excess_object`).
    open: HashSet<(Option<usize>, u32)>,
    /// What each object and array literal was last read as, by the module
    /// and where it starts, for what joins it with another value (`joined`).
    literal_types: HashMap<(Option<usize>, u32), Ty>,
    /// Where the optional chain being read may have ended.
    ended: Option<Ended>,
}

impl<'c, 't, 'a, 'p, O: TypeOracle> Checker<'c, 't, 'a, 'p, O> {
    fn new(c: &'c Compiler<'t, 'a, 'p, O>, modules: &'c [Module<'a>]) -> Self {
        Self {
            c,
            source: c.source,
            map: &c.lines.map,
            original: c.original,
            modules,
            read: modules.iter().map(|_| module::Read::Not).collect(),
            module: None,
            arena: Arena::new(),
            objs: Vec::new(),
            found: Vec::new(),
            module_found: Vec::new(),
            context_reads: Vec::new(),
            quiet: 0,
            dead_query: false,
            exact_at: None,
            satisfying: false,
            spread_over: false,
            next_fn: NextFn::default(),
            circular: Vec::new(),
            hushed: 0,
            unused_yield: None,
            generic_call: None,
            locals: Vec::new(),
            next_local: 0,
            inferred: Vec::new(),
            paths: Paths::default(),
            facts: Vec::new(),
            floor: 0,
            hoisted: 0,
            inside: 0,
            writes: None,
            frames: Vec::new(),
            labels: Vec::new(),
            laps: 0,
            dead: 0,
            inline: false,
            read_of: HashMap::new(),
            implied: HashMap::new(),
            params: None,
            assigned: Vec::new(),
            fns: Vec::new(),
            refines: Vec::new(),
            written_locals: Vec::new(),
            levels: Vec::new(),
            level_reads: 0,
            own: HashMap::new(),
            aliases: Vec::new(),
            following: Vec::new(),
            states: Vec::new(),
            indexed: None,
            pattern_name: None,
            arm_want: None,
            call_want: None,
            called_wanted: None,
            this: None,
            roots: HashMap::new(),
            nested: 0,
            fresh: Vec::new(),
            tasks_typed: HashMap::new(),
            mcp_schemas: Vec::new(),
            workers_typed: HashMap::new(),
            component_workers: HashMap::new(),
            posted: HashMap::new(),
            summed: Vec::new(),
            core_macros: Vec::new(),
            listed: 0,
            kept: HashMap::new(),
            met: HashMap::new(),
            own_literal: Keep::No,
            apart: Vec::new(),
            let_by: None,
            const_literal: false,
            keeps_returned: None,
            returned_fresh: Vec::new(),
            tuples_read: 0,
            tuples_as_objects: false,
            taken: RefCell::default(),
            inferring: RefCell::default(),
            constants: HashMap::new(),
            overwritten: HashSet::new(),
            open: HashSet::new(),
            literal_types: HashMap::new(),
            ended: None,
        }
    }

    /// How many findings have been reported so far.
    fn reported(&self) -> usize {
        self.found.len() + self.module_found.len()
    }

    fn report(&mut self, code: Code, message: String, span: Span) {
        if self.quiet > 0 {
            self.hushed = self.hushed.wrapping_add(1);
            return;
        }
        match self.module {
            Some(index) => self.module_found.push((index, code, message, span)),
            None => self.found.push((code, message, span)),
        }
    }

    /// Reads each module the file reaches that its scripts did not.
    fn read_all(&mut self) {
        let modules = self.modules;
        for module in modules {
            self.module_at(&module.key);
        }
    }

    fn text(&self, span: Span) -> &'a str {
        &self.source[span.start as usize..span.end as usize]
    }

    /// Whether the desugar wrote what is at `at`, rather than copied it
    /// from the text as written.
    fn desugared(&self, at: u32) -> bool {
        self.map.is_written(at)
    }

    /// What `span` stands for in the text as written.
    fn as_written(&self, span: Span) -> &'a str {
        let span = self.map.span(span);
        &self.original[span.start as usize..span.end as usize]
    }

    // Objects.

    fn obj(&mut self, obj: Obj<O::Type>) -> u32 {
        if let Some(at) = self.objs.iter().position(|known| *known == obj) {
            return at as u32;
        }
        self.objs.push(obj);
        (self.objs.len() - 1) as u32
    }

    fn of_kind(&mut self, kind: &QKind<O::Type>) -> u32 {
        match kind {
            QKind::Builtin(ty) => self.obj(Obj::Native(*ty)),
            QKind::Component(key) => self.obj(Obj::Component(key.clone())),
        }
    }

    fn object_ty(&mut self, kind: &QKind<O::Type>) -> Ty {
        let o = self.of_kind(kind);
        self.arena.intern(Kind::Object(o))
    }

    /// `ty`, or `undefined` too where it is the type of an object property
    /// the `.ljos` file `file` declares with no value and does not require:
    /// such a property holds no object until one is given it, and reads
    /// `undefined` (Ljós's API has no `null`). A value type (`font`,
    /// `point`) always holds one, and so does a `.qml` file's, which is
    /// Qt's `null` instead.
    fn unset(&mut self, ty: Ty, file: &str, has_value: bool, required: bool) -> Ty {
        if has_value || required || self.c.project.dialect(file) != Dialect::Ljos {
            return ty;
        }
        if self.holds_an_object(ty) {
            self.arena.or(ty, Ty::UNDEFINED)
        } else {
            ty
        }
    }

    /// Whether `ty` is an object type that holds a reference, which may
    /// be none: not a value type (`font`, `point`), which always holds one.
    fn holds_an_object(&self, ty: Ty) -> bool {
        let Kind::Object(o) = *self.arena.kind(ty) else {
            return false;
        };
        match &self.objs[o as usize] {
            Obj::Native(native) => !self.c.types.oracle.is_value(*native),
            Obj::Component(_) | Obj::Instance(_) => true,
        }
    }

    /// The enum a native type of the name is, where it only holds enums,
    /// one of its own name (`ColorScheme`, `MotionPreference`:
    /// docs/DIALECT.md §4.3.1), so `scheme: ColorScheme` takes
    /// `ColorScheme.Dark` and what `App.hints.colorScheme` holds. A type a
    /// file may make stays itself: `f: Flow` is the item, though it has an
    /// enum `Flow`. The enum is the type's own name, however the file wrote
    /// it (`Ui.ColorScheme` under `import Ljos.Ui as Ui`).
    fn own_enum(&mut self, kind: &QKind<O::Type>) -> Option<Ty> {
        let QKind::Builtin(ty) = kind else {
            return None;
        };
        let oracle = self.c.types.oracle;
        let name = oracle.name(*ty);
        if oracle.is_creatable(*ty) || !oracle.has_enum(*ty, name) {
            return None;
        }
        let object = self.obj(Obj::Native(*ty));
        Some(self.arena.intern(Kind::Enum {
            object,
            name: name.into(),
        }))
    }

    fn obj_name(&self, o: u32) -> String {
        match &self.objs[o as usize] {
            Obj::Native(ty) => self.c.types.oracle.name(*ty).to_string(),
            Obj::Component(key) => key
                .inline
                .clone()
                .unwrap_or_else(|| component_name(&key.file).to_string()),
            Obj::Instance(index) => self.c.tree.objects[*index].name.clone(),
        }
    }

    fn word(&self, ty: Ty) -> String {
        self.arena.word(ty, &|o| self.obj_name(o))
    }

    /// The type of the object `o` is, as the front end names it.
    fn kind_of(&self, o: u32) -> Option<QKind<O::Type>> {
        match &self.objs[o as usize] {
            Obj::Native(ty) => Some(QKind::Builtin(*ty)),
            Obj::Component(key) => Some(QKind::Component(key.clone())),
            Obj::Instance(index) => self.c.tree.objects[*index].kind.clone(),
        }
    }

    /// Notes the objects `object` and what is in it are the roots of: the
    /// file's own component (`inline` None at the file's root), and each
    /// inline `component` written in it.
    fn roots(&mut self, object: &LjosObject<'a>, inline: Option<&str>) {
        if let Some(index) = self.c.tree.index_of(object) {
            let key = Key {
                file: self.c.key.to_string(),
                inline: inline.map(str::to_string),
            };
            self.roots.entry(index).or_insert(key);
        }
        self.inline_roots(object);
    }

    /// Goes where `declare` and the front end's shapes go: into the
    /// objects of a binding or a property too, or an inline component
    /// written in one would be declared and have no root.
    fn inline_roots(&mut self, object: &LjosObject<'a>) {
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.inline_roots(child),
                LjosMember::Binding(binding) => self.inline_roots_in(&binding.value),
                LjosMember::Property(declaration) => {
                    if let Some(value) = &declaration.value {
                        self.inline_roots_in(value);
                    }
                }
                LjosMember::InlineComponent(c) => self.roots(&c.object, Some(c.name.name.as_str())),
                _ => {}
            }
        }
    }

    fn inline_roots_in(&mut self, value: &LjosBindingValue<'a>) {
        match value {
            LjosBindingValue::Object(child) => self.inline_roots(child),
            LjosBindingValue::Objects(children) => {
                for child in children {
                    self.inline_roots(child);
                }
            }
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
        }
    }

    /// The types of the front end the object is one of: itself, what it is
    /// built on, and so on to the end of its prototypes. The root of a
    /// component is one of the component too, so `MyMenu.qml` can hand its
    /// root to a `property MyMenu` (a submenu's parent, a tree's node).
    fn chain(&self, o: u32) -> Vec<Obj<O::Type>> {
        let mut chain = vec![self.objs[o as usize].clone()];
        if let Obj::Instance(index) = &self.objs[o as usize]
            && let Some(key) = self.roots.get(index)
            && self.c.project.front.shape(key).is_some()
        {
            chain.push(Obj::Component(key.clone()));
        }
        let mut kind = self.kind_of(o);
        for _ in 0..64 {
            match kind.take() {
                Some(QKind::Component(key)) => {
                    chain.push(Obj::Component(key.clone()));
                    let Some(shape) = self.c.project.front.shape(&key) else {
                        break;
                    };
                    let types =
                        Types::new(&self.c.project.front, &self.c.project.oracle, &key.file);
                    let parts: Vec<&str> = shape.root.iter().map(String::as_str).collect();
                    kind = types.find(&parts).map(|found| found.kind);
                }
                Some(QKind::Builtin(mut ty)) => {
                    chain.push(Obj::Native(ty));
                    for _ in 0..64 {
                        let Some(next) = self.c.types.oracle.prototype(ty) else {
                            break;
                        };
                        chain.push(Obj::Native(next));
                        ty = next;
                    }
                    break;
                }
                None => break,
            }
        }
        chain
    }

    // Members.

    /// The type of a QML type written as text (`real`, `list<Item>`,
    /// `QtQml.real`, `Button`), as the file `types` reads names.
    fn written(&mut self, written: &str, is_list: bool, types: &Types<'_, O>) -> Ty {
        if let Some(inner) = written
            .strip_prefix("list<")
            .and_then(|rest| rest.strip_suffix('>'))
        {
            let elem = self.written(inner, false, types);
            return self.arena.array(elem, true);
        }
        let elem = self.written_one(written, types);
        if is_list {
            self.arena.array(elem, true)
        } else {
            elem
        }
    }

    fn written_one(&mut self, written: &str, types: &Types<'_, O>) -> Ty {
        if let Some(ty) = primitive(plain(written)) {
            return ty;
        }
        // What a file imports by name goes before a type its prelude has: a
        // module's `Row` before Ljos.Layout's.
        if let Some((key, name)) = types.script_type(written) {
            return self.script_type(&key, &name);
        }
        let parts: Vec<&str> = written.split('.').collect();
        if let Some(found) = types.find(&parts) {
            return self
                .own_enum(&found.kind)
                .unwrap_or_else(|| self.object_ty(&found.kind));
        }
        // A value type the file's imports do not name: `font`, `point`.
        let oracle = self.c.types.oracle;
        let name = plain(written);
        for module in ["QtQuick", "QtQml"] {
            if let Some(ty) = oracle.module_type(module, name) {
                return self.object_ty(&QKind::Builtin(ty));
            }
        }
        Ty::ERROR
    }

    /// A type a native member is written with, as the module that declares
    /// the member names it: a file's own `component Item` does not make
    /// `nextItemInFocusChain` give one. A name no such module has is a class
    /// of the table (`QtQuick.TextLine`, Qt's `QQuickDragEvent`), else it is
    /// looked up as the file would.
    fn native_written(&mut self, written: &str, from: O::Type, types: &Types<'_, O>) -> Ty {
        if let Some(inner) = written
            .strip_prefix("list<")
            .and_then(|rest| rest.strip_suffix('>'))
        {
            let elem = self.native_written(inner, from, types);
            return self.arena.array(elem, true);
        }
        // A method that answers later gives a promise of what it answers
        // (`Packages.install`), which a script chains `then` on.
        if let Some(inner) = written
            .strip_prefix("Promise<")
            .and_then(|rest| rest.strip_suffix('>'))
        {
            let value = self.native_written(inner, from, types);
            return self.arena.intern(Kind::Promise(value));
        }
        if let Some(ty) = primitive(plain(written)) {
            return ty;
        }
        let oracle = self.c.types.oracle;
        if !written.contains('.') {
            let home = oracle.module(from);
            let modules = home.iter().map(String::as_str).chain(["QtQuick", "QtQml"]);
            for module in modules {
                if let Some(ty) = oracle.module_type(module, written) {
                    return self.object_ty(&QKind::Builtin(ty));
                }
            }
        }
        // After the names: `QtObject` is also Qt's class of the `Qt`
        // singleton. A class with no QML name (`QModelIndex`) stays unknown:
        // Qt describes little of what a script may read of one.
        if let Some(ty) = oracle
            .type_of_class(written)
            .filter(|&ty| oracle.name(ty) != written)
        {
            let ty = self.qml_value(ty);
            return self.object_ty(&QKind::Builtin(ty));
        }
        self.written(written, false, types)
    }

    /// Reports the type the file writes at `span`, unless something it
    /// imports names it or it is a value type (`font`, `point`) that every
    /// file may write. A type the file is only handed, a signal's argument,
    /// is not the file's to name, and goes through [`written`](Self::written)
    /// alone.
    fn check_written(&mut self, written: &str, types: &Types<'_, O>, span: Span) {
        let one = written
            .strip_prefix("list<")
            .and_then(|rest| rest.strip_suffix('>'))
            .unwrap_or(written);
        // A dotted name is a namespace's or an enum's (`Text.HAlignment`),
        // which this does not judge.
        let name = plain(one);
        if one.contains('.')
            || primitive(name).is_some()
            || matches!(name, "var" | "variant" | "date" | "alias")
        {
            return;
        }
        if types.find(&[one]).is_some() {
            return;
        }
        let oracle = self.c.types.oracle;
        let is_value = ["QtQuick", "QtQml"]
            .iter()
            .filter_map(|module| oracle.module_type(module, name))
            .any(|ty| oracle.is_value(ty));
        if !is_value {
            self.report(Code::UnknownType, types.unknown_type(&[one]), span);
        }
    }

    /// What `name` is on the object `index` of the file's tree.
    fn instance_member(&mut self, index: usize, name: &str) -> Option<Own> {
        if let Some(own) = self.own.get(&(index, name)) {
            return Some(own.clone());
        }
        if let Some(property) = name.strip_suffix("Changed")
            && self
                .own
                .get(&(index, property))
                .is_some_and(|own| own.property)
        {
            let ty = self.signal_ty(Vec::new());
            return Some(Own {
                ty,
                written: None,
                property: false,
                resets: false,
                readonly: false,
            });
        }
        let kind = self.c.tree.objects[index].kind.clone()?;
        self.kind_member(&kind, name)
    }

    /// Gives each `property alias` of the file its target's type, now that
    /// every member is declared. An alias may name another alias, so the
    /// round goes again while one changes; there are no more rounds than
    /// aliases, as a chain is no longer than they are.
    fn aliases(&mut self) {
        let aliases = std::mem::take(&mut self.aliases);
        for _ in 0..aliases.len() {
            let mut changed = false;
            for alias in &aliases {
                let Some(mut own) = self.alias_own(alias) else {
                    continue;
                };
                own.readonly |= alias.readonly;
                let key = (alias.owner, alias.name);
                if self.own.get(&key).is_none_or(|was| {
                    was.ty != own.ty || was.written != own.written || was.readonly != own.readonly
                }) {
                    self.own.insert(key, own);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.aliases = aliases;
    }

    /// What `alias` is: the object its id names in sight of its owner, or
    /// that object's member along its path. None where either is not found,
    /// which leaves it let by.
    fn alias_own(&mut self, alias: &Alias<'a>) -> Option<Own> {
        let tree = self.c.tree;
        let mut context = Some(tree.objects[alias.owner].context);
        let target = loop {
            let at = context?;
            if let Some(target) = tree.id_in(at, alias.id) {
                break target;
            }
            context = tree.contexts[at].outer;
        };
        let o = self.obj(Obj::Instance(target));
        let ty = self.arena.intern(Kind::Object(o));
        self.member_along(
            Own {
                ty,
                written: None,
                property: true,
                resets: false,
                readonly: false,
            },
            alias.path.split('.').filter(|name| !name.is_empty()),
        )
    }

    /// The member reached from `own` along `path`, as an alias names it: a
    /// property, whatever it is on its own object.
    fn member_along<'n>(
        &mut self,
        mut own: Own,
        path: impl IntoIterator<Item = &'n str>,
    ) -> Option<Own> {
        for name in path {
            let Kind::Object(o) = *self.arena.kind(own.ty) else {
                return None;
            };
            own = self.object_member(o, name)?;
        }
        Some(Own {
            property: true,
            ..own
        })
    }

    /// What a script reads as `name` of the object `index`: its member,
    /// and for `parent` the item the file writes it in, where that one keeps
    /// its children. What a script writes there is still any Item.
    fn read_instance(&mut self, index: usize, name: &str) -> Option<Own> {
        if name == "parent"
            && !self.own.contains_key(&(index, name))
            && let Some(&parent) = self.kept.get(&index)
        {
            let own = self.instance_member(index, name)?;
            let o = self.obj(Obj::Instance(parent));
            let ty = self.arena.intern(Kind::Object(o));
            return Some(Own { ty, ..own });
        }
        self.instance_member(index, name)
    }

    /// What a script reads as `name` on the object `o`.
    fn read_member(&mut self, o: u32, name: &str) -> Option<Own> {
        match self.objs[o as usize] {
            Obj::Instance(index) => self.read_instance(index, name),
            _ => self.object_member(o, name),
        }
    }

    fn signal_ty(&mut self, params: Vec<Param>) -> Ty {
        self.arena.function(Sig {
            generics: Box::new([]),
            params: params.into_boxed_slice(),
            rest: None,
            ret: Ty::VOID,
            guard: None,
        })
    }

    /// A function the checker knows nothing of: it takes anything.
    /// A method the type table names without types: TYPES.md has it take
    /// and give `unknown`.
    fn loose(&mut self) -> Ty {
        self.arena.function(Sig {
            generics: Box::new([]),
            params: Box::new([]),
            rest: Some(Ty::UNKNOWN),
            ret: Ty::UNKNOWN,
            guard: None,
        })
    }

    /// What `name` is on an object of the type `kind`.
    fn kind_member(&mut self, kind: &QKind<O::Type>, name: &str) -> Option<Own> {
        let mut kind = kind.clone();
        for _ in 0..64 {
            match kind {
                QKind::Builtin(ty) => return self.native_member(ty, name),
                QKind::Component(key) => {
                    let front = &self.c.project.front;
                    let shape = front.shape(&key)?;
                    let types = Types::new(front, &self.c.project.oracle, &key.file);
                    if let Some(declaration) = shape.properties.get(name) {
                        if declaration.is_alias() {
                            // The type of the object it names, as its file
                            // writes it, and the property along the path;
                            // let by where either is not found. A property
                            // that object declares itself is its own type.
                            let let_by = Own {
                                ty: Ty::ERROR,
                                written: None,
                                property: true,
                                resets: false,
                                readonly: declaration.is_readonly,
                            };
                            let Some((held, path)) = types.alias(shape, declaration) else {
                                return Some(let_by);
                            };
                            let parts: Vec<&str> = held.typed.iter().map(String::as_str).collect();
                            let Some(target) = types.find(&parts).map(|found| found.kind) else {
                                return Some(let_by);
                            };
                            let through = path
                                .first()
                                .and_then(|first| held.properties.get(first))
                                .filter(|through| !through.is_alias());
                            // An alias that reaches itself (`alias x:
                            // root.x`) is let by, not followed for ever.
                            let this = (key.clone(), name.to_owned());
                            if self.following.contains(&this) {
                                return Some(let_by);
                            }
                            self.following.push(this);
                            let (ty, path) = match through {
                                Some(through) => (
                                    self.written(&through.type_name, through.is_list, &types),
                                    &path[1..],
                                ),
                                None => (self.object_ty(&target), path),
                            };
                            let own = Own {
                                ty,
                                readonly: through.is_some_and(|through| through.is_readonly),
                                ..let_by.clone()
                            };
                            let own = self.member_along(own, path.iter().map(String::as_str));
                            self.following.pop();
                            // An alias declared `readonly` is, whatever it
                            // leads to, and one of a readonly property is
                            // too.
                            return Some(own.map_or(let_by, |own| Own {
                                readonly: own.readonly || declaration.is_readonly,
                                ..own
                            }));
                        }
                        let ty = self.written(&declaration.type_name, declaration.is_list, &types);
                        let ty = self.unset(
                            ty,
                            &key.file,
                            declaration.has_value,
                            shape.required.iter().any(|required| required == name),
                        );
                        let written =
                            super::declared_name(&declaration.type_name, declaration.is_list);
                        return Some(Own {
                            ty,
                            written: Some(written),
                            property: true,
                            resets: false,
                            readonly: declaration.is_readonly,
                        });
                    }
                    if let Some(params) = shape.signals.get(name) {
                        // One written without a type is told in its file.
                        let params = params
                            .iter()
                            .map(|p| {
                                param(&p.name, self.declared(&p.written, Ty::ERROR, &[], &types))
                            })
                            .collect();
                        let ty = self.signal_ty(params);
                        return Some(Own {
                            ty,
                            written: None,
                            property: false,
                            resets: false,
                            readonly: false,
                        });
                    }
                    if let Some(function) = shape.functions.get(name) {
                        let ty = if function.is_typed() {
                            self.component_function(function, &types)
                        } else {
                            self.loose()
                        };
                        return Some(Own {
                            ty,
                            written: None,
                            property: false,
                            resets: false,
                            readonly: true,
                        });
                    }
                    if let Some(property) = name.strip_suffix("Changed")
                        && shape.properties.contains_key(property)
                    {
                        let ty = self.signal_ty(Vec::new());
                        return Some(Own {
                            ty,
                            written: None,
                            property: false,
                            resets: false,
                            readonly: false,
                        });
                    }
                    if let Some(ty) = self.component_worker_member(&key, name) {
                        return Some(Own {
                            ty,
                            written: None,
                            property: false,
                            resets: false,
                            readonly: false,
                        });
                    }
                    let parts: Vec<&str> = shape.root.iter().map(String::as_str).collect();
                    kind = types.find(&parts)?.kind;
                }
            }
        }
        None
    }

    /// A typed function another component declares, its types read in
    /// the words of the file it is in, as a call in that file reads them.
    ///
    /// Each type parameter it declares is one in it, made as one written in
    /// the calling file is, so a call says what its arguments make of it
    /// and is held to what it `extends`.
    ///
    /// DECISION: a type the summary does not carry (a union, a record, a
    /// type with type arguments) is let by, as an `extends` or as a
    /// parameter: it is written, so the function is typed, and only the
    /// file it is in knows it.
    fn component_function(
        &mut self,
        function: &ljos_front::project::FunctionShape,
        types: &Types<'_, O>,
    ) -> Ty {
        let index = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        let standing: Vec<(&str, Ty)> = function
            .generics
            .iter()
            .enumerate()
            .map(|(at, g)| {
                (
                    g.name.as_str(),
                    self.arena.param(&g.name, index(at), Ty::UNKNOWN),
                )
            })
            .collect();
        let written: Vec<Ty> = function
            .generics
            .iter()
            .map(|g| self.declared(&g.constraint, Ty::UNKNOWN, &standing, types))
            .collect();
        let names: Vec<&str> = standing.iter().map(|&(name, _)| name).collect();
        let standing_tys: Vec<Ty> = standing.iter().map(|&(_, ty)| ty).collect();
        let made = self.made_generics(&names, &standing_tys, &written);
        let generics: Vec<(&str, Ty)> = names.iter().copied().zip(made.iter().copied()).collect();
        let params = function
            .params
            .iter()
            .map(|p| {
                let ty = self.declared(&p.written, Ty::ERROR, &generics, types);
                Param {
                    name: p.name.as_str().into(),
                    ty: if p.optional {
                        self.arena.or(ty, Ty::UNDEFINED)
                    } else {
                        ty
                    },
                    optional: p.optional,
                    written: None,
                }
            })
            .collect::<Vec<_>>();
        // What gives no type written gives `unknown`, as a method the type
        // table names without one does (TYPES.md).
        let ret = self.declared(&function.returns, Ty::UNKNOWN, &generics, types);
        // A rest is written as the array it collects; a call is checked
        // against what each of its elements is.
        let rest = function.rest.as_ref().map(|written| {
            let ty = self.declared(written, Ty::ERROR, &generics, types);
            match *self.arena.kind(ty) {
                Kind::Array { elem, .. } => elem,
                _ => Ty::ERROR,
            }
        });
        self.arena.function(Sig {
            generics: made.into_boxed_slice(),
            params: params.into_boxed_slice(),
            rest,
            ret,
            guard: None,
        })
    }

    /// The type `written` names in the file of `types`, where a name among
    /// `generics` is that type parameter; `missing` where nothing is written.
    fn declared(
        &mut self,
        written: &ljos_front::project::Written,
        missing: Ty,
        generics: &[(&str, Ty)],
        types: &Types<'_, O>,
    ) -> Ty {
        use ljos_front::project::Written;
        match written {
            Written::Missing => missing,
            Written::Other => Ty::ERROR,
            Written::Name(name) => self.named(name, generics, types),
        }
    }

    fn named(&mut self, name: &str, generics: &[(&str, Ty)], types: &Types<'_, O>) -> Ty {
        if let Some(elem) = name.strip_suffix("[]") {
            let elem = self.named(elem, generics, types);
            return self.arena.array(elem, false);
        }
        // The function's own type parameter, before the type the file has
        // of that name.
        if let Some(&(_, ty)) = generics.iter().find(|&&(generic, _)| generic == name) {
            return ty;
        }
        // `Text.HAlignment`: an enum the type declares, as `annot` reads it in
        // the declaring file. That one reads a script's type first, whose
        // name may be the same: `import * as Text from "./rows.ts"`.
        if let Some((left, right)) = name.split_once('.')
            && !right.contains('.')
            && types.script_type(name).is_none()
            && let Some(found) = types.find(&[left])
            && types.declared_enum(&found.kind, right) == Some(true)
        {
            let object = self.of_kind(&found.kind);
            return self.arena.intern(Kind::Enum {
                object,
                name: right.into(),
            });
        }
        match name {
            "void" => Ty::VOID,
            "undefined" => Ty::UNDEFINED,
            "never" => Ty::NEVER,
            _ => self.written(name, false, types),
        }
    }

    /// What `name` is on an object of the type the oracle has.
    /// The type table gives an Item's `parent` as a QtObject, the type of
    /// the object it is owned by; what a script reads there is the visual
    /// parent, an Item.
    ///
    /// DECISION: an Item's `parent` is an Item, as Qt documents it.
    fn item_parent(&self, ty: O::Type, name: &str) -> Option<O::Type> {
        if name != "parent" {
            return None;
        }
        let oracle = self.c.types.oracle;
        let item = oracle.module_type("QtQuick", "Item")?;
        let mut at = Some(ty);
        for _ in 0..64 {
            let here = at?;
            if here == item {
                return Some(item);
            }
            at = oracle.prototype(here);
        }
        None
    }

    /// Whether `value` is `Locale` or a type it is built on.
    fn is_locale(&self, value: O::Type) -> bool {
        let oracle = self.c.types.oracle;
        let mut at = oracle.module_type("QtQml", "Locale");
        for _ in 0..64 {
            let Some(here) = at else {
                return false;
            };
            if here == value {
                return true;
            }
            at = oracle.prototype(here);
        }
        false
    }

    /// The value type QML has for `value`. Qt's table keeps the
    /// whole-number twins (`QSize`, `QPoint`, `QRect`) apart from `size`,
    /// `point` and `rect`, but QML has one of each and converts between
    /// them, so a GridMesh's `resolution` takes `size(4, 2)`.
    fn qml_value(&self, value: O::Type) -> O::Type {
        let oracle = self.c.types.oracle;
        let name = match oracle.class_name(value) {
            Some("QSize") => "size",
            Some("QPoint") => "point",
            Some("QRect") => "rect",
            _ => return value,
        };
        oracle.module_type("QtQml", name).unwrap_or(value)
    }

    fn native_member(&mut self, ty: O::Type, name: &str) -> Option<Own> {
        let oracle = self.c.types.oracle;
        if let Some(property) = oracle.property(ty, name) {
            let written = oracle.property_type(ty, name);
            let text = written.as_deref().unwrap_or_default();
            // A script string (QQmlScriptString: a ScriptAction's `script`,
            // a ParentChange's `x`) is given the code written there, which
            // runs later; its value never reaches the property, so there is
            // no type to hold it to. The code itself is still checked.
            let one = if property.is_script || plain(text) == "QQmlScriptString" {
                Ty::ERROR
            } else if let Some(primitive) = primitive(plain(text)) {
                primitive
            } else if property.value.is_some_and(|value| self.is_locale(value)) {
                // Qt's table has a `locale` property hold `QLocale`, which
                // `Locale` is built on; what is there is a locale, as
                // `Locale.named` gives one. Ljós's own table has it `var`.
                self.locale()
            } else if let Some(value) = property.value {
                let value = self.item_parent(ty, name).unwrap_or(value);
                let value = self.qml_value(value);
                self.object_ty(&QKind::Builtin(value))
            } else if let Some(enum_ty) = self.enum_of(ty, text) {
                enum_ty
            } else {
                Ty::ERROR
            };
            let ty = if property.is_list {
                self.arena.array(one, true)
            } else {
                one
            };
            // A `.ljos` file gives an object property `undefined` to empty
            // it, as Ljós's API has no `null` (docs/DIALECT.md §4.23): an
            // unset object property it declares is `undefined`, and goes
            // where Qt's object properties are.
            let empties = !property.is_list
                && self.c.project.dialect(self.c.key) == Dialect::Ljos
                && self.holds_an_object(one);
            return Some(Own {
                ty,
                written,
                property: true,
                resets: property.has_reset || empties,
                // Qt's table marks a list it has no setter for, which QML
                // fills through the list itself, as readonly.
                readonly: property.is_readonly && !property.is_list,
            });
        }
        if let Some(ty) = self.native_signal(ty, name) {
            return Some(Own {
                ty,
                written: None,
                property: false,
                resets: false,
                readonly: false,
            });
        }
        if oracle.has_method(ty, name) {
            // DECISION: the oracle has no types for a native method's
            // arguments: it takes what the checker lets by. It gives what
            // the table says it does (`Screen.points` a number,
            // `nextItemInFocusChain` an `Item`), else `unknown`; Ljós's own
            // description of one of Qt's types may say it where Qt's
            // table does not.
            let scope = self.c.types;
            let mut ret = Ty::UNKNOWN;
            for from in std::iter::once(ty).chain(oracle.additions(ty)) {
                let Some(written) = oracle.method_returns(from, name) else {
                    continue;
                };
                let found = self.native_written(&written, from, &scope);
                if found != Ty::ERROR {
                    ret = found;
                    break;
                }
            }
            let ty = self.arena.function(Sig {
                generics: Box::new([]),
                params: Box::new([]),
                rest: Some(Ty::UNKNOWN),
                ret,
                guard: None,
            });
            return Some(Own {
                ty,
                written: None,
                property: false,
                resets: false,
                readonly: false,
            });
        }
        // Beside Qt's table, what the runtime adds to one of Qt's types
        // (`font.size`, `Screen.points`) is in Ljós's own description of
        // it, and holds there what it holds without Qt's table.
        oracle
            .additions(ty)
            .into_iter()
            .find_map(|added| self.native_member(added, name))
    }

    /// The type of the signal `name` of a native type.
    fn native_signal(&mut self, ty: O::Type, name: &str) -> Option<Ty> {
        let oracle = self.c.types.oracle;
        let names = oracle.signal(ty, name)?;
        let types = oracle.signal_types(ty, name);
        let scope = self.c.types;
        let mut params = Vec::new();
        for (at, param_name) in names.iter().enumerate() {
            let ty = match types.as_ref().and_then(|types| types.get(at)) {
                Some(written) => self.native_written(written, ty, &scope),
                None => Ty::ERROR,
            };
            params.push(param(param_name, ty));
        }
        Some(self.signal_ty(params))
    }

    /// The enum a property of `owner` declared as `written` holds.
    fn enum_of(&mut self, owner: O::Type, written: &str) -> Option<Ty> {
        let oracle = self.c.types.oracle;
        if let Some((scope, name)) = written.split_once("::") {
            // A class other than `Qt` that names the enum may be one the
            // owner is extended with: Qt's table says `Accessible.role` is
            // a `QAccessible::Role`, whose keys are `Accessible.Button`.
            if scope != "Qt"
                && let Some(home) = oracle
                    .enum_home(owner, name)
                    .or_else(|| self.c.enums_of_value(owner, name))
            {
                let object = self.obj(Obj::Native(home));
                return Some(self.arena.intern(Kind::Enum {
                    object,
                    name: name.into(),
                }));
            }
            let qt = self.c.qt?;
            let object = self.obj(Obj::Native(qt));
            return Some(self.arena.intern(Kind::Enum {
                object,
                name: name.into(),
            }));
        }
        if written.is_empty() {
            return None;
        }
        // The enum is named by the type that declares it: `Text.VAlignment`,
        // not that of a type built on it, but `TextEdit.HAlignment`, which
        // `TextEdit` declares again, for the `horizontalAlignment` it has
        // from the base it shares with `TextInput`.
        let home = oracle.enum_home(owner, written)?;
        let object = self.obj(Obj::Native(home));
        Some(self.arena.intern(Kind::Enum {
            object,
            name: written.into(),
        }))
    }

    /// Whether `key` of the type `from` is the Ljós name of a key of Qt's
    /// enum `qt`: `MouseButton.Left` goes where Qt's `MouseButtons` does
    /// (docs/DIALECT.md §4.3.1).
    fn is_ljos_key(&self, qt: &str, from: u32, key: &str) -> bool {
        let Some(ljos) = qt_types::ljos_enums::of_qt_enum(qt) else {
            return false;
        };
        let Obj::Native(ty) = &self.objs[from as usize] else {
            return false;
        };
        self.c.types.oracle.name(*ty) == ljos.type_name()
            && ljos.keys.iter().any(|(_, own, _)| *own == key)
    }

    /// Whether `key` is a key of the enum `name` of the object `o`.
    fn has_key(&self, o: u32, name: &str, key: &str) -> bool {
        match self.kind_of(o) {
            Some(kind) => self.c.types.is_key(&kind, Some(name), key),
            None => true,
        }
    }

    /// What `name` is on the type `o` named as a value: `Text.AlignLeft`,
    /// `Image.FillMode`, an attached property, a singleton's member.
    fn type_member(&mut self, o: u32, name: &str) -> Option<Ty> {
        let kind = self.kind_of(o)?;
        let types = self.c.types;
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return match types.declared_enum(&kind, name) {
                Some(false) => Some(self.arena.intern(Kind::Key {
                    object: o,
                    key: name.into(),
                })),
                Some(true) => Some(self.arena.intern(Kind::EnumNs {
                    object: o,
                    name: name.into(),
                })),
                None => None,
            };
        }
        if let Some(ty) = self.type_static(&kind, name) {
            return Some(ty);
        }
        self.type_property(o, name).map(|own| own.ty)
    }

    /// What `name` is of the type `o` where a script names the type: a
    /// singleton's member, or one the type attaches.
    fn type_property(&mut self, o: u32, name: &str) -> Option<Own> {
        let kind = self.kind_of(o)?;
        let types = self.c.types;
        if types.is_singleton(&kind) {
            return self.kind_member(&kind, name);
        }
        let attached = types
            .base(&kind)
            .and_then(|base| types.oracle.attached(base))?;
        self.native_member(attached, name)
    }

    // Declarations.

    /// Gives each member a QML object of the file declares its type, before
    /// any script reads it.
    fn declare(&mut self, object: &LjosObject<'a>, owner: Option<usize>) {
        let index = if is_group(object) {
            owner
        } else {
            self.c.tree.index_of(object)
        };
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.declare(child, index),
                LjosMember::Binding(binding) => self.declare_value(&binding.value, index),
                LjosMember::Property(declaration) => {
                    if let (Some(index), Some(type_name)) = (index, &declaration.type_name) {
                        let written = type_name.name.to_string();
                        let name = declaration.name.name.as_str();
                        let ty = if written == "alias" {
                            // Its type is its target's, which `aliases`
                            // gives it once the target is declared; until
                            // then, and where the target is not found, it
                            // is let by.
                            if let Some((id, path)) = alias_target(declaration) {
                                self.aliases.push(Alias {
                                    owner: index,
                                    name,
                                    id,
                                    path,
                                    readonly: declaration.is_readonly,
                                });
                            }
                            Ty::ERROR
                        } else if matches!(plain(&written), "var" | "variant") {
                            self.untyped(name, "write `property unknown` or a type", type_name.span)
                        } else if matches!(plain(&written), "date") {
                            self.untyped(
                                name,
                                "declare it as a number of milliseconds or a string",
                                type_name.span,
                            )
                        } else if let Some(ty) =
                            self.module_type(&type_name.name.parts, type_name.name.span)
                        {
                            if type_name.is_list {
                                self.arena.array(ty, true)
                            } else {
                                ty
                            }
                        } else {
                            let types = self.c.types;
                            self.check_written(&written, &types, type_name.name.span);
                            let ty = self.written(&written, type_name.is_list, &types);
                            let file = self.c.key;
                            self.unset(
                                ty,
                                file,
                                declaration.value.is_some(),
                                declaration.is_required,
                            )
                        };
                        let written = super::declared_name(&written, type_name.is_list);
                        self.own.insert(
                            (index, declaration.name.name.as_str()),
                            Own {
                                ty,
                                written: Some(written),
                                property: true,
                                resets: false,
                                readonly: declaration.is_readonly,
                            },
                        );
                    }
                    if let Some(value) = &declaration.value {
                        self.declare_value(value, index);
                    }
                }
                LjosMember::Signal(signal) => {
                    let Some(index) = index else { continue };
                    let types = self.c.types;
                    let params = signal
                        .params
                        .iter()
                        .map(|p| {
                            let name = p.name.name.as_str();
                            let ty = match &p.type_name {
                                Some(t) => match self.module_type(&t.name.parts, t.name.span) {
                                    Some(ty) if t.is_list => self.arena.array(ty, true),
                                    Some(ty) => ty,
                                    None => {
                                        let written = t.name.to_string();
                                        self.check_written(&written, &types, t.name.span);
                                        self.written(&written, t.is_list, &types)
                                    }
                                },
                                None => self.untyped(
                                    name,
                                    &format!("write its type (`{name}: real`, say)"),
                                    p.name.span,
                                ),
                            };
                            param(p.name.name.as_str(), ty)
                        })
                        .collect();
                    let ty = self.signal_ty(params);
                    self.own.insert(
                        (index, signal.name.name.as_str()),
                        Own {
                            ty,
                            written: None,
                            property: false,
                            resets: false,
                            readonly: false,
                        },
                    );
                }
                LjosMember::Function(function) => {
                    let (Some(index), Some(id)) = (index, &function.id) else {
                        continue;
                    };
                    let ty = self.signature(
                        function.type_parameters.as_deref(),
                        &function.params,
                        function.return_type.as_deref(),
                    );
                    self.own.insert(
                        (index, id.name.as_str()),
                        Own {
                            ty,
                            written: None,
                            property: false,
                            resets: false,
                            readonly: true,
                        },
                    );
                }
                LjosMember::InlineComponent(inline) => self.declare(&inline.object, None),
                LjosMember::Enum(_) => {}
            }
        }
        if let Some(index) = index
            && !is_group(object)
        {
            self.declare_states(object, index);
        }
    }

    /// Gives an object whose `states` the file writes a `state` of the
    /// names they are given, and the empty one: the only values it takes
    /// (docs/DIALECT.md §4.9). An `extend` that names another is reported.
    ///
    /// DECISION: a state named by an expression leaves `state` a string,
    /// and so does an object whose states are declared in another file:
    /// what they are is known only as it runs, or there.
    fn declare_states(&mut self, object: &LjosObject<'a>, index: usize) {
        let Some(value) = object.members.iter().find_map(|member| match member {
            LjosMember::Binding(binding) if binding.name.as_simple() == Some("states") => {
                Some(&binding.value)
            }
            _ => None,
        }) else {
            return;
        };
        let states: &[LjosObject<'a>] = match value {
            LjosBindingValue::Object(state) => std::slice::from_ref(state),
            LjosBindingValue::Objects(states) => states,
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => return,
        };
        let mut names = vec![""];
        for state in states {
            if state.type_name.as_simple() != Some("State") {
                return;
            }
            match string_binding(state, "name") {
                Some(Some((name, _))) => names.push(name),
                Some(None) => return,
                // A state without a name applies by its `when`.
                None => {}
            }
        }
        let parts: Vec<Ty> = names.iter().map(|name| self.arena.str(name)).collect();
        let ty = self.arena.union(parts);
        for state in states {
            if let Some(Some((extend, span))) = string_binding(state, "extend")
                && !names.contains(&extend)
            {
                let given = self.arena.str(extend);
                let display = |ty| self.arena.display(ty, &|o| self.obj_name(o));
                let (given, all) = (display(given), display(ty));
                self.report(
                    Code::TsAssignType,
                    format!("`extend` names `{given}`, and the states are `{all}`"),
                    span,
                );
            }
        }
        self.states.push(ty);
        self.own.insert(
            (index, "state"),
            Own {
                ty,
                written: Some("string".into()),
                property: true,
                resets: false,
                readonly: false,
            },
        );
    }

    fn declare_value(&mut self, value: &LjosBindingValue<'a>, owner: Option<usize>) {
        match value {
            LjosBindingValue::Object(object) => self.declare(object, owner),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.declare(object, owner);
                }
            }
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
        }
    }

    // The QML walk.

    fn object(&mut self, object: &LjosObject<'a>) {
        let Some(index) = self.c.tree.index_of(object) else {
            return;
        };
        // A ListModel reads its elements by name, whatever namespace the
        // file imports them under: `Models.ListElement` is one too.
        let listed = object.type_name.last() == "ListElement";
        self.listed += u32::from(listed);
        self.members(index, object, &[]);
        self.listed -= u32::from(listed);
    }

    /// Walks the functions of the file's objects before their bindings, so
    /// that a call has the return type a function's body gives.
    ///
    /// A function with no return type written says what it returns, and
    /// the parameter it narrows, only once its body is read, so one that
    /// calls it is read after it, as TypeScript reads them in any order. A
    /// function that calls itself, or a cycle of them, is read in the
    /// order written. What a body calls is what the file's scope makes of
    /// the names it reads: a member of another object spelt as a function
    /// is not that function. One whose returns call itself, or a cycle of
    /// them, returns `any`, which TypeScript says of each (TS7023).
    ///
    /// DECISION: a function with no return type written that a function of
    /// the same cycle calls, not in what it returns, before it is read gets
    /// what the checker lets by (`signature`).
    fn functions(&mut self, object: &LjosObject<'a>, owner: Option<usize>) {
        let mut all = Vec::new();
        self.collect_functions(object, owner, &mut all);
        let unwritten: HashMap<(usize, &str), Vec<usize>> =
            all.iter()
                .enumerate()
                .fold(HashMap::new(), |mut by_name, (at, (index, function))| {
                    if function.return_type.is_none()
                        && let Some(id) = &function.id
                    {
                        by_name
                            .entry((*index, id.name.as_str()))
                            .or_default()
                            .push(at);
                    }
                    by_name
                });
        // Which of the file's functions with no return type written the
        // names a body calls are, as the file's scope makes of them; the
        // function's own name too where `itself`.
        let resolve = |at: usize, index: usize, names: &Names, itself: bool| {
            let object = |name: &str, offset: u32| {
                self.c
                    .lookup(name, offset)
                    .filter(|r| r.aimed.is_none() && r.roles.is_empty())
                    .and_then(|r| r.target)
            };
            let bare =
                names
                    .bare
                    .iter()
                    .filter_map(|(name, offset)| match object(name, *offset)? {
                        Target::Property { object, name } => {
                            unwritten.get(&(object, name.as_str())).cloned()
                        }
                        _ => None,
                    });
            let members = names.members.iter().filter_map(|(on, name)| {
                let object = match on {
                    None => index,
                    Some((on, offset)) => match object(on, *offset)? {
                        Target::Id(object) => object,
                        _ => return None,
                    },
                };
                unwritten.get(&(object, name.as_str())).cloned()
            });
            let mut before: Vec<usize> = bare
                .chain(members)
                .flatten()
                .filter(|&other| itself || other != at)
                .collect();
            before.sort_unstable();
            before.dedup();
            before
        };
        let (after, circular): (Vec<Vec<usize>>, Vec<usize>) = if unwritten.is_empty() {
            (vec![Vec::new(); all.len()], Vec::new())
        } else {
            let after = all
                .iter()
                .enumerate()
                .map(|(at, &(index, function))| {
                    let mut names = Names::default();
                    oxc_ast_visit::Visit::visit_function(
                        &mut names,
                        function,
                        oxc_syntax::scope::ScopeFlags::Function,
                    );
                    resolve(at, index, &names, false)
                })
                .collect();
            // What a function's returns call it needs to say what it
            // returns, and TypeScript makes `any` of each function on a
            // cycle of those (TS7023).
            let returned: Vec<Vec<usize>> = all
                .iter()
                .enumerate()
                .map(|(at, &(index, function))| {
                    resolve(at, index, &cycle::returned_calls(function), true)
                })
                .collect();
            let mut circular = cycle::on_cycles(&returned);
            circular.sort_unstable();
            (after, circular)
        };
        let mut starts = Vec::with_capacity(circular.len());
        for at in circular {
            let function = all[at].1;
            if let Some(id) = &function.id {
                self.report(
                    Code::TsNoAny,
                    format!(
                        "`{}` has no return type, and what it returns depends on itself: write its return type",
                        id.name
                    ),
                    id.span,
                );
            }
            starts.push(function.span.start);
        }
        let outer_circular = std::mem::replace(&mut self.circular, starts);
        let mut state = vec![Reading::New; all.len()];
        let mut order = Vec::with_capacity(all.len());
        for at in 0..all.len() {
            read_first(at, &after, &mut state, &mut order);
        }
        for at in order {
            let (index, function) = all[at];
            let name = function.id.as_ref().map(|id| id.name.as_str());
            let outer = self.this.replace(index);
            let want = name.and_then(|name| self.connected_signal(index, name));
            let walked = self.function(function, want);
            self.this = outer;
            if let Some(name) = name {
                // A generic one's body read its type parameters as
                // themselves, and what it gives is generic in them, its
                // return what the body returns where none is written.
                self.own.insert(
                    (index, name),
                    Own {
                        ty: walked,
                        written: None,
                        property: false,
                        resets: false,
                        readonly: true,
                    },
                );
            }
        }
        self.circular = outer_circular;
    }

    /// The functions of `object` and the objects in it, in the order
    /// written, each with the object it is a member of.
    fn collect_functions<'o>(
        &self,
        object: &'o LjosObject<'a>,
        owner: Option<usize>,
        all: &mut Vec<(usize, &'o ljos_syntax::js::Function<'a>)>,
    ) {
        let index = if is_group(object) {
            owner
        } else {
            self.c.tree.index_of(object)
        };
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.collect_functions(child, index, all),
                LjosMember::Binding(binding) => {
                    self.collect_functions_value(&binding.value, index, all);
                }
                LjosMember::Property(declaration) => {
                    if let Some(value) = &declaration.value {
                        self.collect_functions_value(value, index, all);
                    }
                }
                LjosMember::Function(function) => {
                    if let Some(index) = index {
                        all.push((index, function));
                    }
                }
                LjosMember::InlineComponent(inline) => {
                    self.collect_functions(&inline.object, None, all);
                }
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    fn collect_functions_value<'o>(
        &self,
        value: &'o LjosBindingValue<'a>,
        owner: Option<usize>,
        all: &mut Vec<(usize, &'o ljos_syntax::js::Function<'a>)>,
    ) {
        match value {
            LjosBindingValue::Object(object) => self.collect_functions(object, owner, all),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.collect_functions(object, owner, all);
                }
            }
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
        }
    }

    fn members(&mut self, owner: usize, object: &LjosObject<'a>, group: &[&'a str]) {
        let outer = self.this.replace(owner);
        self.members_of(owner, object, group);
        self.this = outer;
    }

    fn members_of(&mut self, owner: usize, object: &LjosObject<'a>, group: &[&'a str]) {
        for member in &object.members {
            match member {
                LjosMember::Object(child) if is_group(child) => {
                    let mut path = group.to_vec();
                    path.extend(child.type_name.parts.iter().copied());
                    self.members(owner, child, &path);
                }
                LjosMember::Object(child) => self.object(child),
                LjosMember::Binding(binding) => {
                    let mut path = group.to_vec();
                    path.extend(binding.name.parts.iter().copied());
                    if path == ["id"] {
                        continue;
                    }
                    self.binding(owner, &path, &binding.value);
                }
                LjosMember::Property(declaration) => {
                    let Some(value) = &declaration.value else {
                        continue;
                    };
                    let name = declaration.name.name.as_str();
                    let target = match self.own.get(&(owner, name)) {
                        Some(own) if own.ty != Ty::ERROR => Some((own.ty, self.qml_word(own))),
                        _ => None,
                    };
                    // A property a file declares has no reset.
                    self.value(name, target, false, value);
                }
                // Walked first, by `functions`.
                LjosMember::Function(_) => {}
                LjosMember::InlineComponent(inline) => self.object(&inline.object),
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    /// The type a property is, in the words QML declares it with: "a real",
    /// "a Text.VAlignment".
    fn qml_word(&self, own: &Own) -> String {
        if matches!(self.arena.kind(own.ty), Kind::Enum { .. }) {
            return self.word(own.ty);
        }
        match own.written.as_deref() {
            Some(written) if !written.is_empty() && !written.contains("::") => {
                let plain = plain(written);
                let plain = match plain {
                    "QString" => "string",
                    "QUrl" => "url",
                    "QColor" => "color",
                    "QSize" | "QSizeF" => "size",
                    "QPoint" | "QPointF" => "point",
                    "QRect" | "QRectF" => "rect",
                    "double" | "qreal" | "float" => "real",
                    "QVariant" | "variant" => "var",
                    other => other,
                };
                article(plain)
            }
            _ => self.word(own.ty),
        }
    }

    /// A member written on the object `owner`, by its path.
    fn binding(&mut self, owner: usize, path: &[&'a str], value: &LjosBindingValue<'a>) {
        let last = path[path.len() - 1];
        let target = self.member_of_path(owner, path);
        // A property named `onIcon` is set by `onIcon:`, as in Qt. A signal
        // or a method of that name is not: `onIcon:` handles `icon`.
        if !target.as_ref().is_some_and(|own| own.property)
            && let Some(signal) = handled(last)
        {
            let sig = self.handler_signal(owner, &path[..path.len() - 1], &signal);
            self.handler(sig, value);
            return;
        }
        if path == ["args"] && self.task_args(owner, value) {
            return;
        }
        let resets = target.as_ref().is_some_and(|own| own.resets);
        let target = target
            .filter(|own| own.ty != Ty::ERROR)
            .map(|own| (own.ty, self.qml_word(&own)));
        self.value(last, target, resets, value);
    }

    /// The property a binding's path names.
    fn member_of_path(&mut self, owner: usize, path: &[&str]) -> Option<Own> {
        let tree = self.c.tree;
        let changes =
            self.special(owner) == Some(Special::PropertyChanges) && !CHANGES.contains(&path[0]);
        let types = self.c.types;
        let (mut own, rest) = if let Some((of, member)) = types.attached_path(path) {
            let attached = types
                .base(&types.find(of)?.kind)
                .and_then(|base| types.oracle.attached(base))?;
            let (first, rest) = member.split_first()?;
            (self.native_member(attached, first)?, rest)
        } else {
            let object = if changes { tree.target(owner)? } else { owner };
            (self.instance_member(object, path[0])?, &path[1..])
        };
        // What each holds has the next: `border.width`,
        // `ScrollBar.vertical.size`.
        for name in rest {
            let mut next = None;
            for part in self.arena.members(own.ty) {
                if let Kind::Object(o) = *self.arena.kind(part) {
                    next = self.object_member(o, name);
                }
            }
            own = next?;
        }
        Some(own)
    }

    fn special(&self, index: usize) -> Option<Special> {
        let kind = self.c.tree.objects[index].kind.as_ref()?;
        self.c.types.oracle.special(self.c.types.base(kind)?)
    }

    /// What `name` is on the object `o`.
    fn object_member(&mut self, o: u32, name: &str) -> Option<Own> {
        match self.objs[o as usize].clone() {
            Obj::Instance(index) => self.instance_member(index, name),
            Obj::Native(ty) => self.native_member(ty, name),
            Obj::Component(key) => self.kind_member(&QKind::Component(key), name),
        }
    }

    /// The type of the signal the function `name` of `owner` handles, where
    /// that is a Connections: `function onClicked(event) { … }`.
    fn connected_signal(&mut self, owner: usize, name: &str) -> Option<Ty> {
        if self.special(owner) != Some(Special::Connections) {
            return None;
        }
        self.handler_signal(owner, &[], &handled(name)?)
    }

    /// The type of the signal a handler written at `group` of `owner`
    /// handles.
    fn handler_signal(&mut self, owner: usize, group: &[&str], signal: &str) -> Option<Ty> {
        let tree = self.c.tree;
        // A Connections handles what its target emits, which a property may
        // hold: `target: root.dial`.
        let (owner, group) =
            if group.is_empty() && self.special(owner) == Some(Special::Connections) {
                self.c.names.connected(owner)?
            } else {
                (owner, group.to_vec())
            };
        // Whose signal it is, and what is read there by its name.
        let (holder, own) = match &group[..] {
            [] => {
                let own = self.instance_member(owner, signal)?;
                let holder = tree.objects[owner].kind.as_ref();
                (holder.and_then(|kind| self.c.types.base(kind)), own)
            }
            ["Component"] if matches!(signal, "completed" | "destruction" | "reloaded") => {
                return Some(self.signal_ty(Vec::new()));
            }
            _ => {
                let mut path = group.clone();
                path.push(signal);
                let own = self.member_of_path(owner, &path)?;
                (self.group_type(owner, &group), own)
            }
        };
        // A `PointerArea` has a property and a signal `pressed`: a script
        // reads the property, and `onPressed:` handles the signal.
        if own.property {
            return self.native_signal(holder?, signal);
        }
        matches!(self.arena.kind(own.ty), Kind::Function(_)).then_some(own.ty)
    }

    /// The native type of what `group`, written on the object `owner`, is:
    /// what the type it names attaches (`Keys`), or what the property it
    /// names holds (`area`).
    fn group_type(&mut self, owner: usize, group: &[&str]) -> Option<O::Type> {
        let types = self.c.types;
        if let Some((of, [])) = types.attached_path(group) {
            return types.oracle.attached(types.base(&types.find(of)?.kind)?);
        }
        let held = self.member_of_path(owner, group)?;
        self.arena.members(held.ty).into_iter().find_map(|part| {
            let Kind::Object(o) = *self.arena.kind(part) else {
                return None;
            };
            types.base(&self.kind_of(o)?)
        })
    }

    /// A value given to a property, `target` its type and word where the
    /// checker knows it.
    /// A binding's value, held to the type of the property it sets. One that
    /// `resets` takes `undefined` too; what it is read as stays its type,
    /// which is what the value is typed from.
    fn value(
        &mut self,
        name: &str,
        target: Option<(Ty, String)>,
        resets: bool,
        value: &LjosBindingValue<'a>,
    ) {
        let takes = |checker: &mut Self, ty: Ty| {
            if resets {
                checker.arena.or(ty, Ty::UNDEFINED)
            } else {
                ty
            }
        };
        match value {
            LjosBindingValue::Expression(expression) => {
                let want = target.as_ref().map(|(ty, _)| *ty);
                let given = self.expr(expression, want);
                if let Some((ty, word)) = &target {
                    let ty = takes(self, *ty);
                    self.check_assign(name, ty, word, given, expression.span());
                }
            }
            LjosBindingValue::Statement(statement) => {
                // A block is a function that gives the property its value.
                let target = target.map(|(ty, word)| (takes(self, ty), (name.to_string(), word)));
                let runs = Runs::Later(statement.span().start);
                self.writes = Some(Writes::of(|writes| writes.visit_statement(statement)));
                self.body(runs, |checker| {
                    checker.fns.push(FnCtx {
                        ret: target.as_ref().map(|(ty, _)| *ty),
                        hint: None,
                        returns: Vec::new(),
                        target: target.map(|(_, words)| words),
                        asynchronous: false,
                        written: false,
                        own: None,
                        recurs: false,
                        yields: None,
                        fresh: Vec::new(),
                        literals: Vec::new(),
                        empties: None,
                        next_typed: false,
                        bare: false,
                        returned: false,
                        keep: Keep::No,
                        uncovered: false,
                    });
                    let live = checker.statement(statement);
                    checker.fns.pop();
                    live
                });
                self.writes = None;
            }
            LjosBindingValue::Object(object) => self.object(object),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.object(object);
                }
            }
        }
    }

    /// A handler, of the signal of type `sig` where it is known.
    fn handler(&mut self, sig: Option<Ty>, value: &LjosBindingValue<'a>) {
        let params: Vec<(Box<str>, Ty)> = match sig.map(|sig| self.arena.kind(sig)) {
            Some(Kind::Function(sig)) => {
                sig.params.iter().map(|p| (p.name.clone(), p.ty)).collect()
            }
            _ => Vec::new(),
        };
        match value {
            LjosBindingValue::Expression(
                expression @ (ljos_syntax::js::Expression::ArrowFunctionExpression(_)
                | ljos_syntax::js::Expression::FunctionExpression(_)),
            ) => {
                self.expr(expression, sig);
            }
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {
                let (start, writes) = match value {
                    LjosBindingValue::Statement(statement) => (
                        statement.span().start,
                        Writes::of(|writes| writes.visit_statement(statement)),
                    ),
                    LjosBindingValue::Expression(expression) => (
                        expression.span().start,
                        Writes::of(|writes| writes.visit_expression(expression)),
                    ),
                    _ => (0, Writes::default()),
                };
                self.writes = Some(writes);
                self.body(Runs::Later(start), |checker| {
                    // The arguments are in scope by their names. One the
                    // table leaves unnamed (`Tap.tapped`'s button) is in
                    // scope by none: the handler reaches it only by
                    // declaring it, so a name of its own is free.
                    for (name, ty) in params.iter().filter(|(name, _)| !name.is_empty()) {
                        let name: &'a str = checker.intern_name(name);
                        checker.bind(name, *ty, Binding::Param);
                    }
                    checker.fns.push(FnCtx {
                        ret: None,
                        hint: None,
                        returns: Vec::new(),
                        target: None,
                        asynchronous: false,
                        written: false,
                        own: None,
                        recurs: false,
                        yields: None,
                        fresh: Vec::new(),
                        literals: Vec::new(),
                        empties: None,
                        next_typed: false,
                        bare: false,
                        returned: false,
                        keep: Keep::No,
                        uncovered: false,
                    });
                    let live = match value {
                        LjosBindingValue::Expression(expression) => {
                            checker.expr(expression, None);
                            true
                        }
                        LjosBindingValue::Statement(statement) => checker.statement(statement),
                        _ => true,
                    };
                    checker.fns.pop();
                    live
                });
                self.writes = None;
            }
            LjosBindingValue::Object(_) | LjosBindingValue::Objects(_) => {}
        }
    }

    /// A signal's argument names live as long as the oracle's tables, not
    /// the file: the file's text has each one written where a handler
    /// uses it, and a name it does not use need not be in scope.
    fn intern_name(&self, name: &str) -> &'a str {
        let source = self.c.source;
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        // Each match is visited once, so the search ends on any name: an
        // empty one, matched at every character, once looped for ever
        // (#394).
        source
            .match_indices(name)
            .map(|(start, _)| (start, start + name.len()))
            .find(|&(start, end)| {
                end > start
                    && !source[..start].chars().next_back().is_some_and(word)
                    && !source[end..].chars().next().is_some_and(word)
            })
            .map_or("", |(start, end)| &source[start..end])
    }

    /// Walks a function's body in its own scope: the names it declares end
    /// with it, and `runs` says what holds in it, and after it. `walk` returns
    /// whether the body's end is come to.
    fn body(&mut self, runs: Runs, walk: impl FnOnce(&mut Self) -> bool) {
        let locals = self.locals.len();
        let mark = self.facts.len();
        let params = self.params.replace(locals);
        let (start, declared) = match runs {
            Runs::Here => {
                let mut frame = self.frame(Vec::new());
                frame.returns = true;
                self.frames.push(frame);
                let live = walk(self);
                let mut ends = self.frames.pop().map_or(Vec::new(), |frame| frame.broke);
                if live {
                    ends.push(self.facts[mark..].to_vec());
                }
                self.join(mark, ends);
                self.locals.truncate(locals);
                self.params = params;
                return;
            }
            Runs::Later(start) => (start, false),
            Runs::Declared(start) => (start, true),
        };
        let floor = std::mem::replace(&mut self.floor, mark);
        let hoisted = if declared { mark } else { self.hoisted };
        let hoisted = std::mem::replace(&mut self.hoisted, hoisted);
        let inside = std::mem::replace(&mut self.inside, start);
        let frames = std::mem::take(&mut self.frames);
        let labels = std::mem::take(&mut self.labels);
        let dead = std::mem::take(&mut self.dead);
        let assigned = self.assigned.len();
        walk(self);
        self.locals.truncate(locals);
        self.facts.truncate(mark);
        self.assigned.truncate(assigned);
        self.params = params;
        self.floor = floor;
        self.hoisted = hoisted;
        self.inside = inside;
        self.frames = frames;
        self.labels = labels;
        self.dead = dead;
    }

    // Names.

    fn bind(&mut self, name: &'a str, ty: Ty, binding: Binding) -> u32 {
        let id = self.next_local;
        self.next_local += 1;
        if !name.is_empty() {
            self.locals.push(Local {
                name,
                ty,
                binding,
                id,
                at: 0,
            });
        }
        id
    }

    /// `bind` of a name a script declares there.
    fn bind_at(&mut self, id: &BindingIdentifier<'a>, ty: Ty, binding: Binding) {
        self.bind(id.name.as_str(), ty, binding);
        if let Some(local) = self.locals.last_mut() {
            local.at = id.span.start;
        }
    }

    /// What an `is` gives the name it binds, `id`: each `is` that binds
    /// it adds to its type.
    fn bound(&mut self, id: u32, ty: Ty) {
        if let Some(index) = self.locals.iter().rposition(|local| local.id == id) {
            let now = self.locals[index].ty;
            self.locals[index].ty = self.arena.or(now, ty);
        }
    }

    fn local(&self, name: &str) -> Option<Local<'a>> {
        self.locals
            .iter()
            .rev()
            .find(|local| local.name == name && !local.binding.is_type())
            .copied()
    }

    fn type_local(&self, name: &str) -> Option<Ty> {
        self.type_bound(name).map(|local| local.ty)
    }

    fn type_bound(&self, name: &str) -> Option<Local<'a>> {
        self.locals
            .iter()
            .rev()
            .find(|local| local.name == name && local.binding.is_type())
            .copied()
    }

    // Assignability.

    /// Whether `a` and `b` are strings written out that share none: a
    /// `state` of the names declared compared with one that is not. A
    /// template of a type parameter is of the strings it extends, and of
    /// none written out where it extends no literals: it is never `"ka"`,
    /// as tsc says of `` `k${T}` `` where `T extends string`.
    ///
    /// DECISION: only literal strings are said never to be equal, as
    /// TypeScript says of types with no overlap; the rest is let by, two
    /// templates too.
    fn never_equal(&self, a: Ty, b: Ty) -> bool {
        let literal = |ty: &Ty| matches!(self.arena.kind(*ty), Kind::Str(_));
        // The strings written out, and whether a template is beside them;
        // None where anything else is.
        let strings = |ty: Ty| -> Option<(Vec<Ty>, bool)> {
            let (mut texts, mut open) = (Vec::new(), false);
            for part in self.arena.parts(ty) {
                if literal(part) {
                    texts.push(*part);
                    continue;
                }
                let base = self.arena.parts(self.arena.template_base(*part)?);
                if base.iter().all(literal) {
                    texts.extend(base);
                } else {
                    open = true;
                }
            }
            Some((texts, open))
        };
        let (Some((a, a_open)), Some((b, b_open))) = (strings(a), strings(b)) else {
            return false;
        };
        !(a_open && b_open) && !a.iter().any(|text| b.contains(text))
    }

    /// Whether `given` goes into a `state` typed `target`: a name the
    /// file declares, or a string a script holds, which names one only as
    /// it runs.
    ///
    /// DECISION: a `string` is let into `state`, as `never_equal` lets a
    /// comparison by: Qt's apps keep the next state in a string property
    /// (coffee's `previousState`, lightningviewer's `close_state`). Only a
    /// name written out that the file does not declare is refused.
    fn names_a_state(&self, target: Ty, given: Ty) -> bool {
        self.states.contains(&target)
            && self.arena.parts(given).iter().all(|part| {
                matches!(self.arena.kind(*part), Kind::String)
                    || self.arena.parts(target).contains(part)
            })
    }

    /// Whether a value of type `source` may go where `target` is wanted.
    fn takes(&self, target: Ty, source: Ty) -> bool {
        self.takes_as(target, source, true)
    }

    /// `takes`, where `strict` holds a mutable array's elements and a
    /// function's parameters to their variance; without it, they are taken
    /// as TypeScript takes an array's and a method's, so that a message can
    /// say what variance alone refuses.
    fn takes_as(&self, target: Ty, source: Ty, strict: bool) -> bool {
        self.takes_in(target, source, strict, &mut Vec::new())
    }

    /// `takes_as`, where `put` says what each type parameter of a generic
    /// function given where one is wanted stands for: what the wanted
    /// function's parameters make of it, as TypeScript infers, or the
    /// error, which lets by what stands there, where they say nothing
    /// that settles it.
    fn takes_in(&self, target: Ty, source: Ty, strict: bool, put: &mut Vec<(Ty, Ty)>) -> bool {
        // `NoInfer<T>` is `T` but to inference.
        if let Kind::NoInfer(param) = *self.arena.kind(target) {
            return self.takes_in(param, source, strict, put);
        }
        if let Kind::NoInfer(param) = *self.arena.kind(source) {
            return self.takes_in(target, param, strict, put);
        }
        if !matches!(
            self.arena.kind(target),
            Kind::Function(_)
                | Kind::Record(_)
                | Kind::Indexed(_)
                | Kind::Array { .. }
                | Kind::Tuple(_)
                | Kind::Meet(_)
        ) {
            return self.takes_fresh(target, source, strict, put);
        }
        // A type may refer to itself, so a pair is met again while it is
        // compared: it is taken as taken then, as TypeScript has it. What
        // is found is kept only with nothing put, as what a type parameter
        // stands for changes it.
        let pair = (target, source, strict);
        let kept = put.is_empty();
        if let Some(taken) = self.taken.borrow_mut().known(pair, kept) {
            return taken;
        }
        let begun = self.taken.borrow_mut().begin(pair, kept);
        let taken = self.takes_fresh(target, source, strict, put);
        self.taken.borrow_mut().end(pair, kept, begun, taken);
        taken
    }

    /// `takes_in`, compared afresh.
    fn takes_fresh(&self, target: Ty, source: Ty, strict: bool, put: &mut Vec<(Ty, Ty)>) -> bool {
        let settled = |ty: Ty| {
            put.iter()
                .find(|(param, _)| *param == ty)
                .map_or(ty, |(_, ty)| *ty)
        };
        let (target, source) = (settled(target), settled(source));
        if target == source
            || source == Ty::ERROR
            || target == Ty::ERROR
            || target == Ty::UNKNOWN
            || self.arena.is_never(source)
            // `Record<K, V>` with `K` still a type parameter has no
            // members to compare yet: it lets by, as it did before `K`
            // was kept for a call to put.
            || matches!(self.arena.kind(target), Kind::Mapped { .. })
            || matches!(self.arena.kind(source), Kind::Mapped { .. })
        {
            return true;
        }
        let loose = put;
        let arena = &self.arena;
        if let Kind::Union(parts) = arena.kind(source) {
            return parts
                .iter()
                .all(|part| self.takes_in(target, *part, strict, loose));
        }
        if let Some(parts) = arena.met_parts(target)
            && let Some(taken) = self.met_takes(target, parts, source, strict, loose)
        {
            return taken;
        }
        // A type parameter goes where it is one of the union wanted, and
        // where its constraint does; where one is wanted, only itself goes
        // (TypeScript's TS2322).
        if let Kind::Param { constraint, .. } = arena.kind(source) {
            return matches!(arena.kind(target), Kind::Union(parts) if parts.contains(&source))
                || self.takes_in(target, *constraint, strict, loose);
        }
        if let Kind::Union(parts) = arena.kind(target) {
            return parts
                .iter()
                .any(|part| self.takes_in(*part, source, strict, loose))
                || self.ways_go(target, source, strict, loose)
                || arena
                    .template_base(source)
                    .is_some_and(|base| self.takes_in(target, base, strict, loose));
        }
        // An intersection goes where one of its types does, or where they
        // have together what is wanted.
        if let Some(parts) = arena.met_parts(source) {
            if parts
                .iter()
                .any(|part| self.takes_in(target, *part, strict, loose))
            {
                return parts.contains(&target)
                    || self.optional_met(arena.kind(target), source, strict, loose);
            }
            if let Kind::Meet(_) = arena.kind(source) {
                return self.takes_met(arena.kind(target), source, false, strict, loose);
            }
        }
        // A template of a type parameter goes where what it extends does;
        // into another template only hole by hole, as tsc has it.
        if let Some(base) = arena.template_base(source)
            && !matches!(arena.kind(target), Kind::Template(_))
        {
            return self.takes_in(target, base, strict, loose);
        }
        match (arena.kind(target), arena.kind(source)) {
            (Kind::Number, Kind::Num(_) | Kind::Enum { .. } | Kind::Key { .. }) => true,
            (
                Kind::String | Kind::Color,
                Kind::String | Kind::Str(_) | Kind::Color | Kind::Template(_),
            ) => true,
            (Kind::Template(pattern), Kind::Str(name)) => pattern.matches(name),
            (Kind::Template(wide), Kind::Template(narrow)) => {
                wide.covers_with(narrow, &mut |hole, given| {
                    self.hole_takes(hole, given, strict, loose)
                }) || narrow.is_cased()
                    && arena
                        .template_base(source)
                        .is_some_and(|base| self.takes_in(target, base, strict, loose))
            }
            (Kind::Boolean, Kind::Bool(_)) => true,
            (
                Kind::NonPrimitive,
                Kind::Object(_)
                | Kind::Record(_)
                | Kind::Indexed(_)
                | Kind::Array { .. }
                | Kind::Tuple(_)
                | Kind::Map { .. }
                | Kind::Function(_)
                | Kind::Method(..)
                | Kind::Promise(_)
                | Kind::Generator { .. }
                | Kind::Iterator { .. }
                | Kind::Web(_),
            ) => true,
            (Kind::Promise(t), Kind::Promise(s)) => self.takes_in(*t, *s, strict, loose),
            // What `next` takes is `unknown` on both, written or not.
            (
                Kind::Generator {
                    yields: ty,
                    returns: tr,
                    asynchronous: ta,
                },
                Kind::Generator {
                    yields: sy,
                    returns: sr,
                    asynchronous: sa,
                },
            ) => {
                ta == sa
                    && self.takes_in(*ty, *sy, strict, loose)
                    && self.takes_in(*tr, *sr, strict, loose)
            }
            // A plain `Iterator` is not gone over itself, as lib's classes
            // of them are.
            (Kind::Iterator { class: Some(_), .. }, Kind::Iterator { class: None, .. }) => false,
            (
                Kind::Iterator {
                    yields: ty,
                    asynchronous: ta,
                    ..
                },
                Kind::Iterator {
                    yields: sy,
                    asynchronous: sa,
                    ..
                }
                | Kind::Generator {
                    yields: sy,
                    asynchronous: sa,
                    ..
                },
            ) => ta == sa && self.takes_in(*ty, *sy, strict, loose),
            // DECISION: an object with a `next` is an iterator, whatever
            // that gives: lib's `IteratorResult` is not modelled.
            (Kind::Iterator { .. }, source) => source.shape().is_some_and(|(fields, ..)| {
                fields
                    .iter()
                    .any(|field| field.named("next") && !field.optional)
            }),
            // What a function that returns nothing gives may be anything to
            // its caller, so it goes into no `undefined`.
            (Kind::Void, Kind::Undefined) => true,
            (Kind::NonNullish, source) => !matches!(
                source,
                Kind::Unknown | Kind::Null | Kind::Undefined | Kind::Void
            ),
            (Kind::Enum { object, name }, Kind::Key { object: from, key }) => {
                self.has_key(*object, name, key) || self.is_ljos_key(name, *from, key)
            }
            // DECISION: a number a script works out goes into an enum, as
            // Qt's flags are combined with `|`; a number written as a
            // literal is not a key.
            (Kind::Enum { .. }, Kind::Number | Kind::Enum { .. }) => true,
            (Kind::Object(t), Kind::Object(s)) => self.object_takes(*t, *s),
            (Kind::Record(tf), Kind::Record(_)) => {
                !self.shares_none(tf, &[source])
                    && tf
                        .iter()
                        .all(|field| match arena.same_field(source, field) {
                            // A readonly member does not go where it may be
                            // written: TypeScript lets it, and the write lands
                            // in what was readonly.
                            Some(given) => {
                                (field.optional || !given.optional)
                                    && (field.readonly || !given.readonly || !strict)
                                    && self.takes_in(field.ty, given.ty, strict, loose)
                            }
                            None => self.lacking_takes(field, loose),
                        })
            }
            (target @ (Kind::Record(_) | Kind::Indexed(_)), _) => {
                self.member_shape_takes(target, source, strict, loose)
            }
            (Kind::Tuple(t), Kind::Tuple(s)) => self.tuple_takes(t, s, strict, loose),
            (Kind::Array { .. }, Kind::Tuple(tuple)) => {
                self.takes_in(target, tuple.array, strict, loose)
            }
            (
                Kind::Array {
                    elem: te,
                    readonly: tr,
                },
                Kind::Array {
                    elem: se,
                    readonly: sr,
                },
            ) => {
                (*tr || !*sr)
                    && self.takes_in(*te, *se, strict, loose)
                    && (*tr || !strict || self.takes_in(*se, *te, strict, loose))
            }
            // What a `Map` holds is read and written: each way, as `A & B`
            // and `B & A` are one type to hold but two to the arena.
            (Kind::Map { key: tk, value: tv }, Kind::Map { key: sk, value: sv }) => {
                [(*tk, *sk), (*tv, *sv)].into_iter().all(|(t, s)| {
                    self.takes_in(t, s, true, loose) && self.takes_in(s, t, true, loose)
                })
            }
            (Kind::Function(t), Kind::Function(s)) => {
                let depth = loose.len();
                let settle = self.settle(t, s, loose);
                loose.extend(settle);
                let params_ok = s.params.iter().enumerate().all(|(at, given)| {
                    let wanted = t.params.get(at).map(|p| p.ty).or(t.rest);
                    match wanted {
                        Some(wanted) => {
                            self.takes_in(given.ty, wanted, strict, loose)
                                || (!strict && self.takes_in(wanted, given.ty, strict, loose))
                        }
                        None => given.optional,
                    }
                });
                // A rest parameter is given what each one wanted past the
                // given's own is, and what the wanted rest is: `push`'s
                // `...items: number[]` is no `(x: string) => …`.
                let rest_ok = params_ok
                    && s.rest.is_none_or(|given| {
                        let past = t.params.iter().skip(s.params.len()).map(|p| p.ty);
                        past.chain(t.rest).all(|wanted| {
                            self.takes_in(given, wanted, strict, loose)
                                || (!strict && self.takes_in(wanted, given, strict, loose))
                        })
                    });
                // A wanted guard needs one on the same parameter, of the
                // same kind, whose type goes into the wanted one, as tsc
                // compares type predicates; a guard goes where a boolean is
                // wanted. A wanted assertion returns `void`, which asks for
                // nothing of what is given. One returning `any` is no
                // predicate, as tsc says of `(v: unknown): any`: what a
                // function declared without a return type returns is read
                // before it is used (`walk_scope`).
                let taken = rest_ok
                    && (t.ret == Ty::VOID
                        || (self.takes_in(t.ret, s.ret, strict, loose)
                            && match (t.guard, s.guard) {
                                (None, _) => true,
                                (Some(_), None) => false,
                                (Some(want), Some(given)) => {
                                    want.asserts == given.asserts
                                        && want.param == given.param
                                        && self.takes_in(want.ty, given.ty, strict, loose)
                                }
                            }));
                loose.truncate(depth);
                taken
            }
            // A method read as a value is the function it is
            // (`member_one`): only one with no signature to be comes
            // here, and it goes where any function does.
            (Kind::Function(_), Kind::Method(..)) => true,
            _ => false,
        }
    }

    /// `takes_in` of the intersection `target` of `parts`: each of them
    /// takes the source. An object type of theirs with no member it needs
    /// asks for none in common where another part is something else, as
    /// tsc asks it only of the whole (`string & { unit?: "px" }` takes a
    /// string). None where the object type `target` is of all its members
    /// says it, which asks for one in common with any of its parts.
    fn met_takes(
        &self,
        target: Ty,
        parts: &[Ty],
        source: Ty,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> Option<bool> {
        let mixed = matches!(self.arena.kind(target), Kind::Meet(_));
        if !mixed {
            let objects =
                !parts.contains(&Ty::OBJECT) || self.takes_in(Ty::OBJECT, source, strict, loose);
            let fits = objects && !self.arena.sets_unset(target, parts, source);
            return (!fits).then_some(false);
        }
        Some(parts.iter().all(|&part| {
            self.takes_in(part, source, strict, loose)
                || (matches!(self.arena.kind(part), Kind::Record(fields)
                    if fields.iter().all(|field| field.optional))
                    && self.takes_met(self.arena.kind(part), source, true, strict, loose))
        }))
    }

    /// Whether the object type `target` takes `source` read member by
    /// member: an intersection of an object type and something else has
    /// each from any of its types (`number[] & { unit: string }` has a
    /// `length` and a `unit`), whichever of the types it may be of. `part`
    /// says `target` is a part of what is wanted, which need share no member
    /// with `source`.
    fn takes_met(
        &self,
        target: &Kind,
        source: Ty,
        part: bool,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        self.ways(source).is_none_or(|ways| {
            ways.iter()
                .all(|way| self.way_met(target, way, part, strict, loose))
        })
    }

    /// Whether the members the object type `target` may lack take those the
    /// intersection `source` has of their names, where one of its types goes
    /// there alone: that one may lack a member another has of a type
    /// `target` refuses (`{ t: number } & { s: number }` into
    /// `{ t: number; s?: string }`).
    fn optional_met(
        &self,
        target: &Kind,
        source: Ty,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        let Some((fields, ..)) = target.shape() else {
            return true;
        };
        let optional: Box<[Field]> = fields
            .iter()
            .filter(|field| field.optional)
            .cloned()
            .collect();
        optional.is_empty() || self.takes_met(&Kind::Record(optional), source, true, strict, loose)
    }

    /// Whether the intersection `source` goes where `target` is by what a
    /// type parameter in it extends: each type of a union that is goes
    /// there with the rest of `source` (`T & { tag: string }` of a `T
    /// extends { a: 1 } | { b: 2 }` goes into a union of two object types,
    /// though into neither of them whole).
    fn ways_go(&self, target: Ty, source: Ty, strict: bool, loose: &mut Vec<(Ty, Ty)>) -> bool {
        if !matches!(self.arena.kind(source), Kind::Meet(_)) {
            return false;
        }
        let Some(ways) = self.ways(source) else {
            return true;
        };
        ways.len() > 1
            && ways.iter().all(|way| {
                way.iter()
                    .any(|&part| self.takes_in(target, part, strict, loose))
                    || self
                        .arena
                        .parts(target)
                        .iter()
                        .any(|&one| self.way_met(self.arena.kind(one), way, false, strict, loose))
            })
    }

    /// Whether an object type of `fields` may lack each of them, and what is
    /// of each of the object types `sources` has members but none of
    /// theirs: tsc's TS2559, which finds a member misspelled.
    fn shares_none(&self, fields: &[Field], sources: &[Ty]) -> bool {
        let shape = |source: &Ty| self.arena.kind(*source).shape();
        !fields.is_empty()
            && fields.iter().all(|field| field.optional)
            && sources
                .iter()
                .any(|source| shape(source).is_some_and(|(own, ..)| !own.is_empty()))
            && !fields.iter().any(|field| {
                sources
                    .iter()
                    .any(|&source| self.arena.same_field(source, field).is_some())
            })
    }

    /// The types a value of `source` is of together, one list for each way
    /// it may be: a type parameter is what it extends, and a union each of
    /// its types. A way no value is of is left out.
    //
    // DECISION: None, which lets by, past tsc's limit of terms (TS2590), as
    // `Arena::meet` does.
    fn ways(&self, source: Ty) -> Option<Vec<Vec<Ty>>> {
        let arena = &self.arena;
        match arena.kind(source) {
            Kind::NoInfer(ty) | Kind::Param { constraint: ty, .. } => self.ways(*ty),
            Kind::Union(parts) => {
                let mut ways = Vec::new();
                for part in parts {
                    ways.extend(self.ways(*part)?);
                }
                Some(ways)
            }
            Kind::Meet(parts) => {
                let others = parts
                    .iter()
                    .copied()
                    .filter(|part| arena.object_part(*part).is_none());
                let mut ways: Vec<Vec<Ty>> = vec![Vec::new()];
                for part in others.chain(arena.object_part(source)) {
                    let more = self.ways(part)?;
                    if ways.len().saturating_mul(more.len()) > ty::MEET_MOST {
                        return None;
                    }
                    ways = ways
                        .iter()
                        .flat_map(|way| more.iter().map(move |more| [&way[..], &more[..]].concat()))
                        .filter_map(|way| arena.reduced(way))
                        .collect();
                }
                Some(ways)
            }
            _ => Some(vec![vec![source]]),
        }
    }

    /// Whether the object type `target` takes a value that is of each of
    /// `way`'s types. A member that may be missing is taken where none of
    /// them has one of its name; where all of `target`'s may be, one of them
    /// must have one (tsc's TS2559), but for a `part` of what is wanted.
    fn way_met(
        &self,
        target: &Kind,
        way: &[Ty],
        part: bool,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        let (Some((fields, _, _)), Some(keyed)) = (target.shape(), target.keyed()) else {
            return false;
        };
        // What a constraint the checker let by may have, as `takes_in` says.
        let unsaid =
            |ty: &Ty| *ty == Ty::ERROR || matches!(self.arena.kind(*ty), Kind::Mapped { .. });
        if way.iter().any(unsaid) {
            return true;
        }
        // `undefined` has no member, and none is known of a type parameter
        // that extends nothing, which leaves `way` empty.
        let missing = |ty: &Ty| matches!(*ty, Ty::UNDEFINED | Ty::VOID | Ty::NULL);
        if way.iter().all(missing) {
            return false;
        }
        let (objects, others): (Vec<Ty>, Vec<Ty>) = way
            .iter()
            .partition(|ty| self.arena.kind(**ty).shape().is_some());
        let mut any = |target: &Kind, others: &[Ty]| {
            (!objects.is_empty() && self.shapes_take(target, &objects, strict, loose))
                || others
                    .iter()
                    .any(|&source| self.member_shape_takes(target, source, strict, loose))
        };
        let one = |field: &Field, ty: Ty| {
            Kind::Record(Box::new([Field {
                ty,
                optional: false,
                ..field.clone()
            }]))
        };
        let indexes = keyed.keyed_indexes();
        let mut shared = part
            || !indexes.is_empty()
            || fields.is_empty()
            || objects
                .iter()
                .any(|&object| matches!(self.arena.kind(object), Kind::Indexed(_)));
        let taken = fields.iter().all(|field| {
            let own = objects
                .iter()
                .any(|&object| self.arena.same_field(object, field).is_some());
            if !own && !any(&one(field, Ty::UNKNOWN), &others) {
                return field.optional;
            }
            shared = true;
            // One that `objects` too may lack goes where it may be missing.
            // The others are not asked: having none, they would take any.
            any(&one(field, field.ty), &others)
                || (own && field.optional && any(&Kind::Record(Box::new([field.clone()])), &[]))
        });
        taken
            && shared
            && indexes.into_iter().all(|(key, index)| {
                let mut only = ty::Indexed::default();
                match key {
                    ty::Keys::String => only.string = Some(index),
                    ty::Keys::Number => only.number = Some(index),
                    ty::Keys::Symbol => only.symbol = Some(index),
                    ty::Keys::Pattern(pattern) => only.add_pattern(pattern.clone(), index),
                }
                any(&Kind::Indexed(Box::new(only)), &others)
            })
    }

    /// `takes_in` of an object type the arena need not have, by the members
    /// of `source`: the one place that says, for each kind of value, what
    /// its members are compared by, so that a value goes where its members
    /// are wanted whether it is given alone or as a part of an intersection.
    fn member_shape_takes(
        &self,
        target: &Kind,
        source: Ty,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        match self.arena.kind(source) {
            Kind::Record(_) | Kind::Indexed(_) => {
                self.shapes_take(target, &[source], strict, loose)
            }
            Kind::Array { elem, readonly } => {
                self.array_shape_takes(target, source, *elem, *readonly, None, strict, loose)
            }
            Kind::Tuple(tuple) => self.array_shape_takes(
                target,
                tuple.array,
                tuple.elem,
                tuple.readonly,
                Some(tuple),
                strict,
                loose,
            ),
            Kind::String
            | Kind::Str(_)
            | Kind::Template(_)
            | Kind::Color
            | Kind::Number
            | Kind::Num(_)
            | Kind::Boolean
            | Kind::Bool(_)
            | Kind::Symbol => self.primitive_shape_takes(target, source, strict, loose),
            Kind::Function(_) | Kind::Method(..) => match target {
                Kind::Record(fields) => self.function_shape_takes(fields, strict, loose),
                _ => false,
            },
            Kind::Map { .. }
            | Kind::Promise(_)
            | Kind::Generator { .. }
            | Kind::Iterator { .. }
            | Kind::Web(_)
            | Kind::Global(_) => match target {
                Kind::Record(fields) => self.library_shape_takes(fields, source, strict, loose),
                _ => false,
            },
            // Nothing is known of it but what every object has.
            Kind::NonPrimitive | Kind::NonNullish => match target {
                Kind::Record(fields) => fields.iter().all(|field| self.lacking_takes(field, loose)),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether a value with no member of `field`'s key goes where `field` is:
    /// by the one JavaScript's `Object` gives every object where that is one,
    /// a method, whose parameters are compared either way, else where the
    /// field may be missing.
    fn lacking_takes(&self, field: &Field, loose: &mut Vec<(Ty, Ty)>) -> bool {
        if field.symbol {
            return field.optional;
        }
        match self.arena.object_given(&field.name) {
            Some(member) => self.takes_in(field.ty, member, false, loose),
            // DECISION: let by, as `meets` lets it.
            None => field.optional || builtins::OBJECT_UNTYPED.contains(&&*field.name),
        }
    }

    /// `takes_in` of an object type where a function is given: by the
    /// members `meets` reads of one (`own_member`), `length`, `name` and
    /// what every object has, where the members the checker gives no type
    /// let by. None of them is the function's own, so it goes to no object
    /// type whose fields are all optional (tsc's TS2559).
    fn function_shape_takes(
        &self,
        fields: &[Field],
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        let shared = fields.is_empty() || fields.iter().any(|field| !field.optional);
        shared
            && fields.iter().all(|field| {
                if field.symbol {
                    return self.function_symbol(field).unwrap_or(field.optional);
                }
                match &*field.name {
                    "length" => self.takes_in(field.ty, Ty::NUMBER, strict, loose),
                    "name" => self.takes_in(field.ty, Ty::STRING, strict, loose),
                    // DECISION: let by, as `meets` lets it.
                    name if builtins::FUNCTION_UNTYPED.contains(&name) => true,
                    _ => self.lacking_takes(field, loose),
                }
            })
    }

    /// `takes_in` of an object type where what the library makes is given: a
    /// `Map`, a `Promise`, a generator, an object of the web's, `Math`.
    //
    // DECISION: an iterator's `next`, `return` and `throw` are let by, as
    // what they give (`IteratorResult`) is not modelled, and so are the
    // methods of a `Map` or a `Promise` of a type parameter, which has none
    // made (`Arena::member_of_library`).
    fn library_shape_takes(
        &self,
        fields: &[Field],
        source: Ty,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        let untyped = |name: &str| match self.arena.kind(source) {
            Kind::Map { .. } => builtins::map_names().any(|known| known == name),
            Kind::Promise(_) => matches!(name, "then" | "catch" | "finally"),
            Kind::Generator { .. } | Kind::Iterator { .. } => {
                builtins::GENERATOR_UNTYPED.contains(&name)
                    || builtins::ITERATOR_HELPERS.contains(&name)
            }
            _ => false,
        };
        let mut shared = fields.iter().any(|field| !field.optional);
        for field in fields {
            let fits = if field.symbol {
                self.symbol_takes(source, field)
            } else if let Some(member) = self.arena.member_of_library(source, &field.name) {
                // A method's parameters are compared either way, as
                // TypeScript compares a method's.
                let strict = strict && !matches!(self.arena.kind(member), Kind::Function(_));
                Some(self.takes_in(field.ty, member, strict, loose))
            } else if field.named("size") && matches!(self.arena.kind(source), Kind::Map { .. }) {
                Some(self.takes_in(field.ty, Ty::NUMBER, strict, loose))
            } else if untyped(&field.name) {
                Some(true)
            } else {
                None
            };
            match fits {
                Some(true) => shared = true,
                Some(false) => return false,
                None if !self.lacking_takes(field, loose) => return false,
                None => {}
            }
        }
        // `{}` is `NonNullish`'s to take, and what shares nothing with an
        // object type of optional members is not of it (TS2559).
        shared
    }

    /// Whether the member `source` has of the symbol `field` is keyed by, as
    /// TypeScript's library declares it, goes where `field` is; None where
    /// `source` has none.
    //
    // DECISION: an iterator written as an object type (`{ next(): … }`) is
    // held to be one, not to what its `next` gives.
    fn symbol_takes(&self, source: Ty, field: &Field) -> Option<bool> {
        use expr::{
            ASYNC_DISPOSE, ASYNC_ITERATOR, DISPOSE, ITERATOR, SPECIES, TO_PRIMITIVE, TO_STRING_TAG,
            UNSCOPABLES,
        };
        use ty::{Global, Web};
        let name = &*field.name;
        let tag = || self.takes(field.ty, Ty::STRING);
        let iterator = || {
            let given = self.items_of(source);
            self.method_goes(field.ty, |ret| match self.arena.kind(ret) {
                Kind::Iterator {
                    yields,
                    asynchronous,
                    ..
                } => {
                    *asynchronous == (name == ASYNC_ITERATOR)
                        && match given.as_slice() {
                            [one] => self.takes(*yields, *one),
                            // A `Map` gives a pair of each.
                            [key, value] => match self.arena.kind(*yields) {
                                Kind::Tuple(pair) => {
                                    pair.elems.len() == 2
                                        && self.takes(pair.elems[0].ty, *key)
                                        && self.takes(pair.elems[1].ty, *value)
                                }
                                _ => match self.arena.elem_of(*yields) {
                                    Some((elem, _)) => {
                                        self.takes(elem, *key) && self.takes(elem, *value)
                                    }
                                    None => {
                                        matches!(
                                            self.arena.kind(*yields),
                                            Kind::Error
                                                | Kind::Unknown
                                                | Kind::NonNullish
                                                | Kind::NonPrimitive
                                        )
                                    }
                                },
                            },
                            _ => true,
                        }
                }
                // Only a generator is more than an iterator.
                Kind::Generator { .. } => self.takes(ret, source),
                kind => kind.shape().is_some_and(|(fields, ..)| {
                    fields
                        .iter()
                        .all(|field| field.optional || field.named("next"))
                }),
            })
        };
        let gives = |given: Ty| self.method_goes(field.ty, |ret| self.takes(ret, given));
        let promised = || {
            self.method_goes(field.ty, |ret| {
                matches!(self.arena.kind(ret), Kind::Promise(_))
            })
        };
        Some(match (self.arena.kind(source), name) {
            (
                Kind::Array { .. }
                | Kind::Tuple(_)
                | Kind::String
                | Kind::Str(_)
                | Kind::Template(_)
                | Kind::Color
                | Kind::Map { .. }
                | Kind::Generator {
                    asynchronous: false,
                    ..
                }
                | Kind::Web(Web::Uint8Array | Web::Headers),
                ITERATOR,
            )
            | (
                Kind::Generator {
                    asynchronous: true, ..
                },
                ASYNC_ITERATOR,
            ) => iterator(),
            // An object of the names a `with` leaves out.
            (Kind::Array { .. } | Kind::Tuple(_), UNSCOPABLES) => {
                self.takes(field.ty, Ty::OBJECT)
                    || self
                        .arena
                        .parts(field.ty)
                        .iter()
                        .any(|part| self.arena.kind(*part).shape().is_some())
            }
            (
                Kind::Map { .. }
                | Kind::Promise(_)
                | Kind::Symbol
                | Kind::Global(Global::Math | Global::Json)
                | Kind::Web(
                    Web::Uint8Array
                    | Web::ArrayBuffer
                    | Web::DisposableStack
                    | Web::AsyncDisposableStack,
                ),
                TO_STRING_TAG,
            ) => tag(),
            (Kind::Symbol, TO_PRIMITIVE) => gives(Ty::SYMBOL),
            (
                Kind::Web(Web::DisposableStack)
                | Kind::Generator {
                    asynchronous: false,
                    ..
                },
                DISPOSE,
            ) => gives(Ty::UNDEFINED),
            (
                Kind::Web(Web::AsyncDisposableStack)
                | Kind::Generator {
                    asynchronous: true, ..
                },
                ASYNC_DISPOSE,
            ) => promised(),
            // What a class's own methods make one of.
            (Kind::Global(Global::Map | Global::Array | Global::Promise), SPECIES) => true,
            (
                Kind::Function(_)
                | Kind::Method(..)
                | Kind::Global(
                    Global::Map
                    | Global::Array
                    | Global::Promise
                    | Global::Number
                    | Global::String
                    | Global::Object
                    | Global::Class(_)
                    | Global::Fetch
                    | Global::Uri(_)
                    | Global::QsTr
                    | Global::QsTrId,
                ),
                _,
            ) => return self.function_symbol(field),
            _ => return None,
        })
    }

    /// What the library's value `source` gives as it is gone over: the type
    /// of each item, or the two of a `Map`'s pairs. None where the checker
    /// does not say.
    fn items_of(&self, source: Ty) -> Vec<Ty> {
        match self.arena.kind(source) {
            Kind::Array { elem, .. } => vec![*elem],
            Kind::Tuple(tuple) => vec![tuple.elem],
            Kind::String | Kind::Str(_) | Kind::Template(_) | Kind::Color => vec![Ty::STRING],
            Kind::Generator { yields, .. }
            | Kind::Iterator {
                yields,
                class: Some(_),
                ..
            } => vec![*yields],
            Kind::Map { key, value } => vec![*key, *value],
            Kind::Web(ty::Web::Uint8Array) => vec![Ty::NUMBER],
            Kind::Web(ty::Web::Headers) => vec![Ty::STRING, Ty::STRING],
            _ => Vec::new(),
        }
    }

    /// `symbol_takes` of a function: only `[Symbol.hasInstance]`, which
    /// `instanceof` asks.
    fn function_symbol(&self, field: &Field) -> Option<bool> {
        (&*field.name == expr::HAS_INSTANCE)
            .then(|| self.method_goes(field.ty, |ret| self.takes(ret, Ty::BOOLEAN)))
    }

    /// Whether a method of the library's goes where `want` is, one whose
    /// return `gives` says goes where a return does.
    fn method_goes(&self, want: Ty, gives: impl Fn(Ty) -> bool) -> bool {
        let any = |ty: Ty| {
            matches!(
                self.arena.kind(ty),
                Kind::Error | Kind::Unknown | Kind::NonNullish | Kind::NonPrimitive
            )
        };
        self.arena.parts(want).iter().any(|part| {
            any(*part)
                || match self.arena.kind(*part) {
                    Kind::Function(sig) => {
                        sig.ret == Ty::VOID
                            || self
                                .arena
                                .parts(sig.ret)
                                .iter()
                                .any(|ret| any(*ret) || gives(*ret))
                    }
                    _ => false,
                }
        })
    }

    /// `takes_in` of object types, one of them with an index signature at
    /// least. A field the target names is the source's, or optional: an
    /// index signature gives no field (tsc's TS2741). An index signature
    /// of the target takes what the source's index signatures that cover
    /// its keys read (tsc's `getApplicableIndexInfo`): those but the string
    /// one, all at once, else the string one. Where none covers them, an
    /// object type written as `{ … }` has one of what its fields and index
    /// signatures within those keys read; an `interface` has no index
    /// signature it was not given (tsc's TS2322).
    ///
    /// The source is what is of each of `sources` at once, an intersection
    /// of object types, as tsc reads one: a member is of each that has its
    /// key, all at once, optional or readonly only where each is; an index
    /// signature is each one's; and with no index signature covering a key,
    /// a member or index signature within it is each one's of that key at
    /// once.
    fn shapes_take(
        &self,
        target: &Kind,
        sources: &[Ty],
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        let (Some((tf, _, _)), Some(t)) = (target.shape(), target.keyed()) else {
            return false;
        };
        let mut shapes: Vec<(&[Field], &ty::Indexed)> = Vec::with_capacity(sources.len());
        for &source in sources {
            let kind = self.arena.kind(source);
            let (Some((sf, _, _)), Some(s)) = (kind.shape(), kind.keyed()) else {
                return false;
            };
            shapes.push((sf, s));
        }
        let interface = sources.iter().any(|&source| self.arena.is_declared(source));
        if t.keyed_indexes().is_empty() && self.shares_none(tf, sources) {
            return false;
        }
        let fields = tf.iter().all(|field| {
            let given: Vec<&Field> = sources
                .iter()
                .filter_map(|&source| self.arena.same_field(source, field))
                .collect();
            if given.is_empty() {
                return self.lacking_takes(field, loose);
            }
            let optional = given.iter().all(|given| given.optional);
            let readonly = given.iter().all(|given| given.readonly);
            let types: Vec<Ty> = given.iter().map(|given| given.ty).collect();
            (field.optional || !optional)
                && (field.readonly || !readonly || !strict)
                && match types.as_slice() {
                    [one] => self.takes_in(field.ty, *one, strict, loose),
                    all => self.all_take(field.ty, all, strict, loose),
                }
        });
        if !fields {
            return false;
        }
        let mut reads = |key: Keys, value: Ty| {
            let covering: Vec<Ty> = shapes
                .iter()
                .flat_map(|(_, s)| -> Vec<Index> {
                    match key {
                        Keys::String => Vec::new(),
                        Keys::Number => s.number.into_iter().collect(),
                        Keys::Symbol => s.symbol.into_iter().collect(),
                        Keys::Pattern(pattern) => s
                            .number
                            .filter(|_| pattern.is_number())
                            .into_iter()
                            .chain(
                                s.patterns
                                    .iter()
                                    .filter(|(p, _)| p.covers(pattern))
                                    .map(|(_, index)| *index),
                            )
                            .collect(),
                    }
                })
                .map(|index| index.value)
                .collect();
            let covering = if covering.is_empty() && !matches!(key, Keys::Symbol) {
                shapes
                    .iter()
                    .filter_map(|(_, s)| s.string.map(|index| index.value))
                    .collect()
            } else {
                covering
            };
            if !covering.is_empty() {
                return self.all_take(value, &covering, strict, loose);
            }
            if interface {
                return false;
            }
            // tsc's `membersRelatedToIndexer`: each field and index
            // signature of the source within the target's keys, those of
            // one key each one's at once.
            let mut within: Vec<Vec<Ty>> = Vec::new();
            let mut members: HashMap<(bool, &str), usize> = HashMap::new();
            let mut signatures: Vec<(Option<&Pattern>, usize)> = Vec::new();
            for (sf, s) in &shapes {
                for f in sf.iter().filter(|f| match key {
                    Keys::String => !f.symbol,
                    Keys::Number => !f.symbol && is_number_name(&f.name),
                    Keys::Symbol => f.symbol,
                    Keys::Pattern(pattern) => pattern.holds(f),
                }) {
                    // One object type names a key once.
                    if shapes.len() == 1 {
                        within.push(vec![f.ty]);
                        continue;
                    }
                    match members.entry((f.symbol, &f.name)) {
                        Entry::Occupied(at) => within[*at.get()].push(f.ty),
                        Entry::Vacant(at) => {
                            at.insert(within.len());
                            within.push(vec![f.ty]);
                        }
                    }
                }
                // A number index signature is the pattern `${number}`'s,
                // here none.
                let number = s.number.map(|index| (None, index));
                let patterns = s.patterns.iter().map(|(p, index)| (Some(p), *index));
                for (pattern, index) in number.into_iter().chain(patterns) {
                    let inside = match (key, pattern) {
                        (Keys::String, _) => true,
                        (Keys::Number, Some(p)) => p.is_number(),
                        (Keys::Pattern(wide), Some(p)) => wide.covers(p),
                        _ => false,
                    };
                    if !inside {
                        continue;
                    }
                    match signatures.iter().find(|(p, _)| *p == pattern) {
                        Some(&(_, at)) => within[at].push(index.value),
                        None => {
                            signatures.push((pattern, within.len()));
                            within.push(vec![index.value]);
                        }
                    }
                }
            }
            within.iter().all(|types| match types.as_slice() {
                [one] => self.takes_in(value, *one, strict, loose),
                all => self.all_take(value, all, strict, loose),
            })
        };
        t.string
            .is_none_or(|index| reads(Keys::String, index.value))
            && t.number
                .is_none_or(|index| reads(Keys::Number, index.value))
            && t.symbol
                .is_none_or(|index| reads(Keys::Symbol, index.value))
            && t.patterns
                .iter()
                .all(|(pattern, index)| reads(Keys::Pattern(pattern), index.value))
    }

    /// Whether `target` takes what reads as each of `values` at once, as
    /// tsc reads a key more than one index signature covers: as their
    /// intersection. One of them it takes will do; else each term of the
    /// intersection must go into `target`, by any type the term is of.
    fn all_take(&self, target: Ty, values: &[Ty], strict: bool, loose: &mut Vec<(Ty, Ty)>) -> bool {
        values
            .iter()
            .any(|&value| self.takes_in(target, value, strict, loose))
            || self.intersection(values).iter().all(|term| {
                term.iter()
                    .any(|&ty| self.takes_in(target, ty, strict, loose))
                    || self.parts_take(target, term, strict, loose)
            })
    }

    /// Whether `target` takes what is of each of `parts` at once, object
    /// types that may only together have what it wants: `{ a: number }`
    /// and `{ b: number }` go into `{ a: number; b: number }`.
    fn parts_take(
        &self,
        target: Ty,
        parts: &[Ty],
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        if parts.len() < 2 {
            return false;
        }
        let wanted = self.arena.kind(target);
        if let Kind::Union(options) = wanted {
            return options
                .iter()
                .any(|&option| self.parts_take(option, parts, strict, loose));
        }
        if !matches!(wanted, Kind::Record(_) | Kind::Indexed(_)) {
            return false;
        }
        let object =
            |&part: &Ty| matches!(self.arena.kind(part), Kind::Record(_) | Kind::Indexed(_));
        parts.iter().all(object) && self.shapes_take(wanted, parts, strict, loose)
    }

    /// What is of each of `values` at once, as a union of terms, each the
    /// types a value of that term is of together. Each part of a value
    /// meets each term: where one takes the other, as the narrower; where
    /// both are primitives neither takes, as nothing (`"a" & "b"`,
    /// `string & number`); else as both.
    /// Exact where the parts are primitives, and the same in any order.
    pub(super) fn intersection(&self, values: &[Ty]) -> Vec<Vec<Ty>> {
        let Some((&first, rest)) = values.split_first() else {
            return Vec::new();
        };
        let mut terms: Vec<Vec<Ty>> = self
            .arena
            .members(first)
            .into_iter()
            .map(|part| vec![part])
            .collect();
        for &value in rest {
            let parts = self.arena.members(value);
            let mut met: Vec<Vec<Ty>> = Vec::new();
            for term in &terms {
                for &part in &parts {
                    if let Some(term) = self.meet_part(term, part)
                        && !met.contains(&term)
                    {
                        met.push(term);
                    }
                }
            }
            terms = met;
        }
        terms
    }

    /// The term `term` of an intersection where `part` is wanted as well,
    /// or None where nothing is of both.
    fn meet_part(&self, term: &[Ty], part: Ty) -> Option<Vec<Ty>> {
        if term.iter().any(|&ty| self.takes(part, ty)) {
            return Some(term.to_vec());
        }
        // Two templates are never read as disjoint: tsc keeps
        // `` `a${string}` & `b${string}` `` as is, and writes it.
        let alone =
            |ty: Ty| self.arena.is_primitive(ty) && !matches!(self.arena.kind(ty), Kind::Meet(_));
        let primitive = alone(part);
        let template = matches!(self.arena.kind(part), Kind::Template(_));
        if term.iter().any(|&ty| {
            primitive
                && alone(ty)
                && !self.takes(ty, part)
                && !(template && matches!(self.arena.kind(ty), Kind::Template(_)))
        }) {
            return None;
        }
        let mut term: Vec<Ty> = term
            .iter()
            .copied()
            .filter(|&ty| !self.takes(ty, part))
            .collect();
        term.push(part);
        Some(term)
    }

    /// `takes_in` of an object type where `array`, an array of `elem`, is
    /// given. An array has a number index signature, `length` and its
    /// methods, and no string index signature. Where every field of the
    /// target is optional, the array must have one of them (tsc's TS2559).
    #[allow(clippy::too_many_arguments)]
    fn array_shape_takes(
        &self,
        target: &Kind,
        array: Ty,
        elem: Ty,
        readonly: bool,
        tuple: Option<&Tuple>,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        let (Some((fields, string, number)), Some(keyed)) = (target.shape(), target.keyed()) else {
            return false;
        };
        // An array has no key a string, symbol or template one wants, but
        // for `` `${number}` ``'s, which are its number index's.
        if string.is_some()
            || keyed.symbol.is_some()
            || !keyed
                .patterns
                .iter()
                .all(|(pattern, _)| pattern.is_number())
        {
            return false;
        }
        let numbers = number
            .into_iter()
            .chain(keyed.patterns.iter().map(|(_, index)| *index));
        for index in numbers {
            if !self.takes_in(index.value, elem, strict, loose) {
                return false;
            }
        }
        let method = |name: &str| {
            builtins::ARRAY_READ.contains(&name)
                || (!readonly && builtins::ARRAY_WRITE.contains(&name))
        };
        let mut shared = number.is_some() || !keyed.patterns.is_empty();
        for field in fields {
            let fits = if field.symbol {
                let fits = self.symbol_takes(array, field);
                shared |= fits.is_some();
                fits.unwrap_or(field.optional)
            } else if field.named("length") {
                shared = true;
                let length = tuple.map_or(Ty::NUMBER, |tuple| tuple.length);
                self.takes_in(field.ty, length, strict, loose)
            } else if let Some(tuple) = tuple.filter(|_| is_number_name(&field.name)) {
                // A tuple has a member for each place before its rest, as
                // `meets_fields` reads it, which may be missing only where
                // the place is optional; it has none for one at or past its
                // rest (`[number, ...string[], boolean]` has no `1`), which
                // only an optional field lets by, and which is no member it
                // shares with the object type.
                match field
                    .name
                    .parse::<usize>()
                    .ok()
                    .and_then(|at| tuple.member(at))
                {
                    Some((held, may_lack)) => {
                        shared = true;
                        (field.optional || !may_lack)
                            && self.takes_in(field.ty, held, strict, loose)
                    }
                    None => field.optional,
                }
            } else if let Some(member) = self.arena.member_of_array(array, &field.name) {
                // Held to what it takes and gives, as `meets` holds it: a
                // method's parameters either way, as TypeScript compares a
                // method's (`push` takes no `string` into a `number[]`).
                shared = true;
                self.takes_in(field.ty, member, false, loose)
            } else if method(&field.name) {
                // A method of an array of a type parameter, which has none
                // made (`Arena::member_of_array`), is a function, which
                // goes where one is wanted.
                shared = true;
                self.arena.parts(field.ty).iter().any(|part| {
                    matches!(
                        self.arena.kind(*part),
                        Kind::Function(_)
                            | Kind::Error
                            | Kind::Unknown
                            | Kind::NonNullish
                            | Kind::NonPrimitive
                    )
                })
            } else if is_number_name(&field.name) {
                // An array has no member a number names, so only an
                // optional field is let by, whatever its elements are: tsc
                // takes a `string[]` for `{ 1?: number; length: number }`.
                field.optional
            } else if builtins::OBJECT_UNTYPED.contains(&&*field.name) {
                // DECISION: let by, as `meets` lets it: the checker cannot
                // say whether the array's own goes there; tsc may yet
                // refuse it.
                shared = true;
                true
            } else {
                shared |= !field.optional || matches!(&*field.name, "toString" | "toLocaleString");
                self.lacking_takes(field, loose)
            };
            if !fits {
                return false;
            }
        }
        shared || fields.is_empty()
    }

    /// `takes_in` of a tuple where one is wanted: as many elements as it
    /// requires and no more than it allows, each where its place's goes,
    /// an optional one only where that may be missing, and a mutable one
    /// held to its own types as a mutable array is (`ts-variance`).
    fn tuple_takes(&self, t: &Tuple, s: &Tuple, strict: bool, loose: &mut Vec<(Ty, Ty)>) -> bool {
        if (!t.readonly && s.readonly) || !t.holds_count(s) {
            return false;
        }
        s.elems.iter().enumerate().all(|(at, elem)| {
            let Some(want) = t.place_of(at, s.elems.len()) else {
                return false;
            };
            (want.place != ty::Place::Required || elem.place == ty::Place::Required)
                && self.takes_in(want.ty, elem.ty, strict, loose)
                && (t.readonly || !strict || self.takes_in(elem.ty, want.ty, strict, loose))
        })
    }

    /// `takes_in` of an object type where a string, a number, a boolean or
    /// a symbol is given: by the members of its apparent type (`String`'s
    /// `length` and methods, `Symbol`'s `description`, `toString` and
    /// `valueOf`), as TypeScript compares it. A string's number index
    /// gives a string; it has no string or symbol index, and no member
    /// named by a number. A method goes where a function does, as an
    /// array's does: `meets` holds it to its signature where the value is
    /// given whole. Where every field is optional, it must have one of
    /// them (tsc's TS2559).
    fn primitive_shape_takes(
        &self,
        target: &Kind,
        source: Ty,
        strict: bool,
        loose: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        use builtins::Primitive as P;
        let (Some((fields, string, number)), Some(keyed)) = (target.shape(), target.keyed()) else {
            return false;
        };
        let symbol = matches!(self.arena.kind(source), Kind::Symbol);
        let primitive = match self.arena.kind(source) {
            Kind::String | Kind::Str(_) | Kind::Template(_) | Kind::Color => P::String,
            Kind::Number | Kind::Num(_) => P::Number,
            _ => P::Boolean,
        };
        let text = primitive == P::String;
        if string.is_some()
            || keyed.symbol.is_some()
            || !keyed
                .patterns
                .iter()
                .all(|(pattern, _)| text && pattern.is_number())
        {
            return false;
        }
        let numbers: Vec<Index> = number
            .into_iter()
            .chain(keyed.patterns.iter().map(|(_, index)| *index))
            .collect();
        if !numbers.is_empty()
            && !(text
                && numbers
                    .iter()
                    .all(|index| self.takes_in(index.value, Ty::STRING, strict, loose)))
        {
            return false;
        }
        let untyped: &[&str] = match primitive {
            P::String => builtins::STRING_UNTYPED,
            P::Number | P::Boolean => &[],
        };
        let mut shared = !numbers.is_empty();
        for field in fields {
            let name = &*field.name;
            let fits = if field.symbol {
                let fits = self.symbol_takes(source, field);
                shared |= fits.is_some();
                fits.unwrap_or(field.optional)
            } else if symbol {
                // lib's `Symbol`: a readonly `description` that may be
                // missing, `toString` and a `valueOf` that gives the symbol,
                // besides any object's `toLocaleString` and the rest.
                shared |= !field.optional || matches!(name, "description" | "toString" | "valueOf");
                match name {
                    // A field that may be missing takes a missing description.
                    "description" => {
                        self.takes_in(field.ty, Ty::STRING, strict, loose)
                            && (field.optional
                                || self.takes_in(field.ty, Ty::UNDEFINED, strict, loose))
                    }
                    "valueOf" => self
                        .arena
                        .value_of(source)
                        .is_some_and(|own| self.takes_in(field.ty, own, false, loose)),
                    _ => self.lacking_takes(field, loose),
                }
            } else if text && name == "length" {
                shared = true;
                self.takes_in(field.ty, Ty::NUMBER, strict, loose)
            } else if name == "valueOf"
                && let Some(own) = self.arena.value_of(source)
            {
                shared = true;
                self.takes_in(field.ty, own, false, loose)
            } else if builtins::primitive_method(primitive, name) {
                // lib's `Boolean` has a `valueOf` alone: its `toString` is
                // any object's, and no member it shares.
                shared |= !field.optional || primitive != P::Boolean;
                // Held to the method's own signature, as tsc holds
                // `{ toFixed: () => number }` to `toFixed`: its parameters
                // either way, as `meets` compares a method's.
                let receiver = match primitive {
                    P::String => Ty::STRING,
                    P::Number => Ty::NUMBER,
                    P::Boolean => Ty::BOOLEAN,
                };
                let method = self
                    .arena
                    .member_of_primitive(receiver, name)
                    .unwrap_or_else(|| self.arena.to_string());
                self.takes_in(field.ty, method, false, loose)
            } else if untyped.contains(&name) {
                // DECISION: let by, as `meets` lets it.
                shared = true;
                true
            } else {
                shared |= !field.optional;
                self.lacking_takes(field, loose)
            };
            if !fits {
                return false;
            }
        }
        shared || fields.is_empty()
    }

    /// Whether the hole `given` of a template goes into the hole `hole` of
    /// another: the same one, any into `${string}`, a type parameter where
    /// it goes itself, a hole of the same case where what is in it does, and
    /// a type parameter where all that it extends is of the hole.
    fn hole_takes(
        &self,
        hole: &Piece,
        given: &Piece,
        strict: bool,
        put: &mut Vec<(Ty, Ty)>,
    ) -> bool {
        match (hole, given) {
            (Piece::String, _) => true,
            _ if hole == given => true,
            (Piece::Hole(target), Piece::Hole(source)) => {
                self.takes_in(*target, *source, strict, put)
            }
            (Piece::Cased(case, inside), Piece::Cased(given_case, given)) if case == given_case => {
                self.hole_takes(inside, given, strict, put)
            }
            (Piece::Number | Piece::BigInt | Piece::Cased(..), Piece::Hole(source)) => {
                self.hole_holds(hole, *source)
            }
            _ => false,
        }
    }

    /// Whether every string of `ty`, what a hole of a type parameter or of
    /// an intersection is of, is of the `${number}`, `${bigint}` or cased
    /// hole `hole`. As tsc has it, a template (`` `${number}` ``) is held to
    /// a cased hole alone.
    fn hole_holds(&self, hole: &Piece, ty: Ty) -> bool {
        let ty = self.arena.bound(ty);
        self.arena
            .parts(ty)
            .iter()
            .all(|part| match self.arena.kind(*part) {
                Kind::Never => true,
                Kind::Str(text) => takes_text(hole, text),
                // `${1}` is the text `1`, which is of `Uppercase<string>`
                // and is no `${bigint}`, though a string `1` is one.
                Kind::Num(bits) if matches!(hole, Piece::Cased(..)) => {
                    takes_text(hole, &number_key(f64::from_bits(*bits)))
                }
                Kind::Number | Kind::Num(_) | Kind::Enum { .. } | Kind::Key { .. } => {
                    *hole == Piece::Number
                }
                Kind::Boolean => takes_text(hole, "true") && takes_text(hole, "false"),
                Kind::Bool(true) => takes_text(hole, "true"),
                Kind::Bool(false) => takes_text(hole, "false"),
                Kind::Null => takes_text(hole, "null"),
                Kind::Undefined => takes_text(hole, "undefined"),
                Kind::Template(pattern) => {
                    matches!(hole, Piece::Cased(..))
                        && Pattern(Box::new([hole.clone()])).covers(pattern)
                }
                Kind::Meet(parts) => parts.iter().any(|part| self.hole_holds(hole, *part)),
                _ => false,
            })
    }

    /// What each type parameter of the generic function `s` stands for
    /// where the function `t` is wanted: what `t`'s parameters give for
    /// it, else what its return does (not a `void` one, which takes any
    /// return), the one of those that takes the others; what it `extends`
    /// where that does not meet it; the error, which lets by, where they
    /// give nothing or nothing that takes the rest.
    ///
    /// DECISION: what a template's hole reads that the checker has no type
    /// of yet, and none can be made here, is let by too.
    fn settle(&self, t: &Sig, s: &Sig, put: &mut Vec<(Ty, Ty)>) -> Vec<(Ty, Ty)> {
        if s.generics.is_empty() {
            return Vec::new();
        }
        let mut from_params = Vec::new();
        for (at, given) in s.params.iter().enumerate() {
            if let Some(wanted) = t.params.get(at).map(|p| p.ty).or(t.rest) {
                self.infer(given.ty, wanted, &mut from_params);
            }
        }
        let mut from_ret = Vec::new();
        if t.ret != Ty::VOID {
            self.infer(s.ret, t.ret, &mut from_ret);
        }
        let mut settled: Vec<(Ty, Ty)> = Vec::with_capacity(s.generics.len());
        for &param in s.generics.iter() {
            let ty = |given: &Given| match given {
                Given::Ty(ty) => Some(*ty),
                Given::Made(kind) => self.arena.known(kind),
            };
            let of = |found: &[(Ty, Given)]| -> Vec<Ty> {
                found
                    .iter()
                    .filter(|(p, _)| *p == param)
                    .map(|(_, given)| ty(given).unwrap_or(Ty::ERROR))
                    .filter(|ty| *ty != Ty::ERROR)
                    .collect()
            };
            let unknown = |found: &[(Ty, Given)]| {
                found
                    .iter()
                    .any(|(p, given)| *p == param && ty(given).is_none())
            };
            if unknown(&from_params) || unknown(&from_ret) {
                settled.push((param, Ty::ERROR));
                continue;
            }
            let mut candidates = of(&from_params);
            if candidates.is_empty() {
                candidates = of(&from_ret);
            }
            let widest = candidates
                .iter()
                .copied()
                .find(|c| candidates.iter().all(|other| self.takes(*c, *other)));
            let ty = match (widest, self.arena.kind(param)) {
                (Some(ty), Kind::Param { constraint, .. }) => {
                    let depth = put.len();
                    put.extend(settled.iter().copied());
                    let meets = self.takes_in(*constraint, ty, true, put);
                    put.truncate(depth);
                    if meets { ty } else { *constraint }
                }
                (Some(ty), _) => ty,
                (None, _) => Ty::ERROR,
            };
            settled.push((param, ty));
        }
        settled
    }

    /// The readonly member of `given` that `target` would let be written,
    /// but in the pairs `seen`: a type may refer to itself.
    fn readonly_given(
        &self,
        target: Ty,
        given: Ty,
        seen: &mut HashSet<(Ty, Ty)>,
    ) -> Option<String> {
        let (Kind::Record(wanted), Kind::Record(_)) =
            (self.arena.kind(target), self.arena.kind(given))
        else {
            return None;
        };
        if !seen.insert((target, given)) {
            return None;
        }
        wanted.iter().find_map(|field| {
            let f = self.arena.same_field(given, field)?;
            if f.readonly && !field.readonly {
                Some(f.name.to_string())
            } else {
                self.readonly_given(field.ty, f.ty, seen)
            }
        })
    }

    /// Whether what variance alone refuses of `given`, where `target` is
    /// wanted, is a function's parameter rather than an array's element. No
    /// pair in `seen` is asked again: a type may refer to itself.
    fn variance_in_function(&self, target: Ty, given: Ty, seen: &mut HashSet<(Ty, Ty)>) -> bool {
        match (self.arena.kind(target), self.arena.kind(given)) {
            (Kind::Function(_), _) => true,
            (Kind::Record(wanted), Kind::Record(_)) => {
                seen.insert((target, given))
                    && wanted.iter().any(|field| {
                        self.arena.same_field(given, field).is_some_and(|f| {
                            !self.takes(field.ty, f.ty)
                                && self.variance_in_function(field.ty, f.ty, seen)
                        })
                    })
            }
            (Kind::Array { elem: te, .. }, Kind::Array { elem: se, .. }) => {
                seen.insert((target, given))
                    && self.takes(*te, *se)
                    && self.variance_in_function(*te, *se, seen)
            }
            _ => false,
        }
    }

    fn object_takes(&self, target: u32, source: u32) -> bool {
        let wanted = &self.objs[target as usize];
        if let Obj::Native(ty) = wanted
            && matches!(self.c.types.oracle.name(*ty), "QtObject" | "Object")
        {
            return true;
        }
        let chain = self.chain(source);
        // A file that is its template as a type takes what the template
        // does: every button goes where a style's `AbstractButton` is
        // wanted, though none is built on that file.
        chain.contains(wanted)
            || matches!(wanted, Obj::Native(ty)
                if self.c.types.oracle.template(*ty)
                    .is_some_and(|of| chain.contains(&Obj::Native(of))))
    }

    /// Why the element read by `x[key]` at `span` may be undefined, where
    /// the read says why.
    fn index_why(&self, span: Span) -> Option<Undefined> {
        self.indexed
            .as_ref()
            .filter(|(at, _)| *at == span)
            .map(|(_, why)| why.clone())
    }

    /// Reports `text`, read by `x[key]` and which may be undefined as
    /// `why` says, where only what it is when it is there is wanted.
    fn read_undefined(&mut self, text: &str, why: &Undefined, span: Span) {
        match why {
            // tsc refuses it without `noUncheckedIndexedAccess` too: it is
            // any value that may be undefined, as `x.a` is.
            Undefined::Optional(names) => self.report(
                Code::TsAssignType,
                format!("`{text}` may be undefined, as {names}: compare it with `undefined` first"),
                span,
            ),
            Undefined::Key | Undefined::Past => {
                let why = match why {
                    Undefined::Key => "the object may not have the key",
                    _ => "an index may be past the end",
                };
                self.report(
                    Code::TsIndexUndefined,
                    format!("`{text}` may be undefined, as {why}: check it first"),
                    span,
                );
            }
        }
    }

    /// Reports what has no type, and how to give it one.
    pub(super) fn untyped(&mut self, what: &str, fix: &str, span: Span) -> Ty {
        self.report(Code::TsNoAny, format!("`{what}` has no type: {fix}"), span);
        Ty::ERROR
    }

    /// tsc's TS2493: `what` reads the tuple `shown` at `index`, past its
    /// last place. tsc reads it as `undefined`, so what it goes into is
    /// held to that.
    pub(super) fn past_end(&mut self, what: &str, shown: &str, index: &str, span: Span) -> Ty {
        self.report(
            Code::TsIndexUndefined,
            format!("`{what}` is past the end: `{shown}` has no element at index {index}"),
            span,
        );
        Ty::UNDEFINED
    }

    /// Reports a value of type `given`, written at `span`, going where
    /// `name`, of type `target` said as `word`, is: by the rule that
    /// refuses it.
    fn check_assign(&mut self, name: &str, target: Ty, word: &str, given: Ty, span: Span) {
        self.check_assign_at(name, target, word, given, span, span);
    }

    /// `check_assign`, said at `at`: a declaration's name or an
    /// assignment's target, where TypeScript says it, even where it is what
    /// the value reads (an index past the end) that does not fit.
    pub(super) fn check_assign_at(
        &mut self,
        name: &str,
        target: Ty,
        word: &str,
        given: Ty,
        span: Span,
        at: Span,
    ) {
        let by_members = self.goes_by_members(target, given);
        let taken = match by_members {
            Some(met) => met,
            None => self.takes(target, given),
        };
        if taken || self.names_a_state(target, given) {
            return;
        }
        if let Some(why) = self.index_why(span) {
            let defined = self.arena.without_undefined(given);
            if self.takes(target, defined) {
                // Said where the value goes, as tsc says it; the message
                // names the read.
                let text = self.text(span);
                self.read_undefined(text, &why, at);
                return;
            }
        }
        let (word, given_word) = self.told_apart(target, word.to_string(), given);
        let word = word.as_str();
        // An array an object type's members refuse is no matter of
        // variance, whatever `takes` lets by loosely.
        if by_members.is_none() && self.takes_as(target, given, false) {
            let functions = matches!(
                (self.arena.kind(target), self.arena.kind(given)),
                (Kind::Function(_), Kind::Function(_))
            );
            let (word, given_word) = if functions {
                let display = |ty| format!("`{}`", self.arena.display(ty, &|o| self.obj_name(o)));
                (display(target), display(given))
            } else {
                (word.to_string(), given_word)
            };
            if let Some(member) = self.readonly_given(target, given, &mut HashSet::new()) {
                self.report(
                    Code::TsReadonly,
                    format!(
                        "`{name}` may have its `{member}` written; this gives it one whose `{member}` is readonly: build a new object, or make the place readonly"
                    ),
                    at,
                );
                return;
            }
            let why = if self.variance_in_function(target, given, &mut HashSet::new()) {
                "and a function must take everything its place may be given"
            } else {
                "and a mutable array holds only its own type: copy it, or make the place readonly"
            };
            self.report(
                Code::TsVariance,
                format!("`{name}` is {word}; this gives it {given_word}, {why}"),
                at,
            );
            return;
        }
        if self.arena.is_interface(given) {
            let interface = self.arena.display(given, &|o| self.obj_name(o));
            let kind = self.arena.kind(given).clone();
            let plain = self.arena.intern(kind);
            if self.takes(target, plain) {
                self.report(
                    Code::TsAssignType,
                    format!(
                        "`{name}` is {word}; this gives it the interface `{interface}`, which has no index signature: declare it with `type`, or write one in it"
                    ),
                    at,
                );
                return;
            }
        }
        if let Some((field, want, got)) = self.field_refused(target, given) {
            let want_word = self.word(want);
            let message = match got {
                Some(got) => {
                    let (want, got) = self.told_apart(want, want_word, got);
                    format!("`{name}.{field}` is {want}; this gives it {got}")
                }
                None => format!("`{name}.{field}` is {want_word}, and this leaves it out"),
            };
            self.report(Code::TsAssignType, message, at);
            return;
        }
        if let Some((index, want, got)) = self.element_refused(target, given) {
            let want_word = self.word(want);
            let (want, got) = self.told_apart(want, want_word, got);
            self.report(
                Code::TsAssignType,
                format!("`{name}[{index}]` is {want}; this gives it {got}"),
                at,
            );
            return;
        }
        self.report(
            Code::TsAssignType,
            format!("`{name}` is {word}; this gives it {given_word}"),
            at,
        );
    }

    /// For a tuple given where a tuple of as many elements goes, the first
    /// element the place does not take: its index, what the place wants
    /// there, and what is given. None where the lengths do not fit, which
    /// is said of the whole tuple. Either is said where the whole is, as
    /// tsc says it: an element of a literal it elaborates is said there
    /// first (`elaborate_array`).
    fn element_refused(&mut self, target: Ty, given: Ty) -> Option<(usize, Ty, Ty)> {
        let (Kind::Tuple(want), Kind::Tuple(got)) =
            (self.arena.kind(target), self.arena.kind(given))
        else {
            return None;
        };
        let (want, got) = ((**want).clone(), (**got).clone());
        if got.required() < want.required()
            || want
                .most()
                .is_some_and(|most| got.most().is_none_or(|given| given > most))
        {
            return None;
        }
        for (at, elem) in got.elems.iter().enumerate() {
            let (wanted, _) = want.at(at)?;
            let wanted = self.arena.union(wanted);
            if !self.takes(wanted, elem.ty) {
                return Some((at, wanted, elem.ty));
            }
        }
        None
    }

    /// For an object given where one of another object type goes, the
    /// first field of the place it does not fill: its name, its type, and
    /// what is given for it, if anything.
    fn field_refused(&self, target: Ty, given: Ty) -> Option<(Box<str>, Ty, Option<Ty>)> {
        // An intersection's own first, whose members are all of its types'.
        let parts = self.arena.met_parts(target).unwrap_or_default();
        std::iter::once(&target)
            .chain(parts)
            .find_map(|part| self.field_refused_by(*part, given))
    }

    /// `field_refused`, of the object type `target`'s own members.
    fn field_refused_by(&self, target: Ty, given: Ty) -> Option<(Box<str>, Ty, Option<Ty>)> {
        let (Some((want, ..)), Some(_)) = (
            self.arena.kind(target).shape(),
            self.arena.kind(given).shape(),
        ) else {
            return None;
        };
        for field in want.iter() {
            let own = self.arena.same_field(given, field).map(|own| own.ty);
            // One it leaves out is what every object has of the name.
            let inherited = || match field.symbol {
                true => None,
                false => self.arena.object_given(&field.name),
            };
            match own.or_else(inherited) {
                Some(got) if !self.takes(field.ty, got) => {
                    return Some((field.name.clone(), field.ty, Some(got)));
                }
                None if !field.optional => return Some((field.name.clone(), field.ty, None)),
                _ => {}
            }
        }
        None
    }

    /// `want`, said as `want_word`, and `got` in a message's words, or
    /// both written out as TypeScript writes them where words would not
    /// tell them apart: literal types say nothing in words ("a string" for
    /// `"todo"` and `"todo" | "doing"` alike), nor do two objects, so a
    /// place of literals, and one whose words are the given value's, is
    /// written out with what it is given.
    fn told_apart(&self, want: Ty, want_word: String, got: Ty) -> (String, String) {
        let got_word = self.word(got);
        // "a string or a function" said to "a function" tells nothing
        // apart either.
        let alike = got_word == want_word
            || self
                .arena
                .members(want)
                .into_iter()
                .any(|part| self.word(part) == got_word);
        if !alike && !self.has_literal(want) {
            return (want_word, got_word);
        }
        let display = |ty| format!("`{}`", self.arena.display(ty, &|o| self.obj_name(o)));
        (display(want), display(got))
    }

    /// Whether `ty` has a string or number literal among its parts.
    fn has_literal(&self, ty: Ty) -> bool {
        self.arena
            .members(ty)
            .into_iter()
            .any(|part| matches!(self.arena.kind(part), Kind::Str(_) | Kind::Num(_)))
    }
}

/// A QML type name without its module: `QtQml.real` is `real`.
fn plain(written: &str) -> &str {
    match written.rsplit_once('.') {
        Some((module, name))
            if module.starts_with(|c: char| c.is_ascii_uppercase())
                && name.starts_with(|c: char| c.is_ascii_lowercase()) =>
        {
            name
        }
        _ => written,
    }
}

/// The type of a QML value type that is a TypeScript primitive.
fn primitive(written: &str) -> Option<Ty> {
    Some(match written {
        "bool" | "boolean" => Ty::BOOLEAN,
        "int" | "uint" | "real" | "double" | "number" | "qreal" | "float" | "qint64"
        | "qlonglong" | "quint64" | "qulonglong" | "short" | "ushort" | "uchar" => Ty::NUMBER,
        "string" | "QString" | "url" | "QUrl" => Ty::STRING,
        "color" | "QColor" => Ty::COLOR,
        // A QVariantMap is written as an object and a QVariantList as an
        // array, and what they hold is anything. dts.rs declares them
        // `unknown`, and the checker says what the declarations say, so a
        // member read off one (`font.features.tnum`) is let by in both.
        "var" | "variant" | "unknown" | "QVariant" | "QJSValue" | "QVariantMap"
        | "QVariantList" => Ty::UNKNOWN,
        // DECISION: TYPES.md has no `date`: what holds one is let by.
        "date" | "QDateTime" | "QDate" | "QTime" => Ty::ERROR,
        _ => return None,
    })
}

fn param(name: &str, ty: Ty) -> Param {
    Param {
        name: name.into(),
        ty,
        optional: false,
        written: None,
    }
}

/// The keys an index signature of a target is for, in `shapes_take`.
#[derive(Clone, Copy)]
enum Keys<'p> {
    String,
    Number,
    Symbol,
    Pattern(&'p Pattern),
}

#[cfg(test)]
mod tests {
    use ljos_front::QtTypeOracle;
    use ljos_front::scope::Tree;
    use ljos_syntax::Allocator;

    use super::super::Lines;
    use super::*;
    use crate::Project;

    /// The order `functions` reads functions in, given what each calls.
    fn read_order(after: &[Vec<usize>]) -> Vec<usize> {
        let mut state = vec![Reading::New; after.len()];
        let mut order = Vec::new();
        for at in 0..after.len() {
            read_first(at, after, &mut state, &mut order);
        }
        order
    }

    #[test]
    fn a_function_is_read_after_what_it_calls_and_a_cycle_in_the_order_written() {
        // 0 calls 1 and 2, 1 calls 0 back, 3 calls 2: 1 is read first, as
        // the cycle is entered at 0, and 2 once only.
        assert_eq!(
            read_order(&[vec![1, 2], vec![0], vec![], vec![2]]),
            [1, 2, 0, 3]
        );
    }

    #[test]
    fn a_long_chain_of_calls_is_read_without_a_frame_for_each() {
        // A test thread's stack is 2 MiB; a frame per function would not
        // hold this chain.
        let n = 1_000_000;
        let after: Vec<Vec<usize>> = (0..n)
            .map(|at| if at + 1 < n { vec![at + 1] } else { Vec::new() })
            .collect();
        assert!(read_order(&after).into_iter().eq((0..n).rev()));
    }

    /// The `ts-is-binding` findings in the module `source`, read as
    /// [`crate::check_modules`] reads one: through the desugar, so the map of what
    /// it wrote is the compiler's own. Each is as the checker made it,
    /// before the report says one a place, as (line, column, the text at
    /// its span, message), in the order of the file.
    fn is_bindings(source: &str) -> Vec<(usize, usize, String, String)> {
        findings(source, Code::TsIsBinding)
    }

    /// The findings of `code` in the module `source`, as [`is_bindings`]
    /// reads them.
    fn findings(source: &str, code: Code) -> Vec<(usize, usize, String, String)> {
        let mut project = Project::new(QtTypeOracle);
        project.add_script("pick.lts", source);
        let allocator = Allocator::default();
        let root = allocator.alloc_str("import \"pick.lts\" as M0\nQtObject {}\n");
        let ljos_syntax::Lowered {
            text, parsed, map, ..
        } = ljos_syntax::parse_lowered(&allocator, root);
        let types = Types::new(&project.front, &project.oracle, "");
        let tree = Tree::analyze(&parsed.document, types, &mut Vec::new());
        let lines = Lines::lowered(root, map);
        let mut compiler = Compiler::new(&project, "", root, text, lines, types, &tree);
        let modules = modules(&allocator, &project, "", &parsed.document, false);
        assert_eq!(modules.len(), 1, "the root reaches the module");
        let mut found: Vec<_> = module_findings(&mut compiler, &modules)
            .into_iter()
            .filter(|(_, found, _, _)| *found == code)
            .map(|(at, _, message, span)| {
                let module = &modules[at];
                let span = module.map.span(span);
                let (start, end) = (span.start as usize, span.end as usize);
                let before = &module.original[..start];
                let line = before.matches('\n').count() + 1;
                let column = start - before.rfind('\n').map_or(0, |at| at + 1) + 1;
                (
                    line,
                    column,
                    module.original[start..end].to_string(),
                    message,
                )
            })
            .collect();
        // In the order of the file, not of the checker's walk.
        found.sort();
        found
    }

    /// The members an object literal writes twice, for spellings of a name
    /// the scenarios leave out, held to TypeScript 7.0.2's verdict: the
    /// column in the literal and the number of what it says there (TS1117,
    /// TS1118 or TS1119 where it says TS2300 too). A key named by a
    /// constant is declared after the others, and one TypeScript only
    /// reads the text of never is.
    #[test]
    fn a_member_written_twice_is_said_where_typescript_says_it() {
        type Said = &'static [(usize, u16)];
        const LITERALS: [(&str, Said); 51] = [
            ("{ a() { }, [key]: 1 }", &[(3, 2300), (12, 1119)]),
            ("{ [key]: 1, a() { } }", &[(3, 2300), (13, 1119)]),
            ("{ a: 1, [key]() { } }", &[(3, 2300), (9, 1119)]),
            ("{ [key]() { }, [key]() { } }", &[(16, 2300)]),
            (
                "{ a: 1, [key]() { }, [key]: 2 }",
                &[(3, 2300), (9, 1119), (22, 2300)],
            ),
            (
                "{ get a() { return 1 }, get [key]() { return 1 } }",
                &[(7, 2300), (29, 1118)],
            ),
            ("{ get a() { return 1 }, set [key](x: number) { } }", &[]),
            (
                "{ get [key]() { return 1 }, a() { }, set a(x: number) { } }",
                &[(7, 2300), (29, 1119), (42, 2300)],
            ),
            ("{ a: 1, [held.key]: 2 }", &[(9, 1117)]),
            ("{ a: 1, [(\"a\")]: 2 }", &[(9, 1117)]),
            ("{ [(\"a\")]() { }, a: 1 }", &[(18, 1119)]),
            ("{ a: 1, [\"a\" as const]: 2 }", &[(9, 1117)]),
            ("{ a: 1, [`${key}`]: 2 }", &[(9, 1117)]),
            ("{ a: 1, [/* [ */ key /* ] */]: 2 }", &[(9, 1117)]),
            (
                "{ get /* [ */ [key]() { return 1 }, get [key]() { return 1 } }",
                &[(15, 2300), (41, 1118)],
            ),
            ("{ a: 1, [either]: 2 }", &[]),
            ("{ a: 1, [one]: 2 }", &[]),
            ("{ 1: 1, [one]: 2 }", &[(9, 1117)]),
            ("{ a: 1, [name()]: 2 }", &[(9, 1117)]),
            ("{ [name()]() { }, a: 1 }", &[(19, 1119)]),
            ("{ a: 1, [held[\"key\"]]: 2 }", &[(9, 1117)]),
            ("{ a: 1, [key!]: 2 }", &[(9, 1117)]),
            ("{ a: 1, [key satisfies string]: 2 }", &[(9, 1117)]),
            ("{ ab: 1, [`${key}b`]: 2 }", &[(10, 1117)]),
            ("{ a: 1, [`a${text}`]: 2 }", &[]),
            ("{ a: 1, [text]: 2 }", &[]),
            ("{ \"-0\": 1, [-0]: 2 }", &[(12, 1117)]),
            ("{ 0: 1, [-0]: 2 }", &[]),
            ("{ 1: 1, [+1]: 2 }", &[(9, 1117)]),
            ("{ __proto__: 1, \"__proto__\": 2 }", &[(17, 1117)]),
            (
                "{ async *a() { }, get a() { return 1 }, a: 1 }",
                &[(10, 2300), (23, 1119), (41, 2300)],
            ),
            ("{ a: 1, [`${one}`]: 2 }", &[]),
            ("{ 1: 1, [`${one}`]: 2 }", &[]),
            ("{ a: 1, [`${held.key}`]: 2 }", &[]),
            ("{ a: 1, [`${key as \"a\"}`]: 2 }", &[]),
            ("{ a: 1, [`${name()}`]: 2 }", &[]),
            ("{ a: 1, [`${(key)}`]: 2 }", &[(9, 1117)]),
            ("{ aa: 1, [`${key + key}`]: 2 }", &[(10, 1117)]),
            ("{ a: (either = \"a\"), [either]: 2 }", &[(22, 1117)]),
            ("{ a: (either = \"b\"), [either]: 2 }", &[]),
            ("{ [either]: (either = \"a\"), a: 2 }", &[]),
            ("{ a: 1, [(either = \"a\")]: 2 }", &[(9, 1117)]),
            ("{ a: 1, c: text && (either = \"a\"), [either]: 2 }", &[]),
            (
                "{ a: 1, c: ((either = \"a\"), 1), [either]: 2 }",
                &[(33, 1117)],
            ),
            ("{ a: 1, c: () => (either = \"a\"), [either]: 2 }", &[]),
            (
                "{ b: 1, c: (either &&= \"b\"), [either]: 2 }",
                &[(30, 1117)],
            ),
            (
                "{ a: (either = \"a\"), c: (either ||= \"b\"), [either]: 2 }",
                &[],
            ),
            (
                "{ a: (either = \"a\"), c: (text ||= (either = \"b\")), [either]: 2 }",
                &[],
            ),
            (
                "{ a: (either = \"a\"), c: (text &&= (either = \"b\")), [either]: 2 }",
                &[],
            ),
            (
                "{ b: (either = \"b\"), c: (text ??= (either = \"b\")), [either]: 2 }",
                &[(52, 1117)],
            ),
            ("{ [text]: 1, a: 1, a: 2 }", &[(20, 1117)]),
        ];
        for (literal, said) in LITERALS {
            let source = format!(
                "const key = \"a\"\n\
                 export function read(held: {{ readonly key: \"a\" }}, either: \"a\" | \"b\", name: () => \"a\", one: 1, text: string) {{\n\
                 return (\n{literal}\n)\n}}\n"
            );
            let mut found: Vec<(usize, u16)> = findings(&source, Code::TsDuplicateMember)
                .into_iter()
                .map(|(_, column, _, message)| {
                    let number = match message.as_str() {
                        "An object literal cannot have multiple properties with the same name." => {
                            1117
                        }
                        "An object literal cannot have multiple get/set accessors with the same name." => {
                            1118
                        }
                        "An object literal cannot have property and accessor with the same name." => {
                            1119
                        }
                        _ => 2300,
                    };
                    (column, number)
                })
                .collect();
            // A literal read twice is said once, by the report.
            found.dedup();
            assert_eq!(found, said, "{literal}");
        }
    }

    /// A table's members are found by name (`Arena::position`, `Members`)
    /// where a few are looked through: what is said is the same however
    /// many there are.
    #[test]
    fn a_table_of_members_is_held_to_what_a_few_are() {
        for more in [0, 12, 13, 14, 40] {
            let wants: String = (0..more).map(|at| format!("m{at}: number; ")).collect();
            let gives: String = (0..more).map(|at| format!("m{at}: {at}, ")).collect();
            let source = format!(
                "type Table = {{ {wants}a: number; b: string }}\n\
                 const given = {{ {gives}a: 1, b: \"b\" }}\n\
                 export const right: Table = given\n\
                 export const again: Table = {{ ...given, a: 1, a: 2, b: \"b\" }}\n\
                 export const over: Table = {{ a: 1, a: 2, ...given }}\n\
                 export const short: Table = {{ {gives}a: 1 }}\n\
                 export const wrong: Table = {{ {gives}a: 1, b: 2 }}\n\
                 export const extra: Table = {{ {gives}a: 1, b: \"b\", c: 1 }}\n"
            );
            let said = |code: Code| -> Vec<(usize, String)> {
                let mut found: Vec<(usize, String)> = findings(&source, code)
                    .into_iter()
                    .map(|(line, _, text, _)| (line, text))
                    .collect();
                found.dedup();
                found
            };
            let at = |line: usize, text: &str| (line, text.to_string());
            assert_eq!(
                said(Code::TsDuplicateMember),
                [at(4, "a"), at(5, "a")],
                "{more} more"
            );
            assert_eq!(said(Code::TsOverwritten), [at(5, "a")], "{more} more");
            assert_eq!(
                said(Code::TsAssignType),
                [at(6, "short"), at(7, "b"), at(8, "c")],
                "{more} more"
            );
        }
    }

    /// What each place that asks a wide type for a member by name says is
    /// what it says of a narrow one: a literal held to an interface as wide,
    /// `satisfies`, one interface to another, an index signature, a read, a
    /// write, a pattern, and a list held to a wide union.
    #[test]
    fn an_interface_is_asked_for_its_members_however_many_there_are() {
        for more in [0, 12, 13, 14, 40] {
            let wants: String = (0..more).map(|at| format!("m{at}: number; ")).collect();
            let gives: String = (0..more).map(|at| format!("m{at}: {at}, ")).collect();
            let names: String = (0..more).map(|at| format!("\"m{at}\" | ")).collect();
            let source = format!(
                "interface Table {{ {wants}a: number; readonly b: string; c?: number }}\n\
                 interface Other {{ {wants}a: number; b: number }}\n\
                 interface Generic<T> {{ {wants}a: T; b: string }}\n\
                 type Alias<T> = {{ {wants}a: T; b: string }}\n\
                 type Name = {names}\"a\" | \"b\"\n\
                 export const right: Table = {{ {gives}a: 1, b: \"b\" }}\n\
                 export const wrong: Table = {{ {gives}a: 1, b: 2 }}\n\
                 export const short = {{ {gives}a: 1 }} satisfies Table\n\
                 export const other = (o: Other): Table => o\n\
                 const given = {{ {gives}a: 1, b: \"b\" }}\n\
                 export const index: {{ [key: string]: number }} = given\n\
                 export const read = (t: Table): string => t.a\n\
                 export const maybe = (t: Table): number => t.c\n\
                 export const none = (t: Table): number => t.d\n\
                 export const write = (t: Table): void => {{ t.a = 1; t.b = \"b\" }}\n\
                 export const pattern = ({{ a, b }}: Table): number => b\n\
                 export const list: Name[] = [\"a\", \"b\", \"c\"]\n\
                 export const made: Generic<string> = {{ {gives}a: 1, b: \"b\" }}\n\
                 export const named: Alias<string> = {{ {gives}a: 1, b: \"b\" }}\n"
            );
            let lines = |code: Code| -> Vec<usize> {
                let mut lines: Vec<usize> = findings(&source, code)
                    .into_iter()
                    .map(|(line, ..)| line)
                    .collect();
                lines.dedup();
                lines
            };
            assert_eq!(
                lines(Code::TsAssignType),
                [7, 8, 9, 11, 12, 13, 16, 17, 18, 19],
                "{more} more"
            );
            assert_eq!(lines(Code::TsNoAny), [14], "{more} more");
            assert_eq!(lines(Code::TsReadonly), [15], "{more} more");
        }
    }

    /// Where tsc 7.0.2 says TS2783: at the first of the members with the name,
    /// which an accessor is no member of but may be the first of.
    #[test]
    fn a_member_written_twice_is_overwritten_once_where_typescript_says_it() {
        const LITERALS: [(&str, &[usize]); 12] = [
            ("{ a: 1, a: 2, ...one }", &[3]),
            ("{ a: 1, get a() { return 1 }, ...one }", &[3]),
            ("{ get a() { return 1 }, a: 1, ...one }", &[7]),
            (
                "{ get a() { return 1 }, set a(x: number) { }, ...one }",
                &[],
            ),
            ("{ a() { }, a: 1, ...one }", &[12]),
            ("{ a: 1, a() { }, ...one }", &[9]),
            ("{ a() { }, a() { }, ...one }", &[12]),
            ("{ a: 1, ...one, a: 2 }", &[3]),
            ("{ a: 1, ...one, a: 2, ...one }", &[3]),
            ("{ a: 1, a: 2, ...maybe }", &[]),
            ("{ a: 1, a: 2, ...maybe, ...one }", &[3]),
            ("{ a: 1, \"a\": 2, [\"a\"]: 3, ...one }", &[3]),
        ];
        for (literal, said) in LITERALS {
            let source = format!(
                "const one: {{ a: number }} = {{ a: 1 }}\n\
                 const maybe: {{ a?: number }} = {{}}\n\
                 export const v =\n{literal}\n"
            );
            let mut found: Vec<usize> = findings(&source, Code::TsOverwritten)
                .into_iter()
                .map(|(_, column, _, _)| column)
                .collect();
            found.dedup();
            assert_eq!(found, said, "{literal}");
        }
    }

    /// A key two index signatures cover reads as what both give it, in
    /// either order they are written: each pairing of strings, numbers,
    /// literals and unions is held to TypeScript 7.0.2's verdict. Row and
    /// column are the values of `` `k${string}` `` and `` `k${number}` ``;
    /// each cell lists the targets (`b` for `"b"`, `s` string, `n`
    /// number, `B` boolean) a `` `k${number}` `` index may read them as.
    #[test]
    fn a_key_two_indexes_cover_reads_as_both_in_either_order() {
        const VALUES: [&str; 7] = [
            "string",
            "number",
            "\"b\"",
            "\"b\" | \"c\"",
            "string | number",
            "boolean",
            "true | \"b\"",
        ];
        const TARGETS: [(char, &str); 4] = [
            ('b', "\"b\""),
            ('s', "string"),
            ('n', "number"),
            ('B', "boolean"),
        ];
        const TSC: [&str; 7] = [
            ".s.. bsnB bs.. .s.. .s.. bsnB bs..",
            "bsnB ..n. bsnB bsnB ..n. bsnB bsnB",
            "bs.. bsnB bs.. bs.. bs.. bsnB bs..",
            ".s.. bsnB bs.. .s.. .s.. bsnB bs..",
            ".s.. ..n. bs.. .s.. .... bsnB bs..",
            "bsnB bsnB bsnB bsnB bsnB ...B ...B",
            "bs.. bsnB bs.. bs.. bs.. ...B ....",
        ];
        let mut source = String::new();
        let mut cases = Vec::new();
        for (row, string) in VALUES.iter().enumerate() {
            let cells: Vec<&str> = TSC[row].split(' ').collect();
            for (column, number) in VALUES.iter().enumerate() {
                for (letter, target) in TARGETS {
                    for first in [true, false] {
                        let wide = format!("[key: `k${{string}}`]: {string}");
                        let narrow = format!("[key: `k${{number}}`]: {number}");
                        let members = match first {
                            true => format!("{wide}; {narrow}"),
                            false => format!("{narrow}; {wide}"),
                        };
                        source.push_str(&format!(
                            "export const f{} = (s: {{ {members} }}): {{ [key: `k${{number}}`]: {target} }} => s\n",
                            cases.len()
                        ));
                        cases.push((
                            cells[column].contains(letter),
                            format!("{string} and {number} as {target}, wide first: {first}"),
                        ));
                    }
                }
            }
        }
        source.push_str("export const count: number = 0\n");
        // The parameter's own index signatures that do not fit each other
        // are TS2413, which tsc says beside what is asked here.
        let refused: std::collections::BTreeSet<usize> = findings(&source, Code::TsAssignType)
            .into_iter()
            .filter(|(.., message)| !message.contains("key of this object type is"))
            .map(|(line, ..)| line)
            .collect();
        for (at, (takes, case)) in cases.iter().enumerate() {
            assert_eq!(!refused.contains(&(at + 1)), *takes, "{case}");
        }
    }

    /// A `satisfies` around a `satisfies` held the literal within to each
    /// type twice for each one written: thirty of them were a billion
    /// checks.
    #[test]
    fn a_chain_of_satisfies_is_checked_once_for_each() {
        let mut literal = String::from("{ a: 1, extra: 2 }");
        for _ in 0..30 {
            literal = format!("({literal} satisfies {{ a: number; extra: number }})");
        }
        let source = format!(
            "export const deep: {{ a: number }} = {literal}\nexport const count: number = 0\n"
        );
        let started = std::time::Instant::now();
        let found = findings(&source, Code::TsAssignType);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "took {:?}",
            started.elapsed()
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].2, "extra", "{found:?}");
    }

    /// A module function whose return reads its own call, beside others,
    /// is said to need a return type (TS7023), and what it gives is then
    /// held to nothing; one that does not is read as ever.
    #[test]
    fn a_module_function_that_returns_through_itself_is_said() {
        let source = "function loop(n: number) { return n > 0 ? loop(n - 1) : 0 }\n\
                      export const l: string = loop(1)\n\
                      function f() { return 1 }\n\
                      export const k: string = f()\n";
        let found = findings(source, Code::TsNoAny);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].0, found[0].1), (1, 10), "{found:?}");
        assert_eq!(found[0].2, "loop", "{found:?}");
        let assigned = findings(source, Code::TsAssignType);
        assert_eq!(assigned.len(), 1, "{assigned:?}");
        assert_eq!(assigned[0].0, 4, "{assigned:?}");
    }

    /// A `return` with no value gives `void` where nothing else is
    /// returned, and `undefined` beside a value, as TypeScript infers it.
    #[test]
    fn a_return_with_no_value_gives_void_or_undefined() {
        let source = "function none() { return }\n\
                      export const v: undefined = none()\n\
                      function some(b: boolean) { if (b) return 1; return }\n\
                      export const s: string = some(true)\n";
        // `void` does not go where `undefined` is wanted.
        let found = findings(source, Code::TsAssignType);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((found[0].0, found[0].1), (2, 14), "{found:?}");
        assert!(found[1].3.contains("a number or undefined"), "{found:?}");
    }

    /// A generator called where it is written returns what the call is
    /// wanted as, as tsc reads it, which types what its `yield` gives;
    /// called where nothing is wanted, its `yield` is still asked about.
    #[test]
    fn a_generator_called_where_a_type_is_wanted_types_its_yield() {
        let source = "export function steps(k: number): Generator<number, number, number> {\n\
                      return (function* () { const n = k + (yield 1) * 2; return n })()\n\
                      }\n\
                      export function plain() { return (function* () { const n = yield 1; return n })() }\n";
        let found = findings(source, Code::TsNoAny);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].0, found[0].1), (4, 60), "{found:?}");
    }

    /// Every integer and floating-point name Qt's tables give a property
    /// is a number, to the checker and to the declarations `tsc` reads:
    /// a sensor reading's `timestamp` is a `qulonglong`, and `> 0` on it
    /// compares numbers.
    #[test]
    fn every_number_name_qt_writes_is_a_number() {
        for name in [
            "int",
            "uint",
            "double",
            "float",
            "real",
            "qreal",
            "short",
            "ushort",
            "uchar",
            "qint64",
            "qlonglong",
            "quint64",
            "qulonglong",
        ] {
            assert_eq!(primitive(name), Some(Ty::NUMBER), "{name}");
            assert!(
                crate::ts::dts::PRIMITIVES.contains(&(name, "number")),
                "{name} in the declarations"
            );
        }
    }

    /// The walk that finds an `is` a scope between takes tells the blocks
    /// and functions the desugar wrote from those a person wrote by the
    /// desugar's own map. A block a person wrote declares what an `is` in
    /// it binds, so the walk leaves it to that block: a clash there is said
    /// once, by the block, and a block that shadows the name is fine. A
    /// block the desugar wrote for a `match` arm is between the arm's `is`
    /// and the `let` before the `match`, so a name the arm binds is said.
    #[test]
    fn the_walk_tells_the_blocks_the_desugar_wrote_from_those_written_by_hand() {
        let source = "\
const v: number = 7
if (v is let h) { }
{
    const h = 1
    if (v is let h) { }
}
{
    if (v is let h) { }
}
export const r: number = match (v) { when let h and if (v is let h): h; default: 0; }
export const s: number = match (v) { when let k and if (v is let m): k + m; default: 0; }
";
        let block = "`h` is a name of this block already, and an `is` declares what it binds in the block around it: bind another name";
        let arm = "`h` is a name this `match` arm binds already, and an `is` in the arm declares what it binds before the `match`: bind another name";
        assert_eq!(
            is_bindings(source),
            [
                (5, 18, "h".to_string(), block.to_string()),
                (10, 66, "h".to_string(), arm.to_string()),
            ]
        );
    }

    /// Every name dts.rs declares as a primitive or a date is one here too:
    /// a name only dts.rs has falls through to a named type nothing can be
    /// given, which only a build with Qt's table writes.
    #[test]
    fn the_checker_knows_every_primitive_the_declarations_do() {
        let missing: Vec<&str> = crate::ts::dts::PRIMITIVES
            .iter()
            .map(|(qml, _)| *qml)
            .chain(crate::ts::dts::DATES.iter().copied())
            // `QObject` is a type of the table, and `void` only a return.
            .filter(|qml| !matches!(*qml, "QObject" | "void"))
            .filter(|qml| primitive(qml).is_none())
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
    }
}
