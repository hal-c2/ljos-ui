//! What the code says a value is from here on: the paths a test, an
//! assignment or a declaration tells something of, and how what the ways
//! through a branch, a loop, a `switch` or a `try` say of them meets.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ljos_front::{TypeOracle, names::Target};
use ljos_syntax::{
    GetSpan, JsText as _, Span,
    js::{
        Argument, ArrowFunctionExpression, AssignmentOperator, AssignmentTarget,
        AssignmentTargetPropertyIdentifier, BinaryExpression, BinaryOperator, BindingIdentifier,
        CallExpression, ChainElement, ComputedMemberExpression, DoWhileStatement, Expression,
        ForStatement, ForStatementInit, ForStatementLeft, Function, IfStatement, LabeledStatement,
        LogicalOperator, SimpleAssignmentTarget, Statement, SwitchStatement, TryStatement,
        UnaryOperator, VariableDeclarationKind, WhileStatement,
    },
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::{ScopeFlags, ScopeId};

use super::expr::constant;
use super::module::listed;
use super::patterns::Source;
use super::ty::{Elem, Kind, Place as Slot, Ty};
use super::{Binding, Checker, Reads};
use crate::Code;

/// How many times a loop is walked to find what it leaves its own start,
/// before what is still changing is taken as declared.
const MOST_ROUNDS: u32 = 4;

/// How deep such walks may be inside one another: a loop further in takes
/// what it assigns as declared.
const MOST_LAPS: u32 = 2;

/// A path, `o.k`, as one number: a path's own is above that of each path
/// it starts with.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) struct Key(u32);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Step<'a> {
    Local(u32),
    /// A name of QML's scope, or of the root context.
    Name(&'a str),
    /// `o.k`, `o["k"]` and `list[0]`.
    Member(Key, Cow<'a, str>),
    /// `list[at]`, by a name nothing assigns.
    At(Key, Key),
}

#[derive(Default)]
pub(super) struct Paths<'a> {
    steps: Vec<Step<'a>>,
    known: HashMap<Step<'a>, Key>,
}

impl<'a> Paths<'a> {
    fn key(&mut self, step: Step<'a>) -> Key {
        if let Some(&key) = self.known.get(&step) {
            return key;
        }
        let key = Key(u32::try_from(self.steps.len()).expect("fewer paths than characters"));
        self.steps.push(step.clone());
        self.known.insert(step, key);
        key
    }

    pub(super) fn local(&mut self, id: u32) -> Key {
        self.key(Step::Local(id))
    }

    fn step(&self, key: Key) -> &Step<'a> {
        &self.steps[key.0 as usize]
    }

    /// Whether `key` is `on`, or is read through it.
    fn depends(&self, mut key: Key, on: Key) -> bool {
        while key > on {
            match *self.step(key) {
                Step::Member(of, _) => key = of,
                Step::At(of, at) => {
                    if self.depends(at, on) {
                        return true;
                    }
                    key = of;
                }
                Step::Local(_) | Step::Name(_) => return false,
            }
        }
        key == on
    }

    fn root(&self, mut key: Key) -> Key {
        while let Step::Member(of, _) | Step::At(of, _) = *self.step(key) {
            key = of;
        }
        key
    }
}

/// What a condition, or an assignment, says a path is from here on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fact {
    key: Key,
    /// None is as declared, whatever was known of it before.
    ty: Option<Ty>,
    /// Whether an assignment says so: what was known of the paths that are
    /// read through this one ends.
    set: bool,
}

/// What a jump goes to the end of: a loop, a `switch`, a labelled
/// statement, or a function called where it is written.
#[derive(Default)]
pub(super) struct Frame<'a> {
    pub(super) labels: Vec<&'a str>,
    /// Whether a `break` with no label ends it.
    pub(super) breaks: bool,
    /// Whether a `continue` goes on with it.
    pub(super) continues: bool,
    /// Whether a `return` ends it.
    pub(super) returns: bool,
    /// How many facts there were where it starts.
    mark: usize,
    /// The facts since then at each jump to its end, and to its next lap.
    pub(super) broke: Vec<Vec<Fact>>,
    continued: Vec<Vec<Fact>>,
}

/// The facts one walk of a loop ends with, since its start: where it goes
/// round, and where its test ends it. None where it does not come to that.
pub(super) struct Lap {
    pub(super) back: Option<Vec<Fact>>,
    pub(super) out: Option<Vec<Fact>>,
}

/// A path as it is read.
#[derive(Clone, Debug)]
pub(super) struct Path {
    pub(super) key: Key,
    /// What it is now, where each `?.` on the way had a value.
    pub(super) now: Ty,
    /// What it is declared as.
    pub(super) base: Ty,
    /// Whether a `?.` on the way may have had none.
    ended: bool,
    /// What each `?.` on the way reads, with its type where it has a value.
    links: Vec<(Key, Ty)>,
}

/// What a condition holds a value to.
#[derive(Clone, Copy, Debug)]
enum Test {
    Undefined(bool),
    Null(bool),
    /// `=== "a"`, or `!==` where false.
    Literal(Ty, bool),
    /// `=== b`, where `b` is of a type of more than one value.
    Same(Ty),
    Truthy(bool),
}

/// The object an untyped `const kind = s.kind` was read of, so that a test
/// of `kind` narrows `s` as one of `s.kind` does.
#[derive(Clone, Debug)]
pub(super) struct Alias<'a> {
    object: Key,
    base: Ty,
    member: Cow<'a, str>,
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    // What is known.

    /// What is known of the path `key` here, beside its declared type.
    pub(super) fn fact(&self, key: Key) -> Option<Ty> {
        let mut from = None;
        for (at, fact) in self.facts.iter().enumerate().rev() {
            if at < self.floor && at < *from.get_or_insert_with(|| self.held_from(key)) {
                return None;
            }
            if fact.key == key {
                return fact.ty;
            }
            if fact.set && self.paths.depends(key, fact.key) {
                return None;
            }
        }
        None
    }

    /// The first of the facts found outside the function being walked that
    /// holds inside it. TypeScript keeps what is known of a `const`, and of
    /// a `let` or a parameter nothing assigns from there on, in a function
    /// made where it is known, and not in one declared, which may be called
    /// before. What is known of a member may have changed by the call.
    fn held_from(&self, key: Key) -> usize {
        let Step::Local(id) = *self.paths.step(key) else {
            return self.floor;
        };
        let Some(local) = self.locals.iter().rev().find(|local| local.id == id) else {
            return self.floor;
        };
        match local.binding {
            Binding::Import => 0,
            Binding::Const | Binding::Using => self.hoisted,
            Binding::Let | Binding::Param
                if self
                    .writes
                    .as_ref()
                    .is_some_and(|writes| writes.last(local.at) <= self.inside) =>
            {
                self.hoisted
            }
            _ => self.floor,
        }
    }

    /// Whether nothing assigns the name at the root of `key` once it has
    /// its first value.
    fn is_steady(&self, key: Key) -> bool {
        let Step::Local(id) = *self.paths.step(self.paths.root(key)) else {
            return false;
        };
        self.locals
            .iter()
            .rev()
            .find(|local| local.id == id)
            .is_some_and(|local| match local.binding {
                Binding::Const | Binding::Using | Binding::Import => true,
                Binding::Let | Binding::Param => self
                    .writes
                    .as_ref()
                    .is_some_and(|writes| writes.last(local.at) == 0),
                _ => false,
            })
    }

    /// Whether an assignment gave `key` the value `ty`, which a test of it
    /// may have told since.
    pub(super) fn is_given(&self, key: Key, ty: Ty) -> bool {
        self.fact(key).is_some()
            && self
                .facts
                .iter()
                .rev()
                .find(|fact| fact.key == key && fact.set)
                .and_then(|fact| fact.ty)
                .is_some_and(|given| self.arena.members(given).contains(&ty))
    }

    pub(super) fn push_fact(&mut self, key: Key, ty: Ty) {
        self.facts.push(Fact {
            key,
            ty: Some(ty),
            set: false,
        });
    }

    /// Says `key` was assigned a value of type `ty`, or of any it may be
    /// given where None.
    pub(super) fn assign(&mut self, key: Key, ty: Option<Ty>) {
        let fact = Fact { key, ty, set: true };
        self.facts.push(fact);
        self.assigned.push(fact);
    }

    // Paths.

    /// The key of the path `e` is, or None for what is no path.
    pub(super) fn path_key(&mut self, e: &Expression<'a>) -> Option<Key> {
        match e.without_parentheses() {
            Expression::Identifier(id) => self.name_key(id.name.as_str()),
            Expression::TSSatisfiesExpression(s) => self.path_key(&s.expression),
            Expression::TSNonNullExpression(e) => self.path_key(&e.expression),
            Expression::StaticMemberExpression(m) => {
                let of = self.path_key(&m.object)?;
                Some(self.member_key(of, Cow::Borrowed(m.property.name.as_str())))
            }
            Expression::ComputedMemberExpression(m) => self.computed_key(m),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(m) => {
                    let of = self.path_key(&m.object)?;
                    Some(self.member_key(of, Cow::Borrowed(m.property.name.as_str())))
                }
                ChainElement::ComputedMemberExpression(m) => self.computed_key(m),
                _ => None,
            },
            // `(m = next())` is what it leaves `m`.
            Expression::AssignmentExpression(assignment)
                if assignment.operator == AssignmentOperator::Assign =>
            {
                match &assignment.left {
                    AssignmentTarget::AssignmentTargetIdentifier(id) => {
                        self.name_key(id.name.as_str())
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(super) fn name_key(&mut self, name: &'a str) -> Option<Key> {
        match self.local(name) {
            Some(local) if local.binding == Binding::Dead => None,
            Some(local) => Some(self.paths.local(local.id)),
            None if self.module.is_some() => None,
            None => Some(self.paths.key(Step::Name(name))),
        }
    }

    pub(super) fn member_key(&mut self, of: Key, name: Cow<'a, str>) -> Key {
        self.paths.key(Step::Member(of, name))
    }

    /// `o["k"]` and `list[0]` are the member; `list[at]` is a path where
    /// nothing assigns `at`.
    pub(super) fn computed_key(&mut self, m: &ComputedMemberExpression<'a>) -> Option<Key> {
        let of = self.path_key(&m.object)?;
        if let Some(name) = self.written_key(&m.expression) {
            return Some(self.member_key(of, name));
        }
        let Expression::Identifier(id) = m.expression.without_parentheses() else {
            return None;
        };
        let at = self.name_key(id.name.as_str())?;
        (self.is_steady(at)).then(|| self.paths.key(Step::At(of, at)))
    }

    /// The member a key in brackets names, where its text says it.
    fn written_key(&self, key: &Expression<'a>) -> Option<Cow<'a, str>> {
        match key.without_parentheses() {
            Expression::StringLiteral(text) => Some(text.value.exact()),
            key => self
                .constant(key)
                .map(|constant| Cow::Owned(constant.text())),
        }
    }

    /// The path `e` is, with what it is now and what it is declared as.
    pub(super) fn path(&mut self, e: &Expression<'a>) -> Option<Path> {
        self.quiet += 1;
        let path = self.path_inside(e);
        self.quiet -= 1;
        path.filter(|path| path.now != Ty::ERROR)
    }

    fn path_inside(&mut self, e: &Expression<'a>) -> Option<Path> {
        let e = e.without_parentheses();
        let key = self.path_key(e)?;
        match e {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                let now = self.name(id);
                Some(Path {
                    key,
                    now,
                    base: self.name_declared(name, id.span),
                    ended: false,
                    links: Vec::new(),
                })
            }
            Expression::TSSatisfiesExpression(s) => self.path_inside(&s.expression),
            Expression::TSNonNullExpression(e) => self.path_inside(&e.expression),
            Expression::AssignmentExpression(assignment) => {
                let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left else {
                    return None;
                };
                let base = self.name_declared(id.name.as_str(), id.span);
                Some(Path {
                    key,
                    now: self.fact(key).unwrap_or(base),
                    base,
                    ended: false,
                    links: Vec::new(),
                })
            }
            Expression::StaticMemberExpression(m) => {
                let of = self.link_path(&m.object, m.optional);
                Some(self.member_path(key, of, |checker, object| {
                    checker.member(object, m.property.name.as_str())
                }))
            }
            Expression::ComputedMemberExpression(m) => Some(self.computed_path(key, m)),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(m) => {
                    let of = self.link_path(&m.object, m.optional);
                    Some(self.member_path(key, of, |checker, object| {
                        checker.member(object, m.property.name.as_str())
                    }))
                }
                ChainElement::ComputedMemberExpression(m) => Some(self.computed_path(key, m)),
                _ => None,
            },
            _ => None,
        }
    }

    /// What the name is declared as, whatever is known of it here.
    fn name_declared(&mut self, name: &str, span: Span) -> Ty {
        if let Some(local) = self.local(name) {
            return local.ty;
        }
        if self.module.is_some() {
            return Ty::ERROR;
        }
        match self
            .c
            .lookup(name, span.start)
            .and_then(|found| found.target)
        {
            Some(Target::Property { object, name }) => self
                .instance_member(object, &name)
                .map_or(Ty::ERROR, |own| own.ty),
            // `maybe` of `import { maybe }`: what the module declares it
            // as, which a guard narrows.
            Some(Target::Imported { specifier, name }) => self
                .script_module(&specifier)
                .and_then(|index| self.exported(index, &name).0)
                .unwrap_or(Ty::ERROR),
            _ => Ty::ERROR,
        }
    }

    /// What `object` of `object.k`, or of `object?.k`, is where `k` is read
    /// of it, and the `?.` met on the way there.
    fn link_path(&mut self, object: &Expression<'a>, optional: bool) -> (Ty, bool, Vec<(Key, Ty)>) {
        let Some(path) = self.path_inside(object) else {
            return (Ty::ERROR, false, Vec::new());
        };
        let Path {
            key,
            now,
            mut ended,
            mut links,
            ..
        } = path;
        let there = self.arena.without_undefined(now);
        if optional && there != now {
            ended = true;
            links.push((key, there));
        }
        (there, ended, links)
    }

    fn member_path(
        &mut self,
        key: Key,
        (object, ended, links): (Ty, bool, Vec<(Key, Ty)>),
        read: impl FnOnce(&mut Self, Ty) -> Ty,
    ) -> Path {
        let base = if object == Ty::ERROR {
            Ty::ERROR
        } else {
            read(self, object)
        };
        Path {
            key,
            now: self.fact(key).unwrap_or(base),
            base,
            ended,
            links,
        }
    }

    fn computed_path(&mut self, key: Key, m: &ComputedMemberExpression<'a>) -> Path {
        let of = self.link_path(&m.object, m.optional);
        self.member_path(key, of, |checker, object| {
            let index = checker.expr(&m.expression, None);
            let index = checker.known_key(object, index);
            checker.index_in(
                object,
                index,
                m.span,
                m.expression.span(),
                &mut Reads::default(),
                &mut true,
            )
        })
    }

    /// What reading `path` gives: `undefined` too where a `?.` may end it.
    fn read(&mut self, path: &Path) -> Ty {
        if path.ended {
            self.arena.or(path.now, Ty::UNDEFINED)
        } else {
            path.now
        }
    }

    /// Says reading `path` gives `ty` from here on. Where that is not
    /// `undefined`, each `?.` on the way had a value too; where it may be,
    /// the path is what `ty` leaves it for when each has one.
    fn tell(&mut self, path: Path, ty: Ty) {
        if path.ended {
            if self.arena.has_undefined(ty) {
                let left = match self.arena.has_undefined(path.now) {
                    true => ty,
                    false => self.arena.without_undefined(ty),
                };
                if left != Ty::NEVER && left != path.now {
                    self.push_fact(path.key, left);
                }
                return;
            }
            for (key, there) in path.links {
                self.push_fact(key, there);
            }
        } else if ty == path.now {
            return;
        }
        self.push_fact(path.key, ty);
    }

    // Conditions.

    /// Pushes what `e` being `sense` says of the paths it tests.
    pub(super) fn facts(&mut self, e: &Expression<'a>, sense: bool) {
        match e {
            Expression::ParenthesizedExpression(p) => self.facts(&p.expression, sense),
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                self.facts(&unary.argument, !sense);
            }
            Expression::LogicalExpression(logical) => match (logical.operator, sense) {
                (LogicalOperator::And, true) | (LogicalOperator::Or, false) => {
                    self.facts(&logical.left, sense);
                    self.facts(&logical.right, sense);
                }
                (LogicalOperator::And, false) | (LogicalOperator::Or, true) => {
                    self.either_facts(&logical.left, &logical.right, sense);
                }
                _ => {}
            },
            // `(x = s.k, true)`: where it is true, `x` holds what it was
            // given.
            Expression::SequenceExpression(sequence) if sense => {
                if let Some(Expression::AssignmentExpression(assignment)) = sequence
                    .expressions
                    .first()
                    .map(Expression::without_parentheses)
                    && let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left
                    && let Some(local) = self.local(id.name.as_str())
                    && local.binding == Binding::IsBound
                {
                    let key = self.paths.local(local.id);
                    self.push_fact(key, local.ty);
                }
            }
            // `$is(s, p)` of a pattern that is a name: a predicate's
            // guard, or the value's.
            Expression::CallExpression(call) if self.is_sugar(call, "$is") => {
                if let [Argument::SpreadElement(_), ..] | [_, Argument::SpreadElement(_)] =
                    call.arguments.as_slice()
                {
                    return;
                }
                let [subject, pattern] = call.arguments.as_slice() else {
                    return;
                };
                let (subject, pattern) = (subject.to_expression(), pattern.to_expression());
                // A custom matcher says what it matches only at run time.
                if self.matcher_of(pattern).is_some() {
                    return;
                }
                if let Some((guard, _)) = self.guard_of_callee(pattern) {
                    // An arm whose predicate failed may still have been the
                    // case: a predicate removes nothing.
                    if !guard.asserts
                        && sense
                        && let Some(path) = self.path(subject)
                    {
                        let ty = self.narrow_guard(path.now, guard.ty, sense);
                        self.tell(path, ty);
                    }
                    return;
                }
                self.compare_fact(subject, pattern, sense);
            }
            Expression::BinaryExpression(binary) if self.is_length_test(binary) => {
                self.length_fact(binary, sense);
            }
            Expression::BinaryExpression(binary)
                if matches!(
                    binary.operator,
                    BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
                ) =>
            {
                let equal = (binary.operator == BinaryOperator::StrictEquality) == sense;
                self.compare_fact(&binary.left, &binary.right, equal);
                self.compare_fact(&binary.right, &binary.left, equal);
            }
            // `"tag" in v`.
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::In => {
                let Expression::StringLiteral(name) = binary.left.without_parentheses() else {
                    return;
                };
                let Some(path) = self.path(&binary.right) else {
                    return;
                };
                let ty = self.narrow_in(path.now, &name.value.exact(), sense);
                self.tell(path, ty);
            }
            // `Array.isArray(v)`.
            Expression::CallExpression(call) if self.is_array_test(call) => {
                if let Some(argument) = call.arguments.first()
                    && !matches!(argument, Argument::SpreadElement(_))
                    && let Some(path) = self.path(argument.to_expression())
                {
                    let now = self.read(&path);
                    let ty = self.narrow_array(now, sense);
                    self.tell(path, ty);
                }
            }
            // `isRow(v)`, of a type guard.
            Expression::CallExpression(call) => {
                if let Some((guard, subject)) = self.guard_of(call)
                    && !guard.asserts
                    && let Some(path) = self.path(subject)
                {
                    let now = self.read(&path);
                    let ty = self.narrow_guard(now, guard.ty, sense);
                    self.tell(path, ty);
                }
            }
            Expression::Identifier(id)
                if let Some(local) = self.local(id.name.as_str())
                    && let Some(implied) = self.implied.get(&local.id) =>
            {
                let implied = if sense { &implied.0 } else { &implied.1 };
                for fact in implied.clone() {
                    // What was found out since may say more.
                    if let Some(ty) = fact.ty
                        && self
                            .fact(fact.key)
                            .is_none_or(|now| now != ty && self.takes(now, ty))
                    {
                        self.push_fact(fact.key, ty);
                    }
                }
                self.hold(e, Test::Truthy(sense));
            }
            _ => self.hold(e, Test::Truthy(sense)),
        }
    }

    /// Whether `binary` is how an array's pattern in a `match` or an `is` is
    /// written away: `$s.length === 2`, or `>= 2` where it has a rest.
    fn is_length_test(&self, binary: &BinaryExpression<'a>) -> bool {
        matches!(
            binary.operator,
            BinaryOperator::StrictEquality | BinaryOperator::GreaterEqualThan
        ) && matches!(&binary.left, Expression::StaticMemberExpression(member) if member.property.name == "length")
            && matches!(&binary.right, Expression::NumericLiteral(count) if self.desugared(count.span.start))
    }

    /// Pushes what such a test says of the tuples its subject may be: which
    /// of them, and how many of their optional elements they have.
    ///
    /// DECISION: a pattern tells more than the comparison does in
    /// TypeScript, which knows the length of no tuple with a rest and tells
    /// one type alone nothing of `>=`: `[]` and `[let first, ...let rest]`
    /// are all of `[] | [number, ...number[]]`.
    fn length_fact(&mut self, binary: &BinaryExpression<'a>, sense: bool) {
        let (Expression::StaticMemberExpression(member), Expression::NumericLiteral(count)) =
            (&binary.left, &binary.right)
        else {
            return;
        };
        let Some(path) = self.path(&member.object) else {
            return;
        };
        let count = count.value as usize;
        let open = binary.operator == BinaryOperator::GreaterEqualThan;
        let passes = |length: usize| (length == count || (open && length > count)) == sense;
        let now = self.read(&path);
        let parts = self.arena.members(now);
        let mut kept = Vec::with_capacity(parts.len());
        for &part in &parts {
            let tuple = match self.arena.kind(part) {
                Kind::Tuple(tuple) => tuple,
                // `[...let all]` is of every array.
                Kind::Array { .. } if open && count == 0 && !sense => continue,
                _ => {
                    kept.push(part);
                    continue;
                }
            };
            let least = tuple.required();
            // The lengths it may still have: each of these, or from the
            // second on any number.
            let (exact, from) = match tuple.most() {
                Some(most) if (least..=most).all(passes) => {
                    kept.push(part);
                    continue;
                }
                Some(most) => ((least..=most).filter(|&n| passes(n)).collect(), None),
                None => match (open, sense) {
                    (false, true) => (
                        (least <= count).then_some(count).into_iter().collect(),
                        None,
                    ),
                    (true, false) => ((least..count).collect(), None),
                    (true, true) => (Vec::new(), Some(least.max(count))),
                    (false, false) => (Vec::new(), Some(least + usize::from(least == count))),
                },
            };
            if from == Some(least) {
                kept.push(part);
                continue;
            }
            let readonly = tuple.readonly;
            let lengths = exact.into_iter().map(|n| tuple.of_length(n, false));
            let made: Vec<Vec<Elem>> = lengths
                .chain(from.map(|n| tuple.of_length(n, true)))
                .collect();
            for elems in made {
                kept.push(self.arena.tuple(elems, readonly));
            }
        }
        if kept != parts {
            let ty = self.arena.union(kept);
            self.tell(path, ty);
        }
    }

    /// Pushes what `subject` passing `test` says of it, and of the object
    /// it is read of where the member tells its types apart.
    fn hold(&mut self, subject: &Expression<'a>, test: Test) {
        self.discriminate(subject, test);
        if let Some(path) = self.path(subject) {
            let now = self.read(&path);
            if let Some(ty) = self.narrow(now, test) {
                self.tell(path, ty);
            }
        }
    }

    /// What `test` leaves of a value of type `now`, or None where it says
    /// nothing that is known of it.
    fn narrow(&mut self, now: Ty, test: Test) -> Option<Ty> {
        Some(match test {
            Test::Truthy(true) => self.truthy(now),
            Test::Truthy(false) => self.falsy(now),
            // `v !== null` leaves `{} | undefined`, as TypeScript says:
            // nothing can be read off it, and a later `typeof v ===
            // "object"` leaves no null.
            Test::Null(true) if now == Ty::UNKNOWN => Ty::NULL,
            Test::Null(false) if now == Ty::UNKNOWN => {
                self.arena.or(Ty::NON_NULLISH, Ty::UNDEFINED)
            }
            Test::Null(equal) => self
                .arena
                .filter(now, |_, part| (part == Ty::NULL) == equal),
            Test::Undefined(true) if now == Ty::UNKNOWN => Ty::UNDEFINED,
            Test::Undefined(false) if now == Ty::UNKNOWN => {
                self.arena.or(Ty::NON_NULLISH, Ty::NULL)
            }
            Test::Undefined(true) => self
                .arena
                .filter(now, |_, part| part == Ty::UNDEFINED || part == Ty::VOID),
            Test::Undefined(false) => self.arena.without_undefined(now),
            Test::Literal(literal, true) => {
                if !self.takes(now, literal) {
                    return None;
                }
                literal
            }
            Test::Literal(literal, false) => {
                let cases = self.cases(now);
                let kept: Vec<Ty> = self
                    .arena
                    .members(cases)
                    .into_iter()
                    .filter(|part| *part != literal)
                    .collect();
                self.arena.union(kept)
            }
            Test::Same(other) => {
                if self.arena.members(now).len() < 2 && now != Ty::BOOLEAN {
                    return None;
                }
                let cases = self.cases(now);
                let kept: Vec<Ty> = self
                    .arena
                    .members(cases)
                    .into_iter()
                    .filter(|part| self.takes(other, *part) || self.takes(*part, other))
                    .collect();
                if kept.is_empty() {
                    return None;
                }
                self.arena.union(kept)
            }
        })
    }

    /// `p.kind === "a"`, of a union of object types or of the one earlier
    /// tests left of it: `p` is those whose `kind` passes. As TypeScript has
    /// it, a member tells them apart where one of them has it as a literal,
    /// `undefined` or a boolean.
    fn discriminate(&mut self, subject: &Expression<'a>, test: Test) {
        let (object, member, optional) = match subject.without_parentheses() {
            Expression::StaticMemberExpression(m) => (
                &m.object,
                Cow::Borrowed(m.property.name.as_str()),
                m.optional,
            ),
            Expression::ComputedMemberExpression(m) => {
                let Some(name) = self.written_key(&m.expression) else {
                    return;
                };
                (&m.object, name, m.optional)
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(m) => (
                    &m.object,
                    Cow::Borrowed(m.property.name.as_str()),
                    m.optional,
                ),
                ChainElement::ComputedMemberExpression(m) => {
                    let Some(name) = self.written_key(&m.expression) else {
                        return;
                    };
                    (&m.object, name, m.optional)
                }
                _ => return,
            },
            Expression::Identifier(id) => {
                let Some(alias) = self
                    .local(id.name.as_str())
                    .and_then(|local| self.read_of.get(&local.id).cloned())
                else {
                    return;
                };
                let path = Path {
                    key: alias.object,
                    now: self.fact(alias.object).unwrap_or(alias.base),
                    base: alias.base,
                    ended: false,
                    links: Vec::new(),
                };
                self.discriminate_path(path, &alias.member, false, test);
                return;
            }
            _ => return,
        };
        if let Some(path) = self.path(object) {
            self.discriminate_path(path, &member, optional, test);
        }
    }

    fn discriminate_path(&mut self, path: Path, member: &str, optional: bool, test: Test) {
        // One of many types is no more told apart by it.
        if matches!(test, Test::Same(_)) {
            return;
        }
        let now = self.read(&path);
        let parts = self.arena.members(now);
        if parts.len() < 2 && self.arena.members(path.base).len() < 2 {
            return;
        }
        let mut told = false;
        // Those the test leaves nothing of, with what each reads; and what
        // it leaves of the others.
        let mut dropped = Vec::new();
        let mut left = Vec::new();
        for &part in &parts {
            let read = if part == Ty::UNDEFINED {
                if !optional && !path.ended {
                    continue;
                }
                Ty::UNDEFINED
            } else {
                let Some(read) = self.told_member(part, member) else {
                    continue;
                };
                told |= self
                    .arena
                    .members(read)
                    .iter()
                    .all(|part| self.is_unit(*part));
                read
            };
            match self.narrow(read, test) {
                Some(ty) if ty != Ty::NEVER => left.push(ty),
                _ => dropped.push((part, read)),
            }
        }
        // As TypeScript has it, the test narrows what the member is of all
        // of them, and leaves each that may have what is left: `n !== 0`
        // leaves a `number` a `number`, which a member that is `0` is too.
        let dropped: Vec<Ty> = dropped
            .into_iter()
            .filter(|&(_, read)| !left.iter().any(|&ty| self.takes(ty, read)))
            .map(|(part, _)| part)
            .collect();
        if told && !dropped.is_empty() {
            let kept = parts.into_iter().filter(|part| !dropped.contains(part));
            let ty = self.arena.union(kept);
            self.tell(path, ty);
        }
    }

    /// What `member` of the object type or tuple `part` reads as, or None
    /// where it has none of that name.
    fn told_member(&mut self, part: Ty, member: &str) -> Option<Ty> {
        if let Kind::Tuple(tuple) = self.arena.kind(part) {
            if member == "length" {
                return Some(tuple.length);
            }
            let at: usize = member.parse().ok()?;
            // What stands after a rest element has no one place.
            let elem = tuple.elems.get(at)?;
            if tuple.elems[..=at]
                .iter()
                .any(|elem| elem.place == Slot::Rest)
            {
                return None;
            }
            let (ty, optional) = (elem.ty, elem.place != Slot::Required);
            return Some(if optional {
                self.arena.or(ty, Ty::UNDEFINED)
            } else {
                ty
            });
        }
        let part = self.arena.object_part(part).unwrap_or(part);
        let (ty, optional) = self.record_field(part, member)?;
        Some(if optional {
            self.arena.or(ty, Ty::UNDEFINED)
        } else {
            ty
        })
    }

    /// Whether a type has one value, or is `boolean`, which is two such.
    fn is_unit(&self, ty: Ty) -> bool {
        matches!(ty, Ty::UNDEFINED | Ty::NULL | Ty::BOOLEAN)
            || self.arena.is_literal(ty)
            || matches!(self.arena.kind(ty), Kind::Key { .. })
    }

    /// What being equal, or not, to a value of `other`'s type tests.
    fn test_of(&mut self, other: &Expression<'a>, equal: bool) -> Option<Test> {
        let ty = match other {
            Expression::NullLiteral(_) => return Some(Test::Null(equal)),
            _ => match self.literal(other).or_else(|| self.enum_key(other)) {
                Some(ty) => ty,
                None => match other {
                    Expression::Identifier(_)
                    | Expression::StaticMemberExpression(_)
                    | Expression::ComputedMemberExpression(_)
                    | Expression::ChainExpression(_)
                    | Expression::UnaryExpression(_)
                    | Expression::TemplateLiteral(_) => {
                        self.quiet += 1;
                        let ty = self.expr(other, None);
                        self.quiet -= 1;
                        ty
                    }
                    _ => return None,
                },
            },
        };
        match ty {
            Ty::UNDEFINED | Ty::VOID => Some(Test::Undefined(equal)),
            Ty::NULL => Some(Test::Null(equal)),
            Ty::ERROR | Ty::NEVER | Ty::UNKNOWN => None,
            Ty::BOOLEAN => equal.then_some(Test::Same(ty)),
            _ if self.is_unit(ty) => Some(Test::Literal(ty, equal)),
            _ => equal.then_some(Test::Same(ty)),
        }
    }

    /// What `subject === other` (or `!==`, when `equal` is false) says of
    /// `subject`.
    fn compare_fact(&mut self, subject: &Expression<'a>, other: &Expression<'a>, equal: bool) {
        let other = other.without_parentheses();
        // `typeof p === "number"`.
        if let Expression::UnaryExpression(unary) = subject.without_parentheses()
            && unary.operator == UnaryOperator::Typeof
        {
            if let Expression::StringLiteral(text) = other
                && let Some(path) = self.path(&unary.argument)
            {
                let now = self.read(&path);
                if let Some(ty) = self.narrow_typeof(now, &text.value.exact(), equal) {
                    self.tell(path, ty);
                }
            }
            return;
        }
        if !self.may_hold(subject) {
            return;
        }
        if let Some(test) = self.test_of(other, equal) {
            self.hold(subject, test);
        }
    }

    /// Whether a test of `subject` may say something: it is a path.
    fn may_hold(&mut self, subject: &Expression<'a>) -> bool {
        self.path_key(subject).is_some()
    }

    fn narrow_typeof(&mut self, now: Ty, name: &str, equal: bool) -> Option<Ty> {
        if now == Ty::UNKNOWN {
            if !equal {
                return None;
            }
            return Some(match name {
                "number" => Ty::NUMBER,
                "string" => Ty::STRING,
                "boolean" => Ty::BOOLEAN,
                "symbol" => Ty::SYMBOL,
                "undefined" => Ty::UNDEFINED,
                "object" => self.arena.or(Ty::OBJECT, Ty::NULL),
                "function" => self.any_function(),
                _ => return None,
            });
        }
        let kept: Vec<Ty> = self
            .arena
            .members(now)
            .into_iter()
            .filter_map(|part| {
                if part == Ty::NON_NULLISH {
                    // Neither null nor undefined, so `"object"` leaves
                    // TypeScript's `object` alone.
                    return Some(match (equal, name) {
                        (true, "number") => Ty::NUMBER,
                        (true, "string") => Ty::STRING,
                        (true, "boolean") => Ty::BOOLEAN,
                        (true, "symbol") => Ty::SYMBOL,
                        (true, "object") => Ty::OBJECT,
                        (true, "undefined") => Ty::NEVER,
                        (true, "function") => self.any_function(),
                        _ => part,
                    });
                }
                if part == Ty::OBJECT {
                    // TypeScript's `object` holds functions too:
                    // `"function"` makes it one, and neither test of the
                    // two leaves it nothing.
                    match (equal, name) {
                        (true, "function") => return Some(self.any_function()),
                        (_, "function" | "object") => return Some(part),
                        _ => {}
                    }
                }
                let of = self.arena.type_of(part);
                // An object type a primitive goes into, `{}` or
                // `{ length: number }`, is that primitive where typeof says
                // it is one, as tsc narrows it.
                let primitive = match name {
                    "number" => Some(Ty::NUMBER),
                    "string" => Some(Ty::STRING),
                    "boolean" => Some(Ty::BOOLEAN),
                    "symbol" => Some(Ty::SYMBOL),
                    _ => None,
                };
                if equal
                    && of == Some("object")
                    && let Some(primitive) = primitive
                {
                    return self.takes(part, primitive).then_some(primitive);
                }
                let same = of.is_none_or(|of| of == name);
                (same == equal || of.is_none()).then_some(part)
            })
            .collect();
        Some(self.arena.union(kept))
    }

    /// Facts of `left && right` being false (or of `||` being true, when
    /// `sense` is true): either `left` was, or `left` was not and `right`
    /// was. A path is what either says.
    fn either_facts(&mut self, left: &Expression<'a>, right: &Expression<'a>, sense: bool) {
        // `… && (x = s.k, true)`: the right is never what would make the
        // whole `sense`, so only the left can.
        if constant(right) == Some(!sense) {
            self.facts(left, sense);
            return;
        }
        let mark = self.facts.len();
        self.facts(left, sense);
        let first = self.facts.split_off(mark);
        self.facts(left, !sense);
        self.facts(right, sense);
        let second = self.facts.split_off(mark);
        self.join(mark, vec![first, second]);
    }

    /// Keeps what the untyped `const` of the local `id`, given `init`, says
    /// of other paths where it is tested: `const kind = s.kind`, `const some
    /// = v !== undefined`. As TypeScript has it, that is so only of what
    /// nothing assigns.
    pub(super) fn keep_alias(&mut self, id: u32, init: &Expression<'a>) {
        let init = init.without_parentheses();
        if let Expression::StaticMemberExpression(m) = init {
            self.keep_member(id, &m.object, Cow::Borrowed(m.property.name.as_str()));
            return;
        }
        if !matches!(
            init,
            Expression::BinaryExpression(_)
                | Expression::LogicalExpression(_)
                | Expression::UnaryExpression(_)
                | Expression::CallExpression(_)
        ) {
            return;
        }
        let mark = self.facts.len();
        let mut said = [Vec::new(), Vec::new()];
        for (sense, said) in [true, false].into_iter().zip(&mut said) {
            self.facts(init, sense);
            *said = self.facts.split_off(mark);
            said.retain(|fact| {
                matches!(self.paths.step(fact.key), Step::Local(_)) && self.is_steady(fact.key)
            });
        }
        let [yes, no] = said;
        if !yes.is_empty() || !no.is_empty() {
            self.implied.insert(id, (yes, no));
        }
    }

    /// `const { kind } = s`, and `const kind = s.kind`.
    pub(super) fn keep_member(&mut self, id: u32, object: &Expression<'a>, member: Cow<'a, str>) {
        if let Some(path) = self.path(object)
            && !path.ended
            && self.arena.members(path.base).len() > 1
            && matches!(self.paths.step(path.key), Step::Local(_))
            && self.is_steady(path.key)
        {
            self.read_of.insert(
                id,
                Alias {
                    object: path.key,
                    base: path.base,
                    member,
                },
            );
        }
    }

    // Where ways meet.

    /// Goes on from `mark` with what each of `ends`, the facts found since
    /// then on each way that comes here, says. Returns whether any does.
    pub(super) fn join(&mut self, mark: usize, mut ends: Vec<Vec<Fact>>) -> bool {
        self.facts.truncate(mark);
        if ends.len() < 2 {
            let end = ends.pop();
            let live = end.is_some();
            self.facts.extend(end.into_iter().flatten());
            return live;
        }
        // In the order of their keys, which puts what is assigned before
        // what is read through it.
        let mut keys: BTreeMap<Key, bool> = BTreeMap::new();
        for fact in ends.iter().flatten() {
            *keys.entry(fact.key).or_default() |= fact.set;
        }
        let mut views: Vec<Vec<Option<Ty>>> = vec![Vec::new(); keys.len()];
        for end in ends {
            self.facts.extend(end);
            for (key, views) in keys.keys().zip(&mut views) {
                views.push(self.fact(*key));
            }
            self.facts.truncate(mark);
        }
        for ((key, set), views) in keys.into_iter().zip(views) {
            let ty = views
                .into_iter()
                .collect::<Option<Vec<Ty>>>()
                .map(|views| self.arena.union(views));
            if set {
                self.facts.push(Fact { key, ty, set });
            } else if let Some(ty) = ty
                && self.fact(key) != Some(ty)
            {
                self.push_fact(key, ty);
            }
        }
        true
    }

    /// Where the ways an expression may go meet: what they assigned holds
    /// on, and what else they found out ends with them.
    pub(super) fn meet_branches(&mut self, mark: usize, ends: Vec<Vec<Fact>>) {
        if ends.iter().flatten().any(|fact| fact.set) {
            self.join(mark, ends);
        } else {
            self.facts.truncate(mark);
        }
    }

    pub(super) fn frame(&self, labels: Vec<&'a str>) -> Frame<'a> {
        Frame {
            labels,
            mark: self.facts.len(),
            ..Frame::default()
        }
    }

    /// Goes to the end of what `label` names, or the innermost a `break`
    /// ends; to its next lap where `on`.
    pub(super) fn jump(&mut self, label: Option<&str>, on: bool) {
        if self.dead > 0 {
            return;
        }
        let to = self.frames.iter().rposition(|frame| match label {
            Some(label) => frame.labels.contains(&label) && (!on || frame.continues),
            None if on => frame.continues,
            None => frame.breaks,
        });
        self.end_at(to, on);
    }

    /// A `return` of a function called where it is written ends it, and
    /// what is known there holds after the call.
    pub(super) fn jump_out(&mut self) {
        if self.dead == 0 {
            let to = self.frames.iter().rposition(|frame| frame.returns);
            self.end_at(to, false);
        }
    }

    fn end_at(&mut self, to: Option<usize>, on: bool) {
        if let Some(to) = to {
            let frame = &mut self.frames[to];
            let end = self.facts[frame.mark..].to_vec();
            if on {
                frame.continued.push(end);
            } else {
                frame.broke.push(end);
            }
        }
    }

    // Loops.

    /// Walks a loop, `once` a lap of it, from what is known at each of its
    /// laps' start and not only the first's. `names` are the names it
    /// assigns. Returns whether the code after it is come to.
    pub(super) fn looped(
        &mut self,
        names: &HashSet<&'a str>,
        once: &mut dyn FnMut(&mut Self) -> Lap,
    ) -> bool {
        let labels = std::mem::take(&mut self.labels);
        if self.is_known(names) {
            if self.laps >= MOST_LAPS {
                self.forget_named(names);
            } else {
                let new = self.next_local;
                let mut round = 0;
                loop {
                    let labels = labels.clone();
                    let back = self.dry(|checker| checker.lap(labels, once).0.back);
                    let Some(back) = back else { break };
                    if !self.widen_head(back, new, round >= MOST_ROUNDS) {
                        break;
                    }
                    round += 1;
                }
            }
        }
        let mark = self.facts.len();
        let (lap, mut ends) = self.lap(labels, once);
        ends.extend(lap.out);
        self.join(mark, ends)
    }

    fn lap(
        &mut self,
        labels: Vec<&'a str>,
        once: &mut dyn FnMut(&mut Self) -> Lap,
    ) -> (Lap, Vec<Vec<Fact>>) {
        let frame = Frame {
            breaks: true,
            continues: true,
            ..self.frame(labels)
        };
        self.frames.push(frame);
        let lap = once(self);
        let broke = self.frames.pop().map(|frame| frame.broke);
        (lap, broke.unwrap_or_default())
    }

    /// Where a loop's body ends, by its end or a `continue`; `live` is
    /// whether its end is come to. Returns whether any is.
    pub(super) fn next_lap(&mut self, live: bool) -> bool {
        let Some(frame) = self.frames.last_mut() else {
            return live;
        };
        let mark = frame.mark;
        let mut ends = std::mem::take(&mut frame.continued);
        if live {
            ends.push(self.facts[mark..].to_vec());
        }
        self.join(mark, ends)
    }

    /// The facts since the start of the innermost frame, which end here.
    pub(super) fn since_start(&mut self) -> Vec<Fact> {
        let mark = self.frames.last().map_or(self.facts.len(), |f| f.mark);
        self.facts.split_off(mark)
    }

    /// Whether something is known of one of `names`, or of a path that
    /// starts with it.
    fn is_known(&self, names: &HashSet<&'a str>) -> bool {
        !names.is_empty()
            && self
                .facts
                .iter()
                .any(|fact| self.is_named(self.paths.root(fact.key), names))
    }

    fn is_named(&self, root: Key, names: &HashSet<&'a str>) -> bool {
        match self.paths.step(root) {
            Step::Name(name) => names.contains(name),
            Step::Local(id) => self
                .locals
                .iter()
                .rev()
                .find(|local| local.id == *id)
                .is_some_and(|local| names.contains(local.name)),
            _ => false,
        }
    }

    fn forget_named(&mut self, names: &HashSet<&'a str>) {
        let roots: BTreeSet<Key> = self
            .facts
            .iter()
            .map(|fact| self.paths.root(fact.key))
            .collect();
        for key in roots {
            if self.is_named(key, names) {
                self.facts.push(Fact {
                    key,
                    ty: None,
                    set: true,
                });
            }
        }
    }

    /// Adds what `back`, the facts a lap ends with, says to what is known
    /// at a loop's start: as declared where `forced`. Paths of locals from
    /// `new` on are the lap's own. Returns whether that says less than it
    /// did, so that the loop is to be walked again.
    fn widen_head(&mut self, back: Vec<Fact>, new: u32, forced: bool) -> bool {
        let keys: BTreeSet<Key> = back
            .iter()
            .filter(|fact| fact.set)
            .map(|fact| fact.key)
            .filter(|key| {
                !matches!(self.paths.step(self.paths.root(*key)), Step::Local(id) if *id >= new)
            })
            .collect();
        let mark = self.facts.len();
        self.facts.extend(back);
        let views: Vec<Option<Ty>> = keys.iter().map(|key| self.fact(*key)).collect();
        self.facts.truncate(mark);
        let mut widened = false;
        for (key, view) in keys.into_iter().zip(views) {
            let entry = self.fact(key);
            let ty = match (entry, view) {
                (Some(entry), Some(view)) if !forced => Some(self.arena.or(entry, view)),
                _ => None,
            };
            let stale = self.facts.iter().any(|fact| {
                fact.key != key
                    && self.paths.depends(fact.key, key)
                    && self.fact(fact.key).is_some()
            });
            if ty != entry || stale {
                self.facts.push(Fact { key, ty, set: true });
                widened = true;
            }
        }
        widened
    }

    /// Walks code to learn what it leaves known, and nothing else: it is
    /// walked again to be checked.
    fn dry<T>(&mut self, walk: impl FnOnce(&mut Self) -> T) -> T {
        let facts = self.facts.len();
        let assigned = self.assigned.len();
        let locals = self.locals.len();
        let written = self.written_locals.len();
        let hushed = self.hushed;
        let function = self.fns.last().cloned();
        let refine = self.refines.last().cloned();
        let ends: Vec<(usize, usize)> = self
            .frames
            .iter()
            .map(|frame| (frame.broke.len(), frame.continued.len()))
            .collect();
        self.quiet += 1;
        self.laps += 1;
        let said = walk(self);
        self.laps -= 1;
        self.quiet -= 1;
        self.hushed = hushed;
        self.facts.truncate(facts);
        self.assigned.truncate(assigned);
        self.locals.truncate(locals);
        self.written_locals.truncate(written);
        if let (Some(now), Some(before)) = (self.fns.last_mut(), function) {
            *now = before;
        }
        if let (Some(now), Some(before)) = (self.refines.last_mut(), refine) {
            *now = before;
        }
        for (frame, (broke, continued)) in self.frames.iter_mut().zip(ends) {
            frame.broke.truncate(broke);
            frame.continued.truncate(continued);
        }
        said
    }

    // `try`.

    /// How many ends each frame has, for `end_through`.
    fn ends(&self) -> Vec<(usize, usize)> {
        self.frames
            .iter()
            .map(|frame| (frame.broke.len(), frame.continued.len()))
            .collect()
    }

    /// Adds what a `finally` says to each jump past it from `before` to
    /// `until`.
    fn end_through(
        &mut self,
        before: &[(usize, usize)],
        until: &[(usize, usize)],
        finally: &[Fact],
    ) {
        for ((frame, from), to) in self.frames.iter_mut().zip(before).zip(until) {
            let through = frame.broke[from.0..to.0]
                .iter_mut()
                .chain(&mut frame.continued[from.1..to.1]);
            for end in through {
                end.extend_from_slice(finally);
            }
        }
    }

    /// Goes on from where any of what was assigned since `from` may have
    /// run, or none of it: a `catch`, or a `finally`.
    fn interrupted(&mut self, from: usize) {
        let made: Vec<Fact> = self.assigned[from..].to_vec();
        let keys: BTreeSet<Key> = made.iter().map(|fact| fact.key).collect();
        for key in keys {
            let ty = made
                .iter()
                .filter(|fact| fact.key == key)
                .map(|fact| fact.ty)
                .chain([self.fact(key)])
                .collect::<Option<Vec<Ty>>>()
                .map(|tys| self.arena.union(tys));
            self.facts.push(Fact { key, ty, set: true });
        }
    }

    // Statements whose ways part and meet.

    /// A test walked for what it reports, then read for its facts.
    pub(super) fn test(&mut self, test: &Expression<'a>, what: &str) {
        // It is read twice, and what it assigns is known only from the
        // second time on.
        let facts = self.facts.len();
        let assigned = self.assigned.len();
        self.quiet += 1;
        let ty = self.expr(test, None);
        self.quiet -= 1;
        self.facts.truncate(facts);
        self.assigned.truncate(assigned);
        // A condition is a boolean: the dialect has no truthiness.
        self.need_boolean(ty, test, what);
        self.expr(test, None);
    }

    pub(super) fn if_statement(&mut self, statement: &IfStatement<'a>) -> bool {
        self.test(&statement.test, "`if`");
        let mark = self.facts.len();
        self.facts(&statement.test, true);
        let yes = self.statement(&statement.consequent);
        let yes_facts = self.facts.split_off(mark);
        self.facts(&statement.test, false);
        // The test of a `match`'s last arm that leaves its subject nothing
        // never fails: the desugar's `"h" in s` on a record that has `h`
        // ends where its consequent does. Its false branch still lends its
        // facts, so the `never` the last arm leaves reaches the
        // exhaustiveness check after it. An `if` as written is no such
        // check to TypeScript: what follows it is come to.
        let holds = self.desugared(statement.span.start)
            && self.facts[mark..]
                .iter()
                .any(|fact| fact.ty == Some(Ty::NEVER));
        let no = match &statement.alternate {
            Some(alternate) => self.statement(alternate),
            None => true,
        };
        let no_facts = self.facts.split_off(mark);
        if holds {
            self.facts.extend(if yes { yes_facts } else { no_facts });
            return yes;
        }
        let ways = [(yes, yes_facts), (no, no_facts)];
        let ends = ways
            .into_iter()
            .filter_map(|(live, facts)| live.then_some(facts))
            .collect();
        self.join(mark, ends)
    }

    pub(super) fn while_statement(&mut self, statement: &WhileStatement<'a>) -> bool {
        let names = Targets::of(|targets| targets.visit_while_statement(statement));
        self.looped(&names, &mut |checker| {
            let mark = checker.facts.len();
            checker.test(&statement.test, "`while`");
            let tested = checker.facts[mark..].to_vec();
            checker.facts(&statement.test, true);
            let live = checker.statement(&statement.body);
            let live = checker.next_lap(live);
            let back = checker.since_start();
            checker.facts.extend(tested);
            checker.facts(&statement.test, false);
            let out = checker.since_start();
            Lap {
                back: live.then_some(back),
                out: (constant(&statement.test) != Some(true)).then_some(out),
            }
        })
    }

    pub(super) fn do_while_statement(&mut self, statement: &DoWhileStatement<'a>) -> bool {
        let names = Targets::of(|targets| targets.visit_do_while_statement(statement));
        self.looped(&names, &mut |checker| {
            let mark = checker.facts.len();
            let live = checker.statement(&statement.body);
            let live = checker.next_lap(live);
            checker.dead += u32::from(!live);
            checker.test(&statement.test, "`while`");
            checker.dead -= u32::from(!live);
            let tested = checker.facts[mark..].to_vec();
            checker.facts(&statement.test, true);
            let back = checker.since_start();
            checker.facts.extend(tested);
            checker.facts(&statement.test, false);
            let out = checker.since_start();
            let always = constant(&statement.test);
            Lap {
                back: (live && always != Some(false)).then_some(back),
                out: (live && always != Some(true)).then_some(out),
            }
        })
    }

    pub(super) fn for_statement(&mut self, statement: &ForStatement<'a>) -> bool {
        let labels = std::mem::take(&mut self.labels);
        let locals = self.locals.len();
        match &statement.init {
            Some(ForStatementInit::VariableDeclaration(declaration)) => {
                self.declaration(declaration);
            }
            Some(init) => {
                if let Some(expression) = init.as_expression() {
                    self.expr_unused(expression);
                }
            }
            None => {}
        }
        self.labels = labels;
        let names = Targets::of(|targets| targets.visit_for_statement(statement));
        let after = self.looped(&names, &mut |checker| {
            let mark = checker.facts.len();
            if let Some(test) = &statement.test {
                checker.test(test, "`for`");
            }
            let tested = checker.facts[mark..].to_vec();
            if let Some(test) = &statement.test {
                checker.facts(test, true);
            }
            let live = checker.statement(&statement.body);
            let live = checker.next_lap(live);
            if let Some(update) = &statement.update {
                checker.dead += u32::from(!live);
                checker.expr_unused(update);
                checker.dead -= u32::from(!live);
            }
            let back = checker.since_start();
            checker.facts.extend(tested);
            if let Some(test) = &statement.test {
                checker.facts(test, false);
            }
            let out = checker.since_start();
            let ends = statement
                .test
                .as_ref()
                .is_some_and(|test| constant(test) != Some(true));
            Lap {
                back: live.then_some(back),
                out: ends.then_some(out),
            }
        });
        self.locals.truncate(locals);
        after
    }

    /// A `for…of` or `for…in` over what gives `elem`, of which `items` are
    /// written in place; `names` are the names it assigns.
    pub(super) fn each(
        &mut self,
        left: &ForStatementLeft<'a>,
        elem: Ty,
        right: &Expression<'a>,
        items: &[&Expression<'a>],
        body: &Statement<'a>,
        names: &HashSet<&'a str>,
    ) -> bool {
        let mut binding = Binding::Let;
        if let ForStatementLeft::VariableDeclaration(declaration) = left {
            if declaration.kind == VariableDeclarationKind::Var {
                let start = declaration.span.start;
                self.report(
                    Code::TsNoVar,
                    "`var` is the function's, wherever it is written; write `let` or `const`"
                        .into(),
                    Span::new(start, start + 3),
                );
            }
            binding = match declaration.kind {
                VariableDeclarationKind::Const => Binding::Const,
                VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing => {
                    Binding::Using
                }
                VariableDeclarationKind::Var | VariableDeclarationKind::Let => Binding::Let,
            };
            // Each item a `for (using x of …)` takes is disposed of at the
            // end of its pass, so each must be disposable.
            let asynchronous = declaration.kind == VariableDeclarationKind::AwaitUsing;
            if (asynchronous || declaration.kind == VariableDeclarationKind::Using)
                && elem != Ty::ERROR
            {
                let who = if asynchronous {
                    "`for (await using …)`"
                } else {
                    "`for (using …)`"
                };
                self.disposable(elem, asynchronous, who, right.span());
            }
        }
        let source = Source::of(right).element(None);
        self.looped(names, &mut |checker| {
            let locals = checker.locals.len();
            if let ForStatementLeft::VariableDeclaration(declaration) = left {
                for declarator in &declaration.declarations {
                    checker.bind_pattern(&declarator.id, elem, binding, &source);
                }
            } else if let Some(target) = left.as_assignment_target() {
                checker.each_target(target, elem, items, &source);
            }
            let live = checker.statement(body);
            let live = checker.next_lap(live);
            let back = checker.since_start();
            checker.locals.truncate(locals);
            Lap {
                back: live.then_some(back),
                out: Some(Vec::new()),
            }
        })
    }

    /// A statement with a label a `break` may end, or a `continue` go on
    /// with where it is a loop.
    pub(super) fn labeled_statement(&mut self, statement: &LabeledStatement<'a>) -> bool {
        self.labels.push(statement.label.name.as_str());
        if matches!(
            statement.body,
            Statement::LabeledStatement(_)
                | Statement::WhileStatement(_)
                | Statement::DoWhileStatement(_)
                | Statement::ForStatement(_)
                | Statement::ForOfStatement(_)
                | Statement::ForInStatement(_)
                | Statement::SwitchStatement(_)
        ) {
            return self.statement(&statement.body);
        }
        let labels = std::mem::take(&mut self.labels);
        let mark = self.facts.len();
        let frame = self.frame(labels);
        self.frames.push(frame);
        let live = self.statement(&statement.body);
        let mut ends = self.frames.pop().map_or(Vec::new(), |frame| frame.broke);
        if live {
            ends.push(self.facts.split_off(mark));
        }
        self.join(mark, ends)
    }

    pub(super) fn try_statement(&mut self, statement: &TryStatement<'a>) -> bool {
        let mark = self.facts.len();
        let from = self.assigned.len();
        let before = self.ends();
        let mut ends = Vec::new();
        let block = self.stmts(&statement.block.body);
        let end = self.facts.split_off(mark);
        if block {
            ends.push(end);
        }
        if let Some(handler) = &statement.handler {
            self.interrupted(from);
            let locals = self.locals.len();
            // The parameter is the block's, as a function's are its body's:
            // a `let` in it of the same name does not load.
            if let Some(param) = &handler.param {
                self.bind_pattern(
                    &param.pattern,
                    Ty::UNKNOWN,
                    Binding::Param,
                    &Source::default(),
                );
            }
            let params = self.params.replace(locals);
            let caught = self.stmts(&handler.body.body);
            self.params = params;
            self.locals.truncate(locals);
            let end = self.facts.split_off(mark);
            if caught {
                ends.push(end);
            }
        }
        let Some(finalizer) = &statement.finalizer else {
            return self.join(mark, ends);
        };
        // A `finally` runs whatever ran of the rest, and what is known
        // after it is what the ways to its end knew, and what it assigned.
        let until = self.ends();
        self.interrupted(from);
        let start = self.facts.len();
        let finally = self.stmts(&finalizer.body);
        let made: Vec<Fact> = self.facts[start..]
            .iter()
            .filter(|fact| fact.set)
            .copied()
            .collect();
        self.end_through(&before, &until, &made);
        let live = self.join(mark, ends);
        self.facts.extend(made);
        live && finally
    }

    pub(super) fn switch_statement(&mut self, statement: &SwitchStatement<'a>) -> bool {
        let labels = std::mem::take(&mut self.labels);
        let subject = &statement.discriminant;
        let over = self.expr(subject, None);
        let locals = self.locals.len();
        let mark = self.facts.len();
        let mut frame = self.frame(labels);
        frame.breaks = true;
        self.frames.push(frame);
        let mut covered = Vec::with_capacity(statement.cases.len());
        // What the case above leaves known where it falls into the next.
        let mut falling: Option<Vec<Fact>> = None;
        for case in &statement.cases {
            match &case.test {
                Some(label) => {
                    covered.push(self.expr(label, Some(over)));
                    self.compare_fact(subject, label, true);
                }
                None => self.no_case(statement),
            }
            let mut ends = vec![self.facts.split_off(mark)];
            ends.extend(falling.take());
            self.join(mark, ends);
            let mut live = true;
            for statement in &case.consequent {
                let ran = self.statement(statement);
                live = self.go_on(live, ran);
            }
            self.dead -= u32::from(!live);
            let end = self.facts.split_off(mark);
            falling = live.then_some(end);
        }
        let mut ends = self.frames.pop().map_or(Vec::new(), |frame| frame.broke);
        ends.extend(falling);
        if statement.cases.iter().all(|case| case.test.is_some()) {
            let mut covers = self.is_covered(over, &covered, statement.span);
            self.no_case(statement);
            // `switch (typeof v)`: every kind `v` may be has its case.
            covers |= matches!(
                subject.without_parentheses(),
                Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Typeof
            ) && self.facts[mark..]
                .iter()
                .any(|fact| fact.ty == Some(Ty::NEVER));
            let end = self.facts.split_off(mark);
            if !covers {
                ends.push(end);
            }
        }
        self.locals.truncate(locals);
        self.join(mark, ends)
    }

    /// What holds where the subject of `statement` is none of its cases.
    fn no_case(&mut self, statement: &SwitchStatement<'a>) {
        for label in statement.cases.iter().filter_map(|case| case.test.as_ref()) {
            self.compare_fact(&statement.discriminant, label, false);
        }
    }

    /// Whether the cases of a `switch` with no `default`, which gave
    /// `covered`, are all that `over` may be. The parts of a union of
    /// literals they leave out are reported.
    ///
    /// DECISION: a switch on a wider type, or on a QML enum, whose keys Qt
    /// combines as flags, is not held to cover it.
    fn is_covered(&mut self, over: Ty, covered: &[Ty], span: Span) -> bool {
        let mut parts = Vec::new();
        for part in self.arena.members(over) {
            match self.arena.kind(part) {
                Kind::Str(_) | Kind::Num(_) | Kind::Bool(_) | Kind::Undefined => parts.push(part),
                Kind::Boolean => {
                    parts.push(self.arena.boolean(true));
                    parts.push(self.arena.boolean(false));
                }
                Kind::Enum { .. } | Kind::Key { .. } => {
                    self.leaves_open();
                    return false;
                }
                _ => return false,
            }
        }
        let missing: Vec<String> = parts
            .into_iter()
            .filter(|part| !covered.contains(part))
            .map(|part| format!("`{}`", self.arena.display(part, &|_| String::new())))
            .collect();
        let (list, each) = match missing.as_slice() {
            [] => return true,
            [_] => (listed(&missing), "it"),
            _ => (listed(&missing), "each"),
        };
        self.leaves_open();
        let start = span.start;
        self.report(
            Code::TsSwitchExhaustive,
            format!("this `switch` leaves out {list}: add a case for {each}, or a `default`"),
            Span::new(start, start + 6),
        );
        false
    }

    /// The end of the function being walked may be open for a `switch`,
    /// and that is not to be told of the function.
    fn leaves_open(&mut self) {
        if let Some(function) = self.fns.last_mut() {
            function.uncovered = true;
        }
    }
}

/// Where the code last assigns each variable, by where that is declared.
#[derive(Default)]
pub(super) struct Writes<'a> {
    /// Where the last assignment ends, or the end of all text for one in a
    /// function inside the one that declares the variable.
    last: HashMap<u32, u32>,
    scopes: Vec<Scope<'a>>,
    statements: Vec<Span>,
    /// The next function is called where it is written.
    at_once: bool,
}

#[derive(Default)]
struct Scope<'a> {
    /// Its code runs when it is called.
    function: bool,
    /// The names it declares, with where.
    names: HashMap<&'a str, u32>,
    writes: Vec<Write<'a>>,
}

/// An assignment to a name whose declaration is not found yet.
struct Write<'a> {
    name: &'a str,
    end: u32,
    statements: Vec<Span>,
    /// It is in a function inside the scope that holds it now.
    later: bool,
}

impl<'a> Writes<'a> {
    pub(super) fn of(visit: impl FnOnce(&mut Self)) -> Self {
        let mut writes = Writes {
            scopes: vec![Scope::default()],
            ..Writes::default()
        };
        visit(&mut writes);
        writes.close();
        writes
    }

    /// Where the last assignment of the variable declared at `at` ends, or
    /// 0 with none.
    fn last(&self, at: u32) -> u32 {
        match at {
            0 => u32::MAX,
            _ => self.last.get(&at).copied().unwrap_or(0),
        }
    }

    fn write(&mut self, name: &'a str, end: u32) {
        let statements = self.statements.clone();
        if let Some(scope) = self.scopes.last_mut() {
            scope.writes.push(Write {
                name,
                end,
                statements,
                later: false,
            });
        }
    }

    /// Ends the innermost scope: an assignment to a name it does not
    /// declare is of the one around.
    fn close(&mut self) {
        let Some(scope) = self.scopes.pop() else {
            return;
        };
        for mut write in scope.writes {
            let Some(&declared) = scope.names.get(write.name) else {
                write.later |= scope.function;
                if let Some(around) = self.scopes.last_mut() {
                    around.writes.push(write);
                }
                continue;
            };
            let end = match write.later {
                true => u32::MAX,
                // One in a loop runs again after what stands behind it in the
                // loop: as TypeScript has it, it ends where the outermost
                // statement around it that the declaration is not in does.
                false => write
                    .statements
                    .iter()
                    .find(|statement| statement.start > declared)
                    .map_or(write.end, |statement| statement.end),
            };
            let last = self.last.entry(declared).or_default();
            *last = end.max(*last).max(1);
        }
    }
}

impl<'a> Visit<'a> for Writes<'a> {
    fn enter_scope(&mut self, flags: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        let function = flags.is_function() && !std::mem::take(&mut self.at_once);
        self.scopes.push(Scope {
            function,
            ..Scope::default()
        });
    }

    fn leave_scope(&mut self) {
        self.close();
    }

    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.names.insert(it.name.as_str(), it.span.start);
        }
    }

    fn visit_statement(&mut self, it: &Statement<'a>) {
        self.statements.push(it.span());
        walk::walk_statement(self, it);
        self.statements.pop();
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        // A function called where it is written is code of the one around.
        match called_at_once(&it.callee) {
            Some(AtOnce::Arrow(arrow)) => {
                self.at_once = true;
                walk::walk_arrow_function_expression(self, arrow);
            }
            Some(AtOnce::Function(function)) => {
                self.at_once = true;
                walk::walk_function(self, function, ScopeFlags::Function);
            }
            None => self.visit_expression(&it.callee),
        }
        self.visit_arguments(&it.arguments);
    }

    fn visit_simple_assignment_target(&mut self, it: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = it {
            self.write(id.name.as_str(), id.span.end);
        } else {
            walk::walk_simple_assignment_target(self, it);
        }
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.write(it.binding.name.as_str(), it.span.end);
        if let Some(init) = &it.init {
            self.visit_expression(init);
        }
    }
}

/// A function called where it is written.
pub(super) enum AtOnce<'b, 'a> {
    Arrow(&'b ArrowFunctionExpression<'a>),
    Function(&'b Function<'a>),
}

/// The function `callee` writes in place, where calling it runs its body
/// before anything after the call: `(() => { … })()`.
pub(super) fn called_at_once<'b, 'a>(callee: &'b Expression<'a>) -> Option<AtOnce<'b, 'a>> {
    match callee.without_parentheses() {
        Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => Some(AtOnce::Arrow(arrow)),
        Expression::FunctionExpression(function) if !function.r#async && !function.generator => {
            Some(AtOnce::Function(function))
        }
        _ => None,
    }
}

/// The names code assigns, or assigns a member of, those of the functions
/// written in it included.
#[derive(Default)]
pub(super) struct Targets<'a> {
    names: HashSet<&'a str>,
}

impl<'a> Targets<'a> {
    pub(super) fn of(visit: impl FnOnce(&mut Self)) -> HashSet<&'a str> {
        let mut targets = Targets::default();
        visit(&mut targets);
        targets.names
    }

    /// The name a path starts with.
    fn root(&mut self, e: &Expression<'a>) {
        match e.without_parentheses() {
            Expression::Identifier(id) => {
                self.names.insert(id.name.as_str());
            }
            Expression::StaticMemberExpression(m) => self.root(&m.object),
            Expression::ComputedMemberExpression(m) => self.root(&m.object),
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Targets<'a> {
    fn visit_simple_assignment_target(&mut self, it: &SimpleAssignmentTarget<'a>) {
        match it {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.names.insert(id.name.as_str());
            }
            SimpleAssignmentTarget::StaticMemberExpression(m) => self.root(&m.object),
            SimpleAssignmentTarget::ComputedMemberExpression(m) => self.root(&m.object),
            _ => {}
        }
        walk::walk_simple_assignment_target(self, it);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.names.insert(it.binding.name.as_str());
        if let Some(init) = &it.init {
            self.visit_expression(init);
        }
    }
}
