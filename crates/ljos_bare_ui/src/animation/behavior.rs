//! `Behavior`: the animation a property runs whenever its value changes.
//!
//! A `Behavior on x` stands in front of `x` (an engine interceptor). A
//! value on its way in, from a write or from the property's binding, is
//! held back, and the Behavior's animation takes the property there from
//! the value it shows now. A new value while that is under way starts the
//! animation again from where the property is: Qt's retargeting rule.
//!
//! Nothing animates into the state an object is created in: until the
//! Behavior is completed, what comes in goes in as it is.
//!
//! Left out from the desktop: a Behavior on a member of a value
//! (`Behavior on font.pixelSize`), and following a change of state (a
//! device program has no `states`).

use alloc::rc::Rc;

use ljos_engine::{
    Atom, Engine, Interception, LjosObject, ObjectFlags, ObjectId, PropIndex, QtObject, TypeTag,
    Value, WriteKind,
};

use super::driver;
use super::timeline::Defaults;

/// `Behavior` (QtQuick).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Behavior",
    extends = QtObject,
    default = "animation"
)]
pub struct Behavior {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify)]
    pub animation: Option<ObjectId>,
    /// The value the property is on its way to; `undefined` until the
    /// first one arrives.
    #[ljos(notify, readonly)]
    pub target_value: Value,
    #[ljos(group)]
    pub target_property: BehaviorTarget,
    /// The ticket of the value a binding handed over that the animation
    /// has yet to be started for. Tickets, not the values: two empty
    /// lists are never equal, though one may be the same value handed on.
    #[ljos(skip)]
    waiting: Option<u64>,
    /// The ticket of the last value `targetValue` was given.
    #[ljos(skip)]
    target_ticket: u64,
    /// The last ticket given out.
    #[ljos(skip)]
    tickets: u64,
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            enabled: true,
            animation: None,
            target_value: Value::Undefined,
            target_property: BehaviorTarget::default(),
            waiting: None,
            target_ticket: 0,
            tickets: 0,
        }
    }
}

/// The `targetProperty` group of [`Behavior`]: what it was declared on.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "BehaviorTarget", uncreatable, plain_object)]
pub struct BehaviorTarget {
    #[ljos(notify, readonly)]
    pub name: Atom,
    #[ljos(notify, readonly)]
    pub object: Option<ObjectId>,
}

/// Puts `behavior` in front of `prop` of `target` (`Behavior on prop`).
pub(crate) fn attach(engine: &Engine, behavior: ObjectId, target: ObjectId, prop: PropIndex) {
    let info = engine
        .meta_of(target)
        .and_then(|m| m.property(prop).map(|p| (p.name.clone(), p.ty.clone())));
    let Some((name, ty)) = info else {
        return;
    };
    for (path, v) in [
        ("targetProperty.name", Value::string(name)),
        ("targetProperty.object", Value::Object(target)),
    ] {
        if let Ok(p) = engine.property_index(behavior, path) {
            let _ = engine.write_internal(behavior, p, v, WriteKind::Imperative);
        }
    }
    engine.set_interceptor(
        target,
        prop,
        Some(Rc::new(move |e, v, how| {
            intercept(e, behavior, (target, prop), &ty, v, how)
        })),
    );
    // A binding runs when it is read, and a property nothing reads (one
    // of an object's own, say) would never start its Behavior: watched,
    // its binding runs at each change, as Qt's does.
    let _ = engine.watch(target, prop, |_, _| {});
}

/// Whether `behavior` is still being created: what its property is given
/// until then is the value it is created with, which goes in as it is.
fn creating(e: &Engine, behavior: ObjectId) -> bool {
    !e.flags(behavior)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED))
}

/// A value a binding handed over, to wait for its start: its ticket.
fn hand_over(e: &Engine, behavior: ObjectId) -> u64 {
    e.with_mut::<Behavior, _>(behavior, |b| {
        b.tickets += 1;
        b.waiting = Some(b.tickets);
        b.tickets
    })
    .unwrap_or(0)
}

/// Whether the value a binding handed over that waits for its start is
/// the one with `ticket`.
fn waiting_for(e: &Engine, behavior: ObjectId, ticket: u64) -> bool {
    e.with_mut::<Behavior, _>(behavior, |b| b.waiting == Some(ticket))
        .unwrap_or(false)
}

/// Takes the value waiting for its start: any (`None`), or only the one
/// with `ticket`. True if one was taken.
fn take_waiting(e: &Engine, behavior: ObjectId, ticket: Option<u64>) -> bool {
    e.with_mut::<Behavior, _>(behavior, |b| {
        let take = b.waiting.is_some() && ticket.is_none_or(|t| b.waiting == Some(t));
        if take {
            b.waiting = None;
        }
        take
    })
    .unwrap_or(false)
}

/// A value on its way into the property. True: held back, the animation
/// takes the property there.
fn intercept(
    e: &Engine,
    behavior: ObjectId,
    (target, prop): (ObjectId, PropIndex),
    ty: &TypeTag,
    v: &Value,
    how: Interception,
) -> bool {
    if !e.is_alive(behavior) || creating(e, behavior) {
        return false;
    }
    let (enabled, anim) = e.untrack(|| {
        (
            e.read(behavior, Behavior::ENABLED.index).to_boolean(),
            e.read(behavior, Behavior::ANIMATION.index).as_object(),
        )
    });
    let anim = anim.filter(|a| e.is_alive(*a));
    let to = ty.coerce(v).unwrap_or_else(|_| v.clone());
    let defaults = Defaults {
        obj: target,
        prop,
        to: Some(to.clone()),
    };
    let through = match anim {
        Some(a) => !enabled || !driver::moves(e, a, &defaults),
        None => true,
    };
    if how == Interception::Write {
        let _ = e.with_mut::<Behavior, _>(behavior, |b| b.waiting = None);
    }
    let Some(anim) = anim else {
        // `targetValue` is the value that came, animated or not.
        e.after_binding(move |e| {
            note_target(e, behavior, &to);
        });
        return false;
    };
    // A value a binding handed over earlier in this step, whose animation
    // has yet to start: this one takes its place.
    let replaced = take_waiting(e, behavior, None);
    if through {
        // The value goes in as it is; an animation on its way to an
        // older value must not carry on over it.
        match how {
            // The animation has nothing to say about this property, but
            // it still runs.
            Interception::Write if enabled => retarget(e, behavior, anim, &defaults),
            Interception::Write => {
                driver::stop_driven(e, anim);
                note_target(e, behavior, &to);
            }
            // Nothing may be written from inside the binding: the run is
            // dropped now and the rest follows when the binding has given
            // its value.
            Interception::Binding => {
                let had = driver::forget_driven(e, anim);
                e.after_binding(move |e| {
                    if !e.is_alive(behavior) || !e.is_alive(anim) {
                        return;
                    }
                    if enabled {
                        retarget(e, behavior, anim, &defaults);
                        return;
                    }
                    if had {
                        driver::settle_driven(e, anim);
                    }
                    note_target(e, behavior, &to);
                });
            }
        }
        return false;
    }
    // A value that goes and comes back within one step still starts the
    // animation, to where it came back to, as a write does (and as on Qt).
    if !replaced {
        if driver::has_run(e, anim) {
            // Already on its way there.
            if e.untrack(|| e.read(behavior, Behavior::TARGET_VALUE.index)) == to {
                return true;
            }
        } else if e.peek(target, prop) == to {
            // No change, nothing to animate.
            return false;
        }
    }
    match how {
        Interception::Write => retarget(e, behavior, anim, &defaults),
        Interception::Binding => {
            let ticket = hand_over(e, behavior);
            e.after_binding(move |e| {
                // Unless a later value, or a write, came in between.
                if !waiting_for(e, behavior, ticket) || !e.is_alive(anim) {
                    return;
                }
                // What `targetValue` changes runs at the batch's end, not
                // inside the start: a handler may hand the binding a newer
                // value, which is then started instead of this one.
                e.batch(|| {
                    note_target(e, behavior, &to);
                });
                if take_waiting(e, behavior, Some(ticket)) && e.is_alive(anim) {
                    driver::start_driven(e, anim, &defaults, None);
                }
            });
        }
    }
    true
}

/// Gives `targetValue` `to`: the ticket it is given it with, which a
/// newer value given while its handlers run replaces.
fn note_target(e: &Engine, behavior: ObjectId, to: &Value) -> u64 {
    let ticket = e
        .with_mut::<Behavior, _>(behavior, |b| {
            b.tickets += 1;
            b.target_ticket = b.tickets;
            b.tickets
        })
        .unwrap_or(0);
    let _ = e.write_internal(
        behavior,
        Behavior::TARGET_VALUE.index,
        to.clone(),
        WriteKind::Imperative,
    );
    ticket
}

/// Starts the animation towards `defaults.to` from the value the property
/// shows now.
fn retarget(e: &Engine, behavior: ObjectId, anim: ObjectId, defaults: &Defaults) {
    if let Some(to) = &defaults.to {
        let mine = note_target(e, behavior, to);
        // A `targetValue` handler that wrote the property started a run
        // to the newer value: this older one must not replace it.
        let newer = e
            .with_mut::<Behavior, _>(behavior, |b| b.target_ticket != mine)
            .unwrap_or(true);
        if newer {
            return;
        }
    }
    driver::start_driven(e, anim, defaults, None);
}
