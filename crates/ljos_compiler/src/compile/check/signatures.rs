//! The members an interface or an object type declares, and what it
//! declares twice, as TypeScript says it.
//!
//! The declarations of one interface in a scope are one type: a property
//! they repeat keeps its type and its modifiers, and a method they repeat is
//! overloaded. Within one body a property is written once, while overloads
//! of a method, and a getter with its setter, are one member.
//!
//! The rules here were fitted to TypeScript 7.0.2 over every sequence of two
//! and three members, in one body and in several, of a name written out and
//! of one a constant gives.

use std::collections::{BTreeMap, HashMap};

use ljos_front::TypeOracle;
use ljos_syntax::{
    GetSpan, JsText as _, Span,
    js::{Expression, PropertyKey, TSMethodSignatureKind, TSSignature},
};

use super::duplicates::{ACCESSOR, Declared, GETTER, METHOD, Name, PLAIN, SETTER};
use super::ty::{Field, Index, IndexKey, Indexed, Ty, number_key};
use super::{Binding, Checker, Code};

/// A member as a body writes it. Its `field` has the type a getter gives or
/// a setter takes.
struct Signature {
    field: Field,
    form: u8,
    /// Its key is a symbol's, or one a constant gives.
    late: bool,
    /// Which of the bodies it is in.
    body: usize,
    key: Span,
    span: Span,
}

/// What the bodies of an object type, read one after the other
/// (`Checker::read_body`), write.
#[derive(Default)]
pub(super) struct Bodies {
    signatures: Vec<Signature>,
    indexed: Indexed,
    /// Where each index signature is written, by its key's name.
    index_spans: Vec<(String, Span)>,
    /// How many were read.
    read: usize,
    /// One writes what is not typed here, which lets the type by.
    untyped: bool,
}

/// Where an object type writes each of its members and index signatures.
pub(super) struct Places {
    signatures: Vec<Signature>,
    indexes: Vec<(String, Span)>,
}

impl Places {
    /// Where the member `field` is written first: by its name, or, for one
    /// keyed by a well-known symbol, by that symbol.
    pub(super) fn field(&self, field: &Field) -> Option<Span> {
        let mut written = self.signatures.iter();
        written
            .find(|written| written.field.same_key(field))
            .map(|written| written.span)
    }

    /// Where the index signature whose key is said as `key` (`string`,
    /// `` `data-${string}` ``) is: an alias or a union of keys is the
    /// signature of each.
    pub(super) fn index(&self, key: &str) -> Option<Span> {
        let mut found = self.indexes.iter().filter(|(name, _)| name == key);
        found.next().map(|(_, span)| *span)
    }
}

/// A member's name, as its key gives it.
struct Named {
    name: Box<str>,
    symbol: bool,
    late: bool,
    numeric: bool,
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// The object type whose members are `members`.
    pub(super) fn record(&mut self, members: &[TSSignature<'a>]) -> Ty {
        let mut bodies = Bodies::default();
        self.read_body(&mut bodies, members);
        self.declared_members(bodies).0
    }

    /// Reads the next body of an object type.
    pub(super) fn read_body(&mut self, bodies: &mut Bodies, members: &[TSSignature<'a>]) {
        let body = bodies.read;
        bodies.read += 1;
        for member in members {
            let (key, span) = match member {
                TSSignature::TSIndexSignature(signature) => {
                    if bodies.untyped {
                        continue;
                    }
                    let index = Index {
                        value: self.annot(&signature.type_annotation.type_annotation),
                        readonly: signature.readonly,
                    };
                    let Some(keys) = self.signature_keys(signature) else {
                        bodies.untyped = true;
                        continue;
                    };
                    for key in keys {
                        self.add_index(bodies, key, index, signature.span);
                    }
                    continue;
                }
                TSSignature::TSPropertySignature(property) => (&property.key, property.span),
                TSSignature::TSMethodSignature(method) => (&method.key, method.span),
                _ => {
                    bodies.untyped = true;
                    continue;
                }
            };
            // DECISION: a key no constant gives (`unique symbol`, or what
            // tsc refuses with its TS1170) lets the type by.
            let Some(named) = self.signature_name(key) else {
                bodies.untyped = true;
                continue;
            };
            let key = self.bracketed_key(key.span(), span, key.is_computed());
            // Of a type let by, only what it writes twice is said.
            let read = !bodies.untyped;
            let (form, ty, optional, readonly) = match member {
                TSSignature::TSPropertySignature(property) => {
                    let ty = match &property.type_annotation {
                        Some(annotation) if read => self.annot(&annotation.type_annotation),
                        _ => Ty::ERROR,
                    };
                    (PLAIN, ty, property.optional, property.readonly)
                }
                TSSignature::TSMethodSignature(method) => {
                    let (form, ty) = match method.kind {
                        TSMethodSignatureKind::Method => (METHOD, None),
                        TSMethodSignatureKind::Get => (GETTER, method.return_type.as_ref()),
                        TSMethodSignatureKind::Set => {
                            let taken = method.params.items.first();
                            (SETTER, taken.and_then(|p| p.type_annotation.as_ref()))
                        }
                    };
                    let ty = match ty {
                        _ if !read => Ty::ERROR,
                        Some(annotation) => self.annot(&annotation.type_annotation),
                        None if form == METHOD => self.signature(
                            method.type_parameters.as_deref(),
                            &method.params,
                            method.return_type.as_deref(),
                        ),
                        None => Ty::ERROR,
                    };
                    (form, ty, method.optional, false)
                }
                _ => continue,
            };
            bodies.signatures.push(Signature {
                field: Field {
                    name: named.name,
                    ty,
                    optional,
                    readonly,
                    symbol: named.symbol,
                    numeric: named.numeric,
                },
                form,
                late: named.late,
                body,
                key,
                span,
            });
        }
    }

    /// Adds an index signature's `key`. Of two of one key the first is the
    /// type's, as tsc reads them.
    fn add_index(&mut self, bodies: &mut Bodies, key: IndexKey, index: Index, span: Span) {
        let Some(name) = self.index_key_text(&key) else {
            return;
        };
        let twice = bodies.index_spans.iter().any(|(known, _)| *known == name);
        bodies.index_spans.push((name, span));
        if twice {
            return;
        }
        let indexed = &mut bodies.indexed;
        match key {
            IndexKey::String => indexed.string = Some(index),
            IndexKey::Number => indexed.number = Some(index),
            IndexKey::Symbol => indexed.symbol = Some(index),
            IndexKey::Pattern(pattern) => indexed.add_pattern(pattern, index),
            IndexKey::Literal(_) | IndexKey::Numeral(_) => {}
        }
    }

    /// The object type the bodies read declare, and where it writes its
    /// members. What they write twice is said.
    pub(super) fn declared_members(&mut self, bodies: Bodies) -> (Ty, Places) {
        let Bodies {
            signatures,
            mut indexed,
            index_spans,
            untyped,
            ..
        } = bodies;
        self.say_index_twice(&index_spans);
        let mut order: Vec<Vec<usize>> = Vec::with_capacity(signatures.len());
        let mut known: HashMap<(&str, bool), usize> = HashMap::with_capacity(signatures.len());
        for (at, signature) in signatures.iter().enumerate() {
            let place = *known
                .entry((&*signature.field.name, signature.field.symbol))
                .or_insert(order.len());
            match order.get_mut(place) {
                Some(members) => members.push(at),
                None => order.push(vec![at]),
            }
        }
        let mut fields = Vec::with_capacity(order.len());
        let mut spans = Vec::with_capacity(order.len());
        for members in &order {
            fields.push(self.declared_member(&signatures, members));
            spans.push(signatures[members[0]].span);
        }
        let places = |indexes| Places {
            signatures,
            indexes,
        };
        if untyped {
            return (Ty::ERROR, places(index_spans));
        }
        indexed.fields = fields.into_boxed_slice();
        if indexed.has_index() {
            // What tsc's TS2411 and TS2413 say: a key reads what its index
            // signature says, so what is written beside one is of its type.
            self.index_members_fit(&indexed, &spans, &index_spans);
        }
        (self.arena.object(indexed), places(index_spans))
    }

    /// The member that `members`, places of `signatures` of one name, are:
    /// of the first one's type and modifiers, or, of a method, taking what
    /// each overload takes. What does not go together is said.
    fn declared_member(&mut self, signatures: &[Signature], members: &[usize]) -> Field {
        let first = &signatures[members[0]];
        if let [_] = members {
            let mut field = first.field.clone();
            field.readonly |= first.form == GETTER;
            return field;
        }
        let mut name = Name::default();
        for &at in members {
            let Signature { form, late, .. } = signatures[at];
            // An overload is declared beside the others of its method.
            name.group(late).declare(at, form, true);
        }
        let mut said: BTreeMap<usize, String> = BTreeMap::new();
        for (at, shown) in name.refused() {
            let shown = self.duplicate(signatures[shown].key);
            said.entry(at).or_insert(shown);
        }
        let (declared, beside) = name.declared();
        self.say_body_twice(signatures, members, &declared, &mut said);
        let merged: Vec<usize> = match beside {
            // Those of a constant's key are not of the member the others
            // are, where the two do not go together.
            Some(_) if !name.goes_together() => declared,
            Some(beside) => declared.into_iter().chain(beside).collect(),
            None => declared,
        };
        let field = self.merged_member(signatures, &merged, &mut said);
        for (at, message) in said {
            self.report(Code::TsDuplicateMember, message, signatures[at].key);
        }
        field
    }

    /// tsc's TS2300 of a property a body writes beside another member of its
    /// name: a property, or an accessor its type has (`declared`).
    fn say_body_twice(
        &self,
        signatures: &[Signature],
        members: &[usize],
        declared: &[usize],
        said: &mut BTreeMap<usize, String>,
    ) {
        let shown = members
            .iter()
            .find(|&&at| !signatures[at].late)
            .unwrap_or(&members[0]);
        let shown = signatures[*shown].key;
        // By body: its properties, and its accessors.
        let mut bodies: BTreeMap<usize, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
        for &at in members {
            let Signature { form, body, .. } = signatures[at];
            let (plain, accessors) = bodies.entry(body).or_default();
            if form == PLAIN {
                plain.push(at);
            } else if form & ACCESSOR != 0 && declared.contains(&at) {
                accessors.push(at);
            }
        }
        for (plain, accessors) in bodies.into_values() {
            if plain.is_empty() || plain.len() + accessors.len() < 2 {
                continue;
            }
            for at in plain.into_iter().chain(accessors) {
                said.entry(at).or_insert_with(|| self.duplicate(shown));
            }
        }
    }

    /// The member `merged` declare together, and tsc's TS2717, TS2687 and
    /// TS2386 of those that declare it otherwise than the first.
    fn merged_member(
        &mut self,
        signatures: &[Signature],
        merged: &[usize],
        said: &mut BTreeMap<usize, String>,
    ) -> Field {
        let first = &signatures[merged[0]];
        let mut field = first.field.clone();
        let of = |form: u8| {
            let mut found = merged.iter().map(|&at| &signatures[at]);
            found.find(|signature| signature.form == form)
        };
        let (getter, setter) = (of(GETTER), of(SETTER));
        match first.form {
            METHOD => {
                let overloads = merged.iter().map(|&at| signatures[at].field.ty);
                field.ty = self.arena.meet(overloads);
                for &at in &merged[1..] {
                    if signatures[at].field.optional != field.optional {
                        said.entry(at).or_insert_with(|| {
                            "Overload signatures must all be optional or required.".to_string()
                        });
                    }
                }
                return field;
            }
            PLAIN => {}
            _ => {
                if let Some(getter) = getter {
                    field.ty = getter.field.ty;
                }
                // DECISION: a setter that takes another type than its getter
                // gives lets the member by: a member has one type here.
                if let (Some(getter), Some(setter)) = (getter, setter)
                    && !self.arena.same(getter.field.ty, setter.field.ty)
                {
                    field.ty = Ty::ERROR;
                }
            }
        }
        for &at in &merged[1..] {
            let other = &signatures[at];
            if other.form != PLAIN {
                continue;
            }
            let types = [field.ty, other.field.ty];
            if !types.contains(&Ty::ERROR) && !self.arena.same(field.ty, other.field.ty) {
                let [first, second] =
                    types.map(|ty| self.arena.display(ty, &|object| self.obj_name(object)));
                let key = self.as_written(other.key);
                said.entry(at).or_insert_with(|| {
                    format!(
                        "Subsequent property declarations must have the same type. Property '{key}' must be of type '{first}', but here has type '{second}'."
                    )
                });
            }
            let modifiers = |field: &Field| (field.optional, field.readonly);
            if first.form == PLAIN && modifiers(&first.field) != modifiers(&other.field) {
                for place in [merged[0], at] {
                    said.entry(place).or_insert_with(|| {
                        let key = self.as_written(first.key);
                        format!("All declarations of '{key}' must have identical modifiers.")
                    });
                }
            }
        }
        // An accessor is only read where none of them sets it.
        let plain = of(PLAIN).is_some_and(|plain| plain.field.readonly);
        field.readonly = plain || (getter.is_some() && setter.is_none());
        field
    }

    /// tsc's TS2374 of each index signature whose key another has.
    fn say_index_twice(&mut self, index_spans: &[(String, Span)]) {
        let mut by_key: HashMap<&str, Vec<Span>> = HashMap::new();
        for (name, span) in index_spans {
            let spans = by_key.entry(name).or_default();
            // A union writes a key once, whatever its parts are.
            if spans.last() != Some(span) {
                spans.push(*span);
            }
        }
        for (name, _) in index_spans {
            let Some(spans) = by_key.remove(name.as_str()) else {
                continue;
            };
            if spans.len() < 2 {
                continue;
            }
            for span in spans {
                let message = format!("Duplicate index signature for type '{name}'.");
                self.report(Code::TsDuplicateMember, message, span);
            }
        }
    }

    /// The name the key of a member gives it: `x`, `"x"`, `0`, a well-known
    /// symbol, or a constant's text (`[key]`). None for any other key.
    fn signature_name(&mut self, key: &PropertyKey<'a>) -> Option<Named> {
        let numeric = matches!(
            key,
            PropertyKey::StaticNumericLiteral(_) | PropertyKey::NumericLiteral(_)
        );
        let early = |name: Box<str>| Named {
            name,
            symbol: false,
            late: false,
            numeric,
        };
        match key {
            PropertyKey::StaticIdentifier(id) => return Some(early(id.name.as_str().into())),
            PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
                return Some(early(s.value.exact().into()));
            }
            // `{ 0: number }` is the field `"0"`, as JavaScript names it.
            PropertyKey::StaticNumericLiteral(n) | PropertyKey::NumericLiteral(n) => {
                return Some(early(number_key(n.value).into()));
            }
            _ => {}
        }
        if let Some(name) = self.symbol_key(key) {
            return Some(Named {
                name: name.into(),
                symbol: true,
                late: true,
                numeric: false,
            });
        }
        // A type is bound before the constants of its scope, and again once
        // they are (`rebind_ahead`).
        if key.as_expression().is_some_and(|key| self.is_dead(key)) {
            self.dead_query = true;
            return None;
        }
        let (name, symbol, declared) = self.key_text(key)?;
        if symbol || declared == Declared::Never {
            return None;
        }
        Some(Named {
            late: declared == Declared::Late,
            ..early(name.into())
        })
    }

    /// Whether `e` is a `let` or `const` not yet bound, or a member of one.
    fn is_dead(&self, e: &Expression<'a>) -> bool {
        match e {
            Expression::Identifier(id) => self
                .local(id.name.as_str())
                .is_some_and(|local| matches!(local.binding, Binding::Dead)),
            Expression::StaticMemberExpression(member) => self.is_dead(&member.object),
            _ => false,
        }
    }
}
