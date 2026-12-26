//! What an object literal makes of the values spread into it.
//!
//! A literal is read as the object types it may make: one, unless a value of
//! a union is spread into it, which makes one of each of the union's types.
//! What a type parameter stands for is known only where it is called, so the
//! members written on each side of one stay beside it, as TypeScript's
//! `{ c: number } & T & { b: number }` of `{ c: 1, ...value, b: 1 }`.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use ljos_front::TypeOracle;
use ljos_syntax::{
    GetSpan, Span,
    js::{Expression, SpreadElement},
};

use super::members::{Member, Members};
use super::ty::{Arena, Field, Global, Index, Indexed, Kind, Pattern, Place, Ty};
use super::{Checker, builtins};
use crate::Code;

/// How many object types one literal may make before it is let by.
// DECISION: tsc says TS2590 past a hundred thousand; this is far past what is
// written, and keeps the time and memory of reading one small.
const MOST: usize = 10_000;

/// A member of an object literal holding arrays written empty (`nest_of`) or
/// written out (`renested`): its key, the value written, the type it was read
/// as, and the types of the members spreads after it may give it beside.
#[derive(Clone)]
pub(super) struct Nested<'e, 'a> {
    pub(super) name: Box<str>,
    pub(super) symbol: bool,
    pub(super) value: &'e Expression<'a>,
    pub(super) read: Ty,
    pub(super) beside: Vec<Ty>,
}

/// The members a literal writes that no spread has overwritten yet, by name,
/// a symbol's apart: where a spread that always writes one again says so, and
/// where the key written last starts.
#[derive(Default)]
pub(super) struct Written([HashMap<Box<str>, (Span, u32)>; 2]);

impl Written {
    pub(super) fn insert(&mut self, name: &str, symbol: bool, at: (Span, u32)) {
        self.0[usize::from(symbol)].insert(name.into(), at);
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(HashMap::is_empty)
    }
}

/// What spreading a value of one type gives.
enum Spread {
    /// Nothing: `undefined`, `false`, an `object` of no known members.
    Nothing,
    /// The members of the object type, which is this one where nothing else
    /// is written beside it.
    Members(Ty, Indexed),
    /// What a type parameter stands for, or an intersection with one in it.
    Generic(Ty),
    /// What the checker does not say of a value of the library's.
    Untold,
}

/// One of the object types a literal makes, as far as it is read.
#[derive(Clone)]
pub(super) struct Making<'e, 'a> {
    /// The types up to the last type parameter spread.
    before: Vec<Ty>,
    /// The members after it.
    members: Members<Nested<'e, 'a>>,
    indexes: Indexed,
    /// Whether anything was written or spread after it.
    begun: bool,
    /// The type of a value spread right after it, while nothing follows:
    /// tsc keeps that type itself, `readonly` members and all.
    alone: Option<Ty>,
}

impl<'e, 'a> Making<'e, 'a> {
    pub(super) fn new() -> Self {
        Making {
            before: Vec::new(),
            members: Members::default(),
            indexes: Indexed::default(),
            begun: false,
            alone: None,
        }
    }

    /// Whether a type parameter's value was spread into it.
    pub(super) fn is_generic(&self) -> bool {
        !self.before.is_empty()
    }

    /// Adds a member written.
    pub(super) fn write(&mut self, field: Field, nested: Option<Nested<'e, 'a>>) {
        self.begun = true;
        self.alone = None;
        // A member written beside a spread has no index signature to meet
        // the spread's, so the object has none, as tsc's `{ ...dict, bad:
        // "x" }` is `{ bad: string }`.
        self.indexes = Indexed::default();
        // A member written again replaces the one before it, one a spread
        // gave too: the one of its key, which a symbol's text is not.
        self.members.take(&field.name, field.symbol);
        self.members.push(Member { field, nested });
    }

    fn spread(&mut self, arena: &mut Arena, spread: &Spread) {
        match spread {
            Spread::Nothing | Spread::Untold => {}
            Spread::Members(ty, members) => self.add(arena, *ty, members),
            Spread::Generic(ty) => {
                // An array written empty before it keeps the type it was
                // read as: no object type wanted is chosen by it.
                self.close(arena);
                let parts = match arena.met_parts(*ty) {
                    Some(parts) => parts.to_vec(),
                    None => vec![*ty],
                };
                // What comes after `T & { a: 1 }` goes into its `{ a: 1 }`.
                if let [rest @ .., last] = parts.as_slice()
                    && let Some(members) = arena.indexed(*last)
                {
                    self.before.extend(rest);
                    self.add(arena, *last, &members);
                } else {
                    self.before.extend(parts);
                }
            }
        }
    }

    /// Adds the members of the object type `ty`, as TypeScript does: a
    /// required member replaces one before it, an optional one may leave it,
    /// so it is either type.
    ///
    /// The object keeps an index signature only where each spread has one of
    /// its key, as tsc's spread does: the first spread's own, which each
    /// after it meets.
    ///
    /// A member holding arrays written empty (`Nested`) that the spread
    /// replaces is no longer the one written, and one it may leave is either
    /// type: the choice among a union of what it was written as
    /// (`nest_choice`) keeps to what it is now.
    fn add(&mut self, arena: &mut Arena, ty: Ty, theirs: &Indexed) {
        let first = !std::mem::replace(&mut self.begun, true);
        self.alone = (first && !self.before.is_empty()).then_some(ty);
        let mut meet = |into: &mut Option<Index>, index: Option<Index>| {
            *into = match (*into, index) {
                (Some(before), Some(index)) if !first => Some(Index {
                    value: arena.or(before.value, index.value),
                    readonly: false,
                }),
                (_, Some(index)) if first => Some(Index {
                    readonly: false,
                    ..index
                }),
                _ => None,
            };
        };
        meet(&mut self.indexes.string, theirs.string);
        meet(&mut self.indexes.number, theirs.number);
        meet(&mut self.indexes.symbol, theirs.symbol);
        let patterns: Vec<(Pattern, Index)> = match first {
            true => theirs.patterns.to_vec(),
            false => self.indexes.patterns.to_vec(),
        };
        let mut met = Vec::with_capacity(patterns.len());
        for (pattern, before) in patterns {
            let index = theirs
                .patterns
                .iter()
                .find(|(p, _)| *p == pattern)
                .map(|(_, index)| *index);
            let mut at = Some(before);
            meet(&mut at, index);
            if let Some(index) = at {
                met.push((pattern, index));
            }
        }
        self.indexes.patterns = met.into_boxed_slice();
        for field in &theirs.fields {
            match self.members.get(&field.name, field.symbol) {
                Some(member) if field.optional => {
                    member.field.ty = arena.or(member.field.ty, field.ty);
                    if let Some(nested) = &mut member.nested {
                        nested.beside.push(field.ty);
                    }
                }
                Some(member) => {
                    member.nested = None;
                    // A spread's members are its own copies: none is readonly.
                    member.field = Field {
                        readonly: false,
                        ..field.clone()
                    };
                }
                None => self.members.push(Member {
                    field: Field {
                        readonly: false,
                        ..field.clone()
                    },
                    nested: None,
                }),
            }
        }
    }

    /// Puts what was written since the last type parameter among the types
    /// before the next. The members of it holding arrays written empty.
    fn close(&mut self, arena: &mut Arena) -> Vec<Nested<'e, 'a>> {
        let mut nests = Vec::new();
        if !std::mem::replace(&mut self.begun, false) {
            return nests;
        }
        let mut fields = Vec::new();
        for member in std::mem::take(&mut self.members).into_members() {
            fields.push(member.field);
            nests.extend(member.nested);
        }
        let mut members = std::mem::take(&mut self.indexes);
        members.fields = fields.into_boxed_slice();
        let own = match self.alone.take() {
            Some(alone) => alone,
            None => arena.object(members),
        };
        self.before.push(own);
        nests
    }

    /// The object type made, and the members of it holding arrays written
    /// empty (`nest_of`).
    pub(super) fn finish(mut self, arena: &mut Arena) -> (Ty, Vec<Nested<'e, 'a>>) {
        let nests = self.close(arena);
        let made = match self.before.as_slice() {
            [] => arena.object(Indexed::default()),
            [one] => *one,
            _ => arena.meet(self.before.iter().copied()),
        };
        (made, nests)
    }
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Adds what `...value` gives to each object type `makings` makes.
    /// Whether the literal has a type after it.
    pub(super) fn spread_into(
        &mut self,
        makings: &mut Vec<Making<'_, 'a>>,
        written: &mut Written,
        spread: &SpreadElement<'a>,
    ) -> bool {
        let given = self.expr(&spread.argument, None);
        if given == Ty::ERROR {
            return false;
        }
        let Some(gives) = self.spreads(given) else {
            let what = format!("...{}", self.text(spread.argument.span()));
            self.untyped(
                &what,
                "only an object of a `{ … }` type spreads",
                spread.span,
            );
            return false;
        };
        self.overwrites(&gives, written);
        if gives.iter().any(|give| matches!(give, Spread::Untold))
            || makings.len().saturating_mul(gives.len()) > MOST
        {
            return false;
        }
        if let [give] = gives.as_slice() {
            for making in makings {
                making.spread(&mut self.arena, give);
            }
            return true;
        }
        let mut next = Vec::with_capacity(makings.len() * gives.len());
        for making in makings.iter() {
            for give in &gives {
                let mut making = making.clone();
                making.spread(&mut self.arena, give);
                next.push(making);
            }
        }
        *makings = next;
        true
    }

    /// What spreading `given` gives, of each type it may be: none where one
    /// of them is no object, which TypeScript does not spread (TS2698).
    fn spreads(&mut self, given: Ty) -> Option<Vec<Spread>> {
        if self.arena.is_never(given) {
            return None;
        }
        let mut parts = Vec::new();
        self.spread_parts(given, &mut parts);
        // What is never an object where it is not falsy gives nothing.
        let count = parts.len();
        parts.retain(|&part| !self.never_truthy(part));
        if parts.is_empty() || !parts.iter().all(|&part| self.is_spreadable(part)) {
            return None;
        }
        let mut nothing = parts.len() < count;
        if !nothing && parts.len() == 1 {
            return Some(vec![self.spread_of(parts[0])]);
        }
        // `{}` and `object` beside another type give nothing either.
        parts.retain(|&part| {
            let empty = match self.arena.kind(part) {
                Kind::NonPrimitive | Kind::NonNullish => true,
                Kind::Record(fields) => fields.is_empty(),
                _ => false,
            };
            nothing |= empty;
            !empty
        });
        let mut gives: Vec<Spread> = parts.iter().map(|&part| self.spread_of(part)).collect();
        if nothing {
            match gives.as_slice() {
                // One object type or nothing is that type with each member
                // one that may be missing.
                [_] => {
                    let give = gives.remove(0);
                    gives.push(self.partial(give));
                }
                _ => gives.insert(0, Spread::Nothing),
            }
        }
        Some(gives)
    }

    /// The types `given` may be, and of a type parameter that may be
    /// `undefined` or another value that gives nothing, those it extends.
    fn spread_parts(&self, given: Ty, into: &mut Vec<Ty>) {
        for &part in self.arena.parts(given) {
            match *self.arena.kind(part) {
                Kind::Param { constraint, .. }
                    if self
                        .arena
                        .parts(constraint)
                        .iter()
                        .any(|&part| self.never_truthy(part)) =>
                {
                    self.spread_parts(constraint, into);
                }
                _ => into.push(part),
            }
        }
    }

    /// Whether every value of `part` is falsy.
    fn never_truthy(&self, part: Ty) -> bool {
        match self.arena.kind(part) {
            Kind::Undefined | Kind::Void | Kind::Null | Kind::Bool(false) => true,
            Kind::Num(bits) => f64::from_bits(*bits) == 0.0,
            Kind::Str(text) => text.is_empty(),
            _ => false,
        }
    }

    /// Whether TypeScript spreads a value of `part`, which is no union.
    // DECISION: one of QML's, a namespace's and a module's are said to have
    // no type here, as their members are not listed.
    fn is_spreadable(&self, part: Ty) -> bool {
        match self.arena.kind(part) {
            Kind::Record(_)
            | Kind::Indexed(_)
            | Kind::Function(_)
            | Kind::Method(..)
            | Kind::NonPrimitive
            | Kind::NonNullish
            | Kind::NoInfer(_)
            | Kind::Mapped { .. }
            | Kind::Array { .. }
            | Kind::Tuple(_)
            | Kind::Map { .. }
            | Kind::Promise(_)
            | Kind::Generator { .. }
            | Kind::Iterator { .. }
            | Kind::Web(_) => true,
            Kind::Global(global) => *global != Global::Qt,
            Kind::Param { constraint, .. } => {
                *constraint == Ty::UNKNOWN
                    || self
                        .arena
                        .parts(*constraint)
                        .iter()
                        .all(|&part| self.is_spreadable(part))
            }
            Kind::Meet(parts) => parts.iter().all(|&part| self.is_spreadable(part)),
            _ => false,
        }
    }

    /// What spreading a value of `part` gives, which `is_spreadable` says
    /// spreads.
    fn spread_of(&mut self, part: Ty) -> Spread {
        if let Some(members) = self.arena.indexed(part) {
            return Spread::Members(part, members);
        }
        match self.arena.kind(part).clone() {
            Kind::NonPrimitive => Spread::Nothing,
            Kind::Param { .. } | Kind::NoInfer(_) | Kind::Mapped { .. } => Spread::Generic(part),
            Kind::Meet(parts) => {
                let mut members = self
                    .arena
                    .object_part(part)
                    .and_then(|joint| self.arena.indexed(joint))
                    .unwrap_or_default();
                let mut fields = std::mem::take(&mut members.fields).into_vec();
                let mut named: HashSet<(Box<str>, bool)> = fields
                    .iter()
                    .map(|field| (field.name.clone(), field.symbol))
                    .collect();
                for one in parts {
                    if self.arena.indexed(one).is_some() {
                        continue;
                    }
                    match self.spread_of(one) {
                        Spread::Nothing => {}
                        Spread::Generic(_) => return Spread::Generic(part),
                        Spread::Untold => return Spread::Untold,
                        Spread::Members(_, more) => {
                            members.number = members.number.or(more.number);
                            for field in more.fields {
                                if named.insert((field.name.clone(), field.symbol)) {
                                    fields.push(field);
                                }
                            }
                        }
                    }
                }
                members.fields = fields.into_boxed_slice();
                Spread::Members(self.arena.object(members.clone()), members)
            }
            Kind::Array { .. } | Kind::Tuple(_) | Kind::Map { .. } | Kind::Promise(_) => {
                let members = self.library_members(part);
                Spread::Members(self.arena.object(members.clone()), members)
            }
            // DECISION: the members of a generator, of the web's classes and
            // of a global are not listed, so the object is let by.
            Kind::Generator { .. } | Kind::Iterator { .. } | Kind::Web(_) | Kind::Global(_) => {
                Spread::Untold
            }
            // A function's members are its class's, which a spread leaves.
            _ => {
                let members = Indexed::default();
                Spread::Members(self.arena.object(members.clone()), members)
            }
        }
    }

    /// The members TypeScript's library gives an array, a tuple, a `Map` or
    /// a promise. One the checker has no type for has the error, which lets
    /// by.
    fn library_members(&mut self, part: Ty) -> Indexed {
        let mut members = Indexed::default();
        let mut fields: Vec<Field> = Vec::new();
        let field = |name: &str, ty: Ty, optional: bool| Field {
            name: name.into(),
            ty,
            optional,
            readonly: false,
            symbol: false,
            numeric: false,
        };
        let array = match self.arena.kind(part) {
            Kind::Array { elem, readonly } => Some((*elem, *readonly)),
            Kind::Tuple(tuple) => {
                let places = tuple.elems.iter().take_while(|e| e.place != Place::Rest);
                for (at, elem) in places.enumerate() {
                    let optional = elem.place == Place::Optional;
                    fields.push(field(&at.to_string(), elem.ty, optional));
                }
                Some((tuple.elem, tuple.readonly))
            }
            _ => None,
        };
        let names: Vec<&str> = match array {
            Some((elem, readonly)) => {
                members.number = Some(Index {
                    value: elem,
                    readonly: false,
                });
                let writes = if readonly {
                    &[][..]
                } else {
                    builtins::ARRAY_WRITE
                };
                builtins::ARRAY_KEYS.iter().chain(writes).copied().collect()
            }
            None if matches!(self.arena.kind(part), Kind::Map { .. }) => {
                builtins::map_names().collect()
            }
            None => vec!["then", "catch", "finally"],
        };
        for name in names {
            let ty = self.own_value(part, name).unwrap_or(Ty::ERROR);
            fields.push(field(name, ty, false));
        }
        members.fields = fields.into_boxed_slice();
        members
    }

    /// `spread`, with each member one that may be missing.
    fn partial(&mut self, spread: Spread) -> Spread {
        let mut members = match spread {
            Spread::Members(_, members) => members,
            Spread::Generic(ty) => Indexed {
                fields: self.shared_fields(ty).into_boxed_slice(),
                ..Indexed::default()
            },
            Spread::Nothing | Spread::Untold => return spread,
        };
        for field in &mut members.fields {
            field.optional = true;
        }
        Spread::Members(self.arena.object(members.clone()), members)
    }

    /// The members each type `ty` may be has, those of what a type parameter
    /// extends among them.
    fn shared_fields(&mut self, ty: Ty) -> Vec<Field> {
        let mut shared: Option<Vec<Field>> = None;
        for part in self.arena.members(ty) {
            let fields = match self.arena.kind(part).clone() {
                Kind::Param { constraint, .. } => self.shared_fields(constraint),
                Kind::NoInfer(param) => self.shared_fields(param),
                Kind::Meet(parts) => {
                    let mut fields = Vec::new();
                    if let Some(joint) = self.arena.object_part(part) {
                        fields = self.shared_fields(joint);
                    }
                    for part in parts {
                        if self.arena.indexed(part).is_none() {
                            fields.extend(self.shared_fields(part));
                        }
                    }
                    self.joined_fields(fields)
                }
                _ => self
                    .arena
                    .indexed(part)
                    .map(|members| members.fields.into_vec())
                    .unwrap_or_default(),
            };
            shared = Some(match shared {
                None => fields,
                Some(mut before) => {
                    let others: HashMap<(&str, bool), &Field> = fields
                        .iter()
                        .map(|field| ((&*field.name, field.symbol), field))
                        .collect();
                    before.retain_mut(|field| {
                        let Some(other) = others.get(&(&*field.name, field.symbol)) else {
                            return false;
                        };
                        field.ty = self.arena.or(field.ty, other.ty);
                        field.optional |= other.optional;
                        true
                    });
                    before
                }
            });
        }
        shared.unwrap_or_default()
    }

    /// The members of an intersection whose parts have `fields`: one that
    /// several parts have holds what each says of it, and is there wherever
    /// one of them requires it. Readonly it is only where all of them say so.
    fn joined_fields(&mut self, fields: Vec<Field>) -> Vec<Field> {
        let mut at: HashMap<(Box<str>, bool), usize> = HashMap::new();
        let mut joined: Vec<Field> = Vec::new();
        for field in fields {
            match at.entry((field.name.clone(), field.symbol)) {
                Entry::Vacant(entry) => {
                    entry.insert(joined.len());
                    joined.push(field);
                }
                Entry::Occupied(entry) => {
                    let before = &mut joined[*entry.get()];
                    if before.ty != field.ty {
                        before.ty = self.arena.meet([before.ty, field.ty]);
                    }
                    before.optional &= field.optional;
                    before.readonly &= field.readonly;
                }
            }
        }
        joined
    }

    /// Says each member written before a spread that always writes it again,
    /// a value nothing reads (TS2783): once, where it was first declared.
    fn overwrites(&mut self, gives: &[Spread], written: &mut Written) {
        if written.is_empty() {
            return;
        }
        let mut always: Option<Vec<Field>> = None;
        for give in gives {
            let mut fields = match give {
                Spread::Members(_, members) => members.fields.to_vec(),
                Spread::Generic(ty) => self.shared_fields(*ty),
                Spread::Nothing | Spread::Untold => Vec::new(),
            };
            fields.retain(|field| !field.optional);
            always = Some(match always {
                None => fields,
                Some(mut before) => {
                    let named: HashSet<(&str, bool)> = fields
                        .iter()
                        .map(|field| (&*field.name, field.symbol))
                        .collect();
                    before.retain(|field| named.contains(&(&*field.name, field.symbol)));
                    before
                }
            });
        }
        for field in always.unwrap_or_default() {
            let names = &mut written.0[usize::from(field.symbol)];
            let Some((first, latest)) = names.remove(&field.name) else {
                continue;
            };
            self.overwritten.insert((self.module, latest));
            self.report(
                Code::TsOverwritten,
                format!(
                    "`{}` is given again by the spread after it, which always overwrites this one",
                    field.name
                ),
                first,
            );
        }
    }
}
