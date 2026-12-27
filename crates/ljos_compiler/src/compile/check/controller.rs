//! `controller({ … })` in a module (docs/DIALECT.md §4.20): the spec of a
//! Controller, typed as the Controller it makes. `host` is an `Item`;
//! `self` is the Controller, its properties and, read only, its bindings.

use std::borrow::Cow;

use ljos_front::TypeOracle;
use ljos_syntax::{
    GetSpan, JsText as _,
    js::{CallExpression, Expression, ObjectExpression, PropertyKey},
};

use super::ty::{Field, Kind, Param, Sig, Ty};
use super::{Checker, Obj};
use crate::Code;
use crate::controller::{KEYS, MAKER};
use crate::members::{Given, Member};

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Whether `call` is `controller(…)` as every module has it.
    pub(super) fn is_controller(&self, call: &CallExpression<'a>) -> bool {
        self.module.is_some()
            && matches!(&call.callee, Expression::Identifier(id) if id.name == MAKER)
            && self.local(MAKER).is_none()
    }

    /// `controller({ … })`: its spec's members, each typed as what the
    /// Controller is.
    pub(super) fn controller(&mut self, call: &CallExpression<'a>) -> Ty {
        let spec = match call.arguments.first().and_then(|a| a.as_expression()) {
            Some(Expression::ObjectExpression(spec)) if call.arguments.len() == 1 => spec,
            _ => {
                self.report(
                    Code::TsForbidden,
                    "`controller` takes one object: `controller({ properties, bindings, attached })`"
                        .to_string(),
                    call.span,
                );
                return Ty::ERROR;
            }
        };
        let host = match self.c.types.oracle.module_type("QtQuick", "Item") {
            Some(item) => {
                let item = self.obj(Obj::Native(item));
                self.arena.intern(Kind::Object(item))
            }
            None => Ty::ERROR,
        };
        let mut properties = Vec::new();
        let mut bindings = None;
        let mut lifecycle = Vec::new();
        self.spec_members(spec, "the spec");
        for (name, value, at) in members(spec) {
            match &*name {
                "properties" => {
                    self.spec_in_place(&name, value);
                    let given = self.member_given(value, None);
                    if let Kind::Record(fields) = self.arena.kind(given) {
                        properties = fields.to_vec();
                    }
                }
                "bindings" => bindings = Some(value),
                "attached" | "detached" | "updated" => lifecycle.push(value),
                other => {
                    let (last, rest) = KEYS.split_last().expect("five keys");
                    let listed: Vec<String> = rest.iter().map(|k| format!("`{k}`")).collect();
                    self.report(
                        Code::TsForbidden,
                        format!(
                            "a controller has {} and `{last}`; `{other}` is none of them",
                            listed.join(", ")
                        ),
                        at,
                    );
                }
            }
        }
        let own = self
            .arena
            .intern(Kind::Record(properties.clone().into_boxed_slice()));
        if let Some(value) = bindings {
            self.spec_in_place("bindings", value);
        }
        let bindings = bindings.and_then(|given| match in_place(given) {
            Some(object) => Some(object),
            None => {
                self.member_given(given, None);
                None
            }
        });
        // What each binding gives is learnt first, quietly, from the
        // properties alone: a binding may read another through `self`.
        if let Some(object) = bindings {
            let want = self.lifecycle_sig(host, own);
            self.quiet += 1;
            for (name, value, _) in members(object) {
                let given = self.member_given(value, Some(want));
                let ret = match self.arena.kind(given) {
                    Kind::Function(sig) => sig.ret,
                    _ => Ty::ERROR,
                };
                let ty = self.arena.widen(ret);
                properties.push(Field {
                    name: name.into(),
                    ty,
                    optional: false,
                    readonly: true,
                    symbol: false,
                    numeric: false,
                });
            }
            self.quiet -= 1;
        }
        let me = self
            .arena
            .intern(Kind::Record(properties.into_boxed_slice()));
        let want = self.lifecycle_sig(host, me);
        for (_, value, _) in bindings.into_iter().flat_map(members) {
            self.member_given(value, Some(want));
        }
        for value in lifecycle {
            self.member_given(value, Some(want));
        }
        Ty::ERROR
    }

    /// Reports `properties` or `bindings` not written in place as an
    /// object: the Controller's file is made from the members written in
    /// the spec, and it would have none of those of an object made
    /// elsewhere.
    fn spec_in_place(&mut self, key: &str, given: Given<'_, 'a>) {
        match in_place(given) {
            Some(object) => self.spec_members(object, &format!("`{key}`")),
            None => self.report(
                Code::TsForbidden,
                format!(
                    "a controller's `{key}` is an object written in it, as `{key}: {{ … }}`: \
                     the Controller is made from the members written there"
                ),
                given
                    .value()
                    .map_or(given.span(), |value| value.without_parentheses().span()),
            ),
        }
    }

    /// Reports each member of `object` that is not written `name: value`
    /// (a spread, a computed name, a getter or a setter): the Controller
    /// is made from the names written in the spec, and it would not have
    /// that member.
    fn spec_members(&mut self, object: &ObjectExpression<'a>, what: &str) {
        self.duplicates(object);
        for property in &object.properties {
            if Member::of(property).is_some_and(|m| !m.key.is_computed() && !m.is_accessor()) {
                continue;
            }
            self.report(
                Code::TsForbidden,
                format!(
                    "each member of a controller's {what} is written `name: value`: \
                     the Controller is made from the names written there"
                ),
                property.span(),
            );
        }
    }

    /// A function of the host and the Controller, returning anything.
    fn lifecycle_sig(&mut self, host: Ty, me: Ty) -> Ty {
        let param = |name: &str, ty| Param {
            name: name.into(),
            ty,
            optional: false,
            written: None,
        };
        self.arena.function(Sig {
            generics: Box::new([]),
            params: Box::new([param("host", host), param("self", me)]),
            rest: None,
            ret: Ty::ERROR,
            guard: None,
        })
    }
}

/// The object a member is given, where one is written in it.
fn in_place<'b, 'a>(given: Given<'b, 'a>) -> Option<&'b ObjectExpression<'a>> {
    match given.value()?.without_parentheses() {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

/// The members of an object written `name: value`: each name, its value,
/// and where its name is.
fn members<'b, 'a>(
    object: &'b ObjectExpression<'a>,
) -> impl Iterator<Item = (Cow<'a, str>, Given<'b, 'a>, ljos_syntax::Span)> {
    crate::members::members(object).filter_map(|member| {
        let name = match member.key {
            PropertyKey::StaticIdentifier(id) => Cow::Borrowed(id.name.as_str()),
            PropertyKey::StaticStringLiteral(s) => s.value.exact(),
            _ => return None,
        };
        Some((name, member.given, member.key.span()))
    })
}
