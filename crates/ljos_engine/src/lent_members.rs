//! One member of a value lent for a while: what a state's
//! `PropertyChanges { label.font.italic: true }` does.
//!
//! The state's member takes the place of the member's own among the
//! property's [`ValueMembers`], and the others stay what they are: they go
//! on following, and what is given to them is theirs. Whoever took the
//! member keeps what it was given before, and gives that back. What a
//! `Binding` holds of a value is lent the same way (`held_members.rs`).

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use crate::WriteKind;
use crate::atom::Atom;
use crate::collections::HashMap;
use crate::engine::{BindingFn, Engine, Free, Onto};
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::incubator::value_members::{
    FIRST_SWEEP, Give, LayerOf, Own, SharedMembers, ValueMembers,
};
use crate::member_aliases::member_refusal;
use crate::types::TypeTag;
use crate::value::{GivenMembers, Value};

/// What a member lent is given meanwhile.
pub enum Lent {
    Value(Value),
    /// `None` keeps the last value, as a failed binding does.
    Binding(BindingFn),
}

impl core::fmt::Debug for Lent {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Lent::Value(v) => f.debug_tuple("Value").field(v).finish(),
            Lent::Binding(_) => f.write_str("Binding(..)"),
        }
    }
}

/// What a member had of its own when it was lent ([`Engine::lend_member`]).
pub struct OwnMember(pub(crate) Rc<RefCell<Own>>);

/// What [`Onto`] calls the layer of `over`, the override it belongs to.
fn layer_onto(over: Option<ljos_reactive::OverrideId>) -> Onto {
    match over {
        Some(_) => Onto::Written,
        None => Onto::Own,
    }
}

/// The members lent of one layer, by [`Value::member_key`].
type LentNow = Vec<(Atom, Weak<RefCell<Own>>)>;

/// The members lent now, by the layer of the property they are of, each in
/// the order it was lent in. What is given to one as its own meanwhile (an
/// edit of the file, hot reload) is kept for when it goes back.
#[derive(Default)]
struct LentMembers {
    of: RefCell<HashMap<LayerOf, LentNow>>,
    sweep_at: Cell<usize>,
}

impl core::fmt::Debug for OwnMember {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match *self.0.borrow() {
            Own::Given(_) => "OwnMember(Given)",
            Own::Bound(_) => "OwnMember(Bound)",
            Own::OfWhole(_) => "OwnMember(OfWhole)",
        })
    }
}

impl Engine {
    /// The property that holds the value `prop` gives, past every alias,
    /// and the member of that value ([`Value::member_key`]) where `prop` is
    /// an alias of one.
    pub fn member_place(
        &self,
        obj: ObjectId,
        prop: PropIndex,
    ) -> ((ObjectId, PropIndex), Option<Atom>) {
        let member = self.alias_member(obj, prop).map(|(.., member)| member);
        (self.redirect(obj, prop), member)
    }

    /// Whether members of the value `prop` holds can be lent one by one.
    /// Not where something else decides the whole value: an override, or a
    /// binding of the whole (`font: other.font`).
    pub fn can_lend_members(&self, obj: ObjectId, prop: PropIndex) -> bool {
        !self.has_override(obj, prop)
            && (!self.is_bound(obj, prop)
                || self.is_following(obj, prop)
                || self.members_under(obj, prop).is_some())
    }

    /// Gives `member` of the value `prop` holds what `lent` says, which is
    /// written at `at` (`url:line:column`), and the other members nothing.
    /// What the member had is the caller's, to give back with
    /// [`Engine::give_back_members`]. A value the member does not take is
    /// an error, and changes nothing.
    ///
    /// Under a hold ([`Engine::push_hold`]) nothing shows until that is
    /// taken off.
    pub fn lend_member(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        member: &str,
        lent: Lent,
        at: &str,
    ) -> Result<OwnMember, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let ty = self.check_member(obj, prop, member)?;
        // Under a hold the members lent just before are in it already.
        let whole = self.value_written_on(obj, prop);
        let layer = (obj, prop, None);
        let f: BindingFn = match lent {
            Lent::Value(v) => {
                let mut with = GivenMembers::new(whole.clone());
                let taken = self
                    .give_member(&mut with, &ty, member, &v)
                    .map_err(|_| member_refusal(&ty, member, &v))?;
                let with = with.into_value();
                // A font given no size stays what it is.
                let v = match taken {
                    true => v,
                    false => whole.member(member).unwrap_or(Value::Undefined),
                };
                if self.members_on(layer).is_none() {
                    // Nothing in the value follows anything, and it stays so.
                    let shown = whole.member(member).unwrap_or(Value::Undefined);
                    self.write_internal(obj, prop, with, WriteKind::Initial)?;
                    return Ok(self.note_lent(layer, &ty, member, Own::Given(shown)));
                }
                Box::new(move |_| Some(v.clone()))
            }
            Lent::Binding(f) => f,
        };
        let give = Give::Lent(Rc::new(RefCell::new(f)), at.into());
        self.lend(layer, ty, whole, member, give)
    }

    /// Puts `give` in the place of what `member` has of its own in `whole`,
    /// the value of the type `ty` the layer `at` holds.
    pub(crate) fn lend(
        &self,
        at: LayerOf,
        ty: TypeTag,
        whole: Value,
        member: &str,
        give: Give,
    ) -> Result<OwnMember, EngineError> {
        let (obj, prop, over) = at;
        let shown = whole.member(member).unwrap_or(Value::Undefined);
        let own = match self.members_on(at) {
            Some(members) => {
                let own = members.borrow_mut().lend(member, give, shown);
                self.members_changed(obj, prop);
                own
            }
            None => {
                let mut members = ValueMembers::on_value(ty.clone(), whole);
                let own = members.lend(member, give, shown);
                let members = Rc::new(RefCell::new(members));
                let onto = layer_onto(over);
                self.bind_members(obj, prop, members, true, Free::Never, onto)?;
                own
            }
        };
        Ok(self.note_lent(at, &ty, member, own))
    }

    fn note_lent(&self, at: LayerOf, ty: &TypeTag, member: &str, own: Own) -> OwnMember {
        let own = Rc::new(RefCell::new(own));
        let lent = self.extension::<LentMembers>();
        let mut of = lent.of.borrow_mut();
        if of.len() >= lent.sweep_at.get().max(FIRST_SWEEP) {
            of.retain(|_, all| all.iter().any(|(_, own)| own.strong_count() > 0));
            lent.sweep_at.set(of.len() * 2);
        }
        let all = of.entry(at).or_default();
        all.retain(|(_, own)| own.strong_count() > 0);
        let member = Atom::new(Value::member_key(ty, member));
        all.push((member, Rc::downgrade(&own)));
        drop(of);
        OwnMember(own)
    }

    /// Whether any member is lent on the layer `at`.
    pub(crate) fn any_lent(&self, at: LayerOf) -> bool {
        let lent = self.extension::<LentMembers>();
        let of = lent.of.borrow();
        of.get(&at)
            .is_some_and(|all| all.iter().any(|(_, own)| own.strong_count() > 0))
    }

    /// What the next to take the member after the one that keeps `own` has
    /// in its place: that one gives it back later, whoever lets go first.
    pub(crate) fn lent_after(
        &self,
        at: LayerOf,
        OwnMember(own): &OwnMember,
    ) -> Option<Rc<RefCell<Own>>> {
        let lent = self.extension::<LentMembers>();
        let of = lent.of.borrow();
        let mut from = of
            .get(&at)?
            .iter()
            .skip_while(|(_, o)| o.as_ptr() != Rc::as_ptr(own));
        let (member, _) = from.next()?;
        from.filter(|(m, _)| m == member)
            .find_map(|(_, own)| own.upgrade())
    }

    /// What `member` of `prop`, which holds a `ty`, has of its own, where
    /// it is lent now. The first to take it holds that: a later one holds
    /// what the first gave.
    pub(crate) fn own_of_lent(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        ty: &TypeTag,
        member: &str,
    ) -> Option<Rc<RefCell<Own>>> {
        let member = Value::member_key(ty, member);
        let lent = self.extension::<LentMembers>();
        let of = lent.of.borrow();
        of.get(&(obj, prop, None))?
            .iter()
            .filter(|(m, _)| **m == *member)
            .find_map(|(_, own)| own.upgrade())
    }

    /// Makes `own` what `member` of `prop` has of its own, where it is lent
    /// now; gives it back where it is not.
    pub(crate) fn give_lent(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        ty: &TypeTag,
        member: &str,
        own: Own,
    ) -> Option<Own> {
        match self.own_of_lent(obj, prop, ty, member) {
            Some(kept) => {
                *kept.borrow_mut() = own;
                None
            }
            None => Some(own),
        }
    }

    /// The members lent of the layer `at` now, each with what keeps what it
    /// has of its own.
    pub(crate) fn lent_now(&self, at: LayerOf) -> Vec<(Atom, Rc<RefCell<Own>>)> {
        let mut lent: Vec<(Atom, Rc<RefCell<Own>>)> = Vec::new();
        let all = self.extension::<LentMembers>();
        let of = all.of.borrow();
        // The first to take a member holds what that has of its own.
        for (name, own) in of.get(&at).into_iter().flatten() {
            if lent.iter().all(|(n, _)| n != name)
                && let Some(own) = own.upgrade()
            {
                lent.push((name.clone(), own));
            }
        }
        lent
    }

    /// Runs `change`, by which the file gives the whole value `prop` holds
    /// anew, or nothing any more (hot reload). The members lent now stay
    /// lent over that, and go back to what it gave them. Where `prop` is an
    /// alias of one member, that is the only one `change` gives.
    pub(crate) fn under_lent(&self, obj: ObjectId, prop: PropIndex, change: impl FnOnce()) {
        let ((obj, prop), only) = self.member_place(obj, prop);
        let layer = (obj, prop, None);
        let mut lent = self.lent_now(layer);
        let ty = lent
            .first()
            .and_then(|(name, _)| self.check_member(obj, prop, name).ok());
        let Some(ty) = ty else {
            return change();
        };
        if let Some(only) = only {
            let only = Value::member_key(&ty, &only);
            lent.retain(|(name, _)| **name == *only);
            if lent.is_empty() {
                return change();
            }
        }
        let before = self.members_under(obj, prop);
        let stood = before.as_ref().and_then(|m| m.borrow().stands());
        let stood = match stood {
            Some(v) => v.into_value(),
            None => self.own_value(obj, prop),
        };
        let mut gives = Vec::with_capacity(lent.len());
        for (name, own) in &lent {
            // Nothing yet: `change` may say.
            *own.borrow_mut() = Own::OfWhole(Value::Undefined);
            let followed = before.as_ref().and_then(|m| m.borrow().followed(name));
            gives.push(
                followed
                    .unwrap_or_else(|| Own::Given(stood.member(name).unwrap_or(Value::Undefined))),
            );
        }
        drop(before);
        let r = self.batch(|| {
            change();
            let live = self.members_under(obj, prop);
            let members = live.clone().unwrap_or_else(|| {
                let now = self.own_value(obj, prop);
                Rc::new(RefCell::new(ValueMembers::on_value(ty, now)))
            });
            let stands = members.borrow().stands();
            let stands = match stands {
                Some(v) => v.into_value(),
                None => self.default_value(obj, prop),
            };
            for ((name, own), gives) in lent.into_iter().zip(gives) {
                let shown = stands.member(&name).unwrap_or(Value::Undefined);
                let mut members = members.borrow_mut();
                let has = members.take(&name, &shown);
                if matches!(*own.borrow(), Own::OfWhole(Value::Undefined)) {
                    own.replace(has);
                }
                members.put_back(&name, gives);
            }
            self.members_are(layer, members, live.is_some())
        });
        if let Err(e) = r {
            let at = self.declared_at(obj).unwrap_or_default();
            self.warn(format!("{at}{e}"));
        }
    }

    /// Gives lent members of `prop` back what they had of their own,
    /// whatever was given to them or to the whole value meanwhile.
    pub fn give_back_members(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        own: Vec<(Atom, OwnMember)>,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let layer = (obj, prop, None);
        let mut back = Vec::new();
        for (name, own) in own {
            let later = self.lent_after(layer, &own);
            // Nobody else holds it but for the length of a call.
            let Some(own) = Rc::into_inner(own.0) else {
                continue;
            };
            match later {
                Some(later) => *later.borrow_mut() = own.into_inner(),
                None => back.push((name, own.into_inner())),
            }
        }
        let Some((first, _)) = back.first() else {
            return Ok(());
        };
        let live = self.members_under(obj, prop);
        let members = match &live {
            Some(live) => live.clone(),
            // Qt 6.12: the whole value was given or bound meanwhile. What
            // it is now stays, with these members on top.
            None => {
                let ty = self.check_member(obj, prop, first)?;
                let node = self.node_if_any(obj, prop);
                let own = node.and_then(|n| self.graph().base_value(n));
                let now = own.unwrap_or_else(|| self.value_written_on(obj, prop));
                Rc::new(RefCell::new(ValueMembers::on_value(ty, now)))
            }
        };
        for (name, own) in back {
            members.borrow_mut().put_back(&name, own);
        }
        self.members_are(layer, members, live.is_some())
    }

    /// The layer `at` holds what `members` are now. `live` says they are
    /// its binding already.
    pub(crate) fn members_are(
        &self,
        (obj, prop, over): LayerOf,
        members: SharedMembers,
        live: bool,
    ) -> Result<(), EngineError> {
        let settled = match over {
            None => members.borrow().settled(),
            Some(_) => None,
        };
        match settled {
            Some(whole) => self.write_internal(obj, prop, whole, WriteKind::Initial),
            None if live => {
                self.members_changed(obj, prop);
                Ok(())
            }
            None => {
                let onto = layer_onto(over);
                self.bind_members(obj, prop, members, true, Free::Never, onto)
            }
        }
    }

    /// The binding of `prop`'s members has other members than it ran with.
    /// Under an override it runs when that comes off.
    pub(crate) fn members_changed(&self, obj: ObjectId, prop: PropIndex) {
        if let Some(n) = self.node_if_any(obj, prop) {
            let _ = self.graph().refresh(n);
        }
    }
}
