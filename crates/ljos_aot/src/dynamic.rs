//! Code for what the typed pass refuses, and for the scripts a file
//! imports: every value is an `rt::Value`, and every operator, member and
//! call is worked out when the code runs, by the engine, as tier 1 works
//! it out ([`Frame`] in the runtime). Where tier 1 would give up, the code
//! stops before an effect and the dynamic tiers run the expression whole.
//!
//! What the code cannot mean exactly is refused here: a closure that
//! outlives its call, an array the code changes after another name has it,
//! a variable read before its declaration, a function of a script that
//! calls itself.
//!
//! [`Frame`]: https://docs.rs/ljos_engine (the engine's `aot::Frame`)

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use ljos_ir::aot::{BinaryOp, Body, Code, Expr, Module, Refused, Stmt, UnaryOp};
use ljos_ir::{
    Arg, Binding, BindingKind, CompiledFile, ExprId, ImportSource, Param, Resolved, TypeRef,
};

use crate::{no, number};

/// The scripts a file imports, as functions of the file's module: what of
/// each the file's code can call.
pub(crate) struct Scripts {
    /// By script, as the file lists them: each function with code, by
    /// name, and its index.
    fns: Vec<HashMap<String, usize>>,
    consts: Vec<HashMap<String, usize>>,
    /// By script, the index whose code it calls: its own, or for a script
    /// imported again under another spelling, the first import's.
    at: Vec<usize>,
    /// The keys of the scripts whose every function and constant has code.
    pub(crate) whole: Vec<String>,
    pub(crate) rust: String,
}

/// A function or a constant of a script.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Item {
    Fn(usize),
    Const(usize),
}

/// Generates the code of every function and constant of the file's
/// scripts that can have it.
pub(crate) fn scripts(file: &CompiledFile, module: &Module) -> Scripts {
    let mut fns: Vec<HashMap<String, usize>> = Vec::with_capacity(module.scripts.len());
    let mut consts: Vec<HashMap<String, usize>> = Vec::with_capacity(module.scripts.len());
    let mut at = Vec::with_capacity(module.scripts.len());
    let mut whole = Vec::new();
    let mut rust = String::new();
    for (i, script) in module.scripts.iter().enumerate() {
        // One script imported two ways (`import * as L` and `import { a }`,
        // or two spellings of its path) is listed once a spelling: its code
        // is generated once and each spelling calls it.
        let key = file.scripts.get(i).map(|s| s.key.as_str());
        let first = (0..i).find(|&k| file.scripts.get(k).map(|s| s.key.as_str()) == key);
        if let Some(k) = first {
            fns.push(fns[k].clone());
            consts.push(consts[k].clone());
            at.push(at[k]);
            continue;
        }
        at.push(i);
        let Ok(script) = script else {
            fns.push(HashMap::new());
            consts.push(HashMap::new());
            continue;
        };
        // What can have code: lowered, and in no cycle (a function that
        // calls itself, a constant that reads itself).
        let mut can: HashSet<Item> = HashSet::new();
        let names: HashMap<&str, Item> = script
            .functions
            .iter()
            .enumerate()
            .map(|(j, (n, _))| (n.as_str(), Item::Fn(j)))
            .chain(
                script
                    .consts
                    .iter()
                    .enumerate()
                    .map(|(j, (n, _))| (n.as_str(), Item::Const(j))),
            )
            .collect();
        let mut edges: HashMap<Item, Vec<Item>> = HashMap::new();
        for (j, (_, body)) in script.functions.iter().enumerate() {
            if let Ok(body) = body {
                can.insert(Item::Fn(j));
                let mut out = Vec::new();
                names_in_body(body, &mut |n| {
                    if let Some(item) = names.get(n) {
                        out.push(*item);
                    }
                });
                edges.insert(Item::Fn(j), out);
            }
        }
        for (j, (_, init)) in script.consts.iter().enumerate() {
            if let Ok(init) = init {
                can.insert(Item::Const(j));
                let mut out = Vec::new();
                names_in_expr(init, &mut |n| {
                    if let Some(item) = names.get(n) {
                        out.push(*item);
                    }
                });
                edges.insert(Item::Const(j), out);
            }
        }
        let cyclic: Vec<Item> = can
            .iter()
            .copied()
            .filter(|item| reaches(&edges, *item, *item))
            .collect();
        for item in cyclic {
            can.remove(&item);
        }
        // Each item's code, until every item that has some calls only
        // items that have it too.
        let code = loop {
            let mut code = String::new();
            let mut lost = Vec::new();
            let table = Callable::of(script, &can, i);
            for item in sorted(&can) {
                let made = match item {
                    Item::Fn(j) => {
                        let Ok(body) = &script.functions[j].1 else {
                            continue;
                        };
                        Dyn::script(file, module, &table, i).script_fn(i, j, body)
                    }
                    Item::Const(j) => {
                        let Ok(init) = &script.consts[j].1 else {
                            continue;
                        };
                        Dyn::script(file, module, &table, i).script_const(i, j, init)
                    }
                };
                match made {
                    Ok(c) => code.push_str(&c),
                    Err(_) => lost.push(item),
                }
            }
            if lost.is_empty() {
                break code;
            }
            for item in lost {
                can.remove(&item);
            }
        };
        rust.push_str(&code);
        let table = Callable::of(script, &can, i);
        let all = script.functions.len() + script.consts.len();
        if can.len() == all {
            whole.push(script.key.clone());
        }
        fns.push(table.fns);
        consts.push(table.consts);
    }
    Scripts {
        fns,
        consts,
        at,
        whole,
        rust,
    }
}

fn sorted(set: &HashSet<Item>) -> Vec<Item> {
    let mut list: Vec<Item> = set.iter().copied().collect();
    list.sort_by_key(|item| match item {
        Item::Fn(j) => (0, *j),
        Item::Const(j) => (1, *j),
    });
    list
}

fn reaches(edges: &HashMap<Item, Vec<Item>>, from: Item, to: Item) -> bool {
    let mut seen = HashSet::new();
    let mut stack: Vec<Item> = edges.get(&from).cloned().unwrap_or_default();
    while let Some(at) = stack.pop() {
        if at == to {
            return true;
        }
        if seen.insert(at) {
            stack.extend(edges.get(&at).into_iter().flatten().copied());
        }
    }
    false
}

/// What of one script its code can call.
struct Callable {
    fns: HashMap<String, usize>,
    consts: HashMap<String, usize>,
    /// The script index the code is generated under.
    at: usize,
}

impl Callable {
    fn of(script: &ljos_ir::aot::ScriptModule, can: &HashSet<Item>, at: usize) -> Callable {
        Callable {
            at,
            fns: script
                .functions
                .iter()
                .enumerate()
                .filter(|(j, _)| can.contains(&Item::Fn(*j)))
                .map(|(j, (n, _))| (n.clone(), j))
                .collect(),
            consts: script
                .consts
                .iter()
                .enumerate()
                .filter(|(j, _)| can.contains(&Item::Const(*j)))
                .map(|(j, (n, _))| (n.clone(), j))
                .collect(),
        }
    }
}

/// The code of the expression `id`, with every value dynamic.
pub(crate) fn expression(
    file: &CompiledFile,
    module: &Module,
    scripts: &Scripts,
    id: ExprId,
) -> Result<String, Refused> {
    let binding = file.expr(id);
    let body = match module.functions.get(id.index()) {
        Some(Ok(body)) => body,
        Some(Err(why)) => return Err(why.clone()),
        None => return Err(no("function shape", "not in the module")),
    };
    let tables: Vec<Callable> = scripts
        .fns
        .iter()
        .zip(&scripts.consts)
        .zip(&scripts.at)
        .map(|((f, c), &at)| Callable {
            fns: f.clone(),
            consts: c.clone(),
            at,
        })
        .collect();
    let mut gen_ = Dyn {
        file,
        module,
        binding: Some(binding),
        script: None,
        tables: Tables::File(&tables),
        scopes: vec![HashMap::new()],
        params: Vec::new(),
        rets: Vec::new(),
        jumps: Vec::new(),
        chains: Vec::new(),
        fresh: HashSet::new(),
        n: 0,
        effects: false,
    };
    let value = binding.kind != BindingKind::Handler;
    let mut code = String::new();
    gen_.fresh = fresh_lists(body);
    gen_.formals(&body.formals, "f.argv({k})", &mut code)?;
    gen_.rets.push(Ret::Out { value });
    match &body.code {
        Code::Statements(list) => {
            gen_.statements(list, &mut code)?;
            code.push_str("Ok(rt::Value::Undefined)\n");
        }
        Code::Expression(e) => {
            let e = gen_.expr(e, value)?;
            if value {
                let _ = writeln!(code, "Ok({e})");
            } else {
                let _ = writeln!(code, "let _ = {e};\nOk(rt::Value::Undefined)");
            }
        }
    }
    if binding.kind == BindingKind::Property && gen_.effects {
        return Err(no("a binding with an effect", ""));
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\n// {}:{}:{}\nfn e{}(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {{",
        file.file, binding.span.line, binding.span.column, id.0
    );
    // The parameters as the call passes them: all of them, before
    // anything runs.
    let mut params = gen_.params.clone();
    params.sort_unstable();
    for i in params {
        let _ = writeln!(out, "let p{i} = f.param({i})?;");
    }
    out.push_str(&code);
    out.push_str("}\n");
    Ok(out)
}

enum Tables<'p> {
    /// A binding's: every script's.
    File(&'p [Callable]),
    /// A script function's: its own script's.
    Script(&'p Callable),
}

#[derive(Clone)]
struct Local {
    rust: String,
    constant: bool,
    made: Made,
}

/// What is known of a value where the code is generated: one the code made
/// itself has no member a write reaches. In JavaScript the write changes
/// the array or the record; compiled code has a copy, so the runtime stops
/// at the write each time ([`Dyn::assign`] refuses it instead). Of a value
/// that is one of several, the last of these that one of them is: a write
/// that would stop on one way through the code is refused on all.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Made {
    /// Nothing says that the code made it.
    Elsewhere,
    /// An array or a record written out, whose members may be objects.
    Here,
    /// What a script's constant holds, however deep: a constant is made of
    /// what is written out alone.
    Whole,
}

enum Ret {
    Out {
        value: bool,
    },
    /// An arrow run in place: `break 'label value`.
    Inline {
        label: String,
    },
}

/// A member read as code: a value of its own, or the base it is read from
/// and what it is read through ([`Dyn::through`]).
enum Read {
    Value(String),
    Of(String, String),
}

/// What code looks into while it runs more (`Dyn::looked_into`): `lets`
/// bind `value`, and `check` goes where the code reads on after what ran.
/// Both are empty where nothing needs a check.
struct Looked {
    lets: String,
    value: String,
    check: String,
}

enum Jump {
    Loop { out: String, next: String },
    Switch { out: String },
}

struct Dyn<'p> {
    file: &'p CompiledFile,
    module: &'p Module,
    /// The binding the code is of; `None` in a script.
    binding: Option<&'p Binding>,
    /// The script whose function the code is.
    script: Option<usize>,
    tables: Tables<'p>,
    scopes: Vec<HashMap<String, Local>>,
    /// The binding's parameters the code reads.
    params: Vec<usize>,
    rets: Vec<Ret>,
    jumps: Vec<Jump>,
    /// The optional chains around, innermost last: where `?.` goes.
    chains: Vec<String>,
    /// The arrays made here that no other name has (`fresh_lists`).
    fresh: HashSet<String>,
    n: usize,
    /// The code writes a member: what a property's binding never does.
    effects: bool,
}

impl<'p> Dyn<'p> {
    fn script(
        file: &'p CompiledFile,
        module: &'p Module,
        table: &'p Callable,
        i: usize,
    ) -> Dyn<'p> {
        Dyn {
            file,
            module,
            binding: None,
            script: Some(i),
            tables: Tables::Script(table),
            scopes: vec![HashMap::new()],
            params: Vec::new(),
            rets: Vec::new(),
            jumps: Vec::new(),
            chains: Vec::new(),
            fresh: HashSet::new(),
            n: 0,
            effects: false,
        }
    }

    fn script_fn(&mut self, i: usize, j: usize, body: &'p Body) -> Result<String, Refused> {
        let mut code = String::new();
        self.fresh = fresh_lists(body);
        self.formals(
            &body.formals,
            "args.get({k}).cloned().unwrap_or(rt::Value::Undefined)",
            &mut code,
        )?;
        self.rets.push(Ret::Out { value: true });
        match &body.code {
            Code::Statements(list) => {
                self.statements(list, &mut code)?;
                code.push_str("Ok(rt::Value::Undefined)\n");
            }
            Code::Expression(e) => {
                let e = self.expr(e, true)?;
                let _ = writeln!(code, "Ok({e})");
            }
        }
        Ok(format!(
            "\nfn s{i}_f{j}(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {{\n{code}}}\n"
        ))
    }

    /// A constant, made again where it is read: what it is made of is
    /// pure, so each one made is the one the script has. An array or a
    /// record made again is another one each time, which compiled code
    /// cannot change or compare; but where JavaScript runs, the script's
    /// own one may have been changed there, so the read is the script's.
    fn script_const(&mut self, i: usize, j: usize, init: &'p Expr) -> Result<String, Refused> {
        if !pure(init) {
            return Err(no("script constant", "made by a call"));
        }
        let shared = if makes_object(init) {
            "f.shared()?;\n"
        } else {
            ""
        };
        let e = self.expr(init, true)?;
        Ok(format!(
            "\nfn s{i}_c{j}(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {{\n{shared}Ok({e})\n}}\n"
        ))
    }

    fn formals(&mut self, formals: &[String], read: &str, out: &mut String) -> Result<(), Refused> {
        for (k, name) in formals.iter().enumerate() {
            if self.visible(name) {
                return Err(no("statement", "a variable that shadows a name"));
            }
            let rust = self.local();
            let _ = writeln!(
                out,
                "let mut {rust} = {};",
                read.replace("{k}", &k.to_string())
            );
            self.declare(name, rust, false, Made::Elsewhere);
        }
        Ok(())
    }

    fn local(&mut self) -> String {
        self.n += 1;
        format!("l{}", self.n)
    }

    fn label(&mut self, what: &str) -> String {
        self.n += 1;
        format!("'{what}{}", self.n)
    }

    fn declare(&mut self, name: &str, rust: String, constant: bool, made: Made) {
        if let Some(scope) = self.scopes.last_mut() {
            let local = Local {
                rust,
                constant,
                made,
            };
            scope.insert(name.to_string(), local);
        }
    }

    /// What is known of the value of `e`, whose code is generated by now: it
    /// may itself give a local what it then reads from it.
    fn made(&self, e: &Expr) -> Made {
        match e {
            Expr::Array(_) | Expr::Object(_) => Made::Here,
            Expr::Name(name) => match self.lookup(name) {
                Some(local) => local.made,
                None if self.a_constant(name) => Made::Whole,
                None => Made::Elsewhere,
            },
            Expr::Member(base, _) => self.made_member(base),
            Expr::Index(base, _) => self.made_in(base),
            Expr::Chain(e) | Expr::Optional(e) => self.made(e),
            Expr::Conditional {
                then: a,
                otherwise: b,
                ..
            }
            | Expr::Logical { a, b, .. }
            | Expr::Nullish(a, b) => self.made(a).max(self.made(b)),
            Expr::Assign {
                op: None, value, ..
            } => self.made(value),
            Expr::Sequence(items) => items.last().map_or(Made::Elsewhere, |e| self.made(e)),
            // What the compiler writes a value type's member through, which
            // it does wherever it does not know what a variable holds
            // (`value_at`).
            Expr::Call { callee, args } => match (&**callee, &args[..]) {
                (Expr::Name(f), [now, _, ..]) if f == "__ljos_vl" && self.global(f) => {
                    self.made(now)
                }
                (Expr::Name(f), [object, Expr::String(_), ..])
                    if f == "__ljos_vt" && self.global(f) =>
                {
                    self.made_member(object)
                }
                _ => Made::Elsewhere,
            },
            _ => Made::Elsewhere,
        }
    }

    /// What is known of a member of `base`, which may be a script's name.
    fn made_member(&self, base: &Expr) -> Made {
        if self.names_a_script(base) {
            Made::Whole
        } else {
            self.made_in(base)
        }
    }

    /// What is known of an element or a member of the value of `e`.
    fn made_in(&self, e: &Expr) -> Made {
        match self.made(e) {
            Made::Whole => Made::Whole,
            Made::Here | Made::Elsewhere => Made::Elsewhere,
        }
    }

    /// The local `name` may hold a value that is `made` as well. Whether that
    /// says more of it than was known.
    fn may_hold(&mut self, name: &str, made: Made) -> bool {
        match self.scopes.iter_mut().rev().find_map(|s| s.get_mut(name)) {
            Some(local) if local.made < made => {
                local.made = made;
                true
            }
            _ => false,
        }
    }

    /// What code that runs again and again gives a local is there from the
    /// second time on, above the line that gives it too. Called before the
    /// code of `exprs` and `body` is generated.
    ///
    /// A value may come by way of other names, some of them the code's own.
    /// The order of the lines is not followed: a name may hold all that any
    /// line gives it.
    fn runs_again<'e>(&mut self, exprs: impl IntoIterator<Item = &'e Expr>, body: &'e [Stmt]) {
        let mut givings = Vec::new();
        let mut look = |part| givings_of(part, &mut givings);
        exprs.into_iter().for_each(|e| parts_in_expr(e, &mut look));
        body.iter().for_each(|s| parts_in_stmt(s, &mut look));
        self.scopes.push(HashMap::new());
        for giving in &givings {
            if giving.declares && self.lookup(giving.name).is_none() {
                self.declare(giving.name, String::new(), false, Made::Elsewhere);
            }
        }
        // Ends: each turn but the last says more of a name, and there are
        // two steps to `Whole`.
        loop {
            let mut more = false;
            for giving in &givings {
                let made = match giving.given {
                    Given::Nothing => Made::Elsewhere,
                    Given::Value(e) => self.made(e),
                    Given::ElementOf(e) => self.made_in(e),
                };
                more |= self.may_hold(giving.name, made);
            }
            if !more {
                break;
            }
        }
        self.scopes.pop();
    }

    /// [`Self::runs_again`] of code whose own names, the innermost scope's,
    /// are given their values anew each time.
    fn runs_for_each<'e>(&mut self, exprs: impl IntoIterator<Item = &'e Expr>, body: &'e [Stmt]) {
        let own = self.scopes.last().cloned();
        self.runs_again(exprs, body);
        if let (Some(scope), Some(own)) = (self.scopes.last_mut(), own) {
            *scope = own;
        }
    }

    /// Whether `name`, which no local has, is a constant of the script the
    /// code is in.
    fn a_constant(&self, name: &str) -> bool {
        matches!(&self.tables, Tables::Script(t) if t.consts.contains_key(name))
    }

    fn names_a_script(&self, base: &Expr) -> bool {
        matches!(base, Expr::Name(name) if self.namespace(name).is_some())
    }

    /// Refuses a write to the member `name` of `base` where `base` is a
    /// value the code made.
    fn writable(&self, base: &Expr, name: &str) -> Result<(), Refused> {
        match self.made(base) {
            Made::Elsewhere => Ok(()),
            Made::Here | Made::Whole => Err(no("write to a member of a value", name)),
        }
    }

    fn lookup(&self, name: &str) -> Option<Local> {
        self.scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }

    fn param_of(&self, name: &str) -> Option<(usize, &'p Arg)> {
        let binding = self.binding?;
        binding
            .params
            .iter()
            .enumerate()
            .find(|(_, p)| p.name == name)
            .map(|(i, p)| (i, &p.arg))
    }

    /// What a member of `base` is read, written and called through: which
    /// property a name means depends on whose code has it. A name found on
    /// an outer component's root is that component's, and a script is no
    /// component's.
    fn through(&self, base: &Expr) -> String {
        if self.script.is_some() {
            return "f.script()".into();
        }
        let found = match base {
            Expr::Name(b) if self.lookup(b).is_none() => {
                let param =
                    (self.binding).and_then(|binding| binding.params.iter().find(|p| p.name == *b));
                param.and_then(Param::found_on)
            }
            _ => None,
        };
        match (found, self.binding) {
            (Some(at), Some(binding)) if crate::outer_root(binding, at) => {
                format!("f.own({})", at.component.0)
            }
            _ => "f".into(),
        }
    }

    /// Whether `base` is one of the file's objects: an id, a singleton or
    /// what a type attaches, never a string, a number or an array.
    fn an_object(&self, base: &Expr) -> bool {
        let Expr::Name(b) = base else {
            return false;
        };
        self.lookup(b).is_none()
            && matches!(
                self.param_of(b),
                Some((_, Arg::Object(_) | Arg::Singleton(_) | Arg::Attached { .. }))
            )
    }

    /// Whether a name is the code's own: a local or a parameter.
    fn visible(&self, name: &str) -> bool {
        self.lookup(name).is_some() || self.param_of(name).is_some() || self.sibling(name)
    }

    fn sibling(&self, name: &str) -> bool {
        match &self.tables {
            Tables::Script(t) => t.fns.contains_key(name) || t.consts.contains_key(name),
            Tables::File(_) => false,
        }
    }

    /// The script a namespace parameter names, by its index in the file.
    fn namespace(&self, name: &str) -> Option<usize> {
        if self.lookup(name).is_some() {
            return None;
        }
        let (_, arg) = self.param_of(name)?;
        let Arg::Namespace {
            source: ImportSource::Path(path),
            ..
        } = arg
        else {
            return None;
        };
        self.file.scripts.iter().position(|s| &s.path == path)
    }

    fn table(&self, script: usize) -> Option<&Callable> {
        match &self.tables {
            Tables::File(all) => all.get(script),
            Tables::Script(t) => (self.script == Some(script)).then_some(*t),
        }
    }

    /// A global name, when nothing of the code's has it.
    fn global(&self, name: &str) -> bool {
        !self.visible(name)
    }

    // ---- statements -------------------------------------------------------

    fn statements(&mut self, list: &'p [Stmt], out: &mut String) -> Result<(), Refused> {
        for s in list {
            self.statement(s, out)?;
        }
        Ok(())
    }

    fn scoped(&mut self, list: &'p [Stmt], out: &mut String) -> Result<(), Refused> {
        self.scopes.push(HashMap::new());
        out.push_str("{\n");
        let done = self.statements(list, out);
        out.push_str("}\n");
        self.scopes.pop();
        done
    }

    fn statement(&mut self, s: &'p Stmt, out: &mut String) -> Result<(), Refused> {
        match s {
            Stmt::Expr(e) => {
                let done = self.expr(e, false)?;
                let _ = writeln!(out, "let _ = {done};");
                // In the block that declares the name, what follows runs
                // after this line only: it is this now, and not what it was.
                let given = given_to_a_name(e).map(|(name, value)| (name, self.made(value)));
                if let Some((name, made)) = given
                    && let Some(local) = self.scopes.last_mut().and_then(|s| s.get_mut(name))
                {
                    local.made = made;
                }
            }
            Stmt::Let {
                name,
                constant,
                init,
            } => {
                // A name read before its declaration in the same block is
                // in its dead zone there, not the outer one's.
                if self.visible(name) {
                    return Err(no("statement", "a variable that shadows a name"));
                }
                let (init, made) = match init {
                    Some(e) => (self.expr(e, true)?, self.made(e)),
                    None => ("rt::Value::Undefined".into(), Made::Elsewhere),
                };
                let rust = self.local();
                let _ = writeln!(out, "let mut {rust} = {init};");
                self.declare(name, rust, *constant, made);
            }
            Stmt::Using { .. } => return Err(no("statement", "using")),
            Stmt::If {
                test,
                then,
                otherwise,
            } => {
                let test = self.expr(test, true)?;
                let _ = write!(out, "if rt::make::truthy(&{test}) ");
                self.scoped(then, out)?;
                out.push_str("else ");
                self.scoped(otherwise, out)?;
            }
            Stmt::Return(value) => self.give_back(value.as_ref(), out)?,
            Stmt::Switch { on, cases } => self.switch(on, cases, out)?,
            Stmt::Break => {
                let Some(jump) = self.jumps.last() else {
                    return Err(no("statement", "break out of nothing"));
                };
                let label = match jump {
                    Jump::Loop { out, .. } | Jump::Switch { out } => out.clone(),
                };
                let _ = writeln!(out, "break {label};");
            }
            Stmt::Continue => {
                let Some(label) = self.jumps.iter().rev().find_map(|j| match j {
                    Jump::Loop { next, .. } => Some(next.clone()),
                    Jump::Switch { .. } => None,
                }) else {
                    return Err(no("statement", "continue out of nothing"));
                };
                let _ = writeln!(out, "break {label};");
            }
            Stmt::Block(list) => self.scoped(list, out)?,
            Stmt::Loop {
                init,
                test,
                update,
                body,
                after,
            } => {
                self.scopes.push(HashMap::new());
                out.push_str("{\n");
                self.statements(init, out)?;
                self.runs_again(test.iter().chain(update), body);
                let (l, b) = (self.label("l"), self.label("b"));
                let test = match test {
                    Some(t) => Some(self.expr(t, true)?),
                    None => None,
                };
                // A loop the code cannot see the end of may spin: it gets a
                // script's time ([`rt::Frame::tick`]).
                let _ = writeln!(out, "{l}: loop {{\nf.tick()?;");
                if let (false, Some(t)) = (after, &test) {
                    let _ = writeln!(out, "if !rt::make::truthy(&{t}) {{ break {l}; }}");
                }
                self.jumps.push(Jump::Loop {
                    out: l.clone(),
                    next: b.clone(),
                });
                let _ = write!(out, "{b}: ");
                let done = self.scoped(body, out);
                self.jumps.pop();
                done?;
                if let (true, Some(t)) = (after, &test) {
                    let _ = writeln!(out, "if !rt::make::truthy(&{t}) {{ break {l}; }}");
                }
                if let Some(u) = update {
                    let u = self.expr(u, false)?;
                    let _ = writeln!(out, "let _ = {u};");
                }
                out.push_str("}\n}\n");
                self.scopes.pop();
            }
            Stmt::ForOf { name, iter, body } => {
                if self.visible(name) {
                    return Err(no("statement", "a variable that shadows a name"));
                }
                let made = self.made_in(iter);
                let Looked {
                    lets,
                    value: iter,
                    check,
                } = self.looked_into(iter)?;
                let (l, b) = (self.label("l"), self.label("b"));
                let (item, rust) = (self.local(), self.local());
                // Each pass is a loop's turn, as a `while`'s is: a long
                // list, or a body that calls what spins, gets a script's
                // time, `continue` or not. A declared list is looked at
                // again before each pass and after the last, where the
                // script reads the property's own list again.
                if !lets.is_empty() {
                    let _ = write!(out, "{{\n{lets}");
                }
                let _ = writeln!(
                    out,
                    "{l}: for {item} in f.items(&{iter})? {{\nf.tick()?;\n{check}let mut {rust} = {item};"
                );
                self.scopes.push(HashMap::new());
                self.declare(name, rust, false, made);
                self.runs_for_each(None, body);
                self.jumps.push(Jump::Loop {
                    out: l.clone(),
                    next: b.clone(),
                });
                let _ = write!(out, "{b}: ");
                let done = self.scoped(body, out);
                self.jumps.pop();
                self.scopes.pop();
                done?;
                out.push_str("}\n");
                if !lets.is_empty() {
                    let _ = writeln!(out, "{check}}}");
                }
            }
        }
        Ok(())
    }

    fn give_back(&mut self, value: Option<&'p Expr>, out: &mut String) -> Result<(), Refused> {
        let wanted = match self.rets.last() {
            Some(Ret::Out { value }) => *value,
            Some(Ret::Inline { .. }) => true,
            None => return Err(no("statement", "return out of nothing")),
        };
        let got = match value {
            Some(e) => self.expr(e, wanted)?,
            None => "rt::Value::Undefined".into(),
        };
        match self.rets.last() {
            Some(Ret::Out { value: true }) => {
                let _ = writeln!(out, "return Ok({got});");
            }
            Some(Ret::Out { value: false }) => {
                let _ = writeln!(out, "let _ = {got};\nreturn Ok(rt::Value::Undefined);");
            }
            Some(Ret::Inline { label }) => {
                // In parentheses: a block right after the label reads as
                // a labelled block to rustc's `break_with_label_and_loop`.
                let _ = writeln!(out, "break {label} ({got});");
            }
            None => {}
        }
        Ok(())
    }

    /// The cases compared with `===` in order, the default's last of all;
    /// from the one picked, every case's code runs until a `break`.
    fn switch(
        &mut self,
        on: &'p Expr,
        cases: &'p [(Option<Expr>, Vec<Stmt>)],
        out: &mut String,
    ) -> Result<(), Refused> {
        // A case's variable is the whole switch's, which each case's own
        // block would not keep.
        if cases.iter().any(|(_, body)| {
            body.iter()
                .any(|s| matches!(s, Stmt::Let { .. } | Stmt::Using { .. }))
        }) {
            return Err(no("statement", "a variable declared in a switch case"));
        }
        let on = self.expr(on, true)?;
        let (s, pick) = (self.label("s"), self.label("p"));
        let (d, at) = (self.local(), self.local());
        let _ = writeln!(
            out,
            "{s}: {{\nlet {d} = {on};\nlet {at}: usize = {pick}: {{"
        );
        for (k, (test, _)) in cases.iter().enumerate() {
            if let Some(test) = test {
                let test = self.expr(test, true)?;
                let _ = writeln!(out, "if f.eq(&{d}, &{test}, true)? {{ break {pick} {k}; }}");
            }
        }
        match cases.iter().position(|(test, _)| test.is_none()) {
            Some(k) => {
                let _ = writeln!(out, "{k}\n}};");
            }
            None => out.push_str("usize::MAX\n};\n"),
        }
        self.jumps.push(Jump::Switch { out: s.clone() });
        for (k, (_, body)) in cases.iter().enumerate() {
            if k == 0 {
                let _ = write!(out, "if {at} == 0 ");
            } else {
                let _ = write!(out, "if {at} <= {k} ");
            }
            if let Err(why) = self.scoped(body, out) {
                self.jumps.pop();
                return Err(why);
            }
        }
        self.jumps.pop();
        out.push_str("}\n");
        Ok(())
    }

    // ---- expressions --------------------------------------------------------

    /// The code of `e`, an `rt::Value`. `used`: its value is read.
    fn expr(&mut self, e: &'p Expr, used: bool) -> Result<String, Refused> {
        Ok(match e {
            Expr::Number(n) => format!("rt::Value::Real({})", number(*n)),
            Expr::String(s) => format!("rt::make::text({s:?})"),
            Expr::Bool(b) => format!("rt::Value::Bool({b})"),
            Expr::Null => "rt::Value::Null".into(),
            Expr::Undefined => "rt::Value::Undefined".into(),
            // The name alone is the type's too, whose keys may be read of it
            // later (`rows["Near"]`); the code would have the object only.
            Expr::Name(name)
                if self.lookup(name).is_none()
                    && matches!(
                        self.param_of(name),
                        Some((
                            _,
                            Arg::Attached {
                                ty: TypeRef::Component { .. },
                                ..
                            }
                        ))
                    ) =>
            {
                return Err(no("attached object", name));
            }
            Expr::Name(name) => self.name(name)?,
            Expr::Member(base, name) => self.member(base, name)?,
            Expr::Index(base, index) => {
                let Looked { lets, value, check } = self.looked_into(base)?;
                // A key that is a text is a member's name.
                let through = self.through(base);
                let i = self.expr(index, true)?;
                let (x, y) = (self.local(), self.local());
                if lets.is_empty() {
                    format!("{{ let {x} = {value}; let {y} = {i}; {through}.index(&{x}, &{y})? }}")
                } else {
                    format!(
                        "{{ {lets}let {y} = {i}; let {x} = {through}.index(&{value}, &{y})?; \
                         {check}{x} }}"
                    )
                }
            }
            Expr::Call { callee, args } => self.call(callee, args, used)?,
            Expr::Unary(UnaryOp::Not, inner) => {
                let a = self.expr(inner, true)?;
                format!("rt::Value::Bool(!rt::make::truthy(&{a}))")
            }
            Expr::Unary(op, inner) => {
                let a = self.expr(inner, true)?;
                let x = self.local();
                format!("{{ let {x} = {a}; f.unary(rt::UnaryOp::{op:?}, &{x})? }}")
            }
            Expr::Binary(op, a, b) => {
                let a = self.expr(a, true)?;
                let b = self.expr(b, true)?;
                let (x, y) = (self.local(), self.local());
                format!(
                    "{{ let {x} = {a}; let {y} = {b}; f.bin(rt::BinaryOp::{op:?}, &{x}, &{y})? }}"
                )
            }
            Expr::Logical { and, a, b } => {
                let a = self.expr(a, true)?;
                let b = self.expr(b, used)?;
                let x = self.local();
                if *and {
                    format!(
                        "{{ let {x} = {a}; if rt::make::truthy(&{x}) {{ {b} }} else {{ {x} }} }}"
                    )
                } else {
                    format!(
                        "{{ let {x} = {a}; if rt::make::truthy(&{x}) {{ {x} }} else {{ {b} }} }}"
                    )
                }
            }
            Expr::Nullish(a, b) => {
                let a = self.expr(a, true)?;
                let b = self.expr(b, used)?;
                let x = self.local();
                format!("{{ let {x} = {a}; if rt::make::nullish(&{x}) {{ {b} }} else {{ {x} }} }}")
            }
            Expr::Conditional {
                test,
                then,
                otherwise,
            } => {
                let t = self.expr(test, true)?;
                let a = self.expr(then, used)?;
                let b = self.expr(otherwise, used)?;
                format!("if rt::make::truthy(&{t}) {{ {a} }} else {{ {b} }}")
            }
            Expr::Assign { op, target, value } => self.assign(*op, target, value)?,
            Expr::Update {
                increment,
                prefix,
                target,
            } => self.update(*increment, *prefix, target)?,
            Expr::Array(items) => {
                let mut list = Vec::with_capacity(items.len());
                for item in items {
                    list.push(self.expr(item, true)?);
                }
                format!("rt::make::list([{}])", list.join(", "))
            }
            Expr::Object(fields) => {
                let mut list = Vec::with_capacity(fields.len());
                for (key, value) in fields {
                    // An index comes first among an object's keys, out of
                    // the order written.
                    if key.parse::<u32>().is_ok() {
                        return Err(no("object literal", "a key that is an index"));
                    }
                    list.push(format!("({key:?}, {})", self.expr(value, true)?));
                }
                format!("rt::make::record([{}])", list.join(", "))
            }
            Expr::Chain(inner) => {
                let label = self.label("c");
                self.chains.push(label.clone());
                let got = self.expr(inner, used);
                self.chains.pop();
                format!("{label}: {{ {} }}", got?)
            }
            Expr::Optional(_) => return Err(no("optional chaining", "outside a chain")),
            Expr::Sequence(list) => {
                let mut code = String::from("{ ");
                for (k, e) in list.iter().enumerate() {
                    let last = k + 1 == list.len();
                    let e = self.expr(e, last && used)?;
                    if last {
                        code.push_str(&e);
                    } else {
                        let _ = write!(code, "let _ = {e}; ");
                    }
                }
                if list.is_empty() {
                    code.push_str("rt::Value::Undefined");
                }
                code.push_str(" }");
                code
            }
            Expr::In(key, object) => {
                let k = self.expr(key, true)?;
                let o = self.expr(object, true)?;
                let (x, y) = (self.local(), self.local());
                format!("{{ let {x} = {k}; let {y} = {o}; rt::Value::Bool(f.has(&{y}, &{x})?) }}")
            }
            Expr::Arrow(_) => return Err(no("closure", "")),
        })
    }

    /// The object of a member or an index: `a?.` is undefined to the rest
    /// of its chain where `a` is null or undefined.
    fn base(&mut self, base: &'p Expr) -> Result<String, Refused> {
        if let Expr::Optional(inner) = base {
            let Some(label) = self.chains.last().cloned() else {
                return Err(no("optional chaining", "outside a chain"));
            };
            let b = self.object(inner)?;
            let x = self.local();
            return Ok(format!(
                "{{ let {x} = {b}; if rt::make::nullish(&{x}) {{ break {label} rt::Value::Undefined; }} {x} }}"
            ));
        }
        self.object(base)
    }

    /// What a member is read from or written to: a name has the object
    /// itself.
    fn object(&mut self, e: &'p Expr) -> Result<String, Refused> {
        match e {
            Expr::Name(name) => self.name(name),
            _ => self.expr(e, true),
        }
    }

    fn name(&mut self, name: &str) -> Result<String, Refused> {
        if let Some(local) = self.lookup(name) {
            return Ok(format!("{}.clone()", local.rust));
        }
        if let Some((i, arg)) = self.param_of(name) {
            return match arg {
                Arg::Namespace { .. } | Arg::Types { .. } => Err(no("import namespace", name)),
                Arg::Type(_) => Err(no("type as a value", name)),
                Arg::Dynamic(_) => Err(no("a name found at run time", name)),
                Arg::Core(_) => Err(no("Ljos.Core", name)),
                _ => {
                    if !self.params.contains(&i) {
                        self.params.push(i);
                    }
                    Ok(format!("p{i}.clone()"))
                }
            };
        }
        if let Tables::Script(t) = &self.tables {
            if let Some(j) = t.consts.get(name) {
                let i = self.script.unwrap_or_default();
                return Ok(format!("s{i}_c{j}(f)?"));
            }
            if t.fns.contains_key(name) {
                return Err(no("function value", name));
            }
        }
        Ok(match name {
            "undefined" => "rt::Value::Undefined".into(),
            "NaN" => "rt::Value::Real(f64::NAN)".into(),
            "Infinity" => "rt::Value::Real(f64::INFINITY)".into(),
            _ => return Err(no("global", name)),
        })
    }

    fn member(&mut self, base: &'p Expr, name: &str) -> Result<String, Refused> {
        self.member_as(base, name, "get")
    }

    /// What `e` is, where the code only looks into it at once (`e.length`,
    /// `e.name`): a list a QML property declares is read as a copy there,
    /// as nothing can tell it from the list itself.
    fn peeked(&mut self, e: &'p Expr) -> Result<String, Refused> {
        match e {
            Expr::Member(base, name) => self.member_as(base, name, "peek"),
            _ => self.base(e),
        }
    }

    /// What `e` is, where the code looks into it while it runs more
    /// (`e[i]`, `for (… of e)`, `e.indexOf(…)`, `e.map(…)`): read as a
    /// copy as [`Self::peeked`] reads it, and checked with `f.still`
    /// once what runs in between has: a write made there, or a handler or
    /// function run, could show in the property's own list.
    fn looked_into(&mut self, e: &'p Expr) -> Result<Looked, Refused> {
        let plain = |value| Looked {
            lets: String::new(),
            value,
            check: String::new(),
        };
        let Expr::Member(base, name) = e else {
            return Ok(plain(self.base(e)?));
        };
        Ok(match self.member_read(base, name)? {
            Read::Value(v) => plain(v),
            Read::Of(b, f) => {
                let (x, y, k) = (self.local(), self.local(), self.local());
                Looked {
                    lets: format!(
                        "let ({x}, {k}) = {{ let {y} = {b}; {f}.look(&{y}, {name:?})? }};\n"
                    ),
                    value: x,
                    check: format!("f.still({k})?;\n"),
                }
            }
        })
    }

    /// `base.name`, read with the frame's `read` (`get`, `peek` or `hand`).
    fn member_as(&mut self, base: &'p Expr, name: &str, read: &str) -> Result<String, Refused> {
        Ok(match self.member_read(base, name)? {
            Read::Value(v) => v,
            Read::Of(b, f) => {
                let x = self.local();
                format!("{{ let {x} = {b}; {f}.{read}(&{x}, {name:?})? }}")
            }
        })
    }

    /// `base.name`: what it is, or the base it is read from.
    fn member_read(&mut self, base: &'p Expr, name: &str) -> Result<Read, Refused> {
        if let Some(n) = self.enum_key(base, name) {
            return Ok(Read::Value(format!(
                "rt::Value::Real({})",
                number(n as f64)
            )));
        }
        if let Expr::Name(b) = base {
            if let Some(i) = self.namespace(b) {
                let Some((i, j)) = self
                    .table(i)
                    .and_then(|t| Some((t.at, *t.consts.get(name)?)))
                else {
                    return Err(no("script member", format!("{b}.{name}")));
                };
                return Ok(Read::Value(format!("s{i}_c{j}(f)?")));
            }
            if let Some((_, Arg::Type(_))) = self.param_of(b)
                && self.lookup(b).is_none()
            {
                return Err(no("member of a type", format!("{b}.{name}")));
            }
            if b == "Math" && self.global(b) {
                let c = match name {
                    "PI" => core::f64::consts::PI,
                    "E" => core::f64::consts::E,
                    "LN2" => core::f64::consts::LN_2,
                    "LN10" => core::f64::consts::LN_10,
                    "LOG2E" => core::f64::consts::LOG2_E,
                    "LOG10E" => core::f64::consts::LOG10_E,
                    "SQRT2" => core::f64::consts::SQRT_2,
                    "SQRT1_2" => core::f64::consts::FRAC_1_SQRT_2,
                    _ => return Err(no("member of a type", format!("Math.{name}"))),
                };
                return Ok(Read::Value(format!("rt::Value::Real({})", number(c))));
            }
        }
        // `__ljos_vt(o, "font").bold`: what the stand-in reads is what
        // the value has.
        if let Some(object) = self.value_at(base)? {
            let x = self.local();
            return Ok(Read::Value(format!(
                "{{ let {x} = {object}; f.get(&{x}, {name:?})? }}"
            )));
        }
        let through = self.through(base);
        Ok(Read::Of(self.peeked(base)?, through))
    }

    /// `__ljos_vt(object, "name")` and `__ljos_vl(now, put)`, what the
    /// compiler makes of a value type's member written through: the value
    /// they stand in for, read. The first has a number more where the
    /// compiler knows that it is an object.
    fn value_at(&mut self, e: &'p Expr) -> Result<Option<String>, Refused> {
        let Expr::Call { callee, args } = e else {
            return Ok(None);
        };
        let Expr::Name(f) = &**callee else {
            return Ok(None);
        };
        if !self.global(f) {
            return Ok(None);
        }
        match (f.as_str(), &args[..]) {
            (
                "__ljos_vt",
                [object, Expr::String(name)] | [object, Expr::String(name), Expr::Number(_)],
            ) => {
                let f = self.through(object);
                let o = self.object(object)?;
                let x = self.local();
                Ok(Some(format!(
                    "{{ let {x} = {o}; {f}.get(&{x}, {name:?})? }}"
                )))
            }
            ("__ljos_vl", [now, _] | [now, _, Expr::Number(_)]) => Ok(Some(self.expr(now, true)?)),
            _ => Ok(None),
        }
    }

    /// `Key.Escape`, `Text.WrapMode.WordWrap`: a number the compiler has
    /// already resolved.
    fn enum_key(&self, base: &Expr, key: &str) -> Option<i64> {
        let (name, scope) = match base {
            Expr::Name(name) => (name.as_str(), None),
            Expr::Member(inner, scope) => match &**inner {
                Expr::Name(name) => (name.as_str(), Some(scope.as_str())),
                _ => return None,
            },
            _ => return None,
        };
        if self.lookup(name).is_some() {
            return None;
        }
        let binding = self.binding?;
        binding.refs.iter().find_map(|r| match &r.resolved {
            Resolved::Enum(e)
                if (r.name == name || crate::is_type(binding, name, &e.ty))
                    && e.key == key
                    && e.scope.as_deref() == scope.or(e.scope.as_deref()) =>
            {
                if scope.is_some() && e.scope.as_deref() != scope {
                    return None;
                }
                e.value
            }
            _ => None,
        })
    }

    fn args(&mut self, args: &'p [Expr]) -> Result<(String, String), Refused> {
        let mut lets = String::new();
        let mut names = Vec::with_capacity(args.len());
        for a in args {
            let a = self.expr(a, true)?;
            let x = self.local();
            let _ = write!(lets, "let {x} = {a}; ");
            names.push(x);
        }
        Ok((lets, names.join(", ")))
    }

    /// A call of a script module's function `s{i}_f{j}`. A member handed
    /// to it is read with the frame's `hand`: a list a QML property
    /// declares goes in as a copy, which the function cannot tell from the
    /// property's own list as long as nothing is written while it runs and
    /// the copy does not come back out of it. The frame checks both when
    /// the call is done and leaves the call to the script when either
    /// happened.
    fn script_call(&mut self, i: usize, j: usize, args: &'p [Expr]) -> Result<String, Refused> {
        if !args.iter().any(|a| matches!(a, Expr::Member(..))) {
            let (lets, names) = self.args(args)?;
            return Ok(format!("{{ {lets}s{i}_f{j}(f, &[{names}])? }}"));
        }
        let mark = self.local();
        let mut lets = String::new();
        let mut names = Vec::with_capacity(args.len());
        for a in args {
            let a = match a {
                Expr::Member(base, name) => self.member_as(base, name, "hand")?,
                a => self.expr(a, true)?,
            };
            let x = self.local();
            let _ = write!(lets, "let {x} = {a}; ");
            names.push(x);
        }
        let back = self.local();
        let names = names.join(", ");
        Ok(format!(
            "{{ let {mark} = f.mark(); {lets}let {back} = s{i}_f{j}(f, &[{names}])?; f.handed_back({mark}, {back})? }}"
        ))
    }

    fn builtin(
        &mut self,
        f: &str,
        lead: Option<String>,
        args: &'p [Expr],
    ) -> Result<String, Refused> {
        let (lets, mut names) = self.args(args)?;
        if let Some(lead) = lead {
            names = if names.is_empty() {
                lead
            } else {
                format!("{lead}, {names}")
            };
        }
        Ok(format!(
            "{{ {lets}f.builtin(rt::Builtin::{f}, &[{names}])? }}"
        ))
    }

    fn call(&mut self, callee: &'p Expr, args: &'p [Expr], used: bool) -> Result<String, Refused> {
        match callee {
            Expr::Arrow(body) => self.inline(body, args),
            Expr::Name(name) => self.call_name(name, args),
            Expr::Member(base, method) => self.call_member(base, method, args, used),
            _ => Err(no("function call", "of a value")),
        }
    }

    fn call_name(&mut self, name: &str, args: &'p [Expr]) -> Result<String, Refused> {
        if self.lookup(name).is_some() || self.param_of(name).is_some() {
            return Err(no("function call", "of a value"));
        }
        if let Tables::Script(t) = &self.tables
            && let Some(j) = t.fns.get(name).copied()
        {
            let i = self.script.unwrap_or_default();
            let (lets, names) = self.args(args)?;
            return Ok(format!("{{ {lets}s{i}_f{j}(f, &[{names}])? }}"));
        }
        if self.sibling(name) {
            return Err(no("function call", "of a value"));
        }
        let f = match name {
            "__ljos_single" => {
                return match args {
                    [Expr::Name(p)] if self.param_of(p).is_some() => self.name(p),
                    _ => Err(no("global function call", name)),
                };
            }
            // `o.Name`, which may be what the type `Name` attaches to `o`.
            "__ljos_att" => {
                let [o, Expr::String(module), Expr::String(ty)] = args else {
                    return Err(no("global function call", name));
                };
                let o = self.expr(o, true)?;
                let x = self.local();
                return Ok(format!(
                    "{{ let {x} = {o}; f.attached(&{x}, {module:?}, {ty:?})? }}"
                ));
            }
            "$is" => {
                let [s, p] = args else {
                    return Err(no("global function call", "$is"));
                };
                let s = self.expr(s, true)?;
                let p = self.expr(p, true)?;
                let (x, y) = (self.local(), self.local());
                return Ok(format!(
                    "{{ let {x} = {s}; let {y} = {p}; rt::Value::Bool(f.is(&{x}, &{y})?) }}"
                ));
            }
            "qsTr" => {
                // A script's own texts are in its own context, which the
                // code does not have.
                let Some(context) = self
                    .module
                    .context
                    .clone()
                    .filter(|_| self.binding.is_some())
                else {
                    return Err(no("global function call", name));
                };
                return self.builtin("QsTr", Some(format!("rt::make::text({context:?})")), args);
            }
            "qsTranslate" => "QsTranslate",
            "qsTrId" => "QsTrId",
            "QT_TR_NOOP" | "QT_TRID_NOOP" => "TrNoop",
            "QT_TRANSLATE_NOOP" => "TranslateNoop",
            "__ljos_message" => "Message",
            "Number" => "Number",
            "String" => "String",
            "Boolean" => "Boolean",
            "isNaN" => "IsNaN",
            "isFinite" => "IsFinite",
            _ => return Err(no("global function call", name)),
        };
        self.builtin(f, None, args)
    }

    fn call_member(
        &mut self,
        base: &'p Expr,
        method: &str,
        args: &'p [Expr],
        used: bool,
    ) -> Result<String, Refused> {
        if let Expr::Name(b) = base {
            if self.global(b) {
                match b.as_str() {
                    "Math" => {
                        let Some(f) = math(method) else {
                            return Err(no("global function call", format!("Math.{method}")));
                        };
                        return self.builtin(f, None, args);
                    }
                    "Qt" => {
                        let Some(f) = qt(method) else {
                            return Err(no("global function call", format!("Qt.{method}")));
                        };
                        return self.builtin(f, None, args);
                    }
                    "Date" if method == "now" && args.is_empty() => return Ok("f.now()?".into()),
                    _ => {}
                }
            }
            if let Some(i) = self.namespace(b) {
                let Some((i, j)) = self
                    .table(i)
                    .and_then(|t| Some((t.at, *t.fns.get(method)?)))
                else {
                    return Err(no("script function", format!("{b}.{method}")));
                };
                return self.script_call(i, j, args);
            }
            if method == "push"
                && self.fresh.contains(b.as_str())
                && let Some(local) = self.lookup(b)
                && let [a] = args
            {
                let a = self.expr(a, true)?;
                let x = self.local();
                return Ok(format!(
                    "{{ let {x} = {a}; rt::make::push(&mut {}, {x}) }}",
                    local.rust
                ));
            }
        }
        if let [Expr::Arrow(body)] = args
            && let Some(code) = self.callback(base, method, body)?
        {
            return Ok(code);
        }
        if matches!(
            method,
            "push"
                | "pop"
                | "shift"
                | "unshift"
                | "splice"
                | "sort"
                | "reverse"
                | "fill"
                | "copyWithin"
        ) {
            return Err(no(
                "method call",
                format!(".{method}() of an array not made here"),
            ));
        }
        // Counted as compiled, such a call would stop on every value it
        // meets and run dynamically each time, unseen by `--stats`.
        // An object's own method is its own, whatever its name.
        if JS_METHODS.contains(&method) && !RUN_METHODS.contains(&method) && !self.an_object(base) {
            return Err(no(
                "method call",
                format!(".{method}(), which compiled code does not have"),
            ));
        }
        if let Some(object) = self.value_at(base)? {
            let (lets, names) = self.args(args)?;
            let x = self.local();
            return Ok(format!(
                "{{ let {x} = {object}; {lets}f.call(&{x}, {method:?}, &[{names}], {used})? }}"
            ));
        }
        let f = self.through(base);
        let Looked {
            lets: look,
            value: r,
            check,
        } = self.looked_into(base)?;
        let x = self.local();
        let (lets, names) = self.args(args)?;
        // A binding may call what it likes, as its script would: what the
        // call does is the callee's, and the frame stops for good (not
        // over again) once anything it ran has had an effect.
        if look.is_empty() {
            return Ok(format!(
                "{{ let {x} = {r}; {lets}{f}.call(&{x}, {method:?}, &[{names}], {used})? }}"
            ));
        }
        Ok(format!(
            "{{ {look}{lets}let {x} = {f}.call(&{r}, {method:?}, &[{names}], {used})?; {check}{x} }}"
        ))
    }

    /// `list.map((item, index) => …)` and its kin, run in place over the
    /// items of an array.
    fn callback(
        &mut self,
        base: &'p Expr,
        method: &str,
        body: &'p Body,
    ) -> Result<Option<String>, Refused> {
        let (start, each, end) = match method {
            "map" => (
                "rt::make::list([])",
                "rt::make::push(&mut {out}, {v});",
                "{out}",
            ),
            "filter" => (
                "rt::make::list([])",
                "if rt::make::truthy(&{v}) { rt::make::push(&mut {out}, {item}); }",
                "{out}",
            ),
            "some" => (
                "rt::Value::Bool(false)",
                "if rt::make::truthy(&{v}) { break {l} rt::Value::Bool(true); }",
                "{out}",
            ),
            "every" => (
                "rt::Value::Bool(true)",
                "if !rt::make::truthy(&{v}) { break {l} rt::Value::Bool(false); }",
                "{out}",
            ),
            "find" => (
                "rt::Value::Undefined",
                "if rt::make::truthy(&{v}) { break {l} {item}; }",
                "{out}",
            ),
            "findIndex" => (
                "rt::Value::Real(-1.0)",
                "if rt::make::truthy(&{v}) { break {l} rt::Value::Real({k} as f64); }",
                "{out}",
            ),
            "forEach" => ("rt::Value::Undefined", "let _ = {v};", "{out}"),
            _ => return Ok(None),
        };
        if body.formals.len() > 2 {
            return Err(no("closure", format!("{method} with the array itself")));
        }
        let made = self.made_in(base);
        let Looked {
            lets: look,
            value: r,
            check,
        } = self.looked_into(base)?;
        let (l, a) = (self.label("l"), self.label("a"));
        let (out, k, item, v) = (self.local(), self.local(), self.local(), self.local());
        // The arrow sees the names around it, and no loop or switch.
        let jumps = core::mem::take(&mut self.jumps);
        let chains = core::mem::take(&mut self.chains);
        self.scopes.push(HashMap::new());
        let mut code = String::new();
        let mut done = Ok(());
        for (n, name) in body.formals.iter().enumerate() {
            if self.visible(name) {
                done = Err(no("statement", "a variable that shadows a name"));
                break;
            }
            let rust = self.local();
            let (init, made) = if n == 0 {
                (format!("{item}.clone()"), made)
            } else {
                (format!("rt::Value::Real({k} as f64)"), Made::Elsewhere)
            };
            let _ = writeln!(code, "let mut {rust} = {init};");
            self.declare(name, rust, false, made);
        }
        match &body.code {
            Code::Statements(list) => self.runs_for_each(None, list),
            Code::Expression(e) => self.runs_for_each([e], &[]),
        }
        let got = done.and_then(|()| self.arrow_body(body, &a));
        self.scopes.pop();
        self.jumps = jumps;
        self.chains = chains;
        let got = got?;
        let each = each
            .replace("{out}", &out)
            .replace("{v}", &v)
            .replace("{item}", &item)
            .replace("{l}", &l)
            .replace("{k}", &k);
        let end = end.replace("{out}", &out);
        let x = self.local();
        let done = format!(
            "{l}: {{ let {x} = {r}; let mut {out} = {start}; \
             for ({k}, {item}) in f.items(&{x})?.into_iter().enumerate() {{\nf.tick()?;\n{check}{code}let {v} = {got};\n{each}\n}} {end} }}"
        );
        if look.is_empty() {
            return Ok(Some(done));
        }
        let y = self.local();
        Ok(Some(format!("{{ {look}let {y} = {done}; {check}{y} }}")))
    }

    /// An arrow's body, run in place: its value, through `break 'a`.
    fn arrow_body(&mut self, body: &'p Body, a: &str) -> Result<String, Refused> {
        match &body.code {
            Code::Expression(e) => self.expr(e, true),
            Code::Statements(list) => {
                self.rets.push(Ret::Inline {
                    label: a.to_string(),
                });
                let mut code = String::new();
                let done = self.statements(list, &mut code);
                self.rets.pop();
                done?;
                Ok(format!("{a}: {{\n{code}rt::Value::Undefined\n}}"))
            }
        }
    }

    /// `((a, b) => …)(x, y)`: the arrow called where it is written.
    fn inline(&mut self, body: &'p Body, args: &'p [Expr]) -> Result<String, Refused> {
        let mut code = String::from("{\n");
        let mut values = Vec::with_capacity(args.len());
        for a in args {
            let value = self.expr(a, true)?;
            // An argument after this one may give a local something else.
            let made = self.made(a);
            let x = self.local();
            let _ = writeln!(code, "let {x} = {value};");
            values.push((x, made));
        }
        let a = self.label("a");
        let jumps = core::mem::take(&mut self.jumps);
        let chains = core::mem::take(&mut self.chains);
        self.scopes.push(HashMap::new());
        let mut done = Ok(());
        for (n, name) in body.formals.iter().enumerate() {
            if self.visible(name) {
                done = Err(no("statement", "a variable that shadows a name"));
                break;
            }
            let rust = self.local();
            let (init, made) = values
                .get(n)
                .cloned()
                .unwrap_or_else(|| ("rt::Value::Undefined".into(), Made::Elsewhere));
            let _ = writeln!(code, "let mut {rust} = {init};");
            self.declare(name, rust, false, made);
        }
        let got = done.and_then(|()| self.arrow_body(body, &a));
        self.scopes.pop();
        self.jumps = jumps;
        self.chains = chains;
        let _ = writeln!(code, "{}\n}}", got?);
        Ok(code)
    }

    fn assign(
        &mut self,
        op: Option<BinaryOp>,
        target: &'p Expr,
        value: &'p Expr,
    ) -> Result<String, Refused> {
        match target {
            Expr::Name(name) => {
                let Some(local) = self.lookup(name) else {
                    return Err(no("assignment to a name", name.clone()));
                };
                if local.constant {
                    return Err(no("assignment", format!("to {name}")));
                }
                let r = &local.rust;
                let given = self.expr(value, true)?;
                // The value is made before the name has it, and may write a
                // member of what the name holds until then.
                if op.is_none() {
                    self.may_hold(name, self.made(value));
                }
                let (value, x, y) = (given, self.local(), self.local());
                Ok(match op {
                    None => format!("{{ let {x} = {value}; {r} = {x}.clone(); {x} }}"),
                    Some(op) => format!(
                        "{{ let {y} = {r}.clone(); let {x} = {value}; let {x} = f.bin(rt::BinaryOp::{op:?}, &{y}, &{x})?; {r} = {x}.clone(); {x} }}"
                    ),
                })
            }
            Expr::Member(base, name) => {
                self.writable(base, name)?;
                let object = match self.value_at(base)? {
                    Some(o) => o,
                    None => self.object(base)?,
                };
                self.effects = true;
                let f = self.through(base);
                let value = self.expr(value, true)?;
                let (o, x, y) = (self.local(), self.local(), self.local());
                Ok(match op {
                    None => format!(
                        "{{ let {o} = {object}; let {x} = {value}; {f}.put(&{o}, {name:?}, {x}.clone())?; {x} }}"
                    ),
                    Some(op) => format!(
                        "{{ let {o} = {object}; let {y} = {f}.get(&{o}, {name:?})?; let {x} = {value}; let {x} = f.bin(rt::BinaryOp::{op:?}, &{y}, &{x})?; {f}.put(&{o}, {name:?}, {x}.clone())?; {x} }}"
                    ),
                })
            }
            _ => Err(no("assignment", "to an element")),
        }
    }

    fn update(
        &mut self,
        increment: bool,
        prefix: bool,
        target: &'p Expr,
    ) -> Result<String, Refused> {
        let op = if increment { "+" } else { "-" };
        let (x, y) = (self.local(), self.local());
        let give = if prefix { &y } else { &x };
        match target {
            Expr::Name(name) => {
                let Some(local) = self.lookup(name) else {
                    return Err(no("assignment to a name", name.clone()));
                };
                if local.constant {
                    return Err(no("assignment", format!("++ or -- of {name}")));
                }
                let r = &local.rust;
                Ok(format!(
                    "{{ let {x} = f.number(&{r})?; let {y} = {x} {op} 1.0; {r} = rt::Value::Real({y}); rt::Value::Real({give}) }}"
                ))
            }
            Expr::Member(base, name) => {
                self.writable(base, name)?;
                let object = self.object(base)?;
                let f = self.through(base);
                self.effects = true;
                let o = self.local();
                Ok(format!(
                    "{{ let {o} = {object}; let {x} = f.number(&{f}.get(&{o}, {name:?})?)?; let {y} = {x} {op} 1.0; {f}.put(&{o}, {name:?}, rt::Value::Real({y}))?; rt::Value::Real({give}) }}"
                ))
            }
            _ => Err(no("assignment", "++ or -- of an element")),
        }
    }
}

/// The methods `rt::Frame::call` runs on a value that is not an object:
/// an array's that change nothing (a string runs `slice`, `indexOf`,
/// `includes`, `concat` and `split` as well), and a string's or a number's that are
/// builtins. Kept with the runtime's `list_method`, `text_method` and
/// `method_builtin`.
const RUN_METHODS: &[&str] = &[
    "indexOf",
    "includes",
    "slice",
    "concat",
    "join",
    "split",
    "toFixed",
    "toString",
    "toUpperCase",
    "toLowerCase",
    "trim",
    "arg",
];

/// The methods of the standard's strings, numbers, arrays, objects and
/// functions (ECMA-262). A call of one of these names is on such a value
/// far more often than on an object's method of the same name, so one the
/// runtime does not run is refused rather than counted as compiled.
const JS_METHODS: &[&str] = &[
    // String.prototype
    "at",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "concat",
    "endsWith",
    "includes",
    "indexOf",
    "isWellFormed",
    "lastIndexOf",
    "localeCompare",
    "match",
    "matchAll",
    "normalize",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "replaceAll",
    "search",
    "slice",
    "split",
    "startsWith",
    "substr",
    "substring",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toUpperCase",
    "toWellFormed",
    "trim",
    "trimEnd",
    "trimStart",
    "trimLeft",
    "trimRight",
    // Array.prototype, but what changes the array (refused above)
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "join",
    "keys",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "toReversed",
    "toSorted",
    "toSpliced",
    "values",
    "with",
    // Number.prototype
    "toExponential",
    "toFixed",
    "toPrecision",
    // Object.prototype
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    // Function.prototype
    "apply",
    "bind",
    "call",
];

fn math(name: &str) -> Option<&'static str> {
    Some(match name {
        "abs" => "MathAbs",
        "acos" => "MathAcos",
        "asin" => "MathAsin",
        "atan" => "MathAtan",
        "atan2" => "MathAtan2",
        "cbrt" => "MathCbrt",
        "ceil" => "MathCeil",
        "cos" => "MathCos",
        "exp" => "MathExp",
        "floor" => "MathFloor",
        "log" => "MathLog",
        "log10" => "MathLog10",
        "log2" => "MathLog2",
        "max" => "MathMax",
        "min" => "MathMin",
        "pow" => "MathPow",
        "round" => "MathRound",
        "sign" => "MathSign",
        "sin" => "MathSin",
        "sqrt" => "MathSqrt",
        "tan" => "MathTan",
        "trunc" => "MathTrunc",
        _ => return None,
    })
}

fn qt(name: &str) -> Option<&'static str> {
    Some(match name {
        "rgba" => "QtRgba",
        "hsla" => "QtHsla",
        "hsva" => "QtHsva",
        "point" => "QtPoint",
        "size" => "QtSize",
        "rect" => "QtRect",
        "vector2d" => "QtVector2d",
        "vector3d" => "QtVector3d",
        "vector4d" => "QtVector4d",
        "quaternion" => "QtQuaternion",
        "lighter" => "QtLighter",
        "darker" => "QtDarker",
        "alpha" => "QtAlpha",
        "tint" => "QtTint",
        _ => return None,
    })
}

/// Whether a constant's value is the same each time it is made: no call
/// but of `Math`, no write, no closure.
fn pure(e: &Expr) -> bool {
    match e {
        Expr::Number(_)
        | Expr::String(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Undefined
        | Expr::Name(_) => true,
        Expr::Member(b, _) | Expr::Unary(_, b) | Expr::Chain(b) | Expr::Optional(b) => pure(b),
        Expr::Binary(_, a, b)
        | Expr::Index(a, b)
        | Expr::Nullish(a, b)
        | Expr::In(a, b)
        | Expr::Logical { a, b, .. } => pure(a) && pure(b),
        Expr::Conditional {
            test,
            then,
            otherwise,
        } => pure(test) && pure(then) && pure(otherwise),
        Expr::Array(items) | Expr::Sequence(items) => items.iter().all(pure),
        Expr::Object(fields) => fields.iter().all(|(_, v)| pure(v)),
        Expr::Call { callee, args } => {
            matches!(&**callee, Expr::Member(b, m)
                if matches!(&**b, Expr::Name(n) if n == "Math") && math(m).is_some())
                && args.iter().all(pure)
        }
        Expr::Assign { .. } | Expr::Update { .. } | Expr::Arrow(_) => false,
    }
}

/// Whether a pure expression makes an array or a record anywhere in it.
fn makes_object(e: &Expr) -> bool {
    match e {
        Expr::Array(_) | Expr::Object(_) | Expr::Arrow(_) => true,
        Expr::Member(b, _) | Expr::Unary(_, b) | Expr::Chain(b) | Expr::Optional(b) => {
            makes_object(b)
        }
        Expr::Binary(_, a, b)
        | Expr::Index(a, b)
        | Expr::Nullish(a, b)
        | Expr::In(a, b)
        | Expr::Logical { a, b, .. } => makes_object(a) || makes_object(b),
        Expr::Conditional {
            test,
            then,
            otherwise,
        } => makes_object(test) || makes_object(then) || makes_object(otherwise),
        Expr::Sequence(items) => items.iter().any(makes_object),
        Expr::Call { args, .. } => args.iter().any(makes_object),
        _ => false,
    }
}

// ---- what a body names ------------------------------------------------------

fn names_in_body(body: &Body, f: &mut impl FnMut(&str)) {
    parts_in_body(body, &mut |part| {
        if let Part::Expr(Expr::Name(n)) = part {
            f(n);
        }
    });
}

fn names_in_expr(e: &Expr, f: &mut impl FnMut(&str)) {
    parts_in_expr(e, &mut |part| {
        if let Part::Expr(Expr::Name(n)) = part {
            f(n);
        }
    });
}

/// The name `e` gives a value to, as `name = value`, and the value.
fn given_to_a_name(e: &Expr) -> Option<(&str, &Expr)> {
    match e {
        Expr::Assign {
            op: None,
            target,
            value,
        } => match &**target {
            Expr::Name(name) => Some((name, value)),
            _ => None,
        },
        _ => None,
    }
}

/// A place in the code that gives a name a value.
struct Giving<'e> {
    name: &'e str,
    /// The name is declared there.
    declares: bool,
    given: Given<'e>,
}

enum Given<'e> {
    /// Nothing the code made.
    Nothing,
    Value(&'e Expr),
    /// Each element of the list, in turn.
    ElementOf(&'e Expr),
}

/// Adds what `part` itself gives to names, and nothing of the parts in it.
fn givings_of<'e>(part: Part<'e>, out: &mut Vec<Giving<'e>>) {
    let mut declared = |name: &'e str, given| {
        out.push(Giving {
            name,
            declares: true,
            given,
        });
    };
    match part {
        Part::Stmt(Stmt::Let { name, init, .. }) => {
            declared(name, init.as_ref().map_or(Given::Nothing, Given::Value));
        }
        Part::Stmt(Stmt::ForOf { name, iter, .. }) => declared(name, Given::ElementOf(iter)),
        Part::Stmt(_) => {}
        Part::Expr(Expr::Call { callee, args }) => match (&**callee, &args[..]) {
            (Expr::Arrow(body), _) => {
                for (n, name) in body.formals.iter().enumerate() {
                    declared(name, args.get(n).map_or(Given::Nothing, Given::Value));
                }
            }
            // `list.forEach((it, at) => …)`, and the others of its kind.
            (Expr::Member(list, _), [Expr::Arrow(body), ..]) => {
                for (n, name) in body.formals.iter().enumerate() {
                    let given = match n {
                        0 => Given::ElementOf(list),
                        _ => Given::Nothing,
                    };
                    declared(name, given);
                }
            }
            _ => {}
        },
        Part::Expr(e) => {
            if let Some((name, value)) = given_to_a_name(e) {
                out.push(Giving {
                    name,
                    declares: false,
                    given: Given::Value(value),
                });
            }
        }
    }
}

/// What the walkers below come to.
#[derive(Clone, Copy)]
enum Part<'e> {
    Stmt(&'e Stmt),
    Expr(&'e Expr),
}

fn parts_in_body<'e>(body: &'e Body, f: &mut impl FnMut(Part<'e>)) {
    match &body.code {
        Code::Statements(list) => list.iter().for_each(|s| parts_in_stmt(s, f)),
        Code::Expression(e) => parts_in_expr(e, f),
    }
}

/// `s` and every part of it, the outer one first.
fn parts_in_stmt<'e>(s: &'e Stmt, f: &mut impl FnMut(Part<'e>)) {
    f(Part::Stmt(s));
    match s {
        Stmt::Expr(e) | Stmt::Using { init: e, .. } => parts_in_expr(e, f),
        Stmt::Let { init, .. } => init.iter().for_each(|e| parts_in_expr(e, f)),
        Stmt::If {
            test,
            then,
            otherwise,
        } => {
            parts_in_expr(test, f);
            then.iter()
                .chain(otherwise)
                .for_each(|s| parts_in_stmt(s, f));
        }
        Stmt::Return(e) => e.iter().for_each(|e| parts_in_expr(e, f)),
        Stmt::Switch { on, cases } => {
            parts_in_expr(on, f);
            for (test, body) in cases {
                test.iter().for_each(|e| parts_in_expr(e, f));
                body.iter().for_each(|s| parts_in_stmt(s, f));
            }
        }
        Stmt::Break | Stmt::Continue => {}
        Stmt::Block(list) => list.iter().for_each(|s| parts_in_stmt(s, f)),
        Stmt::Loop {
            init,
            test,
            update,
            body,
            ..
        } => {
            init.iter().chain(body).for_each(|s| parts_in_stmt(s, f));
            test.iter().chain(update).for_each(|e| parts_in_expr(e, f));
        }
        Stmt::ForOf { iter, body, .. } => {
            parts_in_expr(iter, f);
            body.iter().for_each(|s| parts_in_stmt(s, f));
        }
    }
}

/// `e` and every part of it, an arrow's body too, the outer one first.
fn parts_in_expr<'e>(e: &'e Expr, f: &mut impl FnMut(Part<'e>)) {
    f(Part::Expr(e));
    match e {
        Expr::Number(_)
        | Expr::String(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Undefined
        | Expr::Name(_) => {}
        Expr::Member(b, _) | Expr::Unary(_, b) | Expr::Chain(b) | Expr::Optional(b) => {
            parts_in_expr(b, f);
        }
        Expr::Binary(_, a, b)
        | Expr::Index(a, b)
        | Expr::Nullish(a, b)
        | Expr::In(a, b)
        | Expr::Logical { a, b, .. } => {
            parts_in_expr(a, f);
            parts_in_expr(b, f);
        }
        Expr::Conditional {
            test,
            then,
            otherwise,
        } => {
            parts_in_expr(test, f);
            parts_in_expr(then, f);
            parts_in_expr(otherwise, f);
        }
        Expr::Array(items) | Expr::Sequence(items) => {
            items.iter().for_each(|e| parts_in_expr(e, f))
        }
        Expr::Object(fields) => fields.iter().for_each(|(_, e)| parts_in_expr(e, f)),
        Expr::Call { callee, args } => {
            parts_in_expr(callee, f);
            args.iter().for_each(|e| parts_in_expr(e, f));
        }
        Expr::Assign { target, value, .. } => {
            parts_in_expr(target, f);
            parts_in_expr(value, f);
        }
        Expr::Update { target, .. } => parts_in_expr(target, f),
        Expr::Arrow(body) => parts_in_body(body, f),
    }
}

// ---- arrays the code changes ------------------------------------------------

/// The variables of a body given an array where they are declared that
/// nothing else ever has: each declared once, and named only to push to,
/// to read its length or an element, or to be what the function returns.
/// `push` changes the code's own copy of the list, which is the array's
/// only one there.
fn fresh_lists(body: &Body) -> HashSet<String> {
    let mut candidates: HashMap<String, usize> = HashMap::new();
    let mut declared: HashMap<String, usize> = HashMap::new();
    for formal in &body.formals {
        *declared.entry(formal.clone()).or_default() += 1;
    }
    declarations(body, &mut candidates, &mut declared);
    candidates
        .into_keys()
        .filter(|n| declared.get(n).copied() == Some(1) && !body_escapes(n, body, false))
        .collect()
}

fn declarations(
    body: &Body,
    candidates: &mut HashMap<String, usize>,
    declared: &mut HashMap<String, usize>,
) {
    fn stmt(s: &Stmt, c: &mut HashMap<String, usize>, d: &mut HashMap<String, usize>) {
        match s {
            Stmt::Let { name, init, .. } => {
                *d.entry(name.clone()).or_default() += 1;
                if matches!(init, Some(Expr::Array(_))) {
                    *c.entry(name.clone()).or_default() += 1;
                }
                init.iter().for_each(|e| expr(e, c, d));
            }
            Stmt::Using { name, init } => {
                *d.entry(name.clone()).or_default() += 1;
                expr(init, c, d);
            }
            Stmt::ForOf { name, iter, body } => {
                *d.entry(name.clone()).or_default() += 1;
                expr(iter, c, d);
                body.iter().for_each(|s| stmt(s, c, d));
            }
            Stmt::Expr(e) => expr(e, c, d),
            Stmt::Return(e) => e.iter().for_each(|e| expr(e, c, d)),
            Stmt::If {
                test,
                then,
                otherwise,
            } => {
                expr(test, c, d);
                then.iter().chain(otherwise).for_each(|s| stmt(s, c, d));
            }
            Stmt::Switch { on, cases } => {
                expr(on, c, d);
                for (t, b) in cases {
                    t.iter().for_each(|e| expr(e, c, d));
                    b.iter().for_each(|s| stmt(s, c, d));
                }
            }
            Stmt::Block(list) => list.iter().for_each(|s| stmt(s, c, d)),
            Stmt::Loop {
                init,
                test,
                update,
                body,
                ..
            } => {
                init.iter().chain(body).for_each(|s| stmt(s, c, d));
                test.iter().chain(update).for_each(|e| expr(e, c, d));
            }
            Stmt::Break | Stmt::Continue => {}
        }
    }
    fn expr(e: &Expr, c: &mut HashMap<String, usize>, d: &mut HashMap<String, usize>) {
        // Only an arrow declares anything inside an expression.
        let mut arrows = Vec::new();
        collect_arrows(e, &mut arrows);
        for body in arrows {
            for formal in &body.formals {
                *d.entry(formal.clone()).or_default() += 1;
            }
            match &body.code {
                Code::Statements(list) => list.iter().for_each(|s| stmt(s, c, d)),
                Code::Expression(e) => expr(e, c, d),
            }
        }
    }
    match &body.code {
        Code::Statements(list) => list.iter().for_each(|s| stmt(s, candidates, declared)),
        Code::Expression(e) => expr(e, candidates, declared),
    }
}

/// The arrows directly inside `e`, not inside another arrow.
fn collect_arrows<'e>(e: &'e Expr, out: &mut Vec<&'e Body>) {
    match e {
        Expr::Arrow(body) => out.push(body),
        Expr::Number(_)
        | Expr::String(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Undefined
        | Expr::Name(_) => {}
        Expr::Member(b, _) | Expr::Unary(_, b) | Expr::Chain(b) | Expr::Optional(b) => {
            collect_arrows(b, out);
        }
        Expr::Update { target, .. } => collect_arrows(target, out),
        Expr::Binary(_, a, b)
        | Expr::Index(a, b)
        | Expr::Nullish(a, b)
        | Expr::In(a, b)
        | Expr::Logical { a, b, .. } => {
            collect_arrows(a, out);
            collect_arrows(b, out);
        }
        Expr::Assign { target, value, .. } => {
            collect_arrows(target, out);
            collect_arrows(value, out);
        }
        Expr::Conditional {
            test,
            then,
            otherwise,
        } => {
            collect_arrows(test, out);
            collect_arrows(then, out);
            collect_arrows(otherwise, out);
        }
        Expr::Array(items) | Expr::Sequence(items) => {
            items.iter().for_each(|e| collect_arrows(e, out));
        }
        Expr::Object(fields) => fields.iter().for_each(|(_, e)| collect_arrows(e, out)),
        Expr::Call { callee, args } => {
            collect_arrows(callee, out);
            args.iter().for_each(|e| collect_arrows(e, out));
        }
    }
}

fn is_name(e: &Expr, n: &str) -> bool {
    matches!(e, Expr::Name(x) if x == n)
}

fn body_escapes(n: &str, body: &Body, in_arrow: bool) -> bool {
    match &body.code {
        Code::Statements(list) => list.iter().any(|s| stmt_escapes(n, s, in_arrow)),
        Code::Expression(e) => expr_escapes(n, e),
    }
}

fn stmt_escapes(n: &str, s: &Stmt, in_arrow: bool) -> bool {
    let e = |x: &Expr| expr_escapes(n, x);
    let all = |list: &[Stmt]| list.iter().any(|s| stmt_escapes(n, s, in_arrow));
    match s {
        // The function's own result: nothing reads the variable after.
        Stmt::Return(Some(x)) if !in_arrow && is_name(x, n) => false,
        // An array a loop goes through while it changes is read live.
        Stmt::ForOf { iter, body, .. } => e(iter) || all(body),
        Stmt::Expr(x) | Stmt::Using { init: x, .. } => e(x),
        Stmt::Let { init, .. } => init.as_ref().is_some_and(|x| match x {
            Expr::Array(items) => items.iter().any(&e),
            other => e(other),
        }),
        Stmt::Return(x) => x.as_ref().is_some_and(e),
        Stmt::If {
            test,
            then,
            otherwise,
        } => e(test) || all(then) || all(otherwise),
        Stmt::Switch { on, cases } => {
            e(on)
                || cases
                    .iter()
                    .any(|(t, b)| t.as_ref().is_some_and(e) || all(b))
        }
        Stmt::Break | Stmt::Continue => false,
        Stmt::Block(list) => all(list),
        Stmt::Loop {
            init,
            test,
            update,
            body,
            ..
        } => {
            all(init) || all(body) || test.as_ref().is_some_and(e) || update.as_ref().is_some_and(e)
        }
    }
}

/// Whether `e` names `n` anywhere but as an array's receiver of `push`,
/// of `.length` or of an element read.
fn expr_escapes(n: &str, e: &Expr) -> bool {
    let x = |a: &Expr| expr_escapes(n, a);
    match e {
        Expr::Name(name) => name == n,
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null | Expr::Undefined => false,
        Expr::Call { callee, args } => {
            let receiver = match &**callee {
                Expr::Member(b, m) if m == "push" && is_name(b, n) => false,
                other => x(other),
            };
            receiver || args.iter().any(x)
        }
        Expr::Member(b, m) => !(m == "length" && is_name(b, n)) && x(b),
        // The element is read from the array as the key leaves it: an
        // array the key pushes to is the script's, whose receiver is the
        // array itself and no copy taken before the key ran.
        Expr::Index(b, i) => (!is_name(b, n) && x(b)) || x(i) || (is_name(b, n) && pushes_to(n, i)),
        Expr::Assign { target, value, .. } => {
            let target = match &**target {
                Expr::Name(t) => t == n,
                Expr::Member(b, _) | Expr::Index(b, _) if is_name(b, n) => true,
                other => x(other),
            };
            target || x(value)
        }
        Expr::Update { target, .. } => match &**target {
            Expr::Name(t) => t == n,
            Expr::Member(b, _) | Expr::Index(b, _) if is_name(b, n) => true,
            other => x(other),
        },
        Expr::Unary(_, b) | Expr::Chain(b) | Expr::Optional(b) => x(b),
        Expr::Binary(_, a, b)
        | Expr::Nullish(a, b)
        | Expr::In(a, b)
        | Expr::Logical { a, b, .. } => x(a) || x(b),
        Expr::Conditional {
            test,
            then,
            otherwise,
        } => x(test) || x(then) || x(otherwise),
        Expr::Array(items) | Expr::Sequence(items) => items.iter().any(x),
        Expr::Object(fields) => fields.iter().any(|(_, v)| x(v)),
        Expr::Arrow(body) => body_escapes(n, body, true),
    }
}

/// Whether `e` pushes to the array `n` anywhere in it.
fn pushes_to(n: &str, e: &Expr) -> bool {
    let x = |a: &Expr| pushes_to(n, a);
    match e {
        Expr::Number(_)
        | Expr::String(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Undefined
        | Expr::Name(_) => false,
        Expr::Call { callee, args } => {
            matches!(&**callee, Expr::Member(b, m) if m == "push" && is_name(b, n))
                || x(callee)
                || args.iter().any(x)
        }
        Expr::Member(b, _) | Expr::Unary(_, b) | Expr::Chain(b) | Expr::Optional(b) => x(b),
        Expr::Update { target, .. } => x(target),
        Expr::Binary(_, a, b)
        | Expr::Index(a, b)
        | Expr::Nullish(a, b)
        | Expr::In(a, b)
        | Expr::Logical { a, b, .. }
        | Expr::Assign {
            target: a,
            value: b,
            ..
        } => x(a) || x(b),
        Expr::Conditional {
            test,
            then,
            otherwise,
        } => x(test) || x(then) || x(otherwise),
        Expr::Array(items) | Expr::Sequence(items) => items.iter().any(x),
        Expr::Object(fields) => fields.iter().any(|(_, v)| x(v)),
        // An arrow that names the array escapes it already.
        Expr::Arrow(_) => false,
    }
}
