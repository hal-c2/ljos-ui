//! One member of a value held for as long as a condition does, by a value
//! that may change: what `Binding { target: label; property:
//! "font.pixelSize" }` does.
//!
//! It is lent as a state's member is (`lent_members.rs`), and like a
//! `Binding`'s layer over a whole property it stays what a script gave it
//! meanwhile. Where something else decides the whole value (`font:
//! other.font`, a state's override) the members held share one override of
//! it, which has a record of its own: the whole comes back when the last of
//! them lets go, and the last member a state has of it.

use alloc::boxed::Box;
use alloc::rc::Rc;
use core::cell::RefCell;
use core::mem;

use ljos_reactive::{OverrideId, RestoreMode};

use crate::WriteKind;
use crate::atom::Atom;
use crate::engine::{BindingFn, Engine, OverrideContent};
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::incubator::value_members::{Give, LayerOf, Own, ValueMembers};
use crate::lent_members::{Lent, OwnMember};
use crate::types::TypeTag;
use crate::value::{GivenMembers, Value};

/// A member of a value held ([`Engine::hold_member`]).
pub struct HeldMember {
    at: LayerOf,
    member: Atom,
    /// What the member follows meanwhile, by which it is told whether it
    /// still does.
    by: Rc<RefCell<BindingFn>>,
    /// What `by` gives, where that is a value.
    value: Option<Rc<RefCell<Value>>>,
    /// Where it is written: `url:line:column`.
    written: Rc<str>,
    own: OwnMember,
}

impl core::fmt::Debug for HeldMember {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "HeldMember({:?}, {})", self.at, &*self.member)
    }
}

/// What a member that had `own` has when it is let go of with `mode`, where
/// it was given `last`. `None` leaves it following what held it.
fn left_with(own: Own, mode: RestoreMode, last: Option<Value>) -> Option<Own> {
    let plain = matches!(own, Own::Given(_));
    let restores = match mode {
        RestoreMode::BindingOrValue => true,
        RestoreMode::Binding => !plain,
        RestoreMode::Value => plain,
        RestoreMode::None => false,
    };
    if restores {
        Some(own)
    } else {
        last.map(Own::Given)
    }
}

impl Engine {
    /// Holds `member` of the value `prop` holds at what `lent` says, which
    /// is written at `at` (`url:line:column`), until
    /// [`Engine::let_go_member`]. A value the member does not take leaves
    /// it at what it shows.
    pub fn hold_member(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        member: &str,
        lent: Lent,
        at: &str,
    ) -> Result<HeldMember, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let ty = self.check_member(obj, prop, member)?;
        let over = match self.can_lend_members(obj, prop) {
            true => None,
            false => Some(self.layer_of_held(obj, prop)?),
        };
        let layer = (obj, prop, over);
        let whole = self.value_written_on(obj, prop);
        let (f, value): (BindingFn, _) = match lent {
            Lent::Binding(f) => (f, None),
            Lent::Value(v) => {
                let v = match self.takes_member(&whole, &ty, member, &v) {
                    true => v,
                    false => whole.member(member).unwrap_or(Value::Undefined),
                };
                let value = Rc::new(RefCell::new(v));
                let now = value.clone();
                (Box::new(move |_| Some(now.borrow().clone())), Some(value))
            }
        };
        let by = Rc::new(RefCell::new(f));
        let written: Rc<str> = at.into();
        let give = Give::Lent(by.clone(), written.clone());
        let own = self.lend(layer, ty, whole, member, give);
        if let (Err(_), Some(id)) = (&own, over)
            && !self.any_lent(layer)
            && self.take_shared(id)
        {
            let _ = self.remove_override(obj, prop, id, RestoreMode::BindingOrValue);
        }
        Ok(HeldMember {
            at: layer,
            member: Atom::new(member),
            by,
            value,
            written,
            own: own?,
        })
    }

    /// Assigns `v` to `member` of the value `prop` holds, as a script does:
    /// what it followed ends, and so does a binding of the whole value.
    pub fn assign_member(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        member: &str,
        v: &Value,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let at = (obj, prop, Atom::new(member));
        self.write_member(at, v, WriteKind::Imperative, true)
    }

    /// The override the members held of `prop` share, where they are not
    /// among the property's own.
    fn layer_of_held(&self, obj: ObjectId, prop: PropIndex) -> Result<OverrideId, EngineError> {
        let node = self.node_if_any(obj, prop);
        let top = node.and_then(|n| self.graph().written_override(n));
        if let Some(id) = top
            && self.is_shared(id)
        {
            return Ok(id);
        }
        let now = self.untrack(|| self.read(obj, prop));
        let id = self.push_override_to_let_go(obj, prop, OverrideContent::Value(now))?;
        self.note_shared(id);
        Ok(id)
    }

    /// The layer the member `held` holds is on now: an override it was
    /// held on may have let go.
    fn held_on(&self, held: &HeldMember) -> LayerOf {
        let (obj, prop, _) = held.at;
        self.layer_lent_on(obj, prop, &held.own).unwrap_or(held.at)
    }

    /// Whether `v` changes `member` of `whole`, of the type `ty`: it does
    /// not take every value, and a font given no size stays what it is.
    fn takes_member(&self, whole: &Value, ty: &TypeTag, member: &str, v: &Value) -> bool {
        let mut whole = GivenMembers::new(whole.clone());
        self.give_member(&mut whole, ty, member, v) == Ok(true)
    }

    /// Whether the member is still what `held` gives.
    fn still_held(&self, held: &HeldMember) -> bool {
        self.members_on(held.at)
            .is_some_and(|m| m.borrow().is_lent_to(&held.member, &held.by))
    }

    /// `held` gives its member `v` though another took that later: the
    /// last to write counts. The other gives back, if anything, the value
    /// it took the member from. Whether there is such another.
    fn give_over_later(&self, held: &HeldMember, value: &RefCell<Value>, v: &Value) -> bool {
        let (obj, prop, over) = held.at;
        let Some(later) = self.lent_after(held.at, &held.own) else {
            return false;
        };
        let to_it = later.borrow().is_by(&held.by);
        let node = self.node_if_any(obj, prop);
        if node.and_then(|n| self.graph().written_override(n)) != over {
            // Something else decides the whole value: it is for later.
            if to_it {
                value.replace(v.clone());
            }
            return to_it;
        }
        let was = value.replace(v.clone());
        if to_it {
            // Outside the borrow: dropping what it kept may run a type's code.
            let kept = later.replace(Own::Given(was));
            drop(kept);
        }
        let Ok(ty) = self.check_member(obj, prop, &held.member) else {
            return true;
        };
        let live = self.members_on(held.at);
        let members = live.clone().unwrap_or_else(|| {
            let now = self.value_written_on(obj, prop);
            Rc::new(RefCell::new(ValueMembers::on_value(ty, now)))
        });
        members.borrow_mut().fix(&held.member, v.clone());
        let _ = self.members_are(held.at, members, live.is_some());
        true
    }

    /// The value `held` holds its member at is `v` from now on. A member
    /// given something else since is taken again, and still goes back to
    /// what it had first. A value it does not take changes nothing.
    pub fn give_held_member(&self, held: &mut HeldMember, v: Value) {
        held.at = self.held_on(held);
        let (obj, prop, _) = held.at;
        let (Some(value), Ok(ty)) = (&held.value, self.check_member(obj, prop, &held.member))
        else {
            return;
        };
        let shown = self.untrack(|| self.peek(obj, prop));
        if !self.takes_member(&shown, &ty, &held.member, &v) {
            return;
        }
        if self.still_held(held) {
            *value.borrow_mut() = v;
            self.members_changed(obj, prop);
            return;
        }
        if self.give_over_later(held, value, &v) {
            return;
        }
        let again = self.hold_member(obj, prop, &held.member, Lent::Value(v), &held.written);
        let Ok(again) = again else {
            return;
        };
        let first = mem::replace(held, again);
        if first.at == held.at {
            held.own.0.swap(&first.own.0);
        } else {
            self.let_go_member(first, RestoreMode::BindingOrValue);
        }
    }

    /// Lets go of the member, which has what it had of its own again, as
    /// `mode` says. What it was given meanwhile stays instead.
    pub fn let_go_member(&self, held: HeldMember, mode: RestoreMode) {
        let at = self.held_on(&held);
        let later = self.lent_after(at, &held.own);
        let HeldMember {
            member,
            by,
            value,
            own,
            ..
        } = held;
        // Nobody else holds it but for the length of a call.
        let Some(own) = Rc::into_inner(own.0).map(RefCell::into_inner) else {
            return;
        };
        let last = value.map(|v| v.borrow().clone());
        // Where it has not, the later one was written over (`give_over_later`),
        // and what stands may be the value this one gave.
        if let Some(later) = later
            && later.borrow().is_by(&by)
        {
            if let Some(own) = left_with(own, mode, last) {
                *later.borrow_mut() = own;
            }
            return;
        }
        let live = self.members_on(at);
        let ours = match &live {
            Some(m) if m.borrow().is_lent_to(&member, &by) => true,
            Some(m) if m.borrow().binds(&member) => false,
            // Qt 6.12: the value it has already, written, is not given.
            _ => last.is_some() && self.shows_on(at, &member) == last,
        };
        let (obj, prop, over) = at;
        if let Some(id) = over
            && !self.any_lent(at)
            && self.take_shared(id)
        {
            let _ = match ours {
                true => self.remove_override(obj, prop, id, mode),
                false => self.let_go_override(obj, prop, id, mode),
            };
            return;
        }
        if !ours {
            return;
        }
        let (Some(own), Ok(ty)) = (
            left_with(own, mode, last),
            self.check_member(obj, prop, &member),
        ) else {
            return;
        };
        let members = live.clone().unwrap_or_else(|| {
            let now = self.value_written_on(obj, prop);
            Rc::new(RefCell::new(ValueMembers::on_value(ty, now)))
        });
        members.borrow_mut().put_back(&member, own);
        let _ = self.members_are(at, members, live.is_some());
    }

    /// What `member` is on the layer `at`, where that is what a write goes
    /// to.
    fn shows_on(&self, (obj, prop, over): LayerOf, member: &str) -> Option<Value> {
        let node = self.node_if_any(obj, prop)?;
        if self.graph().written_override(node) != over {
            return None;
        }
        self.value_written_on(obj, prop).member(member)
    }
}
