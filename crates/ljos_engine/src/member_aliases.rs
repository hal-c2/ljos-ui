//! An alias of one member of a property whose value has members:
//! `property alias family: label.font.family`.
//!
//! The alias redirects to the whole property (`font`), so it is watched
//! there and its change signal is the property's. What is written to it is
//! the whole value with that member changed. A binding on it gives that
//! member only, beside those the property's other members have
//! ([`ValueMembers`]), and a write through it ends its own binding only,
//! as in Qt.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use core::cell::RefCell;

use crate::WriteKind;
use crate::atom::Atom;
use crate::describe::member_type;
use crate::engine::{BindingFn, Engine, Free};
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::incubator::value_members::{Give, ValueMembers};
use crate::number::to_int32;
use crate::object::AliasTarget;
use crate::types::{ConvertError, TypeTag, describe};
use crate::value::{GivenMembers, Value};

/// Why a value of the type `ty` does not take `v` as its member `member`.
pub(crate) fn member_refusal(ty: &TypeTag, member: &str, v: &Value) -> ConvertError {
    let of = match (ty, member) {
        (TypeTag::Font, "capitalization") => "QQuickFontEnums::Capitalization",
        (TypeTag::Font, "hintingPreference") => "QQuickFontEnums::HintingPreference",
        (TypeTag::Font, "features" | "variableAxes") => "QVariantMap",
        _ => {
            let of = member_type(ty, member);
            let of = of.as_ref().unwrap_or(ty);
            return of
                .coerce(v)
                .err()
                .unwrap_or_else(|| ConvertError::new(describe(v), of.qt_name()));
        }
    };
    ConvertError::new(describe(v), of)
}

impl Value {
    /// [`Value::with_member`], or why the member does not take `v`. `ty`
    /// has a member `name` to set ([`Value::has_member`]).
    pub fn given_member(&self, ty: &TypeTag, name: &str, v: &Value) -> Result<Value, ConvertError> {
        self.with_member(ty, name, v)
            .ok_or_else(|| member_refusal(ty, name, v))
    }
}

impl GivenMembers {
    /// [`GivenMembers::give`], or why the member does not take `v`.
    pub fn take(&mut self, ty: &TypeTag, name: &str, v: &Value) -> Result<(), ConvertError> {
        self.give(ty, name, v)
            .ok_or_else(|| member_refusal(ty, name, v))
    }
}

impl Engine {
    /// `v`, which a script gave the member `name` of a value of the type
    /// `ty`, as the member reads it: an array the script holds is the list
    /// it is, and for a number an object is the one JavaScript makes of it.
    pub(crate) fn plain_member(&self, ty: &TypeTag, name: &str, v: &Value) -> Value {
        let v = self.plain(v);
        if matches!(v, Value::Js(_))
            && member_type(ty, name) == Some(TypeTag::Real)
            && let Some(n) = self.js_number(&v)
        {
            return Value::Real(n);
        }
        v
    }

    /// Gives `value`, of the type `ty`, what a binding gave its member
    /// `name`. False: the member takes it and stays what it is, which a
    /// font does given no size. The error is what the binding is warned
    /// when the member does not take it. `ty` has the member
    /// ([`Value::has_member`]).
    pub fn give_member(
        &self,
        value: &mut GivenMembers,
        ty: &TypeTag,
        name: &str,
        given: &Value,
    ) -> Result<bool, String> {
        let v = self.plain_member(ty, name, given);
        if Value::ignores_member(ty, name, &v) {
            return Ok(false);
        }
        // Only a var takes a function.
        if !self.is_callable(&v) && value.give(ty, name, &v).is_some() {
            return Ok(true);
        }
        Err(self.refusal(&v, &member_refusal(ty, name, &v).into()))
    }

    /// The property and member an alias of a member leads to, through any
    /// aliases before it.
    pub(crate) fn alias_member(
        &self,
        obj: ObjectId,
        prop: PropIndex,
    ) -> Option<(ObjectId, PropIndex, Atom)> {
        let mut cur = (obj, prop);
        // Bounded as `redirect` is.
        for _ in 0..32 {
            match self.alias_target(cur.0, cur.1)? {
                AliasTarget {
                    object,
                    prop: Some(tp),
                    member: Some(m),
                } => return Some((object, tp, m)),
                AliasTarget {
                    object,
                    prop: Some(tp),
                    member: None,
                } => cur = (object, tp),
                AliasTarget { prop: None, .. } => return None,
            }
        }
        None
    }

    /// The type of `obj`'s `prop`, which has a member `member`.
    pub(crate) fn check_member(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        member: &str,
    ) -> Result<TypeTag, EngineError> {
        let meta = self.meta_of(obj).ok_or(EngineError::DeadObject(obj))?;
        let unknown = |name| EngineError::UnknownProperty {
            ty: meta.name.to_string(),
            name,
        };
        let p = meta
            .property(prop)
            .ok_or_else(|| unknown(member.to_owned()))?;
        if !Value::has_member(&p.ty, member) {
            return Err(if Value::shows_member(&p.ty, member) {
                EngineError::ReadOnly(member.to_owned())
            } else {
                unknown(format!("{}.{member}", p.name))
            });
        }
        Ok(p.ty.clone())
    }

    /// The value of `obj`'s `prop` as it is now with its member `member`
    /// set to `v`.
    fn with_member_of(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        member: &str,
        v: &Value,
    ) -> Result<Value, EngineError> {
        let ty = self.check_member(obj, prop, member)?;
        let v = self.plain_member(&ty, member, v);
        let whole = self.value_written_on(obj, prop);
        Ok(whole.given_member(&ty, member, &v)?)
    }

    /// The value of `obj`'s `prop` that a write of one member changes:
    /// under a cover ([`Engine::push_cover`]) not the one that shows.
    pub(crate) fn value_written_on(&self, obj: ObjectId, prop: PropIndex) -> Value {
        let node = self.node_if_any(obj, prop);
        let covered = node.is_some_and(|n| self.inner.graph.is_covered(n));
        let under = covered.then(|| {
            // A covered binding does not run.
            let bound = self.members_bound(obj, prop);
            let stands = bound.and_then(|members| members.borrow().stands());
            let stands = stands.map(GivenMembers::into_value);
            stands.or_else(|| self.covered_value(obj, prop))
        });
        under
            .flatten()
            .unwrap_or_else(|| self.untrack(|| self.read(obj, prop)))
    }

    /// `e`, from a write or a binding through the alias `prop` of `obj`:
    /// what cannot be written is called what the alias calls it, as on Qt.
    pub(crate) fn told_of_alias(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        e: EngineError,
    ) -> EngineError {
        match e {
            EngineError::ReadOnly(_) => {
                EngineError::ReadOnly(self.describe(obj, prop).1.to_string())
            }
            e => e,
        }
    }

    /// A write of `to`'s `tp`'s `member` alone, through an alias of it.
    pub(crate) fn write_member(
        &self,
        (to, tp, member): (ObjectId, PropIndex, Atom),
        v: &Value,
        how: WriteKind,
        internal: bool,
    ) -> Result<(), EngineError> {
        // Only a var takes a function, and Qt 6.12.1 names the type of the
        // whole value.
        if self.is_callable(v) {
            let ty = self.check_member(to, tp, &member)?;
            return Err(ConvertError::new("JavaScript function", ty.qt_name()).into());
        }
        // Qt 6.12.1: a script's number for an int is cut, where a binding's
        // is rounded.
        let cut = match v {
            Value::Real(n) if how == WriteKind::Imperative => self
                .check_member(to, tp, &member)
                .is_ok_and(|ty| member_type(&ty, &member) == Some(TypeTag::Int))
                .then(|| Value::Int(to_int32(*n))),
            _ => None,
        };
        let v = cut.as_ref().unwrap_or(v);
        let members = match how {
            WriteKind::Imperative => self.members_bound(to, tp),
            WriteKind::Initial => self.own_members_bound(to, tp),
            WriteKind::Animation => self.members_bound(to, tp),
            _ => None,
        };
        let Some(members) = members else {
            let whole = self.with_member_of(to, tp, &member, v)?;
            return self.write_impl(to, tp, whole, how, internal);
        };
        let ty = self.check_member(to, tp, &member)?;
        let v = self.plain_member(&ty, &member, v);
        if how == WriteKind::Animation {
            // Read first: the bindings of the others may be due.
            let whole = self.with_member_of(to, tp, &member, &v)?;
            members.borrow_mut().animate(&member, v);
            return self.write_impl(to, tp, whole, how, internal);
        }
        // It ends the binding of this member, not of the others. The
        // write ends the whole binding, so it is made again.
        if how == WriteKind::Initial {
            // As its object is made, when the others may not have run yet:
            // they are not read.
            Value::Undefined.given_member(&ty, &member, &v)?;
            members.borrow_mut().fix(&member, v);
            let settled = members.borrow().settled();
            if let Some(whole) = settled {
                return self.write_impl(to, tp, whole, how, internal);
            }
            return self.bind_members(to, tp, members, internal, Free::First);
        }
        if self.in_members_run(to, tp, &members) {
            self.check_given(to, tp, internal)?;
            // What this run has given, which may not show yet.
            let stands = members.borrow().stands();
            let mut whole =
                stands.unwrap_or_else(|| GivenMembers::new(self.value_written_on(to, tp)));
            whole.take(&ty, &member, &v)?;
            {
                let mut m = members.borrow_mut();
                m.end_whole(whole.into_value());
                m.fix(&member, v);
            }
            return self.show_members(to, tp, &members);
        }
        // What the change sets off waits until the others are bound again:
        // a handler may give the property something else, which stays.
        self.batch(|| {
            let whole = self.with_member_of(to, tp, &member, &v)?;
            self.write_impl(to, tp, whole.clone(), how, internal)?;
            {
                let mut m = members.borrow_mut();
                m.end_whole(whole);
                m.fix(&member, v);
                if m.settled().is_some() {
                    return Ok(());
                }
            }
            self.bind_members(to, tp, members, internal, Free::Never)
        })
    }

    /// Shows `v` as the member `member` of the value `obj`'s `prop` holds:
    /// one step of an animation, as [`WriteKind::Animation`] is for a whole
    /// property. What the member or the value is bound to stays, and shows
    /// again once it gives something else.
    pub fn animate_member(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        member: &Atom,
        v: &Value,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        self.write_member((obj, prop, member.clone()), v, WriteKind::Animation, true)
    }

    /// A binding of `to`'s `tp`'s `member` alone, through an alias of it.
    pub(crate) fn bind_member(
        &self,
        (to, tp, member): (ObjectId, PropIndex, Atom),
        f: BindingFn,
        internal: bool,
        free: Free,
    ) -> Result<(), EngineError> {
        let ty = self.check_member(to, tp, &member)?;
        let give = Give::Fn(Rc::new(RefCell::new(f)));
        let bound = self.members_bound(to, tp);
        if let Some(members) = &bound
            && self.in_members_run(to, tp, members)
        {
            self.check_given(to, tp, internal)?;
            return self.follow_in_run(to, tp, members, &member, give);
        }
        let members = bound.unwrap_or_else(|| {
            let now = self.value_written_on(to, tp);
            Rc::new(RefCell::new(ValueMembers::on_value(ty, now)))
        });
        members.borrow_mut().follow(&member, give);
        self.bind_members(to, tp, members, internal, free)
    }

    /// Whether `obj`'s `prop` may be given a member, where what is given
    /// goes into a binding that is there already.
    fn check_given(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        internal: bool,
    ) -> Result<(), EngineError> {
        if !internal && self.is_read_only(obj, prop) {
            let name = self.describe(obj, prop).1;
            return Err(EngineError::ReadOnly(name.to_string()));
        }
        Ok(())
    }
}
