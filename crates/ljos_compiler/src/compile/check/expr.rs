//! The checker's half that reads scripts: the type of each expression,
//! what statements bind and narrow, functions, arrows and annotations.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use ljos_front::{
    TypeOracle,
    names::{DESTROY, Resolution, Target},
    types::Kind as QKind,
};
use ljos_syntax::{
    GetSpan, JsText as _, Span,
    js::{
        Argument, ArrayExpressionElement, ArrowFunctionBody, AssignmentOperator, AssignmentTarget,
        AssignmentTargetMaybeDefault, AssignmentTargetProperty, BinaryOperator, BindingPattern,
        CallExpression, ChainElement, ComputedMemberExpression, Expression, FormalParameters,
        Function, IdentifierReference, LogicalOperator, MemberExpression, ObjectPropertyKind,
        PropertyKey, SimpleAssignmentTarget, SpreadElement, Statement, StaticMemberExpression,
        TSIndexSignature, TSLiteral, TSQualifiedName, TSTupleElement, TSType, TSTypeAnnotation,
        TSTypeName, TSTypeOperatorOperator, TSTypeParameterDeclaration,
        TSTypeParameterInstantiation, TSTypePredicateName, TSTypeQuery, TSTypeQueryExprName,
        TemplateElement, UnaryOperator, VariableDeclaration, VariableDeclarationKind,
        YieldExpression,
    },
    key_name,
};
use oxc_ast_visit::Visit;

use super::super::past_comments;
use super::duplicates::Twice;
use super::flow::{Key, Targets, Writes, called_at_once};
use super::joined::{EMPTY, is_empty_array, is_open, is_typed_by_place};
use super::module::{Space, bases_first, is_value};
use super::patterns::{Source, Taken};
use super::shadow::{Between, Shadows};
use super::spread::{Making, Nested, Written};
use super::ty::{
    Case, Elem, Field, Global, Guard, Index, IndexKey, Indexed, Keys, Kind, MOST_PATTERNS, Method,
    Normal, Param, Pattern, Piece, Place as Slot, Sig, Tuple, Ty, Unfit, Web, is_number_name,
    number_key,
};
use super::{
    Binding, Checker, Ended, FnCtx, Keep, Obj, Reads, Refine, Runs, beside, builtins, primitive,
    web,
};
use crate::Code;
use crate::members::{self, Member, members};

/// What a function's body is: statements, or an arrow's expression.
#[derive(Clone, Copy)]
enum Body<'b, 'a> {
    Statements(&'b [Statement<'a>]),
    Expression(&'b Expression<'a>),
    None,
}

/// A place an assignment writes: its name, type, the words for its type,
/// and the path a fact about it is keyed by.
struct Place {
    name: String,
    ty: Ty,
    word: String,
    key: Option<Key>,
    /// For an optional member of an object, or one that a type of an
    /// intersection makes optional, its type without the `undefined` its
    /// absence reads as.
    exact: Option<Ty>,
    /// It is a native property that `undefined` resets: it is given
    /// `undefined` as well as its type, and reads as its type after.
    resets: bool,
    /// What reading it gives where no fact says more: what an index
    /// signature has at a key may be missing.
    reads: Ty,
    /// The further index signatures the key writes into, which hold what
    /// it is given too.
    also: Vec<Ty>,
}

impl Place {
    /// Whether it is a member that may not be there, which is not one that
    /// is there and holds undefined.
    fn may_lack(&self) -> bool {
        self.exact.is_some() || self.reads != self.ty
    }
}

/// How a script writes a member.
#[derive(Clone, Copy)]
enum Writing<'b, 'a> {
    /// `o.a = value`.
    Value(&'b Expression<'a>),
    /// `[o.a] = …`, `({ v: o.a } = …)`, `for (o.a of …)`: what it is given
    /// is a part of a value.
    Taken,
    /// `o.a += 1`, `o.a++`: it is read too.
    Change,
}

/// What a pattern takes from one place of a value.
#[derive(Clone, Copy)]
struct Part {
    ty: Ty,
    /// It may be missing, whatever `ty` says: an array may end before it.
    lacks: bool,
}

impl Part {
    /// What is there wherever the value is, as far as `ty` says.
    fn whole(ty: Ty) -> Self {
        Self { ty, lacks: false }
    }
}

/// The names a key written in brackets, in a pattern or before `in` may be,
/// as its type says them.
pub(super) struct KeyNames {
    pub(super) names: Vec<Box<str>>,
    /// It is one of `names` and nothing else.
    pub(super) only: bool,
}

/// The name a record of the checker's gives an object literal's
/// `[Symbol.customMatcher]` member, which no name written can be.
pub(super) const MATCHER: &str = "[Symbol.customMatcher]";

/// The names a record gives an object literal's `[Symbol.dispose]` and
/// `[Symbol.asyncDispose]` members (DIALECT.md §4.22).
pub(super) const DISPOSE: &str = "[Symbol.dispose]";
pub(super) const ASYNC_DISPOSE: &str = "[Symbol.asyncDispose]";

/// The symbols a script names, each only as the key of a method in an
/// object literal, with the member's name in a record and a method written
/// with it.
const SYMBOLS: [(&str, &str, &str); 3] = [
    (
        "customMatcher",
        MATCHER,
        "{ [Symbol.customMatcher](subject: unknown, hint: string): boolean { … } }",
    ),
    ("dispose", DISPOSE, "{ [Symbol.dispose](): void { … } }"),
    (
        "asyncDispose",
        ASYNC_DISPOSE,
        "{ async [Symbol.asyncDispose](): Promise<void> { … } }",
    ),
];

/// The names a record gives the members of the other well-known symbols of
/// TypeScript's library, which an object type declares and a script writes
/// in no object literal (`SYMBOL_RULE`).
const WELL_KNOWN: [&str; 13] = [
    ITERATOR,
    ASYNC_ITERATOR,
    HAS_INSTANCE,
    "[Symbol.isConcatSpreadable]",
    "[Symbol.match]",
    "[Symbol.matchAll]",
    "[Symbol.replace]",
    "[Symbol.search]",
    SPECIES,
    "[Symbol.split]",
    TO_PRIMITIVE,
    TO_STRING_TAG,
    UNSCOPABLES,
];
pub(super) const ITERATOR: &str = "[Symbol.iterator]";
pub(super) const ASYNC_ITERATOR: &str = "[Symbol.asyncIterator]";
pub(super) const HAS_INSTANCE: &str = "[Symbol.hasInstance]";
pub(super) const SPECIES: &str = "[Symbol.species]";
pub(super) const TO_PRIMITIVE: &str = "[Symbol.toPrimitive]";
pub(super) const TO_STRING_TAG: &str = "[Symbol.toStringTag]";
pub(super) const UNSCOPABLES: &str = "[Symbol.unscopables]";

/// How an excess property's message names what an object literal is
/// written for.
pub(super) enum Said {
    /// A place by its name: `point`, `nested.a`, `list[0]`.
    Named(String),
    /// What a function declares it returns.
    Returns,
    /// What `satisfies` names.
    Satisfies,
}

/// Whether `target` takes a value apart.
fn is_pattern(target: &AssignmentTarget<'_>) -> bool {
    matches!(
        target,
        AssignmentTarget::ArrayAssignmentTarget(_) | AssignmentTarget::ObjectAssignmentTarget(_)
    )
}

/// `value` without what may stand around a literal written in place and
/// leaves it one: parentheses, `as const` and `!`.
fn in_place<'b, 'a>(mut value: &'b Expression<'a>) -> &'b Expression<'a> {
    loop {
        value = match value {
            Expression::ParenthesizedExpression(inner) => &inner.expression,
            Expression::TSAsExpression(cast) if is_const(&cast.type_annotation) => &cast.expression,
            Expression::TSNonNullExpression(inner) => &inner.expression,
            _ => return value,
        };
    }
}

/// The element at `at` of `value`, an array written in place, where nothing
/// spread before it says it is another.
fn written_element<'b, 'a>(value: &'b Expression<'a>, at: usize) -> Option<&'b Expression<'a>> {
    let Expression::ArrayExpression(array) = in_place(value) else {
        return None;
    };
    let spread = array
        .elements
        .iter()
        .take(at)
        .any(|element| matches!(element, ArrayExpressionElement::SpreadElement(_)));
    (!spread).then(|| array.elements.get(at)?.as_expression())?
}

/// The elements from `at` on of `value`, an array written in place, each with
/// where it is written, where nothing spread before `at` says they are others.
fn written_rest<'b, 'a>(value: &'b Expression<'a>, at: usize) -> Vec<(usize, &'b Expression<'a>)> {
    let Expression::ArrayExpression(array) = in_place(value) else {
        return Vec::new();
    };
    let elements = array.elements.iter().enumerate();
    if elements
        .clone()
        .take(at)
        .any(|(_, element)| matches!(element, ArrayExpressionElement::SpreadElement(_)))
    {
        return Vec::new();
    }
    elements
        .skip(at)
        .filter_map(|(at, element)| Some((at, element.as_expression()?)))
        .collect()
}

/// Each item written in place that a loop over `value` may take.
fn written_items<'b, 'a>(value: &'b Expression<'a>) -> Vec<&'b Expression<'a>> {
    match in_place(value) {
        Expression::ConditionalExpression(conditional) => {
            let mut items = written_items(&conditional.consequent);
            items.extend(written_items(&conditional.alternate));
            items
        }
        value => written_rest(value, 0)
            .into_iter()
            .map(|(_, item)| item)
            .collect(),
    }
}

/// The value the member `name` of `value`, an object written in place, is
/// given last, where no spread or computed key after it may write it again.
fn written_member<'b, 'a>(value: &'b Expression<'a>, name: &str) -> Option<&'b Expression<'a>> {
    let Expression::ObjectExpression(object) = in_place(value) else {
        return None;
    };
    for property in object.properties.iter().rev() {
        let member = Member::of(property)?;
        if key_name(member.key)? == name {
            return member.given.value();
        }
    }
    None
}

impl Said {
    fn subject(&self) -> String {
        match self {
            Said::Named(name) => format!("`{name}` is"),
            Said::Returns => "this function returns".into(),
            Said::Satisfies => "this satisfies".into(),
        }
    }

    /// What is said of its member `name`; of a member of what a return or
    /// `satisfies` names, the member's own name.
    fn member(&self, name: &str) -> Said {
        match self {
            Said::Named(path) => Said::Named(format!("{path}.{name}")),
            _ => Said::Named(name.to_string()),
        }
    }

    /// What is said of its element `at` (`[0]`).
    fn at(&self, at: &str) -> Said {
        match self {
            Said::Named(path) => Said::Named(format!("{path}{at}")),
            _ => Said::Named(at.to_string()),
        }
    }
}

/// What a script may do with a symbol (DIALECT.md §5.1).
const SYMBOL_RULE: &str = "a script names only `Symbol.customMatcher`, `Symbol.dispose` and `Symbol.asyncDispose`, each as the key of a method in an object literal";

/// What stands for `destroy()` in a file of the dialect (DIALECT.md §4.11).
const DESTROY_RULE: &str = "have a view's model or a `Loader` make the object, and remove its row or set `active` to false";

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    // Functions.

    /// The type of a function from its annotations alone, for a call before
    /// its body is walked. Each type parameter it declares is one in it,
    /// for a call to say what its arguments make of it.
    pub(super) fn signature(
        &mut self,
        generics: Option<&TSTypeParameterDeclaration<'a>>,
        params: &FormalParameters<'a>,
        ret: Option<&TSTypeAnnotation<'a>>,
    ) -> Ty {
        let locals = self.locals.len();
        let (declared_params, _) = self.declared_generics(generics);
        let ty = self.signature_of(declared_params, params, ret);
        self.locals.truncate(locals);
        ty
    }

    /// Binds each type parameter `generics` declares, as a new one, and
    /// gives them in their order. Each name is bound before any `extends`
    /// is read, so that one may name a type parameter declared after it
    /// (`<T extends U, U>`); each is then made after those its `extends`
    /// names, so that it extends them and not what stood in for them.
    pub(super) fn bind_generics(
        &mut self,
        generics: Option<&TSTypeParameterDeclaration<'a>>,
    ) -> Vec<Ty> {
        let declared: Vec<_> = generics.iter().flat_map(|g| g.params.iter()).collect();
        let index = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        let mut standing = Vec::with_capacity(declared.len());
        for (at, param) in declared.iter().enumerate() {
            let name = param.name.name.as_str();
            let ty = self.arena.param(name, index(at), Ty::UNKNOWN);
            self.bind(name, ty, Binding::Type);
            standing.push(ty);
        }
        let written: Vec<Ty> = declared
            .iter()
            .map(|param| {
                param
                    .constraint
                    .as_ref()
                    .map_or(Ty::UNKNOWN, |constraint| self.annot(constraint))
            })
            .collect();
        let names: Vec<&str> = declared.iter().map(|p| p.name.name.as_str()).collect();
        let made = self.made_generics(&names, &standing, &written);
        for (name, &ty) in names.iter().zip(&made) {
            self.bind(name, ty, Binding::Type);
        }
        made
    }

    /// The type parameters `names`, each extending what its `written`
    /// constraint says once the `standing` ones it names are made: each is
    /// made after those its `extends` names, so that it extends them and
    /// not what stood in for them.
    pub(super) fn made_generics(
        &mut self,
        names: &[&str],
        standing: &[Ty],
        written: &[Ty],
    ) -> Vec<Ty> {
        let index = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        let mut made: Vec<Option<Ty>> = vec![None; names.len()];
        loop {
            let mut progress = false;
            for at in 0..names.len() {
                if made[at].is_some() {
                    continue;
                }
                let waits = Cell::new(false);
                let constraint = self.arena.substitute(written[at], &|other| {
                    let place = standing.iter().position(|&s| s == other)?;
                    if made[place].is_none() {
                        waits.set(true);
                    }
                    made[place]
                });
                if waits.get() {
                    continue;
                }
                made[at] = Some(self.arena.param(names[at], index(at), constraint));
                progress = true;
            }
            if !progress {
                break;
            }
        }
        names
            .iter()
            .zip(made)
            .enumerate()
            .map(|(at, (name, made))| {
                // DECISION: a type parameter whose `extends` comes round to
                // itself (`<T extends U, U extends T>`, TypeScript's TS2313)
                // extends what lets anything by: the checker does not report
                // the cycle, and holds nothing to a bound it cannot make.
                made.unwrap_or_else(|| self.arena.param(name, index(at), Ty::ERROR))
            })
            .collect()
    }

    /// `walk` of a function that declares `generics`: its body reads each
    /// as itself, a type only itself is, not as what lets anything by, and
    /// what it gives is generic in them.
    fn generic_walk(
        &mut self,
        generics: Option<&TSTypeParameterDeclaration<'a>>,
        walk: impl FnOnce(&mut Self) -> Ty,
    ) -> Ty {
        if generics.is_none() {
            return walk(self);
        }
        let locals = self.locals.len();
        let (declared, _) = self.declared_generics(generics);
        let ty = walk(self);
        self.locals.truncate(locals);
        let Kind::Function(sig) = self.arena.kind(ty).clone() else {
            return ty;
        };
        self.arena.function(Sig {
            generics: declared.into_boxed_slice(),
            ..*sig
        })
    }

    fn signature_of(
        &mut self,
        generics: Vec<Ty>,
        params: &FormalParameters<'a>,
        ret: Option<&TSTypeAnnotation<'a>>,
    ) -> Ty {
        let mut list = Vec::with_capacity(params.items.len());
        for p in &params.items {
            let ty = match &p.type_annotation {
                Some(annotation) => self.annot(&annotation.type_annotation),
                None => Ty::ERROR,
            };
            let optional = p.optional || p.initializer.is_some();
            let ty = if p.optional {
                self.arena.or(ty, Ty::UNDEFINED)
            } else {
                ty
            };
            list.push(Param {
                name: pattern_name(&p.pattern).into(),
                ty,
                optional,
                written: None,
            });
        }
        let rest = params
            .rest
            .as_ref()
            .map(|rest| self.rest_elem(rest.type_annotation.as_deref()));
        // DECISION: a function with no return type written gives what the
        // checker lets by to a call made before its body is read.
        let (ret, guard) = match ret {
            Some(annotation) => self.returns(&annotation.type_annotation, params, false),
            None => (Ty::ERROR, None),
        };
        self.arena.function(Sig {
            generics: generics.into_boxed_slice(),
            params: list.into_boxed_slice(),
            rest,
            ret,
            guard,
        })
    }

    /// The return type `written` says, and what it says of a parameter
    /// where it is a type predicate: `v is T` returns a boolean, `asserts
    /// v is T` nothing. `report` says what TypeScript refuses of one.
    fn returns(
        &mut self,
        written: &TSType<'a>,
        params: &FormalParameters<'a>,
        report: bool,
    ) -> (Ty, Option<Guard>) {
        let TSType::TSTypePredicate(predicate) = written else {
            return (self.annot(written), None);
        };
        let ret = if predicate.asserts {
            Ty::VOID
        } else {
            Ty::BOOLEAN
        };
        // DECISION: `this is T` has no `this` to narrow in the subset, and
        // `asserts v` asserts truthiness, which it has none of: both are
        // the boolean or void they return, narrowing nothing.
        let (TSTypePredicateName::Identifier(name), Some(annotation)) =
            (&predicate.parameter_name, &predicate.type_annotation)
        else {
            return (ret, None);
        };
        let ty = self.annot(&annotation.type_annotation);
        let Some(param) = params
            .items
            .iter()
            .position(|p| pattern_name(&p.pattern) == name.name.as_str())
        else {
            if report {
                self.report(
                    Code::TsAssignType,
                    format!("`{}` is not a parameter of this function", name.name),
                    name.span,
                );
            }
            return (ret, None);
        };
        (
            ret,
            Some(Guard {
                param,
                ty,
                asserts: predicate.asserts,
            }),
        )
    }

    fn rest_elem(&mut self, annotation: Option<&TSTypeAnnotation<'a>>) -> Ty {
        let Some(annotation) = annotation else {
            return Ty::ERROR;
        };
        let ty = self.annot(&annotation.type_annotation);
        match *self.arena.kind(ty) {
            Kind::Array { elem, .. } => elem,
            _ => Ty::ERROR,
        }
    }

    /// A function a QML object declares, or a function expression.
    pub(super) fn function(&mut self, function: &Function<'a>, want: Option<Ty>) -> Ty {
        let body = match &function.body {
            Some(body) => Body::Statements(&body.statements),
            None => Body::None,
        };
        let own = function
            .id
            .as_ref()
            .filter(|_| function.is_declaration())
            .and_then(|id| self.local(id.name.as_str()))
            .filter(|local| local.binding == Binding::Function)
            .map(|local| local.id);
        self.next_fn = super::NextFn {
            own,
            declared: function.is_declaration(),
            circular: self.circular.contains(&function.span.start),
            generator: function.generator,
            called_wanted: self.called_wanted.take() == Some(function.span.start),
            keep: std::mem::take(&mut self.next_fn.keep),
        };
        self.generic_walk(function.type_parameters.as_deref(), |checker| {
            checker.callable(
                &function.params,
                function.return_type.as_deref(),
                body,
                want,
                function.r#async,
                true,
                // A generator's call gives the generator, whatever its
                // body returns: it says nothing of a parameter.
                !function.generator,
            )
        })
    }

    /// Walks a function: its parameters typed by their annotations, else by
    /// the function `want` is; its returns checked against its return
    /// type, written or wanted. Gives its type, whose return a literal
    /// widens in unless `widen` is false. An `asynchronous` one returns a
    /// promise of what its body returns. One whose call gives what its body
    /// returns may be a type predicate where none is written (`predicate`).
    #[allow(clippy::too_many_arguments)]
    fn callable(
        &mut self,
        params: &FormalParameters<'a>,
        ret: Option<&TSTypeAnnotation<'a>>,
        body: Body<'_, 'a>,
        want: Option<Ty>,
        asynchronous: bool,
        widen: bool,
        predicate: bool,
    ) -> Ty {
        // What a `match` is wanted to be, for the arrow the desugar writes
        // it as: it types the arms' values without holding them to it, as
        // the place the match stands checks what it gives.
        let hint = if widen { None } else { self.arm_want.take() };
        let here = std::mem::take(&mut self.inline) && !asynchronous;
        let super::NextFn {
            own,
            declared: declaration,
            circular,
            generator,
            called_wanted,
            keep,
        } = std::mem::take(&mut self.next_fn);
        let kept = self.keeps_returned == Some(params.span.start);
        if kept {
            self.keeps_returned = None;
        }
        let want = want.and_then(|want| self.contextual_sig(want));
        let mut list = Vec::with_capacity(params.items.len());
        for (at, p) in params.items.iter().enumerate() {
            let ty = match &p.type_annotation {
                Some(annotation) => self.annot(&annotation.type_annotation),
                None => match want.and_then(|want| self.sig_param(want, at)) {
                    Some((ty, _)) => ty,
                    // TypeScript infers a parameter's type from its default.
                    None if p.initializer.is_some() => Ty::ERROR,
                    None => {
                        let name = pattern_name(&p.pattern);
                        self.untyped(
                            name,
                            &format!("write its type (`{name}: number`, say)"),
                            p.pattern.span(),
                        )
                    }
                },
            };
            let ty = if p.optional {
                self.arena.or(ty, Ty::UNDEFINED)
            } else {
                ty
            };
            list.push(Param {
                name: pattern_name(&p.pattern).into(),
                ty,
                optional: p.optional || p.initializer.is_some(),
                written: None,
            });
        }
        let rest = params.rest.as_ref().map(|rest| {
            if rest.type_annotation.is_none() {
                let name = pattern_name(&rest.rest.argument);
                return self.untyped(
                    name,
                    &format!("write its type (`...{name}: number[]`, say)"),
                    rest.rest.argument.span(),
                );
            }
            self.rest_elem(rest.type_annotation.as_deref())
        });
        let (written, guard) = match ret {
            Some(annotation) => {
                let (ty, guard) = self.returns(&annotation.type_annotation, params, true);
                (Some(ty), guard)
            }
            None => (None, None),
        };
        // DECISION: a generator's written return type does not hold its
        // body, whichever of the lib's names it is written by.
        let written = match written {
            Some(ty) if generator && matches!(self.arena.kind(ty), Kind::Iterator { .. }) => {
                Some(Ty::ERROR)
            }
            written => written,
        };
        if let Some(guard) = guard
            && let Some(param) = list.get(guard.param)
            && !self.takes(param.ty, guard.ty)
            && let Some(annotation) = ret
        {
            let (name, word, to) = (param.name.clone(), self.word(param.ty), self.word(guard.ty));
            let span = annotation.type_annotation.span();
            let text = self.text(span).trim_start_matches("asserts ").to_string();
            // Said at the type narrowed to, as tsc says it.
            let at = match &annotation.type_annotation {
                TSType::TSTypePredicate(predicate) => predicate
                    .type_annotation
                    .as_ref()
                    .map_or(span, |written| written.type_annotation.span()),
                _ => span,
            };
            self.report(
                Code::TsAssignType,
                format!("`{text}` narrows `{name}`, {word}, to what it cannot be: {to}"),
                at,
            );
        }
        if asynchronous
            && let (Some(written), Some(annotation)) = (written, ret)
            && !matches!(self.arena.kind(written), Kind::Promise(_) | Kind::Error)
        {
            let text = self.text(annotation.type_annotation.span()).to_string();
            self.report(
                Code::TsAssignType,
                format!("an async function returns a promise: write `Promise<{text}>`"),
                annotation.type_annotation.span(),
            );
        }
        // The body of an async function returns what its promise gives.
        let unwrap = |checker: &mut Self, ty: Ty| {
            if asynchronous {
                web::awaited(&mut checker.arena, ty)
            } else {
                ty
            }
        };
        let wanted = want.map(|want| self.sig_ret(want));
        let wanted = wanted.map(|ret| unwrap(self, ret));
        let declared_written = written.map(|ty| unwrap(self, ty));
        // What a generator's body returns is no call's: the call gives the
        // generator, held to what is wanted where it goes.
        let contextual = wanted
            .filter(|ret| *ret != Ty::VOID && *ret != Ty::ERROR)
            .filter(|_| !generator);
        // tsc holds a body to the return it is wanted to have only for an
        // arrow it elaborates, one of an expression and no parameter typed
        // (`elaborate_arrow`); any other function is given that return as a
        // hint, and the place it goes says what it does not take, once.
        let elaborated = matches!(body, Body::Expression(_))
            && params.items.iter().all(|p| p.type_annotation.is_none())
            && params
                .rest
                .as_ref()
                .is_none_or(|rest| rest.type_annotation.is_none());
        let declared = declared_written
            .or(contextual.filter(|_| (elaborated || !widen) && keep != Keep::Hint));
        // What a function's own return type says holds what it returns.
        let keep = match declared {
            Some(_) if keep == Keep::Hint => Keep::No,
            _ => keep,
        };
        let soft = contextual.filter(|_| declared.is_none());
        let hint = hint.or(soft);
        // A literal returned where literals of its kind are wanted stays
        // that literal, as tsc infers `() => "a"` as `() => "a"` for
        // `() => "a" | "b"`, and for `` () => `k${string}` ``.
        let keeps_literal = |checker: &mut Self, given: Ty| {
            kept || contextual.is_some_and(|wanted| {
                (checker.arena.has_template(wanted) || checker.arena.widen(wanted) != wanted)
                    && checker.takes(wanted, given)
            })
        };
        let mut inferred = Ty::VOID;
        // What a generator yields, `never` where it yields nothing.
        let mut generated = generator.then_some(Ty::NEVER);
        let mut refined = None;
        let mut falls_through = false;
        let start = params.span.start;
        let runs = if here && !generator {
            Runs::Here
        } else if declaration {
            Runs::Declared(start)
        } else {
            Runs::Later(start)
        };
        let outermost = self.writes.is_none();
        if outermost {
            self.writes = Some(Writes::of(|writes| {
                writes.visit_formal_parameters(params);
                match body {
                    Body::Expression(expression) => writes.visit_expression(expression),
                    Body::Statements(statements) => {
                        for statement in statements {
                            writes.visit_statement(statement);
                        }
                    }
                    Body::None => {}
                }
            }));
        }
        self.body(runs, |checker| {
            for (p, param) in params.items.iter().zip(&list) {
                // A `NoInfer<T>` is a `T` to the body.
                let ty = checker.arena.open(param.ty);
                let inner = match &p.initializer {
                    Some(initializer) if ty == Ty::ERROR => {
                        let given = checker.taken_apart(&p.pattern, initializer, |this| {
                            this.default_value(initializer, ty, Some(ty))
                        });
                        checker.arena.widen(given)
                    }
                    Some(initializer) => checker.held_default(initializer, ty, ty, &p.pattern),
                    None => ty,
                };
                let source = match (&p.type_annotation, &p.initializer) {
                    (Some(_), _) => Source::annotated(),
                    (None, Some(initializer)) => Source::of(initializer),
                    (None, None) => Source::default(),
                };
                if let BindingPattern::BindingIdentifier(id) = &p.pattern
                    && inner != ty
                    && ty != Ty::ERROR
                {
                    // It starts as what the default leaves, and may be
                    // assigned all its type says.
                    checker.bind_at(id, ty, Binding::Param);
                    if let Some(key) = checker.name_key(id.name.as_str()) {
                        checker.push_fact(key, inner);
                    }
                } else {
                    checker.bind_pattern(&p.pattern, inner, Binding::Param, &source);
                }
            }
            if let (Some(rest), Some(elem)) = (&params.rest, rest) {
                let all = checker.arena.array(elem, true);
                let source = match rest.type_annotation {
                    Some(_) => Source::annotated(),
                    None => Source::default(),
                };
                checker.bind_pattern(&rest.rest.argument, all, Binding::Param, &source);
            }
            checker.fns.push(FnCtx {
                ret: declared,
                hint,
                returns: Vec::new(),
                target: None,
                asynchronous,
                written: declared_written.is_some(),
                own,
                recurs: false,
                yields: generator.then(Vec::new),
                fresh: Vec::new(),
                literals: Vec::new(),
                empties: Some(Vec::new()),
                next_typed: declared_written.is_some()
                    || called_wanted
                    || wanted.is_some_and(|ret| ret != Ty::ERROR),
                bare: false,
                returned: false,
                keep,
                uncovered: false,
            });
            // A function with no written return type may say what it
            // keeps of a parameter, as TypeScript 5.5 infers a predicate:
            // one written as a name, of no boolean type, never written. An
            // async function's call gives a promise, a generator's the
            // generator, neither of which narrows.
            let refining = written.is_none() && !asynchronous && predicate;
            let wrote = checker.written_locals.len();
            if refining {
                let names = params.items.iter().enumerate().filter_map(|(at, p)| {
                    let name = match &p.pattern {
                        BindingPattern::BindingIdentifier(id) => id.name.as_str(),
                        _ => return None,
                    };
                    let local = checker.local(name)?;
                    (local.ty != Ty::BOOLEAN).then_some((at, local.name, local.id, local.ty))
                });
                let names: Vec<_> = names.collect();
                checker.refines.push(Refine {
                    depth: checker.fns.len(),
                    params: names,
                    returns: 0,
                    bare: false,
                    guard: None,
                });
            }
            match body {
                Body::Expression(expression) => {
                    checker.own_literal = keep;
                    let given = checker.expr(expression, declared.or(soft));
                    let given = unwrap(checker, given);
                    if refining {
                        checker.refine_return(expression, given);
                    }
                    if let Some(declared) = declared {
                        let said = checker.returns_said();
                        let excess = declared_written.is_some()
                            && (checker.excess(expression, declared, given, &said)
                                || checker.elaborate(expression, declared, given, &said));
                        if !excess {
                            checker.check_return(declared, given, expression.span());
                        }
                    }
                    if kept {
                        let mut fresh = Vec::new();
                        checker.fresh(expression, &mut fresh);
                        checker.returned_fresh = fresh;
                    }
                    inferred = if widen && !keeps_literal(checker, given) {
                        checker.arena.widen(given)
                    } else {
                        given
                    };
                }
                Body::Statements(statements) => {
                    let falls = checker.stmts(statements);
                    falls_through = falls;
                    if falls && let (Some(declared), Some(ret)) = (declared_written, ret) {
                        checker.check_end(declared, ret.type_annotation.span());
                    }
                    let ctx = checker.fns.last().expect("pushed above");
                    if kept {
                        checker.returned_fresh = ctx.fresh.clone();
                    }
                    if !ctx.returns.is_empty() || ctx.recurs {
                        let mut returns = ctx.returns.clone();
                        if falls || ctx.bare {
                            returns.push(Ty::UNDEFINED);
                        }
                        let generating = ctx.yields.is_some();
                        let fresh = ctx.fresh.clone();
                        // Only returns of its own call: it never returns.
                        let all = checker.given(returns, false);
                        inferred = if generating {
                            checker.unit_widened(all, &fresh)
                        } else if widen && !keeps_literal(checker, all) {
                            checker.arena.widen(all)
                        } else {
                            all
                        };
                    }
                    if let Some(ctx) = checker.fns.last()
                        && let Some(yields) = &ctx.yields
                    {
                        let (yields, fresh) = (yields.clone(), ctx.fresh.clone());
                        let yields = checker.given(yields, true);
                        generated = Some(checker.unit_widened(yields, &fresh));
                    }
                }
                Body::None => {}
            }
            if refining {
                let refine = checker.refines.pop().expect("pushed above");
                refined = refine
                    .guard
                    .filter(|_| refine.returns == 1 && !refine.bare && !falls_through)
                    .filter(|(_, local)| !checker.written_locals[wrote..].contains(local))
                    .map(|(guard, _)| guard);
                // What an outer function writes is still to be seen by
                // the one it is refining.
                if checker.refines.is_empty() {
                    checker.written_locals.truncate(wrote);
                }
            }
            checker.fns.pop();
            falls_through || !matches!(body, Body::Statements(_))
        });
        if outermost {
            self.writes = None;
        }
        // What a function whose returns need it returns is `any` to
        // TypeScript, which says so (`cycle`), an async one's too.
        let ret = match (written, generated) {
            (Some(written), _) => written,
            (None, _) if circular => Ty::ERROR,
            (None, Some(yields)) => self.arena.intern(Kind::Generator {
                yields,
                returns: inferred,
                asynchronous,
            }),
            (None, None) if asynchronous => self.arena.intern(Kind::Promise(inferred)),
            (None, None) => inferred,
        };
        let refined = refined.filter(|_| !circular);
        self.arena.function(Sig {
            generics: Box::new([]),
            params: list.into_boxed_slice(),
            rest,
            ret,
            guard: guard.or(refined),
        })
    }

    /// What `yield` gives the generator it is in, and what it is: what
    /// `next` sends back, which nothing types where no return type is
    /// written. `yield*` passes on what it delegates to yields, and is what
    /// that returns. An `async` generator yields what it awaits.
    fn yielded(&mut self, inner: &YieldExpression<'a>, want: Option<Ty>) -> Ty {
        let unused = self.unused_yield.take() == Some(inner.span.start);
        // The innermost generator: one a `match` is lowered to is no
        // generator of its own, and passes on what its arms yield.
        let at = self.fns.iter().rposition(|ctx| ctx.yields.is_some());
        let given = match &inner.argument {
            Some(argument) => {
                let empty = !inner.delegate && self.empty_given(argument, at, true);
                self.one_of(argument, None, Keep::No, empty)
            }
            None => Ty::UNDEFINED,
        };
        let Some(at) = at else {
            return Ty::ERROR;
        };
        // What `next` passes in is `any` where nothing types it, which
        // TypeScript says of a `yield` whose value is read where nothing
        // else is wanted (TS7057). A `yield*` is what it delegates to
        // returns, which `next` has no say in.
        if !unused
            && !inner.delegate
            && !self.fns[at].next_typed
            && want.is_none_or(|want| want == Ty::ERROR)
        {
            let start = inner.span.start;
            self.report(
                Code::TsNoAny,
                "what this `yield` gives is what `next` is passed, which nothing types: write the generator's return type (`Generator<number, void, string>`, say)".to_string(),
                Span::new(start, start + 5),
            );
        }
        let asynchronous = self.fns[at].asynchronous;
        let (yields, is) = if inner.delegate {
            match *self.arena.kind(given) {
                // A generator's `yield*` takes only a generator that is
                // not async; an async one's takes either.
                Kind::Generator {
                    yields,
                    returns,
                    asynchronous: theirs,
                } if asynchronous || !theirs => (yields, returns),
                _ => {
                    if let Some(argument) = &inner.argument {
                        self.no_iterator("`yield*`", given, asynchronous, argument.span());
                    }
                    match self.iterated(given) {
                        Items::Of(items) => (items, Ty::ERROR),
                        Items::Error | Items::Not => (Ty::ERROR, Ty::ERROR),
                    }
                }
            }
        } else {
            let mut fresh = Vec::new();
            let mut literals = Vec::new();
            if let Some(argument) = &inner.argument {
                self.fresh(argument, &mut fresh);
                self.literals(argument, &mut literals);
            }
            self.fns[at].fresh.extend(fresh);
            self.fns[at].literals.extend(literals);
            (given, Ty::ERROR)
        };
        let yields = if asynchronous {
            web::awaited(&mut self.arena, yields)
        } else {
            yields
        };
        if let Some(all) = &mut self.fns[at].yields {
            all.push(yields);
        }
        is
    }

    /// Reads `e`, whose value nothing reads: a `yield` there asks no type
    /// of what `next` passes in. A comma's value is its last expression's,
    /// so that one is dropped with it (`void (f(), yield 1)`).
    pub(super) fn expr_unused(&mut self, e: &Expression<'a>) -> Ty {
        let mut dropped = e.without_parentheses();
        while let Expression::SequenceExpression(sequence) = dropped
            && let Some(last) = sequence.expressions.last()
        {
            dropped = last.without_parentheses();
        }
        if let Expression::YieldExpression(inner) = dropped {
            self.unused_yield = Some(inner.span.start);
        }
        let ty = self.expr(e, None);
        self.unused_yield = None;
        ty
    }

    /// `ty`, widened where it is one literal alone that is written fresh
    /// (`fresh`), as tsc widens what a function returns and a generator
    /// yields: a union of literals is kept, and so is one written `as const`.
    fn unit_widened(&mut self, ty: Ty, fresh: &[Ty]) -> Ty {
        let unit = matches!(
            self.arena.kind(ty),
            Kind::Num(_) | Kind::Str(_) | Kind::Bool(_)
        );
        if unit {
            self.arena.widen_parts(ty, fresh)
        } else {
            ty
        }
    }

    /// What a `return` of `e`, which gives `given`, says of the function
    /// being refined: one returning a boolean that is true only where a
    /// parameter is narrower than declared, and false only where it is
    /// not, says `v is T` of it.
    fn refine_return(&mut self, e: &Expression<'a>, given: Ty) {
        let depth = self.fns.len();
        let Some(refine) = self.refines.last_mut().filter(|r| r.depth == depth) else {
            return;
        };
        refine.returns += 1;
        if refine.returns > 1 || given != Ty::BOOLEAN {
            refine.guard = None;
            return;
        }
        let params = refine.params.clone();
        self.quiet += 1;
        let mut found = None;
        for (at, _, local, declared) in params {
            let key = self.paths.local(local);
            let mark = self.facts.len();
            self.facts(e, true);
            let yes = self.fact(key).unwrap_or(declared);
            self.facts.truncate(mark);
            if yes == declared || yes == Ty::ERROR {
                continue;
            }
            self.push_fact(key, yes);
            self.facts(e, false);
            let no = self.fact(key).unwrap_or(yes);
            self.facts.truncate(mark);
            if no == Ty::NEVER {
                found = Some((
                    Guard {
                        param: at,
                        ty: yes,
                        asserts: false,
                    },
                    local,
                ));
                break;
            }
        }
        self.quiet -= 1;
        if let Some(refine) = self.refines.last_mut() {
            refine.guard = found;
        }
    }

    /// Keeps `span`, a `satisfies` or a cast just read, as a level of the
    /// `satisfies` being read.
    fn level(&mut self, span: Span) {
        if self.level_reads > 0 {
            self.levels.push(span);
        }
    }

    /// The function type a function written where `want` is takes its
    /// parameters and return from: the one function `want` has, or, of
    /// functions whose parameters are the same, one with those parameters
    /// returning what any of them returns (`void` where one does), as tsc
    /// makes a union's signatures one where they agree. None where they
    /// differ: the parameters are then typed by none.
    fn contextual_sig(&mut self, want: Ty) -> Option<Ty> {
        let fns: Vec<Ty> = self
            .arena
            .parts(want)
            .iter()
            .map(|part| self.arena.called(*part))
            .filter(|part| matches!(self.arena.kind(*part), Kind::Function(_)))
            .collect();
        let (&first, rest) = fns.split_first()?;
        if rest.is_empty() {
            return Some(first);
        }
        let Kind::Function(sig) = self.arena.kind(first).clone() else {
            return None;
        };
        let mut rets = vec![sig.ret];
        let mut guard = sig.guard;
        for &other in rest {
            let Kind::Function(other) = self.arena.kind(other) else {
                return None;
            };
            let same = |a: &Param, b: &Param| a.ty == b.ty && a.optional == b.optional;
            if !sig.generics.is_empty()
                || !other.generics.is_empty()
                || other.rest != sig.rest
                || other.params.len() != sig.params.len()
                || !other
                    .params
                    .iter()
                    .zip(&sig.params)
                    .all(|(a, b)| same(a, b))
            {
                return None;
            }
            if other.guard != guard {
                guard = None;
            }
            rets.push(other.ret);
        }
        let ret = if rets.contains(&Ty::VOID) {
            Ty::VOID
        } else {
            self.arena.union(rets)
        };
        Some(self.arena.function(Sig {
            generics: Box::new([]),
            params: sig.params.clone(),
            rest: sig.rest,
            ret,
            guard,
        }))
    }

    fn sig_param(&self, f: Ty, at: usize) -> Option<(Ty, bool)> {
        match self.arena.kind(self.arena.called(f)) {
            Kind::Function(sig) => sig
                .params
                .get(at)
                .map(|p| (p.ty, p.optional))
                .or(sig.rest.map(|rest| (rest, true))),
            _ => None,
        }
    }

    fn sig_ret(&self, f: Ty) -> Ty {
        match self.arena.kind(self.arena.called(f)) {
            Kind::Function(sig) => sig.ret,
            _ => Ty::ERROR,
        }
    }

    /// How an excess property of what a function returns is said.
    fn returns_said(&self) -> Said {
        match self.fns.last().and_then(|ctx| ctx.target.as_ref()) {
            Some((name, _)) => Said::Named(name.clone()),
            None => Said::Returns,
        }
    }

    /// The end of a function that says it returns `declared`, at `span`, is
    /// come to with no `return` (tsc's TS2366, TS2355 and TS2534).
    fn check_end(&mut self, declared: Ty, span: Span) {
        let parts = self.arena.members(declared);
        let ctx = self.fns.last();
        // A `switch` that leaves a case out was told so.
        if ctx.is_some_and(|ctx| ctx.uncovered)
            || declared == Ty::ERROR
            || parts.contains(&Ty::VOID)
            || declared == Ty::UNDEFINED
            // Any `return`, one with no value too, says the end was meant.
            || (parts.contains(&Ty::UNDEFINED) || declared == Ty::UNKNOWN)
                && ctx.is_some_and(|ctx| ctx.returned)
        {
            return;
        }
        let message = if declared == Ty::NEVER {
            "this function returns `never`, and its end is come to: end it with a `throw`".into()
        } else {
            let word = self.word(declared);
            format!(
                "this function returns {word}, and its end is come to with no `return`: return a value there too"
            )
        };
        self.report(Code::TsAssignType, message, span);
    }

    fn check_return(&mut self, declared: Ty, given: Ty, span: Span) {
        if self.takes(declared, given) {
            return;
        }
        let target = self.fns.last().and_then(|ctx| ctx.target.clone());
        let message = match target {
            Some((name, word)) => {
                let given = self.word(given);
                format!("`{name}` is {word}; this gives it {given}")
            }
            None => {
                let refused = self.field_refused(declared, given);
                let (declared_word, given_word) =
                    self.told_apart(declared, self.word(declared), given);
                // Two object types are told apart by the member that
                // differs, as TypeScript's second line says it.
                let member = match refused {
                    Some((field, wanted, Some(found))) => {
                        let (wanted, found) = self.told_apart(wanted, self.word(wanted), found);
                        format!(", whose `{field}` is {found}, not {wanted}")
                    }
                    Some((field, _, None)) => format!(", which has no `{field}`"),
                    None => String::new(),
                };
                format!("this function returns {declared_word}; this gives it {given_word}{member}")
            }
        };
        self.report(Code::TsAssignType, message, span);
    }

    // Names.

    pub(super) fn name(&mut self, id: &IdentifierReference<'a>) -> Ty {
        let name = id.name.as_str();
        if let Some(local) = self.local(name) {
            return match local.binding {
                Binding::Dead | Binding::Type | Binding::Later => Ty::ERROR,
                Binding::IsBound => match self.known(name) {
                    Some(ty) => ty,
                    None => {
                        self.report(
                            Code::TsIsBinding,
                            format!("`{name}` is bound only where the `is` that binds it was true"),
                            id.span,
                        );
                        local.ty
                    }
                },
                _ => self.known(name).unwrap_or(local.ty),
            };
        }
        // A module has no QML scope to have anything of the project's.
        let shadowed = self.module.is_none()
            && (self.c.types.shadows_global(name) || self.c.types.imports_by_name(name));
        match name {
            "undefined" => return Ty::UNDEFINED,
            "NaN" | "Infinity" => return Ty::NUMBER,
            "eval" => return self.forbidden(name, "write the code it would run", id.span),
            "Symbol" if !shadowed => return self.forbidden(name, SYMBOL_RULE, id.span),
            "XMLHttpRequest" if !shadowed => {
                return self.forbidden(name, "use `fetch`", id.span);
            }
            "arguments" => {
                return self.forbidden(
                    name,
                    "write a rest parameter (`...args: number[]`)",
                    id.span,
                );
            }
            _ => {}
        }
        if let Some(ty) = self.worker_name(name, id.span) {
            return ty;
        }
        // Qt's translation functions, which `ljos migrate` writes as
        // `Ljos.Core`'s; a file of the project or the context may still
        // have one.
        if self.qt_tr(name, id.span) && builtins::global(name).is_none() {
            return Ty::ERROR;
        }
        // The globals TYPES.md lists, but where the project's own type or
        // import of the name comes first, as ljos_front resolves it for the
        // program. In a file of Ljós's own API only what the file imports by
        // that name does, and it is told of any other clash
        // (`Code::GlobalShadow`).
        if let Some(global) = builtins::global(name)
            && !shadowed
        {
            return self.arena.intern(Kind::Global(global));
        }
        // DECISION: `fetch` and its classes are the page's, so a name of
        // the file's own, a function `fetch` or a type `Headers`, is that
        // one, as ljos_front resolves it for the program (§4.19).
        let web = super::web::global(name);
        let web_or_untyped = |checker: &mut Self| match web {
            Some(global) => checker.arena.intern(Kind::Global(global)),
            None => checker.not_in_scope(name, id.span),
        };
        // A module has no QML scope: what it does not declare or import is
        // not there.
        if self.module.is_some() {
            return web_or_untyped(self);
        }
        let Some(resolution) = self.c.lookup(name, id.span.start) else {
            // What the program puts in the root context, which only the
            // running program has, as the project declares it.
            if web.is_none()
                && let Some(ty) = self.context_value(name)
            {
                self.context_reads.push(id.span);
                // What a branch knows of it, as of any other name.
                return self.known(name).unwrap_or(ty);
            }
            return web_or_untyped(self);
        };
        if let Some(Target::Global(ljos_front::names::Global::Js)) = resolution.target
            && web.is_some()
        {
            return web_or_untyped(self);
        }
        // A role of a model, or a target's member only the running program
        // knows.
        if resolution.aimed.is_some() || !resolution.roles.is_empty() {
            return Ty::ERROR;
        }
        match resolution.target {
            Some(Target::Id(index)) => {
                let o = self.obj(Obj::Instance(index));
                self.arena.intern(Kind::Object(o))
            }
            Some(Target::Property {
                object,
                name: property,
            }) => {
                let own = self.read_instance(object, &property);
                if own.is_none() && property == DESTROY {
                    return self.forbidden(name, DESTROY_RULE, id.span);
                }
                // What JavaScript gives every object is the scope object's
                // by the bare name too.
                let base = match own {
                    Some(own) => own.ty,
                    None => {
                        builtins::object_member(&mut self.arena, &property).unwrap_or(Ty::ERROR)
                    }
                };
                self.known(name).unwrap_or(base)
            }
            Some(Target::Type(found)) => {
                if self.c.types.is_singleton(&found.kind) {
                    self.object_ty(&found.kind)
                } else {
                    let o = self.of_kind(&found.kind);
                    self.arena.intern(Kind::Type(o))
                }
            }
            // `import type * as M` gives `M.Filter` to types alone.
            Some(Target::Namespace(ljos_front::project::Source::Path(_)))
                if self.type_only_namespace(name) =>
            {
                let fix = format!(
                    "`import type` gives only its types; write `import * as {name}` to read its \
                     values"
                );
                self.untyped(name, &fix, id.span)
            }
            Some(Target::Namespace(ljos_front::project::Source::Path(path)))
                if crate::script::is_module(&path) =>
            {
                let key = self.c.project.front().import_dir(self.c.key, &path);
                match self.module_at(&key) {
                    Some(index) => self.module_value(index),
                    // DECISION: a module that is not there is the
                    // compiler's to say; one being read, reached again
                    // through a cycle, is let by.
                    None => Ty::ERROR,
                }
            }
            Some(Target::Namespace(ljos_front::project::Source::Path(path)))
                if crate::script::module::is_javascript(&path) =>
            {
                let key = self.c.project.front().import_dir(self.c.key, &path);
                self.javascript_value(&key)
            }
            Some(Target::Namespace(_)) => self.arena.intern(Kind::Namespace(name.into())),
            // `import { count } from "./logic.lts"`: what the module
            // exports as `count`, as a guard has narrowed it.
            Some(Target::Imported {
                specifier,
                name: imported,
            }) => {
                let base = self.imported_value(&specifier, &imported, id.span);
                self.known(name).unwrap_or(base)
            }
            Some(Target::Global(ljos_front::names::Global::Core)) => self.core_global(name),
            _ => Ty::ERROR,
        }
    }

    /// `plural`, `select` or `selectOrdinal` of `Ljos.Core`: its forms are
    /// an ICU message's, keyed by number (`0:`) as well as by word, which
    /// no object type has. The compiler holds how they are written
    /// (`i18n-literal`, `i18n-other`); each value is checked here.
    fn choice(&mut self, call: &CallExpression<'a>) -> Option<Ty> {
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        let name = id.name.as_str();
        if !matches!(name, "plural" | "select" | "selectOrdinal")
            || self.module.is_some()
            || self.local(name).is_some()
        {
            return None;
        }
        let resolution = self.c.lookup(name, id.span.start)?;
        if !matches!(
            resolution.target,
            Some(Target::Global(ljos_front::names::Global::Core))
        ) || !resolution.roles.is_empty()
        {
            return None;
        }
        for (index, argument) in call.arguments.iter().enumerate() {
            match argument
                .as_expression()
                .map(Expression::without_parentheses)
            {
                Some(Expression::ObjectExpression(forms)) if index == 1 => {
                    for form in members(forms) {
                        self.member_given(form.given, None);
                    }
                }
                Some(expression) => {
                    self.expr(expression, None);
                }
                None => {}
            }
        }
        Some(Ty::STRING)
    }

    /// What `Ljos.Core` gives a file that imports it, by name
    /// (docs/DIALECT.md §4.3).
    fn core_global(&mut self, name: &str) -> Ty {
        let numbers = |names: &[&str]| -> Vec<Param> {
            names
                .iter()
                .map(|name| Param {
                    name: (*name).into(),
                    ty: Ty::NUMBER,
                    optional: false,
                    written: None,
                })
                .collect()
        };
        let made = |checker: &mut Self, params: Vec<Param>, ret: Ty| {
            checker.arena.function(Sig {
                generics: Box::new([]),
                params: params.into_boxed_slice(),
                rest: None,
                ret,
                guard: None,
            })
        };
        let value = |checker: &mut Self, ty: &str| {
            let oracle = checker.c.types.oracle;
            // The vectors and `quaternion` are QtQuick's value types.
            match oracle
                .module_type("QtQml", ty)
                .or_else(|| oracle.module_type("QtQuick", ty))
            {
                Some(ty) => checker.object_ty(&ljos_front::types::Kind::Builtin(ty)),
                None => Ty::ERROR,
            }
        };
        let colour = |checker: &mut Self, names: &[&str]| {
            let mut params = numbers(names);
            params.push(Param {
                name: "a".into(),
                ty: Ty::NUMBER,
                optional: true,
                written: None,
            });
            made(checker, params, Ty::COLOR)
        };
        match name {
            "later" => self.arena.function(Sig {
                generics: Box::new([]),
                params: Box::new([Param {
                    name: "f".into(),
                    ty: Ty::UNKNOWN,
                    optional: false,
                    written: None,
                }]),
                rest: Some(Ty::UNKNOWN),
                ret: Ty::VOID,
                guard: None,
            }),
            "point" | "vector2d" => {
                let ret = value(self, name);
                made(self, numbers(&["x", "y"]), ret)
            }
            "size" => {
                let ret = value(self, name);
                made(self, numbers(&["width", "height"]), ret)
            }
            "rect" => {
                let ret = value(self, name);
                made(self, numbers(&["x", "y", "width", "height"]), ret)
            }
            "vector3d" => {
                let ret = value(self, name);
                made(self, numbers(&["x", "y", "z"]), ret)
            }
            "vector4d" => {
                let ret = value(self, name);
                made(self, numbers(&["x", "y", "z", "w"]), ret)
            }
            "quaternion" => {
                let ret = value(self, name);
                made(self, numbers(&["scalar", "x", "y", "z"]), ret)
            }
            // The message macros: what a message is written with is the
            // compiler's to hold (`i18n-literal`, `i18n-other`).
            "t" | "plural" | "select" | "selectOrdinal" | "msg" => self.arena.function(Sig {
                generics: Box::new([]),
                params: Box::new([]),
                rest: Some(Ty::UNKNOWN),
                ret: if name == "msg" {
                    Ty::UNKNOWN
                } else {
                    Ty::STRING
                },
                guard: None,
            }),
            "rgba" => colour(self, &["r", "g", "b"]),
            "hsla" => colour(self, &["h", "s", "l"]),
            "hsva" => colour(self, &["h", "s", "v"]),
            "url" => made(
                self,
                vec![Param {
                    name: "url".into(),
                    ty: Ty::STRING,
                    optional: false,
                    written: None,
                }],
                Ty::STRING,
            ),
            "App" => self.app(),
            // docs/DIALECT.md §4.3.1: what was `Qt`'s.
            // DECISION: a binding goes to a property of any type, as
            // `Qt.binding`'s does; what it gives is not checked yet.
            "bind" => {
                let f = self.arena.function(Sig {
                    generics: Box::new([]),
                    params: Box::new([]),
                    rest: None,
                    ret: Ty::UNKNOWN,
                    guard: None,
                });
                made(
                    self,
                    vec![Param {
                        name: "f".into(),
                        ty: f,
                        optional: false,
                        written: None,
                    }],
                    Ty::ERROR,
                )
            }
            // Sixteen numbers, an array of them, or none for the identity.
            "matrix4x4" => {
                let ret = value(self, name);
                self.arena.function(Sig {
                    generics: Box::new([]),
                    params: Box::new([]),
                    rest: Some(Ty::UNKNOWN),
                    ret,
                    guard: None,
                })
            }
            "Color" => {
                let named = self.arena.or(Ty::STRING, Ty::COLOR);
                let of = made(
                    self,
                    vec![Param {
                        name: "color".into(),
                        ty: named,
                        optional: false,
                        written: None,
                    }],
                    Ty::COLOR,
                );
                self.arena.intern(Kind::Record(Box::new([Field {
                    name: "of".into(),
                    ty: of,
                    optional: false,
                    readonly: true,
                    symbol: false,
                    numeric: false,
                }])))
            }
            _ => Ty::ERROR,
        }
    }

    /// `App`: the application, with what was on `Qt` about it.
    fn app(&mut self) -> Ty {
        let field = |name: &str, ty: Ty, readonly: bool| Field {
            name: name.into(),
            ty,
            optional: false,
            readonly,
            symbol: false,
            numeric: false,
        };
        let sig = |checker: &mut Self, params: Vec<Param>, ret: Ty| {
            checker.arena.function(Sig {
                generics: Box::new([]),
                params: params.into_boxed_slice(),
                rest: None,
                ret,
                guard: None,
            })
        };
        let param = |name: &str, ty: Ty, optional: bool| Param {
            name: name.into(),
            ty,
            optional,
            written: None,
        };
        let platform = self.arena.intern(Kind::Record(Box::new([
            field("os", Ty::STRING, true),
            field("pluginName", Ty::STRING, true),
        ])));
        let open = sig(self, vec![param("url", Ty::STRING, false)], Ty::BOOLEAN);
        let quit = sig(self, Vec::new(), Ty::VOID);
        let exit = sig(self, vec![param("code", Ty::NUMBER, true)], Ty::VOID);
        let arguments = self.arena.array(Ty::STRING, true);
        let hints = self.hints();
        // DECISION: the input method, the screens and the application's
        // font are Qt's objects with no type in the oracle yet: what is
        // read off them is not checked.
        self.arena.intern(Kind::Record(Box::new([
            field("arguments", arguments, true),
            field("displayName", Ty::STRING, false),
            field("domain", Ty::STRING, false),
            field("exit", exit, true),
            field("font", Ty::ERROR, true),
            field("hints", hints, true),
            field("inputMethod", Ty::ERROR, true),
            field("language", Ty::STRING, false),
            field("layoutDirection", Ty::NUMBER, true),
            field("name", Ty::STRING, false),
            field("openUrlExternally", open, true),
            field("organization", Ty::STRING, false),
            field("platform", platform, true),
            field("quit", quit, true),
            field("quitting", Ty::ERROR, true),
            field("screens", Ty::ERROR, true),
            field("state", Ty::NUMBER, true),
            field("supportsMultipleWindows", Ty::BOOLEAN, true),
            field("version", Ty::STRING, false),
        ])))
    }

    /// `App.hints`: the engine's `StyleHints` (crates/ljos_quick/src/
    /// system_prefs.rs), member by member, with the preferences of its
    /// `accessibility` as the enums of `Ljos.Ui` they are, so
    /// `motionPreference === MotionPreference.Reduced` is checked. Every
    /// member but `accessibility` notifies, so each has its `…Changed`
    /// signal, left unchecked as `App.quitting` is.
    fn hints(&mut self) -> Ty {
        let field = |name: &str, ty: Ty, readonly: bool| Field {
            name: name.into(),
            ty,
            optional: false,
            readonly,
            symbol: false,
            numeric: false,
        };
        let contrast = self.ljos_ui_enum("ContrastPreference");
        let motion = self.ljos_ui_enum("MotionPreference");
        let scheme = self.ljos_ui_enum("ColorScheme");
        let trigger = self.ljos_ui_enum("ContextMenuTrigger");
        let tab_focus = self.ljos_ui_enum("TabFocusBehavior");
        let notifying = |fields: Vec<Field>| -> Box<[Field]> {
            let signals: Vec<Field> = fields
                .iter()
                .filter(|f| !f.named("accessibility"))
                .map(|f| field(&format!("{}Changed", f.name), Ty::ERROR, true))
                .collect();
            fields.into_iter().chain(signals).collect()
        };
        let accessibility = self.arena.intern(Kind::Record(notifying(vec![
            field("contrastPreference", contrast, true),
            field("differentiateWithoutColor", Ty::BOOLEAN, true),
            field("fontScale", Ty::NUMBER, true),
            field("motionPreference", motion, true),
            field("reducedTransparency", Ty::BOOLEAN, true),
            field("screenReaderActive", Ty::BOOLEAN, true),
            field("showBorders", Ty::BOOLEAN, true),
        ])));
        let number = |name: &str| field(name, Ty::NUMBER, true);
        let boolean = |name: &str| field(name, Ty::BOOLEAN, true);
        self.arena.intern(Kind::Record(notifying(vec![
            // Ours: the user's accent, invalid while the system names none.
            field("accentColor", Ty::COLOR, true),
            field("accessibility", accessibility, true),
            field("colorScheme", scheme, false),
            field("contextMenuTrigger", trigger, false),
            number("cursorFlashTime"),
            number("fontSmoothingGamma"),
            // DECISION: a number, 0 Clear and 1 Tinted, as `Materials.glassLook`
            // is: Ljos.Ui gets no enum for the nearer end of a slider.
            number("glassLook"),
            // Ours: the slider itself, from 0 (Clear) to 1 (Tinted).
            number("glassTint"),
            number("keyboardAutoRepeatRate"),
            number("keyboardAutoRepeatRateF"),
            number("keyboardInputInterval"),
            boolean("liquidGlass"),
            boolean("menuSelectionWraps"),
            number("mouseDoubleClickDistance"),
            number("mouseDoubleClickInterval"),
            number("mousePressAndHoldInterval"),
            field("mouseQuickSelectionThreshold", Ty::NUMBER, false),
            field("passwordMaskCharacter", Ty::STRING, true),
            number("passwordMaskDelay"),
            boolean("setFocusOnTouchRelease"),
            boolean("showIsFullScreen"),
            boolean("showIsMaximized"),
            field("showShortcutsInContextMenus", Ty::BOOLEAN, false),
            // Ours: 24, 28 or 32, the user's sidebar icon size.
            number("sidebarRowHeight"),
            boolean("singleClickActivation"),
            number("startDragDistance"),
            number("startDragTime"),
            number("startDragVelocity"),
            field("tabFocusBehavior", tab_focus, true),
            number("touchDoubleTapDistance"),
            field("useHoverEffects", Ty::BOOLEAN, false),
            boolean("useRtlExtensions"),
            number("wheelScrollLines"),
        ])))
    }

    /// The enum of `Ljos.Ui` named `name` (docs/DIALECT.md §4.3.1), or a
    /// number where the types at hand have no `Ljos.Ui`.
    fn ljos_ui_enum(&mut self, name: &str) -> Ty {
        match self.c.types.oracle.module_type("Ljos.Ui", name) {
            Some(ty) => {
                let object = self.obj(Obj::Native(ty));
                self.arena.intern(Kind::Enum {
                    object,
                    name: name.into(),
                })
            }
            None => Ty::NUMBER,
        }
    }

    /// What a type of Ljos.Core or Ljos.Ui has of what was `Qt`'s
    /// (docs/DIALECT.md §4.3.1): `Locale.current`, `Locale.named(n)`,
    /// `Font.of(o)`, `Font.families()`, `Component.load(address)`,
    /// `Component.createFromText(text, parent, place)`; and the time:
    /// `Clock.now(r)`, `Instant.of(ms)`, `Instant.parseIso(text)`,
    /// `Instant.parseRfc2822(text)`.
    pub(super) fn type_static(&mut self, kind: &QKind<O::Type>, name: &str) -> Option<Ty> {
        let QKind::Builtin(ty) = kind else {
            return None;
        };
        let oracle = self.c.types.oracle;
        if !crate::compile::statics::has_static(oracle, kind, name) {
            return None;
        }
        let is = |uri: &str, type_name: &str| oracle.module_type(uri, type_name) == Some(*ty);
        let param = |name: &str, ty: Ty| Param {
            name: name.into(),
            ty,
            optional: false,
            written: None,
        };
        if is("QtQml", "Locale") {
            return match name {
                "current" => Some(self.locale()),
                "named" => {
                    let ret = self.locale();
                    Some(self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([param("name", Ty::STRING)]),
                        rest: None,
                        ret,
                        guard: None,
                    }))
                }
                _ => None,
            };
        }
        if is("QtQuick", "Font") {
            return match name {
                "of" => {
                    let ret = match oracle.module_type("QtQuick", "font") {
                        Some(font) => self.object_ty(&QKind::Builtin(font)),
                        None => Ty::ERROR,
                    };
                    Some(self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([param("font", Ty::UNKNOWN)]),
                        rest: None,
                        ret,
                        guard: None,
                    }))
                }
                "families" => {
                    let ret = self.arena.array(Ty::STRING, true);
                    Some(self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([]),
                        rest: None,
                        ret,
                        guard: None,
                    }))
                }
                _ => None,
            };
        }
        if is("Ljos.Core", "Clock") {
            return match name {
                "now" => {
                    let ret = self.instant();
                    Some(self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([param("resolution", Ty::NUMBER)]),
                        rest: None,
                        ret,
                        guard: None,
                    }))
                }
                _ => None,
            };
        }
        if is("Ljos.Core", "Instant") {
            let (param, ret) = match name {
                "of" => (param("ms", Ty::NUMBER), self.instant()),
                "parseIso" | "parseRfc2822" => {
                    let instant = self.instant();
                    (
                        param("text", Ty::STRING),
                        self.arena.or(instant, Ty::UNDEFINED),
                    )
                }
                _ => return None,
            };
            return Some(self.arena.function(Sig {
                generics: Box::new([]),
                params: Box::new([param]),
                rest: None,
                ret,
                guard: None,
            }));
        }
        // Each reads a relative address from the file whose script asks, as
        // `Qt.createComponent` and `Qt.createQmlObject` do.
        if is("QtQml", "Component") {
            let object = match oracle.module_type("QtQml", "QtObject") {
                Some(object) => self.object_ty(&QKind::Builtin(object)),
                None => Ty::OBJECT,
            };
            let (params, made) = match name {
                "load" => (
                    vec![param("address", Ty::STRING)],
                    self.object_ty(&QKind::Builtin(*ty)),
                ),
                "createFromText" => (
                    vec![
                        param("text", Ty::STRING),
                        param("parent", object),
                        // Optional as a written `place?: string` is, so one
                        // can be passed on.
                        Param {
                            optional: true,
                            ..param("place", self.arena.or(Ty::STRING, Ty::UNDEFINED))
                        },
                    ],
                    object,
                ),
                _ => return None,
            };
            // An empty address or text makes `null`, as Qt's do, so that a
            // lowered file compares as it did; typed as what is made, as
            // `createObject` is.
            return Some(self.arena.function(Sig {
                generics: Box::new([]),
                params: params.into_boxed_slice(),
                rest: None,
                ret: made,
                guard: None,
            }));
        }
        None
    }

    /// An instant, as `Clock.now(r)` and `Instant.parseIso(text)` give it:
    /// UTC milliseconds with methods (clock_global.rs in ljos_engine).
    fn instant(&mut self) -> Ty {
        let field = |name: &str, ty: Ty| Field {
            name: name.into(),
            ty,
            optional: false,
            readonly: true,
            symbol: false,
            numeric: false,
        };
        let sig = |checker: &mut Self, params: Vec<Param>, ret: Ty| {
            checker.arena.function(Sig {
                generics: Box::new([]),
                params: params.into_boxed_slice(),
                rest: None,
                ret,
                guard: None,
            })
        };
        let duration = self.arena.intern(Kind::Record(Box::new([
            field("days", Ty::NUMBER),
            field("hours", Ty::NUMBER),
            field("minutes", Ty::NUMBER),
            field("ms", Ty::NUMBER),
            field("seconds", Ty::NUMBER),
        ])));
        let local = self.arena.intern(Kind::Record(Box::new([
            field("day", Ty::NUMBER),
            field("dayOfWeek", Ty::NUMBER),
            field("hours", Ty::NUMBER),
            field("minutes", Ty::NUMBER),
            field("month", Ty::NUMBER),
            field("seconds", Ty::NUMBER),
            field("year", Ty::NUMBER),
        ])));
        // Another instant, or its milliseconds.
        let since = sig(
            self,
            vec![Param {
                name: "other".into(),
                ty: Ty::UNKNOWN,
                optional: false,
                written: None,
            }],
            duration,
        );
        let number = sig(self, Vec::new(), Ty::NUMBER);
        let text = sig(self, Vec::new(), Ty::STRING);
        self.arena.intern(Kind::Record(Box::new([
            field("local", local),
            field("ms", Ty::NUMBER),
            field("since", since),
            field("toJSON", text),
            field("toString", text),
            field("valueOf", number),
        ])))
    }

    /// A locale, as `Locale.current` and `Locale.named(n)` give it.
    pub(super) fn locale(&mut self) -> Ty {
        let field = |name: &str, ty: Ty| Field {
            name: name.into(),
            ty,
            optional: false,
            readonly: true,
            symbol: false,
            numeric: false,
        };
        let param = |name: &str, ty: Ty, optional: bool| Param {
            name: name.into(),
            ty,
            optional,
            written: None,
        };
        // An optional parameter takes `undefined`, as a written
        // `precision?: number` does, so a later one can be given.
        let sig = |checker: &mut Self, params: Vec<Param>, ret: Ty| {
            let params: Vec<Param> = params
                .into_iter()
                .map(|p| match p.optional {
                    true => Param {
                        ty: checker.arena.or(p.ty, Ty::UNDEFINED),
                        ..p
                    },
                    false => p,
                })
                .collect();
            checker.arena.function(Sig {
                generics: Box::new([]),
                params: params.into_boxed_slice(),
                rest: None,
                ret,
                guard: None,
            })
        };
        // A format string, or a Locale.FormatType.
        let format = self.arena.or(Ty::STRING, Ty::NUMBER);
        let date = sig(
            self,
            vec![
                param("date", Ty::UNKNOWN, false),
                param("format", format, true),
            ],
            Ty::STRING,
        );
        let named = sig(
            self,
            vec![
                param("index", Ty::NUMBER, false),
                param("format", Ty::NUMBER, true),
            ],
            Ty::STRING,
        );
        let pattern = sig(self, vec![param("format", Ty::NUMBER, true)], Ty::STRING);
        let data_size = sig(
            self,
            vec![
                param("bytes", Ty::NUMBER, false),
                param("precision", Ty::NUMBER, true),
                param("format", Ty::NUMBER, true),
            ],
            Ty::STRING,
        );
        // A number in the locale's digits, a boolean as 1 or 0, or a date
        // in one of its formats or a format string; with nothing given, the
        // locale's own text. Anything else, a string, the runtime throws
        // for. A date is an object: Ljós's API has no type of its own for
        // one (TYPES.md).
        let value = self.arena.union(vec![Ty::NUMBER, Ty::BOOLEAN, Ty::OBJECT]);
        let text = sig(
            self,
            vec![
                param("value", value, true),
                param("format", format, true),
                param("precision", Ty::NUMBER, true),
            ],
            Ty::STRING,
        );
        let strings = self.arena.array(Ty::STRING, true);
        let numbers = self.arena.array(Ty::NUMBER, true);
        self.arena.intern(Kind::Record(Box::new([
            field("amText", Ty::STRING),
            field("dateFormat", pattern),
            field("dateTimeFormat", pattern),
            field("dayName", named),
            field("decimalPoint", Ty::STRING),
            field("exponential", Ty::STRING),
            field("firstDayOfWeek", Ty::NUMBER),
            field("formatDate", date),
            field("formatDateTime", date),
            field("formatTime", date),
            field("formattedDataSize", data_size),
            field("groupSeparator", Ty::STRING),
            field("measurementSystem", Ty::NUMBER),
            field("monthName", named),
            field("name", Ty::STRING),
            field("negativeSign", Ty::STRING),
            field("percent", Ty::STRING),
            field("pmText", Ty::STRING),
            field("positiveSign", Ty::STRING),
            field("standaloneDayName", named),
            field("standaloneMonthName", named),
            field("textDirection", Ty::NUMBER),
            field("timeFormat", pattern),
            field("toString", text),
            field("uiLanguages", strings),
            field("weekDays", numbers),
            field("zeroDigit", Ty::STRING),
        ])))
    }

    /// What a colour has of its own: its channels, and the methods that
    /// make another colour from it.
    fn color_member(&mut self, name: &str) -> Option<Ty> {
        let colour_of = |checker: &mut Self, param: &str, ty: Ty, optional: bool| {
            checker.arena.function(Sig {
                generics: Box::new([]),
                params: Box::new([Param {
                    name: param.into(),
                    ty,
                    optional,
                    written: None,
                }]),
                rest: None,
                ret: Ty::COLOR,
                guard: None,
            })
        };
        Some(match name {
            "r" | "g" | "b" | "a" | "hsvHue" | "hsvSaturation" | "hsvValue" | "hslHue"
            | "hslSaturation" | "hslLightness" => Ty::NUMBER,
            "valid" => Ty::BOOLEAN,
            "darker" | "lighter" => colour_of(self, "factor", Ty::NUMBER, true),
            "alpha" => colour_of(self, "alpha", Ty::NUMBER, false),
            "tint" => colour_of(self, "tint", Ty::COLOR, false),
            "equals" => {
                let other = self.arena.or(Ty::STRING, Ty::COLOR);
                self.arena.function(Sig {
                    generics: Box::new([]),
                    params: Box::new([Param {
                        name: "other".into(),
                        ty: other,
                        optional: false,
                        written: None,
                    }]),
                    rest: None,
                    ret: Ty::BOOLEAN,
                    guard: None,
                })
            }
            _ => return None,
        })
    }

    // Members.

    /// What `name` is on a value of type `receiver`.
    pub(super) fn member(&mut self, receiver: Ty, name: &str) -> Ty {
        let parts = self.arena.members(receiver);
        let mut found = Vec::with_capacity(parts.len());
        for part in parts {
            // DECISION: reading a member of what may be undefined is not
            // yet reported: its other parts give the type.
            if part == Ty::UNDEFINED || part == Ty::VOID || part == Ty::NEVER {
                continue;
            }
            found.push(self.member_one(part, name).unwrap_or(Ty::ERROR));
        }
        if found.is_empty() {
            return Ty::ERROR;
        }
        self.arena.union(found)
    }

    /// `member`, where the member is written: one the value does not have
    /// has no type. Where the compiler reports it too, its report is kept.
    /// `object` is the receiver as written, to name it in a fix, and `named`
    /// where the name is.
    fn member_at(
        &mut self,
        receiver: Ty,
        (name, named): (&str, Span),
        object: &Expression<'a>,
    ) -> Ty {
        if self.refuse_member(receiver, name, named) {
            return Ty::ERROR;
        }
        if self.arena.is_never(receiver) {
            return self.member_of_never(name, named, object.span());
        }
        self.member_named(receiver, name, named, Some(object))
    }

    /// The member `name`, written at `at`, of the `never` written at
    /// `object`, which has none (tsc's TS2339). What a `match` or an `is`
    /// reads to tell a value by is let by, as nobody wrote it: the name is
    /// the pattern's, but the `.` before it is not.
    fn member_of_never(&mut self, name: &str, at: Span, object: Span) -> Ty {
        if self.desugared(at.start) || self.desugared(object.start) || self.desugared(object.end) {
            return Ty::ERROR;
        }
        let fix = format!("`{}` is never: no value is of its type", self.text(object));
        self.untyped(name, &fix, at)
    }

    /// The member `name`, written at `at`, of a value of type `receiver`,
    /// which `object` is where it is written, and a pattern takes apart where
    /// it is not.
    pub(super) fn member_named(
        &mut self,
        receiver: Ty,
        name: &str,
        at: Span,
        object: Option<&Expression<'a>>,
    ) -> Ty {
        let parts = self.arena.members(receiver);
        for &part in &parts {
            if let Some((elem, true)) = self.arena.elem_of(part)
                && builtins::ARRAY_WRITE.contains(&name)
            {
                let word = self.word(part);
                self.report(
                    Code::TsReadonly,
                    format!("`{name}` changes the array, and it is {word}: build a new one"),
                    at,
                );
                let mutable = self.arena.array(elem, false);
                return self.member(mutable, name);
            }
        }
        if self.refuse_lacking(receiver, (name, at), object) {
            return Ty::ERROR;
        }
        self.member(receiver, name)
    }

    /// Whether a value of type `receiver`, written as `object`, is not
    /// known to have the member `name`, written at `at`, which is
    /// reported: reading one and writing one ask here.
    fn refuse_lacking(
        &mut self,
        receiver: Ty,
        (name, at): (&str, Span),
        object: Option<&Expression<'a>>,
    ) -> bool {
        if self.script_member(receiver, name, at) {
            return true;
        }
        let parts = self.arena.members(receiver);
        for &part in &parts {
            if let Some(index) = self.module_of(part)
                && self.exported(index, name).0.is_none()
            {
                self.not_exported(index, name, Space::Value, at);
                return true;
            }
        }
        for part in parts {
            let checked = !matches!(
                self.arena.kind(part),
                Kind::Error | Kind::Never | Kind::Undefined | Kind::Void | Kind::Global(Global::Qt)
            );
            if checked && self.member_one(part, name).is_none() {
                let Some(object) = object else {
                    let fix = self.lacks(part);
                    self.untyped(name, &fix, at);
                    return true;
                };
                let of = self.text(object.span());
                // What is not known to have the member is narrowed, as
                // TypeScript narrows it: the fix names how. Only a path
                // keeps what it is narrowed to; a call gives a new value
                // each time.
                let fix = match self.arena.kind(part) {
                    Kind::Unknown | Kind::NonNullish if self.root_local(object).is_none() => {
                        format!(
                            "`{of}` is unknown: keep it in a `const` and narrow that, or decode it with a type guard"
                        )
                    }
                    Kind::Unknown | Kind::NonNullish => format!(
                        "`{of}` is unknown: narrow it first (`typeof {of} === \"object\" && {of} !== null && \"{name}\" in {of}`), or decode it with a type guard"
                    ),
                    Kind::NonPrimitive => format!(
                        "`{of}` is an object not known to have it: check `\"{name}\" in {of}` first"
                    ),
                    Kind::Null => format!("`{of}` may be null: compare it with `null` first"),
                    _ => self.lacks(part),
                };
                // What is unknown or may be null is said at the value read,
                // as tsc says it; a member it has not is said at its name.
                let at = match self.arena.kind(part) {
                    Kind::Unknown | Kind::NonNullish | Kind::Null => object.span(),
                    _ => at,
                };
                self.untyped(name, &fix, at);
                return true;
            }
        }
        false
    }

    /// What is said of a name `part` does not have. An enum has keys, not
    /// members.
    fn lacks(&self, part: Ty) -> String {
        let what = match self.arena.kind(part) {
            Kind::EnumNs { .. } => "key",
            _ => "member",
        };
        format!("{} has no {what} of that name", self.word(part))
    }

    /// Whether `receiver` is a JavaScript file with no declarations, so
    /// that `name` read of it, however it is read (`.name`, `["name"]`,
    /// `const { name } =`), is `any` to TypeScript: reported, as
    /// `ts-boundary`, at `span`.
    pub(super) fn script_member(&mut self, receiver: Ty, name: &str, span: Span) -> bool {
        let script = self.arena.members(receiver).into_iter().find_map(|part| {
            if let Kind::Script(key) = self.arena.kind(part) {
                Some(key.clone())
            } else {
                None
            }
        });
        let Some(key) = script else {
            return false;
        };
        self.boundary(&key, name, span);
        true
    }

    /// `script_member` for `object[index]`: the name is the string
    /// written, or else the index as written.
    fn script_index(&mut self, object: Ty, index: &Expression<'a>) -> bool {
        let name = match index {
            Expression::StringLiteral(s) => s.value.exact().into_owned(),
            other => format!("[{}]", self.text(other.span())),
        };
        self.script_member(object, &name, index.span())
    }

    /// The names `object[index]` reads where `object` is what the name of a
    /// type or of an import stands for and `index` is known to the letter
    /// (`ListView["Contain"]`, and `ListView[name]` of a `const`): each is
    /// read, and refused, as `ListView.Contain` is.
    fn type_keys(&self, object: Ty, index: Ty) -> Option<Vec<Box<str>>> {
        let named = |part: &Ty| match *self.arena.kind(*part) {
            Kind::Type(_) | Kind::Namespace(_) | Kind::EnumNs { .. } => true,
            Kind::Object(o) => self
                .kind_of(o)
                .is_some_and(|kind| self.c.types.is_singleton(&kind)),
            _ => false,
        };
        let keys = self.key_names(index);
        (keys.only && self.arena.parts(object).iter().all(named)).then_some(keys.names)
    }

    /// `card.DragSource`: the object the type `name` attaches to an object
    /// read off it, as QML reads one.
    fn attached_off(&mut self, name: &str) -> Option<Ty> {
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let types = self.c.types;
        let found = types.find(&[name])?;
        let attached = types
            .base(&found.kind)
            .and_then(|base| types.oracle.attached(base))?;
        Some(self.object_ty(&QKind::Builtin(attached)))
    }

    /// `Easing.OutCubic`: a singleton's name is its one object, and QML
    /// reads the keys of the enums its type declares through that name as
    /// through a type's. Beside Qt's table `Easing` is a singleton; without
    /// it, it is a type that is not, so a key looked for on the type alone
    /// was found on one table and not the other.
    fn singleton_key(&mut self, o: u32, name: &str) -> Option<Ty> {
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let kind = self.kind_of(o)?;
        if !self.c.types.is_singleton(&kind) {
            return None;
        }
        self.type_member(o, name)
    }

    /// What `name` is on one part of a receiver. A built-in method is the
    /// function it is as a value (`builtins::value_sig`), so that wherever
    /// it goes (a field, an argument, a return, a union) it is compared as
    /// any function is; a call of it is typed by what it is
    /// (`called_method`).
    fn member_one(&mut self, part: Ty, name: &str) -> Option<Ty> {
        let found = self.member_of(part, name)?;
        Some(self.method_value(found))
    }

    /// `own_of`, a built-in method as the function it is as a value.
    pub(super) fn own_value(&mut self, part: Ty, name: &str) -> Option<Ty> {
        let found = self.own_of(part, name)?;
        Some(self.method_value(found))
    }

    /// `found`, where it is a built-in method, as the function it is as a
    /// value.
    fn method_value(&mut self, found: Ty) -> Ty {
        let Kind::Method(receiver, method) = *self.arena.kind(found) else {
            return found;
        };
        let sig = builtins::value_sig(&mut self.arena, receiver, method);
        sig.map_or(found, |sig| self.arena.function(sig))
    }

    /// The built-in method `object.name` is, where a call of it is typed
    /// by the checker (`builtins::typed_at_call`) rather than by the
    /// function it is as a value (`member_one`), which says less of what
    /// it gives. `member` is what `object.name` was read as: one a fact
    /// or an error stands for is kept.
    fn called_method(&mut self, object: Ty, name: &str, member: Ty) -> Option<Ty> {
        if !matches!(self.arena.kind(member), Kind::Function(_)) {
            return None;
        }
        let parts: Vec<Ty> = self
            .arena
            .members(object)
            .into_iter()
            .filter(|part| !matches!(*part, Ty::UNDEFINED | Ty::VOID | Ty::NEVER))
            .collect();
        let [part] = parts[..] else {
            return None;
        };
        let found = self.member_of(part, name)?;
        matches!(self.arena.kind(found), Kind::Method(_, method) if builtins::typed_at_call(*method))
            .then_some(found)
    }

    /// What `name` is on `part`, a built-in method as itself: what `part`
    /// declares, else what `Function` and `Object` give it, else what an
    /// index signature does, in tsc's order.
    fn member_of(&mut self, part: Ty, name: &str) -> Option<Ty> {
        self.own_of(part, name)
            .or_else(|| self.given_of(part, name))
            .or_else(|| self.indexed_of(part, name))
    }

    /// What an index signature of `part` gives for `name`, which may be
    /// missing.
    fn indexed_of(&mut self, part: Ty, name: &str) -> Option<Ty> {
        let joint = self.arena.object_part(part).unwrap_or(part);
        let index = self.index_read(joint, name)?;
        Some(self.arena.or(index.value, Ty::UNDEFINED))
    }

    /// What `name` is on `part` where it does not declare it: the member
    /// of TypeScript's `Function` a function has, or of its `Object` that
    /// every value has but `null` and `undefined`. None of what is not
    /// known to be such a value, or is no value.
    fn given_of(&mut self, part: Ty, name: &str) -> Option<Ty> {
        match self.arena.kind(part) {
            Kind::Error
            | Kind::Unknown
            | Kind::Never
            | Kind::Undefined
            | Kind::Void
            | Kind::Null
            | Kind::Object(_)
            | Kind::Type(_)
            | Kind::Namespace(_)
            | Kind::Module(_)
            | Kind::Script(_)
            | Kind::EnumNs { .. }
            | Kind::Mapped { .. }
            | Kind::Global(Global::Qt) => return None,
            Kind::Param { constraint, .. } => {
                let constraint = *constraint;
                let mut found = Vec::new();
                for part in self.arena.members(constraint) {
                    found.push(self.member_one(part, name)?);
                }
                return Some(self.arena.union(found));
            }
            &Kind::NoInfer(param) => return self.given_of(param, name),
            Kind::Meet(parts) => {
                let parts = parts.clone();
                let mut found = Vec::new();
                for part in parts {
                    found.extend(self.given_of(part, name));
                }
                return self.meet(&found);
            }
            Kind::Function(_) | Kind::Method(..) => {
                if let Some(member) = builtins::function_member(&mut self.arena, name) {
                    return Some(member);
                }
                // DECISION: what TypeScript's library gives a function and
                // the checker has no type for (`call`, `bind`) is let by.
                if builtins::FUNCTION_UNTYPED.contains(&name) {
                    return Some(Ty::ERROR);
                }
            }
            Kind::Array { .. } | Kind::Tuple(_) if name == "toLocaleString" => {
                return Some(builtins::array_to_locale(&mut self.arena));
            }
            _ => {}
        }
        // DECISION: `constructor` is let by, as its `Function` gives `any`.
        self.arena.object_given(name).or_else(|| {
            builtins::OBJECT_UNTYPED
                .contains(&name)
                .then_some(Ty::ERROR)
        })
    }

    /// What `part` declares `name` to be, index signatures aside.
    fn own_of(&mut self, part: Ty, name: &str) -> Option<Ty> {
        use builtins::Primitive as P;
        // Before the type is copied: a table may have thousands of members,
        // and each may be read.
        if self.arena.kind(part).shape().is_some() {
            let field = self.arena.field(part, name, false)?;
            let (ty, optional) = (field.ty, field.optional);
            return Some(match optional {
                true => self.arena.or(ty, Ty::UNDEFINED),
                false => ty,
            });
        }
        match self.arena.kind(part).clone() {
            Kind::Object(o) => self
                .read_member(o, name)
                .map(|own| own.ty)
                .or_else(|| self.singleton_key(o, name))
                .or_else(|| self.attached_off(name))
                .or_else(|| self.arena.object_given(name)),
            Kind::Type(o) => self.type_member(o, name),
            Kind::Namespace(namespace) => {
                // `S.Prices`, a script the module's `qmldir` lists, is what
                // an import of its file would be.
                if let Some(key) = self.c.types.listed_script(Some(&namespace), name) {
                    return Some(if crate::script::is_module(key) {
                        match self.module_at(key) {
                            Some(index) => self.module_value(index),
                            None => Ty::ERROR,
                        }
                    } else {
                        self.javascript_value(key)
                    });
                }
                let Some(found) = self.c.types.find(&[&namespace, name]) else {
                    // `LjosCore.rgba`: what `Ljos.Core` gives, through the
                    // name the file imports it under.
                    let core = matches!(
                        self.c.types.namespace(&namespace),
                        Some(ljos_front::project::Source::Module(uri))
                            if uri == ljos_front::names::CORE
                    );
                    return (core && crate::compile::expressions::qualified_core(name))
                        .then(|| self.core_global(name));
                };
                if self.c.types.is_singleton(&found.kind) {
                    Some(self.object_ty(&found.kind))
                } else {
                    let o = self.of_kind(&found.kind);
                    Some(self.arena.intern(Kind::Type(o)))
                }
            }
            Kind::Module(_) => {
                let index = self.module_of(part)?;
                self.exported(index, name).0
            }
            Kind::Array { .. } => builtins::array_member(&mut self.arena, part, name),
            // Its `length` says how many it holds; the rest are its
            // array's, of any of its elements.
            Kind::Tuple(tuple) if name == "length" => Some(tuple.length),
            Kind::Tuple(tuple) => builtins::array_member(&mut self.arena, tuple.array, name),
            Kind::Map { .. } => builtins::map_member(&mut self.arena, part, name),
            Kind::Promise(_) => web::promise_member(&mut self.arena, part, name),
            Kind::Generator { .. } | Kind::Iterator { .. } => {
                builtins::iterator_member(&mut self.arena, part, name)
            }
            Kind::Web(class) => web::member(&mut self.arena, part, class, name),
            Kind::Color => self
                .color_member(name)
                .or_else(|| builtins::primitive_member(&mut self.arena, part, P::String, name)),
            Kind::String
            | Kind::Str(_)
            | Kind::Template(_)
            | Kind::Number
            | Kind::Num(_)
            | Kind::Boolean
            | Kind::Bool(_)
            | Kind::Symbol
                if name == "valueOf" =>
            {
                self.arena.value_of(part)
            }
            Kind::String | Kind::Str(_) | Kind::Template(_) => {
                builtins::primitive_member(&mut self.arena, part, P::String, name)
            }
            Kind::Number | Kind::Num(_) => {
                builtins::primitive_member(&mut self.arena, part, P::Number, name)
            }
            Kind::Boolean | Kind::Bool(_) => {
                builtins::primitive_member(&mut self.arena, part, P::Boolean, name)
            }
            Kind::Symbol if name == "description" => Some(self.arena.or(Ty::STRING, Ty::UNDEFINED)),
            Kind::Global(Global::Qt) => {
                if let Some(qt) = self.c.qt
                    && self.c.types.oracle.has_enum_key(qt, None, name)
                {
                    let object = self.obj(Obj::Native(qt));
                    return Some(self.arena.intern(Kind::Key {
                        object,
                        key: name.into(),
                    }));
                }
                // DECISION: Qt's functions have no types in the oracle.
                Some(self.loose())
            }
            Kind::Global(global) => builtins::global_member(&mut self.arena, global, name),
            Kind::EnumNs {
                object,
                name: scope,
            } => self.has_key(object, &scope, name).then(|| {
                self.arena.intern(Kind::Key {
                    object,
                    key: name.into(),
                })
            }),
            // A value of a type parameter has what each type it `extends`
            // has.
            Kind::Param { constraint, .. } => {
                let mut found = Vec::new();
                for part in self.arena.members(constraint) {
                    found.push(self.own_value(part, name)?);
                }
                Some(self.arena.union(found))
            }
            Kind::NoInfer(param) => self.own_of(param, name),
            // Each of its types that declares the member says what it is.
            Kind::Meet(parts) => {
                let joint = self.arena.object_part(part);
                let mut found = Vec::new();
                for of in parts {
                    if self.arena.object_part(of).is_none() {
                        found.extend(self.own_value(of, name));
                    }
                }
                if let Some(joint) = joint {
                    found.extend(self.own_value(joint, name));
                }
                self.meet(&found)
            }
            // Which names `Record<K, V>` has waits for `K`: until then
            // each is let by, as it was before `K` was kept.
            Kind::Mapped { .. } => Some(Ty::ERROR),
            _ => None,
        }
    }

    /// A member expression or call, link by link: `short` is set where a
    /// `?.` met what may be undefined, and the chain then gives undefined.
    fn link(&mut self, e: &Expression<'a>, short: &mut bool) -> Ty {
        match e {
            Expression::StaticMemberExpression(m) => self.static_member(m, short).1,
            Expression::ComputedMemberExpression(m) => self.computed_member(m, short),
            Expression::CallExpression(call) => self.call(call, short),
            Expression::TSNonNullExpression(n) => {
                let ty = self.link(&n.expression, short);
                self.bang(n.span);
                self.arena.without_undefined(ty)
            }
            _ => self.expr(e, None),
        }
    }

    /// `object[key]`: what the key reads of the object.
    fn computed_member(&mut self, m: &ComputedMemberExpression<'a>, short: &mut bool) -> Ty {
        let object = self.link(&m.object, short);
        let object = self.optional(object, m.optional, short);
        let object = self.defined(object, m.object.span());
        let index = self.expr(&m.expression, None);
        if self.script_index(object, &m.expression)
            || self.unknown_object(object, &m.object)
            || self.refuse_key(object, index, m.expression.span())
        {
            return Ty::ERROR;
        }
        if let Some(names) = self.type_keys(object, index) {
            let named = m.expression.span();
            let read: Vec<Ty> = names
                .iter()
                .map(|name| self.member_named(object, name, named, Some(&m.object)))
                .collect();
            return self.arena.union(read);
        }
        let mut reads = Reads::default();
        let ty = self.index(object, index, m.span, m.expression.span(), &mut reads);
        // The desugar reads an item of an array pattern after it
        // tested the array's length.
        if self.desugared(m.expression.span().start) {
            return self.arena.without_undefined(ty);
        }
        if !self.facts.is_empty()
            && let Some(key) = self.computed_key(m)
            && let Some(known) = self.fact(key)
        {
            return known;
        }
        // A member whose own type says undefined is no reason: it
        // is told as any value that may be undefined is.
        self.indexed = reads.why().map(|why| (m.span, why));
        ty
    }

    /// Whether `object`, of type `ty` and read or written by a key in
    /// brackets, may be unknown or null, which is said at it as `member_at`
    /// says it for a name (tsc's TS18046, TS18047).
    fn unknown_object(&mut self, ty: Ty, object: &Expression<'a>) -> bool {
        let of = self.text(object.span());
        let parts = self.arena.members(ty);
        let fix = if parts.contains(&Ty::UNKNOWN) {
            format!("`{of}` is unknown: narrow it first, or decode it with a type guard")
        } else if parts.contains(&Ty::NULL) {
            format!("`{of}` may be null: compare it with `null` first")
        } else {
            return false;
        };
        self.untyped(of, &fix, object.span());
        true
    }

    /// `object.name`: the object's type, and the member's.
    fn static_member(&mut self, m: &StaticMemberExpression<'a>, short: &mut bool) -> (Ty, Ty) {
        if let Some(name) = self.symbol_member(&m.object, &m.property) {
            self.forbid_symbol(name, m.span);
            return (Ty::ERROR, Ty::ERROR);
        }
        let object = self.link(&m.object, short);
        let object = self.optional(object, m.optional, short);
        let object = self.defined(object, m.object.span());
        let named = (m.property.name.as_str(), m.property.span);
        let base = self.member_at(object, named, &m.object);
        let member = match self.facts.is_empty() {
            true => None,
            false => self.path_key(&m.object).and_then(|of| {
                let key = self.member_key(of, Cow::Borrowed(m.property.name.as_str()));
                self.fact(key)
            }),
        };
        (object, member.unwrap_or(base))
    }

    /// What is known here of the name `name`.
    fn known(&mut self, name: &'a str) -> Option<Ty> {
        if self.facts.is_empty() {
            return None;
        }
        self.name_key(name).and_then(|key| self.fact(key))
    }

    fn optional(&mut self, object: Ty, optional: bool, short: &mut bool) -> Ty {
        if optional && self.arena.has_undefined(object) {
            *short = true;
            let ended = self.ended.get_or_insert_with(|| Ended {
                facts: self.facts.len(),
                ends: Vec::new(),
            });
            ended.ends.push(self.facts[ended.facts..].to_vec());
            return self.arena.without_undefined(object);
        }
        object
    }

    /// Ends an optional chain read within `outer`: what is assigned after
    /// its first `?.` it may not have come to.
    fn end_chain(&mut self, outer: Option<Ended>) {
        if let Some(mut ended) = std::mem::replace(&mut self.ended, outer) {
            ended.ends.push(self.facts.split_off(ended.facts));
            self.meet_branches(ended.facts, ended.ends);
        }
    }

    /// `value`, written at `span`, read or called: TypeScript refuses it
    /// where it may be undefined (`strictNullChecks`), so it is said here,
    /// once, and the rest is read as the value it is when it is there.
    fn defined(&mut self, value: Ty, span: Span) -> Ty {
        if !self.arena.has_undefined(value) {
            return value;
        }
        let text = self.text(span);
        if let Some(why) = self.index_why(span) {
            self.read_undefined(text, &why, span);
        } else {
            self.report(
                Code::TsAssignType,
                format!("`{text}` may be undefined: compare it with `undefined` first"),
                span,
            );
        }
        match self.arena.without_undefined(value) {
            // Said already: what is read of it is not said to be never too.
            left if self.arena.is_never(left) => Ty::ERROR,
            left => left,
        }
    }

    /// `object[index]`, written at `span` with the key at `key`; `reads` is
    /// told what gave the read undefined.
    fn index(&mut self, object: Ty, index: Ty, span: Span, key: Span, reads: &mut Reads) -> Ty {
        let index = self.known_key(object, index);
        self.index_in(object, index, span, key, reads, &mut false)
    }

    /// `index`, for a pattern that reads `object` by the key `index`, written
    /// at `at`.
    pub(super) fn index_at(&mut self, object: Ty, index: Ty, at: Span) -> Ty {
        self.index(object, index, at, at, &mut Reads::default())
    }

    /// The key `index`, as `object` is read or written by it: `string` for
    /// a map of strings (see `is_string_map`), and what a template of a type
    /// parameter extends in its place: `{ ka: 1; kb: 2 }` by `` `k${T}` ``
    /// where `T extends "a" | "b"` is `1 | 2`.
    ///
    /// DECISION: `Record<K, V>` of a type parameter is not read yet, and
    /// lets every key by, one that is not its own too.
    pub(super) fn known_key(&mut self, object: Ty, index: Ty) -> Ty {
        if self.is_string_map(object, index) {
            return Ty::STRING;
        }
        if !self.arena.is_generic(index) || matches!(self.arena.kind(object), Kind::Mapped { .. }) {
            return index;
        }
        let keys: Vec<Ty> = self
            .arena
            .members(index)
            .into_iter()
            .map(|key| self.arena.template_base(key).unwrap_or(key))
            .collect();
        self.arena.union(keys)
    }

    /// Whether `object`, read or written by a key of type `index`, is an
    /// object type of a string index signature and nothing else, which tsc
    /// reads by any string or number as by `string`: its `["toString"]` is
    /// what the signature gives, and not the member every object has.
    fn is_string_map(&self, object: Ty, index: Ty) -> bool {
        self.arena.kind(object).keyed().is_some_and(|keyed| {
            keyed.string.is_some()
                && keyed.number.is_none()
                && keyed.symbol.is_none()
                && keyed.patterns.is_empty()
                && keyed.fields.is_empty()
        }) && self.arena.members(index).into_iter().all(|key| {
            matches!(
                self.arena.kind(self.arena.base(key)),
                Kind::Str(_) | Kind::String | Kind::Template(_) | Kind::Num(_) | Kind::Number
            )
        })
    }

    /// `index`, where `refused` says whether the read was reported: what a
    /// union or an intersection lacks in several of its parts is said once.
    pub(super) fn index_in(
        &mut self,
        object: Ty,
        index: Ty,
        span: Span,
        key: Span,
        reads: &mut Reads,
        refused: &mut bool,
    ) -> Ty {
        // tsc lets any key of a `never` by, and gives `never` for it.
        if self.arena.is_never(object) {
            return Ty::NEVER;
        }
        let parts = self.arena.members(object);
        if let Some(fix) = self.key_misfit(&parts, index) {
            if !*refused {
                *refused = true;
                let text = self.text(span);
                self.untyped(text, &fix, key);
            }
            return Ty::ERROR;
        }
        let mut found = Vec::new();
        for part in parts {
            if let Kind::Meet(_) = self.arena.kind(part) {
                found.push(self.intersection_index(part, index, span, key, reads, refused));
                continue;
            }
            let index = match self.arena.kind(part) {
                Kind::Array { .. }
                | Kind::Tuple(_)
                | Kind::String
                | Kind::Str(_)
                | Kind::Template(_) => {
                    match self.by_name(part, index, span, key, refused, &mut found) {
                        Some(index) => index,
                        None => continue,
                    }
                }
                _ => index,
            };
            if let Kind::Tuple(tuple) = self.arena.kind(part) {
                let tuple = (**tuple).clone();
                let ty = self.tuple_index(part, &tuple, index, span, key, reads, refused);
                found.push(ty);
                continue;
            }
            let ty = match *self.arena.kind(part) {
                Kind::Array { elem, .. } => {
                    self.element(part, elem, index, span, key, reads, refused)
                }
                Kind::String | Kind::Str(_) | Kind::Template(_) => {
                    self.element(part, Ty::STRING, index, span, key, reads, refused)
                }
                Kind::Record(_) | Kind::Indexed(_) => match self.keyed_by(part, part, index, reads)
                {
                    Ok(ty) => ty,
                    // tsc's TS7053 and TS7015: what it reads is `any`. A
                    // text key of what has only number keys is TS7015,
                    // said at the key as tsc says it.
                    Err(fix) => {
                        if !*refused {
                            *refused = true;
                            let text = self.text(span);
                            let numbered =
                                matches!(self.arena.kind(part).shape(), Some((_, None, Some(_))));
                            let at = match numbered && self.arena.is_string(index) {
                                true => key,
                                false => span,
                            };
                            self.untyped(text, &fix, at);
                        }
                        Ty::ERROR
                    }
                },
                _ => self.value_index(part, index, span, key, reads, refused),
            };
            found.push(ty);
        }
        self.arena.union(found)
    }

    /// Why `index` is the key of nothing, whatever of `parts` is read by
    /// it: tsc's TS2538, said at the key. None where it may be one, or
    /// where none of `parts` is a value the checker knows the keys of.
    fn key_misfit(&self, parts: &[Ty], index: Ty) -> Option<String> {
        let known = |part: &Ty| {
            !matches!(
                self.arena.kind(*part),
                Kind::Error
                    | Kind::Unknown
                    | Kind::Never
                    | Kind::Undefined
                    | Kind::Void
                    | Kind::Null
                    | Kind::Object(_)
                    | Kind::Type(_)
                    | Kind::Namespace(_)
                    | Kind::Script(_)
                    | Kind::EnumNs { .. }
                    | Kind::Mapped { .. }
                    | Kind::Global(Global::Qt)
            )
        };
        if !parts.iter().any(known) {
            return None;
        }
        let misfit = self.arena.members(index).into_iter().find(|key| {
            matches!(
                self.arena.kind(self.arena.base(*key)),
                Kind::Unknown
                    | Kind::Undefined
                    | Kind::Void
                    | Kind::Null
                    | Kind::Boolean
                    | Kind::Bool(_)
                    | Kind::NonPrimitive
                    | Kind::NonNullish
                    | Kind::Record(_)
                    | Kind::Indexed(_)
                    | Kind::Array { .. }
                    | Kind::Tuple(_)
                    | Kind::Object(_)
                    | Kind::Function(_)
                    | Kind::Method(..)
                    | Kind::Map { .. }
                    | Kind::Promise(_)
                    | Kind::Generator { .. }
                    | Kind::Iterator { .. }
                    | Kind::Web(_)
                    | Kind::Global(_)
            )
        })?;
        let word = self.word(misfit);
        Some(format!("a key is a string or a number, and this is {word}"))
    }

    /// The keys of type `key`, to say none of them reads anything; None for
    /// one name, and for what stands for a key not known yet.
    fn key_words(&self, key: Ty) -> Option<String> {
        Some(match self.arena.kind(self.arena.base(key)) {
            Kind::Number | Kind::Enum { .. } | Kind::Key { .. } => "number keys".to_string(),
            Kind::String | Kind::Color => "string keys".to_string(),
            Kind::Template(pattern) => format!("the keys of {}", self.pattern_text(pattern)),
            Kind::Symbol => "symbol keys".to_string(),
            _ => return None,
        })
    }

    /// Whether `key` is read as a number is: one, or a template of one.
    fn counts(&self, key: Ty) -> bool {
        match self.arena.kind(self.arena.base(key)) {
            Kind::Template(pattern) => pattern.is_number(),
            Kind::Param { constraint, .. } => {
                *constraint != Ty::ERROR && self.arena.is_number(*constraint)
            }
            _ => self.arena.is_number(key),
        }
    }

    /// What the array or string `part`, which holds `elem`s, gives by a key
    /// of type `index`, its names read before (`by_name`): an element, which
    /// may be missing. A key of another kind is tsc's TS7015, said at the
    /// key.
    #[allow(clippy::too_many_arguments)]
    fn element(
        &mut self,
        part: Ty,
        elem: Ty,
        index: Ty,
        span: Span,
        key_span: Span,
        reads: &mut Reads,
        refused: &mut bool,
    ) -> Ty {
        let mut found = Vec::new();
        for key in self.arena.members(index) {
            let ty = if key == Ty::ERROR || self.counts(key) {
                reads.past = true;
                self.may_lack(elem, reads)
            } else {
                // DECISION: by a key that waits for a type parameter it is
                // let by: the checker has no type for `T[K]`.
                if let Some(keys) = self.key_words(key)
                    && !*refused
                {
                    *refused = true;
                    let text = self.text(span);
                    let shown = self.arena.display(part, &|o| self.obj_name(o));
                    self.untyped(
                        text,
                        &format!(
                            "`{shown}` has no index signature of {keys}; index it by a number"
                        ),
                        key_span,
                    );
                }
                Ty::ERROR
            };
            found.push(ty);
        }
        self.arena.union(found)
    }

    /// What `part`, no object type, array or string, gives by a key of type
    /// `index`: the member a name names (`f["length"]`), or an element of a
    /// `Uint8Array`. Any other key is tsc's TS7053, refused once at the read
    /// `span`.
    fn value_index(
        &mut self,
        part: Ty,
        index: Ty,
        span: Span,
        key_span: Span,
        reads: &mut Reads,
        refused: &mut bool,
    ) -> Ty {
        let bytes = match *self.arena.kind(part) {
            Kind::Param { constraint, .. } if constraint != Ty::UNKNOWN => {
                return self.index_in(constraint, index, span, key_span, reads, refused);
            }
            Kind::NoInfer(param) => {
                return self.index_in(param, index, span, key_span, reads, refused);
            }
            // DECISION: what QML's objects, types and enums hold by a key is
            // let by, as is a type the checker has none for.
            Kind::Error
            | Kind::Unknown
            | Kind::Never
            | Kind::Undefined
            | Kind::Void
            | Kind::Null
            | Kind::Object(_)
            | Kind::Type(_)
            | Kind::Namespace(_)
            | Kind::Script(_)
            | Kind::Enum { .. }
            | Kind::Key { .. }
            | Kind::EnumNs { .. }
            | Kind::Mapped { .. }
            | Kind::Global(Global::Qt) => return Ty::ERROR,
            Kind::Web(Web::Uint8Array) => true,
            _ => false,
        };
        let mut found = Vec::new();
        for key in self.arena.members(index) {
            let name = self.key_name(key);
            if bytes
                && name
                    .as_deref()
                    .map_or_else(|| self.counts(key), is_number_name)
            {
                reads.past = true;
                found.push(self.may_lack(Ty::NUMBER, reads));
                continue;
            }
            if let Some(ty) = name.as_deref().and_then(|name| self.member_one(part, name)) {
                found.push(ty);
                continue;
            }
            let why = match &name {
                Some(name) => Some(format!("has no member `{name}`")),
                None => self
                    .key_words(key)
                    .map(|keys| format!("has no index signature of {keys}")),
            };
            if let Some(why) = why
                && !*refused
            {
                *refused = true;
                let text = self.text(span);
                let shown = self.arena.display(part, &|o| self.obj_name(o));
                let (fix, at) = match bytes {
                    true => (format!("`{shown}` {why}; index it by a number"), key_span),
                    false => (format!("`{shown}` {why}"), span),
                };
                self.untyped(text, &fix, at);
            }
            found.push(Ty::ERROR);
        }
        self.arena.union(found)
    }

    /// The one name the key `key` writes, as JavaScript writes a number's.
    fn key_name(&self, key: Ty) -> Option<String> {
        match self.arena.kind(key) {
            Kind::Str(name) => Some(name.to_string()),
            Kind::Num(bits) => Some(number_key(f64::from_bits(*bits))),
            _ => None,
        }
    }

    /// What the intersection `part` read by a key of type `index` gives:
    /// the member of that name one of its types declares or has as any
    /// value does (a function's `length`), else what its object types' index
    /// signatures give, else what the array or string it is does. A key none
    /// of them has is tsc's TS7053, refused once at the read `span`.
    fn intersection_index(
        &mut self,
        part: Ty,
        index: Ty,
        span: Span,
        key_span: Span,
        reads: &mut Reads,
        refused: &mut bool,
    ) -> Ty {
        let joint = self.arena.object_part(part);
        let base = self.arena.base(part);
        let mut found = Vec::new();
        for key in self.arena.members(index) {
            let name = self.key_name(key);
            if let Some(name) = name.as_deref() {
                if let Some(ty) = self.own_of(part, name) {
                    if self.arena.has_undefined(ty) {
                        reads.optional(name);
                    }
                    let declared = joint
                        .and_then(|joint| self.arena.kind(joint).shape())
                        .and_then(|(fields, ..)| fields.iter().find(|field| field.named(name)));
                    if declared.is_some_and(|field| self.arena.has_undefined(field.ty)) {
                        reads.holds = true;
                    }
                    found.push(self.method_value(ty));
                    continue;
                }
                if let Some(ty) = self.given_of(part, name) {
                    found.push(self.method_value(ty));
                    continue;
                }
            }
            let keyed = joint.map(|joint| self.keyed_by(joint, part, key, reads));
            if let Some(Ok(ty)) = keyed {
                found.push(ty);
                continue;
            }
            let by_base = match self.arena.kind(base) {
                Kind::Array { .. }
                | Kind::Tuple(_)
                | Kind::String
                | Kind::Color
                | Kind::Str(_)
                | Kind::Template(_)
                | Kind::Web(Web::Uint8Array)
                | Kind::Object(_) => true,
                // What a type parameter stands for may have elements.
                Kind::Param { constraint, .. } => {
                    *constraint != Ty::UNKNOWN && name.as_deref().is_none_or(is_number_name)
                }
                Kind::NoInfer(_) | Kind::Mapped { .. } => {
                    name.as_deref().is_none_or(is_number_name)
                }
                _ => false,
            };
            if by_base {
                found.push(self.index_in(base, key, span, key_span, reads, refused));
                continue;
            }
            // DECISION: a key that waits for a type parameter is let by.
            let fix = match (keyed, name) {
                (Some(Err(fix)), _) => Some(fix),
                (_, name) => name
                    .map(|name| format!("member `{name}`"))
                    .or_else(|| {
                        self.key_words(key)
                            .map(|keys| format!("index signature of {keys}"))
                    })
                    .map(|lacks| {
                        let shown = self.arena.display(part, &|o| self.obj_name(o));
                        format!("`{shown}` has no {lacks}")
                    }),
            };
            if let Some(fix) = fix
                && !*refused
            {
                *refused = true;
                let text = self.text(span);
                self.untyped(text, &fix, span);
            }
            found.push(Ty::ERROR);
        }
        self.arena.union(found)
    }

    /// The string keys of `index` that read the array, tuple or string
    /// `part` by name, as tsc does: one that writes a number
    /// (`pair["1"]`) is that index, and any other names a member
    /// (`pair["length"]`, `list["push"]`), whose type goes into `found`. A
    /// name it has no member of is tsc's TS7015, refused once at the key
    /// `key`, as tsc says it. What is left of `index` to read it by, None
    /// where nothing is.
    fn by_name(
        &mut self,
        part: Ty,
        index: Ty,
        span: Span,
        key_span: Span,
        refused: &mut bool,
        found: &mut Vec<Ty>,
    ) -> Option<Ty> {
        let keys = self.arena.members(index);
        if !keys
            .iter()
            .any(|key| matches!(self.arena.kind(*key), Kind::Str(_)))
        {
            return Some(index);
        }
        let mut left = Vec::new();
        for key in keys {
            let Kind::Str(name) = self.arena.kind(key).clone() else {
                left.push(key);
                continue;
            };
            if is_number_name(&name) {
                let n: f64 = name.parse().unwrap_or(f64::NAN);
                left.push(self.arena.num(n));
                continue;
            }
            match self.member_one(part, &name) {
                Some(ty) => found.push(ty),
                None => {
                    if !*refused {
                        *refused = true;
                        let text = self.text(span);
                        let shown = self.arena.display(part, &|o| self.obj_name(o));
                        self.untyped(
                            text,
                            &format!("`{shown}` has no member `{name}`; index it by a number"),
                            key_span,
                        );
                    }
                    found.push(Ty::ERROR);
                }
            }
        }
        (!left.is_empty()).then(|| self.arena.union(left))
    }

    /// What the tuple `part` read by a key of type `index` gives: what it
    /// holds at a number it has a place for, which may be missing where the
    /// place is optional or a rest; any of its elements by a number not
    /// known. A number past its last place is tsc's TS2493, said at the
    /// key, and reads `undefined`, as tsc reads it.
    #[allow(clippy::too_many_arguments)]
    fn tuple_index(
        &mut self,
        part: Ty,
        tuple: &Tuple,
        index: Ty,
        span: Span,
        key_span: Span,
        reads: &mut Reads,
        refused: &mut bool,
    ) -> Ty {
        let mut found = Vec::new();
        for key in self.arena.members(index) {
            let at = match *self.arena.kind(key) {
                Kind::Num(bits) => {
                    let n = f64::from_bits(bits);
                    // `1e20` saturates, which `Tuple::at` takes.
                    (n >= 0.0 && n.fract() == 0.0).then_some(n as usize)
                }
                _ => None,
            };
            let ty = match at {
                Some(at) => match tuple.at(at) {
                    Some((held, may_lack)) => {
                        let held = self.arena.union(held);
                        if may_lack {
                            // An optional element before the rest is no
                            // index past the end: it is optional, as a
                            // member is.
                            match tuple.most().is_none_or(|most| at >= most) {
                                true => reads.past = true,
                                false => reads.optional(&at.to_string()),
                            }
                            self.may_lack(held, reads)
                        } else {
                            reads.holds |= self.arena.has_undefined(held);
                            held
                        }
                    }
                    None => {
                        if !*refused {
                            *refused = true;
                            let text = self.text(span);
                            let shown = self.arena.display(part, &|o| self.obj_name(o));
                            // As written: `at` is usize::MAX for `1e20`.
                            let written = match *self.arena.kind(key) {
                                Kind::Num(bits) => number_key(f64::from_bits(bits)),
                                _ => at.to_string(),
                            };
                            self.past_end(text, &shown, &written, key_span);
                        }
                        Ty::UNDEFINED
                    }
                },
                // `by_name` has read each string literal; a wider key
                // reads any of its elements, as of its array.
                None => self.element(part, tuple.elem, key, span, key_span, reads, refused),
            };
            found.push(ty);
        }
        self.arena.union(found)
    }

    /// What a place declared to hold `ty` reads as where it may be missing.
    /// `reads` is told whether undefined is what it holds, too.
    fn may_lack(&mut self, ty: Ty, reads: &mut Reads) -> Ty {
        reads.holds |= self.arena.has_undefined(ty);
        self.arena.or(ty, Ty::UNDEFINED)
    }

    /// What the key `name` reads of the object type `part`: its field, the
    /// member every object has of that name, or what an index signature
    /// that covers the key gives, which may be missing (as
    /// `noUncheckedIndexedAccess` has it). None where none has it. `reads`
    /// is told which of them gave it undefined.
    fn key_of(&mut self, part: Ty, name: &str, reads: &mut Reads) -> Option<Ty> {
        let kind = self.arena.kind(part);
        let (fields, ..) = kind.shape()?;
        let ty = match fields.iter().find(|field| field.named(name)) {
            Some(field) if field.optional => {
                reads.optional(name);
                field.ty
            }
            Some(field) => {
                let ty = field.ty;
                if self.arena.has_undefined(ty) {
                    let field = field.clone();
                    reads.holds |= self.arena.exact(part, &field).is_none();
                }
                return Some(ty);
            }
            None => {
                if let Some(given) = self.given_of(part, name) {
                    return Some(given);
                }
                let index = self.index_read(part, name)?;
                reads.key = true;
                index.value
            }
        };
        Some(self.may_lack(ty, reads))
    }

    /// What the string key `name` reads by the index signatures of the
    /// object type `part`: what each one that covers it gives at once,
    /// readonly where each is (tsc reads them as their intersection).
    /// None where none covers it.
    pub(super) fn index_read(&mut self, part: Ty, name: &str) -> Option<Index> {
        let indexes = self.arena.kind(part).keyed()?.indexes_of(name);
        let values: Vec<Ty> = indexes.iter().map(|index| index.value).collect();
        Some(Index {
            value: self.meet(&values)?,
            readonly: indexes.iter().all(|index| index.readonly),
        })
    }

    /// The intersection of `values`; None for no values.
    fn meet(&mut self, values: &[Ty]) -> Option<Ty> {
        (!values.is_empty()).then(|| self.arena.meet(values.iter().copied()))
    }

    /// What the object type `part` read by a key of type `index` gives, or
    /// why the key reads nothing of it. `whole` is what is read, to name it:
    /// `part`, or the intersection it is in.
    fn keyed_by(
        &mut self,
        part: Ty,
        whole: Ty,
        index: Ty,
        reads: &mut Reads,
    ) -> Result<Ty, String> {
        let shown = |this: &Self| this.arena.display(whole, &|o| this.obj_name(o));
        let (string, number) = match self.arena.kind(part).shape() {
            Some((_, string, number)) => (string, number),
            None => return Ok(Ty::ERROR),
        };
        let mut found = Vec::new();
        for key in self.arena.members(index) {
            let ty = match self.arena.kind(self.arena.base(key)).clone() {
                Kind::Str(name) => self.key_of(part, &name, reads).ok_or_else(|| {
                    let shown = shown(self);
                    format!("`{shown}` has no member `{name}`, nor an index signature of its keys")
                })?,
                Kind::Num(bits) => {
                    let name = number_key(f64::from_bits(bits));
                    self.key_of(part, &name, reads).ok_or_else(|| {
                        let shown = shown(self);
                        format!(
                            "`{shown}` has no member `{name}`, nor an index signature of its keys"
                        )
                    })?
                }
                Kind::Number | Kind::Enum { .. } | Kind::Key { .. } => {
                    let index = number.or(string).ok_or_else(|| {
                        let shown = shown(self);
                        format!("`{shown}` has no index signature of number keys")
                    })?;
                    reads.key = true;
                    self.may_lack(index.value, reads)
                }
                Kind::String | Kind::Color => {
                    let index = string.ok_or_else(|| {
                        let shown = shown(self);
                        format!("`{shown}` has no index signature of string keys")
                    })?;
                    reads.key = true;
                    self.may_lack(index.value, reads)
                }
                // As tsc's `getApplicableIndexInfos`: each index signature
                // whose keys hold the template's, at once, else the string
                // one.
                Kind::Template(pattern) => {
                    let values: Vec<Ty> = self
                        .arena
                        .kind(part)
                        .keyed()
                        .map(|keyed| keyed.pattern_indexes(&pattern))
                        .unwrap_or_default()
                        .iter()
                        .map(|index| index.value)
                        .collect();
                    let value = self.meet(&values).ok_or_else(|| {
                        let shown = shown(self);
                        let keys = self.pattern_text(&pattern);
                        format!("`{shown}` has no index signature of the keys of {keys}")
                    })?;
                    reads.key = true;
                    self.may_lack(value, reads)
                }
                Kind::Symbol => {
                    let index = self
                        .arena
                        .kind(part)
                        .keyed()
                        .and_then(|keyed| keyed.symbol)
                        .ok_or_else(|| {
                            let shown = shown(self);
                            format!("`{shown}` has no index signature of symbol keys")
                        })?;
                    reads.key = true;
                    self.may_lack(index.value, reads)
                }
                // What is no key was refused before (`key_misfit`).
                _ => Ty::ERROR,
            };
            found.push(ty);
        }
        Ok(self.arena.union(found))
    }

    /// The local a path starts at: `Some(Some(id))` for a local,
    /// `Some(None)` for a name of QML's scope, None for what is no path.
    fn root_local(&self, e: &Expression<'a>) -> Option<Option<u32>> {
        match e {
            Expression::Identifier(id) => Some(self.local(id.name.as_str()).map(|local| local.id)),
            Expression::StaticMemberExpression(m) if !m.optional => self.root_local(&m.object),
            Expression::ParenthesizedExpression(p) => self.root_local(&p.expression),
            _ => None,
        }
    }

    // Calls.

    fn call(&mut self, call: &CallExpression<'a>, short: &mut bool) -> Ty {
        // Taken first, so that no call in this one's callee or arguments
        // reads it.
        let want = self.call_want.take();
        // Any type it is wanted as, a `Generator<…>` read as no type too,
        // is what the generator called here returns.
        if want.is_some()
            && let Expression::FunctionExpression(function) = call.callee.without_parentheses()
            && function.generator
        {
            self.called_wanted = Some(function.span.start);
        }
        if let Some(ty) = self.worker_post(call) {
            return ty;
        }
        if self.is_controller(call) {
            return self.controller(call);
        }
        if self.is_sugar(call, "$is") {
            return self.is_test(call);
        }
        if self.is_sugar(call, "$nomatch") {
            return self.no_match(call);
        }
        if self.is_sugar(call, "$extract") {
            return self.extract(call);
        }
        if let Some(ty) = self.choice(call) {
            return ty;
        }
        let (receiver, callee) = match &call.callee {
            Expression::StaticMemberExpression(m) => {
                let (object, member) = self.static_member(m, short);
                let name = m.property.name.as_str();
                let member = self.called_method(object, name, member).unwrap_or(member);
                (Some((object, name)), member)
            }
            // What a name gives is read here, not through `expr`, which
            // lets a generic function's type parameters by: the call says
            // what they are.
            Expression::Identifier(id) => (None, self.name(id)),
            callee => {
                self.inline = called_at_once(callee).is_some();
                (None, self.link(callee, short))
            }
        };
        let callee = self.optional(callee, call.optional, short);
        let callee = self.defined(callee, call.callee.span());
        let callee = self.written_arguments(callee, call.type_arguments.as_deref(), call.span);
        if let Some((object, name)) = receiver {
            self.task_call(object, name, call);
        }
        if self.arena.is_never(callee) {
            self.loose_args(&call.arguments);
            let at = call.callee.span();
            // A `match`'s own call, of what is left once no arm is.
            if self.desugared(at.start) {
                return Ty::ERROR;
            }
            let callee = self.text(at);
            return self.untyped(callee, "it is never: no value is of its type", at);
        }
        let sends = receiver.is_some_and(|(object, name)| self.worker_sends(object, name));
        match self.arena.kind(callee).clone() {
            Kind::Function(_) if sends => {
                let (ty, given) =
                    self.apply_with_at(callee, &call.arguments, call.span, call_name(call));
                self.worker_sent(&given, &call.arguments);
                ty
            }
            Kind::Function(_) => self.apply_call(callee, call),
            // The methods typed here are those `builtins::typed_at_call`
            // names; change both together.
            Kind::Method(receiver, Method::Array("map")) => self.map(receiver, call),
            Kind::Method(receiver, Method::Array("flatMap")) => self.flat_map(receiver, call),
            Kind::Method(receiver, Method::Array("flat")) => self.flat(receiver, call),
            Kind::Method(
                receiver,
                Method::Array("reduce" | "reduceRight")
                | Method::Iterator("reduce")
                | Method::Web(Web::Uint8Array, "reduce" | "reduceRight"),
            ) => self.reduce(receiver, call),
            Kind::Method(receiver, Method::Iterator(name @ ("map" | "flatMap"))) => {
                self.iterator_map(receiver, name == "flatMap", call)
            }
            Kind::Method(receiver, Method::Iterator(name @ ("filter" | "find"))) => {
                self.iterator_told(receiver, name, call)
            }
            Kind::Method(_, Method::Static(global @ (Global::Object | Global::Map), "groupBy")) => {
                self.group_by(global == Global::Map, call, want)
            }
            // DECISION: what lib gives a callback of these as `any` is
            // `unknown`, as a `catch` callback's reason is, or what the
            // callback writes it is.
            Kind::Method(_, Method::Static(Global::Json, "stringify")) => {
                let value = any_params(call.arguments.get(1), 1).first().copied();
                let sig = builtins::stringify(&mut self.arena, value.unwrap_or(Ty::UNKNOWN));
                let f = self.arena.function(sig);
                self.apply_call(f, call)
            }
            Kind::Method(_, Method::Primitive("replace" | "replaceAll")) => {
                let args = any_params(call.arguments.get(1), 1);
                let sig = builtins::text_replace(&mut self.arena, &args);
                let f = self.arena.function(sig);
                self.apply_call(f, call)
            }
            Kind::Method(receiver, Method::Array("filter")) => self.filter(receiver, call),
            Kind::Method(_, Method::Static(Global::Array, "from")) => self.array_from(call),
            Kind::Method(_, Method::Static(Global::Array, "of")) => self.array_of(call),
            Kind::Method(_, Method::Static(Global::Object, name @ ("values" | "entries"))) => {
                self.object_fields(name, call)
            }
            Kind::Method(_, Method::Static(Global::Object, "freeze")) => self.object_freeze(call),
            Kind::Method(_, Method::Static(Global::Object, "assign")) => self.object_assign(call),
            Kind::Method(receiver, Method::Promise(name)) => {
                self.promise_call(receiver, name, call)
            }
            Kind::Method(_, Method::Static(Global::Promise, name)) => {
                self.promise_static(name, call, want)
            }
            Kind::Method(
                _,
                Method::Web(
                    class @ (Web::DisposableStack | Web::AsyncDisposableStack),
                    name @ ("use" | "adopt"),
                ),
            ) => self.stack_hold(class, name, call),
            Kind::Method(receiver, method) => {
                match builtins::method_sig(&mut self.arena, receiver, method) {
                    Some(sig) => {
                        let f = self.arena.function(sig);
                        self.apply_call(f, call)
                    }
                    None => self.loose_args(&call.arguments),
                }
            }
            Kind::Global(global) => match builtins::global_call(&mut self.arena, global) {
                Some(sig) => {
                    let f = self.arena.function(sig);
                    self.apply_call(f, call)
                }
                None => {
                    self.loose_args(&call.arguments);
                    // A class is made with `new`: called, it throws, and
                    // tsc says so (TS2348).
                    if let Some(made) = builtins::made_with_new(&mut self.arena, global) {
                        let name = global.name();
                        self.report(
                            Code::TsAssignType,
                            format!("`{name}` is a class: make one with `new {made}`"),
                            call.span,
                        );
                    }
                    Ty::ERROR
                }
            },
            Kind::Unknown => {
                self.loose_args(&call.arguments);
                let callee = self.text(call.callee.span());
                self.untyped(
                    callee,
                    "an unknown value is not a function: narrow it first",
                    call.span,
                )
            }
            _ => self.loose_args(&call.arguments),
        }
    }

    fn loose_args(&mut self, arguments: &[Argument<'a>]) -> Ty {
        for argument in arguments {
            self.argument(argument, None);
        }
        Ty::ERROR
    }

    fn argument(&mut self, argument: &Argument<'a>, want: Option<Ty>) -> Ty {
        match argument {
            Argument::SpreadElement(spread) => {
                let ty = self.expr(&spread.argument, None);
                self.no_iterator("`...`", ty, false, spread.argument.span());
                Ty::ERROR
            }
            _ => self.expr(argument.to_expression(), want),
        }
    }

    /// A call of the function of type `f`: its arguments' number and types.
    fn apply(&mut self, f: Ty, arguments: &[Argument<'a>], span: Span) -> Ty {
        self.apply_with(f, arguments, span).0
    }

    /// `apply` of a call written `call`, whose arguments too few are said
    /// at the name it calls.
    fn apply_call(&mut self, f: Ty, call: &CallExpression<'a>) -> Ty {
        self.apply_with_at(f, &call.arguments, call.span, call_name(call))
            .0
    }

    /// `apply`, with the types of the arguments given.
    fn apply_with(&mut self, f: Ty, arguments: &[Argument<'a>], span: Span) -> (Ty, Vec<Ty>) {
        self.apply_with_at(f, arguments, span, span)
    }

    /// `apply_with`, where arguments too few are said at `named`, and too
    /// many at those past the last the function takes, as tsc says them.
    fn apply_with_at(
        &mut self,
        f: Ty,
        arguments: &[Argument<'a>],
        span: Span,
        named: Span,
    ) -> (Ty, Vec<Ty>) {
        let mut f = f;
        let mut read = None;
        if !self.arena.generics(f).is_empty() {
            let (instantiated, types) = self.read_generic(f, arguments, span);
            f = instantiated;
            read = Some(types);
            self.generic_call = Some((self.module, span, f));
        }
        let (count, required, rest, ret) = match self.arena.kind(f) {
            Kind::Function(sig) => (sig.params.len(), sig.required(), sig.rest, sig.ret),
            _ => return (self.loose_args(arguments), Vec::new()),
        };
        let given = arguments.len();
        let spread = arguments
            .iter()
            .any(|argument| matches!(argument, Argument::SpreadElement(_)));
        if !spread && rest.is_none() && given > count {
            self.report(
                Code::TsAssignType,
                format!("this call takes {count} arguments, and is given {given}"),
                past(arguments, count),
            );
        } else if !spread && given < required {
            self.report(
                Code::TsAssignType,
                format!("this call needs {required} arguments, and is given {given}"),
                named,
            );
        }
        let mut given_types = Vec::with_capacity(arguments.len());
        for (at, argument) in arguments.iter().enumerate() {
            let param = self.sig_param(f, at);
            let want = param.map(|(ty, _)| ty);
            let ty = match &read {
                Some(types) => types[at],
                None => self.placed(Some(argument.span()), |this| this.argument(argument, want)),
            };
            given_types.push(ty);
            if let Some(want) = want {
                let name = match self.arena.kind(f) {
                    Kind::Function(sig) => sig
                        .params
                        .get(at)
                        .map_or_else(|| "rest".to_string(), |p| p.name.to_string()),
                    _ => String::new(),
                };
                // A generic's parameter is held to as it is made for the
                // call (`{ x: T }` as `{ x: number }`), as tsc holds it.
                let excess = match argument.as_expression() {
                    Some(argument) => self.excess(argument, want, ty, &Said::Named(name.clone())),
                    None => false,
                };
                // Leaving an optional parameter out and giving `undefined` for
                // it are one, and the library's signatures name only the
                // type of what is given.
                let optional = at < count && param.is_some_and(|(_, optional)| optional);
                if !excess && !self.takes(want, ty) && !(optional && self.takes_or_none(want, ty)) {
                    let said = Said::Named(name.clone());
                    let elaborated = match argument.as_expression() {
                        Some(argument) => self.elaborate(argument, want, ty, &said),
                        None => false,
                    };
                    if !elaborated {
                        let asked = self.asked(want);
                        let wanted = self.word(asked);
                        self.check_assign(&name, asked, &wanted, ty, argument.span());
                    }
                }
            }
        }
        (ret, given_types)
    }

    /// Whether `want` or `undefined` takes `ty`.
    fn takes_or_none(&mut self, want: Ty, ty: Ty) -> bool {
        let either = self.arena.or(want, Ty::UNDEFINED);
        self.takes(either, ty)
    }

    /// `want` as a message says it: a callback whose return nothing is
    /// asked of gives `unknown`.
    fn asked(&mut self, want: Ty) -> Ty {
        match self.arena.kind(want) {
            Kind::Function(sig) if sig.ret == Ty::ERROR && sig.guard.is_none() => {
                let mut sig = Sig::clone(sig);
                sig.ret = Ty::UNKNOWN;
                self.arena.function(sig)
            }
            _ => want,
        }
    }

    /// What the array `array` holds where it is given for `param`, an
    /// array of a type parameter a primitive bounds (`T[]`, `T extends
    /// string`): each element's literal of that primitive as it is
    /// written, as TypeScript keeps a literal its context is a type
    /// parameter of, so that `["a", "b"]` makes `T` `"a" | "b"`. None
    /// where no such parameter stands there, or an element is no literal
    /// or primitive (a spread, a hole, an object), which is read as
    /// before.
    fn literal_elements(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
        param: Ty,
    ) -> Option<Ty> {
        let (elem, constraint) = self.arena.members(param).into_iter().find_map(|part| {
            let Kind::Array { elem, .. } = *self.arena.kind(part) else {
                return None;
            };
            match *self.arena.kind(elem) {
                Kind::Param { constraint, .. } => Some((elem, constraint)),
                _ => None,
            }
        })?;
        let bounds = self.arena.members(constraint);
        let has = |of: fn(&Kind) -> bool| bounds.iter().any(|&part| of(self.arena.kind(part)));
        let (bools, nums, strs) = (
            has(|k| matches!(k, Kind::Bool(_) | Kind::Boolean)),
            has(|k| matches!(k, Kind::Num(_) | Kind::Number)),
            has(|k| matches!(k, Kind::Str(_) | Kind::String)),
        );
        if !(bools || nums || strs) {
            return None;
        }
        let mut elems = Vec::with_capacity(array.elements.len());
        // Read again, quietly: `argument` has said what is wrong in them.
        self.quiet += 1;
        for element in &array.elements {
            let Some(element) = element.as_expression() else {
                self.quiet -= 1;
                return None;
            };
            let want = is_written_text(element.without_parentheses()).then_some(elem);
            elems.push(self.expr(element, want));
        }
        self.quiet -= 1;
        let mut parts = Vec::with_capacity(elems.len());
        for part in elems
            .into_iter()
            .flat_map(|elem| self.arena.parts(elem).to_vec())
        {
            parts.push(match self.arena.kind(part) {
                Kind::Bool(_) if !bools => Ty::BOOLEAN,
                Kind::Num(_) if !nums => Ty::NUMBER,
                Kind::Str(_) | Kind::Template(_) if !strs => Ty::STRING,
                Kind::Bool(_) | Kind::Num(_) | Kind::Str(_) | Kind::Template(_) => part,
                Kind::Boolean | Kind::Number | Kind::String => part,
                _ => return None,
            });
        }
        if parts.is_empty() {
            return None;
        }
        let all = self.arena.union(parts);
        Some(self.arena.array(all, false))
    }

    /// The generic function `f` as a call with `arguments` makes it, and
    /// the types of those arguments. As TypeScript infers, what is not a
    /// function written in place is read first, as it is written; such a
    /// function is then told its parameters as those arguments, and the
    /// functions before it, made them.
    fn read_generic(&mut self, f: Ty, arguments: &[Argument<'a>], call: Span) -> (Ty, Vec<Ty>) {
        let written_function = |argument: &Argument<'a>| {
            matches!(
                argument
                    .as_expression()
                    .map(Expression::without_parentheses),
                Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
            )
        };
        let mut types: Vec<Option<Ty>> = vec![None; arguments.len()];
        // Array literals whose elements' literals said what a type
        // parameter is (`literal_elements`).
        let mut literal = Vec::new();
        // Generic functions given by name, made what their parameter is
        // once the other arguments say it.
        let mut named: Vec<(usize, Ty)> = Vec::new();
        for (at, argument) in arguments.iter().enumerate() {
            if written_function(argument) {
                continue;
            }
            // What stands in a type parameter's place is read as it is
            // written, not as what the parameter lets by (`[1, 2]` is a
            // number[], not an any[]). An object written in place is told
            // what of its parameter is no type parameter's, so that it
            // keeps a tag that says which arm of a union it is.
            let param = self.sig_param(f, at).map(|(ty, _)| ty);
            let want = param;
            let written = argument
                .as_expression()
                .map(Expression::without_parentheses);
            // Where a template with a type parameter in it stands, a literal
            // is read as what the template extends, as tsc reads it: its
            // strings stay the literals and templates they are written as,
            // and say what the type parameter is. Quietly, as it is read
            // again as what the call makes of the parameter.
            let templates = param.and_then(|param| self.arena.with_templates(param, Ty::UNKNOWN));
            if let Some(context) = templates
                && let Some(Expression::ObjectExpression(_) | Expression::ArrayExpression(_)) =
                    written
            {
                self.quiet += 1;
                self.own_literal = Keep::Infer;
                let ty = self.argument(argument, Some(context));
                self.quiet -= 1;
                types[at] = Some(self.arena.erase(ty));
                literal.push((at, true));
                continue;
            }
            let want =
                match written {
                    // The strings a written template makes are kept where a
                    // type parameter a string bounds is wanted, or a template
                    // of one.
                    Some(e) if is_written_text(e) => want,
                    Some(
                        Expression::ConditionalExpression(_) | Expression::LogicalExpression(_),
                    ) if templates.is_some() => templates,
                    Some(Expression::ObjectExpression(_)) => want.and_then(|want| self.fixed(want)),
                    // An array written where a tuple is wanted is one, lined
                    // up with its places (`[1, "a"]` given `[T, ...string[]]`
                    // is a `[number, string]`); a type parameter's place
                    // reads its element as it is written (`array_as_tuple`).
                    Some(Expression::ArrayExpression(_)) => want.filter(|ty| {
                        !self.arena.is_generic(*ty)
                            || self
                                .arena
                                .members(*ty)
                                .iter()
                                .any(|part| matches!(self.arena.kind(*part), Kind::Tuple(_)))
                    }),
                    _ => want.filter(|ty| !self.arena.is_generic(*ty)),
                };
            // An `[]` within a literal takes the type of its place, which the
            // call has yet to make (`first({ value: 1, kids: [] })`): read
            // quietly, and again as what the call makes of the parameter.
            let unsaid = param.is_some_and(|param| self.arena.is_generic(param))
                && matches!(
                    written,
                    Some(Expression::ObjectExpression(_) | Expression::ArrayExpression(_))
                )
                && written.is_some_and(is_open);
            self.quiet += u32::from(unsaid);
            let ty = self.argument(argument, want);
            self.quiet -= u32::from(unsaid);
            let mut again = unsaid;
            let ty = match (
                argument
                    .as_expression()
                    .map(Expression::without_parentheses),
                param,
            ) {
                (Some(Expression::ArrayExpression(array)), Some(param)) if want.is_none() => {
                    match self.literal_elements(array, param) {
                        Some(kept) => {
                            again = true;
                            kept
                        }
                        None => ty,
                    }
                }
                _ => ty,
            };
            if again {
                literal.push((at, unsaid));
            }
            if !self.arena.generics(ty).is_empty()
                && self
                    .sig_param(f, at)
                    .is_some_and(|(want, _)| matches!(self.arena.kind(want), Kind::Function(_)))
            {
                named.push((at, ty));
                continue;
            }
            // A generic function given where no function is wanted says
            // nothing of its own type parameters: they are let by.
            types[at] = Some(self.arena.erase(ty));
        }
        // Each held back is read in its place, told its parameters as
        // what is read before it makes them, so that what one function
        // gives tells the next (`chain(1, x => "s", s => s.length)`).
        for at in 0..arguments.len() {
            let held = named
                .iter()
                .find(|(place, _)| *place == at)
                .map(|(_, ty)| *ty);
            if held.is_none() && !written_function(&arguments[at]) {
                continue;
            }
            let partial = self.instantiate_with(f, &types, true);
            let left = self.arena.generics(partial).to_vec();
            let mut keep = Keep::No;
            let want = self.sig_param(partial, at).map(|(ty, _)| {
                // What it returns where a template stands is read as what
                // the template extends, so that a string it returns is kept.
                let returning = self.arena.returning_templates(ty);
                if returning != ty {
                    keep = Keep::Infer;
                }
                self.arena.substitute(returning, &|param| {
                    left.contains(&param).then_some(Ty::ERROR)
                })
            });
            types[at] = Some(match held {
                Some(ty) => match want {
                    Some(want) if matches!(self.arena.kind(want), Kind::Function(_)) => {
                        let ty = self.fit(ty, want);
                        self.arena.erase(ty)
                    }
                    _ => self.arena.erase(ty),
                },
                None => {
                    self.own_literal = keep;
                    self.argument(&arguments[at], want)
                }
            });
        }
        let f = self.put(call, |checker| checker.instantiate_with(f, &types, false));
        // Such an array is then what it is written for, as any array
        // literal is: `["a", "b"]` goes into the `("a" | "b" | "c")[]` the
        // call makes of `T[]`, and is read quietly, as it has been read.
        // One read quietly the first time says now what is wrong in it.
        for (at, unsaid) in literal {
            if let Some((want, _)) = self.sig_param(f, at) {
                self.quiet += u32::from(!unsaid);
                types[at] = Some(self.argument(&arguments[at], Some(want)));
                self.quiet -= u32::from(!unsaid);
            }
        }
        let types = types
            .into_iter()
            .map(|ty| ty.unwrap_or(Ty::ERROR))
            .collect();
        (f, types)
    }

    /// What of `want` is no type parameter's: of a record, its members,
    /// with `unknown` for a type parameter's, which takes what is written
    /// there and keeps the member, so that the arm of a union it is in is
    /// still one the object fits; of a union, that of each member; nothing
    /// where all of it is.
    fn fixed(&mut self, want: Ty) -> Option<Ty> {
        if !self.arena.is_generic(want) {
            return Some(want);
        }
        match self.arena.kind(want).clone() {
            Kind::Record(fields) => {
                let fields: Vec<Field> = fields
                    .into_vec()
                    .into_iter()
                    .map(|field| {
                        if self.arena.is_generic(field.ty) {
                            Field {
                                ty: Ty::UNKNOWN,
                                ..field
                            }
                        } else {
                            field
                        }
                    })
                    .collect();
                Some(self.arena.intern(Kind::Record(fields.into_boxed_slice())))
            }
            Kind::Indexed(indexed) => Some(self.arena.map_indexed(&indexed, &mut |arena, ty| {
                if arena.is_generic(ty) {
                    Ty::UNKNOWN
                } else {
                    ty
                }
            })),
            Kind::Union(parts) => {
                let parts: Vec<Ty> = parts.iter().filter_map(|part| self.fixed(*part)).collect();
                (!parts.is_empty()).then(|| self.arena.union(parts))
            }
            _ => None,
        }
    }

    /// `array.filter(predicate)`: as TypeScript 5.5 does for a predicate
    /// that says what it keeps (`isRow`, of `v is Row`), an array of that.
    /// A function with no written return type says one where its body
    /// does (`(v) => v !== undefined`), as `callable` infers it.
    fn filter(&mut self, receiver: Ty, call: &CallExpression<'a>) -> Ty {
        let Some(sig) = builtins::method_sig(&mut self.arena, receiver, Method::Array("filter"))
        else {
            return self.loose_args(&call.arguments);
        };
        let f = self.arena.function(sig);
        let (ret, given) = self.apply_with_at(f, &call.arguments, call.span, call_name(call));
        let Kind::Array { elem, .. } = *self.arena.kind(receiver) else {
            return ret;
        };
        match self.guarded_by(elem, given.first().copied()) {
            Some(told) => self.arena.array(told, false),
            None => ret,
        }
    }

    /// What `predicate`, given each item of type `elem`, says those it
    /// takes are, where it is a guard of one.
    fn guarded_by(&mut self, elem: Ty, predicate: Option<Ty>) -> Option<Ty> {
        let Kind::Function(sig) = self.arena.kind(predicate?) else {
            return None;
        };
        let guard = sig.guard?;
        let told = guard.param == 0 && !guard.asserts && self.takes(elem, guard.ty);
        told.then_some(guard.ty)
    }

    /// The guard of the function `call` calls, and the argument it narrows.
    pub(super) fn guard_of<'c>(
        &mut self,
        call: &'c CallExpression<'a>,
    ) -> Option<(Guard, &'c Expression<'a>)> {
        self.quiet += 1;
        let callee = match &call.callee {
            Expression::Identifier(id) => self.name(id),
            Expression::StaticMemberExpression(m) => {
                let (object, member) = self.static_member(m, &mut false);
                let name = m.property.name.as_str();
                self.called_method(object, name, member).unwrap_or(member)
            }
            callee => self.expr(callee, None),
        };
        let mut callee = self.written_arguments(callee, call.type_arguments.as_deref(), call.span);
        // What a guard of a type parameter narrows to is what the
        // arguments make of it, read as the call reads them: `given(maybe)`
        // of `value is T`. Where the call was read, as it was then; an
        // argument that assigns (`given(v, v = "s")`) would read otherwise
        // now.
        if !self.arena.generics(callee).is_empty() {
            callee = match self.generic_call {
                Some((module, span, made)) if module == self.module && span == call.span => made,
                _ => self.read_generic(callee, &call.arguments, call.span).0,
            };
        }
        self.quiet -= 1;
        let Kind::Function(sig) = self.arena.kind(callee) else {
            return None;
        };
        let guard = sig.guard?;
        match call.arguments.get(guard.param)? {
            Argument::SpreadElement(_) => None,
            argument => Some((guard, argument.to_expression())),
        }
    }

    /// `f` with the type arguments a call writes (`first<Row>(rows)`) in
    /// place of the type parameters it declares, each by its place: as
    /// many as it declares (TypeScript's TS2558), each what its parameter
    /// `extends` (TS2344).
    fn written_arguments(
        &mut self,
        f: Ty,
        written: Option<&TSTypeParameterInstantiation<'a>>,
        call: Span,
    ) -> Ty {
        let f = self.arena.called(f);
        let Some(written) = written else {
            return f;
        };
        if !matches!(self.arena.kind(f), Kind::Function(_)) {
            return f;
        }
        let generics = self.arena.generics(f).to_vec();
        let types: Vec<Ty> = written.params.iter().map(|ty| self.annot(ty)).collect();
        if types.len() != generics.len() {
            let (count, given) = (generics.len(), types.len());
            self.report(
                Code::TsAssignType,
                format!("this call takes {count} type arguments, and is given {given}"),
                listed_span(written),
            );
            return self.arena.erase(f);
        }
        let with: Vec<(Ty, Ty)> = generics
            .iter()
            .copied()
            .zip(types.iter().copied())
            .collect();
        for ((&param, &ty), annotation) in generics.iter().zip(&types).zip(&written.params) {
            let constraint = self.constraint_under(param, &with, &generics);
            if !self.takes(constraint, ty) {
                let name = match self.arena.kind(param) {
                    Kind::Param { name, .. } => name.to_string(),
                    _ => String::new(),
                };
                let (given, wanted) = (self.word(ty), self.word(constraint));
                self.report(
                    Code::TsAssignType,
                    format!("`{name}` extends {wanted}, and is given {given}"),
                    annotation.span(),
                );
            }
        }
        self.put(call, |checker| checker.arena.specialize(f, &with))
    }

    /// What the type parameter `param` `extends`, with those of `generics`
    /// put as `with` says and the others of them let by.
    fn constraint_under(&mut self, param: Ty, with: &[(Ty, Ty)], generics: &[Ty]) -> Ty {
        let Kind::Param { constraint, .. } = *self.arena.kind(param) else {
            return Ty::UNKNOWN;
        };
        self.arena.substitute(constraint, &|other| {
            with.iter()
                .find(|(p, _)| *p == other)
                .map(|(_, ty)| *ty)
                .or_else(|| generics.contains(&other).then_some(Ty::ERROR))
        })
    }

    /// The generic function `f` as a call with arguments of `given` types
    /// makes it, as TypeScript infers: each type parameter it declares is
    /// what the arguments give where it stands in a parameter, widened
    /// unless the function returns it as it is, or what it `extends` where
    /// they give nothing or what does not meet it, which the argument is
    /// then held to. Where `partial` holds, a type parameter the arguments
    /// read so far give nothing for is still the function's.
    fn instantiate_with(&mut self, f: Ty, given: &[Option<Ty>], partial: bool) -> Ty {
        let generics = self.arena.generics(f).to_vec();
        if generics.is_empty() {
            return f;
        }
        let mut found = Vec::new();
        for (at, ty) in given.iter().enumerate() {
            if let (Some(ty), Some((want, _))) = (ty, self.sig_param(f, at)) {
                self.infer(want, *ty, &mut found);
            }
        }
        let ret = self.sig_ret(f);
        let mut with = Vec::with_capacity(generics.len());
        for param in self.arena.in_bound_order(&generics) {
            // `U extends T` extends what `T` was found to be.
            let constraint = self.constraint_under(param, &with, &generics);
            let candidates: Vec<Given> = found
                .iter()
                .filter(|(p, _)| *p == param)
                .map(|(_, given)| given.clone())
                .collect();
            let ty = if candidates.is_empty() {
                if partial {
                    continue;
                }
                constraint
            } else {
                // tsc's `hasPrimitiveConstraint`: `K extends string` keeps
                // the `"a"` it is given, as `Record<K, V>` names it.
                let primitive = self.arena.parts(constraint).iter().any(|part| {
                    matches!(
                        self.arena.kind(*part),
                        Kind::String
                            | Kind::Number
                            | Kind::Boolean
                            | Kind::Str(_)
                            | Kind::Num(_)
                            | Kind::Bool(_)
                            | Kind::Null
                            | Kind::Undefined
                            | Kind::Void
                            | Kind::Enum { .. }
                    )
                });
                let kept = primitive || self.arena.parts(ret).contains(&param);
                let candidates: Vec<Ty> = candidates
                    .into_iter()
                    .map(|given| match given {
                        Given::Ty(ty) if kept => ty,
                        Given::Ty(ty) => self.arena.widen(ty),
                        // What a template reads of a string stays a literal.
                        Given::Made(kind) => self.arena.intern(kind),
                    })
                    .collect();
                let ty = self.arena.union(candidates);
                if self.takes(constraint, ty) {
                    ty
                } else {
                    constraint
                }
            };
            with.push((param, ty));
        }
        self.arena.specialize(f, &with)
    }

    /// What `given` makes of the type parameters in `want`, the type it
    /// is given for: each one met, beside what stands in its place.
    pub(super) fn infer(&self, want: Ty, given: Ty, found: &mut Vec<(Ty, Given)>) {
        if !self.arena.is_generic(want) || given == Ty::NEVER {
            return;
        }
        if !matches!(
            self.arena.kind(want),
            Kind::Function(_) | Kind::Record(_) | Kind::Indexed(_) | Kind::Array { .. }
        ) {
            return self.infer_in(want, given, found);
        }
        // Each pair once for `found`: a type may refer to itself, and what
        // it gives a second time is what it gave.
        let into = std::ptr::from_ref(found).addr();
        let mut inferring = self.inferring.borrow_mut();
        let outermost = inferring.last().is_none_or(|(of, _)| *of != into);
        if outermost {
            inferring.push((into, HashSet::new()));
        }
        let (_, met) = inferring.last_mut().expect("the one under way");
        let first = met.insert((want, given));
        drop(inferring);
        if first {
            self.infer_in(want, given, found);
        }
        if outermost {
            self.inferring.borrow_mut().pop();
        }
    }

    /// `infer`, of a pair it has not met.
    fn infer_in(&self, want: Ty, given: Ty, found: &mut Vec<(Ty, Given)>) {
        if let Some(parts) = self.arena.met_parts(want) {
            for part in parts {
                self.infer(*part, given, found);
            }
            return;
        }
        if let Kind::Meet(parts) = self.arena.kind(given)
            && !matches!(self.arena.kind(want), Kind::Param { .. } | Kind::Union(_))
        {
            for part in parts {
                self.infer(want, *part, found);
            }
            return;
        }
        match self.arena.kind(want) {
            Kind::Param { .. } => found.push((want, Given::Ty(given))),
            // What stands there says nothing of `T`: it is held to what
            // the rest of the call makes of it.
            Kind::NoInfer(_) => {}
            Kind::Union(parts) => {
                // `T | undefined` given `Box | undefined`: what the other
                // members take is theirs, and `T` is what is left.
                let (params, others): (Vec<Ty>, Vec<Ty>) = parts
                    .iter()
                    .copied()
                    .partition(|part| matches!(self.arena.kind(*part), Kind::Param { .. }));
                for part in self.arena.members(given) {
                    if others
                        .iter()
                        .any(|other| !self.arena.is_generic(*other) && self.takes(*other, part))
                    {
                        continue;
                    }
                    // `` `k${T}` | T `` given `"ka"`: what a template reads
                    // of it is `T`, and not the whole.
                    if let Kind::Str(_) | Kind::Template(_) | Kind::String = self.arena.kind(part) {
                        let before = found.len();
                        for other in &others {
                            if let Kind::Template(_) = self.arena.kind(*other) {
                                self.infer(*other, part, found);
                            }
                        }
                        if found.len() > before {
                            continue;
                        }
                    }
                    // Of the members shaped as it is, the one whose tag
                    // (`kind: "b"`) it carries: what is in its place there
                    // is what the others are not.
                    let shaped: Vec<Ty> = others
                        .iter()
                        .copied()
                        .filter(|other| {
                            self.arena.is_generic(*other)
                                && std::mem::discriminant(self.arena.kind(*other))
                                    == std::mem::discriminant(self.arena.kind(part))
                        })
                        .collect();
                    // Of those, the one whose members it has by name
                    // (`{ b: T }` of `{ a: T } | { b: T }`, given `{ b: 1 }`),
                    // wherever that is written.
                    let shaped = shaped
                        .iter()
                        .find(|other| {
                            self.tagged_as(**other, part) && self.has_members(**other, part)
                        })
                        .or_else(|| shaped.iter().find(|other| self.tagged_as(**other, part)))
                        .or(shaped.first());
                    match (shaped, params.as_slice()) {
                        (Some(other), _) => self.infer(*other, part, found),
                        (None, [param]) => found.push((*param, Given::Ty(part))),
                        _ => {}
                    }
                }
            }
            _ if matches!(self.arena.kind(given), Kind::Union(_)) => {
                for part in self.arena.members(given) {
                    self.infer(want, part, found);
                }
            }
            Kind::Template(pattern) => self.infer_template(pattern, given, found),
            Kind::Array { elem, .. } => {
                if let Some((of, _)) = self.arena.elem_of(given) {
                    self.infer(*elem, of, found);
                }
            }
            Kind::Tuple(tuple) => match self.arena.kind(given) {
                // Lined up as `takes` lines them up: those before a rest
                // from the start, those after it from the end, and the
                // rest takes what is between them (`T` of
                // `[...string[], T]` given `[string, string, number]` is a
                // number).
                Kind::Tuple(of) => {
                    let rest_of = |elems: &[Elem]| elems.iter().position(|e| e.place == Slot::Rest);
                    match (rest_of(&tuple.elems), rest_of(&of.elems)) {
                        (_, None) => {
                            let count = of.elems.len();
                            for (at, given) in of.elems.iter().enumerate() {
                                if let Some(place) = tuple.place_of(at, count) {
                                    self.infer(place.ty, given.ty, found);
                                }
                            }
                        }
                        (Some(start), Some(from)) => {
                            let (wants, gives) = (tuple.elems.len(), of.elems.len());
                            let head = start.min(from);
                            let tail = (wants - start - 1).min(gives - from - 1);
                            for at in 0..head {
                                self.infer(tuple.elems[at].ty, of.elems[at].ty, found);
                            }
                            for back in 1..=tail {
                                let (want, given) =
                                    (tuple.elems[wants - back], of.elems[gives - back]);
                                self.infer(want.ty, given.ty, found);
                            }
                            for given in &of.elems[head..gives - tail] {
                                self.infer(tuple.elems[start].ty, given.ty, found);
                            }
                        }
                        // A tuple of any length goes into none of a fixed
                        // one's: said where it is given.
                        (None, Some(_)) => {
                            for (want, given) in tuple.elems.iter().zip(of.elems.iter()) {
                                self.infer(want.ty, given.ty, found);
                            }
                        }
                    }
                }
                Kind::Array { elem: of, .. } => {
                    for want in tuple.elems.iter() {
                        self.infer(want.ty, *of, found);
                    }
                }
                _ => {}
            },
            Kind::Promise(value) => {
                if let Kind::Promise(of) = self.arena.kind(given) {
                    self.infer(*value, *of, found);
                }
            }
            Kind::Iterator { yields, .. } => {
                if let Kind::Iterator { yields: of, .. } | Kind::Generator { yields: of, .. } =
                    self.arena.kind(given)
                {
                    self.infer(*yields, *of, found);
                }
            }
            Kind::Map { key, value } => {
                if let Kind::Map { key: k, value: v } = self.arena.kind(given) {
                    self.infer(*key, *k, found);
                    self.infer(*value, *v, found);
                }
            }
            Kind::Record(fields) => {
                if let Kind::Record(_) = self.arena.kind(given) {
                    for field in fields.iter() {
                        if let Some(given) = self.arena.same_field(given, field) {
                            self.infer(field.ty, given.ty, found);
                        }
                    }
                }
            }
            // What each key it covers reads: `T` of `{ [key: string]: T }`
            // given `{ a: 1 }` is a number.
            Kind::Indexed(indexed) => {
                // A `Record`'s members are its shape's; `keyed` has none.
                let kind = self.arena.kind(given);
                let (Some((given_fields, ..)), Some(keyed)) = (kind.shape(), kind.keyed()) else {
                    return;
                };
                for field in indexed.fields.iter() {
                    if let Some(given) = self.arena.same_field(given, field) {
                        self.infer(field.ty, given.ty, found);
                    }
                }
                // Each index signature is told what each member and index
                // signature of `given` whose keys are of its key reads, and
                // what each index signature of `given` its keys are of reads
                // (tsc's applicable index: a string one reads a number or
                // template key only where no other index signature does).
                let wanted = [
                    (IndexKey::String, indexed.string),
                    (IndexKey::Number, indexed.number),
                    (IndexKey::Symbol, indexed.symbol),
                ]
                .into_iter()
                .filter_map(|(key, index)| Some((key, index?)))
                .chain(
                    indexed
                        .patterns
                        .iter()
                        .map(|(pattern, index)| (IndexKey::Pattern(pattern.clone()), *index)),
                );
                for (key, index) in wanted {
                    let fields = given_fields.iter().filter(|f| match &key {
                        IndexKey::String => !f.symbol,
                        IndexKey::Number => !f.symbol && is_number_name(&f.name),
                        IndexKey::Symbol => f.symbol,
                        IndexKey::Pattern(pattern) => pattern.holds(f),
                        IndexKey::Literal(_) | IndexKey::Numeral(_) => false,
                    });
                    let numbers = keyed.patterns.iter().filter(|(q, _)| q.is_number());
                    let indexes: Vec<Index> = match &key {
                        IndexKey::String => keyed
                            .string
                            .into_iter()
                            .chain(keyed.number)
                            .chain(keyed.patterns.iter().map(|(_, index)| *index))
                            .collect(),
                        IndexKey::Number => keyed
                            .number
                            .into_iter()
                            .chain(numbers.map(|(_, index)| *index))
                            .chain(keyed.string.filter(|_| keyed.number.is_none()))
                            .collect(),
                        IndexKey::Symbol => keyed.symbol.into_iter().collect(),
                        IndexKey::Pattern(pattern) => {
                            let number = keyed.number.filter(|_| pattern.is_number());
                            let covering = keyed.patterns.iter().any(|(q, _)| q.covers(pattern));
                            number
                                .into_iter()
                                .chain(
                                    keyed
                                        .patterns
                                        .iter()
                                        .filter(|(q, _)| pattern.covers(q) || q.covers(pattern))
                                        .map(|(_, index)| *index),
                                )
                                .chain(keyed.string.filter(|_| number.is_none() && !covering))
                                .collect()
                        }
                        IndexKey::Literal(_) | IndexKey::Numeral(_) => Vec::new(),
                    };
                    let given: Vec<Ty> = fields
                        .map(|f| f.ty)
                        .chain(indexes.iter().map(|index| index.value))
                        .collect();
                    for given in given {
                        self.infer(index.value, given, found);
                    }
                }
            }
            Kind::Function(sig) => {
                if let Kind::Function(of) = self.arena.kind(given) {
                    for (param, given) in sig.params.iter().zip(of.params.iter()) {
                        self.infer(param.ty, given.ty, found);
                    }
                    self.infer(sig.ret, of.ret, found);
                }
            }
            _ => {}
        }
    }

    /// What `given` makes of the type parameters in the template `pattern`,
    /// as tsc's `inferToTemplateLiteralType`: each hole is what it reads of
    /// a string literal or of another template. One that does not read it
    /// says nothing, or `never` where it is of no text (`` `${T}${U}` ``
    /// given a `string`).
    fn infer_template(&self, pattern: &Pattern, given: Ty, found: &mut Vec<(Ty, Given)>) {
        if given == Ty::ERROR {
            for hole in pattern.open_holes() {
                self.infer_given(hole, Given::Ty(given), found);
            }
            return;
        }
        let source = match self.arena.kind(given) {
            Kind::Str(text) => Some(Pattern(Box::new([Piece::Text(text.clone())]))),
            Kind::Template(source) => Some(source.clone()),
            _ => None,
        };
        if pattern.is_cased() {
            // `Uppercase<T>` reads another `Uppercase` alone.
            if let Some(source) = &source
                && let ([want], [given]) = (&*pattern.0, &*source.0)
            {
                self.infer_cased(want, given, found);
            }
            return;
        }
        let Some((source, read)) = source
            .as_ref()
            .and_then(|source| Some((source, pattern.given(source)?)))
        else {
            let text = |piece: &Piece| matches!(piece, Piece::Text(_));
            if !pattern.0.iter().any(text) {
                for piece in &pattern.0 {
                    if let Piece::Hole(hole) = piece {
                        self.infer_given(*hole, Given::Ty(Ty::NEVER), found);
                    }
                }
            }
            return;
        };
        // Whether the two have the same texts, so that each hole reads one.
        let alike = pattern.0.len() == source.0.len()
            && pattern.0.iter().zip(&source.0).all(|pair| match pair {
                (Piece::Text(want), Piece::Text(given)) => want == given,
                (Piece::Text(_), _) | (_, Piece::Text(_)) => false,
                _ => true,
            });
        for (hole, read) in read {
            match hole {
                Piece::Hole(of) => {
                    let given = match read.as_slice() {
                        [] => self.text_given(*of, ""),
                        [Piece::Text(text)] => self.text_given(*of, text),
                        [one]
                            if alike
                                && let Some(alone) = hole_type(one)
                                && self.takes(self.arena.bound(*of), self.arena.bound(alone)) =>
                        {
                            Given::Ty(alone)
                        }
                        _ => given_template(read),
                    };
                    self.infer_given(*of, given, found);
                }
                hole => {
                    if let [given] = read.as_slice() {
                        self.infer_cased(hole, given, found);
                    }
                }
            }
        }
    }

    /// What the hole `given` makes of the type parameters in the cased hole
    /// `want`: what is in the case, where it is the same one, and nothing
    /// of any other.
    fn infer_cased(&self, want: &Piece, given: &Piece, found: &mut Vec<(Ty, Given)>) {
        let (Piece::Cased(case, want), Piece::Cased(given_case, given)) = (want, given) else {
            return;
        };
        if case != given_case {
            return;
        }
        match &**want {
            Piece::Hole(of) => {
                let given = hole_type(given)
                    .map_or_else(|| given_template(vec![(**given).clone()]), Given::Ty);
                self.infer_given(*of, given, found);
            }
            want => self.infer_cased(want, given, found),
        }
    }

    /// `given` for the type of a template's hole: a type parameter, or an
    /// intersection each part of which is given it.
    fn infer_given(&self, want: Ty, given: Given, found: &mut Vec<(Ty, Given)>) {
        match (self.arena.kind(want), given) {
            (Kind::Param { .. }, given) => found.push((want, given)),
            (Kind::NoInfer(_), _) => {}
            (Kind::Meet(parts), given) => {
                for part in parts {
                    self.infer_given(*part, given.clone(), found);
                }
            }
            (_, Given::Ty(given)) => self.infer(want, given, found),
            (_, Given::Made(_)) => {}
        }
    }

    /// What a template's hole of the type `hole` is given where it reads
    /// `text`: the string, or, of a type parameter that extends no
    /// `string`, the first of what it extends that the text writes, in
    /// tsc's order: `2` of `"k2"` for `` `k${T}` `` where
    /// `T extends 1 | 2`.
    fn text_given(&self, hole: Ty, text: &str) -> Given {
        let string = Given::Made(Kind::Str(text.into()));
        if !matches!(self.arena.kind(hole), Kind::Param { .. }) {
            return string;
        }
        let bounds = self.arena.members(self.arena.bound(hole));
        let bound = |of: &dyn Fn(&Kind) -> bool| bounds.iter().any(|b| of(self.arena.kind(*b)));
        if bound(&|kind| match kind {
            Kind::String | Kind::Color | Kind::Unknown | Kind::Error => true,
            Kind::Template(pattern) => pattern.matches(text),
            Kind::Str(name) => **name == *text,
            _ => false,
        }) {
            return string;
        }
        // Only a number as JavaScript writes it is one: `"01"` is not.
        let number = text
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && number_key(*n) == text);
        if let Some(number) = number
            && bound(&|kind| match kind {
                Kind::Number => true,
                Kind::Num(bits) => f64::from_bits(*bits) == number,
                _ => false,
            })
        {
            return Given::Made(Kind::Num(number.to_bits()));
        }
        match text {
            "true" | "false"
                if bound(&|kind| match kind {
                    Kind::Boolean => true,
                    Kind::Bool(value) => *value == (text == "true"),
                    _ => false,
                }) =>
            {
                Given::Ty(if text == "true" { Ty::TRUE } else { Ty::FALSE })
            }
            "undefined" if bound(&|kind| matches!(kind, Kind::Undefined | Kind::Void)) => {
                Given::Ty(Ty::UNDEFINED)
            }
            "null" if bound(&|kind| matches!(kind, Kind::Null)) => Given::Ty(Ty::NULL),
            _ => string,
        }
    }

    /// `found`, each a type: what a template gave is made one.
    fn made(&mut self, found: Vec<(Ty, Given)>) -> Vec<(Ty, Ty)> {
        found
            .into_iter()
            .map(|(param, given)| match given {
                Given::Ty(ty) => (param, ty),
                Given::Made(kind) => (param, self.arena.intern(kind)),
            })
            .collect()
    }

    /// Whether `given` has what the record `want` fixes, its members of no
    /// type parameter: the arm of a tagged union it is.
    fn tagged_as(&self, want: Ty, given: Ty) -> bool {
        let (Kind::Record(fields), Kind::Record(_)) =
            (self.arena.kind(want), self.arena.kind(given))
        else {
            return true;
        };
        fields
            .iter()
            .filter(|field| !self.arena.is_generic(field.ty))
            .all(|field| match self.arena.same_field(given, field) {
                Some(given) => self.takes(field.ty, given.ty),
                None => field.optional,
            })
    }

    /// Whether `given` has each member the record `want` needs, by name.
    fn has_members(&self, want: Ty, given: Ty) -> bool {
        let (Kind::Record(fields), Kind::Record(_)) =
            (self.arena.kind(want), self.arena.kind(given))
        else {
            return true;
        };
        fields
            .iter()
            .filter(|field| !field.optional)
            .all(|field| self.arena.same_field(given, field).is_some())
    }

    /// Whether `e` is a call of a function said to return `never`, after
    /// which nothing runs. TypeScript takes that only of a function each
    /// name of which is declared with a written type.
    fn never_returns(&mut self, e: &Expression<'a>) -> bool {
        let Expression::CallExpression(call) = e.without_parentheses() else {
            return false;
        };
        let mut root = call.callee.without_parentheses();
        while let Expression::StaticMemberExpression(m) = root {
            root = m.object.without_parentheses();
        }
        let Expression::Identifier(id) = root else {
            return false;
        };
        if self
            .local(id.name.as_str())
            .is_some_and(|local| self.inferred.contains(&local.id))
        {
            return false;
        }
        self.quiet += 1;
        let callee = self.expr(&call.callee, None);
        self.quiet -= 1;
        let callee = self.arena.called(callee);
        matches!(self.arena.kind(callee), Kind::Function(sig) if sig.ret == Ty::NEVER)
    }

    /// Whether TypeScript narrows by an assertion called as `callee`: only
    /// where each name of it is declared with a written type (TS2775). A
    /// function of QML's scope is reached through the object it is a member
    /// of, whose type the file does not write, so it is reported, and
    /// narrows nothing.
    fn asserts_through_typed(&mut self, callee: &Expression<'a>) -> bool {
        let mut root = callee.without_parentheses();
        while let Expression::StaticMemberExpression(m) = root {
            root = m.object.without_parentheses();
        }
        let Expression::Identifier(id) = root else {
            return true;
        };
        let name = id.name.as_str();
        let typed = match self.local(name) {
            Some(local) => !self.inferred.contains(&local.id),
            None if self.module.is_some() => true,
            // An import of a module is declared by the module.
            None => matches!(
                self.c.lookup(name, id.span.start).and_then(|r| r.target),
                Some(Target::Namespace(_) | Target::Imported { .. } | Target::Global(_)) | None
            ),
        };
        if !typed {
            let fix = if self.local(name).is_some() {
                format!("write the type of `{name}` where it is declared")
            } else {
                "move it into a TypeScript module the file imports".into()
            };
            self.report(
                Code::TsAssignType,
                format!(
                    "`{}` asserts, and TypeScript narrows by an assertion only through names declared with a type, which `{name}` is not (TS2775): {fix}",
                    self.text(callee.span())
                ),
                callee.span(),
            );
        }
        typed
    }

    /// What a guard of `to` being `sense` leaves of `now`, as TypeScript
    /// narrows by a type predicate. Where it is true, for each type of
    /// `to`: the parts of `now` that are one, and it itself where it is one
    /// of a part. Where nothing is either, the value is of both types,
    /// their intersection (`never` for a `number` that is a `string`).
    /// Where it is false: the parts it would not have kept.
    pub(super) fn narrow_guard(&mut self, now: Ty, to: Ty, sense: bool) -> Ty {
        if now == Ty::UNKNOWN || now == Ty::ERROR {
            return if sense { to } else { now };
        }
        let parts = self.arena.members(now);
        let mut kept = Vec::new();
        for of in self.arena.members(to) {
            let before = kept.len();
            for &part in &parts {
                if self.is_within(part, of, true) {
                    kept.push(part);
                } else if self.is_within(of, part, true) {
                    kept.push(of);
                }
            }
            if kept.len() > before {
                continue;
            }
            // What a type parameter stands for may be one where what it
            // `extends` may.
            for &part in &parts {
                if let Kind::Param { constraint, .. } = *self.arena.kind(part)
                    && self.is_within(of, constraint, true)
                {
                    kept.push(self.arena.meet([part, of]));
                }
            }
        }
        if !sense {
            let rest: Vec<Ty> = parts
                .into_iter()
                .filter(|part| !kept.contains(part))
                .collect();
            return self.arena.union(rest);
        }
        if !kept.is_empty() {
            return self.arena.union(kept);
        }
        // Neither is all the other is: the one that goes where the other
        // is wanted, which an optional member it has not keeps apart.
        if self.takes(to, now) {
            now
        } else if self.takes(now, to) {
            to
        } else {
            self.arena.meet([now, to])
        }
    }

    /// Whether each value of `ty` is an `of` by what `ty` says, TypeScript's
    /// subtype: it goes there, and has each member `of` has, an optional
    /// one too, which a value that goes there may lack. `strict` is
    /// `takes_as`'s.
    pub(super) fn is_within(&mut self, ty: Ty, of: Ty, strict: bool) -> bool {
        if !self.takes_as(of, ty, strict) {
            return false;
        }
        let of = self.arena.object_part(of);
        let Some((fields, ..)) = of.and_then(|of| self.arena.kind(of).shape()) else {
            return true;
        };
        let mut whole = ty;
        while let Kind::Param { constraint, .. } = *self.arena.kind(whole) {
            whole = constraint;
        }
        let has = self.arena.object_part(whole);
        fields.iter().all(|field| {
            !field.optional || has.is_some_and(|has| self.arena.same_field(has, field).is_some())
        })
    }

    /// `array.map(callback)`: an array of what the callback gives.
    fn map(&mut self, receiver: Ty, call: &CallExpression<'a>) -> Ty {
        match self.mapped(receiver, call) {
            Some(given) => self.arena.array(given, false),
            None => Ty::ERROR,
        }
    }

    /// What the callback that `call`, a `map` or a `flatMap` of the array
    /// `receiver`, passes gives for each element.
    fn mapped(&mut self, receiver: Ty, call: &CallExpression<'a>) -> Option<Ty> {
        let Kind::Array { elem, .. } = *self.arena.kind(receiver) else {
            self.loose_args(&call.arguments);
            return None;
        };
        let want = self.callback(
            vec![
                ("value", elem, false),
                ("index", Ty::NUMBER, false),
                ("array", receiver, false),
            ],
            Ty::ERROR,
        );
        let mut result = None;
        for (at, argument) in call.arguments.iter().enumerate() {
            let ty = self.argument(argument, (at == 0).then_some(want));
            if at == 0 {
                let given = self.sig_ret(ty);
                result = Some(self.arena.widen(given));
            }
        }
        result
    }

    /// `array.flatMap(callback)`: an array of what the callback gives, or
    /// of the elements of the arrays it gives.
    fn flat_map(&mut self, receiver: Ty, call: &CallExpression<'a>) -> Ty {
        let given = self.mapped(receiver, call);
        let flat = given.and_then(|given| self.flattened(given, 1));
        match flat {
            Some(items) => self.arena.array(items, false),
            None => Ty::ERROR,
        }
    }

    /// `array.flat(depth?)`, as lib's `FlatArray` types it: an array of the
    /// elements, those that are arrays taken apart `depth` times, once where
    /// none is written. A depth that is no literal is let by.
    fn flat(&mut self, receiver: Ty, call: &CallExpression<'a>) -> Ty {
        let method = Method::Array("flat");
        let Some(sig) = builtins::value_sig(&mut self.arena, receiver, method) else {
            return self.loose_args(&call.arguments);
        };
        let f = self.arena.function(sig);
        let (ret, _) = self.apply_with_at(f, &call.arguments, call.span, call_name(call));
        // As deep as lib's `FlatArray` counts.
        const DEEPEST: f64 = 20.0;
        let depth = match call.arguments.first() {
            None => 1,
            Some(Argument::NumericLiteral(depth))
                if depth.value.fract() == 0.0 && depth.value <= DEEPEST =>
            {
                depth.value as usize
            }
            Some(_) => return ret,
        };
        let Kind::Array { elem, .. } = *self.arena.kind(receiver) else {
            return ret;
        };
        match self.flattened(elem, depth) {
            Some(items) => self.arena.array(items, false),
            None => ret,
        }
    }

    /// What `items` are once those that are arrays are taken apart, `depth`
    /// times. `None` where one is not known, as a type parameter is not.
    fn flattened(&mut self, items: Ty, depth: usize) -> Option<Ty> {
        let mut items = items;
        for _ in 0..depth {
            let mut parts = Vec::new();
            for part in self.arena.members(items) {
                if matches!(self.arena.kind(part), Kind::Error | Kind::Param { .. }) {
                    return None;
                }
                parts.push(self.arena.elem_of(part).map_or(part, |(elem, _)| elem));
            }
            let flat = self.arena.union(parts);
            if flat == items {
                break;
            }
            items = flat;
        }
        Some(items)
    }

    /// `Array.from(items, map?)`: a new array of what is gone over in
    /// `items` (`iterated`), or of what an array-like has (`{ length: 3 }`),
    /// or of what `map` gives for each.
    fn array_from(&mut self, call: &CallExpression<'a>) -> Ty {
        let Some(elem) = self.items_given("Array.from", call, 1) else {
            return Ty::ERROR;
        };
        let Some(map) = call.arguments.get(1..2) else {
            return self.arena.array(elem, false);
        };
        // Nothing says what an array-like of a length alone has, so what
        // `map` writes its element is does.
        let item = match elem {
            Ty::UNKNOWN => any_params(map.first(), 0).first().copied().unwrap_or(elem),
            _ => elem,
        };
        let each = self.callback(
            vec![("v", item, false), ("k", Ty::NUMBER, false)],
            Ty::ERROR,
        );
        let takes = self.callback(vec![("mapfn", each, true)], Ty::ERROR);
        let (_, given) = self.apply_with(takes, map, call.span);
        let ret = given.first().map_or(Ty::ERROR, |&map| self.sig_ret(map));
        let made = self.arena.widen(ret);
        self.arena.array(made, false)
    }

    /// `Object.groupBy(items, by)`, or `Map.groupBy` where `map`, as
    /// TypeScript's lib types them: the items gone over, in an array for
    /// each key that `by` gives. A key of `Object.groupBy` is kept as it is
    /// written (`"even" | "odd"`), as `K extends PropertyKey` keeps it; one
    /// of `Map.groupBy` is what is wanted of the map, or widened where one
    /// literal written there is every key.
    fn group_by(&mut self, map: bool, call: &CallExpression<'a>, want: Option<Ty>) -> Ty {
        let callee = if map { "Map.groupBy" } else { "Object.groupBy" };
        let Some(elem) = self.items_given(callee, call, 2) else {
            return Ty::ERROR;
        };
        let Some(by) = call.arguments.get(1..2) else {
            return Ty::ERROR;
        };
        let key = match map {
            true => Ty::ERROR,
            false => self.arena.union([Ty::STRING, Ty::NUMBER, Ty::SYMBOL]),
        };
        let each = self.callback(
            vec![("item", elem, false), ("index", Ty::NUMBER, false)],
            key,
        );
        let takes = self.callback(vec![("keySelector", each, false)], Ty::ERROR);
        // A function written here gives its keys as they are written.
        self.keeps_returned = returns_unsaid(by.first());
        let (_, given) = self.apply_with(takes, by, call.span);
        self.keeps_returned = None;
        let fresh = std::mem::take(&mut self.returned_fresh);
        let key = given.first().map_or(Ty::ERROR, |&by| self.sig_ret(by));
        let value = self.arena.array(elem, false);
        if !map {
            return self.arena.mapped(key, value, true, false);
        }
        let wanted = want.and_then(|want| match *self.arena.kind(want) {
            Kind::Map { key, .. } => Some(key),
            _ => None,
        });
        let key = match wanted {
            Some(wanted) if self.takes(wanted, key) => wanted,
            _ => self.unit_widened(key, &fresh),
        };
        self.arena.intern(Kind::Map { key, value })
    }

    /// What the items of `call`'s first argument are, which `callee`, a
    /// function of lib's that also takes a callback, goes over: `least` of
    /// the two it needs. None where there are none to go over, once the
    /// rest is read, with an item TypeScript has as `unknown` there.
    fn items_given(&mut self, callee: &str, call: &CallExpression<'a>, least: usize) -> Option<Ty> {
        let count = call.arguments.len();
        if count < least {
            self.report(
                Code::TsAssignType,
                format!("this call needs {least} arguments, and is given {count}"),
                call_name(call),
            );
        }
        if count > 2 {
            self.report(
                Code::TsAssignType,
                format!("this call takes 2 arguments, and is given {count}"),
                past(&call.arguments, 2),
            );
        }
        let items = call.arguments.first()?;
        let given = self.argument(items, None);
        let elem = match self.iterated(given) {
            Items::Of(elem) => Some(elem),
            Items::Error => Some(Ty::ERROR),
            Items::Not => {
                let like = match callee {
                    "Array.from" => self.array_like_items(given),
                    _ => None,
                };
                if like.is_none() {
                    let word = self.word(given);
                    self.report(
                        Code::TsAssignType,
                        format!(
                            "`{callee}` takes what `for…of` goes over, as an array, a string or a \
                             `Map`; this gives it {word}"
                        ),
                        items.span(),
                    );
                }
                like
            }
        };
        if elem.is_none() {
            let each = self.callback(
                vec![("item", Ty::UNKNOWN, false), ("index", Ty::NUMBER, false)],
                Ty::ERROR,
            );
            for argument in call.arguments.iter().skip(1) {
                self.argument(argument, Some(each));
            }
        }
        elem
    }

    /// What the items of `given` are where it is lib's `ArrayLike<T>`, an
    /// object with a `length`: what a number reads off it, `unknown` where
    /// it has a `length` alone. None where it is none.
    fn array_like_items(&mut self, given: Ty) -> Option<Ty> {
        let mut items = Vec::new();
        for part in self.arena.members(given) {
            let kind = self.arena.kind(part);
            let (fields, ..) = kind.shape()?;
            let length = fields
                .iter()
                .find(|field| field.name.as_ref() == "length" && !field.symbol)?;
            let (length, optional) = (length.ty, length.optional);
            let index = kind.keyed().and_then(|keyed| keyed.number.or(keyed.string));
            match index {
                Some(index) => items.push(index.value),
                None => {
                    let numbered: Vec<Ty> = fields
                        .iter()
                        .filter(|field| {
                            !field.symbol
                                && !field.name.is_empty()
                                && field.name.bytes().all(|b| b.is_ascii_digit())
                        })
                        .map(|field| field.ty)
                        .collect();
                    match numbered.is_empty() {
                        true => items.push(Ty::UNKNOWN),
                        false => items.extend(numbered),
                    }
                }
            }
            if optional || !self.takes(Ty::NUMBER, length) {
                return None;
            }
        }
        (!items.is_empty()).then(|| self.arena.union(items))
    }

    /// `iterator.map(callback)` and `iterator.flatMap(callback)`: an
    /// iterator of what the callback gives, or of what that goes over.
    fn iterator_map(&mut self, receiver: Ty, flat: bool, call: &CallExpression<'a>) -> Ty {
        let Some(elem) = builtins::yielded(&self.arena, receiver) else {
            return self.loose_args(&call.arguments);
        };
        let ret = if flat {
            let iterable = web::iterable(&mut self.arena, Ty::UNKNOWN);
            let iterator = self.arena.intern(Kind::Iterator {
                yields: Ty::UNKNOWN,
                asynchronous: false,
                class: None,
            });
            self.arena.or(iterable, iterator)
        } else {
            Ty::ERROR
        };
        let each = self.callback(
            vec![("value", elem, false), ("index", Ty::NUMBER, false)],
            ret,
        );
        let takes = self.callback(vec![("callback", each, false)], Ty::ERROR);
        self.keeps_returned = returns_unsaid(call.arguments.first());
        let (_, given) = self.apply_with_at(takes, &call.arguments, call.span, call_name(call));
        self.keeps_returned = None;
        let fresh = std::mem::take(&mut self.returned_fresh);
        let made = given.first().map_or(Ty::ERROR, |&map| self.sig_ret(map));
        // A literal the callback writes widens where it is all that gives,
        // and one of a type it was given does not (`r => r.kind`). What an
        // array written there holds has widened with the array.
        let made = if flat {
            let mut items = Vec::new();
            for part in self.arena.members(made) {
                items.push(match *self.arena.kind(part) {
                    Kind::Iterator {
                        yields,
                        asynchronous: false,
                        ..
                    } => yields,
                    _ => match self.iterated(part) {
                        Items::Of(elem) => elem,
                        Items::Error | Items::Not => Ty::ERROR,
                    },
                });
            }
            self.arena.union(items)
        } else if let Kind::Promise(value) = *self.arena.kind(made) {
            let value = self.unit_widened(value, &fresh);
            self.arena.intern(Kind::Promise(value))
        } else {
            self.unit_widened(made, &fresh)
        };
        builtins::iterator_object(&mut self.arena, made)
    }

    /// `iterator.filter(predicate)` and `iterator.find(predicate)`: what a
    /// predicate that is a guard narrows the items to, else the items.
    fn iterator_told(&mut self, receiver: Ty, name: &'static str, call: &CallExpression<'a>) -> Ty {
        let method = Method::Iterator(name);
        let (Some(elem), Some(sig)) = (
            builtins::yielded(&self.arena, receiver),
            builtins::method_sig(&mut self.arena, receiver, method),
        ) else {
            return self.loose_args(&call.arguments);
        };
        let f = self.arena.function(sig);
        let (ret, given) = self.apply_with_at(f, &call.arguments, call.span, call_name(call));
        match self.guarded_by(elem, given.first().copied()) {
            Some(told) if name == "find" => self.arena.or(told, Ty::UNDEFINED),
            Some(told) => builtins::iterator_object(&mut self.arena, told),
            None => ret,
        }
    }

    /// `Object.values(o)` or `Object.entries(o)`, as TypeScript's lib types
    /// them: an array of what the object's fields hold, or of what an
    /// array's elements are. An object of no type the checker reads into
    /// fields gives `unknown` values, as lib's `values(o: {})` does with
    /// `any`. DECISION: an entry is let by (the checker has no tuples to
    /// say `[string, T]`), so `for (const [k, v] of Object.entries(o))`
    /// checks as it runs.
    fn object_fields(&mut self, name: &str, call: &CallExpression<'a>) -> Ty {
        let given = self.one_object_argument(call);
        if name == "entries" {
            return self.arena.array(Ty::ERROR, false);
        }
        let mut held = Vec::new();
        for part in self.arena.members(given) {
            match self.arena.kind(part) {
                Kind::Error => return self.arena.array(Ty::ERROR, false),
                // A symbol's member is no string key's, which alone
                // `Object.values` lists.
                Kind::Record(fields) => {
                    for field in fields.iter().filter(|field| !field.symbol) {
                        held.push(field.ty);
                        if field.optional {
                            held.push(Ty::UNDEFINED);
                        }
                    }
                }
                // What each string key reads: lib's `values<T>(o: { [s:
                // string]: T })`, which no symbol index signature is.
                Kind::Indexed(indexed) => {
                    for field in indexed.fields.iter().filter(|field| !field.symbol) {
                        held.push(field.ty);
                        if field.optional {
                            held.push(Ty::UNDEFINED);
                        }
                    }
                    let string = [indexed.string, indexed.number].into_iter().flatten();
                    let patterns = indexed.patterns.iter().map(|(_, index)| *index);
                    held.extend(string.chain(patterns).map(|index| index.value));
                }
                Kind::Array { elem, .. } => held.push(*elem),
                Kind::Tuple(tuple) => held.push(tuple.elem),
                _ => held.push(Ty::UNKNOWN),
            }
        }
        let elem = self.arena.union(held);
        self.arena.array(elem, false)
    }

    /// `Object.freeze(x)`: `x`, read-only, as lib's `Readonly<T>` is: an
    /// array becomes a readonly one and a record's fields readonly.
    fn object_freeze(&mut self, call: &CallExpression<'a>) -> Ty {
        let given = self.one_object_argument(call);
        let parts: Vec<Ty> = self
            .arena
            .members(given)
            .into_iter()
            .map(|part| self.arena.readonly(part))
            .collect();
        self.arena.union(parts)
    }

    /// `Object.assign(target, ...sources)`: the target, which it writes, as
    /// what the target and each source are together, `T & U & V & W` in
    /// lib's overloads. Of more than three sources it is let by, `any`
    /// there.
    ///
    /// The fields the sources give are written, so one the target declares
    /// readonly is `ts-readonly`, and so is a readonly array that a source
    /// writes anything to (docs/DIALECT.md §4.27, §5.1). DECISION: a
    /// source the checker reads no fields of (`unknown`, a class instance)
    /// is let by, as lib's `assign` checks none.
    fn object_assign(&mut self, call: &CallExpression<'a>) -> Ty {
        // The target is lib's `target: {}`, as `values`' argument is; the
        // sources are read, not held to a type.
        let (head, sources) = call.arguments.split_at(call.arguments.len().min(1));
        let target = self.object_argument("target", head, call.span);
        // Each key written: its text, and whether it is a symbol's.
        let mut written: Vec<(Box<str>, bool)> = Vec::new();
        // Whether a source writes anything: one with fields, or an array,
        // whose length its type does not say.
        let mut writes = false;
        let mut made = vec![target];
        for argument in sources {
            let ty = self.argument(argument, None);
            made.push(ty);
            for part in self.arena.members(ty) {
                match self.arena.kind(part) {
                    Kind::Record(fields) => {
                        writes |= !fields.is_empty();
                        written.extend(fields.iter().map(|f| (f.name.clone(), f.symbol)));
                    }
                    // Its keys are not known: it may write any.
                    Kind::Indexed(indexed) => {
                        writes = true;
                        written.extend(indexed.fields.iter().map(|f| (f.name.clone(), f.symbol)));
                    }
                    Kind::Array { .. } | Kind::Tuple(_) => writes = true,
                    _ => {}
                }
            }
        }
        let Some(first) = head.first() else {
            return Ty::ERROR;
        };
        let parts = self.arena.members(target);
        let array = writes
            && parts.iter().any(|&part| {
                self.arena
                    .elem_of(part)
                    .is_some_and(|(_, readonly)| readonly)
            });
        let field = written.into_iter().find(|(name, symbol)| {
            parts.iter().any(|&part| {
                let kind = self.arena.kind(part);
                match kind.shape() {
                    Some((fields, ..)) => {
                        match fields
                            .iter()
                            .find(|f| f.symbol == *symbol && f.name == *name)
                        {
                            Some(field) => field.readonly,
                            None if *symbol => kind
                                .keyed()
                                .and_then(|keyed| keyed.symbol)
                                .is_some_and(|index| index.readonly),
                            None => kind.index_readonly(name) == Some(true),
                        }
                    }
                    None => false,
                }
            })
        });
        let text = self.text(first.span());
        let message = match field {
            Some((name, _)) => Some(format!(
                "`Object.assign` writes `{name}` of `{text}`, which is readonly: build a new object rather than change it"
            )),
            None if array => {
                let word = self.word(target);
                Some(format!(
                    "`Object.assign` writes `{text}`, which is {word}: build a new array rather than change it"
                ))
            }
            None => None,
        };
        if let Some(message) = message {
            self.report(Code::TsReadonly, message, first.span());
        }
        match made.len() {
            ..=4 => self.arena.meet(made),
            _ => Ty::ERROR,
        }
    }

    /// The one argument of `Object.values`, `entries` or `freeze`, checked
    /// to be an object, as lib's `o: {}` is.
    fn one_object_argument(&mut self, call: &CallExpression<'a>) -> Ty {
        self.object_argument("o", &call.arguments, call.span)
    }

    /// `arguments`, which should be one object, lib's `name: {}`: what it
    /// is, or an error when it is missing or nullish.
    fn object_argument(&mut self, name: &str, arguments: &[Argument<'a>], span: Span) -> Ty {
        let f = self.arena.function(Sig {
            generics: Box::new([]),
            params: Box::new([Param {
                name: name.into(),
                ty: Ty::NON_NULLISH,
                optional: false,
                written: None,
            }]),
            rest: None,
            ret: Ty::VOID,
            guard: None,
        });
        let (_, given) = self.apply_with(f, arguments, span);
        given.first().copied().unwrap_or(Ty::ERROR)
    }

    /// `Array.of(...items)`, as TypeScript's lib types it: `Array.of<T>(...items:
    /// T[]): T[]`, an array a script may change. With no type argument the
    /// items say what it holds, so one with neither is reported, as `[]` is.
    fn array_of(&mut self, call: &CallExpression<'a>) -> Ty {
        let written = call.type_arguments.as_deref();
        if let Some(written) = written
            && written.params.len() != 1
        {
            self.report(
                Code::TsAssignType,
                format!(
                    "this call takes 1 type argument, and is given {}",
                    written.params.len()
                ),
                listed_span(written),
            );
            self.loose_args(&call.arguments);
            return Ty::ERROR;
        }
        if let Some(elem) = written.and_then(|written| written.params.first()) {
            let elem = self.annot(elem);
            for argument in &call.arguments {
                let ty = match argument {
                    Argument::SpreadElement(spread) => self.spread_items(spread, Some(elem)),
                    _ => self.argument(argument, Some(elem)),
                };
                if !self.takes(elem, ty) {
                    let wanted = self.word(elem);
                    self.check_assign("items", elem, &wanted, ty, argument.span());
                }
            }
            return self.arena.array(elem, false);
        }
        if call.arguments.is_empty() {
            return self.untyped(
                "Array.of()",
                "write the type of what it holds (`Array.of<number>()`)",
                call.span,
            );
        }
        let mut given = Vec::new();
        for argument in &call.arguments {
            given.push(match argument {
                Argument::SpreadElement(spread) => self.spread_items(spread, None),
                _ => self.argument(argument, None),
            });
        }
        if given.contains(&Ty::ERROR) {
            return Ty::ERROR;
        }
        let items = self.arena.union(given);
        let elem = self.arena.widen(items);
        self.arena.array(elem, false)
    }

    /// What `...items` gives a call one by one: an array's items, as
    /// `[...items]` reads them. `elem`, where the call writes it, is what
    /// the array holds, so `...[]` is an empty one of them.
    fn spread_items(&mut self, spread: &SpreadElement<'a>, elem: Option<Ty>) -> Ty {
        let want = elem.map(|elem| self.arena.array(elem, true));
        let ty = self.expr(&spread.argument, want);
        self.no_iterator("`...`", ty, false, spread.argument.span());
        self.spread_elem(ty)
    }

    /// What `...ty` gives one by one (`iterated`). What the checker does not
    /// see into is let by.
    fn spread_elem(&mut self, ty: Ty) -> Ty {
        if self.arena.is_never(ty) {
            return Ty::ERROR;
        }
        let ty = self.arena.base(ty);
        match self.iterated(ty) {
            Items::Of(items) => items,
            Items::Error => Ty::ERROR,
            Items::Not => self.arena.elem_of(ty).map_or(Ty::ERROR, |(elem, _)| elem),
        }
    }

    /// `array.reduce(callback, initial)`, and `reduceRight`: what the
    /// callback gives, which it takes back.
    fn reduce(&mut self, receiver: Ty, call: &CallExpression<'a>) -> Ty {
        let elem = match *self.arena.kind(receiver) {
            Kind::Array { elem, .. } => elem,
            Kind::Web(Web::Uint8Array) => Ty::NUMBER,
            Kind::Iterator { yields, .. } | Kind::Generator { yields, .. } => yields,
            _ => return self.loose_args(&call.arguments),
        };
        let acc = match call.arguments.get(1) {
            Some(initial) => {
                let ty = self.argument(initial, None);
                self.arena.widen(ty)
            }
            None => elem,
        };
        let mut params = vec![
            ("acc", acc, false),
            ("value", elem, false),
            ("index", Ty::NUMBER, false),
        ];
        let iterator = builtins::yielded(&self.arena, receiver).is_some();
        // An iterator's callback is not given the iterator.
        if !iterator {
            params.push(("array", receiver, false));
        }
        let want = self.callback(params, acc);
        if iterator {
            let takes = self.callback(vec![("callbackfn", want, false)], Ty::ERROR);
            let first = call.arguments.get(..1).unwrap_or_default();
            self.apply_with_at(takes, first, call.span, call_name(call));
            if call.arguments.len() > 2 {
                self.report(
                    Code::TsAssignType,
                    format!(
                        "this call takes 2 arguments, and is given {}",
                        call.arguments.len()
                    ),
                    past(&call.arguments, 2),
                );
            }
            for argument in call.arguments.iter().skip(2) {
                self.argument(argument, None);
            }
            return acc;
        }
        for (at, argument) in call.arguments.iter().enumerate() {
            if at != 1 {
                self.argument(argument, (at == 0).then_some(want));
            }
        }
        acc
    }

    /// `promise.then(f)`, `.catch(f)`, `.finally(f)`: a promise of what
    /// the callback gives, awaited, as TypeScript's lib types them.
    fn promise_call(&mut self, receiver: Ty, name: &str, call: &CallExpression<'a>) -> Ty {
        let Kind::Promise(value) = *self.arena.kind(receiver) else {
            return self.loose_args(&call.arguments);
        };
        let fulfilled = self.callback(vec![("value", value, false)], Ty::ERROR);
        let rejected = self.callback(vec![("reason", Ty::UNKNOWN, false)], Ty::ERROR);
        let settled = self.callback(vec![], Ty::ERROR);
        let wants: &[Ty] = match name {
            "then" => &[fulfilled, rejected],
            "catch" => &[rejected],
            _ => &[settled],
        };
        let wants = wants.to_vec();
        let count = wants.len();
        if call.arguments.len() > count {
            self.report(
                Code::TsAssignType,
                format!(
                    "this call takes {count} arguments, and is given {}",
                    call.arguments.len()
                ),
                past(&call.arguments, count),
            );
        }
        let mut gives = Vec::with_capacity(count);
        for (at, argument) in call.arguments.iter().enumerate() {
            let given = self.argument(argument, wants.get(at).copied());
            let given = match self.arena.kind(given) {
                Kind::Function(sig) => sig.ret,
                _ => Ty::ERROR,
            };
            gives.push(web::awaited(&mut self.arena, given));
        }
        let result = match name {
            // What the promise gives where no callback is given for it.
            "then" => {
                let done = gives.first().copied().unwrap_or(value);
                match gives.get(1) {
                    Some(failed) => self.arena.or(done, *failed),
                    None => done,
                }
            }
            "catch" => match gives.first() {
                Some(failed) => self.arena.or(value, *failed),
                None => value,
            },
            _ => value,
        };
        let result = self.arena.widen(result);
        self.arena.intern(Kind::Promise(result))
    }

    /// `Promise.resolve`, `reject`, `all`, `allSettled`, `race`, `any` or
    /// `withResolvers`, as TypeScript's lib (es2015 to es2024) types them.
    /// `want` is what the call is written for: as tsc infers a type
    /// argument from it, a `Promise.resolve("idle")` written for a
    /// `Promise<Status>` is one.
    fn promise_static(&mut self, name: &str, call: &CallExpression<'a>, want: Option<Ty>) -> Ty {
        let written = call.type_arguments.as_deref();
        if let Some(written) = written
            && written.params.len() != 1
        {
            self.report(
                Code::TsAssignType,
                format!(
                    "this call takes 1 type argument, and is given {}",
                    written.params.len()
                ),
                listed_span(written),
            );
            self.loose_args(&call.arguments);
            return Ty::ERROR;
        }
        let written = written
            .and_then(|written| written.params.first())
            .map(|ty| self.annot(ty));
        match name {
            "resolve" => self.promise_resolve(written, want, call),
            "reject" => {
                self.most_arguments(1, call);
                for argument in &call.arguments {
                    self.argument(argument, None);
                }
                // lib's `reject<T = never>`: what the promise would have
                // given is what it is written for.
                let value = written.or_else(|| self.promised(want)).unwrap_or(Ty::NEVER);
                self.arena.intern(Kind::Promise(value))
            }
            "withResolvers" => {
                self.most_arguments(0, call);
                self.loose_args(&call.arguments);
                let wanted = want.and_then(|want| {
                    let promise = self.arena.members(want).into_iter().find_map(|part| {
                        let Kind::Record(fields) = self.arena.kind(part) else {
                            return None;
                        };
                        fields
                            .iter()
                            .find(|field| field.named("promise"))
                            .map(|field| field.ty)
                    });
                    self.promised(promise)
                });
                // lib's `withResolvers<T>()`, whose T tsc reads as
                // `unknown` where nothing says it.
                let value = written.or(wanted).unwrap_or(Ty::UNKNOWN);
                web::with_resolvers(&mut self.arena, value)
            }
            _ => self.promise_combine(name, written, call),
        }
    }

    /// What a promise of the type `want` gives, where it is one.
    fn promised(&self, want: Option<Ty>) -> Option<Ty> {
        self.arena
            .members(want?)
            .into_iter()
            .find_map(|part| match *self.arena.kind(part) {
                Kind::Promise(value) => Some(value),
                _ => None,
            })
    }

    /// Reports a call given more than `count` arguments.
    fn most_arguments(&mut self, count: usize, call: &CallExpression<'a>) {
        let given = call.arguments.len();
        if given > count {
            self.report(
                Code::TsAssignType,
                format!("this call takes {count} arguments, and is given {given}"),
                past(&call.arguments, count),
            );
        }
    }

    /// `Promise.resolve(value?)`: lib's `resolve(): Promise<void>` and
    /// `resolve<T>(value: T | PromiseLike<T>): Promise<Awaited<T>>`.
    fn promise_resolve(
        &mut self,
        written: Option<Ty>,
        want: Option<Ty>,
        call: &CallExpression<'a>,
    ) -> Ty {
        self.most_arguments(1, call);
        let Some(value) = call.arguments.first() else {
            // A `void` value may be left out, as TypeScript allows.
            let value = match written {
                Some(ty) if !matches!(ty, Ty::VOID | Ty::UNDEFINED) => {
                    self.report(
                        Code::TsAssignType,
                        "this call needs 1 arguments, and is given 0".to_string(),
                        call_name(call),
                    );
                    ty
                }
                _ => Ty::VOID,
            };
            return self.arena.intern(Kind::Promise(value));
        };
        let rest = || call.arguments.iter().skip(1);
        if let Some(ty) = written {
            let promise = self.arena.intern(Kind::Promise(ty));
            let wanted = self.arena.or(ty, promise);
            let given = self.argument(value, Some(wanted));
            for argument in rest() {
                self.argument(argument, None);
            }
            if !self.takes(wanted, given) {
                let word = self.word(wanted);
                self.check_assign("value", wanted, &word, given, value.span());
            }
            let value = web::awaited(&mut self.arena, ty);
            return self.arena.intern(Kind::Promise(value));
        }
        let wanted = self.promised(want);
        let argument_want = wanted.map(|ty| {
            let promise = self.arena.intern(Kind::Promise(ty));
            self.arena.or(ty, promise)
        });
        let given = self.argument(value, argument_want);
        for argument in rest() {
            self.argument(argument, None);
        }
        let given = web::awaited(&mut self.arena, given);
        // As tsc infers `T`, only the literals written in the argument
        // widen: `Promise.resolve(s)` of a `s: "idle"` is a
        // `Promise<"idle">`, of a `"idle"` written there a
        // `Promise<string>`.
        let mut written = Vec::new();
        if !matches!(value, Argument::SpreadElement(_)) {
            self.fresh(value.to_expression(), &mut written);
        }
        let value = match wanted {
            Some(ty) if self.takes(ty, given) => ty,
            _ => self.arena.widen_parts(given, &written),
        };
        self.arena.intern(Kind::Promise(value))
    }

    /// `Promise.all`, `allSettled`, `race` or `any` of `values`: what the
    /// promises among them give, each awaited, as lib's
    /// `all<T>(values: Iterable<T | PromiseLike<T>>): Promise<Awaited<T>[]>`
    /// types it. A written type argument is lib's other overload's `T`
    /// where it is an array (`Promise.all<number[]>(…)`), that one's `T`
    /// where it is not.
    ///
    /// DECISION: an array written in place (`Promise.all([a, b])`, `as
    /// const` too), which tsc reads as a tuple, gives `all` and
    /// `allSettled` an array whose items are let by, as `Object.entries`
    /// does: the checker has no tuples to say `[A, B]`, and an array of
    /// `A | B` would make `const [a, b] = …` each one of either. `race` and
    /// `any` give one of them, which the union says.
    fn promise_combine(
        &mut self,
        name: &str,
        written: Option<Ty>,
        call: &CallExpression<'a>,
    ) -> Ty {
        let Some(values) = call.arguments.first() else {
            self.report(
                Code::TsAssignType,
                "this call needs 1 arguments, and is given 0".to_string(),
                call_name(call),
            );
            return Ty::ERROR;
        };
        self.most_arguments(1, call);
        let in_place = match values {
            Argument::SpreadElement(_) => None,
            _ => written_in_place(values.to_expression()),
        };
        let tuple = written.is_none() && in_place.is_some();
        // `[]` is lib's empty tuple, which tsc takes with no type written.
        // `all` and `allSettled` give it the let-by items any tuple gets
        // (tsc's `[]` goes to `T[]` of every `T`, and `never[]` would not go
        // to a mutable one); `race` and `any` give what has no item.
        let empty = written.is_none() && in_place == Some(true);
        let elem = match written {
            Some(ty) => Some(self.promise_overload(ty, values)),
            None if empty => {
                let none = self.arena.array(Ty::NEVER, true);
                // `as const` reads what it is given with nothing wanted of
                // it, which would leave this `[]` untyped; the empty
                // array itself is given what the combiner wants.
                let mut inner = values.to_expression().without_parentheses();
                while let Expression::TSAsExpression(cast) = inner
                    && is_const(&cast.type_annotation)
                {
                    inner = cast.expression.without_parentheses();
                }
                self.expr(inner, Some(none));
                Some(Ty::NEVER)
            }
            None => {
                let given = self.argument(values, None);
                self.promise_values(name, given, values.span())
            }
        };
        for argument in call.arguments.iter().skip(1) {
            self.argument(argument, None);
        }
        let Some(elem) = elem else {
            return Ty::ERROR;
        };
        let value = web::awaited(&mut self.arena, elem);
        let made = match name {
            "all" | "allSettled" if tuple => self.arena.array(Ty::ERROR, false),
            "all" => self.arena.array(value, false),
            "allSettled" => {
                let settled = web::settled(&mut self.arena, value);
                self.arena.array(settled, false)
            }
            _ => value,
        };
        self.arena.intern(Kind::Promise(made))
    }

    /// The item type a combiner's written type argument `ty` says, by the
    /// lib overload `values` fits, tried in lib's order as tsc does: the
    /// whole-array one (`all<T extends readonly unknown[]>(values: T)`)
    /// where `ty` is an array, then the iterable one
    /// (`all<T>(values: Iterable<T | PromiseLike<T>>)`). So
    /// `Promise.all<number[]>([1, 2])` is of numbers, and
    /// `Promise.all<number[]>([[1, 2]])` and `Promise.all<string>("abc")`
    /// of what is written. Where neither fits, the first is reported.
    ///
    /// The whole-array one is read only where its context fits every `[]`
    /// written in `values`: a `[]` takes whatever it is read as, so
    /// `Promise.all<number[]>([[]])` read as a `number[]` would make its
    /// `[]` a number and pick that overload, where tsc's `never[]` is no
    /// number and goes by the iterable one, to `number[][]`.
    fn promise_overload(&mut self, ty: Ty, values: &Argument<'a>) -> Ty {
        let promise = self.arena.intern(Kind::Promise(ty));
        let item = self.arena.or(ty, promise);
        let iterable = self.arena.array(item, true);
        let elem = match *self.arena.kind(ty) {
            Kind::Array { elem, .. } => Some(elem),
            _ => None,
        };
        let whole = elem.filter(|_| match values {
            Argument::SpreadElement(_) => true,
            _ => self.empty_fits(values.to_expression(), ty),
        });
        let wanted = if whole.is_some() { ty } else { iterable };
        let given = self.argument(values, Some(wanted));
        if let Some(elem) = whole
            && self.takes(ty, given)
        {
            return elem;
        }
        let fits = match self.iterated(given) {
            Items::Of(items) => self.takes(item, items),
            Items::Error => true,
            Items::Not => false,
        };
        if !fits {
            let first = if elem.is_some() { ty } else { iterable };
            let word = self.word(first);
            self.check_assign("values", first, &word, given, values.span());
        }
        match elem {
            Some(elem) if !fits => elem,
            _ => ty,
        }
    }

    /// An array written in place where an object type is wanted, and no
    /// array type is: `{ 0: number } = [1]`, `{ [key: number]: 1 } = [1]`.
    /// Where one has a member `0`, tsc reads it as a tuple there, whose
    /// length and elements are known: what it is is the object type it
    /// fits, else the array it is, which the place then refuses. Elsewhere
    /// it is an array of what the object type wants of each element. None
    /// where it is read as the array arm reads it.
    ///
    /// What `satisfies` is given (`keep`) keeps its own type, an array, read
    /// as tsc's tuple only to say it satisfies the object type: where
    /// `satisfies` reads it again for its check (`tuples_as_objects`), it is
    /// that object type, as the array would meet no `{ 0: number }` by its
    /// members. `readonly` is `as const`'s.
    fn array_as_object(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
        want: Ty,
        keep: Keep,
        readonly: bool,
    ) -> Option<Ty> {
        let own = keep != Keep::No;
        let parts = self.arena.members(want);
        let objects: Vec<Ty> = parts
            .iter()
            .copied()
            .filter(|part| self.arena.kind(*part).shape().is_some())
            .collect();
        let as_array = parts.iter().any(|part| {
            matches!(
                self.arena.kind(*part),
                Kind::Array { .. }
                    | Kind::Tuple(_)
                    | Kind::Error
                    | Kind::Unknown
                    | Kind::NonPrimitive
                    | Kind::NonNullish
                    | Kind::Param { .. }
            )
        });
        // A spread or a hole leaves its length unknown: it is an array.
        let tuple = array.elements.iter().all(|element| {
            !matches!(
                element,
                ArrayExpressionElement::SpreadElement(_) | ArrayExpressionElement::Elision(_)
            )
        });
        // tsc reads it as a tuple only where an object type wanted has a
        // member `0`, or `as const` makes it one: an index signature or a
        // `length` alone leaves it the array it is, of what the index
        // wants of its elements (`{ [key: number]: number; length: 1 }` is
        // no `[1]`'s, and `{ [key: number]: 1 }` is a `[1]`'s).
        let tuple_like = readonly
            || objects.iter().any(|object| {
                self.arena
                    .kind(*object)
                    .shape()
                    .is_some_and(|(fields, ..)| fields.iter().any(|field| field.named("0")))
            });
        if objects.is_empty() || as_array || !tuple {
            return None;
        }
        let one = match objects.as_slice() {
            [one] => Some(*one),
            _ => None,
        };
        let mut elems = Vec::with_capacity(array.elements.len());
        let mut wants = Vec::with_capacity(array.elements.len());
        for (at, element) in array.elements.iter().enumerate() {
            let elem_want = one
                .and_then(|one| self.record_field(one, &at.to_string()))
                .map(|(ty, _)| ty);
            self.own_literal = keep;
            elems.push(self.expr(element.to_expression(), elem_want));
            wants.push(elem_want);
        }
        if !tuple_like {
            // Where nothing is wanted of an element, only a literal written
            // here widens, as in any array: `rows.flatMap(r => [r.kind])`
            // gives the kinds the row declares.
            let mut all = Vec::with_capacity(elems.len());
            for ((elem, want), element) in elems.into_iter().zip(wants).zip(&array.elements) {
                all.push(if want.is_some() {
                    self.widen_unwanted(elem, want)
                } else {
                    let mut written = Vec::new();
                    self.fresh(element.to_expression(), &mut written);
                    self.arena.widen_parts(elem, &written)
                });
            }
            let all = self.arena.union(all);
            return Some(self.arena.array(all, false));
        }
        if let Some(object) = objects
            .iter()
            .copied()
            .find(|o| self.tuple_fits(*o, &elems, !own))
        {
            if !own {
                return Some(object);
            }
            self.tuples_read += 1;
            if self.tuples_as_objects {
                return Some(object);
            }
            let elems = match readonly {
                true => elems,
                false => elems
                    .into_iter()
                    .zip(wants)
                    .map(|(elem, want)| self.widen_unwanted(elem, want))
                    .collect(),
            };
            let all = self.arena.union(elems);
            return Some(self.arena.array(all, readonly));
        }
        // DECISION: as the array arm makes it, a mutable array of what it
        // holds; `[]` is tsc's `never[]`.
        let all = self.arena.union(elems);
        let all = self.arena.widen(all);
        let given = self.arena.array(all, false);
        // A tuple is an array too, which meets an object type by its
        // members (`toString`), as the array arm's `[]` does.
        if !own && let Some(object) = objects.iter().copied().find(|&o| self.meets_some(o, given)) {
            return Some(object);
        }
        Some(given)
    }

    /// An array written in place where a tuple type is wanted: a tuple,
    /// each element read as what the wanted one at its place is, as
    /// TypeScript reads `[1, "a"]` given `[number, string]`. The tuple
    /// wanted is the first whose length it has, else the first, which
    /// then refuses it. A spread of a tuple gives its elements, of an
    /// array its elements' rest; a hole is `undefined`. None where no
    /// tuple is wanted.
    fn array_as_tuple(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
        want: Ty,
        keep: Keep,
    ) -> Option<Ty> {
        let tuples: Vec<Tuple> = self
            .arena
            .members(want)
            .into_iter()
            .filter_map(|part| match self.arena.kind(part) {
                Kind::Tuple(tuple) => Some((**tuple).clone()),
                _ => None,
            })
            .collect();
        let count = array
            .elements
            .iter()
            .filter(|element| !matches!(element, ArrayExpressionElement::SpreadElement(_)))
            .count();
        let fitting = tuples.iter().find(|tuple| {
            tuple.required() <= count && tuple.most().is_none_or(|most| count <= most)
        });
        let fits = fitting.is_some();
        let wanted = fitting.or(tuples.first())?.clone();
        Some(self.tuple_of(array, Some((&wanted, fits)), keep))
    }

    /// `array`, written in place, as the tuple it is: each element read as
    /// the place of the tuple `wanted` wants it, which `fits` its length.
    fn tuple_of(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
        wanted: Option<(&Tuple, bool)>,
        keep: Keep,
    ) -> Ty {
        let count = array
            .elements
            .iter()
            .filter(|element| !matches!(element, ArrayExpressionElement::SpreadElement(_)))
            .count();
        // Without a spread its length is known, so a place after the
        // wanted tuple's rest is counted from its end.
        let length = (count == array.elements.len()).then_some(count);
        let mut elems: Vec<Elem> = Vec::with_capacity(array.elements.len());
        for element in &array.elements {
            let after_rest = elems.iter().any(|elem| elem.place == Slot::Rest);
            let place_want = match (wanted, length) {
                (None, _) => None,
                _ if after_rest => None,
                (Some((wanted, _)), Some(length)) => {
                    wanted.place_of(elems.len(), length).map(|elem| elem.ty)
                }
                (Some((wanted, _)), None) => wanted
                    .at(elems.len())
                    .map(|(wants, _)| self.arena.union(wants)),
            };
            // A type parameter's place (a generic call's) wants nothing of
            // it: the element is what it is, which says what the
            // parameter is.
            let place_want = place_want.filter(|ty| !self.arena.is_generic(*ty));
            match element {
                ArrayExpressionElement::SpreadElement(spread) => {
                    let ty = self.expr(&spread.argument, None);
                    self.no_items(ty, spread);
                    match self.arena.kind(ty) {
                        Kind::Tuple(tuple) => elems.extend(tuple.elems.iter().copied()),
                        _ => {
                            let elem = self.arena.elem_of(ty).map_or(Ty::ERROR, |(elem, _)| elem);
                            elems.push(Elem {
                                ty: elem,
                                place: Slot::Rest,
                            });
                        }
                    }
                }
                ArrayExpressionElement::Elision(_) => elems.push(Elem {
                    ty: Ty::UNDEFINED,
                    place: Slot::Required,
                }),
                _ => {
                    let e = element.to_expression();
                    self.own_literal = keep;
                    let ty = self.expr(e, place_want);
                    // Written in place, it is what its place wants where
                    // that takes it, as the array arm's elements are: no
                    // mutable tuple's variance holds it to its own type.
                    // A tuple of the wrong length keeps its own, said so.
                    let ty = match (wanted, place_want) {
                        (Some((_, true)), Some(want))
                            if !matches!(keep, Keep::Infer | Keep::Hint)
                                && self.takes(want, ty) =>
                        {
                            want
                        }
                        (Some(_), _) => self.kept(ty, place_want, keep),
                        // Only a literal written here widens, as in an array.
                        (None, _) => {
                            let mut written = Vec::new();
                            self.fresh(e, &mut written);
                            self.arena.widen_parts(ty, &written)
                        }
                    };
                    elems.push(Elem {
                        ty,
                        place: Slot::Required,
                    });
                }
            }
        }
        self.arena.tuple(elems, false)
    }

    /// Whether a tuple of `elems` goes where the object type `object` is:
    /// it has no string index signature, a number index signature and a
    /// `` `${number}` `` one take each element, each field named by a number has its element unless
    /// it is optional, and `length` takes its length. Where every field is
    /// optional, the tuple has one of them (tsc's TS2559). `strict` holds
    /// an element to a mutable array's variance, as an assignment's
    /// `takes` does; what `satisfies` is given is held to what it is
    /// (`check_satisfies`), so that its `[]`, a `never[]`, is a `number[]`.
    fn tuple_fits(&mut self, object: Ty, elems: &[Ty], strict: bool) -> bool {
        let length = self.arena.num(elems.len() as f64);
        let Some((fields, string, number)) = self.arena.kind(object).shape() else {
            return false;
        };
        let Some(keyed) = self.arena.kind(object).keyed().cloned() else {
            return false;
        };
        // A string or symbol index, or a template one but `` `${number}` ``,
        // wants a key no tuple has.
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
        for want in numbers {
            if !elems
                .iter()
                .all(|elem| self.takes_as(want.value, *elem, strict))
            {
                return false;
            }
        }
        let mut shared = number.is_some() || !keyed.patterns.is_empty() || fields.is_empty();
        for field in fields {
            let at = is_number_name(&field.name)
                .then(|| field.name.parse::<usize>().ok())
                .flatten()
                .filter(|at| *at < elems.len());
            let fits = if field.named("length") {
                shared = true;
                self.takes(field.ty, length)
            } else if let Some(at) = at {
                shared = true;
                self.takes_as(field.ty, elems[at], strict)
            } else {
                field.optional
            };
            if !fits {
                return false;
            }
        }
        shared
    }

    /// Whether each `[]` written in `e`, read as `want`, is read where an
    /// array can go, as tsc's `never[]` must be. Only arrays written in
    /// place (`as const` too) are looked into; what they hold otherwise is
    /// left to the read.
    fn empty_fits(&self, e: &Expression<'a>, want: Ty) -> bool {
        match e.without_parentheses() {
            Expression::TSAsExpression(cast) if is_const(&cast.type_annotation) => {
                self.empty_fits(&cast.expression, want)
            }
            Expression::ArrayExpression(array) if array.elements.is_empty() => {
                self.arena.members(want).into_iter().any(|part| {
                    matches!(
                        self.arena.kind(part),
                        Kind::Array { .. }
                            | Kind::Error
                            | Kind::Unknown
                            | Kind::NonPrimitive
                            | Kind::NonNullish
                            | Kind::Param { .. }
                    )
                })
            }
            Expression::ArrayExpression(array) => {
                let Kind::Array { elem, .. } = *self.arena.kind(want) else {
                    return true;
                };
                array.elements.iter().all(|element| match element {
                    ArrayExpressionElement::SpreadElement(_)
                    | ArrayExpressionElement::Elision(_) => true,
                    _ => self.empty_fits(element.to_expression(), elem),
                })
            }
            _ => true,
        }
    }

    /// What the items of `given`, the values a `Promise.all` is given,
    /// are; None, reported, where it is no iterable.
    fn promise_values(&mut self, name: &str, given: Ty, span: Span) -> Option<Ty> {
        match self.iterated(given) {
            Items::Of(items) => Some(items),
            Items::Error => None,
            Items::Not => {
                let word = self.word(given);
                self.report(
                    Code::TsAssignType,
                    format!(
                        "`Promise.{name}` takes an array of promises or values; this gives it {word}"
                    ),
                    span,
                );
                None
            }
        }
    }

    /// `no_iterator`, of what an array literal spreads, which tsc lets be
    /// `never` there and nowhere else.
    fn no_items(&mut self, given: Ty, spread: &SpreadElement<'a>) {
        if !self.arena.is_never(given) {
            self.no_iterator("`...`", given, false, spread.argument.span());
        }
    }

    /// Reports `given`, which `what` goes over at `span`, where a part of
    /// it has no iterator: TypeScript's TS2488, and TS2504 where it is
    /// gone over `asynchronous`ly (`for await`, an async generator's
    /// `yield*`). An object type has one where it declares
    /// `[Symbol.iterator]`, or, gone over asynchronously,
    /// `[Symbol.asyncIterator]`; a function, a Promise or a primitive other
    /// than a string has none; an async generator has only the one that is
    /// gone over asynchronously. What else the checker does not see into is
    /// let by.
    fn no_iterator(&mut self, what: &str, given: Ty, asynchronous: bool, span: Span) {
        let mut none = self.arena.is_never(given);
        let mut stepped = false;
        for part in self.arena.members(given) {
            match self.arena.kind(self.arena.base(part)) {
                Kind::Generator {
                    asynchronous: true, ..
                } => stepped |= !asynchronous,
                Kind::Undefined
                | Kind::Void
                | Kind::Null
                | Kind::Boolean
                | Kind::Bool(_)
                | Kind::Number
                | Kind::Num(_)
                | Kind::Function(_)
                | Kind::Promise(_)
                | Kind::Iterator { class: None, .. } => none = true,
                Kind::Record(_) => none |= !self.iterable(part, asynchronous),
                Kind::Indexed(indexed) => {
                    none |= indexed.symbol.is_none() && !self.iterable(part, asynchronous);
                }
                _ => {}
            }
        }
        if !none && !stepped {
            return;
        }
        let word = self.word(given);
        let message = if none {
            format!("{what} goes over an array, a string or a generator; this gives it {word}")
        } else {
            format!(
                "{what} goes over a generator that is not async; this gives it {word}, which `for await` goes over"
            )
        };
        self.report(Code::TsAssignType, message, span);
    }

    /// Whether the object type `part` declares the member it is gone over
    /// by, `asynchronous`ly or not.
    fn iterable(&self, part: Ty, asynchronous: bool) -> bool {
        let base = self.arena.base(part);
        let has = |name: &str| {
            self.arena
                .field(base, name, true)
                .is_some_and(|field| !field.optional)
        };
        has(ITERATOR) || (asynchronous && has(ASYNC_ITERATOR))
    }

    /// What the object type `part` gives one by one, by the `Iterator` its
    /// own member returns; the error where that is written as another type.
    fn iterable_items(&self, part: Ty, asynchronous: bool) -> Ty {
        let base = self.arena.base(part);
        // `for await` goes by the async one first.
        let named = |name: &str| self.arena.field(base, name, true);
        let member = asynchronous
            .then(|| named(ASYNC_ITERATOR))
            .flatten()
            .or_else(|| named(ITERATOR));
        let Some(member) = member else {
            return Ty::ERROR;
        };
        let Kind::Function(sig) = self.arena.kind(member.ty) else {
            return Ty::ERROR;
        };
        match self.arena.kind(sig.ret) {
            Kind::Iterator { yields, .. } => *yields,
            _ => Ty::ERROR,
        }
    }

    /// What the items of `given` are, as lib's `Iterable` reads them: an
    /// array's elements, a string's characters, a `Map`'s pairs, or what an
    /// object type's own `[Symbol.iterator]` goes over.
    fn iterated(&mut self, given: Ty) -> Items {
        let mut items = Vec::new();
        for part in self.arena.members(given) {
            let part = self.arena.base(part);
            match *self.arena.kind(self.arena.as_array(part)) {
                Kind::Array { elem, .. } => items.push(elem),
                Kind::Generator {
                    yields,
                    asynchronous: false,
                    ..
                }
                | Kind::Iterator {
                    yields,
                    asynchronous: false,
                    class: Some(_),
                } => items.push(yields),
                Kind::Map { key, value } => items.push(self.arena.pair(key, value)),
                Kind::Web(Web::Uint8Array) => items.push(Ty::NUMBER),
                Kind::Web(Web::Headers) => items.push(self.arena.pair(Ty::STRING, Ty::STRING)),
                Kind::Error => return Items::Error,
                _ if self.iterable(part, false) => match self.iterable_items(part, false) {
                    Ty::ERROR => return Items::Error,
                    each => items.push(each),
                },
                _ if self.arena.is_string(part) => items.push(Ty::STRING),
                _ => return Items::Not,
            }
        }
        Items::Of(self.arena.union(items))
    }

    fn callback(&mut self, params: Vec<(&str, Ty, bool)>, ret: Ty) -> Ty {
        let params = params
            .into_iter()
            .map(|(name, ty, optional)| Param {
                name: name.into(),
                ty,
                optional,
                written: None,
            })
            .collect();
        self.arena.function(Sig {
            generics: Box::new([]),
            params,
            rest: None,
            ret,
            guard: None,
        })
    }

    // Expressions.

    /// The type of what `e` gives, `want` the type it is written for where
    /// there is one. A generic function that is not called has its type
    /// parameters let by, as its body has them.
    pub(super) fn expr(&mut self, e: &Expression<'a>, want: Option<Ty>) -> Ty {
        let ty = self.expr_of(e, want);
        let ty = self.made_for(ty, want);
        self.note_literal(e, ty);
        ty
    }

    /// `expr` of what a member of an object literal is given. The function
    /// of a method, a getter or a setter is typed as one written after a
    /// `:` is.
    pub(super) fn member_given(&mut self, given: members::Given<'_, 'a>, want: Option<Ty>) -> Ty {
        match (given.value(), given.function()) {
            (Some(value), _) => self.expr(value, want),
            (None, Some(function)) => {
                let returned = std::mem::replace(&mut self.own_literal, Keep::No).returned();
                self.const_literal = false;
                let ty = self.function_expression(function, want, returned);
                self.made_for(ty, want)
            }
            (None, None) => Ty::ERROR,
        }
    }

    /// `ty`, what an expression gives, where `want` is what it is written
    /// for: a generic function that is not called is made what is wanted.
    fn made_for(&mut self, ty: Ty, want: Option<Ty>) -> Ty {
        if self.arena.generics(ty).is_empty() {
            return ty;
        }
        // A generic function not called: kept as it is where nothing is
        // wanted of it, for a call through what it is put in to say what
        // its type parameters are; made what a function wanted is, where
        // one is; else let by.
        let Some(want) = want else {
            return ty;
        };
        // A union of functions (`((x: number) => number) | undefined`):
        // made the first of them it fits, else the first of them, which
        // it is then held to, so that the function keeps what its type
        // parameters tie together.
        let functions: Vec<Ty> = self
            .arena
            .parts(want)
            .iter()
            .map(|part| self.arena.called(*part))
            .filter(|part| matches!(self.arena.kind(*part), Kind::Function(_)))
            .collect();
        let mut first = None;
        for function in functions {
            let fitted = self.fit(ty, function);
            if self.takes(function, fitted) {
                return fitted;
            }
            first.get_or_insert(fitted);
        }
        first.unwrap_or_else(|| self.arena.erase(ty))
    }

    /// The generic function `f` where the function `want` is wanted: each
    /// type parameter it declares is what stands in its place there. What
    /// does not meet what the parameter `extends` makes it what it
    /// extends, as a call does, so that the function is not made one it
    /// cannot be; where nothing stands there (an error does not), it is
    /// what it extends.
    fn fit(&mut self, f: Ty, want: Ty) -> Ty {
        let generics = self.arena.generics(f).to_vec();
        let mut found = Vec::new();
        self.infer(f, want, &mut found);
        let found = self.made(found);
        // What the parameters wanted say comes before what its return
        // does, as TypeScript reads one function in the place of another:
        // `id` where `(x: number) => string` is wanted is `(x: number) =>
        // number`, which is then no such function.
        let mut from_params = Vec::new();
        if let Kind::Function(sig) = self.arena.kind(want).clone() {
            let params = self.arena.function(Sig {
                ret: Ty::ERROR,
                guard: None,
                ..*sig
            });
            self.infer(f, params, &mut from_params);
        }
        let from_params = self.made(from_params);
        let mut with: Vec<(Ty, Ty)> = Vec::with_capacity(generics.len());
        for param in self.arena.in_bound_order(&generics) {
            let constraint = self.constraint_under(param, &with, &generics);
            let of = |found: &[(Ty, Ty)]| -> Vec<Ty> {
                found
                    .iter()
                    .filter(|(p, ty)| *p == param && *ty != Ty::ERROR)
                    .map(|(_, ty)| *ty)
                    .collect()
            };
            let candidates = match of(&from_params) {
                candidates if candidates.is_empty() => of(&found),
                candidates => candidates,
            };
            let ty = if candidates.is_empty() {
                constraint
            } else {
                let ty = self.arena.union(candidates);
                if self.takes(constraint, ty) {
                    ty
                } else {
                    constraint
                }
            };
            with.push((param, ty));
        }
        self.arena.specialize(f, &with)
    }

    fn function_expression(
        &mut self,
        function: &Function<'a>,
        want: Option<Ty>,
        returned: Keep,
    ) -> Ty {
        self.nested += 1;
        self.next_fn.keep = returned;
        let ty = self.function(function, want);
        self.nested -= 1;
        ty
    }

    fn expr_of(&mut self, e: &Expression<'a>, want: Option<Ty>) -> Ty {
        let keep = std::mem::replace(&mut self.own_literal, Keep::No);
        let own = keep != Keep::No;
        let returned = keep.returned();
        let constant = std::mem::take(&mut self.const_literal);
        // `[1] as const` is a tuple too: tsc's `readonly [1]`.
        let array = match e {
            Expression::ArrayExpression(array) => Some(&**array),
            Expression::TSAsExpression(cast) if is_const(&cast.type_annotation) => {
                match cast.expression.without_parentheses() {
                    Expression::ArrayExpression(array) => Some(&**array),
                    _ => None,
                }
            }
            _ => None,
        };
        // What `satisfies` is given keeps its own type: an array there is
        // an array (`[1] satisfies { 0: number }` has a `map`).
        if let Some(array) = array
            && let Some(want) = want
            && let Some(ty) = self.array_as_object(
                array,
                want,
                keep,
                matches!(e, Expression::TSAsExpression(_)),
            )
        {
            return ty;
        }
        if let Expression::ArrayExpression(array) = e
            && let Some(want) = want
            && let Some(ty) = self.array_as_tuple(array, want, keep)
        {
            return ty;
        }
        // A pattern that takes it apart reads it as a tuple, an `[]` beside
        // others too, which is given `never` to be an array of.
        if let Expression::ArrayExpression(array) = e
            && want.is_none_or(|want| matches!(want, Ty::ERROR | Ty::NEVER))
            && self.apart.contains(&array.span.start)
        {
            return self.tuple_of(array, None, keep);
        }
        match e {
            Expression::BooleanLiteral(b) => self.arena.boolean(b.value),
            Expression::NullLiteral(null) => {
                self.report(
                    Code::TsNoNull,
                    "`null` is not a value here: a value that may be missing is optional (`?`)"
                        .into(),
                    null.span,
                );
                Ty::ERROR
            }
            Expression::NumericLiteral(n) => self.arena.num(n.value),
            Expression::StringLiteral(s) => self.arena.str(&s.value.exact()),
            Expression::TemplateLiteral(t) => {
                let holes: Vec<Hole> = t
                    .expressions
                    .iter()
                    .map(|expression| {
                        self.const_literal = constant;
                        Hole::Of(self.expr(expression, None), expression.span())
                    })
                    .collect();
                // As tsc types one: the strings it can make where a string
                // literal or a template is wanted or `as const` is written,
                // else a string. One with no hole is the string it writes,
                // as a string literal is.
                let templated = holes.is_empty()
                    || constant
                    || want.is_some_and(|want| {
                        self.arena.parts(want).iter().any(|part| {
                            let alone = [*part];
                            let met = match self.arena.kind(*part) {
                                Kind::Meet(parts) => &parts[..],
                                _ => &alone[..],
                            };
                            met.iter().any(|part| match self.arena.kind(*part) {
                                Kind::Str(_) | Kind::Template(_) => true,
                                // Where `T extends string` is wanted, `T` is
                                // the template.
                                Kind::Param { .. } => {
                                    let bound = self.arena.bound(*part);
                                    self.arena.parts(bound).iter().any(|bound| {
                                        matches!(
                                            self.arena.kind(*bound),
                                            Kind::String | Kind::Str(_) | Kind::Template(_)
                                        )
                                    })
                                }
                                _ => false,
                            })
                        })
                    });
                match cooked(&t.quasis) {
                    // One tsc works out is the string it makes.
                    Some(_) if templated && let Some(value) = self.constant(e) => {
                        self.arena.str(&value.text())
                    }
                    Some(texts) if templated => self.templated(&texts, holes, true, t.span),
                    _ => Ty::STRING,
                }
            }
            Expression::Identifier(id) => self.name(id),
            Expression::ParenthesizedExpression(p) => {
                self.own_literal = keep;
                self.const_literal = constant;
                self.expr(&p.expression, want)
            }
            Expression::ArrayExpression(array) => {
                // As TypeScript types an element: where a union is wanted,
                // by the union of what its arrays hold, so that `[[]]` given
                // `number[][] | undefined` has an inner array of numbers.
                let arrays: Vec<(Ty, Ty)> = want
                    .map(|want| {
                        self.arena
                            .parts(want)
                            .iter()
                            .filter_map(|&part| match *self.arena.kind(part) {
                                Kind::Array { elem, .. } => Some((part, elem)),
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let elem_want = match arrays.as_slice() {
                    [] => None,
                    [(_, elem)] => Some(*elem),
                    _ => Some(self.arena.union(arrays.iter().map(|&(_, elem)| elem))),
                };
                let mut elems = Vec::with_capacity(array.elements.len());
                // What each element is in TypeScript where it holds only
                // empty arrays (`empty_nest`), which leaves the choice of
                // the arrays to the others.
                let mut nests = Vec::with_capacity(array.elements.len());
                let mut literals = Vec::new();
                let mixed = array.elements.iter().any(|element| {
                    element.is_spread()
                        || element.as_expression().is_some_and(|e| !is_empty_array(e))
                });
                // The elements with an `[]` within that the others say the
                // type of, which are read after them.
                let mut open = Vec::new();
                for (at, element) in array.elements.iter().enumerate() {
                    if elem_want.is_none()
                        && !constant
                        && let Some(e) = element.as_expression()
                        && is_open(e)
                    {
                        open.push((at, e));
                        nests.push(None);
                        elems.push(Ty::NEVER);
                        continue;
                    }
                    let ty = match element {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            self.const_literal = constant;
                            let ty = self.expr(&spread.argument, want);
                            self.no_items(ty, spread);
                            self.spread_elem(ty)
                        }
                        ArrayExpressionElement::Elision(_) => Ty::UNDEFINED,
                        _ => {
                            let e = element.to_expression();
                            self.const_literal = constant;
                            let ty = self.one_of(e, elem_want, keep, mixed);
                            self.literals(e, &mut literals);
                            ty
                        }
                    };
                    nests.push(element.as_expression().and_then(|e| self.nest_of(e, ty)));
                    elems.push(ty);
                }
                let others = match open.is_empty() {
                    true => Ty::NEVER,
                    false => self.arena.union(elems.iter().copied()),
                };
                for (at, e) in open {
                    let ty = self.beside(e, others, keep);
                    self.literals(e, &mut literals);
                    if others == Ty::NEVER {
                        nests[at] = self.nest_of(e, ty);
                    }
                    elems[at] = ty;
                }
                if elems.is_empty() {
                    return match (want, arrays.as_slice()) {
                        // What `satisfies` is given keeps its own type.
                        (Some(_), _) if own => self.arena.array(Ty::NEVER, false),
                        // TypeScript gives it `never[]`, which goes into
                        // any of the arrays; here a mutable array holds only
                        // its own type, so it is the first of them, which
                        // the literal's own array takes too.
                        (Some(_), [(array, _), ..]) => *array,
                        // TypeScript's `never[]` goes only where an array,
                        // or anything (`unknown`, QML's `var`, `object`),
                        // is wanted; elsewhere it is given as it is, so the
                        // place it goes refuses it (TS2322). Not strictly:
                        // a mutable array of `never` is no `number[]` by
                        // variance, though the empty one goes into it. An
                        // object type an array meets (`{}`, `{ length:
                        // number }`) takes it too, which `takes` does not
                        // see. Where it goes is `want`; `satisfies` keeps it
                        // a `never[]` (`own_literal`).
                        (Some(want), []) => {
                            let empty = self.arena.array(Ty::NEVER, false);
                            if self.meets_some(want, empty) {
                                want
                            } else {
                                empty
                            }
                        }
                        (None, _) => self.untyped("[]", EMPTY, array.span),
                    };
                }
                let typed = self.arena.union(
                    elems
                        .iter()
                        .zip(&nests)
                        .filter(|(_, nest)| nest.is_none())
                        .map(|(&ty, _)| ty),
                );
                // One of the arrays has to hold every element: what the
                // union of them holds may still be none of them. An empty
                // one goes into any of them at least as deep, so that
                // `[[], ["a"]]` given `number[][] | string[][]` is a
                // `string[][]`; by its own depth alone, as the type the
                // wanted array gave it is as deep as that array whatever
                // was written, so that `[[[]]]` is no `number[][]`.
                // Not strictly: with nothing in it, an array has no element
                // to hold to a mutable one's variance. What `satisfies` is
                // given and holds an empty array's own `never[]` keeps it
                // (`[[]]` is a `never[][]`), and the literals the elements
                // were written with where literals are wanted (`{ tag: "a",
                // xs: [] }`), as TypeScript does. What stands right of `??`
                // is held to none of the arrays, which only type it.
                let kept = own
                    && (keep == Keep::Infer || (keep == Keep::Hint && !arrays.is_empty()) || {
                        let all = self.arena.union(elems.iter().copied());
                        self.holds_empty_array(all)
                    });
                // An element holding empty arrays beside other values is
                // held to `elem` by those values' own types (`nest_fill`).
                let mut holds = |elem: Ty, strict: bool| {
                    self.takes_as(elem, typed, strict)
                        && array.elements.iter().zip(&elems).zip(&nests).all(
                            |((element, &ty), nest)| {
                                nest.is_none()
                                    || element
                                        .as_expression()
                                        .and_then(|e| self.nest_fill(e, ty, elem, strict))
                                        .is_some_and(|filled| self.takes_as(elem, filled, strict))
                            },
                        )
                };
                // Where variance alone refuses each array, the one it
                // refuses is the one held, so its elements say so.
                let nested = nests.iter().any(Option::is_some);
                let held = arrays
                    .iter()
                    .find(|&&(_, elem)| holds(elem, true))
                    .or_else(|| {
                        nested
                            .then(|| arrays.iter().find(|&&(_, elem)| holds(elem, false)))
                            .flatten()
                    });
                if let Some(&(array, _)) = held
                    && !kept
                {
                    return array;
                }
                if kept {
                    let elems = elems
                        .into_iter()
                        .map(|elem| self.kept(elem, elem_want, keep))
                        .collect::<Vec<_>>();
                    let all = self.joined(elems, &literals);
                    return self.arena.array(all, false);
                }
                // What the literal is, as TypeScript says it: an empty array
                // too deep for every array is its own depth of `never`.
                let fits = |nest: Ty| {
                    arrays
                        .iter()
                        .any(|&(_, elem)| self.takes_as(elem, nest, false))
                };
                let shown: Vec<Ty> = elems
                    .iter()
                    .zip(&nests)
                    .map(|(&ty, nest)| match *nest {
                        Some(nest) if !fits(nest) => nest,
                        _ => ty,
                    })
                    .collect();
                let all = self.joined(shown, &literals);
                // DECISION: an array literal is a mutable array, as in
                // TypeScript; one is a readonly one where it goes. Only the
                // literals written in it widen: `[2 as const]` is a `2[]`.
                let mut written = Vec::new();
                for element in &array.elements {
                    if let Some(e) = element.as_expression() {
                        self.fresh(e, &mut written);
                    }
                }
                let all = self.arena.widen_parts(all, &written);
                self.arena.array(all, false)
            }
            Expression::ObjectExpression(object) => {
                let want = want.map(|want| self.discriminated(want, object));
                let mut twice = Twice::default();
                let mut makings = vec![Making::new()];
                // What a spread may write again is kept only where one
                // follows it.
                let mut written = Written::default();
                let spreads = object
                    .properties
                    .iter()
                    .rposition(|p| matches!(p, ObjectPropertyKind::SpreadProperty(_)));
                // A key or a spread that gives the object no type: what is
                // written after it is read all the same, as TypeScript
                // reads it.
                let mut untyped = false;
                for (at, property) in object.properties.iter().enumerate() {
                    let (first, bracketed) = self.key_written(&mut twice, property);
                    if let ObjectPropertyKind::SpreadProperty(from) = property {
                        untyped |= !self.spread_into(&mut makings, &mut written, from);
                    }
                    let Some(member) = Member::of(property) else {
                        continue;
                    };
                    let mut symbol = false;
                    let numeric = matches!(
                        member.key,
                        PropertyKey::StaticNumericLiteral(_) | PropertyKey::NumericLiteral(_)
                    );
                    let name = match member.key {
                        PropertyKey::StaticIdentifier(id) => Cow::Borrowed(id.name.as_str()),
                        PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
                            s.value.exact()
                        }
                        // `{ 0: x }` is the member `"0"`, as JavaScript names it.
                        PropertyKey::StaticNumericLiteral(n) | PropertyKey::NumericLiteral(n) => {
                            Cow::Owned(number_key(n.value))
                        }
                        PropertyKey::StaticMemberExpression(m)
                            if let Some(name) = self.symbol_member(&m.object, &m.property) =>
                        {
                            let Some((_, field, _)) =
                                SYMBOLS.iter().find(|(symbol, ..)| *symbol == name)
                            else {
                                self.member_given(member.given, None);
                                self.forbidden(&format!("Symbol.{name}"), SYMBOL_RULE, m.span);
                                untyped = true;
                                continue;
                            };
                            symbol = true;
                            Cow::Borrowed(*field)
                        }
                        _ => {
                            self.member_given(member.given, None);
                            if !member.is_accessor()
                                && spreads.is_some_and(|last| at < last)
                                && let Some((name, symbol)) = &bracketed
                            {
                                written.insert(name, *symbol, (first, member.key.span().start));
                            }
                            // Said once a literal: one says it of them all,
                            // as does a spread already said to have no type.
                            if !std::mem::replace(&mut untyped, true) {
                                let key = self.text(member.key.span());
                                self.untyped(
                                    key,
                                    "write each member of the object as `name: value`",
                                    member.key.span(),
                                );
                            }
                            continue;
                        }
                    };
                    let name = &*name;
                    let wanted = want.and_then(|want| self.member_want(want, name, symbol));
                    let field_want = wanted.map(|field| field.0);
                    self.own_literal = keep;
                    self.const_literal = constant;
                    let key = self.key_span(&member);
                    let ty = self.placed(Some(key), |this| {
                        this.member_given(member.given, field_want)
                    });
                    // What `satisfies` is given keeps its own type, which
                    // is a literal only where one is wanted (`{ n: 1 }`
                    // satisfying `{ n: number }` has a `number`).
                    // Where nothing is wanted, only the literals written
                    // there widen (TypeScript's fresh literal types): `{ t:
                    // 2 as const }` keeps its `2`.
                    let ty = match field_want {
                        Some(_) if own => self.kept(ty, field_want, keep),
                        Some(_) => ty,
                        // So does each member in `{ t: 2 } as const`.
                        None if constant => ty,
                        None => {
                            let mut written = Vec::new();
                            if let Some(value) = member.given.value() {
                                self.fresh(value, &mut written);
                            }
                            self.arena.widen_parts(ty, &written)
                        }
                    };
                    // A member variance alone refuses is said at its value,
                    // and the object then has the type it is given. Not in
                    // what `satisfies` is given, which goes into no place
                    // of the type (`check_satisfies`).
                    let ty = match field_want {
                        Some(field_want)
                            if !own
                                && !self.takes(field_want, ty)
                                && self.takes_as(field_want, ty, false) =>
                        {
                            let word = self.word(field_want);
                            self.check_assign(name, field_want, &word, ty, member.given.span());
                            field_want
                        }
                        _ => ty,
                    };
                    let mut optional = false;
                    if let Some((wanted, true)) = wanted
                        && keep != Keep::Hint
                        && self.arena.has_undefined(ty)
                        && !self.arena.has_undefined(wanted)
                    {
                        self.optional_exact(name, member.given.span());
                        optional = true;
                    }
                    let ty = if optional {
                        self.arena.without_undefined(ty)
                    } else {
                        ty
                    };
                    let nested = member
                        .given
                        .value()
                        .filter(|value| self.renested(value, ty))
                        .map(|value| Nested {
                            name: name.into(),
                            symbol,
                            value,
                            read: ty,
                            beside: Vec::new(),
                        });
                    // An accessor is no member a spread overwrites, as tsc
                    // says it: its getter still runs.
                    if !member.is_accessor() && spreads.is_some_and(|last| at < last) {
                        written.insert(name, symbol, (first, member.key.span().start));
                    }
                    let field = Field {
                        name: name.into(),
                        ty,
                        optional,
                        readonly: false,
                        symbol,
                        numeric,
                    };
                    if let Some((last, rest)) = makings.split_last_mut() {
                        for making in rest {
                            making.write(field.clone(), nested.clone());
                        }
                        last.write(field, nested);
                    }
                }
                self.say_twice(twice);
                if untyped {
                    return Ty::ERROR;
                }
                if makings.iter().all(Making::is_generic) {
                    self.open.insert((self.module, object.span.start));
                }
                let mut makes = Vec::with_capacity(makings.len());
                for making in makings {
                    let (made, nests) = making.finish(&mut self.arena);
                    // An empty array is TypeScript's `never[]`, which goes
                    // into any array: the object is the one of the union
                    // wanted its empty arrays and its other members go into,
                    // though each empty array was read as the first array
                    // wanted.
                    makes.push(match want {
                        // Where variance alone refuses each object type, the
                        // one it refuses is what the object is, so the
                        // message says variance.
                        Some(want) if !own && !nests.is_empty() && !self.takes(want, made) => self
                            .nest_choice(want, made, &nests, true)
                            .or_else(|| self.nest_choice(want, made, &nests, false))
                            .unwrap_or(made),
                        _ => made,
                    });
                }
                self.arena.union(makes)
            }
            Expression::UnaryExpression(unary) => {
                if unary.operator == UnaryOperator::Delete {
                    let start = unary.span.start;
                    self.forbidden(
                        "delete",
                        "make the member optional, and build the object without it",
                        Span::new(start, start + 6),
                    );
                }
                let ty = if unary.operator == UnaryOperator::Void {
                    self.expr_unused(&unary.argument)
                } else {
                    self.expr(&unary.argument, None)
                };
                match unary.operator {
                    UnaryOperator::LogicalNot => {
                        self.need_boolean(ty, &unary.argument, "`!`");
                        Ty::BOOLEAN
                    }
                    UnaryOperator::Typeof => Ty::STRING,
                    UnaryOperator::Void => Ty::UNDEFINED,
                    UnaryOperator::Delete => Ty::BOOLEAN,
                    operator => {
                        // As TypeScript, only a written `-1` or `+1` is a
                        // literal: the sign of a value of a literal type
                        // gives a number.
                        if let Some(value) = signed_literal(operator, &unary.argument) {
                            return self.arena.num(value);
                        }
                        self.need_number(operator.as_str(), ty, unary.argument.span());
                        Ty::NUMBER
                    }
                }
            }
            Expression::BinaryExpression(binary) => {
                self.concat(binary);
                let strict = matches!(
                    binary.operator,
                    BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
                );
                // DECISION: `null` is written only to be compared with: a
                // decoder tells `typeof v === "object"` from null by it.
                let operand = |checker: &mut Self, side: &Expression<'a>| match side {
                    Expression::NullLiteral(_) if strict => Ty::NULL,
                    _ => checker.expr(side, None),
                };
                let left = operand(self, &binary.left);
                let right = operand(self, &binary.right);
                match binary.operator {
                    BinaryOperator::Instanceof => {
                        let (end, start) = (binary.left.span().end, binary.right.span().start);
                        let at = self
                            .text(Span::new(end, start))
                            .find("instanceof")
                            .map_or(end, |at| end + at as u32);
                        return self.forbidden(
                            "instanceof",
                            "narrow with `typeof`, `in`, `Array.isArray` or a type guard",
                            Span::new(at, at + 10),
                        );
                    }
                    BinaryOperator::In => {
                        self.in_object(right, binary.right.span());
                        // A name a pattern tests is written there without
                        // the quotes of the key it is made into.
                        let mut key = binary.left.without_parentheses().span();
                        if self.desugared(key.start) && key.size() > 2 {
                            key = key.shrink(1);
                        }
                        self.refuse_key(right, left, key);
                        return Ty::BOOLEAN;
                    }
                    _ => {}
                }
                self.binary(
                    binary.operator,
                    (left, binary.left.span()),
                    (right, binary.right.span()),
                    binary.span,
                )
            }
            Expression::LogicalExpression(logical) => {
                let left = self.expr(&logical.left, None);
                let mark = self.facts.len();
                let left_part = match logical.operator {
                    LogicalOperator::And => {
                        self.facts(&logical.left, true);
                        self.left_by_and(left)
                    }
                    LogicalOperator::Or => {
                        self.facts(&logical.left, false);
                        self.truthy(left)
                    }
                    LogicalOperator::Coalesce => self.arena.without_undefined(left),
                };
                // With nothing wanted, the left side types a literal or a
                // function written as the right one, and holds it to
                // nothing, as TypeScript reads it.
                let either = logical.operator != LogicalOperator::And;
                let hint = (either
                    && want.is_none()
                    && ![Ty::ERROR, Ty::UNKNOWN, Ty::NEVER].contains(&left_part)
                    && is_typed_by_place(&logical.right))
                .then_some(left_part);
                if hint.is_some() || keep == Keep::Hint {
                    self.own_literal = Keep::Hint;
                }
                let right = self.expr(&logical.right, want.or(hint));
                let ran = self.facts.split_off(mark);
                match logical.operator {
                    LogicalOperator::And => self.facts(&logical.left, false),
                    LogicalOperator::Or => self.facts(&logical.left, true),
                    LogicalOperator::Coalesce => {}
                }
                let skipped = self.facts.split_off(mark);
                self.meet_branches(mark, vec![ran, skipped]);
                let mut literals = Vec::new();
                if either {
                    self.literals(&logical.left, &mut literals);
                    self.literals(&logical.right, &mut literals);
                }
                self.joined(vec![left_part, right], &literals)
            }
            Expression::ConditionalExpression(conditional) => {
                self.test(&conditional.test, "`?:`");
                let mark = self.facts.len();
                let branches = [&conditional.consequent, &conditional.alternate];
                let mixed = !branches.iter().all(|branch| is_empty_array(branch));
                // One with an `[]` within that the other says the type of is
                // read after it.
                let open = branches.map(|branch| want.is_none() && is_open(branch));
                let turns = match open {
                    [true, false] => [1, 0],
                    _ => [0, 1],
                };
                let mut given = [Ty::NEVER; 2];
                let mut ended = [Vec::new(), Vec::new()];
                for at in turns {
                    self.facts(&conditional.test, at == 0);
                    let beside = match open {
                        [true, true] => Ty::NEVER,
                        _ => given[1 - at],
                    };
                    // What `satisfies` is given may be either branch.
                    given[at] = match open[at] {
                        true => self.beside(branches[at], beside, keep),
                        false => self.one_of(branches[at], want, keep, mixed),
                    };
                    ended[at] = self.facts.split_off(mark);
                }
                self.meet_branches(mark, ended.into());
                let mut literals = Vec::new();
                for branch in branches {
                    self.literals(branch, &mut literals);
                }
                self.joined(given.into(), &literals)
            }
            // `(x = s.k, true)` of `s is { let k: x }`: what the `is` binds.
            Expression::AssignmentExpression(assignment)
                if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left
                    && let Some(local) = self.local(id.name.as_str())
                    && local.binding == Binding::IsBound =>
            {
                let given = self.expr(&assignment.right, None);
                self.bound(local.id, given);
                given
            }
            Expression::AssignmentExpression(assignment) => {
                if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left
                    && self.constant_write(id)
                {
                    self.expr(&assignment.right, None);
                    return self.name(id);
                }
                let place = match &assignment.left {
                    AssignmentTarget::AssignmentTargetIdentifier(id) => self.place_name(id),
                    // JavaScript evaluates the value before the target's
                    // defaults, so what it reads is narrowed as before them.
                    target @ (AssignmentTarget::ArrayAssignmentTarget(_)
                    | AssignmentTarget::ObjectAssignmentTarget(_)) => {
                        let want = self.pattern_want(target);
                        let given = self.expr(&assignment.right, Some(want));
                        let source = Source::of(&assignment.right);
                        self.pattern_writes(target, given, Some(&assignment.right), &source);
                        return given;
                    }
                    target => {
                        let write = match assignment.operator {
                            AssignmentOperator::Assign => Writing::Value(&assignment.right),
                            _ => Writing::Change,
                        };
                        target
                            .as_member_expression()
                            .and_then(|member| self.member_target(member, write))
                    }
                };
                let Some(place) = place else {
                    return self.expr(&assignment.right, None);
                };
                let at = assignment.left.span();
                let want = place.exact.unwrap_or(place.ty);
                // What it gives, what is written, and what the target may
                // hold still where nothing is.
                let (given, put, kept) = match assignment.operator {
                    AssignmentOperator::Assign => {
                        let given =
                            self.placed(Some(at), |this| this.expr(&assignment.right, Some(want)));
                        (given, given, Ty::NEVER)
                    }
                    operator => {
                        // It reads what the target holds there, which a test
                        // or an assignment before it may have narrowed.
                        let now = place
                            .key
                            .and_then(|key| self.fact(key))
                            .unwrap_or(place.reads);
                        let mark = self.facts.len();
                        // What the target keeps where a logical one leaves
                        // the value unread, and what it holds where it is
                        // read.
                        let (kept, reads) = match operator {
                            AssignmentOperator::LogicalAnd => {
                                (self.falsy(now), Some(self.truthy(now)))
                            }
                            AssignmentOperator::LogicalOr => {
                                (self.truthy(now), Some(self.falsy(now)))
                            }
                            _ => (self.arena.without_undefined(now), None),
                        };
                        if let (Some(reads), Some(key)) = (reads, place.key) {
                            self.push_fact(key, reads);
                        }
                        let right = self.expr(&assignment.right, Some(want));
                        if let Some(binary) = operator.to_binary_operator() {
                            let given = self.binary(
                                binary,
                                (now, at),
                                (right, assignment.right.span()),
                                assignment.span,
                            );
                            // What it reads may be missing still, as
                            // TypeScript has it: `xs[i] += 1` is refused,
                            // and says nothing of the next `xs[i]`.
                            let kept = match self.arena.has_undefined(now) {
                                true => Ty::UNDEFINED,
                                false => Ty::NEVER,
                            };
                            (given, given, kept)
                        } else {
                            let ran = self.facts.split_off(mark);
                            self.meet_branches(mark, vec![ran, Vec::new()]);
                            // DECISION: a member that may be missing gives
                            // what it is declared to hold, as TypeScript
                            // has it: `o.a &&= 1` is a number, though `o`
                            // may have no `a`. What `o.a` is read as after
                            // it says that it may.
                            let left = match operator {
                                AssignmentOperator::LogicalAnd if place.may_lack() => {
                                    self.falsy(want)
                                }
                                _ => kept,
                            };
                            let mut literals = Vec::new();
                            if operator != AssignmentOperator::LogicalAnd {
                                self.literals(&assignment.right, &mut literals);
                            }
                            (self.joined(vec![left, right], &literals), right, kept)
                        }
                    }
                };
                if self.left_undefined(&place, put, at) {
                    return given;
                }
                self.write_place(&place, put, Some(&assignment.right), true, at);
                if let Some((key, now)) = self.written_fact(&place, put) {
                    let now = self.arena.or(now, kept);
                    self.assign(key, Some(now));
                }
                given
            }
            Expression::SequenceExpression(sequence) => {
                let Some((last, before)) = sequence.expressions.split_last() else {
                    return Ty::UNDEFINED;
                };
                // The expressions before the last are read as dropped,
                // which must not forget that the last may be too.
                let unused = self.unused_yield;
                for expression in before {
                    self.expr_unused(expression);
                }
                self.unused_yield = unused;
                self.expr(last, want)
            }
            Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::CallExpression(_) => {
                // A `match` is the arrow the desugar calls at once: what is
                // wanted of the match is wanted of each arm's value.
                if let Expression::CallExpression(call) = e
                    && let Expression::ArrowFunctionExpression(arrow) =
                        call.callee.without_parentheses()
                    && self.desugared(arrow.span.start)
                {
                    self.arm_want = want;
                }
                if let Expression::CallExpression(_) = e {
                    self.call_want = want;
                }
                let mut short = false;
                let outer = self.ended.take();
                let ty = self.link(e, &mut short);
                self.end_chain(outer);
                if short {
                    self.arena.or(ty, Ty::UNDEFINED)
                } else {
                    ty
                }
            }
            Expression::ChainExpression(chain) => {
                let mut short = false;
                let outer = self.ended.take();
                let ty = match &chain.expression {
                    ChainElement::CallExpression(call) => self.call(call, &mut short),
                    ChainElement::TSNonNullExpression(n) => {
                        let ty = self.link(&n.expression, &mut short);
                        self.bang(n.span);
                        self.arena.without_undefined(ty)
                    }
                    // The chain's last member is read as each before it is.
                    ChainElement::StaticMemberExpression(m) => self.static_member(m, &mut short).1,
                    ChainElement::ComputedMemberExpression(m) => {
                        self.computed_member(m, &mut short)
                    }
                    ChainElement::PrivateFieldExpression(_) => Ty::ERROR,
                };
                self.end_chain(outer);
                if short {
                    self.arena.or(ty, Ty::UNDEFINED)
                } else {
                    ty
                }
            }
            Expression::NewExpression(new) => {
                if let Expression::Identifier(id) = &new.callee
                    && id.name.as_str() == "Map"
                    && self.local("Map").is_none()
                    && let Some(arguments) = &new.type_arguments
                    && let [key, value] = arguments.params.as_slice()
                {
                    let (key, value) = (self.annot(key), self.annot(value));
                    self.loose_args(&new.arguments);
                    return self.arena.intern(Kind::Map { key, value });
                }
                // `new Array<T>(length)`, as TypeScript's lib types it: the
                // element type is written, as nothing else says it.
                if let Expression::Identifier(id) = &new.callee
                    && id.name.as_str() == "Array"
                    && self.local("Array").is_none()
                    && let Some(arguments) = &new.type_arguments
                    && let [elem] = arguments.params.as_slice()
                {
                    let elem = self.annot(elem);
                    let made = self.arena.array(elem, false);
                    let f = self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([Param {
                            name: "length".into(),
                            ty: Ty::NUMBER,
                            optional: true,
                            written: None,
                        }]),
                        rest: None,
                        ret: made,
                        guard: None,
                    });
                    return self.apply(f, &new.arguments, new.span);
                }
                // `new Promise<T>(executor)`, as TypeScript's lib types it:
                // what the promise gives is written, as nothing else says
                // it. A loader that waits on something outside it settles
                // its promise through the functions the executor is given.
                if let Expression::Identifier(id) = &new.callee
                    && id.name.as_str() == "Promise"
                    && self.local("Promise").is_none()
                    && let Some(arguments) = &new.type_arguments
                    && let [value] = arguments.params.as_slice()
                {
                    let value = self.annot(value);
                    let param = |name: &str, ty, optional| Param {
                        name: name.into(),
                        ty,
                        optional,
                        written: None,
                    };
                    let one = |arena: &mut super::ty::Arena, p: Param| {
                        arena.function(Sig {
                            generics: Box::new([]),
                            params: Box::new([p]),
                            rest: None,
                            ret: Ty::VOID,
                            guard: None,
                        })
                    };
                    // A `void` argument may be left out, as TypeScript allows:
                    // `resolve()` settles a `Promise<void>`.
                    let omittable = matches!(value, Ty::VOID | Ty::UNDEFINED);
                    let resolve = one(&mut self.arena, param("value", value, omittable));
                    let reject = one(&mut self.arena, param("reason", Ty::UNKNOWN, true));
                    let executor = self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([
                            param("resolve", resolve, false),
                            param("reject", reject, false),
                        ]),
                        rest: None,
                        ret: Ty::VOID,
                        guard: None,
                    });
                    let made = self.arena.intern(Kind::Promise(value));
                    let f = self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([param("executor", executor, false)]),
                        rest: None,
                        ret: made,
                        guard: None,
                    });
                    return self.apply(f, &new.arguments, new.span);
                }
                // DECISION: `new Error(message)` is made too, for an
                // assertion function to throw; it is an object, its members
                // not read.
                if let Expression::Identifier(id) = &new.callee
                    && id.name.as_str() == "Error"
                    && self.local("Error").is_none()
                {
                    let message = self.arena.or(Ty::STRING, Ty::UNDEFINED);
                    let f = self.arena.function(Sig {
                        generics: Box::new([]),
                        params: Box::new([Param {
                            name: "message".into(),
                            ty: message,
                            optional: true,
                            written: None,
                        }]),
                        rest: None,
                        ret: Ty::OBJECT,
                        guard: None,
                    });
                    return self.apply(f, &new.arguments, new.span);
                }
                // A worker's thread has none of the page's classes, which
                // `new` reads past `name`.
                if let Expression::Identifier(id) = &new.callee
                    && self.local(id.name.as_str()).is_none()
                    && Web::named(id.name.as_str()).is_some()
                    && let Some(ty) = self.worker_name(id.name.as_str(), id.span)
                {
                    self.loose_args(&new.arguments);
                    return ty;
                }
                if let Expression::Identifier(id) = &new.callee
                    && self.local(id.name.as_str()).is_none()
                    && let Some(class) = Web::named(id.name.as_str())
                    && let Some(sig) = web::construct(&mut self.arena, class)
                {
                    let f = self.arena.function(sig);
                    return self.apply(f, &new.arguments, new.span);
                }
                // The class is a name like any other, which `name` bans;
                // `new` reads its callee itself, so it says so here too.
                if let Expression::Identifier(id) = &new.callee
                    && id.name.as_str() == "XMLHttpRequest"
                    && self.local("XMLHttpRequest").is_none()
                {
                    self.loose_args(&new.arguments);
                    return self.forbidden("XMLHttpRequest", "use `fetch`", id.span);
                }
                self.loose_args(&new.arguments);
                let callee = self.text(new.callee.span());
                self.untyped(
                    callee,
                    "`new` makes only a `Map<K, V>()`, an `Array<T>(length)`, a `Promise<T>(executor)`, an `Error(message)`, a `Request`, `Headers`, an `AbortController`, a `Uint8Array`, a `DisposableStack` or an `AsyncDisposableStack` in Ljós's API",
                    new.span,
                )
            }
            Expression::ArrowFunctionExpression(arrow) => {
                let body = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => Body::Statements(&body.statements),
                    expression => Body::Expression(expression.to_expression()),
                };
                // A `match` is an expression, the arrow the desugar calls at
                // once: its arms keep their literal types, as the arms of
                // `?:` do, so `match (thick) { when true: 3; … }` is `3 | 1`.
                let widen = !self.desugared(arrow.span.start);
                self.next_fn = super::NextFn {
                    circular: self.circular.contains(&arrow.span.start),
                    keep: returned,
                    ..Default::default()
                };
                self.generic_walk(arrow.type_parameters.as_deref(), |checker| {
                    checker.callable(
                        &arrow.params,
                        arrow.return_type.as_deref(),
                        body,
                        want,
                        arrow.r#async,
                        widen,
                        true,
                    )
                })
            }
            Expression::FunctionExpression(function) => {
                self.function_expression(function, want, returned)
            }
            Expression::TSAsExpression(cast) => {
                let constant = is_const(&cast.type_annotation);
                self.const_literal = constant;
                let ty = self.expr(&cast.expression, None);
                let end = cast.expression.span().end;
                let after = self.text(Span::new(end, cast.type_annotation.span().start));
                let before = after.len() - past_comments(after).len();
                let at = end + before as u32;
                if constant {
                    return ty;
                }
                self.cast("as", Span::new(at, at + 2));
                self.level(cast.span);
                self.annot(&cast.type_annotation)
            }
            Expression::TSTypeAssertion(cast) => {
                self.expr(&cast.expression, None);
                let written = Span::new(cast.span.start, cast.expression.span().start);
                let text = self.text(written).trim_end();
                self.cast(text, written);
                self.level(cast.span);
                self.annot(&cast.type_annotation)
            }
            Expression::TSSatisfiesExpression(satisfies) => {
                let want = self.annot(&satisfies.type_annotation);
                let said = (self.found.len(), self.module_found.len());
                let levels = self.levels.len();
                self.level_reads += 1;
                // `satisfies` leaves the value its own type, and an empty
                // array's, at the top or in a literal's member, is `never[]`
                // whatever it is to satisfy (`const a = [] satisfies {
                // length: number }` has no `map` otherwise), where it is
                // given the type of the place it goes into.
                self.own_literal = Keep::Satisfies;
                let read = self.tuples_read;
                let given = self.expr(&satisfies.expression, Some(want));
                self.level_reads -= 1;
                // What the value says of itself where it is wanted so (a
                // return, a member) is where TypeScript says it too. What a
                // `satisfies` within it says is that one's, as tsc checks
                // each: only a value of no type is not checked again.
                let within = |span: &Span| {
                    self.levels[levels..]
                        .iter()
                        .any(|level| level.start <= span.start && span.end <= level.end)
                };
                // A member written again, or over by a spread, is said beside
                // what the value is, and is no reason to leave that unsaid.
                let found = self.found[said.0..]
                    .iter()
                    .map(|(code, _, span)| (code, span));
                let modules = self.module_found[said.1..].iter().map(|f| (&f.1, &f.3));
                let found = found
                    .chain(modules)
                    .filter(|(code, _)| beside(**code) == 0)
                    .map(|(_, span)| span);
                let mut found = found.peekable();
                let clean = found.peek().is_none() || (given != Ty::ERROR && found.all(within));
                self.levels.truncate(levels);
                // An array read as a tuple satisfies the object type it
                // fits, and no other array of its type does: read again,
                // each such array is that type, so that `[[1], xs]` is held
                // to `Array<{ 0: number }>` by `xs`.
                let checked = match clean && self.tuples_read != read {
                    false => given,
                    true => {
                        self.quiet += 1;
                        let was = std::mem::replace(&mut self.tuples_as_objects, true);
                        self.own_literal = Keep::Satisfies;
                        let checked = self.expr(&satisfies.expression, Some(want));
                        self.tuples_as_objects = was;
                        self.quiet -= 1;
                        checked
                    }
                };
                // A member the type does not name is said once, as tsc says
                // it in place of the type the value does not go into.
                let excess = self.excess(&satisfies.expression, want, checked, &Said::Satisfies);
                let was = std::mem::replace(&mut self.satisfying, true);
                let elaborated = clean
                    && !excess
                    && self.elaborate(&satisfies.expression, want, checked, &Said::Satisfies);
                self.satisfying = was;
                if clean && !excess && !elaborated {
                    // Said at the keyword, as TypeScript says it.
                    let (end, start) = (
                        satisfies.expression.span().end,
                        satisfies.type_annotation.span().start,
                    );
                    let at = match self.text(Span::new(end, start)).find("satisfies") {
                        Some(at) => {
                            let at = end + at as u32;
                            Span::new(at, at + "satisfies".len() as u32)
                        }
                        None => satisfies.expression.span(),
                    };
                    self.check_satisfies(want, checked, given, at);
                }
                self.level(satisfies.span);
                given
            }
            Expression::TSNonNullExpression(n) => {
                let ty = self.expr(&n.expression, None);
                self.bang(n.span);
                self.arena.without_undefined(ty)
            }
            Expression::ThisExpression(this) => {
                if self.nested > 0 {
                    return self.forbidden(
                        "this",
                        "in a `function` it is whatever calls it; name the object by its id",
                        this.span,
                    );
                }
                match self.this {
                    Some(index) => {
                        let o = self.obj(Obj::Instance(index));
                        self.arena.intern(Kind::Object(o))
                    }
                    None => Ty::ERROR,
                }
            }
            Expression::ClassExpression(class) => {
                let start = class.span.start;
                self.forbidden(
                    "class",
                    "write a function, or a component",
                    Span::new(start, start + 5),
                )
            }
            Expression::UpdateExpression(update) => {
                let mut key = None;
                let ty = match &update.argument {
                    SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                        if !self.constant_write(id) {
                            key = self.name_key(id.name.as_str());
                        }
                        self.name(id)
                    }
                    target => target
                        .as_member_expression()
                        .and_then(|member| self.member_target(member, Writing::Change))
                        .map_or(Ty::ERROR, |place| {
                            key = place.key;
                            key.and_then(|key| self.fact(key)).unwrap_or(place.reads)
                        }),
                };
                self.need_number(update.operator.as_str(), ty, update.argument.span());
                if let Some(key) = key {
                    // Of the numbers written out it is declared of, the
                    // next one is any.
                    let next = (ty == Ty::NUMBER).then_some(ty);
                    self.assign(key, next);
                }
                Ty::NUMBER
            }
            Expression::AwaitExpression(inner) => {
                let ty = self.expr(&inner.argument, None);
                web::awaited(&mut self.arena, ty)
            }
            // A `match` or `is` that yields is a generator the desugar
            // delegates to, `(function* () { … }).apply(this, arguments)`:
            // its arms are checked, and it is what it returns, as the arrow
            // of one that does not yield is.
            Expression::YieldExpression(inner)
                if inner.delegate
                    && self.desugared(inner.span.start)
                    && let Some(Expression::CallExpression(call)) = &inner.argument
                    && let Expression::StaticMemberExpression(member) = &call.callee
                    && let Expression::FunctionExpression(function) =
                        member.object.without_parentheses()
                    && let Some(body) = &function.body =>
            {
                self.nested += 1;
                self.inline = !function.r#async;
                let f = self.callable(
                    &function.params,
                    None,
                    Body::Statements(&body.statements),
                    None,
                    function.r#async,
                    false,
                    false,
                );
                self.nested -= 1;
                // `yield*` on an `async` generator gives what its body
                // returns, not the promise an `async` function would.
                let ret = self.sig_ret(f);
                if function.r#async {
                    web::awaited(&mut self.arena, ret)
                } else {
                    ret
                }
            }
            Expression::YieldExpression(inner) => self.yielded(inner, want),
            Expression::TaggedTemplateExpression(tagged) => {
                let tag = self.expr(&tagged.tag, None);
                for expression in &tagged.quasi.expressions {
                    self.expr(expression, None);
                }
                // A tag may be the library's own (`String.raw`).
                let tag = self.method_value(tag);
                match self.arena.kind(tag) {
                    Kind::Function(sig) => sig.ret,
                    _ => Ty::ERROR,
                }
            }
            _ => Ty::ERROR,
        }
    }

    /// The member of `want`, a union of records, that `object` is by the
    /// literals it writes: TypeScript's discriminated union, so that
    /// `{ status: "done", titles: [] }` goes where `{ status: "pending" } |
    /// { status: "done"; titles: readonly string[] }` does. `want` itself
    /// where no one member is.
    fn discriminated(&mut self, want: Ty, object: &oxc_ast::ast::ObjectExpression<'a>) -> Ty {
        let Kind::Union(parts) = self.arena.kind(want) else {
            return want;
        };
        let parts = parts.clone();
        let mut fits: Vec<Ty> = parts
            .iter()
            .copied()
            .filter(|part| matches!(self.arena.kind(*part), Kind::Record(_)))
            .collect();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                continue;
            };
            let name = match &property.key {
                PropertyKey::StaticIdentifier(id) => Cow::Borrowed(id.name.as_str()),
                PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
                    s.value.exact()
                }
                _ => continue,
            };
            let literal = match &property.value {
                Expression::StringLiteral(s) => self.arena.str(&s.value.exact()),
                Expression::NumericLiteral(n) => self.arena.num(n.value),
                Expression::BooleanLiteral(b) => self.arena.boolean(b.value),
                _ => continue,
            };
            fits.retain(|part| {
                self.record_field(*part, &name)
                    .is_some_and(|(field, _)| self.takes(field, literal))
            });
        }
        match fits.as_slice() {
            [one] => *one,
            _ => want,
        }
    }

    /// For each of `object`'s properties, whether a member after it has its
    /// key, and so replaces it.
    fn written_again(&self, object: &oxc_ast::ast::ObjectExpression<'a>) -> Vec<bool> {
        let mut later = HashSet::new();
        let mut again: Vec<bool> = object
            .properties
            .iter()
            .rev()
            .map(|property| {
                Member::of(property)
                    .and_then(|member| self.literal_key(&member))
                    .is_some_and(|key| !later.insert(key))
            })
            .collect();
        again.reverse();
        again
    }

    /// The name an object literal's `member` has, and whether its key is a
    /// symbol, which the name then spells.
    pub(super) fn literal_key(&self, member: &Member<'_, 'a>) -> Option<(String, bool)> {
        match member.key {
            PropertyKey::StaticIdentifier(id) => Some((id.name.to_string(), false)),
            PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
                Some((s.value.exact().into_owned(), false))
            }
            PropertyKey::StaticNumericLiteral(n) | PropertyKey::NumericLiteral(n) => {
                Some((number_key(n.value), false))
            }
            PropertyKey::StaticMemberExpression(m) => {
                let name = self.symbol_member(&m.object, &m.property)?;
                SYMBOLS
                    .iter()
                    .find(|(symbol, ..)| *symbol == name)
                    .map(|(_, field, _)| ((*field).to_string(), true))
            }
            _ => None,
        }
    }

    /// tsc's excess property check (TS2353): an object literal written
    /// where `target` is wanted writes no key `target` has no member for,
    /// as such a key is most likely misspelt. `said` is how the target is
    /// named: the place's name, or how a return or `satisfies` says it.
    /// `given` is the type the literal is read as there. True where it
    /// reports one, which is the only thing said of it.
    pub(super) fn excess(
        &mut self,
        e: &Expression<'a>,
        target: Ty,
        given: Ty,
        said: &Said,
    ) -> bool {
        match in_place(e) {
            // What each branch is read as is not told apart from the
            // other's: neither is held to a member it does not fit.
            Expression::ConditionalExpression(conditional) => {
                let consequent = self.excess(&conditional.consequent, target, Ty::ERROR, said);
                self.excess(&conditional.alternate, target, Ty::ERROR, said) || consequent
            }
            // Each element is held to what every array of the target holds
            // there, as tsc holds it to `{ x: number } | { y: number }` for
            // `{ x: number }[] | { y: number }[]`: a tuple's own place where
            // the literal spreads nothing, so its places line up
            // (`[{ a: number }, { b: number }]`), else any of its elements.
            Expression::ArrayExpression(array) => {
                let target = self.arena.without_undefined(target);
                let parts = self.arena.members(target);
                let count = array.elements.len();
                let lined_up = !array
                    .elements
                    .iter()
                    .any(|element| matches!(element, ArrayExpressionElement::SpreadElement(_)));
                let mut found = false;
                for (at, element) in array.elements.iter().enumerate() {
                    let Some(element) = element.as_expression() else {
                        continue;
                    };
                    // Of the rest nothing is said, and the types of a wide
                    // union are not put together for each.
                    if !matches!(
                        element.without_parentheses(),
                        Expression::ConditionalExpression(_)
                            | Expression::ArrayExpression(_)
                            | Expression::ObjectExpression(_)
                            | Expression::TSSatisfiesExpression(_)
                    ) {
                        continue;
                    }
                    let elems: Vec<Ty> = parts
                        .iter()
                        .filter_map(|part| match self.arena.kind(*part) {
                            Kind::Tuple(tuple) if lined_up => {
                                tuple.place_of(at, count).map(|place| place.ty)
                            }
                            _ => self.arena.elem_of(*part).map(|(elem, _)| elem),
                        })
                        .collect();
                    let elem = match elems[..] {
                        [] => continue,
                        [elem] => elem,
                        _ => self.arena.union(elems),
                    };
                    let given = self.given_at(given, &at.to_string(), false);
                    let said = said.at(&format!("[{at}]"));
                    found |= self.excess(element, elem, given, &said);
                }
                found
            }
            Expression::ObjectExpression(object) => self.excess_object(object, target, given, said),
            // A literal `satisfies` holds is held to where it is given too,
            // as tsc does: each `satisfies` of a chain has said what the
            // type it holds the literal to does not name, and a key is said
            // again for each other type (tsc says the same words at the
            // same place once). The literal is held to each type once: to
            // ask each one only of the one it wraps is twice the work for
            // each `satisfies` written.
            Expression::TSSatisfiesExpression(_) => {
                let mut inner = in_place(e);
                let mut held = Vec::new();
                while let Expression::TSSatisfiesExpression(satisfies) = inner {
                    held.push(&satisfies.type_annotation);
                    inner = in_place(&satisfies.expression);
                }
                let shown =
                    |checker: &Self, ty| checker.arena.display(ty, &|o| checker.obj_name(o));
                let target_shown = shown(self, target);
                for annotation in held {
                    let own = self.annot(annotation);
                    if own == target || shown(self, own) == target_shown {
                        self.quiet += 1;
                        let said_there = self.excess(inner, own, given, &Said::Satisfies);
                        self.quiet -= 1;
                        return said_there;
                    }
                }
                self.excess(inner, target, given, said)
            }
            _ => false,
        }
    }

    /// Whether `given` does not go where `target` is wanted, as
    /// `check_assign_at` judges it.
    pub(super) fn refuses(&mut self, target: Ty, given: Ty) -> bool {
        let taken = match self.goes_by_members(target, given) {
            Some(met) => met,
            None if self.satisfying => self.takes_as(target, given, false),
            None => self.takes(target, given),
        };
        !taken
            && !self.names_a_state(target, given)
            && !(self.satisfying && self.meets_some(target, given))
    }

    /// tsc's elaboration: where `e`, read as `given`, does not go where
    /// `target` is wanted, and is a literal written in place, the mismatch
    /// is said where tsc says it: at each member whose value does not fit
    /// (its key), each element that does not (itself), and the expression
    /// an arrow function returns, as far down as a literal is written. A
    /// function whose call would fit is said at itself. True where it said
    /// something; the place is then said nothing of.
    pub(super) fn elaborate(
        &mut self,
        e: &Expression<'a>,
        target: Ty,
        given: Ty,
        said: &Said,
    ) -> bool {
        if !self.refuses(target, given) {
            return false;
        }
        // Most likely a call left out: tsc says it at the function.
        if let (Kind::Function(sig), Said::Named(name)) = (self.arena.kind(given), said) {
            let ret = sig.ret;
            if sig.guard.is_none()
                && !matches!(self.arena.kind(ret), Kind::Error | Kind::Never)
                && self.takes(target, ret)
            {
                let name = name.clone();
                let word = self.word(target);
                self.check_assign(&name, target, &word, given, e.span());
                return true;
            }
        }
        match e {
            Expression::ParenthesizedExpression(inner) => {
                self.elaborate(&inner.expression, target, given, said)
            }
            Expression::TSAsExpression(cast) if is_const(&cast.type_annotation) => {
                self.elaborate(&cast.expression, target, given, said)
            }
            Expression::SequenceExpression(sequence) => match sequence.expressions.last() {
                Some(last) => self.elaborate(last, target, given, said),
                None => false,
            },
            Expression::AssignmentExpression(assignment)
                if assignment.operator == AssignmentOperator::Assign =>
            {
                self.elaborate(&assignment.right, target, given, said)
            }
            Expression::ObjectExpression(object) => {
                self.elaborate_object(object, target, given, said)
            }
            Expression::ArrayExpression(array) => self.elaborate_array(array, target, said),
            Expression::ArrowFunctionExpression(arrow) => {
                self.elaborate_arrow(arrow, target, given, said)
            }
            _ => false,
        }
    }

    /// What `value`, read quietly as it is where `want` is wanted, is: a
    /// member's or an element's own type, which the literal's type has
    /// lost (`[xs, words]` is a `(number[] | string[])[]`).
    fn read_quietly(&mut self, value: &Expression<'a>, want: Ty) -> Ty {
        self.quietly(|this| this.expr(value, Some(want)))
    }

    fn quietly(&mut self, read: impl FnOnce(&mut Self) -> Ty) -> Ty {
        self.quiet += 1;
        // What is elaborated within the value is its own, not the spread's.
        let over = std::mem::replace(&mut self.spread_over, false);
        let ty = read(self);
        self.spread_over = over;
        self.quiet -= 1;
        ty
    }

    /// A member or element that does not fit, said at `at`: further down
    /// where its value is a literal, at a key it writes that `want` has
    /// not, else there.
    fn elaborate_at(
        &mut self,
        value: Option<&Expression<'a>>,
        want: Ty,
        got: Ty,
        said: &Said,
        at: Span,
    ) {
        if let Some(value) = value
            && (self.elaborate(value, want, got, said) || self.excess(value, want, got, said))
        {
            return;
        }
        self.misfit_at(value, want, got, said, at);
    }

    /// A value that does not fit, said at `at` as a whole.
    fn misfit_at(
        &mut self,
        value: Option<&Expression<'a>>,
        want: Ty,
        got: Ty,
        said: &Said,
        at: Span,
    ) {
        let name = match said {
            Said::Named(name) => name.clone(),
            _ => String::new(),
        };
        let word = self.word(want);
        let span = value.map_or(at, |value| value.span());
        self.check_assign_at(&name, want, &word, got, span, at);
    }

    fn elaborate_object(
        &mut self,
        object: &oxc_ast::ast::ObjectExpression<'a>,
        target: Ty,
        given: Ty,
        said: &Said,
    ) -> bool {
        let target = self.arena.without_undefined(target);
        let last_spread = object
            .properties
            .iter()
            .rposition(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_)));
        let target = self.discriminant(target, object);
        let parts: Vec<Ty> = self
            .arena
            .members(target)
            .into_iter()
            .filter(|&part| !self.arena.is_primitive(part))
            .collect();
        let again = self.written_again(object);
        let mut said_any = false;
        for (place, property) in object.properties.iter().enumerate() {
            // A spread's keys are not written here, nor are an accessor's
            // values: tsc says them at the place.
            let Some(member) = Member::of(property).filter(|member| !member.is_accessor()) else {
                continue;
            };
            let Some((name, symbol)) = self.literal_key(&member) else {
                continue;
            };
            // What the member reads as: an optional one may be missing,
            // so `undefined` given for it is no mismatch of the member's
            // (`exactOptionalPropertyTypes` says that of the whole).
            let mut wants: Vec<Ty> = Vec::with_capacity(parts.len());
            for part in &parts {
                if let Some((ty, optional)) = self.record_key(*part, &name, symbol) {
                    wants.push(match optional {
                        true => self.arena.or(ty, Ty::UNDEFINED),
                        false => ty,
                    });
                }
            }
            if wants.is_empty() {
                continue;
            }
            let want = self.arena.union(wants);
            // tsc reads a member from the whole, so one a later spread or
            // member writes over is what that gives it, said at the key
            // written here, and so is each member of a literal written
            // there (`{ a: { b: [] }, ...{ a: { b: ["x"] } } }` is said at
            // `b`).
            let over = self.spread_over
                || last_spread.is_some_and(|spread| spread > place)
                || again[place];
            let whole = over
                .then(|| self.record_key(given, &name, symbol))
                .flatten();
            let got = match whole {
                Some((ty, _)) => ty,
                None => self.quietly(|this| this.member_given(member.given, Some(want))),
            };
            if !self.refuses(want, got) {
                continue;
            }
            said_any = true;
            // A computed key is said with its brackets, as tsc says it.
            let at = self.key_span(&member);
            let mut value = member.given.value().filter(|_| !member.shorthand);
            let said = said.member(&name);
            let was = std::mem::replace(&mut self.spread_over, whole.is_some());
            // A literal that goes there itself, whatever is written over
            // it, may still write what the member has not.
            if whole.is_some()
                && let Some(written) = value.take()
            {
                let mut found = self.elaborate(written, want, got, &said);
                if !found {
                    let own = self.read_quietly(written, want);
                    found = !self.refuses(want, own) && self.excess(written, want, own, &said);
                }
                if found {
                    self.spread_over = was;
                    continue;
                }
            }
            self.elaborate_at(value, want, got, &said, at);
            self.spread_over = was;
        }
        said_any
    }

    fn elaborate_array(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
        target: Ty,
        said: &Said,
    ) -> bool {
        let target = self.arena.without_undefined(target);
        let parts = self.arena.members(target);
        let mut said_any = false;
        for (at, element) in array.elements.iter().enumerate() {
            if matches!(
                element,
                ArrayExpressionElement::SpreadElement(_) | ArrayExpressionElement::Elision(_)
            ) {
                continue;
            }
            let element = element.to_expression();
            // What each array of the target holds, and what each object
            // type gives the index, as tsc reads `target[at]`: its member
            // of that name, else its number or string index signature. A
            // template one (`${number}`) tsc does not read by a number, so
            // what only it covers is said of the whole. A tuple's member is
            // a place before its rest: an element in or after the rest is
            // said of the whole, and so is one an optional place, read
            // with `undefined`, takes (`[number, string?]` given
            // `[1, undefined]`).
            let key = at.to_string();
            let mut wants: Vec<Ty> = Vec::with_capacity(parts.len());
            for part in &parts {
                let kind = self.arena.kind(*part);
                let want = match (kind, kind.shape()) {
                    (Kind::Array { elem, .. }, _) => Some((*elem, false)),
                    (Kind::Tuple(tuple), _) => tuple.member(at),
                    (_, Some((fields, string, number))) => {
                        match fields.iter().find(|field| field.named(&key)) {
                            Some(field) => Some((field.ty, field.optional)),
                            None => number.or(string).map(|index| (index.value, false)),
                        }
                    }
                    _ => None,
                };
                wants.extend(want.map(|(ty, optional)| match optional {
                    true => self.arena.or(ty, Ty::UNDEFINED),
                    false => ty,
                }));
            }
            if wants.is_empty() {
                continue;
            }
            let want = self.arena.union(wants);
            let got = self.read_quietly(element, want);
            if !self.refuses(want, got) {
                continue;
            }
            said_any = true;
            self.elaborate_at(
                Some(element),
                want,
                got,
                &said.at(&format!("[{at}]")),
                element.span(),
            );
        }
        said_any
    }

    /// An arrow function that returns an expression, with no parameter
    /// annotated, is said at what it returns where that does not fit.
    fn elaborate_arrow(
        &mut self,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>,
        target: Ty,
        given: Ty,
        said: &Said,
    ) -> bool {
        if matches!(arrow.body, ArrowFunctionBody::FunctionBody(_))
            || arrow
                .params
                .items
                .iter()
                .any(|param| param.type_annotation.is_some())
        {
            return false;
        }
        let body = arrow.body.to_expression();
        let Kind::Function(sig) = self.arena.kind(given) else {
            return false;
        };
        let got = sig.ret;
        let rets: Vec<Ty> = self
            .arena
            .members(target)
            .into_iter()
            .filter_map(|part| match self.arena.kind(part) {
                Kind::Function(sig) => Some(sig.ret),
                _ => None,
            })
            .collect();
        if rets.is_empty() {
            return false;
        }
        let want = self.arena.union(rets);
        if !self.refuses(want, got) {
            return false;
        }
        // What a function returns is no literal written there to TypeScript:
        // a key it has beside one it lacks goes unsaid.
        let said = said.at("()");
        if !self.elaborate(body, want, got, &said) {
            self.misfit_at(Some(body), want, got, &said, body.span());
        }
        true
    }

    /// The members of the union `want` an object literal is by its
    /// discriminants: each key every member has, which the literal writes
    /// as a literal, keeps those members that take it, as tsc picks the
    /// member whose excess keys it says. `want` where that keeps none.
    fn discriminant(&mut self, want: Ty, object: &oxc_ast::ast::ObjectExpression<'a>) -> Ty {
        let mut fits = self.arena.members(want);
        if fits.len() < 2 {
            return want;
        }
        for member in members(object) {
            let Some((name, symbol)) = self.literal_key(&member) else {
                continue;
            };
            let literal = match member.given.value() {
                Some(Expression::StringLiteral(s)) => self.arena.str(&s.value.exact()),
                Some(Expression::NumericLiteral(n)) => self.arena.num(n.value),
                Some(Expression::BooleanLiteral(b)) => self.arena.boolean(b.value),
                _ => continue,
            };
            let fields: Option<Vec<Ty>> = fits
                .iter()
                .map(|part| {
                    self.record_key(*part, &name, symbol)
                        .map(|(field, _)| field)
                })
                .collect();
            let Some(fields) = fields else { continue };
            let kept: Vec<Ty> = fits
                .iter()
                .zip(fields)
                .filter(|(_, field)| self.takes(*field, literal))
                .map(|(part, _)| *part)
                .collect();
            if !kept.is_empty() {
                fits = kept;
            }
        }
        self.arena.union(fits)
    }

    fn excess_object(
        &mut self,
        object: &oxc_ast::ast::ObjectExpression<'a>,
        target: Ty,
        given: Ty,
        said: &Said,
    ) -> bool {
        let target = self.arena.without_undefined(target);
        let target = self.discriminant(target, object);
        // A primitive part never takes an object literal, so it leaves the
        // literal to the object types beside it, as tsc's union does.
        let candidates: Vec<Ty> = self
            .arena
            .members(target)
            .into_iter()
            .filter(|&part| {
                !self.arena.is_primitive(part)
                    && !matches!(
                        self.arena.kind(part),
                        Kind::Null
                            | Kind::Void
                            | Kind::Never
                            | Kind::Enum { .. }
                            | Kind::Key { .. }
                    )
            })
            .collect();
        // `{}` takes any object, keys and all, as tsc's does.
        if candidates
            .iter()
            .any(|part| matches!(self.arena.kind(*part), Kind::Record(fields) if fields.is_empty()))
        {
            return false;
        }
        // A part that is no object type (`object`, `unknown`, a class's
        // instance) takes any key.
        let shaped = candidates
            .iter()
            .all(|part| matches!(self.arena.kind(*part), Kind::Record(_) | Kind::Indexed(_)));
        if candidates.is_empty() || !shaped {
            return false;
        }
        // A member written that does not go where it is wanted is what tsc
        // says in place of a key the type does not name: the place says it.
        let again = self.written_again(object);
        for (at, property) in object.properties.iter().enumerate() {
            let Some(member) = Member::of(property) else {
                continue;
            };
            let Some((name, symbol)) = self.literal_key(&member) else {
                continue;
            };
            // The object has the last of a member written twice, and a
            // spread's where one after it always writes it.
            if again[at] || self.is_overwritten(&member) {
                continue;
            }
            let values: Vec<Ty> = candidates
                .iter()
                .filter_map(|part| {
                    self.record_key(*part, &name, symbol)
                        .map(|(value, _)| value)
                })
                .collect();
            if values.is_empty() {
                continue;
            }
            let value = self.arena.union(values);
            // What the object is given has its literals widened where no
            // one object type was wanted (`kind: string`); a literal
            // written is its own literal, as tsc keeps it there.
            let own = match member.given.value() {
                Some(
                    literal @ (Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)),
                ) => self.expr(literal, Some(value)),
                _ => self.given_at(given, &name, symbol),
            };
            if !self.takes_as(value, own, false) && !self.meets_some(value, own) {
                return false;
            }
        }
        // A literal written as a member is held to what each part that has the
        // member gives it, as one union, and what it writes too many comes
        // before the literal's own. Of a member written twice tsc looks at
        // the last, and where that writes one too many, at each before it.
        let mut last_said: HashMap<(String, bool), bool> = HashMap::new();
        for property in object.properties.iter().rev() {
            // A spread's keys are not written here, and tsc lets them by.
            let Some(member) = Member::of(property) else {
                continue;
            };
            let Some(key) = self.literal_key(&member) else {
                continue;
            };
            let last = last_said.get(&key).copied();
            let looked_at = last.unwrap_or_else(|| !self.is_overwritten(&member));
            let mut found = false;
            // What a method returns is held to its place as any function's
            // is, not by what it writes too many.
            if looked_at && let Some(written) = member.given.value() {
                let (name, symbol) = &key;
                let values: Vec<Ty> = candidates
                    .iter()
                    .filter_map(|part| {
                        self.record_key(*part, name, *symbol)
                            .map(|(value, _)| value)
                    })
                    .collect();
                if !values.is_empty() {
                    let value = self.arena.union(values);
                    let given = self.given_at(given, name, *symbol);
                    found = self.excess(written, value, given, &said.member(name));
                }
            }
            if last.is_none() {
                last_said.insert(key, found);
            }
        }
        if last_said.into_values().any(|found| found) {
            return true;
        }
        // What it writes beside a type parameter's value makes an
        // intersection with the type parameter, which may have any name.
        if self.open.contains(&(self.module, object.span.start)) {
            return false;
        }
        for member in members(object) {
            let Some((name, symbol)) = self.literal_key(&member) else {
                continue;
            };
            if self.is_overwritten(&member) {
                continue;
            }
            // DECISION: a string index signature knows a symbol's key too:
            // the lenient reading where tsc's is unsure, as the checker
            // never refuses what tsc takes.
            let known = candidates.iter().any(|part| {
                let kind = self.arena.kind(*part);
                self.arena.position(*part, &name, symbol).is_some()
                    || kind.keyed().is_some_and(|keyed| match symbol {
                        true => keyed.symbol.is_some() || keyed.string.is_some(),
                        false => !keyed.indexes_of(&name).is_empty(),
                    })
            });
            if !known {
                let word = format!("`{}`", self.arena.display(target, &|o| self.obj_name(o)));
                let message = format!("{} {word}, which has no `{name}`", said.subject());
                self.report(Code::TsAssignType, message, member.key.span());
                return true;
            }
        }
        false
    }

    /// Whether a spread after the member always writes it again, which is
    /// then all that is said of it.
    fn is_overwritten(&self, member: &Member<'_, 'a>) -> bool {
        let at = (self.module, member.key.span().start);
        self.overwritten.contains(&at)
    }

    /// What the literal read as `given` holds at the key `name`, a symbol's
    /// where `symbol` is: an array's element, an object type's member, and
    /// the error, which goes anywhere, where it is not told.
    fn given_at(&mut self, given: Ty, name: &str, symbol: bool) -> Ty {
        if let Kind::Tuple(tuple) = self.arena.kind(given)
            && !symbol
            && let Ok(at) = name.parse::<usize>()
        {
            let held = tuple.at(at).map(|(held, _)| held).unwrap_or_default();
            return match held.is_empty() {
                true => Ty::ERROR,
                false => self.arena.union(held),
            };
        }
        match self.arena.kind(given) {
            Kind::Array { elem, .. } if !symbol && is_number_name(name) => *elem,
            Kind::Record(_) | Kind::Indexed(_) | Kind::Meet(_) => self
                .record_key(self.known_part(given), name, symbol)
                .map_or(Ty::ERROR, |(ty, _)| ty),
            // A literal a union is spread into is each of the types it makes.
            Kind::Union(parts) => {
                let parts = parts.clone();
                let mut held = Vec::with_capacity(parts.len());
                for part in parts {
                    held.push(self.given_at(part, name, symbol));
                }
                self.arena.union(held)
            }
            _ => Ty::ERROR,
        }
    }

    pub(super) fn record_field(&mut self, record: Ty, name: &str) -> Option<(Ty, bool)> {
        self.record_key(record, name, false)
    }

    /// The object type whose members `part` is known to have: of an
    /// intersection with a type parameter, that of its other types.
    fn known_part(&self, part: Ty) -> Ty {
        self.arena.object_part(part).unwrap_or(part)
    }

    /// What an object literal's member `name` is wanted as where `want` is,
    /// and whether it may be left out: as tsc types it, of a union the union
    /// of what each object type that has it has it as, optional where each
    /// of them makes it so.
    fn member_want(&mut self, want: Ty, name: &str, symbol: bool) -> Option<(Ty, bool)> {
        let Kind::Union(parts) = self.arena.kind(want) else {
            return self.record_key(self.known_part(want), name, symbol);
        };
        let parts = parts.clone();
        let mut tys = Vec::new();
        let mut optional = true;
        for part in parts.iter().copied() {
            if let Some((ty, maybe)) = self.record_key(self.known_part(part), name, symbol) {
                tys.push(ty);
                optional &= maybe;
            }
        }
        (!tys.is_empty()).then(|| (self.arena.union(tys), optional))
    }

    /// The object type of the union `want` the object literal `made` goes
    /// into once each member of `nests`, written holding arrays written
    /// empty, is what that type has it as where it was written empty, which
    /// its own type (`never[]`) goes into: `{ a: [], b: text }` is the `{ a:
    /// string[]; b: string }` of `{ a: number[]; b: number } | { a:
    /// string[]; b: string }`. What else a member holds is what it was read
    /// as (`nest_fill`), so a mutable array beside an empty one is still
    /// held to its own type, unless `strict` is off (`takes_as`).
    fn nest_choice(
        &mut self,
        want: Ty,
        made: Ty,
        nests: &[Nested<'_, 'a>],
        strict: bool,
    ) -> Option<Ty> {
        let Kind::Record(fields) = self.arena.kind(made).clone() else {
            return None;
        };
        'parts: for part in self.arena.parts(want).to_vec() {
            let mut chosen = fields.to_vec();
            for nested in nests {
                let Some((ty, _)) = self.record_key(part, &nested.name, nested.symbol) else {
                    continue 'parts;
                };
                let Some(filled) = self.nest_fill(nested.value, nested.read, ty, strict) else {
                    continue 'parts;
                };
                let filled = nested
                    .beside
                    .iter()
                    .fold(filled, |filled, &beside| self.arena.or(filled, beside));
                if let Some(at) = self.arena.position(made, &nested.name, nested.symbol) {
                    chosen[at].ty = filled;
                }
            }
            let chosen = self.arena.intern(Kind::Record(chosen.into_boxed_slice()));
            if self.takes_as(part, chosen, strict) {
                return Some(chosen);
            }
        }
        None
    }

    /// What `e`, read as `read` and holding arrays written empty
    /// (`nest_of`), is where `want` is wanted: an array written empty to
    /// any depth is `want`, which its `never[]` goes into, and of an object
    /// literal each member holding one is filled so in the first object
    /// type of `want` the whole then goes into. Every other member keeps
    /// the type it was read as. `None` where none of `want` takes it, as
    /// `takes_as` does with `strict`.
    fn nest_fill(&mut self, e: &Expression<'a>, read: Ty, want: Ty, strict: bool) -> Option<Ty> {
        let Expression::ObjectExpression(object) = e.without_parentheses() else {
            if let Some(nest) = self.empty_nest(e) {
                return self.takes_as(want, nest, false).then_some(want);
            }
            // An array written out is a new one nothing else holds, so it
            // is read again where `want` is, as TypeScript types it by the
            // object type the object goes into (#1571).
            if !matches!(e.without_parentheses(), Expression::ArrayExpression(_)) {
                return None;
            }
            // What is wrong in it however it is read (a name not in scope,
            // a member it lacks) was said where it was read; only what
            // reading it where `want` is adds says it does not go there.
            self.quiet += 1;
            let before = self.hushed;
            self.own_literal = Keep::No;
            self.expr(e, None);
            let own = self.hushed.wrapping_sub(before);
            let before = self.hushed;
            self.own_literal = Keep::No;
            let ty = self.expr(e, Some(want));
            let wanted = self.hushed.wrapping_sub(before);
            self.quiet -= 1;
            return (wanted <= own && self.takes_as(want, ty, strict)).then_some(ty);
        };
        let Kind::Record(fields) = self.arena.kind(read).clone() else {
            return None;
        };
        let again = self.written_again(object);
        let mut members = Vec::new();
        for (at, property) in object.properties.iter().enumerate() {
            let member = Member::of(property)?;
            let key = self.literal_key(&member)?;
            let Some(field) = self.arena.position(read, &key.0, key.1) else {
                continue;
            };
            // A key written again is the later one's.
            if !again[at]
                && let Some(value) = member.given.value()
                && self.renested(value, fields[field].ty)
            {
                members.push((field, key, value));
            }
        }
        'parts: for part in self.arena.parts(want).to_vec() {
            let mut chosen = fields.to_vec();
            for (field, (name, symbol), value) in &members {
                let Some((ty, _)) = self.record_key(part, name, *symbol) else {
                    continue 'parts;
                };
                let Some(filled) = self.nest_fill(value, fields[*field].ty, ty, strict) else {
                    continue 'parts;
                };
                chosen[*field].ty = filled;
            }
            let chosen = self.arena.intern(Kind::Record(chosen.into_boxed_slice()));
            if self.takes_as(part, chosen, strict) {
                return Some(chosen);
            }
        }
        None
    }

    fn record_key(&mut self, record: Ty, name: &str, symbol: bool) -> Option<(Ty, bool)> {
        let kind = self.arena.kind(record);
        let (fields, ..) = kind.shape()?;
        let at = self.arena.position(record, name, symbol);
        match at.map(|at| &fields[at]) {
            Some(f) => Some((f.ty, f.optional)),
            // A symbol key reads only a symbol index signature.
            None if symbol => kind.keyed()?.symbol.map(|index| (index.value, false)),
            // A key no field names is what its index signatures read.
            None => self
                .index_read(record, name)
                .map(|index| (index.value, false)),
        }
    }

    // The rules of the subset that are not types.

    /// `x!`, reported at the `!`.
    fn bang(&mut self, span: Span) {
        self.report(
            Code::TsNoCast,
            "`!` tells the checker a value is not undefined: compare it with `undefined` first"
                .into(),
            Span::new(span.end - 1, span.end),
        );
    }

    /// `x as T` or `<T>x`, reported at `written`.
    fn cast(&mut self, what: &str, written: Span) {
        self.report(
            Code::TsNoCast,
            format!(
                "`{what}` tells the checker a type it cannot see: narrow the value with `typeof` or a comparison"
            ),
            written,
        );
    }

    /// Reports what the subset leaves out of JavaScript.
    pub(super) fn forbidden(&mut self, what: &str, fix: &str, span: Span) -> Ty {
        self.report(
            Code::TsForbidden,
            format!("`{what}` is not in Ljós's API: {fix}"),
            span,
        );
        Ty::ERROR
    }

    /// A member that reaches an object's prototype: whether it is one.
    fn forbid_member(&mut self, name: &str, span: Span) -> bool {
        if !matches!(name, "prototype" | "__proto__") {
            return false;
        }
        self.forbidden(name, "write a function that takes the object", span);
        true
    }

    /// Whether the API leaves out the member `name` of `receiver`, which is
    /// reported at `span`. Every form that names a member asks here (`.name`,
    /// `["name"]`, a pattern, `typeof a.name`), so that none reads or writes
    /// what another refuses. A member the value declares is its own.
    pub(super) fn refuse_member(&mut self, receiver: Ty, name: &str, span: Span) -> bool {
        if self.forbid_member(name, span) {
            return true;
        }
        let untyped = builtins::OBJECT_UNTYPED.contains(&name);
        if name != DESTROY && !untyped {
            return false;
        }
        for part in self.arena.members(receiver) {
            // What is not known to have a member is narrowed, and what a
            // script or a module gives has a report of its own.
            let unread = matches!(
                self.arena.kind(part),
                Kind::Error
                    | Kind::Never
                    | Kind::Undefined
                    | Kind::Void
                    | Kind::Null
                    | Kind::Unknown
                    | Kind::NonNullish
                    | Kind::NonPrimitive
                    | Kind::Script(_)
                    | Kind::Module(_)
                    | Kind::Global(Global::Qt)
            );
            if unread || self.member_one(part, name).is_some() {
                continue;
            }
            if self.destroys(part, name) {
                self.forbidden(name, DESTROY_RULE, span);
                return true;
            }
            if untyped {
                let fix = self.lacks(part);
                self.untyped(name, &fix, span);
                return true;
            }
        }
        false
    }

    /// `refuse_member` for a key of the type `key`, written at `span`: each
    /// name the type says it may be.
    pub(super) fn refuse_key(&mut self, receiver: Ty, key: Ty, span: Span) -> bool {
        self.key_names(key)
            .names
            .iter()
            .any(|name| self.refuse_member(receiver, name, span))
    }

    /// The place a write to `member` goes to, its object and its key read.
    /// Every form that writes a member asks here (`o.a = …`, `o.a += …`,
    /// `o.a++`, a pattern, a loop's head), so that none writes what another
    /// refuses. `None` where what refuses the write is said, or nothing is
    /// known to hold the value to.
    fn member_target(
        &mut self,
        member: &MemberExpression<'a>,
        write: Writing<'_, 'a>,
    ) -> Option<Place> {
        match member {
            MemberExpression::StaticMemberExpression(m) => {
                let mut short = false;
                let outer = self.ended.take();
                let object = self.link(&m.object, &mut short);
                self.end_chain(outer);
                let object = self.defined(object, m.object.span());
                let name = m.property.name.as_str();
                let named = m.property.span;
                self.renamed_write(object, name, m);
                if self.refuse_member(object, name, named)
                    || self.write_member(object, name, named, m.span)
                {
                    return None;
                }
                if self.arena.is_never(object) {
                    self.member_of_never(name, named, m.object.span());
                    return None;
                }
                let value = match write {
                    Writing::Value(value) => Some(value),
                    Writing::Taken | Writing::Change => None,
                };
                if !matches!(write, Writing::Change)
                    && self.worker_module_write(object, name, value, m.span)
                {
                    return None;
                }
                if self.refuse_lacking(object, (name, named), Some(&m.object)) {
                    return None;
                }
                let key = self
                    .path_key(&m.object)
                    .map(|of| self.member_key(of, Cow::Borrowed(name)));
                let mut place = self.place_member(object, name, key)?;
                // A key after a dot is a string literal key, and goes into
                // each index signature of it, as in brackets.
                let literal = self.arena.str(name);
                place.also = self.index_writes(object, literal);
                Some(place)
            }
            MemberExpression::ComputedMemberExpression(m) => {
                let object = self.expr(&m.object, None);
                let object = self.defined(object, m.object.span());
                let index = self.expr(&m.expression, None);
                let key = m.expression.span();
                if self.script_index(object, &m.expression)
                    || self.unknown_object(object, &m.object)
                    || self.refuse_key(object, index, key)
                    || self.write_key(object, index, key, m.span)
                    || self.write_index(object, index, m.object.span())
                {
                    return None;
                }
                let also = self.index_writes(object, index);
                // A key that may be one of several names is written as each
                // of them, so it takes undefined where each one holds it.
                let index = self.known_key(object, index);
                let (mut read, mut refused, mut holds) = (Vec::new(), false, true);
                for one in self.arena.members(index) {
                    let mut reads = Reads::default();
                    read.push(self.index_in(object, one, m.span, key, &mut reads, &mut refused));
                    holds &= reads.holds;
                }
                let reads = self.arena.union(read);
                let ty = match holds {
                    true => reads,
                    false => self.arena.without_undefined(reads),
                };
                // Named by what is written, so the value given is checked
                // against what the key holds, as tsc does.
                Some(Place {
                    name: self.text(m.span).to_string(),
                    word: self.word(ty),
                    ty,
                    key: self.computed_key(m),
                    exact: None,
                    resets: false,
                    reads,
                    also,
                })
            }
            MemberExpression::PrivateFieldExpression(m) => {
                self.expr(&m.object, None);
                None
            }
        }
    }

    /// The place a pattern's `name` writes, where it is one to hold a value
    /// to.
    fn name_target(&mut self, id: &IdentifierReference<'a>) -> Option<Place> {
        // What an `is` binds is written by the desugar.
        let bound = self
            .local(id.name.as_str())
            .is_some_and(|local| local.binding == Binding::IsBound);
        if self.constant_write(id) || bound || self.desugared(id.span.start) {
            return None;
        }
        self.place_name(id)
    }

    /// Whether `given` leaves the optional member `place` undefined, which
    /// is said at `at`, its target.
    fn left_undefined(&mut self, place: &Place, given: Ty, at: Span) -> bool {
        let Some(exact) = place.exact else {
            return false;
        };
        let refused = self.arena.has_undefined(given) && !self.arena.has_undefined(exact);
        if refused {
            self.optional_exact(&place.name, at);
        }
        refused
    }

    /// Holds a value of type `given`, written to `place`, to what the place
    /// takes, said at `at`, the target, as TypeScript says it. `value` is
    /// the value as written, where one is; what does not fit is said within
    /// it where it is `whole`, all that the assignment is given, and at the
    /// target where a pattern takes it from what is.
    fn write_place(
        &mut self,
        place: &Place,
        given: Ty,
        value: Option<&Expression<'a>>,
        whole: bool,
        at: Span,
    ) {
        if place.name.is_empty() {
            return;
        }
        let takes = if place.resets {
            self.arena.or(place.ty, Ty::UNDEFINED)
        } else {
            place.ty
        };
        let span = value.map_or(at, |value| value.span());
        let before = self.reported();
        let within = value.is_some_and(|value| {
            let said = Said::Named(place.name.clone());
            self.excess(value, takes, given, &said)
                || (whole && self.elaborate(value, takes, given, &said))
        });
        if !within {
            self.check_assign_at(&place.name, takes, &place.word, given, span, at);
        }
        // A key more than one index signature covers is written as each of
        // them at once; the first it fails is said, at the target as the one
        // above is.
        for &value in &place.also {
            if self.reported() != before {
                break;
            }
            let word = self.word(value);
            self.check_assign_at(&place.name, value, &word, given, span, at);
        }
    }

    /// What is known of `place` once it is given a value of type `given`.
    fn written_fact(&mut self, place: &Place, given: Ty) -> Option<(Key, Ty)> {
        let key = place.key?;
        // A reset is not held: the property reads as its type again (a size
        // as its implicit size), not undefined.
        let ty = if place.resets && self.arena.has_undefined(given) {
            place.ty
        } else {
            self.narrowed(place.ty, given)
        };
        Some((key, ty))
    }

    /// The names a key of the type `key` may be. What reads, writes, tests
    /// or takes a member by a key asks here which it names.
    pub(super) fn key_names(&self, key: Ty) -> KeyNames {
        let mut names = Vec::new();
        let mut only = true;
        for part in self.arena.members(key) {
            let bound = match *self.arena.kind(part) {
                Kind::Param { constraint, .. } => constraint,
                _ => part,
            };
            for part in self.arena.parts(bound) {
                match self.arena.kind(*part) {
                    Kind::Str(name) => names.push(name.clone()),
                    _ => only = false,
                }
            }
        }
        KeyNames { names, only }
    }

    /// Whether `name`, which the type `part` does not list, is the
    /// `destroy` every object of QML's has at run time: the API leaves it
    /// out, which is not that the object lacks it.
    fn destroys(&self, part: Ty, name: &str) -> bool {
        name == DESTROY
            && match *self.arena.kind(part) {
                Kind::Param { constraint, .. } => self
                    .arena
                    .members(constraint)
                    .into_iter()
                    .any(|part| self.holds_an_object(part)),
                _ => self.holds_an_object(part),
            }
    }

    /// `p.Material.dark = true`: a write to a member of Material's
    /// attached type that is `Appearance`'s now, told as a binding to it
    /// is. A read is not: it reads the same either way.
    fn renamed_write(&mut self, object: Ty, name: &str, m: &StaticMemberExpression<'_>) {
        let Kind::Object(o) = *self.arena.kind(object) else {
            return;
        };
        let Some(QKind::Builtin(ty)) = self.kind_of(o) else {
            return;
        };
        let written = self.text(m.object.span());
        // `(p.Material).dark` and `(p).Material.dark` are both
        // `p.Appearance.dark`: parentheses group what is read, they are not
        // part of the object it is read from.
        let receiver = match m.object.without_parentheses() {
            Expression::StaticMemberExpression(at) => {
                Some(self.text(at.object.without_parentheses().span()))
            }
            _ => None,
        };
        if let Some(message) =
            crate::compile::renamed_member(self.c.types.oracle, ty, written, receiver, name)
        {
            self.report(Code::RenamedMember, message, m.span);
        }
    }

    /// A write to the member `name` of `object`, named at `span` in the
    /// target `whole`: whether a part of it declares the member readonly,
    /// which is reported. A readonly field is said at its name and a
    /// readonly index signature at the target, as tsc says them (TS2540,
    /// TS2542).
    fn write_member(&mut self, object: Ty, name: &str, span: Span, whole: Span) -> bool {
        // It has no member to be readonly, which `member_of_never` says.
        if self.arena.is_never(object) {
            return false;
        }
        let mut at = None;
        for part in self.arena.members(object) {
            match self.write_of(part, name) {
                Some(Write::Fixed) => at = Some(span),
                // A name `Object` has is written there after a dot.
                Some(Write::FixedKeys) if self.arena.object_given(name).is_none() => {
                    at = at.or(Some(whole));
                }
                _ => {}
            }
        }
        let Some(at) = at else { return false };
        let fix = self.readonly_fix(object);
        self.report(Code::TsReadonly, format!("`{name}` is readonly: {fix}"), at);
        true
    }

    /// What to do where a readonly member of `object` is written: one a
    /// script declared is given in a new object, and one of the language's
    /// (a `Map`'s `size`, a string's `length`) or of a QML object is not
    /// given at all.
    fn readonly_fix(&self, object: Ty) -> &'static str {
        let own = |part: Ty| {
            matches!(
                self.arena.kind(part),
                Kind::String
                    | Kind::Str(_)
                    | Kind::Template(_)
                    | Kind::Symbol
                    | Kind::Function(_)
                    | Kind::Method(..)
                    | Kind::Array { .. }
                    | Kind::Tuple(_)
                    | Kind::Map { .. }
                    | Kind::Web(_)
                    | Kind::Global(Global::Math | Global::Number)
                    | Kind::Object(_)
                    | Kind::Type(_)
                    | Kind::EnumNs { .. }
                    | Kind::Namespace(_)
                    | Kind::Module(_)
            )
        };
        match self.arena.members(object).into_iter().any(own) {
            true => "a script reads it and never writes it",
            false => "build a new object with the value it should have",
        }
    }

    /// What a write to the member `name` of `part` meets: None where `part`
    /// has none that is written. An intersection's is readonly where that
    /// of each of its types is.
    fn write_of(&mut self, part: Ty, name: &str) -> Option<Write> {
        // A type, an enum and its keys, and what a module exports are names
        // a file is given, which none but where they are declared changes.
        let of_type = name.starts_with(|c: char| c.is_ascii_uppercase());
        let own = match *self.arena.kind(part) {
            Kind::Object(o) => self.object_member(o, name),
            Kind::Type(o) if !of_type => self.type_property(o, name),
            Kind::Type(_) | Kind::EnumNs { .. } | Kind::Namespace(_) | Kind::Module(_) => {
                return self.own_of(part, name).map(|_| Write::Fixed);
            }
            _ => None,
        };
        if let Some(own) = own {
            return Some(match own.readonly {
                true => Write::Fixed,
                false => Write::Open,
            });
        }
        let kind = self.arena.kind(part);
        if kind.shape().is_some() {
            return match self.arena.field(part, name, false) {
                Some(field) if field.readonly => Some(Write::Fixed),
                Some(_) => Some(Write::Open),
                // What every object has is that member, and no index's.
                None if self.arena.object_given(name).is_some() => Some(Write::Open),
                None => kind.index_readonly(name).map(|readonly| match readonly {
                    true => Write::FixedKeys,
                    false => Write::Open,
                }),
            };
        }
        let fixed = match kind {
            Kind::Meet(parts) => {
                let joint = self.arena.object_part(part);
                let others: Vec<Ty> = parts
                    .iter()
                    .copied()
                    .filter(|of| self.arena.object_part(*of).is_none())
                    .collect();
                return others
                    .into_iter()
                    .chain(joint)
                    .filter_map(|of| self.write_of(of, name))
                    .min();
            }
            Kind::Param { constraint, .. } => {
                let parts = self.arena.members(*constraint);
                return parts
                    .into_iter()
                    .filter_map(|of| self.write_of(of, name))
                    .max();
            }
            Kind::NoInfer(param) => {
                let param = *param;
                return self.write_of(param, name);
            }
            Kind::Function(_) | Kind::Method(..) => matches!(name, "length" | "name"),
            Kind::String | Kind::Str(_) | Kind::Template(_) => name == "length",
            Kind::Array { readonly, .. } => *readonly && name == "length",
            Kind::Tuple(tuple) => tuple.readonly && name == "length",
            Kind::Map { .. } => name == "size",
            Kind::Symbol => name == "description",
            Kind::Web(class) => web::readonly(*class, name),
            Kind::Global(global) => builtins::global_constant(*global, name),
            _ => false,
        };
        fixed.then_some(Write::Fixed)
    }

    /// A write by a key of type `index` to an element of `object`, written
    /// at `span`: whether it is a readonly array or a string, which is
    /// reported.
    fn write_index(&mut self, object: Ty, index: Ty, span: Span) -> bool {
        if self.arena.is_never(object) {
            return false;
        }
        // A name writes a member, which is held to the member it is; what
        // else the key may be writes an element.
        let elements: Vec<Ty> = self
            .arena
            .members(index)
            .into_iter()
            .filter(|key| self.key_name(*key).is_none_or(|name| is_number_name(&name)))
            .collect();
        if elements.is_empty() {
            return false;
        }
        let index = self.arena.union(elements);
        let text = self.arena.members(object).into_iter().any(|part| {
            matches!(
                self.arena.kind(self.arena.base(part)),
                Kind::String | Kind::Str(_) | Kind::Template(_)
            )
        });
        if text && self.counts(index) {
            let of = self.text(span);
            self.report(
                Code::TsReadonly,
                format!("`{of}` is a string: build a new string rather than change it"),
                span,
            );
            return true;
        }
        let readonly = self.arena.members(object).into_iter().find(|part| {
            self.arena
                .elem_of(*part)
                .is_some_and(|(_, readonly)| readonly)
        });
        let Some(array) = readonly else {
            return false;
        };
        let (text, word) = (self.text(span), self.word(array));
        self.report(
            Code::TsReadonly,
            format!("`{text}` is {word}: build a new array rather than change it"),
            span,
        );
        true
    }

    /// The value of each index signature a write by a key of type `index`
    /// to `object` goes into, where the key has more than one: tsc writes
    /// such a key as their intersection, of which the place is read as one
    /// term.
    fn index_writes(&self, object: Ty, index: Ty) -> Vec<Ty> {
        let mut values: Vec<Ty> = Vec::new();
        if self.arena.is_never(object) {
            return values;
        }
        for part in self.arena.members(object) {
            let kind = self.arena.kind(part);
            let (Some((fields, ..)), Some(keyed)) = (kind.shape(), kind.keyed()) else {
                continue;
            };
            for key in self.arena.members(index) {
                // A name `Object` has is that member, as where it is read.
                let named = |name: &str| {
                    fields.iter().any(|field| field.named(name))
                        || self.arena.object_given(name).is_some()
                };
                let indexes = match self.arena.kind(key) {
                    Kind::Str(name) if !named(name) => keyed.indexes_of(name),
                    Kind::Num(bits) => {
                        let name = number_key(f64::from_bits(*bits));
                        if named(&name) {
                            continue;
                        }
                        keyed.indexes_of(&name)
                    }
                    Kind::Template(pattern) => keyed.pattern_indexes(pattern),
                    _ => continue,
                };
                if indexes.len() > 1 {
                    for index in indexes {
                        if !values.contains(&index.value) {
                            values.push(index.value);
                        }
                    }
                }
            }
        }
        values
    }

    /// A write to the key of type `index` of `object`, written at `key` in
    /// the target `span`: whether a part of it has the key readonly, which
    /// is reported, a member at the key and an index signature at the
    /// target, as tsc says them (TS2540, TS2542).
    fn write_key(&mut self, object: Ty, index: Ty, key: Span, span: Span) -> bool {
        if self.arena.is_never(object) {
            return false;
        }
        let index = self.known_key(object, index);
        let keys = self.arena.members(index);
        let number = self.arena.is_number(index);
        let parts = self.arena.members(object);
        let member = keys.iter().any(|key| {
            self.key_name(*key).is_some_and(|name| {
                parts
                    .iter()
                    .any(|part| self.write_of(*part, &name) == Some(Write::Fixed))
            })
        });
        let readonly = member
            || parts.into_iter().any(|part| {
                let shaped = self.arena.object_part(part).unwrap_or(part);
                if self.arena.kind(shaped).shape().is_none() {
                    return false;
                }
                keys.iter().any(|key| {
                    if let Some(name) = self.key_name(*key) {
                        return self.write_of(part, &name) == Some(Write::FixedKeys);
                    }
                    let kind = self.arena.kind(shaped);
                    let Some((_, string, number_index)) = kind.shape() else {
                        return false;
                    };
                    // A key reads each index signature that covers it at once
                    // (tsc's `getApplicableIndexInfos`), so it is readonly only
                    // where each of them is.
                    let indexes: Vec<Index> = match self.arena.kind(*key) {
                        Kind::Template(pattern) => kind
                            .keyed()
                            .map(|keyed| keyed.pattern_indexes(pattern))
                            .unwrap_or_default(),
                        Kind::Symbol => kind
                            .keyed()
                            .and_then(|keyed| keyed.symbol)
                            .into_iter()
                            .collect(),
                        _ if number => number_index.or(string).into_iter().collect(),
                        _ => string.into_iter().collect(),
                    };
                    !indexes.is_empty() && indexes.iter().all(|index| index.readonly)
                })
            });
        if readonly {
            let text = self.text(span);
            let fix = self.readonly_fix(object);
            self.report(
                Code::TsReadonly,
                format!("`{text}` is readonly: {fix}"),
                if member { key } else { span },
            );
        }
        readonly
    }

    /// An optional member given `undefined`, written at `span`: said where
    /// the object goes, as tsc says it, when that is known.
    fn optional_exact(&mut self, name: &str, span: Span) {
        let at = self.exact_at.unwrap_or(span);
        self.report(
            Code::TsOptionalExact,
            format!("`{name}` is optional: leave it out rather than set it to undefined"),
            at,
        );
    }

    /// Runs `read` with `at` as where what it reads goes, and then puts
    /// back the place before.
    fn placed<T>(&mut self, at: Option<Span>, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.exact_at, at);
        let read = read(self);
        self.exact_at = before;
        read
    }

    /// What a value of type `given` written to a place of type `declared`
    /// leaves it, for the facts after the assignment.
    fn narrowed(&mut self, declared: Ty, given: Ty) -> Ty {
        let parts = self.arena.members(declared);
        if (parts.len() < 2 && declared != Ty::BOOLEAN) || !self.takes(declared, given) {
            return declared;
        }
        let given = self.arena.members(given);
        let mut kept = Vec::new();
        for part in parts {
            let mut goes = given.iter().filter(|given| self.takes(part, **given));
            let Some(&first) = goes.next() else { continue };
            // `boolean` is `true | false`.
            let one = part == Ty::BOOLEAN
                && matches!(first, Ty::TRUE | Ty::FALSE)
                && goes.all(|given| *given == first);
            kept.push(if one { first } else { part });
        }
        match kept.is_empty() {
            true => declared,
            false => self.arena.union(kept),
        }
    }

    fn place_name(&mut self, id: &IdentifierReference<'a>) -> Option<Place> {
        let name = id.name.as_str();
        if let Some(local) = self.local(name) {
            if local.binding == Binding::Dead || local.binding.is_type() {
                return None;
            }
            return Some(Place {
                name: name.to_string(),
                ty: local.ty,
                word: self.word(local.ty),
                key: Some(self.paths.local(local.id)),
                exact: None,
                resets: false,
                reads: local.ty,
                also: Vec::new(),
            });
        }
        if self.module.is_some() {
            return None;
        }
        let Some(resolution) = self.c.lookup(name, id.span.start) else {
            // What the program puts in the root context is written as
            // `context.d.ts` declares it, as a module's declaration is.
            let (ty, _) = self.context_name(name, id.span.start)?;
            self.context_reads.push(id.span);
            return Some(Place {
                name: name.to_string(),
                ty,
                word: self.word(ty),
                key: self.name_key(name),
                exact: None,
                resets: false,
                reads: ty,
                also: Vec::new(),
            });
        };
        let own = self.scope_member(resolution)?;
        Some(Place {
            name: name.to_string(),
            ty: own.ty,
            word: self.qml_word(&own),
            key: self.name_key(name),
            exact: None,
            resets: own.resets,
            reads: own.ty,
            also: Vec::new(),
        })
    }

    /// The member of a QML object that a bare name found as `resolution`
    /// is, as a script writes it.
    fn scope_member(&mut self, resolution: Resolution<O::Type>) -> Option<super::Own> {
        if resolution.aimed.is_some() || !resolution.roles.is_empty() {
            return None;
        }
        let Some(Target::Property { object, name }) = resolution.target else {
            return None;
        };
        self.instance_member(object, &name)
    }

    fn place_member(&mut self, object: Ty, name: &str, key: Option<Key>) -> Option<Place> {
        // Nothing is wanted of what is written to a `never`.
        if self.arena.is_never(object) {
            return None;
        }
        // A member of a QML object is said in QML's words; of anything
        // else, in TypeScript's.
        if let Kind::Object(o) = *self.arena.kind(object) {
            let own = self.object_member(o, name)?;
            return Some(Place {
                name: name.to_string(),
                ty: own.ty,
                word: self.qml_word(&own),
                key,
                exact: None,
                resets: own.resets,
                reads: own.ty,
                also: Vec::new(),
            });
        }
        let reads = self.member(object, name);
        // A union takes what the member of any of its types does, and is
        // left undefined only where one that lacks it is not declared to
        // hold undefined: `{ a?: number } | { a: number }` as `{ a?: number }`.
        let (mut held, mut optional) = (Vec::new(), false);
        for part in self.write_parts(object) {
            let shaped = self.arena.object_part(part).unwrap_or(part);
            let field = self
                .arena
                .kind(shaped)
                .shape()
                .map(|_| self.arena.field(shaped, name, false).cloned());
            let value = match field {
                Some(Some(field)) => {
                    let exact = self.arena.exact(part, &field);
                    optional |= exact.is_some();
                    Some(exact.unwrap_or(field.ty))
                }
                // What an index signature reads may be missing; what it is
                // given is its value, of every one that covers the key.
                // Not of a name `Object` has, which is that member after a
                // dot.
                Some(None) if self.arena.object_given(name).is_none() => {
                    self.index_read(shaped, name).map(|index| index.value)
                }
                Some(None) | None => None,
            };
            held.push(match value {
                Some(value) => value,
                None => self.member(part, name),
            });
        }
        let (ty, exact) = match (held.is_empty(), optional) {
            (true, _) => (reads, None),
            (false, false) => (self.arena.union(held), None),
            (false, true) => {
                let exact = self.arena.union(held);
                (self.arena.or(exact, Ty::UNDEFINED), Some(exact))
            }
        };
        Some(Place {
            name: name.to_string(),
            ty,
            word: self.word(ty),
            key,
            exact,
            resets: false,
            reads,
            also: Vec::new(),
        })
    }

    /// The types a write to a member of `object` is held to: those of a
    /// union, and of what a type parameter extends.
    fn write_parts(&self, object: Ty) -> Vec<Ty> {
        self.arena
            .members(object)
            .into_iter()
            .flat_map(|part| match *self.arena.kind(part) {
                Kind::Param { constraint, .. } => self.arena.members(constraint),
                _ => vec![part],
            })
            .filter(|part| !matches!(*part, Ty::UNDEFINED | Ty::VOID | Ty::NEVER))
            .collect()
    }

    fn need_number(&mut self, operator: &str, ty: Ty, span: Span) {
        if ty != Ty::ERROR && ty != Ty::NEVER && !self.arena.is_number(ty) {
            let word = self.word(ty);
            self.report(
                Code::TsAssignType,
                format!("`{operator}` needs numbers, and this is {word}"),
                span,
            );
        }
    }

    fn binary(
        &mut self,
        operator: BinaryOperator,
        (left, left_span): (Ty, Span),
        (right, right_span): (Ty, Span),
        span: Span,
    ) -> Ty {
        let op = operator.as_str();
        let lets_by = |ty: Ty| ty == Ty::ERROR || ty == Ty::NEVER;
        match operator {
            BinaryOperator::Equality | BinaryOperator::Inequality => {
                let strict = if operator == BinaryOperator::Equality {
                    "==="
                } else {
                    "!=="
                };
                self.report(
                    Code::TsLooseEquality,
                    format!("`{op}` converts what it compares; write `{strict}`"),
                    span,
                );
                Ty::BOOLEAN
            }
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality => {
                if self.never_equal(left, right) {
                    let display = |ty| self.arena.display(ty, &|o| self.obj_name(o));
                    let (left, right) = (display(left), display(right));
                    self.report(
                        Code::TsAssignType,
                        format!("`{op}` compares `{left}` with `{right}`, which it never is"),
                        span,
                    );
                }
                Ty::BOOLEAN
            }
            BinaryOperator::In | BinaryOperator::Instanceof => Ty::BOOLEAN,
            BinaryOperator::LessThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterEqualThan => {
                let arena = &self.arena;
                let number = |ty: Ty| lets_by(ty) || arena.is_number(ty);
                let string = |ty: Ty| lets_by(ty) || arena.is_string(ty);
                let fits = (number(left) && number(right)) || (string(left) && string(right));
                if !fits {
                    let (bad, bad_span) = if number(left) || string(left) {
                        (right, right_span)
                    } else {
                        (left, left_span)
                    };
                    let word = self.word(bad);
                    self.report(
                        Code::TsAssignType,
                        format!("`{op}` compares numbers or strings, and this is {word}"),
                        bad_span,
                    );
                }
                Ty::BOOLEAN
            }
            BinaryOperator::Addition => {
                let arena = &self.arena;
                let (ln, rn) = (arena.is_number(left), arena.is_number(right));
                let (ls, rs) = (arena.is_string(left), arena.is_string(right));
                let (lp, rp) = (
                    lets_by(left) || arena.is_primitive(left),
                    lets_by(right) || arena.is_primitive(right),
                );
                if ln && rn {
                    Ty::NUMBER
                } else if (ls && rp) || (rs && lp) {
                    Ty::STRING
                } else if lets_by(left) || lets_by(right) {
                    if ln || rn { Ty::NUMBER } else { Ty::ERROR }
                } else {
                    let (bad, bad_span) = if !lp || (rp && !ln && !ls) {
                        (left, left_span)
                    } else {
                        (right, right_span)
                    };
                    let word = self.word(bad);
                    self.report(
                        Code::TsAssignType,
                        format!("`+` needs numbers or a string, and this is {word}"),
                        bad_span,
                    );
                    Ty::ERROR
                }
            }
            _ => {
                let arena = &self.arena;
                let fine = |ty: Ty| lets_by(ty) || arena.is_number(ty);
                if !fine(left) {
                    self.need_number(op, left, left_span);
                } else if !fine(right) {
                    self.need_number(op, right, right_span);
                }
                Ty::NUMBER
            }
        }
    }

    /// The right of `key in value`: TypeScript looks only into what is
    /// known to be an object.
    fn in_object(&mut self, value: Ty, span: Span) {
        let objects = self.arena.parts(value).iter().all(|part| {
            matches!(
                self.arena.kind(*part),
                Kind::Error
                    | Kind::Never
                    | Kind::NonPrimitive
                    | Kind::Object(_)
                    | Kind::Record(_)
                    | Kind::Indexed(_)
                    | Kind::Array { .. }
                    | Kind::Tuple(_)
                    | Kind::Map { .. }
                    | Kind::Promise(_)
                    | Kind::Generator { .. }
                    | Kind::Iterator { .. }
                    | Kind::Web(_)
            )
        });
        if objects {
            return;
        }
        let of = self.text(span);
        if value == Ty::UNKNOWN {
            self.untyped(
                of,
                &format!(
                    "it is unknown, and `in` looks into an object: check `typeof {of} === \"object\" && {of} !== null` first"
                ),
                span,
            );
            return;
        }
        if self.arena.parts(value).contains(&Ty::NON_NULLISH) {
            self.untyped(
                of,
                &format!(
                    "it is unknown, and `in` looks into an object: check `typeof {of} === \"object\"` first"
                ),
                span,
            );
            return;
        }
        let word = self.word(value);
        self.report(
            Code::TsAssignType,
            format!("`in` looks into an object, and `{of}` is {word}"),
            span,
        );
    }

    /// What `"name" in value` being `sense` leaves of `value`, as
    /// TypeScript 4.9 narrows it: where a part declares the member, the
    /// parts that may have it; where none does, each part with the member
    /// added as `unknown` (TypeScript's `& Record<"name", unknown>`).
    pub(super) fn narrow_in(&mut self, value: Ty, name: &str, sense: bool) -> Ty {
        let parts = self.arena.members(value);
        let declares = |arena: &super::ty::Arena, part: Ty| -> Option<bool> {
            match arena.kind(part) {
                Kind::Record(fields) => Some(
                    fields
                        .iter()
                        .find(|field| field.named(name))
                        .map_or(!sense, |field| field.optional || sense),
                ),
                _ => None,
            }
        };
        let known = parts.iter().any(|part| {
            matches!(self.arena.kind(*part), Kind::Record(fields)
                if fields.iter().any(|field| field.named(name)))
        });
        if known {
            return self
                .arena
                .filter(value, |arena, part| declares(arena, part).unwrap_or(true));
        }
        if !sense {
            return value;
        }
        let added = Field {
            name: name.into(),
            ty: Ty::UNKNOWN,
            optional: false,
            readonly: false,
            symbol: false,
            numeric: false,
        };
        let widened: Vec<Ty> = parts
            .into_iter()
            .map(|part| match self.arena.kind(part).clone() {
                Kind::NonPrimitive => self
                    .arena
                    .intern(Kind::Record(vec![added.clone()].into_boxed_slice())),
                Kind::Record(fields) => {
                    let mut fields = fields.to_vec();
                    fields.push(added.clone());
                    self.arena.intern(Kind::Record(fields.into_boxed_slice()))
                }
                _ => part,
            })
            .collect();
        self.arena.union(widened)
    }

    /// What `Array.isArray(value)` being `sense` leaves of `value`.
    /// DECISION: of what is unknown, an `unknown[]`, where TypeScript says
    /// `any[]`: the subset has no `any`, so each element is narrowed too.
    pub(super) fn narrow_array(&mut self, value: Ty, sense: bool) -> Ty {
        let is_array = |arena: &super::ty::Arena, part: Ty| arena.elem_of(part).is_some();
        if value == Ty::UNKNOWN {
            return if sense {
                self.arena.array(Ty::UNKNOWN, false)
            } else {
                value
            };
        }
        let unknown_array = self.arena.array(Ty::UNKNOWN, false);
        let parts: Vec<Ty> = self
            .arena
            .members(value)
            .into_iter()
            .filter_map(|part| match self.arena.kind(part) {
                Kind::NonPrimitive | Kind::NonNullish => {
                    Some(if sense { unknown_array } else { part })
                }
                _ if is_array(&self.arena, part) == sense => Some(part),
                _ => None,
            })
            .collect();
        self.arena.union(parts)
    }

    /// What `a && b` gives of `a`, as tsc says it: `""` of a string and `0`
    /// of a number, so that `...(name && { name })` spreads, and nothing of
    /// what it does not know to be falsy, a type parameter's or a template's.
    fn left_by_and(&mut self, ty: Ty) -> Ty {
        let falsy = self.falsy(ty);
        let mut kept = Vec::new();
        for part in self.arena.members(falsy) {
            kept.push(match self.arena.kind(part) {
                Kind::String => self.arena.str(""),
                Kind::Number => self.arena.num(0.0),
                Kind::Param { .. }
                | Kind::NoInfer(_)
                | Kind::Mapped { .. }
                | Kind::Template(_)
                | Kind::Meet(_)
                | Kind::Symbol => Ty::NEVER,
                _ => part,
            });
        }
        self.arena.union(kept)
    }

    /// The parts of `ty` that may be falsy.
    pub(super) fn falsy(&mut self, ty: Ty) -> Ty {
        let parts = self.arena.members(ty);
        let mut kept = Vec::with_capacity(parts.len());
        for part in parts {
            // An intersection is falsy where what is not only members is.
            let base = self.arena.base(part);
            kept.push(match self.arena.kind(base) {
                Kind::Boolean | Kind::Bool(false) if base == part => Ty::FALSE,
                Kind::Bool(true)
                | Kind::Object(_)
                | Kind::Record(_)
                | Kind::Indexed(_)
                | Kind::NonPrimitive
                | Kind::Array { .. }
                | Kind::Tuple(_)
                | Kind::Map { .. }
                | Kind::Promise(_)
                | Kind::Generator { .. }
                | Kind::Iterator { .. }
                | Kind::Web(_)
                | Kind::Function(_)
                | Kind::Method(..) => Ty::NEVER,
                Kind::Num(bits) if f64::from_bits(*bits) != 0.0 => Ty::NEVER,
                Kind::Str(text) if !text.is_empty() => Ty::NEVER,
                _ => part,
            });
        }
        self.arena.union(kept)
    }

    /// What `a || b` gives of `a`: the parts of it that are truthy.
    pub(super) fn truthy(&mut self, ty: Ty) -> Ty {
        let parts = self.arena.members(ty);
        let mut kept = Vec::with_capacity(parts.len());
        for part in parts {
            kept.push(match self.arena.kind(part) {
                Kind::Boolean | Kind::Bool(true) => Ty::TRUE,
                Kind::Bool(false) | Kind::Undefined | Kind::Void | Kind::Null => Ty::NEVER,
                _ => part,
            });
        }
        self.arena.union(kept)
    }

    /// `test`, of type `ty`, is where `what` takes a boolean.
    pub(super) fn need_boolean(&mut self, ty: Ty, test: &Expression<'a>, what: &str) {
        if ty == Ty::ERROR || ty == Ty::NEVER || self.arena.is_boolean(ty) {
            return;
        }
        let subject = match test.without_parentheses() {
            Expression::Identifier(id) => format!("`{}`", id.name),
            Expression::StaticMemberExpression(m) => format!("`{}`", m.property.name),
            _ => "this".to_string(),
        };
        let word = self.word(ty);
        self.report(
            Code::TsConditionBoolean,
            format!("{what} needs a boolean, and {subject} is {word}: compare it"),
            test.span(),
        );
    }

    // Facts.

    /// `Symbol.name`'s name, where `Symbol` is the global.
    pub(super) fn symbol_member(
        &self,
        object: &Expression<'a>,
        property: &ljos_syntax::js::IdentifierName<'a>,
    ) -> Option<&'a str> {
        match object.without_parentheses() {
            Expression::Identifier(id) if id.name == "Symbol" && self.local("Symbol").is_none() => {
                Some(property.name.as_str())
            }
            _ => None,
        }
    }

    fn forbid_symbol(&mut self, name: &str, span: Span) {
        let fix = match SYMBOLS.iter().find(|(symbol, ..)| *symbol == name) {
            Some((_, _, example)) => {
                format!("it is only the key of a method in an object literal, as in `{example}`")
            }
            None => SYMBOL_RULE.to_owned(),
        };
        self.forbidden(&format!("Symbol.{name}"), &fix, span);
    }

    /// Holds `ty`, what `using` (`await using` where `asynchronous`) or a
    /// stack's `use` is given, to be disposable, as the proposal's
    /// `GetDisposeMethod` has it: `undefined` (or `null`), a stack, or an
    /// object whose `[Symbol.dispose]` (or, asynchronously, first
    /// `[Symbol.asyncDispose]`) member is a method that needs no argument.
    pub(super) fn disposable(&mut self, ty: Ty, asynchronous: bool, who: &str, span: Span) {
        let parts = self.arena.members(ty);
        let fits = parts.iter().all(|&part| {
            if part == Ty::UNDEFINED || part == Ty::NULL || part == Ty::ERROR {
                return true;
            }
            match self.arena.kind(part) {
                Kind::Web(Web::DisposableStack) => true,
                Kind::Web(Web::AsyncDisposableStack) => asynchronous,
                Kind::Record(fields) => fields.iter().any(|field| {
                    field.symbol
                        && (&*field.name == DISPOSE
                            || (asynchronous && &*field.name == ASYNC_DISPOSE))
                        && !field.optional
                        && matches!(
                            self.arena.kind(field.ty),
                            Kind::Function(sig) if sig.params.iter().all(|p| p.optional)
                        )
                }),
                _ => false,
            }
        });
        if fits {
            return;
        }
        // A resource disposed of only asynchronously, given to a
        // synchronous `using`, is told to await rather than to grow a
        // method it has the asynchronous form of.
        let only_async = !asynchronous
            && parts.iter().any(|&part| match self.arena.kind(part) {
                Kind::Web(Web::AsyncDisposableStack) => true,
                Kind::Record(fields) => {
                    fields.iter().any(|f| f.symbol && &*f.name == ASYNC_DISPOSE)
                }
                _ => false,
            });
        let word = self.word(ty);
        let message = if only_async {
            format!(
                "{who} disposes of what it is given at once, and this is {word} disposed of asynchronously: write `await using`, or give it a `[Symbol.dispose]()` method"
            )
        } else if asynchronous {
            format!(
                "{who} disposes of what it is given, and this is {word} with no `[Symbol.asyncDispose]()` or `[Symbol.dispose]()` method: give an object with one, or `undefined`"
            )
        } else {
            format!(
                "{who} disposes of what it is given, and this is {word} with no `[Symbol.dispose]()` method: give an object with one, or `undefined`"
            )
        };
        self.report(Code::TsAssignType, message, span);
    }

    /// `stack.use(value)` and `stack.adopt(value, onDispose)`, which give
    /// `value` as they were given it: `use` holds it to be disposable, and
    /// `adopt` calls `onDispose` with it.
    fn stack_hold(&mut self, class: Web, name: &str, call: &CallExpression<'a>) -> Ty {
        let asynchronous = class == Web::AsyncDisposableStack;
        let Some(value) = call.arguments.first().and_then(|a| a.as_expression()) else {
            // No value, or a spread: the method's own signature still says
            // what is missing.
            let Some(sig) = web::method_sig(&mut self.arena, class, name) else {
                return self.loose_args(&call.arguments);
            };
            let f = self.arena.function(sig);
            return self.apply_call(f, call);
        };
        self.quiet += 1;
        let ty = self.expr(value, None);
        self.quiet -= 1;
        let param = |name: &str, ty: Ty| Param {
            name: name.into(),
            ty,
            optional: false,
            written: None,
        };
        let mut params = vec![param("value", ty)];
        if name == "adopt" {
            params.push(param(
                "onDispose",
                web::on_dispose(&mut self.arena, class, ty),
            ));
        }
        let f = self.arena.function(Sig {
            generics: Box::new([]),
            params: params.into_boxed_slice(),
            rest: None,
            ret: ty,
            guard: None,
        });
        let ret = self.apply_call(f, call);
        if name == "use" {
            self.disposable(ty, asynchronous, &format!("`{name}`"), value.span());
        }
        ret
    }

    /// The custom matcher of `pattern`'s object, quietly: its
    /// `[Symbol.customMatcher]` method's signature.
    pub(super) fn matcher_of(&mut self, pattern: &Expression<'a>) -> Option<Ty> {
        self.quiet += 1;
        let ty = self.expr(pattern, None);
        self.quiet -= 1;
        let Kind::Record(fields) = self.arena.kind(ty) else {
            return None;
        };
        fields
            .iter()
            .find(|field| field.symbol && &*field.name == MATCHER)
            .map(|field| field.ty)
    }

    /// `$extract(s, p, n, reads)`, of the extractor `p(…)`: the list `p`'s
    /// matcher gives, without the `false` (or `true`) it gives where it does
    /// not match, or `undefined`. A primitive constructor's is its one
    /// value.
    fn extract(&mut self, call: &CallExpression<'a>) -> Ty {
        let [
            subject,
            pattern,
            Argument::NumericLiteral(_),
            Argument::NumericLiteral(_),
        ] = call.arguments.as_slice()
        else {
            self.loose_args(&call.arguments);
            return Ty::ERROR;
        };
        if matches!(subject, Argument::SpreadElement(_))
            || matches!(pattern, Argument::SpreadElement(_))
        {
            self.loose_args(&call.arguments);
            return Ty::ERROR;
        }
        self.expr(subject.to_expression(), None);
        let pattern = pattern.to_expression();
        if let Expression::Identifier(id) = pattern.without_parentheses()
            && self.local(id.name.as_str()).is_none()
        {
            let item = match id.name.as_str() {
                "String" => Some(Ty::STRING),
                "Number" => Some(Ty::NUMBER),
                "Boolean" => Some(Ty::BOOLEAN),
                _ => None,
            };
            if let Some(item) = item {
                let list = self.arena.array(item, true);
                return self.arena.or(list, Ty::UNDEFINED);
            }
        }
        let function = match self.matcher_of(pattern) {
            Some(method) => Some(method),
            None => {
                if let Expression::Identifier(id) = pattern.without_parentheses() {
                    self.pattern_name = Some(id.span);
                }
                let ty = self.expr(pattern, None);
                self.pattern_name = None;
                if ty == Ty::ERROR {
                    return Ty::ERROR;
                }
                Some(ty)
            }
        };
        let ret = function.and_then(|ty| match self.arena.kind(ty) {
            Kind::Function(sig) => Some(sig.ret),
            _ => None,
        });
        let Some(ret) = ret else {
            let written = self.as_written(pattern.span());
            self.report(
                Code::TsAssignType,
                format!(
                    "`{written}` has no custom matcher to take apart what it matches: give it a `[Symbol.customMatcher]` method, or write a function"
                ),
                pattern.span(),
            );
            return Ty::ERROR;
        };
        let list = self.arena.filter(ret, |arena, part| {
            !matches!(arena.kind(part), Kind::Boolean | Kind::Bool(_))
        });
        // A matcher that gives only `true` or `false` has no list: `true`
        // would be a `TypeError` where the extractor runs.
        if list == Ty::NEVER {
            let written = self.as_written(pattern.span());
            self.report(
                Code::TsAssignType,
                format!(
                    "`{written}` gives `true` or `false`, not a list to take apart: name it without `(…)`, or give a list where it matches"
                ),
                pattern.span(),
            );
            return Ty::ERROR;
        }
        // A primitive is no list either, even a string, which is iterable:
        // the extractor reads only an object's iterator.
        let primitive = self.arena.filter(list, |arena, part| {
            matches!(
                arena.kind(part),
                Kind::Number
                    | Kind::String
                    | Kind::Color
                    | Kind::Num(_)
                    | Kind::Str(_)
                    | Kind::Template(_)
                    | Kind::Symbol
                    | Kind::Null
                    | Kind::Undefined
                    | Kind::Void
            )
        });
        if primitive != Ty::NEVER {
            let written = self.as_written(pattern.span());
            let word = self.word(primitive);
            self.report(
                Code::TsAssignType,
                format!(
                    "`{written}` gives {word} where it matches, not a list to take apart: give an array or another iterable object"
                ),
                pattern.span(),
            );
            return Ty::ERROR;
        }
        self.arena.or(list, Ty::UNDEFINED)
    }

    /// What a destructuring assignment writes, `[size] = …` or
    /// `({ held: o.held } = …)`: each name and member is held to what a plain
    /// assignment to it is, given its part of a value of type `given`.
    /// `value` is that value as written, where it is, and `source` where it
    /// comes from.
    pub(super) fn pattern_writes(
        &mut self,
        target: &AssignmentTarget<'a>,
        given: Ty,
        value: Option<&Expression<'a>>,
        source: &Source<'_, 'a>,
    ) {
        let mut written = Vec::new();
        self.pattern_walk(target, given, (value, 0), source, &mut written);
        // As TypeScript has it, what a target is after the pattern is not
        // yet known within it.
        for (key, now) in written {
            self.assign(key, Some(now));
        }
    }

    /// What the head of a loop writes, given each of the values of type
    /// `elem` it goes over, of which `items` are written in place.
    pub(super) fn each_target(
        &mut self,
        target: &AssignmentTarget<'a>,
        elem: Ty,
        items: &[&Expression<'a>],
        source: &Source<'_, 'a>,
    ) {
        let before = self.reported();
        self.pattern_writes(target, elem, None, source);
        // Each item written in place is held to the keys its target has;
        // what the target is after is said by all of them.
        for &item in items {
            if self.reported() != before {
                break;
            }
            self.unwritten(|checker| {
                checker.pattern_walk(target, elem, (Some(item), 0), source, &mut Vec::new());
            });
        }
    }

    /// `pattern_writes` for `target` or a pattern in it. What each place
    /// written then holds goes into `written`. The value is that of the
    /// elements of `value` from `from` on, where `target` is a rest's.
    fn pattern_walk(
        &mut self,
        target: &AssignmentTarget<'a>,
        given: Ty,
        (value, from): (Option<&Expression<'a>>, usize),
        source: &Source<'_, 'a>,
        written: &mut Vec<(Key, Ty)>,
    ) {
        match target {
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                self.no_iterator("`[…]`", given, false, array.span);
                for (at, element) in array.elements.iter().enumerate() {
                    let Some(element) = element.as_assignment_target_maybe_default() else {
                        continue;
                    };
                    let defaulted = matches!(
                        element,
                        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(_)
                    );
                    let part = self.element_at(given, at, element.span(), defaulted);
                    let value = value.and_then(|value| written_element(value, from + at));
                    self.pattern_part(element, part, value, &source.element(Some(at)), written);
                }
                if let Some(rest) = &array.rest {
                    let left = self.rest_from(given, array.elements.len(), false);
                    // The array of what is left is new, so it goes where an
                    // array written in place does.
                    let want = self.pattern_want(&rest.target);
                    let left = match self.takes_as(want, left, false) {
                        true => want,
                        false => left,
                    };
                    let source = source.rest();
                    let start = from + array.elements.len();
                    if is_pattern(&rest.target) {
                        self.pattern_walk(&rest.target, left, (value, start), &source, written);
                        return;
                    }
                    let before = self.reported();
                    self.pattern_walk(&rest.target, left, (None, 0), &source, written);
                    if let Some(value) = value
                        && let Some((elem, _)) = self.arena.elem_of(want)
                    {
                        let name = self.text(rest.target.span()).to_owned();
                        for (at, item) in written_rest(value, start) {
                            if self.reported() != before {
                                break;
                            }
                            let said = Said::Named(format!("{name}[{}]", at - start));
                            self.excess(item, elem, Ty::ERROR, &said);
                        }
                    }
                }
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                if object.properties.is_empty() && object.rest.is_none() {
                    self.takes_no_name(given, object.span);
                }
                let mut names = Vec::with_capacity(object.properties.len());
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(it) => {
                            let id = &it.binding;
                            let name = id.name.as_str();
                            let taken = Taken::Name(name.to_string());
                            let part =
                                self.part_of(given, &taken, id.span, it.init.is_some(), source);
                            names.push(taken);
                            let value = value.and_then(|value| written_member(value, name));
                            let place = self.name_target(id);
                            self.pattern_place(
                                (place, id.span),
                                it.init.as_ref(),
                                Part::whole(part),
                                value,
                                written,
                            );
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(it) => {
                            let taken = self.taken(&it.name);
                            let defaults = matches!(
                                it.binding,
                                AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(_)
                            );
                            let part = Part {
                                ty: self.part_of(given, &taken, it.name.span(), defaults, source),
                                lacks: false,
                            };
                            let from = source.member(taken.name());
                            let value = taken.name().and_then(|name| {
                                value.and_then(|value| written_member(value, name))
                            });
                            self.pattern_part(&it.binding, part, value, &from, written);
                            names.push(taken);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    let left = self.rest_of(given, &names, rest.target.span());
                    self.pattern_walk(&rest.target, left, (None, 0), &source.rest(), written);
                }
            }
            target => {
                let place = self.leaf_target(target);
                let part = Part::whole(given);
                self.pattern_place((place, target.span()), None, part, value, written);
            }
        }
    }

    /// The place `target`, a name or a member in a pattern, writes.
    fn leaf_target(&mut self, target: &AssignmentTarget<'a>) -> Option<Place> {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            return self.name_target(id);
        }
        self.member_target(target.as_member_expression()?, Writing::Taken)
    }

    /// `pattern_walk` for a part of a pattern, which may have a default.
    fn pattern_part(
        &mut self,
        target: &AssignmentTargetMaybeDefault<'a>,
        part: Part,
        value: Option<&Expression<'a>>,
        source: &Source<'_, 'a>,
        written: &mut Vec<(Key, Ty)>,
    ) {
        let given = part.ty;
        let AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(it) = target else {
            let Some(target) = target.as_assignment_target() else {
                return;
            };
            if is_pattern(target) {
                self.pattern_walk(target, given, (value, 0), source, written);
            } else {
                let place = self.leaf_target(target);
                self.pattern_place((place, target.span()), None, part, value, written);
            }
            return;
        };
        if !is_pattern(&it.binding) {
            // What is written to is found before the default runs.
            let place = self.leaf_target(&it.binding);
            let at = it.binding.span();
            self.pattern_place((place, at), Some(&it.init), part, value, written);
            return;
        }
        // A pattern takes from what the default gives.
        let want = self.pattern_want(&it.binding);
        let default = self.default_value(&it.init, given, Some(want));
        if given == Ty::UNDEFINED {
            let from = Source::of(&it.init);
            self.pattern_walk(&it.binding, default, (Some(&it.init), 0), &from, written);
            return;
        }
        let held = if matches!(given, Ty::ERROR | Ty::UNKNOWN) {
            // Nothing says it is not the default's.
            default
        } else if part.lacks || self.arena.has_undefined(given) {
            let held = self.arena.without_undefined(given);
            self.arena.or(held, default)
        } else {
            given
        };
        let from = source.clone().or(&it.init);
        self.pattern_walk(&it.binding, held, (value, 0), &from, written);
    }

    /// Holds `place`, which a pattern writes at `at`, to what it is given:
    /// `part`, written as `value` where it is, or what the
    /// default `init` gives where that part is undefined.
    fn pattern_place(
        &mut self,
        (place, at): (Option<Place>, Span),
        init: Option<&Expression<'a>>,
        part: Part,
        value: Option<&Expression<'a>>,
        written: &mut Vec<(Key, Ty)>,
    ) {
        let given = part.ty;
        let want = place.as_ref().map(|place| place.exact.unwrap_or(place.ty));
        let default = init.map(|init| (init, self.default_value(init, given, want)));
        let (Some(place), Some(want)) = (place, want) else {
            return;
        };
        let mut holds = given;
        if let Some((init, default)) = default {
            let before = self.reported();
            if self.left_undefined(&place, default, at) {
                return;
            }
            self.write_place(&place, default, Some(init), false, at);
            holds = default;
            let given = self.arena.without_undefined(given);
            if given != Ty::NEVER {
                // One mismatch is said of a target.
                if self.reported() == before {
                    self.write_place(&place, given, value, false, at);
                }
                holds = self.arena.or(given, default);
            }
        } else {
            if self.left_undefined(&place, given, at) {
                return;
            }
            self.write_place(&place, given, value, false, at);
            // A literal's element is read as what its target takes; on its
            // own it says which part of that it is.
            if given == want
                && matches!(self.arena.kind(want), Kind::Union(_))
                && let Some(value) = value
            {
                let own = self.read_quietly(value, want);
                if self.takes(want, own) {
                    holds = own;
                }
            }
            // An array that ends before here gives `undefined`. No target is
            // refused for it, but one that may hold it is read as if it did.
            if part.lacks && given != Ty::ERROR {
                holds = self.arena.or(holds, Ty::UNDEFINED);
            }
        }
        written.extend(self.written_fact(&place, holds));
    }

    /// What the pattern `target` takes, for the value given to it to be read
    /// by: an array written in place is a tuple to an array's pattern, as
    /// TypeScript has it, of what each target takes.
    fn pattern_want(&mut self, target: &AssignmentTarget<'a>) -> Ty {
        // The targets are read again, and told of, as they are written.
        self.quiet += 1;
        let want = self.unwritten(|checker| checker.target_want(target));
        self.quiet -= 1;
        want
    }

    /// What `walk` gives, over what is walked for real beside it: what it
    /// noted as read and written is forgotten.
    fn unwritten<T>(&mut self, walk: impl FnOnce(&mut Self) -> T) -> T {
        let facts = self.facts.len();
        let assigned = self.assigned.len();
        let reads = self.context_reads.len();
        let locals = self.written_locals.len();
        let given = walk(self);
        self.facts.truncate(facts);
        self.assigned.truncate(assigned);
        self.context_reads.truncate(reads);
        self.written_locals.truncate(locals);
        given
    }

    /// `pattern_want`, read as its own walk reads: the error, which takes
    /// anything, where nothing says what a target takes.
    fn target_want(&mut self, target: &AssignmentTarget<'a>) -> Ty {
        match target {
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                let mut elems = Vec::with_capacity(array.elements.len() + 1);
                for element in &array.elements {
                    let element = element.as_assignment_target_maybe_default();
                    let place = match element {
                        Some(AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(_)) => {
                            Slot::Optional
                        }
                        _ => Slot::Required,
                    };
                    let ty = match element {
                        Some(element) => self.part_want(element),
                        None => Ty::ERROR,
                    };
                    elems.push(Elem { ty, place });
                }
                if let Some(rest) = &array.rest {
                    let all = self.target_want(&rest.target);
                    match self.arena.kind(all) {
                        // `[a, ...[b, c]]` takes what `[a, b, c]` does.
                        Kind::Tuple(tuple) if is_pattern(&rest.target) => {
                            elems.extend(tuple.elems.iter().cloned());
                        }
                        _ => {
                            let elem = self.arena.elem_of(all);
                            elems.push(Elem {
                                ty: elem.map_or(Ty::ERROR, |(elem, _)| elem),
                                place: Slot::Rest,
                            });
                        }
                    }
                }
                self.arena.tuple(elems, false)
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                let mut fields: Vec<Field> = Vec::with_capacity(object.properties.len());
                for property in &object.properties {
                    let (name, ty) = match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(it) => {
                            let ty = self
                                .name_target(&it.binding)
                                .map_or(Ty::ERROR, |place| place.exact.unwrap_or(place.ty));
                            (it.binding.name.to_string(), ty)
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(it) => {
                            let Some(name) = key_name(&it.name) else {
                                continue;
                            };
                            (name.into_owned(), self.part_want(&it.binding))
                        }
                    };
                    // A member taken twice goes into two targets, and
                    // neither says alone what it is read as.
                    if fields.iter().any(|field| *field.name == *name) {
                        fields.retain(|field| *field.name != *name);
                        continue;
                    }
                    if ty != Ty::ERROR {
                        fields.push(Field {
                            name: name.into(),
                            ty,
                            optional: false,
                            readonly: false,
                            symbol: false,
                            numeric: false,
                        });
                    }
                }
                self.arena.intern(Kind::Record(fields.into_boxed_slice()))
            }
            target => self
                .leaf_target(target)
                .map_or(Ty::ERROR, |place| place.exact.unwrap_or(place.ty)),
        }
    }

    /// `target_want` for a part of a pattern, which may have a default.
    fn part_want(&mut self, part: &AssignmentTargetMaybeDefault<'a>) -> Ty {
        let target = match part {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(it) => Some(&it.binding),
            part => part.as_assignment_target(),
        };
        target.map_or(Ty::ERROR, |target| self.target_want(target))
    }

    /// What an array's pattern takes at `at` from a value of type `ty`, into
    /// the element written at `span`. One past the end of a tuple is
    /// reported, but where a default stands in for it (`defaulted`).
    fn element_at(&mut self, ty: Ty, at: usize, span: Span, defaulted: bool) -> Part {
        let parts = self.arena.members(ty);
        let mut held = Vec::with_capacity(parts.len());
        let mut lacks = false;
        for &part in &parts {
            match self.arena.kind(part) {
                Kind::Tuple(tuple) => match tuple.at(at) {
                    Some((tys, may_lack)) => {
                        held.extend(tys);
                        if may_lack {
                            held.push(Ty::UNDEFINED);
                            lacks = true;
                        }
                    }
                    // tsc's TS2493: what it takes is `undefined`.
                    None => {
                        if parts.len() == 1 && !defaulted {
                            let shown = self.arena.display(ty, &|o| self.obj_name(o));
                            let text = self.text(span).to_owned();
                            self.past_end(&text, &shown, &at.to_string(), span);
                        }
                        held.push(Ty::UNDEFINED);
                        lacks = true;
                    }
                },
                // DECISION: an array may end before any place, and what is
                // taken from one is not said to be undefined for it, as the
                // element a loop goes over is not.
                Kind::String | Kind::Str(_) | Kind::Template(_) => {
                    held.push(Ty::STRING);
                    lacks = true;
                }
                _ if self.arena.is_never(part) => held.push(Ty::ERROR),
                _ => {
                    let elem = self.arena.elem_of(part);
                    held.push(elem.map_or(Ty::ERROR, |(elem, _)| elem));
                    lacks = true;
                }
            }
        }
        Part {
            ty: self.arena.union(held),
            lacks,
        }
    }

    /// What an array's pattern leaves of a value of type `ty` for its rest,
    /// past `from` elements: an array of its own, `readonly` where it is one
    /// of no known length.
    fn rest_from(&mut self, ty: Ty, from: usize, readonly: bool) -> Ty {
        if self.arena.is_never(ty) {
            return Ty::ERROR;
        }
        let Kind::Tuple(tuple) = self.arena.kind(ty) else {
            let mut elems = Vec::new();
            for part in self.arena.members(ty) {
                elems.push(match self.arena.kind(part) {
                    Kind::String | Kind::Str(_) | Kind::Template(_) => Ty::STRING,
                    _ => self.arena.elem_of(part).map_or(Ty::ERROR, |(elem, _)| elem),
                });
            }
            let elem = self.arena.union(elems);
            return self.arena.array(elem, readonly);
        };
        let tuple = tuple.clone();
        let before_rest = tuple
            .elems
            .iter()
            .take(from)
            .all(|elem| elem.place != Slot::Rest);
        // What is left after the elements named: the places past them, or
        // any of the rest and the places after it, where the names reach
        // past the rest's start.
        match (before_rest, tuple.at(from)) {
            (true, _) => {
                let elems = tuple.elems.iter().skip(from).copied().collect();
                self.arena.tuple(elems, false)
            }
            (false, Some((held, _))) => {
                let held = self.arena.union(held);
                self.arena.array(held, false)
            }
            (false, None) => self.arena.array(tuple.elem, false),
        }
    }

    /// A default of a pattern or a parameter, which runs only where the
    /// value it stands in for, of type `given`, is `undefined`: after it, a
    /// name it assigns is what it was before or what the default gave it.
    /// What the default gives, where `want` is wanted. A `void` may hold a
    /// value (a `() => void` may return one), so only `undefined` is sure
    /// to run it.
    pub(super) fn default_value(
        &mut self,
        init: &Expression<'a>,
        given: Ty,
        want: Option<Ty>,
    ) -> Ty {
        if given == Ty::UNDEFINED {
            return self.expr(init, want);
        }
        let mark = self.facts.len();
        let ty = self.expr(init, want);
        let ran = self.facts.split_off(mark);
        self.meet_branches(mark, vec![ran, Vec::new()]);
        ty
    }

    /// `default_value`, held to the type written for the `place` it is
    /// the default of, or that a parameter is wanted to have: refused at
    /// the place's name where it does not go there, as TypeScript has it.
    /// `want` is what it is read as. Gives what the place holds after: what
    /// is `given`, which is `undefined` only where the default may be.
    fn held_default(
        &mut self,
        init: &Expression<'a>,
        given: Ty,
        want: Ty,
        place: &BindingPattern<'a>,
    ) -> Ty {
        let at = place.span();
        let gives = self.placed(Some(at), |this| this.default_value(init, given, Some(want)));
        let holds = if self.arena.has_undefined(gives) {
            given
        } else {
            self.arena.without_undefined(given)
        };
        self.initialized(init, holds, gives, place, at);
        holds
    }

    /// Holds `init`, read as `given`, to `written`, the type of the place
    /// it is the first value of: refused at `at`, or where in a literal it
    /// does not fit.
    fn initialized(
        &mut self,
        init: &Expression<'a>,
        written: Ty,
        given: Ty,
        place: &BindingPattern<'a>,
        at: Span,
    ) {
        let name = match place {
            BindingPattern::BindingIdentifier(id) => id.name.to_string(),
            // A pattern has no name: what is written says which it is.
            _ => self.text(place.span()).to_string(),
        };
        let said = Said::Named(name.clone());
        if !self.excess(init, written, given, &said) && !self.elaborate(init, written, given, &said)
        {
            let word = self.word(written);
            self.check_assign_at(&name, written, &word, given, init.span(), at);
        }
    }

    /// `name = …` or `name++`, where `name` is a constant, which
    /// JavaScript refuses with a `TypeError` where it runs, or names a
    /// QML object or a member of one that is readonly. Whether it is one,
    /// reported.
    fn constant_write(&mut self, id: &IdentifierReference<'a>) -> bool {
        if self.desugared(id.span.start) {
            return false;
        }
        let name = id.name.as_str();
        let message = match self.local(name).map(|local| local.binding) {
            Some(Binding::Const) => format!(
                "`{name}` is a constant, and keeps the value it is declared with: declare it with `let` to assign it"
            ),
            Some(Binding::Import) => format!(
                "`{name}` is imported, and only the module that exports it changes it: declare a `let` with its value to change it here"
            ),
            Some(Binding::Using) => format!(
                "`{name}` is declared with `using`, which disposes of the value it is given when its block ends: it is not assigned; declare another name"
            ),
            Some(_) => {
                if !self.refines.is_empty()
                    && let Some(local) = self.local(name)
                {
                    self.written_locals.push(local.id);
                }
                return false;
            }
            None => match self.context_write(id) {
                Some("const") => format!(
                    "`{name}` is a constant of the root context, and keeps the value the program gives it: declare it with `let` in context.d.ts to assign it"
                ),
                Some("function") => format!(
                    "`{name}` is a function of the root context, which a script calls and does not assign: declare it with `let` in context.d.ts to assign it"
                ),
                Some(_) => return false,
                None => match self.scope_write(id) {
                    Some(message) => message,
                    None => return false,
                },
            },
        };
        self.report(Code::TsReadonly, message, id.span);
        true
    }

    /// What is said of a write to `id`, a name of the file's QML scope that
    /// is not written: an object's id, or a readonly member.
    fn scope_write(&mut self, id: &IdentifierReference<'a>) -> Option<String> {
        if self.module.is_some() {
            return None;
        }
        let name = id.name.as_str();
        let resolution = self.c.lookup(name, id.span.start)?;
        if let Some(Target::Id(_)) = resolution.target
            && resolution.aimed.is_none()
            && resolution.roles.is_empty()
        {
            return Some(format!(
                "`{name}` is the id of an object, and always names it: declare a property to hold another"
            ));
        }
        self.scope_member(resolution)?
            .readonly
            .then(|| format!("`{name}` is readonly: a script reads it and never writes it"))
    }

    /// The word `context.d.ts` declares the root context's `id` with, where
    /// a script writes `id` and it is that. It is then in sight, as a read of
    /// it is: a destructuring assignment writes it and reads it nowhere.
    fn context_write(&mut self, id: &IdentifierReference<'a>) -> Option<&'static str> {
        let (_, word) = self.context_name(id.name.as_str(), id.span.start)?;
        self.context_reads.push(id.span);
        Some(word)
    }

    /// What the root context has as `name`, where a script's `name` is
    /// nothing nearer (a global, the page's, or anything of QML's scope):
    /// its type, and the word `context.d.ts` declares it with.
    fn context_name(&mut self, name: &str, at: u32) -> Option<(Ty, &'static str)> {
        if self.module.is_some()
            || builtins::global(name).is_some()
            || super::web::global(name).is_some()
            || self.c.lookup(name, at).is_some()
        {
            return None;
        }
        let ty = self.context_value(name)?;
        Some((ty, self.context_word(name)?))
    }

    /// Whether `call` is the desugar's call of `name`: `$is`, `$extract` or
    /// `$nomatch`.
    pub(super) fn is_sugar(&self, call: &CallExpression<'a>, name: &str) -> bool {
        matches!(&call.callee, Expression::Identifier(id)
            if id.name == name && self.desugared(id.span.start))
    }

    /// A type guard `pattern` is: `when isRow:`.
    pub(super) fn guard_of_callee(&mut self, pattern: &Expression<'a>) -> Option<(Guard, ())> {
        self.quiet += 1;
        let ty = self.expr(pattern, None);
        self.quiet -= 1;
        let Kind::Function(sig) = self.arena.kind(ty) else {
            return None;
        };
        sig.guard
            .filter(|guard| guard.param == 0)
            .map(|guard| (guard, ()))
    }

    /// `$is(s, p)`, which the desugar writes for a pattern that is a name
    /// or a path: `when Gauge.Access.Granted:`, `when isRow:`.
    fn is_test(&mut self, call: &CallExpression<'a>) -> Ty {
        for (n, argument) in call.arguments.iter().enumerate() {
            let Argument::SpreadElement(_) = argument else {
                let e = argument.to_expression();
                if n == 1
                    && let Expression::Identifier(id) = e.without_parentheses()
                {
                    self.pattern_name = Some(id.span);
                }
                self.expr(e, None);
                self.pattern_name = None;
                continue;
            };
        }
        Ty::BOOLEAN
    }

    /// `` `name` `` is not in scope. A pattern that is a name tests the
    /// value against it, which the name was likely meant to bind.
    fn not_in_scope(&mut self, name: &str, span: Span) -> Ty {
        if self.pattern_name == Some(span) {
            self.report(
                Code::TsNoAny,
                format!("`{name}` is not defined; to bind the value, write `let {name}`"),
                span,
            );
            return Ty::ERROR;
        }
        self.untyped(name, "it is not in scope", span)
    }

    /// `$nomatch(s as never)`, where no arm of a `match` matched: what is
    /// left of the subject there is what the arms leave out.
    fn no_match(&mut self, call: &CallExpression<'a>) -> Ty {
        let Some(Argument::TSAsExpression(cast)) = call.arguments.first() else {
            self.loose_args(&call.arguments);
            return Ty::NEVER;
        };
        let subject = &cast.expression;
        let left = self.expr(subject, None);
        let left = self.cases(left);
        if left == Ty::NEVER || left == Ty::ERROR {
            return Ty::NEVER;
        }
        let at = call.callee.span();
        let parts = self.arena.members(left);
        let wide = parts.iter().any(|part| match self.arena.kind(*part) {
            Kind::Str(_) | Kind::Num(_) | Kind::Bool(_) | Kind::Undefined | Kind::Null => false,
            Kind::Key { .. } => false,
            Kind::Record(fields) => !fields.iter().any(|f| self.arena.is_literal(f.ty)),
            _ => true,
        });
        if wide {
            let shown = self.arena.display(left, &|o| self.obj_name(o));
            self.report(
                Code::TsMatchExhaustive,
                format!("`match` on `{shown}` needs a `default:`"),
                at,
            );
            return Ty::NEVER;
        }
        let declared = self.path(subject).map_or(Ty::ERROR, |path| path.base);
        let case = self.case_text(parts[0], declared);
        let written = self.as_written(subject.span());
        self.report(
            Code::TsMatchExhaustive,
            format!(
                "`match` does not cover every case of `{written}`; for example, this case is not handled: `when {case}:`"
            ),
            at,
        );
        Ty::NEVER
    }

    /// How a `match` arm writes the case `part` is: a key of an enum named
    /// by the type the subject is declared as, a record by its literal
    /// fields.
    fn case_text(&self, part: Ty, declared: Ty) -> String {
        match self.arena.kind(part) {
            Kind::Key { object, key } => {
                let name = self.arena.members(declared).into_iter().find_map(|d| {
                    match self.arena.kind(d) {
                        Kind::Enum { object: o, name } if o == object => Some(name.clone()),
                        _ => None,
                    }
                });
                match name {
                    Some(name) => format!("{}.{name}.{key}", self.obj_name(*object)),
                    None => format!("{}.{key}", self.obj_name(*object)),
                }
            }
            Kind::Record(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .filter(|f| self.arena.is_literal(f.ty))
                    .map(|f| {
                        format!(
                            "{}: {}",
                            f.name,
                            self.arena.display(f.ty, &|_| String::new())
                        )
                    })
                    .collect();
                format!("{{ {} }}", fields.join(", "))
            }
            _ => self.arena.display(part, &|o| self.obj_name(o)),
        }
    }

    /// Whether `call` is `Array.isArray(…)`, of the global `Array`.
    pub(super) fn is_array_test(&self, call: &CallExpression<'a>) -> bool {
        matches!(&call.callee, Expression::StaticMemberExpression(m)
            if m.property.name == "isArray"
                && matches!(&m.object, Expression::Identifier(id)
                    if id.name == "Array" && self.local("Array").is_none()))
    }

    /// What `typeof v === "function"` leaves of a value not known to be
    /// one: TypeScript's `Function`, which takes any arguments.
    /// DECISION: what calling it gives is `any` to TypeScript, which the
    /// subset does not let by (ts-no-any): here it is `unknown`, for a
    /// decoder to narrow. (#208 left such a value unknown, and so not
    /// callable at all.)
    pub(super) fn any_function(&mut self) -> Ty {
        self.arena.function(Sig {
            generics: Box::new([]),
            params: Box::new([]),
            rest: Some(Ty::UNKNOWN),
            ret: Ty::UNKNOWN,
            guard: None,
        })
    }

    /// A key of an enum, written as a path: `Gauge.Access.Granted`,
    /// `Gauge.Access["Granted"]`.
    pub(super) fn enum_key(&mut self, e: &Expression<'a>) -> Option<Ty> {
        if !matches!(
            e,
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_)
        ) {
            return None;
        }
        self.quiet += 1;
        let ty = self.expr(e, None);
        self.quiet -= 1;
        matches!(self.arena.kind(ty), Kind::Key { .. }).then_some(ty)
    }

    /// `ty` as the cases it is made of: `boolean` as `true | false`, and
    /// an enum a QML file declares, or a plain enum of a native type
    /// (`MotionPreference`), as its keys.
    ///
    /// DECISION: a flags enum of a native type is one value, as in
    /// `exhaustive`: its keys combine, so no list of them covers it.
    pub(super) fn cases(&mut self, ty: Ty) -> Ty {
        let mut parts = Vec::new();
        for part in self.arena.members(ty) {
            match self.arena.kind(part).clone() {
                Kind::Boolean => {
                    parts.push(self.arena.boolean(true));
                    parts.push(self.arena.boolean(false));
                }
                Kind::Enum { object, name } => match self.declared_keys(object, &name) {
                    Some(keys) => parts.extend(keys.into_iter().map(|key| {
                        self.arena.intern(Kind::Key {
                            object,
                            key: key.into(),
                        })
                    })),
                    None => parts.push(part),
                },
                _ => parts.push(part),
            }
        }
        // Not through `union`, which makes `true | false` `boolean` again.
        match parts.as_slice() {
            [] => Ty::NEVER,
            [one] => *one,
            _ => self.arena.intern(Kind::Union(parts.into_boxed_slice())),
        }
    }

    /// The keys of the enum `name` of the object `o`, where a QML file
    /// declares it or it is a plain enum of a native type.
    fn declared_keys(&self, o: u32, name: &str) -> Option<Vec<String>> {
        let kind = self.kind_of(o)?;
        if let Some(keys) = self.c.types.enum_keys(&kind, name) {
            return Some(keys);
        }
        match &self.objs[o as usize] {
            Obj::Native(ty) => self.c.types.oracle.plain_enum_keys(*ty, name),
            _ => None,
        }
    }

    pub(super) fn literal(&mut self, e: &Expression<'a>) -> Option<Ty> {
        Some(match e.without_parentheses() {
            Expression::BooleanLiteral(b) => self.arena.boolean(b.value),
            Expression::NumericLiteral(n) => self.arena.num(n.value),
            Expression::StringLiteral(s) => self.arena.str(&s.value.exact()),
            _ => return None,
        })
    }

    // Statements.

    /// Walks statements in a scope; whether the end of them is reached.
    pub(super) fn stmts(&mut self, statements: &[Statement<'a>]) -> bool {
        let params = self.params.take();
        let locals = self.locals.len();
        // `let`, `const`, functions and types are the block's before their
        // declarations run. What an `is` declares is bound where the `is`
        // is true.
        let declarations: Vec<_> = statements
            .iter()
            .filter(|statement| {
                !matches!(statement, Statement::VariableDeclaration(d) if self.declared_by_is(d))
            })
            .filter_map(Statement::as_declaration)
            .collect();
        let ahead = bases_first(declarations);
        let mut pending = Vec::new();
        self.bind_values_ahead(&ahead);
        for ahead in &ahead {
            if !is_value(ahead.declaration) && self.bind_ahead_reading(ahead) {
                pending.push(ahead);
            }
        }
        self.is_declared_twice(statements, locals, params);
        let live = self.walk_scope(statements, locals, |checker, statement| {
            let live = checker.statement(statement);
            if matches!(statement, Statement::VariableDeclaration(_)) {
                checker.rebind_ahead(&mut pending, &ahead);
            }
            live
        });
        self.locals.truncate(locals);
        live
    }

    /// What an `is` in `statements` declares, and a name the block
    /// declares itself (bound from `locals`), or a parameter where the
    /// block is a function's or a `catch`'s (bound from `params`), or a
    /// scope between declares: the file would not load, or the `is`'s
    /// assignment would reach the other name.
    pub(super) fn is_declared_twice(
        &mut self,
        statements: &[Statement<'a>],
        locals: usize,
        params: Option<usize>,
    ) {
        // A `let` an `is` declares is the block's, as one written is: a
        // name the block declares itself, or a parameter where the block is
        // a function's or a `catch`'s, would be declared twice, which does
        // not load.
        for statement in statements {
            let Statement::VariableDeclaration(declaration) = statement else {
                continue;
            };
            if declaration.kind != VariableDeclarationKind::Let || !self.declared_by_is(declaration)
            {
                continue;
            }
            for declarator in &declaration.declarations {
                let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                    continue;
                };
                let name = id.name.as_str();
                let own = self.locals[locals..]
                    .iter()
                    .any(|local| local.name == name && !local.binding.is_type());
                let param = params.is_some_and(|from| {
                    self.locals[from..locals]
                        .iter()
                        .any(|local| local.name == name && local.binding == Binding::Param)
                });
                if own || param {
                    let what = if param {
                        "a parameter"
                    } else {
                        "a name of this block"
                    };
                    self.report(
                        Code::TsIsBinding,
                        format!(
                            "`{name}` is {what} already, and an `is` declares what it binds in the block around it: bind another name"
                        ),
                        id.span,
                    );
                }
            }
        }
        self.shadowed_is(statements);
    }

    /// An `is` whose name a scope between it and where what it binds is
    /// declared declares too (a `switch`'s clauses, a `for` head, a
    /// `catch` parameter, a function's parameters, a `match` arm): the
    /// assignment would reach that name instead, in its dead zone where
    /// its declaration has not run, or a parameter or a `const`.
    fn shadowed_is(&mut self, statements: &[Statement<'a>]) {
        let mut declared: Vec<(&'a str, VariableDeclarationKind)> = Vec::new();
        for statement in statements {
            if let Statement::VariableDeclaration(declaration) = statement
                && self.declared_by_is(declaration)
            {
                for declarator in &declaration.declarations {
                    if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                        declared.push((id.name.as_str(), declaration.kind));
                    }
                }
            }
        }
        if declared.is_empty() {
            return;
        }
        let found = {
            let written = |at| self.desugared(at);
            let mut shadows = Shadows::new(&written);
            for statement in statements {
                shadows.visit_statement(statement);
            }
            shadows.found
        };
        for shadow in found {
            let Some(&(_, kind)) = declared.iter().find(|(name, _)| *name == shadow.name) else {
                continue;
            };
            // DECISION: a `var` in the clauses or the head is the
            // function's, so it reaches past the `let` before them and the
            // file would not load, as with a `var` beside; with what an
            // `is … var` binds it is one variable.
            if (shadow.var && kind == VariableDeclarationKind::Var)
                || !shadow.written.iter().all(|&at| self.desugared(at))
            {
                continue;
            }
            let name = shadow.name;
            let message = match shadow.between {
                Between::Switch => format!(
                    "`{name}` is a name of this `switch`'s clauses already, and an `is` in them declares what it binds before the `switch`: bind another name"
                ),
                Between::For => format!(
                    "`{name}` is a name this `for` declares already, and an `is` in it declares what it binds before the `for`: bind another name"
                ),
                Between::Catch => format!(
                    "`{name}` is a name this `catch` declares already, and an `is` in its parameter declares what it binds before the `try`: bind another name"
                ),
                Between::Params => format!(
                    "`{name}` is a name this function's head declares already, and an `is` outside its block declares what it binds before the function: bind another name"
                ),
                Between::Arm => format!(
                    "`{name}` is a name this `match` arm binds already, and an `is` in the arm declares what it binds before the `match`: bind another name"
                ),
            };
            self.report(Code::TsIsBinding, message, shadow.span);
        }
    }

    /// Walks `statements`, a scope's whose names are bound from the local
    /// `from` on, in order: each function declared there with no return
    /// type written is read before the first statement that names it, and
    /// after those it names in turn (`read_first`), so that its call gives
    /// what its body returns and the parameter it narrows, as TypeScript
    /// reads a function wherever it is called. `walk` walks one statement:
    /// whether what follows it is reached.
    ///
    /// DECISION: what a statement names is any name it reads bare, which
    /// a name it declares inside may shadow: such a function is read
    /// sooner than it need be, which changes nothing it gives.
    pub(super) fn walk_scope(
        &mut self,
        statements: &[Statement<'a>],
        from: usize,
        mut walk: impl FnMut(&mut Self, &Statement<'a>) -> bool,
    ) -> bool {
        let declared: Vec<(usize, &Function<'a>)> = statements
            .iter()
            .enumerate()
            .filter_map(|(at, statement)| Some((at, declared_function(statement)?)))
            .collect();
        // A name declared twice is an overload's, whose call the written
        // signatures say.
        let unwritten: Vec<(usize, &Function<'a>, &'a str)> = declared
            .iter()
            .filter_map(|&(at, function)| {
                let name = function.id.as_ref()?.name.as_str();
                let once = declared
                    .iter()
                    .filter(|(_, other)| other.id.as_ref().is_some_and(|id| id.name == name))
                    .count()
                    == 1;
                (once && function.return_type.is_none() && function.body.is_some())
                    .then_some((at, function, name))
            })
            .collect();
        if unwritten.is_empty() {
            let mut live = true;
            for statement in statements {
                let ran = walk(self, statement);
                live = self.go_on(live, ran);
            }
            self.dead -= u32::from(!live);
            return live;
        }
        let named = |names: &super::Names, not: Option<usize>| {
            let mut named: Vec<usize> = names
                .bare
                .iter()
                .filter_map(|(name, _)| unwritten.iter().position(|(.., own)| own == name))
                .filter(|&at| Some(at) != not)
                .collect();
            named.sort_unstable();
            named.dedup();
            named
        };
        let after: Vec<Vec<usize>> = unwritten
            .iter()
            .enumerate()
            .map(|(at, (_, function, _))| {
                let mut names = super::Names::default();
                names.visit_function(function, oxc_syntax::scope::ScopeFlags::Function);
                named(&names, Some(at))
            })
            .collect();
        let mut state = vec![super::Reading::New; unwritten.len()];
        let mut live = true;
        for (at, statement) in statements.iter().enumerate() {
            let own = unwritten.iter().position(|(declared, ..)| *declared == at);
            let mut order = Vec::new();
            match own {
                Some(own) => super::read_first(own, &after, &mut state, &mut order),
                None => {
                    let mut names = super::Names::default();
                    names.visit_statement(statement);
                    for first in named(&names, None) {
                        super::read_first(first, &after, &mut state, &mut order);
                    }
                }
            }
            for read in order {
                let (_, function, name) = unwritten[read];
                self.nested += 1;
                let ty = self.function(function, None);
                self.nested -= 1;
                if let Some(local) = self.locals[from..]
                    .iter_mut()
                    .rev()
                    .find(|local| local.name == name && local.binding == Binding::Function)
                {
                    local.ty = ty;
                }
            }
            if own.is_none() {
                let ran = walk(self, statement);
                live = self.go_on(live, ran);
            }
        }
        self.dead -= u32::from(!live);
        live
    }

    /// Whether what stands after a statement is come to: it was itself, and
    /// its end is.
    pub(super) fn go_on(&mut self, live: bool, ran: bool) -> bool {
        self.dead += u32::from(live && !ran);
        live && ran
    }

    /// Whether `e`, returned, is a call of the function bound to the local
    /// `own` (awaited, in an `asynchronous` one), which TypeScript leaves
    /// out of what the function returns: it gives what the others do.
    fn calls_own(&self, e: &Expression<'a>, own: u32, asynchronous: bool) -> bool {
        let mut e = e.without_parentheses();
        if asynchronous && let Expression::AwaitExpression(awaited) = e {
            e = awaited.argument.without_parentheses();
        }
        let Expression::CallExpression(call) = e else {
            return false;
        };
        let Expression::Identifier(id) = &call.callee else {
            return false;
        };
        self.local(id.name.as_str())
            .is_some_and(|local| local.id == own)
    }

    pub(super) fn bind_dead(&mut self, pattern: &BindingPattern<'a>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                self.bind(id.name.as_str(), Ty::ERROR, Binding::Dead);
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    self.bind_dead(&property.value);
                }
                if let Some(rest) = &object.rest {
                    self.bind_dead(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                    self.bind_dead(element);
                }
                if let Some(rest) = &array.rest {
                    self.bind_dead(&rest.argument);
                }
            }
            BindingPattern::AssignmentPattern(assignment) => self.bind_dead(&assignment.left),
        }
    }

    /// Binds the names of `pattern` to the parts of a value of type `ty`,
    /// which comes from `source`.
    pub(super) fn bind_pattern(
        &mut self,
        pattern: &BindingPattern<'a>,
        ty: Ty,
        binding: Binding,
        source: &Source<'_, 'a>,
    ) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                self.bind_at(id, ty, binding);
            }
            BindingPattern::ObjectPattern(object) => {
                if object.properties.is_empty() && object.rest.is_none() {
                    self.takes_no_name(ty, object.span);
                }
                let mut names = Vec::with_capacity(object.properties.len());
                for property in &object.properties {
                    let taken = self.taken(&property.key);
                    let defaults = matches!(property.value, BindingPattern::AssignmentPattern(_));
                    let part = self.part_of(ty, &taken, property.key.span(), defaults, source);
                    let from = source.member(taken.name());
                    self.bind_pattern(&property.value, part, binding, &from);
                    names.push(taken);
                }
                if let Some(rest) = &object.rest {
                    let left = self.rest_of(ty, &names, rest.argument.span());
                    self.bind_pattern(&rest.argument, left, binding, &source.rest());
                }
            }
            BindingPattern::ArrayPattern(array) => {
                self.no_iterator("`[…]`", ty, false, array.span);
                for (at, element) in array.elements.iter().enumerate() {
                    let Some(element) = element.as_binding_pattern() else {
                        continue;
                    };
                    let defaulted = matches!(element, BindingPattern::AssignmentPattern(_));
                    let part = self.element_at(ty, at, element.span(), defaulted);
                    self.bind_pattern(element, part.ty, binding, &source.element(Some(at)));
                }
                if let Some(rest) = &array.rest {
                    let left = self.rest_from(ty, array.elements.len(), true);
                    self.bind_pattern(&rest.argument, left, binding, &source.rest());
                }
            }
            // The type written says what the name is: the default is held to
            // it, and adds nothing.
            BindingPattern::AssignmentPattern(assignment)
                if source.is_annotated() && ty != Ty::ERROR =>
            {
                let inner = self.arena.without_undefined(ty);
                let inner = self.held_default(&assignment.right, ty, inner, &assignment.left);
                self.bind_pattern(&assignment.left, inner, binding, source);
            }
            BindingPattern::AssignmentPattern(assignment) => {
                let ty = self.part_or_default(assignment, ty, binding);
                let from = source.clone().or(&assignment.right);
                self.bind_pattern(&assignment.left, ty, binding, &from);
            }
        }
    }

    /// Whether `declaration` is the `let x;` (or, for a `var` pattern,
    /// `var x;`) the desugar writes before a statement whose `is` binds
    /// `x`.
    pub(super) fn declared_by_is(&self, declaration: &VariableDeclaration<'a>) -> bool {
        // Its names are the desugar's, written where the pattern names
        // them; a `var` keeps the pattern's own keyword.
        matches!(
            declaration.kind,
            VariableDeclarationKind::Let | VariableDeclarationKind::Var
        ) && declaration.declarations.iter().all(|declarator| {
            declarator.init.is_none() && self.desugared(declarator.id.span().start)
        })
    }

    pub(super) fn declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if self.declared_by_is(declaration) {
            if declaration.kind == VariableDeclarationKind::Var {
                let start = declaration.span.start;
                self.report(
                    Code::TsNoVar,
                    "`var` is the function's, wherever it is written; write `let` or `const`"
                        .into(),
                    Span::new(start, start + 3),
                );
            }
            for declarator in &declaration.declarations {
                if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                    self.bind(id.name.as_str(), Ty::NEVER, Binding::IsBound);
                }
            }
            return;
        }
        let binding = match declaration.kind {
            VariableDeclarationKind::Var => {
                let start = declaration.span.start;
                self.report(
                    Code::TsNoVar,
                    "`var` is the function's, wherever it is written; write `let` or `const`"
                        .into(),
                    Span::new(start, start + 3),
                );
                Binding::Let
            }
            VariableDeclarationKind::Const => Binding::Const,
            VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing => Binding::Using,
            VariableDeclarationKind::Let => Binding::Let,
        };
        let using = match declaration.kind {
            VariableDeclarationKind::Using => Some(false),
            VariableDeclarationKind::AwaitUsing => Some(true),
            _ => None,
        };
        for declarator in &declaration.declarations {
            let mut first_value = None;
            let written = declarator
                .type_annotation
                .as_ref()
                .map(|annotation| self.annot(&annotation.type_annotation));
            let ty = match &declarator.init {
                Some(init) => {
                    let id = declarator.id.span();
                    let at = (written.is_some() && !self.desugared(id.start)).then_some(id);
                    let given = match written {
                        Some(_) => self.placed(at, |this| this.expr(init, written)),
                        None => {
                            self.taken_apart(&declarator.id, init, |this| this.expr(init, None))
                        }
                    };
                    first_value = Some(given);
                    if let Some(asynchronous) = using {
                        self.disposable(
                            given,
                            asynchronous,
                            if asynchronous {
                                "`await using`"
                            } else {
                                "`using`"
                            },
                            init.span(),
                        );
                    }
                    match written {
                        Some(written) => {
                            // Said at the name, as TypeScript says it, but
                            // for a name the desugar wrote.
                            let at = match self.desugared(id.start) {
                                true => init.span(),
                                false => id,
                            };
                            self.initialized(init, written, given, &declarator.id, at);
                            written
                        }
                        None => {
                            // As TypeScript, only a literal written here
                            // widens: a variable given a value of a literal
                            // type keeps it.
                            let mut written = Vec::new();
                            self.fresh(init, &mut written);
                            if binding == Binding::Const {
                                // The desugar's `const $s = subject;` is the
                                // subject itself, as a name it tests is.
                                if !written.is_empty()
                                    && !self.desugared(declaration.span.start)
                                    && let BindingPattern::BindingIdentifier(id) = &declarator.id
                                {
                                    let fresh = self.arena.union(written);
                                    let first = self.next_local;
                                    let constant = self.constant_of(init);
                                    self.bind_pattern(
                                        &declarator.id,
                                        given,
                                        binding,
                                        &Source::default(),
                                    );
                                    self.inferred.extend(first..self.next_local);
                                    if let Some(local) = self.local(id.name.as_str()) {
                                        self.fresh.push((local.id, fresh));
                                        self.keep_constant(local.id, constant);
                                    }
                                    self.keep_read(&declarator.id, init);
                                    continue;
                                }
                                given
                            } else {
                                self.arena.widen_parts(given, &written)
                            }
                        }
                    }
                }
                None => match written {
                    Some(written) => written,
                    None => self.untyped(
                        pattern_name(&declarator.id),
                        "write its type or give it a value",
                        declarator.id.span(),
                    ),
                },
            };
            let first = self.next_local;
            let constant = match (&declarator.id, &declarator.init) {
                (BindingPattern::BindingIdentifier(id), Some(init))
                    if binding == Binding::Const
                        && written.is_none()
                        && !self.desugared(declaration.span.start) =>
                {
                    self.constant_of(init).map(|constant| (id, constant))
                }
                _ => None,
            };
            let source = match (&written, &declarator.init) {
                (Some(_), _) => Source::annotated(),
                (None, Some(init)) => Source::of(init),
                (None, None) => Source::default(),
            };
            self.bind_pattern(&declarator.id, ty, binding, &source);
            if written.is_none() {
                self.inferred.extend(first..self.next_local);
            }
            if let BindingPattern::BindingIdentifier(id) = &declarator.id
                && let Some(given) = first_value
                && let Some(local) = self.local(id.name.as_str())
            {
                let now = self.narrowed(ty, given);
                if now != ty {
                    let key = self.paths.local(local.id);
                    self.assign(key, Some(now));
                }
            }
            if binding == Binding::Const
                && written.is_none()
                && let Some(init) = &declarator.init
            {
                self.keep_read(&declarator.id, init);
            }
            if let Some((id, constant)) = constant
                && let Some(local) = self.local(id.name.as_str())
            {
                self.keep_constant(local.id, Some(constant));
            }
        }
    }

    /// Keeps what the names of an untyped `const` were read of, so that a
    /// test of one narrows that.
    fn keep_read(&mut self, pattern: &BindingPattern<'a>, init: &Expression<'a>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                if let Some(local) = self.local(id.name.as_str()) {
                    self.keep_alias(local.id, init);
                }
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    if let PropertyKey::StaticIdentifier(key) = &property.key
                        && let BindingPattern::BindingIdentifier(id) = &property.value
                        && let Some(local) = self.local(id.name.as_str())
                    {
                        self.keep_member(local.id, init, Cow::Borrowed(key.name.as_str()));
                    }
                }
            }
            _ => {}
        }
    }

    /// The fresh literal types the `const` `name` was given.
    fn fresh_of(&self, name: &str) -> Option<Ty> {
        let id = self.local(name)?.id;
        self.fresh
            .iter()
            .find_map(|(local, fresh)| (*local == id).then_some(*fresh))
    }

    /// The literal types `e` gives that are written in it, which a variable
    /// widens (TypeScript's fresh literal types), into `written`: a
    /// literal (`-1` and `+1` too) or a template of no hole, either side of
    /// `?:` or a logical operator, or a `const` given one. An object or
    /// array literal has widened its members already, and a template of a
    /// hole or other unary operator gives no literal.
    pub(super) fn fresh(&mut self, e: &Expression<'a>, written: &mut Vec<Ty>) {
        match e.without_parentheses() {
            Expression::StringLiteral(s) => written.push(self.arena.str(&s.value.exact())),
            // A template of no hole is the string it writes, fresh as a
            // string literal is: tsc widens `let s = `a``.
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                if let Some(text) = t.quasis.first().and_then(|quasi| quasi.value.cooked) {
                    written.push(self.arena.str(&text.exact()));
                }
            }
            Expression::NumericLiteral(n) => written.push(self.arena.num(n.value)),
            Expression::BooleanLiteral(b) => written.push(self.arena.boolean(b.value)),
            Expression::UnaryExpression(u) => {
                if let Some(value) = signed_literal(u.operator, &u.argument) {
                    written.push(self.arena.num(value));
                }
            }
            // `satisfies` checks the value and keeps its type, fresh too:
            // tsc widens `Promise.resolve("idle" satisfies string)` and
            // `let s = "idle" satisfies string` as it does the bare literal.
            Expression::TSSatisfiesExpression(s) => self.fresh(&s.expression, written),
            Expression::ConditionalExpression(c) => {
                self.fresh(&c.consequent, written);
                self.fresh(&c.alternate, written);
            }
            Expression::LogicalExpression(l) => {
                self.fresh(&l.left, written);
                self.fresh(&l.right, written);
            }
            Expression::Identifier(id) if let Some(fresh) = self.fresh_of(id.name.as_str()) => {
                written.extend(self.arena.members(fresh));
            }
            // What a test or an assignment made of a wider type: tsc widens
            // `let t = s` where `s`, a string, is known to be `"a"`, and
            // not where `s` is declared `"a" | "b"`.
            Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_) => {
                let Some(path) = self.path(e) else {
                    return;
                };
                let declared = self.arena.members(path.base);
                for part in self.arena.members(path.now) {
                    let widens = match self.arena.kind(part) {
                        Kind::Str(_) => declared.contains(&Ty::STRING),
                        Kind::Num(_) => declared.contains(&Ty::NUMBER),
                        Kind::Bool(_) => self.is_given(path.key, part),
                        _ => false,
                    };
                    if widens {
                        written.push(part);
                    }
                }
            }
            _ => {}
        }
    }

    /// Walks a statement; whether what follows it is reached.
    pub(super) fn statement(&mut self, statement: &Statement<'a>) -> bool {
        match statement {
            Statement::BlockStatement(block) => self.stmts(&block.body),
            Statement::ExpressionStatement(statement) => {
                self.expr_unused(&statement.expression);
                // `row(v)`, of an assertion function: it returns only where
                // `v` is what it asserts.
                if let Expression::CallExpression(call) = &statement.expression
                    && let Some((guard, subject)) = self.guard_of(call)
                    && guard.asserts
                    && self.asserts_through_typed(&call.callee)
                    && let Some(path) = self.path(subject)
                {
                    let ty = self.narrow_guard(path.now, guard.ty, true);
                    self.push_fact(path.key, ty);
                }
                !self.never_returns(&statement.expression)
            }
            Statement::VariableDeclaration(declaration) => {
                self.declaration(declaration);
                true
            }
            Statement::FunctionDeclaration(function) => {
                self.nested += 1;
                self.function(function, None);
                self.nested -= 1;
                true
            }
            Statement::ClassDeclaration(class) => {
                let start = class.span.start;
                self.forbidden(
                    "class",
                    "write a function, or a component",
                    Span::new(start, start + 5),
                );
                true
            }
            Statement::WithStatement(statement) => {
                let start = statement.span.start;
                self.forbidden("with", "name the object", Span::new(start, start + 4));
                true
            }
            Statement::IfStatement(statement) => self.if_statement(statement),
            Statement::WhileStatement(statement) => self.while_statement(statement),
            Statement::DoWhileStatement(statement) => self.do_while_statement(statement),
            Statement::ForStatement(statement) => self.for_statement(statement),
            Statement::ForOfStatement(statement) => {
                let labels = std::mem::take(&mut self.labels);
                let over = self.expr(&statement.right, None);
                let span = statement.right.span();
                // What may be undefined or null is refused as a read of it
                // is (TS18048, TS18047), and the rest is gone over.
                let over = self.defined(over, span);
                let over = if self.arena.members(over).contains(&Ty::NULL) {
                    let text = self.text(span);
                    self.report(
                        Code::TsAssignType,
                        format!("`{text}` may be null: compare it with `null` first"),
                        span,
                    );
                    self.arena.filter(over, |_, part| part != Ty::NULL)
                } else {
                    over
                };
                let what = if statement.r#await {
                    "`for await`"
                } else {
                    "`for…of`"
                };
                self.no_iterator(what, over, statement.r#await, span);
                let base = self.arena.base(over);
                let elem = match *self.arena.kind(self.arena.as_array(base)) {
                    _ if self.arena.is_never(over) => Ty::ERROR,
                    Kind::Array { elem, .. } => elem,
                    Kind::String | Kind::Str(_) | Kind::Template(_) => Ty::STRING,
                    // `for await` takes what either kind yields.
                    Kind::Generator {
                        yields,
                        asynchronous,
                        ..
                    } if statement.r#await || !asynchronous => yields,
                    Kind::Record(_) | Kind::Indexed(_) => {
                        self.iterable_items(base, statement.r#await)
                    }
                    _ => match self.iterated(over) {
                        Items::Of(items) => items,
                        Items::Error | Items::Not => Ty::ERROR,
                    },
                };
                self.labels = labels;
                let names = Targets::of(|targets| targets.visit_for_of_statement(statement));
                self.each(
                    &statement.left,
                    elem,
                    &statement.right,
                    &written_items(&statement.right),
                    &statement.body,
                    &names,
                )
            }
            Statement::ForInStatement(statement) => {
                let start = statement.span.start;
                self.forbidden(
                    "for…in",
                    "write `for…of` over an array or a `Map`",
                    Span::new(start, start + 3),
                );
                let labels = std::mem::take(&mut self.labels);
                self.expr(&statement.right, None);
                self.labels = labels;
                let names = Targets::of(|targets| targets.visit_for_in_statement(statement));
                self.each(
                    &statement.left,
                    Ty::STRING,
                    &statement.right,
                    &[],
                    &statement.body,
                    &names,
                )
            }
            Statement::ReturnStatement(statement) => {
                let declared = self.fns.last().and_then(|ctx| ctx.ret);
                let want = declared.or(self.fns.last().and_then(|ctx| ctx.hint));
                let start = statement.span.start;
                let keyword = (declared.is_some()
                    && !self.desugared(start)
                    && self.text(statement.span).get(..6) == Some("return"))
                .then(|| Span::new(start, start + "return".len() as u32));
                let given = match &statement.argument {
                    Some(argument) => {
                        let keep = self.fns.last().map(|ctx| ctx.keep).unwrap_or_default();
                        let at = self.fns.len().checked_sub(1);
                        let empty = want.is_none() && self.empty_given(argument, at, false);
                        self.placed(keyword, |this| this.one_of(argument, want, keep, empty))
                    }
                    None => Ty::UNDEFINED,
                };
                let given = if self.fns.last().is_some_and(|ctx| ctx.asynchronous) {
                    web::awaited(&mut self.arena, given)
                } else {
                    given
                };
                if let Some(declared) = declared {
                    // Said at `return`, as TypeScript says it; a return a
                    // desugar wrote has no keyword of its own, and is said
                    // at its value.
                    let start = statement.span.start;
                    let keyword = Span::new(start, start + "return".len() as u32);
                    let span = match &statement.argument {
                        Some(argument)
                            if self.desugared(start)
                                || self.text(statement.span).get(..6) != Some("return") =>
                        {
                            argument.span()
                        }
                        _ => keyword,
                    };
                    let written = self.fns.last().is_some_and(|ctx| ctx.written);
                    let excess = match &statement.argument {
                        Some(argument) if written => {
                            let said = self.returns_said();
                            self.excess(argument, declared, given, &said)
                                || self.elaborate(argument, declared, given, &said)
                        }
                        _ => false,
                    };
                    if !excess {
                        self.check_return(declared, given, span);
                    }
                }
                match &statement.argument {
                    Some(argument) => self.refine_return(argument, given),
                    None => {
                        let depth = self.fns.len();
                        if let Some(refine) = self.refines.last_mut().filter(|r| r.depth == depth) {
                            refine.bare = true;
                        }
                    }
                }
                let recurs = match (&statement.argument, self.fns.last()) {
                    (Some(argument), Some(ctx)) => ctx
                        .own
                        .is_some_and(|own| self.calls_own(argument, own, ctx.asynchronous)),
                    _ => false,
                };
                let mut fresh = Vec::new();
                let mut literals = Vec::new();
                if let Some(argument) = &statement.argument {
                    self.fresh(argument, &mut fresh);
                    self.literals(argument, &mut literals);
                }
                let live = self.dead == 0;
                if let Some(ctx) = self.fns.last_mut() {
                    ctx.fresh.extend(fresh);
                    ctx.literals.extend(literals);
                    ctx.returned |= live;
                    if recurs {
                        ctx.recurs = true;
                    } else if statement.argument.is_none() {
                        ctx.bare = true;
                    } else {
                        ctx.returns.push(given);
                    }
                }
                self.jump_out();
                false
            }
            Statement::ThrowStatement(statement) => {
                self.expr(&statement.argument, None);
                false
            }
            Statement::TryStatement(statement) => self.try_statement(statement),
            Statement::SwitchStatement(statement) => self.switch_statement(statement),
            Statement::LabeledStatement(statement) => self.labeled_statement(statement),
            Statement::BreakStatement(statement) => {
                let label = statement.label.as_ref().map(|label| label.name.as_str());
                self.jump(label, false);
                false
            }
            Statement::ContinueStatement(statement) => {
                let label = statement.label.as_ref().map(|label| label.name.as_str());
                self.jump(label, true);
                false
            }
            _ => true,
        }
    }

    // Annotations.

    /// The type a TypeScript annotation names.
    pub(super) fn annot(&mut self, ty: &TSType<'a>) -> Ty {
        match ty {
            TSType::TSAnyKeyword(any) => self.untyped("any", "write `unknown` or a type", any.span),
            TSType::TSUnknownKeyword(_) => Ty::UNKNOWN,
            TSType::TSNeverKeyword(_) => Ty::NEVER,
            TSType::TSUndefinedKeyword(_) => Ty::UNDEFINED,
            TSType::TSVoidKeyword(_) => Ty::VOID,
            TSType::TSBooleanKeyword(_) => Ty::BOOLEAN,
            TSType::TSNumberKeyword(_) => Ty::NUMBER,
            TSType::TSStringKeyword(_) => Ty::STRING,
            TSType::TSSymbolKeyword(_) => Ty::SYMBOL,
            TSType::TSObjectKeyword(_) => Ty::OBJECT,
            TSType::TSTemplateLiteralType(template) => {
                let mut holes = Vec::with_capacity(template.types.len());
                for hole in &template.types {
                    holes.push(match hole {
                        TSType::TSBigIntKeyword(_) => Hole::BigInt,
                        hole => Hole::Of(self.annot(hole), hole.span()),
                    });
                }
                match cooked(&template.quasis) {
                    Some(texts) => self.templated(&texts, holes, false, template.span),
                    None => Ty::ERROR,
                }
            }
            TSType::TSNullKeyword(null) => {
                self.report(
                    Code::TsNoNull,
                    "`null` is not a value here: a value that may be missing is optional (`?`)"
                        .into(),
                    null.span,
                );
                Ty::ERROR
            }
            TSType::TSArrayType(array) => {
                let elem = self.annot(&array.element_type);
                self.arena.array(elem, false)
            }
            TSType::TSTypeOperatorType(operator)
                if operator.operator == TSTypeOperatorOperator::Readonly =>
            {
                let inner = self.annot(&operator.type_annotation);
                match *self.arena.kind(inner) {
                    Kind::Array { .. } | Kind::Tuple(_) => self.arena.readonly(inner),
                    _ => inner,
                }
            }
            TSType::TSTypeOperatorType(operator)
                if operator.operator == TSTypeOperatorOperator::Keyof =>
            {
                let of = self.annot(&operator.type_annotation);
                self.keys_of(of)
            }
            TSType::TSTupleType(tuple) => {
                let mut elems = Vec::with_capacity(tuple.element_types.len());
                for element in &tuple.element_types {
                    self.tuple_elem(element, false, &mut elems);
                }
                self.arena.tuple(elems, false)
            }
            TSType::TSTypeQuery(query) => self.type_query(query),
            TSType::TSUnionType(union) => {
                let parts: Vec<Ty> = union.types.iter().map(|part| self.annot(part)).collect();
                self.arena.union(parts)
            }
            TSType::TSIntersectionType(intersection) => {
                self.written_intersection(&intersection.types)
            }
            TSType::TSParenthesizedType(inner) => self.annot(&inner.type_annotation),
            TSType::TSLiteralType(literal) => match &literal.literal {
                TSLiteral::BooleanLiteral(b) => self.arena.boolean(b.value),
                TSLiteral::NumericLiteral(n) => self.arena.num(n.value),
                TSLiteral::StringLiteral(s) => self.arena.str(&s.value.exact()),
                TSLiteral::TemplateLiteral(template) => match cooked(&template.quasis) {
                    Some(texts) => self.templated(&texts, Vec::new(), false, template.span),
                    None => Ty::ERROR,
                },
                TSLiteral::UnaryExpression(unary) => match &unary.argument {
                    Expression::NumericLiteral(n)
                        if unary.operator == UnaryOperator::UnaryNegation =>
                    {
                        self.arena.num(-n.value)
                    }
                    _ => Ty::ERROR,
                },
                TSLiteral::BigIntLiteral(_) => Ty::ERROR,
            },
            TSType::TSTypeLiteral(literal) => self.record(&literal.members),
            TSType::TSFunctionType(function) => self.signature(
                function.type_parameters.as_deref(),
                &function.params,
                Some(&function.return_type),
            ),
            // DECISION: a type predicate (`v is Row`) is a boolean to the
            // checker: what it narrows to is a decoder's (T3b).
            TSType::TSTypePredicate(_) => Ty::BOOLEAN,
            TSType::TSTypeReference(reference) => {
                let arguments: &[TSType<'a>] = match &reference.type_arguments {
                    Some(arguments) => &arguments.params,
                    None => &[],
                };
                self.reference(&reference.type_name, arguments)
            }
            _ => Ty::ERROR,
        }
    }

    /// The places one element of a tuple type adds to `elems`: one, or for
    /// a rest of a tuple, each of its own. `optional` where a named member
    /// says `b?: string`.
    fn tuple_elem(&mut self, element: &TSTupleElement<'a>, optional: bool, elems: &mut Vec<Elem>) {
        let (ty, place) = match element {
            TSTupleElement::TSOptionalType(inner) => {
                (self.annot(&inner.type_annotation), Slot::Optional)
            }
            TSTupleElement::TSRestType(rest) => {
                let ty = self.annot(&rest.type_annotation);
                match self.arena.kind(ty).clone() {
                    Kind::Array { elem, .. } => (elem, Slot::Rest),
                    // `...[number, string]` is its places, in turn.
                    Kind::Tuple(tuple) => {
                        elems.extend(tuple.elems.iter().copied());
                        return;
                    }
                    _ => (Ty::ERROR, Slot::Rest),
                }
            }
            TSTupleElement::TSNamedTupleMember(member) => {
                return self.tuple_elem(&member.element_type, member.optional, elems);
            }
            other => {
                let Some(ty) = other.as_ts_type() else {
                    return;
                };
                (self.annot(ty), Slot::Required)
            }
        };
        let place = match (optional, place) {
            (true, Slot::Required) => Slot::Optional,
            (_, place) => place,
        };
        elems.push(Elem { ty, place });
    }

    /// `keyof` the type `of`: the names of its fields (a number for one
    /// written as a number), and `string |
    /// number` for a string index signature, `number` for a number one. Of
    /// a union, the names each member has, and of an intersection those any
    /// part has. The error type where `of` is no object type, which lets it
    /// by. Of an array, `number` and the lib's names
    /// (`builtins::ARRAY_KEYS`), and of a tuple its places' too (`"0"`).
    // DECISION: `keyof` of a class or a primitive is not modelled: its keys
    // are the lib's methods.
    fn keys_of(&mut self, of: Ty) -> Ty {
        let mut each = Vec::new();
        for part in self.arena.members(of) {
            let mut keys = Vec::new();
            let met = match self.arena.kind(part) {
                Kind::Meet(parts) => parts.to_vec(),
                _ => vec![part],
            };
            for part in met {
                match self.part_keys(part) {
                    Some(part) => keys.extend(part),
                    None => return Ty::ERROR,
                }
            }
            each.push(self.arena.union(keys));
        }
        // `keyof (A | B)` is `keyof A & keyof B`.
        match each.as_slice() {
            [] => Ty::ERROR,
            [keys] if matches!(self.arena.kind(of), Kind::Array { .. } | Kind::Tuple(_)) => {
                self.arena.keyof(*keys, of)
            }
            _ => self.arena.meet(each),
        }
    }

    /// The keys `keys_of` gives `part`, which is no union and no
    /// intersection with more than object types in it; None where the
    /// checker does not model them.
    fn part_keys(&mut self, part: Ty) -> Option<Vec<Ty>> {
        let Some(indexed) = self.arena.indexed(part) else {
            return self.array_keys(part);
        };
        let mut keys: Vec<Ty> = Vec::with_capacity(indexed.fields.len() + 2);
        // DECISION: a symbol's member has no type of its own (tsc's `unique
        // symbol`), so its key is any symbol.
        if indexed.symbol.is_some() || indexed.fields.iter().any(|field| field.symbol) {
            keys.push(Ty::SYMBOL);
        }
        if indexed.string.is_some() {
            keys.extend([Ty::STRING, Ty::NUMBER]);
            return Some(keys);
        }
        if indexed.number.is_some() {
            keys.push(Ty::NUMBER);
        }
        for (pattern, _) in indexed.patterns {
            keys.push(self.arena.intern(Kind::Template(pattern)));
        }
        for field in indexed.fields.iter().filter(|field| !field.symbol) {
            // `keyof { 0: string }` is `0`, not `"0"`.
            let number = field
                .numeric
                .then(|| field.name.parse::<f64>().ok())
                .flatten();
            keys.push(match number {
                Some(number) => self.arena.num(number),
                None => self.arena.intern(Kind::Str(field.name.clone())),
            });
        }
        Some(keys)
    }

    /// The keys tsc's `keyof` gives an array or a tuple `part`: `number`,
    /// each place a tuple has before a rest (`"0"`, `"1"`), and the lib's
    /// names, those that change it only where it is mutable.
    fn array_keys(&mut self, part: Ty) -> Option<Vec<Ty>> {
        let (places, readonly) = match self.arena.kind(part) {
            Kind::Array { readonly, .. } => (0, *readonly),
            Kind::Tuple(tuple) => (
                tuple
                    .elems
                    .iter()
                    .take_while(|elem| elem.place != Slot::Rest)
                    .count(),
                tuple.readonly,
            ),
            _ => return None,
        };
        let names = builtins::ARRAY_KEYS.iter().chain(if readonly {
            &[][..]
        } else {
            builtins::ARRAY_WRITE
        });
        let mut keys = vec![Ty::NUMBER];
        keys.extend(
            (0..places).map(|place| self.arena.intern(Kind::Str(place.to_string().into()))),
        );
        keys.extend(names.map(|name| self.arena.intern(Kind::Str((*name).into()))));
        Some(keys)
    }

    /// `typeof name` written as a type: the type the value it names is
    /// declared with, and `typeof a.b.c` the type of the member that reads,
    /// as tsc reads it. DECISION: an import's (`typeof import("x")`) has
    /// no type.
    fn type_query(&mut self, query: &TSTypeQuery<'a>) -> Ty {
        match &query.expr_name {
            TSTypeQueryExprName::IdentifierReference(id) => self.queried(id),
            TSTypeQueryExprName::QualifiedName(qualified) => self.queried_member(qualified),
            _ => {
                let text = self.text(query.span).to_owned();
                self.untyped(&text, "name a value in scope after `typeof`", query.span)
            }
        }
    }

    /// `typeof a.b`: the type of `b` read of `a`'s, which one part of `a`
    /// not having `b` gives none of, as a member read does (`member_at`).
    fn queried_member(&mut self, qualified: &TSQualifiedName<'a>) -> Ty {
        let receiver = match &qualified.left {
            TSTypeName::IdentifierReference(id) => self.queried(id),
            TSTypeName::QualifiedName(left) => self.queried_member(left),
            TSTypeName::ThisExpression(_) => Ty::ERROR,
        };
        if receiver == Ty::ERROR {
            return Ty::ERROR;
        }
        // Read through, a value that may be undefined is refused as it is
        // in an expression (tsc's TS2532); `typeof x.a` of an optional
        // `a` reads none.
        let receiver = self.defined(receiver, qualified.left.span());
        let name = qualified.right.name.as_str();
        if self.refuse_member(receiver, name, qualified.right.span) {
            return Ty::ERROR;
        }
        for part in self.arena.members(receiver) {
            let checked = !matches!(
                self.arena.kind(part),
                Kind::Error | Kind::Never | Kind::Undefined | Kind::Void | Kind::Global(Global::Qt)
            );
            if checked && self.member_one(part, name).is_none() {
                let fix = self.lacks(part);
                return self.untyped(name, &fix, qualified.right.span);
            }
        }
        self.member(receiver, name)
    }

    /// The type of the value `typeof id` names.
    fn queried(&mut self, id: &IdentifierReference<'a>) -> Ty {
        match self.local(id.name.as_str()) {
            Some(local) => match local.binding {
                // Not yet bound: a type bound ahead is bound again once it
                // is (`rebind_ahead`).
                Binding::Dead => {
                    self.dead_query = true;
                    Ty::ERROR
                }
                Binding::Type | Binding::Later => Ty::ERROR,
                _ => local.ty,
            },
            None => self.name(id),
        }
    }

    /// The type a name written as a type names: `Row`, `Logic.Row`,
    /// `Text.HAlignment`, with the type arguments written after it.
    pub(super) fn reference(&mut self, type_name: &TSTypeName<'a>, arguments: &[TSType<'a>]) -> Ty {
        match type_name {
            TSTypeName::IdentifierReference(id) => {
                self.named_type(id.name.as_str(), arguments, id.span)
            }
            TSTypeName::QualifiedName(qualified) => {
                let TSTypeName::IdentifierReference(left) = &qualified.left else {
                    return Ty::ERROR;
                };
                let (left, right) = (left.name.as_str(), qualified.right.name.as_str());
                let arguments = self.type_arguments(arguments);
                if let Some(index) = self.named_module(left, qualified.span.start) {
                    let ty = self.exported_type(index, right, qualified.right.span);
                    let name = format!("{left}.{right}");
                    return self.given_arguments(ty, &arguments, &name, qualified.span);
                }
                if self.module.is_some() {
                    return Ty::ERROR;
                }
                let types = self.c.types;
                if let Some(found) = types.find(&[left])
                    && types.declared_enum(&found.kind, right) == Some(true)
                {
                    let object = self.of_kind(&found.kind);
                    return self.arena.intern(Kind::Enum {
                        object,
                        name: right.into(),
                    });
                }
                match types.find(&[left, right]) {
                    Some(found) => self
                        .own_enum(&found.kind)
                        .unwrap_or_else(|| self.object_ty(&found.kind)),
                    None => Ty::ERROR,
                }
            }
            TSTypeName::ThisExpression(_) => Ty::ERROR,
        }
    }

    /// The generic interface or type alias `ty` read with the type
    /// `arguments` written after its `name`: as many as it takes, else
    /// said at the name as tsc's TS2314, TS2707 and TS2315 say it, and then, as
    /// in tsc, a type that lets anything by, so nothing more is said
    /// where it is read.
    fn given_arguments(&mut self, ty: Ty, arguments: &[Ty], name: &str, at: Span) -> Ty {
        // What the checker does not know may take any.
        if ty == Ty::ERROR {
            return ty;
        }
        let (least, most) = self.arena.type_arity(ty).unwrap_or((0, 0));
        if !(least..=most).contains(&arguments.len()) {
            let takes = match (least, most) {
                (0, 0) => "no type arguments".to_string(),
                (1, 1) => "1 type argument".to_string(),
                (least, most) if least == most => format!("{most} type arguments"),
                (least, most) if least + 1 == most => format!("{least} or {most} type arguments"),
                (least, most) => format!("{least} to {most} type arguments"),
            };
            let given = arguments.len();
            self.report(
                Code::TsAssignType,
                format!("`{name}` takes {takes}, and is given {given}"),
                at,
            );
            return Ty::ERROR;
        }
        self.put(at, |checker| checker.arena.instantiate(ty, arguments))
    }

    /// What `make` gives, which puts types in the place of type parameters:
    /// a template that makes too many types of them is said at `at`, as
    /// `templated` says one written with its holes.
    fn put(&mut self, at: Span, make: impl FnOnce(&mut Self) -> Ty) -> Ty {
        let before = self.arena.overflow.take();
        let ty = make(self);
        if let Some(made) = std::mem::replace(&mut self.arena.overflow, before) {
            self.too_many(made, at);
        }
        ty
    }

    /// A template that makes `made` types, more than `MOST_PATTERNS`, said
    /// at `span`, as tsc's TS2590.
    fn too_many(&mut self, made: usize, span: Span) {
        self.report(
            Code::TsForbidden,
            format!(
                "this template makes {made} types, more than the {MOST_PATTERNS} \
                 TypeScript makes a union of: write `string`, or a template of fewer holes"
            ),
            span,
        );
    }

    fn named_type(&mut self, name: &str, arguments: &[TSType<'a>], span: Span) -> Ty {
        if let Some(local) = self.type_bound(name) {
            let arguments = self.type_arguments(arguments);
            if local.binding == Binding::Later {
                self.report(
                    Code::TsAssignType,
                    format!(
                        "`{name}` is not declared yet where this default is read: a type parameter's default reads only those before it"
                    ),
                    span,
                );
                return Ty::ERROR;
            }
            return self.given_arguments(local.ty, &arguments, name, span);
        }
        // A name the file imports is the module's type, even where it is
        // one of TypeScript's library or of the type table too.
        if let Some(ty) = self.declared_module_type(&[name], span) {
            let arguments = self.type_arguments(arguments);
            return self.given_arguments(ty, &arguments, name, span);
        }
        match (name, arguments) {
            ("Array", [elem]) => {
                let elem = self.annot(elem);
                return self.arena.array(elem, false);
            }
            ("ReadonlyArray" | "list", [elem]) => {
                let elem = self.annot(elem);
                return self.arena.array(elem, true);
            }
            ("Map", [key, value]) => {
                let (key, value) = (self.annot(key), self.annot(value));
                return self.arena.intern(Kind::Map { key, value });
            }
            ("Promise", [value]) => {
                let value = self.annot(value);
                return self.arena.intern(Kind::Promise(value));
            }
            // What `return` gives and `next` is passed are let by, `any`
            // where they are not written.
            ("Iterator" | "AsyncIterator", [yields, rest @ ..]) if rest.len() < 3 => {
                let yields = self.annot(yields);
                self.type_arguments(rest);
                return self.arena.intern(Kind::Iterator {
                    yields,
                    asynchronous: name == "AsyncIterator",
                    class: None,
                });
            }
            ("IterableIterator" | "IteratorObject", [yields, rest @ ..]) if rest.len() < 3 => {
                let yields = self.annot(yields);
                self.type_arguments(rest);
                let class = match name {
                    "IterableIterator" => "IterableIterator",
                    _ => "IteratorObject",
                };
                return self.arena.iterator(class, yields);
            }
            ("ArrayIterator" | "MapIterator" | "SetIterator" | "StringIterator", [yields]) => {
                let class = match name {
                    "ArrayIterator" => "ArrayIterator",
                    "MapIterator" => "MapIterator",
                    "SetIterator" => "SetIterator",
                    _ => "StringIterator",
                };
                let yields = self.annot(yields);
                return self.arena.iterator(class, yields);
            }
            ("PromiseSettledResult", [value]) => {
                let value = self.annot(value);
                return web::settled(&mut self.arena, value);
            }
            ("PromiseFulfilledResult", [value]) => {
                let value = self.annot(value);
                return web::fulfilled(&mut self.arena, value);
            }
            ("PromiseRejectedResult", []) => return web::rejected(&mut self.arena),
            ("PromiseWithResolvers", [value]) => {
                let value = self.annot(value);
                return web::with_resolvers(&mut self.arena, value);
            }
            _ => {
                if let Some(ty) = self.utility_type(name, arguments) {
                    return ty;
                }
            }
        }
        self.type_arguments(arguments);
        if let Some(ty) = primitive(name) {
            return ty;
        }
        // A module names no QML type; a file's own types come before the
        // web's.
        if self.module.is_none()
            && let Some(found) = self.c.types.find(&[name])
        {
            return self
                .own_enum(&found.kind)
                .unwrap_or_else(|| self.object_ty(&found.kind));
        }
        if let Some(class) = Web::named(name) {
            return self.arena.intern(Kind::Web(class));
        }
        // A module's name TypeScript does not know either is a typo or a
        // missing import, as tsc's TS2304 says; one it declares the checker
        // has not bound here (one written further on) or one of
        // TypeScript's library it does not model is let by, as before.
        //
        // DECISION: only a module's: a QML file's script names the types
        // its imports have, which the checker reads without the type table
        // under LJOS_QT_TYPES=none.
        if let Some(index) = self.module
            && !super::module::lib_type(name)
            && !self.modules[index].declares_type(name)
        {
            self.report(
                Code::UnknownType,
                format!(
                    "`{name}` is not a type this module declares or imports: declare it, or import it from the module that exports it"
                ),
                span,
            );
        }
        self.let_by = builtins::let_by(name);
        Ty::ERROR
    }

    /// The type of an intersection as it is written. One with a type of
    /// lib's that is let by is let by too, but where tsc makes `never` of
    /// it: `Set<string> & { size: "a" }`.
    ///
    /// DECISION: where such a type is written there by its own name. One
    /// that an alias or a type argument brings is let by.
    fn written_intersection(&mut self, types: &[TSType<'a>]) -> Ty {
        let mut parts = Vec::with_capacity(types.len());
        let mut told = Vec::new();
        for written in types {
            self.let_by = None;
            let ty = self.annot(written);
            parts.push(ty);
            let mut written = written;
            while let TSType::TSParenthesizedType(inner) = written {
                written = &inner.type_annotation;
            }
            if ty == Ty::ERROR
                && let TSType::TSTypeReference(reference) = written
                && let TSTypeName::IdentifierReference(name) = &reference.type_name
                && let Some(library) = self.let_by.take()
                && library == name.name.as_str()
            {
                told.push(builtins::let_by_told(&mut self.arena, library));
            }
        }
        if !told.is_empty() {
            told.extend(parts.iter().copied().filter(|ty| *ty != Ty::ERROR));
            let met = self.arena.meet(told);
            if self.arena.is_never(met) {
                return Ty::NEVER;
            }
        }
        self.arena.meet(parts)
    }

    /// The type parameter the type `ty` is, written alone (`K`).
    fn param_named(&self, ty: &TSType<'a>) -> Option<Ty> {
        let TSType::TSTypeReference(reference) = ty else {
            return None;
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return None;
        };
        if reference.type_arguments.is_some() {
            return None;
        }
        let found = self.type_local(id.name.as_str())?;
        matches!(self.arena.kind(found), Kind::Param { .. }).then_some(found)
    }

    /// The utility types of TypeScript's library the checker models, as
    /// the library declares them: `Record`, `Partial`, `Required`,
    /// `Readonly`, `Pick`, `Omit`, `Exclude`, `Extract`, `NonNullable`,
    /// `ReturnType`, `Parameters`, `ConstructorParameters`, `InstanceType`,
    /// `ThisParameterType`, `OmitThisParameter`, `NoInfer`, `ThisType`,
    /// `Awaited`, `ArrayLike` and the string types (`Uppercase` …).
    /// None for any other name. A type the checker cannot make of what it
    /// is given (`Omit` of an object with an index signature) is the error,
    /// which lets by.
    fn utility_type(&mut self, name: &str, arguments: &[TSType<'a>]) -> Option<Ty> {
        let ty = match (name, arguments) {
            ("Record", [key, value]) => {
                // Of a key with a type parameter in it (`K`, `` `on${K}` ``),
                // the record is made once a call or an alias gives it.
                let key = self.annot(key);
                let value = self.annot(value);
                self.arena.mapped(key, value, false, false)
            }
            ("Partial" | "Required", [of]) => {
                let of = self.annot(of);
                let optional = name == "Partial";
                let parts = self.arena.members(of);
                let mut made = Vec::with_capacity(parts.len());
                for part in parts {
                    // Of a tuple, each place optional (`Partial`) or not
                    // (`Required`), keeping a rest one. A rest is read as an
                    // array is: `Partial` lets it hold `undefined`, and
                    // `Required` takes `undefined` out of it and out of a
                    // place it makes required, as TypeScript's `-?` does.
                    if let Kind::Tuple(tuple) = self.arena.kind(part).clone() {
                        let elems = tuple
                            .elems
                            .iter()
                            .map(|elem| {
                                let (place, ty) = match (elem.place, optional) {
                                    (Slot::Rest, true) => {
                                        (Slot::Rest, self.arena.or(elem.ty, Ty::UNDEFINED))
                                    }
                                    (Slot::Rest, false) => {
                                        (Slot::Rest, self.arena.without_undefined(elem.ty))
                                    }
                                    (_, true) => (Slot::Optional, elem.ty),
                                    (Slot::Optional, false) => {
                                        (Slot::Required, self.arena.without_undefined(elem.ty))
                                    }
                                    (Slot::Required, false) => (Slot::Required, elem.ty),
                                };
                                Elem { ty, place }
                            })
                            .collect();
                        made.push(self.arena.tuple(elems, tuple.readonly));
                        continue;
                    }
                    // Of an array, an array of what it holds, which may be
                    // `undefined` (`Partial`) or is not (`Required`).
                    if let Kind::Array { elem, readonly } = *self.arena.kind(part) {
                        let elem = match optional {
                            true => self.arena.or(elem, Ty::UNDEFINED),
                            false => self.arena.without_undefined(elem),
                        };
                        made.push(self.arena.array(elem, readonly));
                        continue;
                    }
                    // Of `Record<K, V>` waiting for its `K`, the record it
                    // makes with its members optional, or not.
                    if let Kind::Mapped {
                        key,
                        value,
                        readonly,
                        ..
                    } = *self.arena.kind(part)
                    {
                        made.push(self.arena.mapped(key, value, optional, readonly));
                        continue;
                    }
                    let Some(indexed) = self.arena.indexed(part) else {
                        made.push(part);
                        continue;
                    };
                    made.push(self.arena.fields_optional(indexed, optional));
                }
                self.arena.union(made)
            }
            ("Readonly", [of]) => {
                let of = self.annot(of);
                self.arena.readonly(of)
            }
            ("Pick" | "Omit", [of, keys]) => {
                let of = self.annot(of);
                let mut named = Vec::new();
                let typed = self.index_keys(keys, &mut named);
                let names: Option<Vec<Box<str>>> = named
                    .into_iter()
                    .map(|key| match key {
                        IndexKey::Literal(name) | IndexKey::Numeral(name) => Some(name),
                        _ => None,
                    })
                    .collect();
                let (Some(names), true) = (names, typed) else {
                    return Some(Ty::ERROR);
                };
                // `Pick` of a union reads each key of every member: its
                // type is theirs, optional or readonly where one member's
                // is, as tsc's `T[K]` reads a union.
                if name == "Pick" && matches!(self.arena.kind(of), Kind::Union(_)) {
                    let parts = self.arena.members(of);
                    let mut picked = Vec::with_capacity(names.len());
                    for name in &names {
                        let mut types = Vec::with_capacity(parts.len());
                        let (mut optional, mut readonly) = (false, false);
                        for &part in &parts {
                            let field = self.arena.indexed(part).and_then(|indexed| {
                                indexed.fields.iter().find(|f| f.named(name)).cloned()
                            });
                            let (ty, maybe, fixed) = match field {
                                Some(field) => (field.ty, field.optional, field.readonly),
                                None => match self.index_read(part, name) {
                                    Some(index) => (index.value, false, index.readonly),
                                    None => return Some(Ty::ERROR),
                                },
                            };
                            types.push(ty);
                            optional |= maybe;
                            readonly |= fixed;
                        }
                        picked.push(Field {
                            name: name.clone(),
                            ty: self.arena.union(types),
                            optional,
                            readonly,
                            symbol: false,
                            numeric: false,
                        });
                    }
                    return Some(self.arena.intern(Kind::Record(picked.into_boxed_slice())));
                }
                if name == "Pick" && self.arena.elem_of(of).is_some() {
                    return Some(self.pick_of_array(of, &names));
                }
                let Some(indexed) = self.arena.indexed(of) else {
                    return Some(Ty::ERROR);
                };
                let fields: Option<Vec<Field>> = if name == "Pick" {
                    let mut picked = Vec::with_capacity(names.len());
                    for name in &names {
                        let field = match indexed.fields.iter().find(|f| f.named(name)) {
                            Some(field) => field.clone(),
                            None => {
                                let Some(index) = self.index_read(of, name) else {
                                    return Some(Ty::ERROR);
                                };
                                Field {
                                    name: name.clone(),
                                    ty: index.value,
                                    optional: false,
                                    readonly: index.readonly,
                                    symbol: false,
                                    numeric: false,
                                }
                            }
                        };
                        picked.push(field);
                    }
                    Some(picked)
                } else if indexed.has_index() {
                    // tsc's `Omit` maps `Exclude<keyof T, K>`: an index
                    // signature's key no name takes out, and a member's key
                    // an index covers is in that key, so only the members
                    // beside the index signatures stay, as the index
                    // signatures do. A symbol index covers each symbol's
                    // member, a number index each member written as a
                    // number, and a string names no symbol's member.
                    let mut kept = indexed.clone();
                    kept.fields = indexed
                        .fields
                        .iter()
                        .filter(|f| {
                            if f.symbol {
                                return indexed.symbol.is_none();
                            }
                            !names.contains(&f.name)
                                && indexed.string.is_none()
                                && !(f.numeric && indexed.number.is_some())
                                && !indexed.patterns.iter().any(|(pattern, _)| pattern.holds(f))
                        })
                        .cloned()
                        .collect();
                    return Some(self.arena.object(kept));
                } else {
                    Some(
                        indexed
                            .fields
                            .iter()
                            .filter(|f| f.symbol || !names.contains(&f.name))
                            .cloned()
                            .collect(),
                    )
                };
                let Some(fields) = fields else {
                    return Some(Ty::ERROR);
                };
                self.arena.intern(Kind::Record(fields.into_boxed_slice()))
            }
            ("Exclude" | "Extract", [of, by]) => {
                let (of, by) = (self.annot(of), self.annot(by));
                let keep = name == "Extract";
                // `boolean` is `true | false`, each of them filtered.
                let parts: Vec<Ty> = self
                    .arena
                    .members(of)
                    .into_iter()
                    .flat_map(|part| match part {
                        Ty::BOOLEAN => vec![Ty::TRUE, Ty::FALSE],
                        part => vec![part],
                    })
                    .collect();
                let kept: Vec<Ty> = parts
                    .into_iter()
                    .filter(|part| self.takes(by, *part) == keep)
                    .collect();
                self.arena.union(kept)
            }
            ("NonNullable", [of]) => {
                let of = self.annot(of);
                let parts = self.arena.members(of);
                // `NonNullable<T>` is `T & {}`: of `unknown`, what is
                // neither null nor undefined.
                let kept: Vec<Ty> = parts
                    .into_iter()
                    .filter(|part| !matches!(self.arena.kind(*part), Kind::Undefined | Kind::Null))
                    .map(|part| match part {
                        Ty::UNKNOWN => Ty::NON_NULLISH,
                        part => part,
                    })
                    .collect();
                self.arena.union(kept)
            }
            ("ReturnType", [of]) => {
                let of = self.annot(of);
                match self.sig_of(of) {
                    Some(sig) => sig.ret,
                    None => Ty::ERROR,
                }
            }
            ("Parameters", [of]) => {
                let of = self.annot(of);
                match self.sig_of(of) {
                    Some(sig) => self.params_tuple(&sig),
                    None => Ty::ERROR,
                }
            }
            ("ConstructorParameters" | "InstanceType", [of]) => {
                let of = self.annot(of);
                let made = match *self.arena.kind(of) {
                    Kind::Global(Global::Class(class)) => web::construct(&mut self.arena, class),
                    _ => None,
                };
                match (made, name) {
                    (Some(sig), "InstanceType") => sig.ret,
                    (Some(sig), _) => self.params_tuple(&sig),
                    (None, _) => Ty::ERROR,
                }
            }
            // A function of the checker's has no `this` parameter: what it
            // is called on is unknown, and it is the function it was.
            ("ThisParameterType", [of]) => {
                let of = self.annot(of);
                match self.sig_of(of) {
                    Some(_) => Ty::UNKNOWN,
                    None => Ty::ERROR,
                }
            }
            ("OmitThisParameter", [of]) => self.annot(of),
            ("NoInfer", [of]) => {
                let of = self.annot(of);
                self.arena.no_infer(of)
            }
            // An empty interface, which marks what `this` is in an object
            // literal: any value but null and undefined.
            ("ThisType", [of]) => {
                self.annot(of);
                Ty::NON_NULLISH
            }
            ("Awaited", [of]) => {
                let of = self.annot(of);
                web::awaited(&mut self.arena, of)
            }
            ("Uppercase" | "Lowercase" | "Capitalize" | "Uncapitalize", [of]) => {
                let of = self.annot(of);
                let case = Case::of(name).expect("a case's name");
                let parts: Vec<Ty> = self
                    .arena
                    .members(of)
                    .into_iter()
                    .map(|part| match self.arena.kind(part).clone() {
                        Kind::Str(text) => self.arena.str(&case.apply(&text)),
                        Kind::String => self.arena.template(case.pieces(&[Piece::String])),
                        Kind::Template(pattern) => self.arena.template(case.pieces(&pattern.0)),
                        // `Uppercase<T>`, and the case of
                        // `string & { unit: "px" }`, keep it as a hole does.
                        Kind::Param { .. } | Kind::NoInfer(_) | Kind::Meet(_) => {
                            let Ok(holes) = self.arena.hole_options(part, false) else {
                                return Ty::ERROR;
                            };
                            let cased = holes.iter().map(|hole| case.pieces(hole)).collect();
                            self.arena.templates(vec![cased]).unwrap_or(Ty::ERROR)
                        }
                        _ => part,
                    })
                    .collect();
                self.arena.union(parts)
            }
            ("ArrayLike", [of]) => {
                let of = self.annot(of);
                self.arena.array_like(of)
            }
            _ => return None,
        };
        Some(ty)
    }

    /// The signature of the function type `ty`, its type parameters read
    /// as their constraints, as tsc's `infer` in `ReturnType` and
    /// `Parameters` reads a generic function. None where it is no one
    /// function.
    fn sig_of(&mut self, ty: Ty) -> Option<Sig> {
        let sig = match self.arena.kind(ty).clone() {
            Kind::Function(sig) => *sig,
            Kind::Method(receiver, method) => {
                builtins::value_sig(&mut self.arena, receiver, method)?
            }
            _ => return None,
        };
        if sig.generics.is_empty() {
            return Some(sig);
        }
        let generics = sig.generics.clone();
        let constraints: Vec<(Ty, Ty)> = generics
            .iter()
            .map(|&param| match *self.arena.kind(param) {
                Kind::Param { constraint, .. } => (param, constraint),
                _ => (param, Ty::UNKNOWN),
            })
            .collect();
        let with = |ty: Ty| {
            constraints
                .iter()
                .find(|(param, _)| *param == ty)
                .map(|&(_, constraint)| constraint)
        };
        let params = sig
            .params
            .iter()
            .map(|param| Param {
                ty: self.arena.substitute(param.ty, &with),
                ..param.clone()
            })
            .collect();
        let rest = sig.rest.map(|rest| self.arena.substitute(rest, &with));
        let ret = self.arena.substitute(sig.ret, &with);
        Some(Sig {
            generics: Box::default(),
            params,
            rest,
            ret,
            guard: None,
        })
    }

    /// lib's `Parameters` of `sig`: a tuple of what it takes, an optional
    /// parameter an optional place that takes undefined, as a parameter
    /// does, and a rest parameter its rest.
    fn params_tuple(&mut self, sig: &Sig) -> Ty {
        let mut elems: Vec<Elem> = Vec::with_capacity(sig.params.len() + 1);
        for param in &sig.params {
            elems.push(match param.optional {
                true => Elem {
                    ty: self.arena.or(param.ty, Ty::UNDEFINED),
                    place: Slot::Optional,
                },
                false => Elem {
                    ty: param.ty,
                    place: Slot::Required,
                },
            });
        }
        if let Some(rest) = sig.rest {
            elems.push(Elem {
                ty: rest,
                place: Slot::Rest,
            });
        }
        self.arena.tuple(elems, false)
    }

    /// lib's `Pick` of an array or tuple `of`: its `length`, what it holds
    /// at a number, and its methods, by name. The error where it has no
    /// member of a name, which lets by.
    fn pick_of_array(&mut self, of: Ty, names: &[Box<str>]) -> Ty {
        let Some((elem, readonly)) = self.arena.elem_of(of) else {
            return Ty::ERROR;
        };
        let tuple = match self.arena.kind(of) {
            Kind::Tuple(tuple) => Some((**tuple).clone()),
            _ => None,
        };
        let array = self.arena.as_array(of);
        let mut picked = Vec::with_capacity(names.len());
        for name in names {
            let (ty, optional, fixed) = if &**name == "length" {
                let length = tuple.as_ref().map_or(Ty::NUMBER, |tuple| tuple.length);
                (length, false, readonly)
            } else if is_number_name(name) {
                match (&tuple, name.parse::<usize>()) {
                    (Some(tuple), Ok(at)) => match tuple.member(at) {
                        Some((held, may_lack)) => (held, may_lack, readonly),
                        None => return Ty::ERROR,
                    },
                    // The number index signature's, which `Pick` makes a
                    // member it has to have.
                    (None, _) => (elem, false, readonly),
                    (Some(_), Err(_)) => return Ty::ERROR,
                }
            } else {
                let found = builtins::array_member_name(name)
                    .and_then(|name| builtins::array_member_value(&mut self.arena, array, name));
                match found {
                    Some(ty) => (ty, false, false),
                    None => return Ty::ERROR,
                }
            };
            picked.push(Field {
                name: name.clone(),
                ty,
                optional,
                readonly: fixed,
                symbol: false,
                numeric: false,
            });
        }
        self.arena.intern(Kind::Record(picked.into_boxed_slice()))
    }

    /// Reads the type arguments of a generic the checker does not model
    /// (`Record<string, Row>`, a module's `Box<Row>`) for what they say,
    /// an unknown name among them above all, as tsc's TS2304 does: they
    /// are types written there, though the type they make is not known.
    /// Gives each as the type it is, which a generic interface or type
    /// alias a module declares is read with.
    fn type_arguments(&mut self, arguments: &[TSType<'a>]) -> Vec<Ty> {
        arguments
            .iter()
            .map(|argument| self.annot(argument))
            .collect()
    }

    /// TypeScript's type of an array written empty, or holding only arrays
    /// written so: `never[]` for `[]`, `never[][]` for `[[]]`, which goes
    /// into any array at least as deep, as nothing in it could be refused
    /// there.
    /// `None` for any other value.
    /// TypeScript's type of `e`, which was read as `ty`, where it holds
    /// arrays written empty: `empty_nest` of an array, and of an object
    /// literal its type with each member that does so its own, so that
    /// `{ a: [] }` is `{ a: never[] }` and goes into `{ a: string[] }`.
    /// `None` where it holds none.
    fn nest_of(&mut self, e: &Expression<'a>, ty: Ty) -> Option<Ty> {
        let Expression::ObjectExpression(object) = e.without_parentheses() else {
            return self.empty_nest(e);
        };
        let Kind::Record(fields) = self.arena.kind(ty).clone() else {
            return None;
        };
        let mut fields = fields.to_vec();
        let mut nested = false;
        for property in &object.properties {
            let member = Member::of(property)?;
            let (name, symbol) = self.literal_key(&member)?;
            let Some(at) = self.arena.position(ty, &name, symbol) else {
                continue;
            };
            if let Some(value) = member.given.value()
                && let Some(nest) = self.nest_of(value, fields[at].ty)
            {
                fields[at].ty = nest;
                nested = true;
            }
        }
        nested.then(|| self.arena.intern(Kind::Record(fields.into_boxed_slice())))
    }

    /// Whether `e`, read as `ty`, is a member `nest_choice` reads again in
    /// each object type of a union it goes into: one holding arrays written
    /// empty (`nest_of`), or arrays written out, nothing else's to hold to
    /// a mutable array's variance.
    fn renested(&mut self, e: &Expression<'a>, ty: Ty) -> bool {
        self.nest_of(e, ty).is_some() || holds_written_array(e)
    }

    fn empty_nest(&mut self, expression: &Expression<'a>) -> Option<Ty> {
        let Expression::ArrayExpression(array) = expression.without_parentheses() else {
            return None;
        };
        let mut parts = Vec::with_capacity(array.elements.len());
        for element in &array.elements {
            parts.push(self.empty_nest(element.as_expression()?)?);
        }
        let elem = self.arena.union(parts);
        Some(self.arena.array(elem, false))
    }

    /// Whether `value` goes where `want` is, as TypeScript compares them by
    /// structure: what `takes` settles, and beside it an array, a primitive,
    /// a function or an object type where an object type is wanted by its
    /// members (`meets`), and a function where a function is wanted by
    /// `sig_meets`. A union goes where each of its parts does (`string |
    /// number[]` has a numeric `length`), into one of the parts of a union
    /// wanted.
    pub(super) fn fits(&mut self, want: Ty, value: Ty) -> bool {
        if want == value {
            return true;
        }
        if let Kind::Union(values) = self.arena.kind(value) {
            let values = values.clone();
            return values.iter().all(|&value| self.fits(want, value));
        }
        let wants = self.arena.parts(want).to_vec();
        if wants
            .iter()
            .any(|&part| self.compared_by_sig(part, value) || self.by_members(part, value))
        {
            return wants.into_iter().any(|part| self.fits_part(part, value));
        }
        // `takes` before the parts: a type parameter goes only where the
        // union wanted names it.
        self.takes_as(want, value, false)
            || wants.into_iter().any(|part| self.fits_part(part, value))
    }

    /// `fits`, of one part of what is wanted and one of what is given. Two
    /// functions are compared once a check, as `meets` compares object
    /// types: one taking two of another is no second comparison of those
    /// (`(a: F, b: F) => void`, nested, would double the work at each).
    fn fits_part(&mut self, want: Ty, value: Ty) -> bool {
        if self.compared_by_sig(want, value) {
            if let Some(&met) = self.met.get(&(want, value)) {
                return met;
            }
            self.met.insert((want, value), true);
            let met = self.sig_meets(want, value);
            self.met.insert((want, value), met);
            return met;
        }
        if self.by_members(want, value) {
            return self.meets(want, value);
        }
        if self.takes_as(want, value, false) {
            return true;
        }
        match (
            self.arena.kind(want).clone(),
            self.arena.kind(value).clone(),
        ) {
            // An array by its elements (`[[]]` is a `never[][]`, which
            // satisfies `{ length: number }[]`); a readonly one goes into
            // no mutable one.
            (
                Kind::Array {
                    elem: want,
                    readonly: kept,
                },
                Kind::Array {
                    elem: value,
                    readonly,
                },
            ) => (kept || !readonly) && self.fits(want, value),
            // A tuple by its elements, where an array is wanted by each,
            // where a tuple is by each at its place.
            (
                Kind::Array {
                    elem: want,
                    readonly: kept,
                },
                Kind::Tuple(tuple),
            ) => {
                (kept || !tuple.readonly) && tuple.elems.iter().all(|elem| self.fits(want, elem.ty))
            }
            (Kind::Tuple(want), Kind::Tuple(tuple)) => self.tuple_fits_part(&want, &tuple),
            (Kind::Record(_), _) => self.meets(want, value),
            _ => false,
        }
    }

    /// `fits_part` of the tuple `value` where the tuple `want` is: as many
    /// elements as it needs and no more than it takes, each fitting the
    /// one at its place, and one that may be missing only where that one
    /// may be.
    fn tuple_fits_part(&mut self, want: &Tuple, value: &Tuple) -> bool {
        if (!want.readonly && value.readonly) || !want.holds_count(value) {
            return false;
        }
        value.elems.iter().enumerate().all(|(at, elem)| {
            let Some(wanted) = want.place_of(at, value.elems.len()) else {
                return false;
            };
            (wanted.place != Slot::Required || elem.place == Slot::Required)
                && self.fits(wanted.ty, elem.ty)
        })
    }

    /// Whether `meets`, not `takes`, settles whether `value` goes where
    /// `want` is: an array, a tuple, a string, number or boolean where an
    /// object type is. `takes` lets any of their methods go where a
    /// function is wanted, where `meets` holds each to what it takes and
    /// gives (`push` gives a number, `toFixed` a string).
    fn by_members(&self, want: Ty, value: Ty) -> bool {
        matches!(
            (self.arena.kind(want), self.arena.kind(value)),
            (
                Kind::Record(_),
                Kind::Array { .. }
                    | Kind::Tuple(_)
                    | Kind::String
                    | Kind::Str(_)
                    | Kind::Template(_)
                    | Kind::Number
                    | Kind::Num(_)
                    | Kind::Boolean
                    | Kind::Bool(_)
            )
        )
    }

    /// Whether `given`, an array, goes where `target` is, of which a part
    /// is an object type: by `meets`, not `takes`, which lets any of the
    /// array's methods go where a function is wanted. None where `given`
    /// is no array or `target` no object type, which `takes` settles.
    pub(super) fn goes_by_members(&mut self, target: Ty, given: Ty) -> Option<bool> {
        let parts = self.arena.parts(target).to_vec();
        parts
            .iter()
            .any(|&part| self.by_members(part, given))
            .then(|| self.meets_some(target, given))
    }

    /// Whether `sig_meets`, not `takes`, settles whether `value` goes where
    /// `want` is: two functions that declare no type parameters. `takes`
    /// does not hold a rest parameter to what is wanted (hal-c2/ljos-ui#1521),
    /// and compares a return with an object type only where it is one.
    fn compared_by_sig(&self, want: Ty, value: Ty) -> bool {
        match (self.arena.kind(want), self.arena.kind(value)) {
            (Kind::Function(t), Kind::Function(s)) => {
                t.generics.is_empty() && s.generics.is_empty()
            }
            _ => false,
        }
    }

    /// Whether `value`, an array, a primitive, a function or an object
    /// type, meets the object type `record`, as TypeScript compares them by
    /// their members: each field `value` has (an array's `length` and
    /// `push`, a number's `toFixed`, a function's `length`, an object
    /// type's own) fits `value`'s own, each it lacks is optional, and a
    /// record whose fields are all optional, a weak type, shares one with
    /// it (TS2559), and a field it requires is no optional one of the
    /// value's. `null`, `undefined` and `unknown` meet none, not even `{}`. Every
    /// other value, and a `record` that is no record: `false`.
    fn meets(&mut self, record: Ty, value: Ty) -> bool {
        if let Some(&met) = self.met.get(&(record, value)) {
            return met;
        }
        // One met inside its own comparison is taken as met, as TypeScript
        // takes a comparison under way: what it is made of settles it.
        self.met.insert((record, value), true);
        let met = self.meets_fields(record, value);
        self.met.insert((record, value), met);
        met
    }

    /// Whether `value` goes where `want` is by `fits`: a check of its own,
    /// which `meets` compares each pair in once.
    fn meets_some(&mut self, want: Ty, value: Ty) -> bool {
        self.met.clear();
        self.fits(want, value)
    }

    /// `meets`, compared afresh.
    fn meets_fields(&mut self, record: Ty, value: Ty) -> bool {
        let Kind::Record(fields) = self.arena.kind(record).clone() else {
            return false;
        };
        // Before the fields: an object type with none (`{}`) is met by
        // every value but these, and by no `unknown`, which may be one of
        // them, as `takes` holds `{}` itself.
        if matches!(
            self.arena.kind(value),
            Kind::Undefined | Kind::Void | Kind::Null | Kind::Unknown
        ) {
            return false;
        }
        let mut shared = false;
        let tuple = match self.arena.kind(value) {
            Kind::Tuple(tuple) => Some((**tuple).clone()),
            _ => None,
        };
        for field in &fields {
            // A tuple has a member for each place before its rest: an
            // optional one goes only into an optional field.
            if let Some(tuple) = &tuple
                && !field.symbol
                && is_number_name(&field.name)
            {
                let held = field
                    .name
                    .parse::<usize>()
                    .ok()
                    .and_then(|at| tuple.member(at));
                match held {
                    Some((held, may_lack)) => {
                        if may_lack && !field.optional {
                            return false;
                        }
                        if !self.fits(field.ty, held) {
                            return false;
                        }
                        shared = true;
                    }
                    None if field.optional => {}
                    None => return false,
                }
                continue;
            }
            // An array has no member a number names: only an optional
            // field is let by, whatever its elements are (tsc takes a
            // `string[]` for `{ 1?: number; length: number }`).
            if matches!(self.arena.kind(value), Kind::Array { .. }) && is_number_name(&field.name) {
                if !field.optional {
                    return false;
                }
                continue;
            }
            // A symbol's member of what the library makes is compared as
            // `takes` compares it.
            if field.symbol && !matches!(self.arena.kind(value), Kind::Record(_)) {
                match self.symbol_takes(value, field) {
                    Some(true) => shared = true,
                    None if field.optional => {}
                    Some(false) | None => return false,
                }
                continue;
            }
            // A field the value may lack is not one it has, whatever
            // reading it gives (`{ a?: number }` is no `{ a: number |
            // undefined }`).
            if !field.optional && self.lacks_maybe(value, field) {
                return false;
            }
            match self.own_member(value, field) {
                Some(Own::Typed(member)) => {
                    // An optional field takes `undefined` (TypeScript
                    // without `exactOptionalPropertyTypes`), as an optional
                    // one of an object type given is.
                    let want = if field.optional {
                        self.arena.or(field.ty, Ty::UNDEFINED)
                    } else {
                        field.ty
                    };
                    if !self.member_takes(want, member) {
                        return false;
                    }
                    shared = true;
                }
                Some(Own::Inherited(member)) => {
                    let want = match field.optional {
                        true => self.arena.or(field.ty, Ty::UNDEFINED),
                        false => field.ty,
                    };
                    if !self.member_takes(want, member) {
                        return false;
                    }
                    shared |= !field.optional;
                }
                // DECISION: let by, as the checker cannot say whether the
                // value's own goes there; tsc may yet refuse it.
                Some(Own::Untyped) => shared = true,
                Some(Own::Missing) if field.optional => {}
                Some(Own::Missing) => return false,
                None => return false,
            }
        }
        shared || fields.is_empty()
    }

    /// What `value`'s member of `key`'s key is where `meets` compares
    /// `value` by its members: `None` for a value it does not compare so.
    fn own_member(&mut self, value: Ty, key: &Field) -> Option<Own> {
        use builtins::Primitive as P;
        let name = &*key.name;
        // A tuple's members are its array's, but for `length`, its count.
        let tuple = match self.arena.kind(value) {
            Kind::Tuple(tuple) => Some((tuple.length, tuple.array)),
            _ => None,
        };
        let (found, untyped) = match *self.arena.kind(value) {
            Kind::Tuple(_) => {
                let (length, array) = tuple.expect("a tuple");
                let found = match name {
                    "length" => Some(length),
                    _ => builtins::array_member(&mut self.arena, array, name),
                };
                (found, &[][..])
            }
            Kind::Array { .. } => (
                builtins::array_member(&mut self.arena, value, name),
                &[][..],
            ),
            Kind::String | Kind::Str(_) | Kind::Template(_) => (
                builtins::primitive_member(&mut self.arena, value, P::String, name),
                builtins::STRING_UNTYPED,
            ),
            Kind::Number | Kind::Num(_) => (
                builtins::primitive_member(&mut self.arena, value, P::Number, name),
                &[][..],
            ),
            Kind::Boolean | Kind::Bool(_) => (
                builtins::primitive_member(&mut self.arena, value, P::Boolean, name),
                &[][..],
            ),
            Kind::Function(_) | Kind::Method(..) => (
                builtins::function_member(&mut self.arena, name),
                builtins::FUNCTION_UNTYPED,
            ),
            Kind::Record(_) => (self.field_of(value, key), &[][..]),
            Kind::Map { .. } => (builtins::map_member(&mut self.arena, value, name), &[][..]),
            Kind::Promise(_) => (web::promise_member(&mut self.arena, value, name), &[][..]),
            Kind::Generator { .. } => (None, builtins::GENERATOR_UNTYPED),
            _ => return None,
        };
        // Of an object type wanted whose fields are all optional a function
        // shares none, and a boolean its `valueOf` alone, as lib declares
        // them.
        let kind = self.arena.kind(value);
        let function = matches!(kind, Kind::Function(_) | Kind::Method(..));
        let shares = !function && !matches!(kind, Kind::Boolean | Kind::Bool(_));
        let array = matches!(kind, Kind::Array { .. } | Kind::Tuple(_));
        if key.symbol {
            return Some(found.map_or(Own::Missing, Own::Typed));
        }
        if name == "valueOf"
            && found.is_none()
            && let Some(own) = self.arena.value_of(value)
        {
            return Some(Own::Typed(own));
        }
        let given = self.arena.object_given(name);
        Some(match (found, given) {
            (Some(member), _) if shares => Own::Typed(member),
            (Some(member), _) => Own::Inherited(member),
            (None, Some(member)) if array && matches!(name, "toString" | "toLocaleString") => {
                Own::Typed(member)
            }
            (None, Some(member)) => Own::Inherited(member),
            (None, None) if function && untyped.contains(&name) => Own::Inherited(Ty::ERROR),
            (None, None) if untyped.contains(&name) || builtins::OBJECT_UNTYPED.contains(&name) => {
                Own::Untyped
            }
            (None, None) => Own::Missing,
        })
    }

    /// The field of `key`'s key in the object type `value`, as
    /// `own_member` gives it: an optional one may be `undefined`. A
    /// symbol's member is no string key spelt like it.
    fn field_of(&mut self, value: Ty, key: &Field) -> Option<Ty> {
        if !matches!(self.arena.kind(value), Kind::Record(_)) {
            return None;
        }
        let field = self.arena.same_field(value, key)?;
        let (ty, optional) = (field.ty, field.optional);
        Some(match optional {
            true => self.arena.or(ty, Ty::UNDEFINED),
            false => ty,
        })
    }

    /// Whether the object type `value` declares `key`'s key optional.
    fn lacks_maybe(&self, value: Ty, key: &Field) -> bool {
        match self.arena.kind(value) {
            Kind::Record(_) => self
                .arena
                .same_field(value, key)
                .is_some_and(|field| field.optional),
            _ => false,
        }
    }

    /// Whether `ty` holds an empty array's own `never[]`: is one, an array
    /// of one, an object type with one in a field, or a union with one.
    fn holds_empty_array(&self, ty: Ty) -> bool {
        self.holds_empty_unseen(ty, &mut HashSet::new())
    }

    /// `holds_empty_array`, of a type not in `seen`. A type seen before
    /// held none, or the walk would have stopped there: an object type
    /// naming another twice (`{ a: R; b: R }`, nested) is walked once.
    fn holds_empty_unseen(&self, ty: Ty, seen: &mut HashSet<Ty>) -> bool {
        if !seen.insert(ty) {
            return false;
        }
        self.arena
            .parts(ty)
            .iter()
            .any(|&part| match self.arena.kind(part) {
                Kind::Array { elem, .. } => {
                    *elem == Ty::NEVER || self.holds_empty_unseen(*elem, seen)
                }
                Kind::Tuple(tuple) => tuple
                    .elems
                    .iter()
                    .any(|elem| self.holds_empty_unseen(elem.ty, seen)),
                Kind::Record(fields) => fields
                    .iter()
                    .any(|field| self.holds_empty_unseen(field.ty, seen)),
                _ => false,
            })
    }

    /// What a literal that keeps its own type as `keep` says holds where
    /// `want` stands, a value of `ty`.
    fn kept(&mut self, ty: Ty, want: Option<Ty>, keep: Keep) -> Ty {
        match (want, keep) {
            (Some(Ty::UNKNOWN), Keep::Infer) => ty,
            _ => self.widen_unwanted(ty, want),
        }
    }

    /// `ty`, a value written where `want` is, with each literal of a
    /// primitive widened where `want` has no literal of that primitive, as
    /// TypeScript keeps a literal only where a literal type of its kind is
    /// wanted: `"a"` stays `"a"` given `"a" | "b"`, and `true` given
    /// `boolean`, which is `true | false`, but `1` is a `number` given
    /// `number`. An object or array is left as it is, its members already
    /// so where it was written; where nothing is wanted, all widen.
    fn widen_unwanted(&mut self, ty: Ty, want: Option<Ty>) -> Ty {
        let Some(want) = want else {
            return self.arena.widen(ty);
        };
        let wanted = self.arena.members(want);
        let has =
            |literal: fn(&Kind) -> bool| wanted.iter().any(|&part| literal(self.arena.kind(part)));
        let (bools, nums, strs) = (
            has(|k| matches!(k, Kind::Bool(_) | Kind::Boolean)),
            has(|k| matches!(k, Kind::Num(_))),
            // A template wants the strings of it, as tsc keeps a literal
            // where a template literal type is wanted.
            has(|k| matches!(k, Kind::Str(_) | Kind::Template(_))),
        );
        let parts: Vec<Ty> = self.arena.parts(ty).to_vec();
        let parts = parts
            .into_iter()
            .map(|part| match self.arena.kind(part) {
                Kind::Bool(_) if !bools => Ty::BOOLEAN,
                Kind::Num(_) if !nums => Ty::NUMBER,
                Kind::Str(_) if !strs => Ty::STRING,
                _ => part,
            })
            .collect::<Vec<_>>();
        self.arena.union(parts)
    }

    /// Whether `member`, a value's own, goes where `want` is by `fits`: a
    /// built-in method as the function it is as a value
    /// (`builtins::value_sig`), as `member_one` reads it, by what it takes
    /// and gives, which `takes` does not compare (hal-c2/ljos-ui#1521).
    /// `map`, `reduce` and `filter` are lib's generic functions there, so
    /// that `{ map: (f: (x: number) => string) => number[] }` is no
    /// `number[]`'s.
    fn member_takes(&mut self, want: Ty, member: Ty) -> bool {
        let member = match *self.arena.kind(member) {
            Kind::Method(receiver, method) => {
                match builtins::value_sig(&mut self.arena, receiver, method) {
                    Some(sig) => self.arena.function(sig),
                    None => member,
                }
            }
            _ => member,
        };
        self.fits(want, member)
    }

    /// Whether the function `member` goes where the function `want` is, as
    /// TypeScript compares a method: each parameter either way, a rest
    /// parameter against every one wanted past those `member` names and
    /// the rest wanted (`concat`'s items are no `number`), and what it
    /// gives by `fits` where `want` gives anything but `void` (`slice`
    /// gives a `never[]`, which meets `{ length: number }`). Neither
    /// declares type parameters (`compared_by_sig`).
    fn sig_meets(&mut self, want: Ty, member: Ty) -> bool {
        let (Kind::Function(t), Kind::Function(s)) = (
            self.arena.kind(want).clone(),
            self.arena.kind(member).clone(),
        ) else {
            return false;
        };
        let params = s.params.iter().enumerate().all(|(at, given)| {
            match t.params.get(at).map(|p| p.ty).or(t.rest) {
                Some(wanted) => self.either_way(given.ty, wanted),
                None => given.optional,
            }
        });
        let rest = s.rest.is_none_or(|given| {
            let past = t.params.iter().skip(s.params.len()).map(|p| p.ty);
            past.chain(t.rest)
                .all(|wanted| self.either_way(given, wanted))
        });
        // A wanted guard is compared as `takes` compares it.
        params
            && rest
            && (t.ret == Ty::VOID
                || (self.fits(t.ret, s.ret)
                    && match (t.guard, s.guard) {
                        (None, _) => true,
                        (Some(_), _) if s.ret == Ty::ERROR => true,
                        (Some(_), None) => false,
                        (Some(want), Some(given)) => {
                            want.asserts == given.asserts
                                && want.param == given.param
                                && self.fits(want.ty, given.ty)
                        }
                    }))
    }

    /// Whether a method's parameter of type `given` goes where one of type
    /// `wanted` is: either way, as TypeScript compares a method's.
    fn either_way(&mut self, given: Ty, wanted: Ty) -> bool {
        self.fits(given, wanted) || self.fits(wanted, given)
    }

    /// Reports a value written at `span`, of type `given`, said to satisfy
    /// `target`, that does not (TypeScript's TS1360). The value keeps its
    /// own type and goes into no place of `target`'s, so it is held to
    /// what it is, not to what writing into it could break: a mutable
    /// array by its elements and a method by its parameters either way,
    /// and a readonly member is no matter.
    ///
    /// `checked` is what the check holds to `target`: `given`, the value's
    /// own type, but for an array in it read as a tuple, which is the
    /// object type it fits there (`tuples_as_objects`).
    fn check_satisfies(&mut self, target: Ty, checked: Ty, given: Ty, span: Span) {
        let taken = match self.goes_by_members(target, checked) {
            Some(met) => met,
            None => self.takes_as(target, checked, false),
        };
        if taken || self.names_a_state(target, checked) || self.meets_some(target, checked) {
            return;
        }
        let (mut want, mut got) = (self.word(target), self.word(given));
        // As `check_assign` says them: written out where words say nothing,
        // where that stays short: a function taking three of another,
        // nested, is three times as long written out at each level.
        if (want == got || self.has_literal(target))
            && self.written_short(target)
            && self.written_short(given)
        {
            let display = |ty| format!("`{}`", self.arena.display(ty, &|o| self.obj_name(o)));
            (want, got) = (display(target), display(given));
        }
        let message = match self.field_refused(target, checked) {
            Some((field, wanted, Some(found))) => {
                // A literal is what fails where a literal or a template is
                // wanted, so it is said as itself, as `check_assign` does.
                let exact = self.has_literal(wanted)
                    || self
                        .arena
                        .members(wanted)
                        .into_iter()
                        .any(|part| matches!(self.arena.kind(part), Kind::Template(_)));
                let found = if exact && self.has_literal(found) && self.written_short(found) {
                    format!("`{}`", self.arena.display(found, &|o| self.obj_name(o)))
                } else {
                    self.word(found)
                };
                format!(
                    "this is to satisfy {want}; its `{field}` is {found}, not {}",
                    self.word(wanted)
                )
            }
            Some((field, _, None)) => {
                format!("this is to satisfy {want}; it has no `{field}`")
            }
            None => format!("this is to satisfy {want}; it is {got}"),
        };
        self.report(Code::TsAssignType, message, span);
    }

    /// Whether `ty` written out stays within a message's length
    /// (`Arena::written_short`).
    fn written_short(&self, ty: Ty) -> bool {
        self.arena.written_short(ty)
    }

    /// The keys of an index signature, each of a union of them. One that
    /// can be none is said at the key's name, as tsc says it, and left out,
    /// so that the rest of the object type is still held: tsc's TS1337 of a
    /// literal or a type parameter, else its TS1268. None where the key is
    /// already said or not typed here, which lets the object type by.
    pub(super) fn signature_keys(
        &mut self,
        signature: &TSIndexSignature<'a>,
    ) -> Option<Vec<IndexKey>> {
        let written = &signature.parameter.type_annotation.type_annotation;
        let key = self.annot(written);
        let generic = self.generic_key(written);
        let mut keys = Vec::new();
        let (mut literal, mut other) = (generic, key == Ty::NEVER);
        for part in self.arena.members(key) {
            match self.arena.kind(part) {
                // DECISION: an intersection may be a key to tsc (`string &
                // { brand: "id" }`); here it lets the object type by.
                Kind::Error | Kind::Meet(_) if generic => {}
                Kind::Error | Kind::Meet(_) => return None,
                Kind::Str(_) | Kind::Num(_) => literal = true,
                Kind::Param { .. } | Kind::Enum { .. } | Kind::Key { .. } => literal = true,
                _ => other |= !self.arena.index_keys_of(part, &mut keys),
            }
        }
        if !literal && !other {
            return Some(keys);
        }
        let message = if literal {
            let (key, value) = (
                self.text(written.span()),
                self.text(signature.type_annotation.type_annotation.span()),
            );
            let record = match signature.readonly {
                true => format!("Readonly<Record<{key}, {value}>>"),
                false => format!("Record<{key}, {value}>"),
            };
            format!(
                "an index signature's key is no literal and no type parameter: write `{record}`, which has a member for each"
            )
        } else {
            format!(
                "an index signature's key is `string`, `number`, `symbol` or a template literal type; this is {}",
                self.word(key)
            )
        };
        // `k` of `[k: "a" | "b"]`.
        self.report(Code::TsForbidden, message, signature.parameter.span);
        // A key of a type parameter is typed as what lets anything by, or
        // as wider than what a call puts there, so it indexes nothing.
        if generic {
            keys.clear();
        }
        Some(keys)
    }

    /// Whether the key `written` of an index signature waits for a type
    /// parameter: one itself, `keyof` one, or one in a template or in a
    /// case (`Uppercase<T>`), one that is let by too. In a union with
    /// `string`, tsc takes a template or a case into the `string`.
    fn generic_key(&self, written: &TSType<'a>) -> bool {
        match written {
            TSType::TSParenthesizedType(inner) => self.generic_key(&inner.type_annotation),
            TSType::TSTypeOperatorType(operator) => self.generic_key(&operator.type_annotation),
            TSType::TSTemplateLiteralType(template) => {
                template.types.iter().any(|hole| self.generic_key(hole))
            }
            TSType::TSUnionType(union) => {
                let string = union
                    .types
                    .iter()
                    .any(|part| matches!(part, TSType::TSStringKeyword(_)));
                union.types.iter().any(|part| {
                    if string {
                        self.param_named(part).is_some()
                    } else {
                        self.generic_key(part)
                    }
                })
            }
            TSType::TSTypeReference(reference) => {
                let cased = matches!(&reference.type_name,
                    TSTypeName::IdentifierReference(id) if Case::of(id.name.as_str()).is_some());
                self.param_named(written).is_some()
                    || cased
                        && reference.type_arguments.as_ref().is_some_and(|arguments| {
                            arguments.params.iter().any(|of| self.generic_key(of))
                        })
            }
            _ => false,
        }
    }

    /// The keys the type `key` of an index signature, or of `Record<K, V>`,
    /// says, into `keys`: `string`, `number`, `symbol`, a template literal
    /// type, a string or number literal, and unions of them, whether
    /// written so or named by an alias. False for any other key, which the
    /// checker does not type.
    pub(super) fn index_keys(&mut self, key: &TSType<'a>, keys: &mut Vec<IndexKey>) -> bool {
        let ty = self.annot(key);
        self.arena.index_keys_of(ty, keys)
    }

    /// The type of a template literal: of a type where `lenient` is false,
    /// else of a value. Its texts are `texts`, one more than `holes`; each
    /// hole is the strings its type makes, a union one pattern for each of
    /// its members (`` `${"a" | "b"}-x` `` is `"a-x" | "b-x"`), and none
    /// for `never`. A value's hole of a type no template takes is any
    /// string; a type's is said, as tsc's TS2322, and lets the template by.
    /// A type parameter whose constraint holds only what a hole takes is a
    /// hole of its own (`` `k${T}` ``), and so is a string that is of
    /// another type too. A hole that is an error lets the template by, and
    /// the holes after one that does not fit are still checked. A hole of
    /// `never` makes the template `never`, however many patterns the holes
    /// before it make. A type of more than `MOST_PATTERNS` patterns is said
    /// at `span`, as tsc's TS2590; a value's is a string.
    fn templated(
        &mut self,
        texts: &[Cow<'a, str>],
        holes: Vec<Hole>,
        lenient: bool,
        span: Span,
    ) -> Ty {
        let written = |text: &str| vec![vec![Piece::Text(text.into())]];
        let mut parts: Vec<Vec<Vec<Piece>>> = vec![written(&texts[0])];
        // tsc says each hole that does not fit, so one does not stop the rest.
        let mut unfit = false;
        for (hole, text) in holes.into_iter().zip(&texts[1..]) {
            let options = match hole {
                Hole::BigInt => vec![vec![Piece::BigInt]],
                Hole::Of(ty, span) => match self.arena.hole_options(ty, lenient) {
                    Ok(options) => options,
                    Err(why) => {
                        unfit = true;
                        if let Unfit::Misfit = why {
                            let word = self.word(ty);
                            self.report(
                                Code::TsAssignType,
                                format!(
                                    "a template's hole is a string, a number, a bigint, a \
                                     boolean, null or undefined; this is {word}"
                                ),
                                span,
                            );
                        }
                        continue;
                    }
                },
            };
            parts.push(options);
            parts.push(written(text));
        }
        if unfit {
            return Ty::ERROR;
        }
        match self.arena.templates(parts) {
            Ok(ty) => ty,
            Err(_) if lenient => Ty::STRING,
            Err(made) => {
                self.too_many(made, span);
                Ty::ERROR
            }
        }
    }

    /// The member a computed key of an object type names: a well-known
    /// symbol's, as `[Symbol.dispose]`, by its name in a record.
    pub(super) fn symbol_key(&self, key: &PropertyKey<'a>) -> Option<&'static str> {
        let PropertyKey::StaticMemberExpression(member) = key else {
            return None;
        };
        let name = self.symbol_member(&member.object, &member.property)?;
        SYMBOLS
            .iter()
            .find(|(symbol, ..)| *symbol == name)
            .map(|(_, field, _)| *field)
            .or_else(|| {
                WELL_KNOWN.into_iter().find(|field| {
                    let symbol = field.strip_prefix("[Symbol.");
                    symbol.and_then(|symbol| symbol.strip_suffix(']')) == Some(name)
                })
            })
    }

    /// What tsc's TS2411 says of the member `field` where one of the index
    /// signatures `covering` it does not take its type; None where each does.
    pub(super) fn misfit(
        &mut self,
        field: &Field,
        covering: Vec<(String, Index)>,
    ) -> Option<String> {
        let (key, index) = covering
            .into_iter()
            .find(|(_, index)| !self.takes(index.value, field.ty))?;
        let (want, got) = {
            let want = self.word(index.value);
            self.told_apart(index.value, want, field.ty)
        };
        Some(format!(
            "`{}` is {got}, and every {key} key of this object type is {want}",
            field.name
        ))
    }

    /// `pattern` as a message writes it, between backticks.
    pub(super) fn pattern_text(&self, pattern: &Pattern) -> String {
        self.arena.pattern_text(pattern, &|o| self.obj_name(o))
    }

    /// The keys of an index signature as a message writes them.
    pub(super) fn keys_text(&self, keys: &Keys<'_>) -> String {
        match keys {
            Keys::String => "string".into(),
            Keys::Number => "number".into(),
            Keys::Symbol => "symbol".into(),
            Keys::Pattern(pattern) => self.pattern_text(pattern),
        }
    }

    /// The keys `key` writes an index signature with, as `keys_text` says
    /// them; None for a member's name.
    pub(super) fn index_key_text(&self, key: &IndexKey) -> Option<String> {
        Some(self.keys_text(&match key {
            IndexKey::String => Keys::String,
            IndexKey::Number => Keys::Number,
            IndexKey::Symbol => Keys::Symbol,
            IndexKey::Pattern(pattern) => Keys::Pattern(pattern),
            IndexKey::Literal(_) | IndexKey::Numeral(_) => return None,
        }))
    }

    /// The index signatures of `indexed` that cover the member `field`, each
    /// by the key it is written with, as tsc's TS2411 holds a member to every
    /// one of them: a symbol's to the symbol one, a string's to the number
    /// one where it names a number, each pattern it is of (`Pattern::holds`),
    /// and the string one.
    pub(super) fn covering(&self, indexed: &Indexed, field: &Field) -> Vec<(String, Index)> {
        if field.symbol {
            return indexed
                .symbol
                .map(|index| ("symbol".to_string(), index))
                .into_iter()
                .collect();
        }
        let numbered = indexed.number.filter(|_| is_number_name(&field.name));
        let patterns = indexed
            .patterns
            .iter()
            .filter(|(pattern, _)| pattern.holds(field))
            .map(|(pattern, index)| (self.pattern_text(pattern), *index));
        let mut covering: Vec<(String, Index)> = patterns
            .chain(numbered.map(|index| ("number".to_string(), index)))
            .chain(indexed.string.map(|index| ("string".to_string(), index)))
            .collect();
        // tsc says each that does not take the member, by the text it says
        // it in; the first of those is the one said here.
        covering.sort_by(|(a, _), (b, _)| a.cmp(b));
        covering
    }

    /// Reports each member of an object type that its index signature
    /// does not take (tsc's TS2411), and each index signature a wider one
    /// does not take (TS2413), at the narrower one.
    pub(super) fn index_members_fit(
        &mut self,
        indexed: &Indexed,
        spans: &[Span],
        index_spans: &[(String, Span)],
    ) {
        for (field, span) in indexed.fields.iter().zip(spans) {
            if let Some(message) = self.misfit(field, self.covering(indexed, field)) {
                self.report(Code::TsAssignType, message, *span);
            }
        }
        let keyed = indexed.keyed_indexes();
        let mut found = Vec::new();
        for (narrow, narrow_index) in &keyed {
            let name = self.keys_text(narrow);
            let Some(span) = index_spans
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, span)| *span)
            else {
                continue;
            };
            for (wide, wide_index) in &keyed {
                if wide.holds(narrow) {
                    found.extend(self.index_misfit(
                        (narrow, *narrow_index),
                        (wide, *wide_index),
                        span,
                    ));
                }
            }
        }
        self.say_index_misfits(found);
    }

    /// What tsc's TS2413 says of the index signature `narrow` where the
    /// wider one `wide` does not take its type, at `span`; None where it
    /// does.
    pub(super) fn index_misfit(
        &mut self,
        (narrow, narrow_index): (&Keys<'_>, Index),
        (wide, wide_index): (&Keys<'_>, Index),
        span: Span,
    ) -> Option<IndexMisfit> {
        if self.takes(wide_index.value, narrow_index.value) {
            return None;
        }
        let (want, got) = {
            let want = self.word(wide_index.value);
            self.told_apart(wide_index.value, want, narrow_index.value)
        };
        let shown = |ty| self.arena.display(ty, &|o| self.obj_name(o));
        let (narrow, wide) = (self.keys_text(narrow), self.keys_text(wide));
        let order = format!(
            "'{narrow}' index type '{}' is not assignable to '{wide}' index type '{}'.",
            shown(narrow_index.value),
            shown(wide_index.value),
        );
        Some(IndexMisfit {
            span,
            order,
            message: format!(
                "a {narrow} key of this object type is {got}, and every {wide} key is {want}: a {narrow} key is a {wide} key too"
            ),
        })
    }

    /// Reports the first of `found` at each place, as tsc orders what it
    /// says at one place: by its own text, so a template's key comes before
    /// `number`'s and `number`'s before `string`'s.
    pub(super) fn say_index_misfits(&mut self, mut found: Vec<IndexMisfit>) {
        found.sort_by(|a, b| {
            let place = |misfit: &IndexMisfit| (misfit.span.start, misfit.span.end);
            (place(a), &a.order).cmp(&(place(b), &b.order))
        });
        found.dedup_by_key(|misfit| misfit.span);
        for misfit in found {
            self.report(Code::TsAssignType, misfit.message, misfit.span);
        }
    }
}

/// An index signature a wider one does not take.
pub(super) struct IndexMisfit {
    span: Span,
    /// The text tsc says of it, which it orders its findings by.
    order: String,
    message: String,
}

/// What a call or a wanted function gives for a type parameter.
#[derive(Clone, PartialEq)]
pub(super) enum Given {
    /// A type the checker has.
    Ty(Ty),
    /// What a template's hole read, which `infer` makes no type of.
    Made(Kind),
}

/// The template of `pieces` as `infer` gives it.
fn given_template(pieces: Vec<Piece>) -> Given {
    match Pattern::normal(pieces) {
        Ok(pattern) => Given::Made(Kind::Template(pattern)),
        Err(Normal::Text(text)) => Given::Made(Kind::Str(text)),
        Err(Normal::String) => Given::Ty(Ty::STRING),
    }
}

/// The type a template's hole is of, where the checker has one alone: not
/// for a bigint's or a cased one.
fn hole_type(hole: &Piece) -> Option<Ty> {
    match hole {
        Piece::String => Some(Ty::STRING),
        Piece::Number => Some(Ty::NUMBER),
        Piece::Hole(of) => Some(*of),
        Piece::Text(_) | Piece::BigInt | Piece::Cased(..) => None,
    }
}

/// A hole of a template literal: of a type, or `${bigint}`, which the
/// checker has no type of.
enum Hole {
    /// A hole's type, and where it is written.
    Of(Ty, Span),
    BigInt,
}

/// What a write to a member meets, the most open first: an intersection's
/// is the first of its types', and a union's the last.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Write {
    Open,
    /// An index signature that is readonly.
    FixedKeys,
    /// A member that is readonly.
    Fixed,
}

/// What a value's own member is, as `meets` compares it.
enum Own {
    Typed(Ty),
    /// A member the value has as any value does, and not of its own type's:
    /// it is compared, but an object type whose fields are all optional
    /// shares nothing by it (tsc's TS2559).
    Inherited(Ty),
    /// TypeScript's library has it; the checker has no type for it.
    Untyped,
    Missing,
}

/// The name a parameter or declarator is written with, for a message.
fn pattern_name<'a>(pattern: &BindingPattern<'a>) -> &'a str {
    match pattern {
        BindingPattern::BindingIdentifier(id) => id.name.as_str(),
        BindingPattern::AssignmentPattern(assignment) => pattern_name(&assignment.left),
        _ => "this",
    }
}

/// Whether `e` is an array written in place, or one `as const`, which
/// TypeScript reads as a tuple where a generic's type parameter takes it;
/// `Some(true)` where it is `[]`.
pub(super) fn written_in_place(e: &Expression<'_>) -> Option<bool> {
    match e.without_parentheses() {
        Expression::ArrayExpression(array) => Some(array.elements.is_empty()),
        Expression::TSAsExpression(e) if is_const(&e.type_annotation) => {
            written_in_place(&e.expression)
        }
        _ => None,
    }
}

/// The texts a template writes between its holes, each as it reads: `None`
/// where one is written as no string can be, `\u{`, which only a tag reads.
fn cooked<'a>(quasis: &[TemplateElement<'a>]) -> Option<Vec<Cow<'a, str>>> {
    quasis
        .iter()
        .map(|quasi| Some(quasi.value.cooked?.exact()))
        .collect()
}

/// Whether `e` is only text written in place: a string or a template, or a
/// choice of them.
fn is_written_text(e: &Expression<'_>) -> bool {
    match e.without_parentheses() {
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => true,
        Expression::ConditionalExpression(e) => {
            is_written_text(&e.consequent) && is_written_text(&e.alternate)
        }
        _ => false,
    }
}

/// What an iterable's items are, as `Checker::iterated` reads them.
enum Items {
    /// Of this type.
    Of(Ty),
    /// Unknown: a part is a value already reported.
    Error,
    /// None: a part is no iterable.
    Not,
}

/// `as const`, which asserts nothing the value is not.
/// Where tsc says a call's arguments are too few: the name it calls, a
/// member's own (`resolve` of `Promise.resolve()`), else what it calls.
fn call_name(call: &CallExpression<'_>) -> Span {
    match &call.callee {
        Expression::StaticMemberExpression(member) => member.property.span,
        callee => callee.span(),
    }
}

/// Where the parameters start of `argument`, a function written there that
/// writes no return type: a return type written is what it gives.
fn returns_unsaid(argument: Option<&Argument<'_>>) -> Option<u32> {
    match argument?.as_expression()?.without_parentheses() {
        Expression::ArrowFunctionExpression(arrow) => arrow
            .return_type
            .is_none()
            .then_some(arrow.params.span.start),
        Expression::FunctionExpression(function) => function
            .return_type
            .is_none()
            .then_some(function.params.span.start),
        _ => None,
    }
}

/// What the callback `argument` is given at `from` and after, where lib
/// says `any`: the error, which lets by, where it writes what that is, and
/// `unknown` where it does not.
fn any_params(argument: Option<&Argument<'_>>, from: usize) -> Vec<Ty> {
    let callback = argument
        .and_then(|argument| argument.as_expression())
        .map(|callback| callback.without_parentheses());
    let params = match callback {
        Some(Expression::ArrowFunctionExpression(arrow)) => &arrow.params,
        Some(Expression::FunctionExpression(function)) => &function.params,
        _ => return Vec::new(),
    };
    let written = params.items.iter().skip(from);
    written
        .map(|param| match param.type_annotation {
            Some(_) => Ty::ERROR,
            None => Ty::UNKNOWN,
        })
        .collect()
}

/// Where tsc says arguments are too many: from the first past the `count`
/// a function takes to the last.
fn past(arguments: &[Argument<'_>], count: usize) -> Span {
    match (arguments.get(count), arguments.last()) {
        (Some(first), Some(last)) => Span::new(first.span().start, last.span().end),
        _ => Span::default(),
    }
}

/// The type arguments written, without their brackets, where tsc says
/// they are not as many as a function declares.
fn listed_span(written: &TSTypeParameterInstantiation<'_>) -> Span {
    match (written.params.first(), written.params.last()) {
        (Some(first), Some(last)) => Span::new(first.span().start, last.span().end),
        _ => written.span,
    }
}

pub(super) fn is_const(annotation: &TSType<'_>) -> bool {
    matches!(annotation, TSType::TSTypeReference(reference)
        if matches!(&reference.type_name, TSTypeName::IdentifierReference(id) if id.name == "const"))
}

/// The number a written `-1` or `+1` is: the one unary form TypeScript
/// gives a literal type.
pub(super) fn signed_literal(operator: UnaryOperator, argument: &Expression<'_>) -> Option<f64> {
    let Expression::NumericLiteral(n) = argument else {
        return None;
    };
    match operator {
        UnaryOperator::UnaryNegation => Some(-n.value),
        UnaryOperator::UnaryPlus => Some(n.value),
        _ => None,
    }
}

/// The truth `e` always has, where its text says: `true`, `(x = v, true)`.
pub(super) fn constant(e: &Expression<'_>) -> Option<bool> {
    match e.without_parentheses() {
        Expression::BooleanLiteral(b) => Some(b.value),
        Expression::SequenceExpression(sequence) => sequence.expressions.last().and_then(constant),
        _ => None,
    }
}

/// The function `statement` declares, exported or not.
fn declared_function<'s, 'a>(statement: &'s Statement<'a>) -> Option<&'s Function<'a>> {
    match statement {
        Statement::FunctionDeclaration(function) => Some(function),
        Statement::ExportDeclaration(export) => match &export.declaration {
            ljos_syntax::js::Declaration::FunctionDeclaration(function) => Some(function),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `e` is an array written in place, or an object literal with a
/// member that holds one.
fn holds_written_array(e: &Expression<'_>) -> bool {
    match e.without_parentheses() {
        Expression::ArrayExpression(_) => true,
        Expression::ObjectExpression(object) => {
            members(object).any(|member| member.given.value().is_some_and(holds_written_array))
        }
        _ => false,
    }
}
