//! One member of a value lent for a while: what a state's
//! `PropertyChanges { label.font.italic: true }` does.
//!
//! The state's member takes the place of the member's own among the
//! property's [`ValueMembers`], and the others stay what they are: they go
//! on following, and what is given to them is theirs. Whoever took the
//! member keeps what it was given before, and gives that back. What a
//! `Binding` holds of a value is lent the same way (`held_members.rs`).
//!
//! A member is lent of the layer a write goes to: where a `Binding` holds
//! the whole value, of what that gives, which then is what it was made into
//! and stays when the `Binding` lets go.

use alloc::boxed::Box;
use alloc::rc::{Rc, Weak};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_reactive::{Leftover, OverrideId, RestoreMode};

use crate::WriteKind;
use crate::atom::Atom;
use crate::collections::{HashMap, HashSet};
use crate::engine::{BindingFn, Engine, Free};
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

/// The members lent of one layer, by [`Value::member_key`].
type LentNow = Vec<(Atom, Weak<RefCell<Own>>)>;

/// The members lent now, by the layer of the property they are of, each in
/// the order it was lent in. What is given to one as its own meanwhile (an
/// edit of the file, hot reload) is kept for when it goes back.
#[derive(Default)]
struct LentMembers {
    of: RefCell<HashMap<LayerOf, LentNow>>,
    sweep_at: Cell<usize>,
    /// The overrides pushed for nothing but the members held on them, which
    /// go with the last of those.
    shared: RefCell<HashSet<OverrideId>>,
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

    /// Whether a member of the value `prop` holds can be held
    /// ([`Engine::hold_member`]) among the property's own. Not where
    /// something else decides the whole value: an override, or a binding of
    /// the whole (`font: other.font`).
    pub(crate) fn can_lend_members(&self, obj: ObjectId, prop: PropIndex) -> bool {
        !self.has_override(obj, prop)
            && (!self.is_bound(obj, prop)
                || self.is_following(obj, prop)
                || self.members_under(obj, prop).is_some())
    }

    /// Whether what a member of `prop` would be lent of is a binding of the
    /// whole value (`font: other.font`), which a member lent would end.
    pub fn is_bound_whole(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let (obj, prop) = self.redirect(obj, prop);
        let Some(node) = self.node_if_any(obj, prop) else {
            return false;
        };
        let g = self.graph();
        g.written_is_bound(node)
            && !g.written_is_following(node)
            && self.members_bound(obj, prop).is_none()
    }

    /// The override a member of `prop` is lent of now
    /// ([`Graph::written_override`](ljos_reactive::Graph::written_override)).
    /// `None` when it is one of the property's own.
    pub fn written_layer(&self, obj: ObjectId, prop: PropIndex) -> Option<OverrideId> {
        let (obj, prop) = self.redirect(obj, prop);
        let node = self.node_if_any(obj, prop)?;
        self.graph().written_override(node)
    }

    /// Gives `member` of the value `prop` holds what `lent` says, which is
    /// written at `at` (`url:line:column`), and the other members nothing.
    /// What the member had is the caller's, to give back with
    /// [`Engine::give_back_members`]. A value the member does not take is
    /// an error, and changes nothing.
    ///
    /// It ends a binding of the whole value ([`Engine::is_bound_whole`]):
    /// a caller that wants that back pushes a layer of its own first.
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
        let over = self.written_layer(obj, prop);
        let layer = (obj, prop, over);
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
                if over.is_none() && self.members_on(layer).is_none() {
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
        let (obj, prop, _) = at;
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
                self.bind_members(obj, prop, members, true, Free::Never)?;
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

    /// The layer of `prop` that the member whose own is `own` is lent of
    /// now: an override that lets go leaves what was given over its value
    /// to the layer beneath ([`Engine::lent_let_go`]). `None` when it took
    /// the member with it.
    pub(crate) fn layer_lent_on(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        OwnMember(own): &OwnMember,
    ) -> Option<LayerOf> {
        let node = self.node_if_any(obj, prop);
        let overrides = node.map(|n| self.graph().override_ids(n));
        let lent = self.extension::<LentMembers>();
        let of = lent.of.borrow();
        let mut layers = overrides.into_iter().flatten().map(Some).chain([None]);
        layers.find_map(|over| {
            let at = (obj, prop, over);
            let all = of.get(&at)?;
            all.iter()
                .any(|(_, o)| o.as_ptr() == Rc::as_ptr(own))
                .then_some(at)
        })
    }

    /// The override `id` let go of `at`: the members lent of it are lent of
    /// the layer `left` says holds them now, after those lent of that one,
    /// which took theirs before. Those of an override whose value nothing
    /// was given over are gone with it.
    pub(crate) fn lent_let_go(&self, at: (ObjectId, PropIndex), id: OverrideId, left: Leftover) {
        let lent = self.extension::<LentMembers>();
        let mut of = lent.of.borrow_mut();
        let on = |layer| (at.0, at.1, layer);
        let lent_of_it = of.remove(&on(Some(id)));
        match left {
            Leftover::Gone => {}
            Leftover::Left(to) => {
                if let Some(all) = lent_of_it {
                    of.entry(on(to)).or_default().extend(all);
                }
            }
            Leftover::Raised { from, to } => {
                // What was beneath is what `to` holds now.
                let mut raised = of.remove(&on(from)).unwrap_or_default();
                raised.extend(of.remove(&on(Some(to))).unwrap_or_default());
                if !raised.is_empty() {
                    of.insert(on(Some(to)), raised);
                }
                if let Some(all) = lent_of_it {
                    of.insert(on(from), all);
                }
            }
        }
    }

    /// The override `id` was pushed for nothing but the members held on it.
    pub(crate) fn note_shared(&self, id: OverrideId) {
        let lent = self.extension::<LentMembers>();
        lent.shared.borrow_mut().insert(id);
    }

    /// Whether [`Engine::note_shared`] was told of `id`.
    pub(crate) fn is_shared(&self, id: OverrideId) -> bool {
        let lent = self.extension::<LentMembers>();
        lent.shared.borrow().contains(&id)
    }

    /// [`Engine::is_shared`], for who takes the override off now.
    pub(crate) fn take_shared(&self, id: OverrideId) -> bool {
        let lent = self.extension::<LentMembers>();
        lent.shared.borrow_mut().remove(&id)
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
    fn own_of_lent(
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

    pub(crate) fn is_lent(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        ty: &TypeTag,
        member: &str,
    ) -> bool {
        self.own_of_lent(obj, prop, ty, member).is_some()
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

    /// Gives lent members of `prop` back what they had of their own,
    /// whatever was given to them or to the whole value meanwhile.
    pub fn give_back_members(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        own: Vec<(Atom, OwnMember)>,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        // Where the layer they were lent of went and took them along, they
        // go back on what stands now.
        let at = own
            .iter()
            .find_map(|(_, own)| self.layer_lent_on(obj, prop, own))
            .unwrap_or_else(|| (obj, prop, self.written_layer(obj, prop)));
        let mut back = Vec::new();
        for (name, own) in own {
            let later = self.lent_after(at, &own);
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
        let over = at.2;
        let live = self.members_on(at);
        let members = match &live {
            Some(live) => live.clone(),
            // Something else was given over an override's value and is over
            // it still: these go with that override.
            None if over.is_some() && self.written_layer(obj, prop) != over => return Ok(()),
            // Qt 6.12: the whole value was given or bound meanwhile. What
            // it is now stays, with these members on top.
            None => {
                let ty = self.check_member(obj, prop, first)?;
                let node = self.node_if_any(obj, prop).filter(|_| over.is_none());
                let own = node.and_then(|n| self.graph().base_value(n));
                let now = own.unwrap_or_else(|| self.value_written_on(obj, prop));
                Rc::new(RefCell::new(ValueMembers::on_value(ty, now)))
            }
        };
        for (name, own) in back {
            members.borrow_mut().put_back(&name, own);
        }
        self.members_are(at, members, live.is_some())?;
        // The members held on it went back while this one was lent.
        if let Some(id) = over
            && !self.any_lent(at)
            && self.take_shared(id)
        {
            self.remove_override(obj, prop, id, RestoreMode::BindingOrValue)?;
        }
        Ok(())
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
            None => self.bind_members(obj, prop, members, true, Free::Never),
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
