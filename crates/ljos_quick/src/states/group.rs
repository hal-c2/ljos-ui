//! The states of one object: which it is in, what that state put where,
//! and the change from one state to the next.
//!
//! A [`Group`] belongs to an item with `states`, or to a `StateGroup`. It
//! stands in front of the object's `state` (an engine interceptor) and
//! follows each state's `when`.
//!
//! Entering a state pushes every change onto the override layer of its
//! property and remembers the layer; leaving takes the layers off in the
//! opposite order. The property's own value or binding was never touched,
//! so it is what shows again. A change of one member of a value
//! (`label.font.italic`) is no layer: the state's takes the place of that
//! member alone, and leaving gives back what the member had.
//!
//! A change of state that one of the object's transitions is for is shown
//! by that transition. The properties are in the new state at once, as
//! far as bindings and layers go; each property that got another value is
//! then held at the value it had (one more layer, on top), the
//! transition's animations move what they name, and when the transition
//! is over the holds come off and the state's values show. A property the
//! transition does not name is not held and has its new value at once,
//! unless a `Behavior` takes it there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{
    Atom, BindingLayer, Color, ConnectionId, CoveredList, Engine, ForeignMember, ForeignValue,
    GivenMembers, HeldMember, Interception, Lent, LogLevel, ObjectId, OverrideContent, OverrideId,
    OwnMember, PropIndex, RestoreMode, TypeTag, Value, handler_name,
};
use ljos_reactive::WriteKind;
use ljos_render::kurbo::{Affine, Point};

use super::place::{Place, member_type, place_of};
use super::types::{
    AnchorChanges, ParentChange, PropertyChanges, State, StateChangeScript, StateGroup,
};
use crate::anchors;
use crate::animation::behavior;
use crate::animation::driver;
use crate::animation::timeline::{Change, ChangeKind, Changes, Timed, action_values, script_names};
use crate::animation::transition;
use crate::item::{AnchorProps, Item, init_item, is_a, is_item, is_unset, scene_transform};
use crate::named::{Named, type_of};

/// The groups by the object each belongs to.
#[derive(Default)]
struct Groups {
    by_owner: RefCell<rustc_hash::FxHashMap<ObjectId, Rc<Group>>>,
    /// Owners whose states wait for [`start`]: a host of content, whose
    /// declared children have no parent until it is complete.
    deferred: RefCell<Vec<ObjectId>>,
}

/// Holds back the states of `owner` until [`start`]. The states are
/// entered when the first of them is complete, which is before the items
/// declared in a host have been given their parent, and a binding of one
/// of them that reads `parent` would see none.
pub(crate) fn defer(engine: &Engine, owner: ObjectId) {
    let groups = engine.extension::<Groups>();
    let mut deferred = groups.deferred.borrow_mut();
    deferred.retain(|o| engine.is_alive(*o));
    if !deferred.contains(&owner) && !groups.by_owner.borrow().contains_key(&owner) {
        deferred.push(owner);
    }
}

/// Gives a deferred owner its states.
pub(crate) fn start(engine: &Engine, owner: ObjectId) {
    let groups = engine.extension::<Groups>();
    let was = {
        let mut deferred = groups.deferred.borrow_mut();
        let before = deferred.len();
        deferred.retain(|o| *o != owner);
        deferred.len() != before
    };
    if was {
        attach(engine, owner);
    }
}

pub(crate) fn is_deferred(engine: &Engine, owner: ObjectId) -> bool {
    engine
        .extension::<Groups>()
        .deferred
        .borrow()
        .contains(&owner)
}

/// The change `change` was given something anew: the state in force that
/// holds it is put in place again, without a transition, as a fresh load
/// enters it.
pub(crate) fn changed(engine: &Engine, change: ObjectId) {
    let groups: Vec<Rc<Group>> = engine
        .extension::<Groups>()
        .by_owner
        .borrow()
        .values()
        .cloned()
        .collect();
    for g in groups {
        let now = g.current.borrow().clone();
        if g.changes_of(engine, &now, &mut Vec::new())
            .contains(&change)
        {
            g.reapply(engine);
        }
    }
}

/// What a state put in place, to be taken away when it is left.
enum Applied {
    Layer {
        obj: ObjectId,
        prop: PropIndex,
        id: OverrideId,
        restore: RestoreMode,
        what: Layer,
        /// Where a binding of the change holds what it says.
        held: BindingLayer,
        /// As [`Pending::members`].
        members: Vec<Atom>,
    },
    /// One member of a value (`font.italic`), and what it had of its own.
    Member {
        /// The property the change names: `whole`, or an alias.
        at: (ObjectId, PropIndex),
        /// The property that holds the value.
        whole: (ObjectId, PropIndex),
        member: Atom,
        own: OwnMember,
        restore: RestoreMode,
    },
    /// The parent `target` had before a `ParentChange`.
    Parent {
        target: ObjectId,
        old: Option<ObjectId>,
    },
    /// Another list in place of one whose entries go in one by one
    /// (`children`), which has no value to lay another over.
    List {
        covered: CoveredList,
        obj: ObjectId,
        prop: PropIndex,
        restore: RestoreMode,
        held: BindingLayer,
    },
    /// A handler in place of the target's own.
    Handler(ConnectionId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// Of a `PropertyChanges`: a transition may animate the way back.
    Property,
    /// Of an `AnchorChanges`, on an anchor line.
    Anchor,
    /// Of a `ParentChange`: the item is put back at once.
    Parent,
}

/// A transition under way.
struct Running {
    transition: ObjectId,
    /// What keeps each animated property away from the state's value.
    holds: Vec<Hold>,
    /// What keeps the anchors of each item being moved out of the way.
    suspended: Vec<(ObjectId, PropIndex, OverrideId)>,
    /// What an action gives a value of its own: its hold stays, as the
    /// state's, when the transition is over as it begins.
    given: Vec<Place>,
}

/// Keeps a property, or one member of its value, at what it was.
struct Hold {
    at: Place,
    kind: ChangeKind,
    by: HoldBy,
}

enum HoldBy {
    Layer(OverrideId),
    Member(HeldMember),
}

impl Hold {
    fn let_go(self, engine: &Engine) {
        let back = RestoreMode::BindingOrValue;
        match self.by {
            HoldBy::Layer(id) => {
                let _ = engine.remove_override(self.at.target, self.at.prop, id, back);
            }
            HoldBy::Member(held) => engine.let_go_member(held, back),
        }
    }
}

pub(crate) struct Group {
    owner: ObjectId,
    state: PropIndex,
    states: PropIndex,
    transitions: PropIndex,
    /// The state the applied changes are of.
    current: RefCell<String>,
    applied: RefCell<Vec<Applied>>,
    /// The state the object starts in has been entered: from here on a
    /// change of state may be animated.
    started: Cell<bool>,
    /// A change is being made. One asked for meanwhile (by a script of
    /// the state) is made when this one is done.
    changing: Cell<bool>,
    again: Cell<bool>,
    /// A state's changes are being put in place without a transition: a
    /// `when` they make pick another state is refused (qml6).
    applying: Cell<bool>,
    /// The state whose `when` asked for the change to be made next.
    asked_by: Cell<Option<ObjectId>>,
    /// The state whose `when` asked for the change being made: that `when`
    /// worked out again meanwhile is a binding loop (qml6).
    going_for: Cell<Option<ObjectId>>,
    /// That state's `when`, turned by the changes it put in place without
    /// a transition: the change it asks for is refused, and the state kept.
    looped: Cell<Option<ObjectId>>,
    running: RefCell<Option<Running>>,
    /// Counts the transitions, so that the end of one that was cut short
    /// is not taken for the end of the present one.
    serial: Cell<u64>,
}

/// How to tell a type that holds states.
type IsOwner = fn(&Engine, ObjectId) -> bool;

/// The types outside this crate that hold states: how to tell one, and its
/// `state`, `states` and `transitions`.
#[derive(Default)]
struct Owners(RefCell<Vec<(IsOwner, [PropIndex; 3])>>);

pub(super) fn register_owner(engine: &Engine, is: IsOwner, props: [PropIndex; 3]) {
    engine
        .extension::<Owners>()
        .0
        .borrow_mut()
        .push((is, props));
}

/// `obj`'s `state`, `states` and `transitions`, for what can hold states.
pub(super) fn owner_props(engine: &Engine, obj: ObjectId) -> Option<[PropIndex; 3]> {
    if is_a::<StateGroup>(engine, obj) {
        return Some([
            StateGroup::STATE.index,
            StateGroup::STATES.index,
            StateGroup::TRANSITIONS.index,
        ]);
    }
    if is_item(engine, obj) {
        return Some([
            Item::STATE.index,
            Item::STATES.index,
            Item::TRANSITIONS.index,
        ]);
    }
    let owners = engine.extension::<Owners>();
    let owners = owners.0.borrow();
    owners
        .iter()
        .find(|(is, _)| is(engine, obj))
        .map(|(_, props)| *props)
}

/// Gives `owner` its states: from here on its `state` and the `when` of
/// each state decide what its states have changed. The state it is in at
/// this moment is entered without a transition. More calls do nothing.
pub(crate) fn attach(engine: &Engine, owner: ObjectId) {
    let groups = engine.extension::<Groups>();
    if groups.by_owner.borrow().contains_key(&owner) {
        return;
    }
    let Some([state, states, transitions]) = owner_props(engine, owner) else {
        return;
    };
    let g = Rc::new(Group {
        owner,
        state,
        states,
        transitions,
        current: RefCell::default(),
        applied: RefCell::default(),
        started: Cell::new(false),
        changing: Cell::new(false),
        again: Cell::new(false),
        applying: Cell::new(false),
        asked_by: Cell::new(None),
        going_for: Cell::new(None),
        looped: Cell::new(None),
        running: RefCell::new(None),
        serial: Cell::new(0),
    });
    {
        let mut by_owner = groups.by_owner.borrow_mut();
        // Now and then, so the map does not keep what is gone.
        if by_owner.len() >= 64 && by_owner.len().is_power_of_two() {
            by_owner.retain(|o, _| engine.is_alive(*o));
        }
        by_owner.insert(owner, Rc::clone(&g));
    }
    // A written `state` is stored here, so that who follows it is told
    // before the changes are made (measured on qml6), and the changes
    // are made before the write returns.
    let on_write = Rc::clone(&g);
    engine.set_interceptor(
        owner,
        state,
        Some(Rc::new(move |e, v, how| match how {
            Interception::Write => {
                let g = &on_write;
                let name = Value::string(v.to_js_string());
                // The watch below must not make the change from inside
                // the write: it is made right after it.
                let was = g.changing.replace(true);
                let _ = e.write_internal(g.owner, g.state, name, WriteKind::Imperative);
                g.changing.set(was);
                g.sync(e);
                true
            }
            Interception::Binding => false,
        })),
    );
    // A bound `state` arrives here.
    let on_change = Rc::clone(&g);
    let _ = engine.watch(owner, state, move |e, _| on_change.sync(e));
    // A nameless state is named for `state` to hold once its `when`
    // picks it, counted over the nameless ones of the item (qml6).
    let nameless = g
        .all_states(engine)
        .into_iter()
        .filter(|s| text(engine, *s, State::NAME.index).is_empty());
    for (n, s) in nameless.enumerate() {
        let name = Value::string(format!("anonymousState{}", n + 1));
        let _ = engine.write_internal(s, State::NAME.index, name, WriteKind::Imperative);
    }
    for s in g.all_states(engine) {
        let on_when = Rc::clone(&g);
        let _ = engine.watch(s, State::WHEN.index, move |e, _| {
            on_when.follow_when(e, Some(s));
        });
    }
    // The `when`s are followed first, as in qml6: a state one picks runs
    // the transition to it, and a state given by name whose `when` is
    // false is left for the base state before it was ever entered.
    let given = text(engine, owner, state);
    g.started.set(true);
    // The transition a `when` runs here is the one from the state given
    // by name, though that state was never entered (qml6).
    g.current.replace(given.clone());
    g.follow_when(engine, None);
    if text(engine, owner, state) == given {
        g.current.replace(String::new());
        // A `state` given where the object is made is told as a change,
        // also when no state has its name, before its state is entered,
        // which runs no transition.
        if !given.is_empty() {
            let was = g.changing.replace(true);
            let _ = engine.notify(owner, state);
            g.changing.set(was);
        }
        g.started.set(false);
        g.sync(engine);
        g.started.set(true);
    }
    // A `when` that is worked out again picks its state again, though it
    // was true before: one given by name meanwhile is left (qml6).
    for s in g.all_states(engine) {
        let on_when = Rc::clone(&g);
        engine.set_interceptor(
            s,
            State::WHEN.index,
            Some(Rc::new(move |e, v, how| {
                // A new value is the watch's to follow.
                let same = || e.peek(s, State::WHEN.index).to_boolean() == v.to_boolean();
                if how != Interception::Binding {
                } else if same() {
                    let g = Rc::clone(&on_when);
                    e.after_binding(move |e| g.follow_when(e, Some(s)));
                } else if on_when.applying.get() && on_when.going_for.get() == Some(s) {
                    on_when.looped.set(Some(s));
                }
                false
            })),
        );
    }
}

/// Gives an item that is complete its states when it has none but was
/// given a `state` or transitions: the state is still told as a change,
/// and a change to a state no state has runs the transitions for it.
pub fn attach_stateless(engine: &Engine, item: ObjectId) {
    let Some([state, _, transitions]) = owner_props(engine, item) else {
        return;
    };
    if is_deferred(engine, item)
        || engine
            .extension::<Groups>()
            .by_owner
            .borrow()
            .contains_key(&item)
    {
        return;
    }
    let given = !text(engine, item, state).is_empty();
    if given || !objects(engine, item, transitions).is_empty() {
        attach(engine, item);
    }
}

fn objects(engine: &Engine, obj: ObjectId, prop: PropIndex) -> Vec<ObjectId> {
    match engine.untrack(|| engine.read(obj, prop)) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| engine.is_alive(*o))
            .collect(),
        _ => Vec::new(),
    }
}

fn text(engine: &Engine, obj: ObjectId, prop: PropIndex) -> String {
    engine
        .untrack(|| engine.read(obj, prop))
        .to_js_string()
        .to_string()
}

/// How a state's change gives `v` to a property of type `ty` where Qt
/// converts it otherwise than an assignment does (measured on qml6): a
/// colour given a bool, a number, an array or an object is an invalid
/// colour, without a warning, but one given a function is refused; and an
/// int given an array or an object is refused, with a warning. `None` for
/// what converts as an assignment does.
fn converted(engine: &Engine, ty: &TypeTag, v: &Value) -> Option<Result<Value, &'static str>> {
    match (ty, v) {
        (TypeTag::Color, Value::Js(_)) if engine.is_callable(v) => Some(Err(
            "Unable to assign a function to a property of any type other than var.",
        )),
        (
            TypeTag::Color,
            Value::Bool(_)
            | Value::Int(_)
            | Value::Real(_)
            | Value::List(_)
            | Value::Map(_)
            | Value::Js(_),
        ) => Some(Ok(Value::Color(Color::INVALID))),
        (TypeTag::Int, Value::List(_) | Value::Map(_) | Value::Js(_)) => {
            Some(Err("Unable to assign QJSValue to int"))
        }
        _ => None,
    }
}

/// The type a state's change of a `ty` property asks its expression for:
/// one that [`converted`] treats apart is asked for as it comes.
fn asked(ty: &TypeTag) -> TypeTag {
    match ty {
        TypeTag::Color | TypeTag::Int => TypeTag::Var,
        _ => ty.clone(),
    }
}

/// What an expression of a state's change gives `ty`: `None`, keeping what
/// the property has, for what fails or is refused.
fn given_as(engine: &Engine, at: &str, ty: &TypeTag, v: Option<Value>) -> Option<Value> {
    let v = engine.typed(v?, ty);
    match converted(engine, ty, &v) {
        Some(Ok(v)) => Some(v),
        Some(Err(why)) => {
            engine.warn(format!("{at}: {why}"));
            None
        }
        // Refused here rather than where the property takes it, so that
        // the warning is the change's and is held with its binding's.
        None => match ty {
            TypeTag::Enum(_) | TypeTag::Flags(_) | TypeTag::Object(_) => Some(v),
            _ => match ty.coerce(&v) {
                Ok(_) => Some(v),
                Err(why) => {
                    engine.warn(format!("{at}: {why}"));
                    None
                }
            },
        },
    }
}

/// The type an `explicit` change asks its expression for: as [`asked`], but
/// what [`variant_as`] converts itself is asked for as it comes.
fn asked_once(ty: &TypeTag) -> TypeTag {
    match ty {
        TypeTag::Real | TypeTag::Bool | TypeTag::String | TypeTag::Url => TypeTag::Var,
        _ => asked(ty),
    }
}

/// What a plain value of a state's change gives `ty`: one written out, or
/// one an `explicit` change worked out once. `None` keeps what the property
/// has.
// Qt 6.12: such a value is a variant, and a number, a bool, a text or a url
// that cannot be made of it stays what it was without a word, where a binding
// makes a real NaN or warns.
pub(super) fn variant_as(engine: &Engine, at: &str, ty: &TypeTag, v: Value) -> Option<Value> {
    let number = matches!(
        v,
        Value::Int(_) | Value::Real(_) | Value::Enum(_) | Value::Bool(_)
    );
    let taken = match (ty, &v) {
        (TypeTag::Real, Value::String(s)) => return number_of(s).map(Value::Real),
        (TypeTag::Bool, Value::String(s)) => {
            let no = s.is_empty() || s.as_str() == "0" || s.eq_ignore_ascii_case("false");
            return Some(Value::Bool(!no));
        }
        (TypeTag::Real | TypeTag::Bool, _) => number,
        (TypeTag::Int, Value::String(_)) => ty.coerce(&v).is_ok(),
        (TypeTag::Int, _) => number,
        (TypeTag::String, Value::Undefined | Value::List(_) | Value::Map(_) | Value::Js(_)) => {
            false
        }
        (TypeTag::String | TypeTag::Url, _) => ty.coerce(&v).is_ok(),
        (
            TypeTag::Point
            | TypeTag::Size
            | TypeTag::Rect
            | TypeTag::Font
            | TypeTag::Vector2d
            | TypeTag::Vector3d
            | TypeTag::Vector4d
            | TypeTag::Quaternion,
            Value::String(_),
        ) => ty.coerce(&v).is_ok(),
        _ => return given_as(engine, at, ty, ty.from_variant(v)),
    };
    if taken { ty.from_variant(v) } else { None }
}

/// What a state's change lends a member of the type `ty`
/// ([`member_type`]): `None` where it leaves the member as it is.
pub(super) fn lent_of(
    engine: &Engine,
    at: &str,
    ty: &TypeTag,
    value: ForeignValue,
    explicit: bool,
) -> Option<Lent> {
    let v = match value {
        ForeignValue::Handler(_) => return None,
        ForeignValue::Binding(f) if explicit => engine.untrack(|| f(engine, &TypeTag::Var))?,
        ForeignValue::Binding(f) => {
            return Some(Lent::Binding(Box::new(move |e| f(e, &TypeTag::Var))));
        }
        ForeignValue::Value(v) if !explicit && is_expression(&v) => {
            return Some(Lent::Binding(Box::new(move |_| Some(v.clone()))));
        }
        ForeignValue::Value(v) => v,
    };
    // A member reads an array a script holds as the list it is.
    variant_as(engine, at, ty, engine.plain(&v)).map(Lent::Value)
}

/// Whether a value written out is an expression to Qt, which converts it as
/// a binding's value is.
fn is_expression(v: &Value) -> bool {
    matches!(
        v,
        Value::Undefined | Value::List(_) | Value::Map(_) | Value::Js(_)
    )
}

/// The number a text is as a variant: a decimal one, `inf` or `nan`. Not
/// what a script makes of it, to which `""` is 0 and `0x10` is 16.
fn number_of(text: &str) -> Option<f64> {
    let text = text.trim();
    let n: f64 = text.parse().ok()?;
    let word = text.trim_start_matches(['+', '-']);
    let named = word.eq_ignore_ascii_case("inf") || word.eq_ignore_ascii_case("nan");
    (n.is_finite() || named).then_some(n)
}

/// The members of one value (`font`) that the changes of a state give.
struct Part {
    target: ObjectId,
    prop: PropIndex,
    ty: TypeTag,
    members: Vec<PartMember>,
}

struct PartMember {
    name: Atom,
    value: ForeignValue,
    /// Where it is written: `url:line:column`.
    at: String,
    /// What it last gave that the member takes: it stays that when a run
    /// fails, as each member has a binding of its own in Qt.
    last: Option<Value>,
    /// What it gave since that the member does not take, told of once.
    refused: Option<Value>,
}

/// Which values that a member does not take are told of.
#[derive(Clone, Copy, PartialEq)]
enum Tell {
    // Qt 6.12: an `explicit` change leaves such a member as it is and says
    // nothing, and so does a value written out.
    None,
    /// Those that are not told of yet.
    New,
    /// All: what is said takes the place of what the run before said.
    All,
}

/// `value`, of the type `ty`, with what each of `members` gives now.
fn with_members(
    engine: &Engine,
    ty: &TypeTag,
    value: Value,
    members: &mut [PartMember],
    tell: Tell,
) -> Value {
    let mut value = GivenMembers::new(value);
    for m in members {
        let given = match &m.value {
            ForeignValue::Value(v) => Some(v.clone()),
            ForeignValue::Binding(f) => f(engine, &TypeTag::Var),
            ForeignValue::Handler(_) => None,
        };
        let plain = tell == Tell::None || matches!(m.value, ForeignValue::Value(_));
        let given = if plain {
            let shown = value.clone().into_value().member(&m.name);
            let ty = member_type(ty, &m.name, shown.as_ref());
            // A member reads an array a script holds as the list it is.
            given.and_then(|v| variant_as(engine, &m.at, &ty, engine.plain(&v)))
        } else {
            given
        };
        let taken = given
            .as_ref()
            .map(|v| engine.give_member(&mut value, ty, &m.name, v));
        match taken {
            Some(Ok(true)) => {
                m.last = given;
                m.refused = None;
                continue;
            }
            Some(Ok(false)) => m.refused = None,
            Some(Err(why)) if tell == Tell::All || m.refused != given => {
                if !plain {
                    engine.warn(format!("{}: {why}", m.at));
                }
                m.refused = given;
            }
            _ => {}
        }
        if let Some(last) = &m.last {
            // It took this one before.
            let _ = engine.give_member(&mut value, ty, &m.name, last);
        }
    }
    value.into_value()
}

/// What one change of state gathers on its way.
#[derive(Default)]
struct Round {
    /// What each property was before anything was done to it.
    before: Vec<Before>,
    /// The items whose anchors the old or the new state changes.
    anchored: Vec<ObjectId>,
    /// The named scripts of the state entered.
    scripts: Vec<(Atom, ObjectId, PropIndex)>,
    /// The property changes in a row, to be put in place together once
    /// every property they change is noted ([`Group::flush`]).
    pending: Vec<Pending>,
    /// The properties the state entered binds: the binding, put back once
    /// the transition is over, has the last word over a PropertyAction.
    bound: Vec<Place>,
    /// A transition is to show the change: the scripts it does not run
    /// wait in `later` until it has started (qml6).
    transition: bool,
    later: Vec<ObjectId>,
    /// The properties the state left was to give back, and how: a state
    /// entered that would not give one back gives it back so (qml6).
    restoring: Vec<(ObjectId, PropIndex, Option<Atom>, RestoreMode)>,
    /// The changes of one member of a value, put in place with `pending`.
    lent: Vec<PendingMember>,
}

/// A change of one member of a value that is on its way in.
struct PendingMember {
    /// The property the change names: `whole`, or an alias.
    at: (ObjectId, PropIndex),
    /// The property that holds the value.
    whole: (ObjectId, PropIndex),
    member: Atom,
    lent: Lent,
    /// Where it is written: `url:line:column`.
    written: String,
    restore: RestoreMode,
}

impl PendingMember {
    fn is_value(&self) -> bool {
        matches!(self.lent, Lent::Value(_))
    }

    fn is_of(&self, other: &PendingMember) -> bool {
        (self.whole, &self.member) == (other.whole, &other.member)
    }

    fn place(&self, engine: &Engine) -> Place {
        changed_place(engine, self.at, &self.member)
    }
}

/// Members of one value on their way back to what they had of their own.
struct GivenBack {
    whole: (ObjectId, PropIndex),
    /// Keeps the value from showing them until every other is back too.
    hold: OverrideId,
    own: Vec<(Atom, OwnMember)>,
}

/// Holds every changed property at the value it had, so that an animation
/// that begins later still begins there.
fn hold_starts(engine: &Engine, changes: &Changes, starts: &[Value]) -> Vec<Hold> {
    let mut holds = Vec::new();
    for (c, before) in changes.list.iter().zip(starts) {
        let Place { target, prop, .. } = c.at;
        let by = match &c.at.member {
            None => engine
                .push_override_as_write(target, prop, OverrideContent::Value(before.clone()))
                .map(HoldBy::Layer),
            Some(member) => engine
                .hold_member(target, prop, member, Lent::Value(before.clone()), "")
                .map(HoldBy::Member),
        };
        if let Ok(by) = by {
            holds.push(Hold {
                at: c.at.clone(),
                kind: c.kind,
                by,
            });
        }
    }
    holds
}

/// Hands what the change of state changed to the Behaviors, but for what
/// is in `busy`: the transition has it, or the state binds it.
fn follow_changes(engine: &Engine, changed: &[Changed], busy: &[&Place]) {
    for c in changed {
        let busy = busy
            .iter()
            .filter(|b| (b.target, b.prop) == (c.target, c.prop));
        // The members of it that are busy, unless the whole of it is.
        let busy: Option<Vec<&Atom>> = busy.map(|b| b.member.as_ref()).collect();
        if let Some(busy) = busy {
            behavior::follow(engine, (c.target, c.prop), &c.before, &c.after, &busy);
        }
    }
}

/// What keeps a change from showing until its transition shows it.
struct Held {
    holds: Vec<Hold>,
    suspended: Vec<(ObjectId, PropIndex, OverrideId)>,
    /// What the state binds.
    bound: Vec<Place>,
    /// What a Behavior may take to its new value.
    changed: Vec<Changed>,
}

/// One layer a `PropertyChanges` is to put on a property.
struct Pending {
    target: ObjectId,
    prop: PropIndex,
    content: OverrideContent,
    restore: RestoreMode,
    held: BindingLayer,
    /// The members the change names, where it names no more than those.
    members: Vec<Atom>,
}

impl Pending {
    fn places(&self) -> Vec<Place> {
        places(self.target, self.prop, &self.members)
    }
}

/// These members of what `prop` holds, or the whole of it if there are none.
fn places(target: ObjectId, prop: PropIndex, members: &[Atom]) -> Vec<Place> {
    if members.is_empty() {
        return vec![Place::of(target, prop)];
    }
    let at = |member: &Atom| Place {
        member: Some(member.clone()),
        ..Place::of(target, prop)
    };
    members.iter().map(at).collect()
}

/// What a change of one member of a value changes, named through `at`: that
/// member of `at`, or all of an `at` that is an alias of the member.
fn changed_place(engine: &Engine, at: (ObjectId, PropIndex), member: &Atom) -> Place {
    let alias = engine.member_place(at.0, at.1).1.is_some();
    Place {
        member: (!alias).then(|| member.clone()),
        ..Place::of(at.0, at.1)
    }
}

/// What a property was before a change of state.
struct Before {
    target: ObjectId,
    prop: PropIndex,
    /// The whole value.
    value: Value,
    /// Who may animate it from there.
    kind: ChangeKind,
    /// The members of it the states change, if no more than those.
    members: Option<Vec<Atom>>,
}

/// A property that has another value than before the change of state.
struct Changed {
    target: ObjectId,
    prop: PropIndex,
    before: Value,
    after: Value,
}

impl Before {
    /// Adds what changed to `changes`, and what each was to `starts`.
    fn changes(
        self,
        engine: &Engine,
        changes: &mut Changes,
        starts: &mut Vec<Value>,
    ) -> Option<Changed> {
        let Before {
            target,
            prop,
            value: before,
            kind,
            members,
        } = self;
        let after = engine.untrack(|| engine.read(target, prop));
        for at in places(target, prop, members.as_deref().unwrap_or_default()) {
            let (was, to) = match &at.member {
                None => (before.clone(), after.clone()),
                Some(m) => match (before.member(m), after.member(m)) {
                    (Some(was), Some(to)) => (was, to),
                    _ => continue,
                },
            };
            if was != to {
                changes.list.push(Change { at, to, kind });
                starts.push(was);
            } else if kind == ChangeKind::Property {
                changes.kept.push(Change { at, to, kind });
            }
        }
        (kind == ChangeKind::Property && after != before).then_some(Changed {
            target,
            prop,
            before,
            after,
        })
    }
}

impl Round {
    /// Notes what `prop` shows, unless it is noted already: the first
    /// value is the one a transition starts from. A Behavior still on its
    /// way to an older state's value is ended, so that nothing of it is
    /// in the way of the layers to come.
    ///
    /// With a `member` only that one of the value changes, as far as is
    /// known.
    fn note(
        &mut self,
        engine: &Engine,
        (target, prop): (ObjectId, PropIndex),
        member: Option<&Atom>,
        kind: ChangeKind,
    ) {
        let noted = self
            .before
            .iter_mut()
            .find(|b| (b.target, b.prop) == (target, prop));
        let Some(noted) = noted else {
            let value = engine.untrack(|| engine.read(target, prop));
            behavior::release(engine, target, prop, member);
            self.before.push(Before {
                target,
                prop,
                value,
                kind,
                members: member.map(|m| vec![m.clone()]),
            });
            return;
        };
        let Some(members) = &mut noted.members else {
            return;
        };
        match member {
            Some(m) if members.contains(m) => return,
            Some(m) => members.push(m.clone()),
            None => noted.members = None,
        }
        behavior::release(engine, target, prop, member);
    }

    /// Says where `prop` starts from, whatever it shows.
    fn start_at(
        &mut self,
        engine: &Engine,
        target: ObjectId,
        prop: PropIndex,
        value: Value,
        kind: ChangeKind,
    ) {
        behavior::release(engine, target, prop, None);
        self.before.retain(|b| (b.target, b.prop) != (target, prop));
        self.before.push(Before {
            target,
            prop,
            value,
            kind,
            members: None,
        });
    }

    /// Adds a change of a whole property. The members of it that a change
    /// before it gives are gone with the value they were of.
    fn give(&mut self, engine: &Engine, p: Pending) {
        if let (whole, None) = engine.member_place(p.target, p.prop) {
            self.lent.retain(|m| m.whole != whole);
        }
        self.pending.push(p);
    }

    /// What the changes so far give the whole of the property `whole`.
    fn whole_given(
        &self,
        engine: &Engine,
        whole: (ObjectId, PropIndex),
    ) -> Option<&OverrideContent> {
        let mut last = None;
        for p in &self.pending {
            if engine.member_place(p.target, p.prop) == (whole, None) {
                if !matches!(p.content, OverrideContent::Value(_)) {
                    return Some(&p.content);
                }
                last = Some(&p.content);
            }
        }
        last
    }

    /// How a change that would not give back what it is `restore`d to does
    /// it after all: as the state left was to (qml6).
    fn restored(
        &self,
        restore: RestoreMode,
        (obj, prop): (ObjectId, PropIndex),
        member: Option<&Atom>,
    ) -> RestoreMode {
        if restore != RestoreMode::None {
            return restore;
        }
        self.restoring
            .iter()
            .find(|(o, p, m, _)| (*o, *p, m.as_ref()) == (obj, prop, member))
            .map_or(restore, |(.., r)| *r)
    }
}

impl Group {
    fn all_states(&self, engine: &Engine) -> Vec<ObjectId> {
        objects(engine, self.owner, self.states)
            .into_iter()
            .filter(|s| is_a::<State>(engine, *s))
            .collect()
    }

    fn find(&self, engine: &Engine, name: &str) -> Option<ObjectId> {
        if name.is_empty() {
            return None;
        }
        self.all_states(engine)
            .into_iter()
            .find(|s| text(engine, *s, State::NAME.index) == name)
    }

    /// One `when` changed: the object is in the first state whose `when`
    /// is true, and in the base state when the one that held it there
    /// stopped being true.
    fn follow_when(self: &Rc<Self>, engine: &Engine, by: Option<ObjectId>) {
        if let Some(s) = by
            && (self.going_for.get() == by || self.looped.get() == by)
        {
            self.looped.set(None);
            engine.warn_binding_loop(s, State::WHEN.index);
            return;
        }
        let conditional = |s: ObjectId| !is_unset(engine, s, State::WHEN.index);
        let holds = |s: ObjectId| {
            engine
                .untrack(|| engine.read(s, State::WHEN.index))
                .to_boolean()
        };
        let states = self.all_states(engine);
        let now = text(engine, self.owner, self.state);
        let want = match states.iter().find(|s| conditional(**s) && holds(**s)) {
            Some(s) => text(engine, *s, State::NAME.index),
            // A state entered by name is not left because a condition
            // somewhere is false.
            None if self.find(engine, &now).is_some_and(conditional) => String::new(),
            None => return,
        };
        if want == now {
            return;
        }
        if self.applying.get() {
            engine.log(
                LogLevel::Warning,
                "qml",
                "<Unknown File>: QML StateGroup: Can't apply a state change as part of a state definition.",
            );
            return;
        }
        let was = self.changing.replace(true);
        let _ = engine.write_internal(
            self.owner,
            self.state,
            Value::string(want),
            WriteKind::Imperative,
        );
        self.changing.set(was);
        self.asked_by.set(by);
        self.sync(engine);
    }

    /// Brings what is applied in line with `state`.
    fn sync(self: &Rc<Self>, engine: &Engine) {
        if self.changing.replace(true) {
            self.again.set(true);
            return;
        }
        // Bounded: two scripts that send each other back and forth must
        // not hang the engine.
        for _ in 0..64 {
            self.again.set(false);
            let want = text(engine, self.owner, self.state);
            let from = self.current.borrow().clone();
            if want != from {
                *self.current.borrow_mut() = want.clone();
                let by = self.asked_by.take();
                let (applying, going_for) = (self.applying.get(), self.going_for.replace(by));
                self.go(engine, &from, &want);
                self.applying.set(applying);
                self.going_for.set(going_for);
            }
            if !self.again.get() {
                break;
            }
        }
        self.changing.set(false);
    }

    /// The changes of the state called `name`, those of the states it
    /// extends first.
    fn changes_of(&self, engine: &Engine, name: &str, seen: &mut Vec<ObjectId>) -> Vec<ObjectId> {
        let Some(state) = self.find(engine, name) else {
            return Vec::new();
        };
        if seen.contains(&state) {
            return Vec::new();
        }
        seen.push(state);
        let base = text(engine, state, State::EXTEND.index);
        let mut out = self.changes_of(engine, &base, seen);
        out.extend(objects(engine, state, State::CHANGES.index));
        out
    }

    /// Ends the transition under way where it is. Its properties are
    /// noted as they show, which is where the next one starts.
    fn interrupt(&self, engine: &Engine, round: &mut Round) {
        let Some(run) = self.running.borrow_mut().take() else {
            return;
        };
        self.serial.set(self.serial.get() + 1);
        driver::forget_driven(engine, run.transition);
        // An item on its way to a place in another parent has no place to go
        // on from once it is given back.
        let holds = run.holds.iter();
        for hold in holds.filter(|h| h.kind == ChangeKind::Property) {
            let Place {
                target,
                prop,
                member,
            } = &hold.at;
            round.note(engine, (*target, *prop), member.as_ref(), hold.kind);
        }
        for hold in run.holds {
            hold.let_go(engine);
        }
        for (obj, prop, id) in run.suspended {
            if !round.anchored.contains(&obj) {
                round.anchored.push(obj);
            }
            let _ = engine.remove_override(obj, prop, id, RestoreMode::BindingOrValue);
        }
        transition::show_running(engine, run.transition, false);
    }

    /// The transition is over: the state's values show.
    fn settle(&self, engine: &Engine) {
        let Some(run) = self.running.borrow_mut().take() else {
            return;
        };
        engine.batch(|| {
            for hold in run.holds {
                if !run.given.contains(&hold.at) {
                    hold.let_go(engine);
                    continue;
                }
                match hold.by {
                    HoldBy::Layer(id) => self.keep(hold.at.target, hold.at.prop, id),
                    HoldBy::Member(held) => engine.let_go_member(held, RestoreMode::None),
                }
            }
            for (obj, prop, id) in run.suspended {
                let _ = engine.remove_override(obj, prop, id, RestoreMode::BindingOrValue);
            }
            transition::show_running(engine, run.transition, false);
        });
    }

    /// Makes the hold `id` of `prop` one more layer of the state in force,
    /// taken off as the state's own change of the property is.
    fn keep(&self, obj: ObjectId, prop: PropIndex, id: OverrideId) {
        let mut applied = self.applied.borrow_mut();
        let restore = applied
            .iter()
            .find_map(|a| match a {
                Applied::Layer {
                    obj: o,
                    prop: p,
                    restore,
                    ..
                }
                | Applied::Member {
                    at: (o, p),
                    restore,
                    ..
                } if *o == obj && *p == prop => Some(*restore),
                _ => None,
            })
            .unwrap_or(RestoreMode::BindingOrValue);
        applied.push(Applied::Layer {
            obj,
            prop,
            id,
            restore,
            what: Layer::Property,
            held: BindingLayer::OWN,
            members: Vec::new(),
        });
    }

    /// Leaves the state called `from` for the one called `to`.
    fn go(self: &Rc<Self>, engine: &Engine, from: &str, to: &str) {
        let shown = engine.batch(|| {
            let mut round = Round::default();
            self.interrupt(engine, &mut round);
            let chosen = if self.started.get() {
                let all = objects(engine, self.owner, self.transitions);
                transition::choose(engine, &all, from, to)
            } else {
                None
            };
            self.applying.set(chosen.is_none());
            let anims = chosen.map_or_else(Vec::new, |(t, _)| transition::animations(engine, t));
            let deferred = script_names(engine, &anims);
            let values = action_values(engine, &anims);
            round.transition = chosen.is_some();

            self.leave(engine, &mut round);
            let mut seen = Vec::new();
            for change in self.changes_of(engine, to, &mut seen) {
                self.enter(engine, change, &mut round, &deferred);
            }
            self.flush(engine, &mut round, true);

            let mut changes = Changes {
                list: Vec::new(),
                reversed: chosen.is_some_and(|(_, reversed)| reversed),
                scripts: std::mem::take(&mut round.scripts),
                values,
                kept: Vec::new(),
            };
            let mut starts = Vec::new();
            let mut changed = Vec::new();
            for before in std::mem::take(&mut round.before) {
                if engine.is_alive(before.target) {
                    changed.extend(before.changes(engine, &mut changes, &mut starts));
                }
            }
            match chosen {
                Some((t, _)) => {
                    let binds = changes
                        .list
                        .iter()
                        .any(|c| round.bound.iter().any(|b| b.meets(&c.at)));
                    let mut held = self.suspend(engine, &mut changes, &round);
                    held.changed = changed;
                    if binds {
                        // Shown, and once a transition that ends at once is
                        // over, the changes are still the state's
                        // definition: a `when` they work out cannot change
                        // the state. A transition that runs on ends later,
                        // and a `when` its end works out is followed (qml6).
                        self.applying.set(true);
                        return Some((t, anims, changes, starts, held, round.later));
                    }
                    held.holds = hold_starts(engine, &changes, &starts);
                    self.run(engine, t, &anims, &changes, held);
                    for script in std::mem::take(&mut round.later) {
                        engine.run_script(script, StateChangeScript::SCRIPT.index);
                    }
                    None
                }
                None if self.started.get() => {
                    follow_changes(engine, &changed, &[]);
                    None
                }
                None => None,
            }
        });
        let Some((t, anims, changes, starts, mut held, later)) = shown else {
            return;
        };
        // A state that binds a property shows each of its changes, then
        // takes them back to where the transition starts them from; and
        // its bindings are in force only once the transition is over
        // (qml6).
        engine.batch(|| held.holds = hold_starts(engine, &changes, &starts));
        engine.batch(|| {
            self.run(engine, t, &anims, &changes, held);
            for script in later {
                engine.run_script(script, StateChangeScript::SCRIPT.index);
            }
        });
    }

    /// Takes the state in force off and puts it on again as it now is,
    /// at once: its scripts are not run again.
    fn reapply(self: &Rc<Self>, engine: &Engine) {
        if self.changing.get() {
            return;
        }
        engine.batch(|| {
            let mut round = Round::default();
            self.interrupt(engine, &mut round);
            self.leave(engine, &mut round);
            let now = self.current.borrow().clone();
            for change in self.changes_of(engine, &now, &mut Vec::new()) {
                if !is_a::<StateChangeScript>(engine, change) {
                    self.enter(engine, change, &mut round, &[]);
                }
            }
            self.flush(engine, &mut round, true);
        });
    }

    /// Takes away what the state that is left put in place, last first.
    fn leave(&self, engine: &Engine, round: &mut Round) {
        let applied = std::mem::take(&mut *self.applied.borrow_mut());
        for a in &applied {
            match a {
                Applied::Layer {
                    obj,
                    prop,
                    what,
                    restore,
                    members,
                    ..
                } => {
                    if *what == Layer::Property && *restore != RestoreMode::None {
                        round.restoring.push((*obj, *prop, None, *restore));
                    }
                    match what {
                        Layer::Property => {
                            for at in places(*obj, *prop, members) {
                                let member = at.member.as_ref();
                                round.note(engine, (*obj, *prop), member, ChangeKind::Property);
                            }
                        }
                        Layer::Anchor if !round.anchored.contains(obj) => {
                            round.anchored.push(*obj);
                        }
                        Layer::Anchor | Layer::Parent => {}
                    }
                }
                Applied::Member {
                    at,
                    whole,
                    member,
                    restore,
                    ..
                } => {
                    if *restore != RestoreMode::None {
                        let member = Some(member.clone());
                        round.restoring.push((whole.0, whole.1, member, *restore));
                    }
                    let at = changed_place(engine, *at, member);
                    let (whole, member) = ((at.target, at.prop), at.member.as_ref());
                    round.note(engine, whole, member, ChangeKind::Property);
                }
                Applied::List { .. } | Applied::Parent { .. } | Applied::Handler(_) => {}
            }
        }
        // Every property the state changed is held at what it shows while
        // the state's layers come off, so that none of the state's bindings
        // follows a value given back. Then the values go back before the
        // bindings, so that a binding given back sees what the others give
        // back. No property tells a change it does not keep (qml6).
        let mut holds: Vec<(ObjectId, PropIndex, OverrideId, RestoreMode)> = Vec::new();
        // A value whose members go back is held so that what is given to it
        // goes under the hold.
        let mut lent: Vec<GivenBack> = Vec::new();
        for a in &applied {
            if let Applied::Member { whole, restore, .. } = a
                && *restore != RestoreMode::None
                && !lent.iter().any(|b| b.whole == *whole)
            {
                let now = engine.untrack(|| engine.peek(whole.0, whole.1));
                if let Ok(hold) = engine.push_hold(whole.0, whole.1, OverrideContent::Value(now)) {
                    lent.push(GivenBack {
                        whole: *whole,
                        hold,
                        own: Vec::new(),
                    });
                }
            }
        }
        for a in &applied {
            if let Applied::Layer {
                obj,
                prop,
                what: Layer::Property,
                restore,
                ..
            } = *a
                && !holds.iter().any(|h| (h.0, h.1) == (obj, prop))
                && !lent.iter().any(|b| b.whole == (obj, prop))
            {
                let now = engine.untrack(|| engine.peek(obj, prop));
                if let Ok(id) =
                    engine.push_override_as_write(obj, prop, OverrideContent::Value(now))
                {
                    holds.push((obj, prop, id, restore));
                }
            }
        }
        if holds.len() + lent.len() < 2 {
            for (obj, prop, id, _) in holds.drain(..) {
                let _ = engine.remove_override(obj, prop, id, RestoreMode::None);
            }
        }
        for a in applied.into_iter().rev() {
            match a {
                // Qt 6.12: a member that is not given back keeps the state's
                // binding too, which goes on being followed.
                Applied::Member {
                    whole,
                    member,
                    own,
                    restore,
                    ..
                } => {
                    if restore != RestoreMode::None
                        && let Some(back) = lent.iter_mut().find(|b| b.whole == whole)
                    {
                        back.own.push((member, own));
                    }
                }
                Applied::Layer {
                    obj,
                    prop,
                    id,
                    restore,
                    held,
                    ..
                } => {
                    let _ = engine.remove_override(obj, prop, id, restore);
                    if held != BindingLayer::OWN {
                        engine.forget_held_warnings(obj, prop, held);
                    }
                }
                Applied::Parent { target, old } => {
                    if engine.is_alive(target) && old.is_none_or(|p| engine.is_alive(p)) {
                        let _ = crate::tree::set_parent_item(engine, target, old);
                    }
                }
                // Qt 6.11: a list that has no binding of its own keeps what
                // the state gave it.
                Applied::List {
                    covered,
                    obj,
                    prop,
                    restore,
                    held,
                } => {
                    let _ = engine.uncover_list(covered, restore);
                    if held != BindingLayer::OWN {
                        engine.forget_held_warnings(obj, prop, held);
                    }
                }
                Applied::Handler(id) => {
                    engine.disconnect(id);
                }
            }
        }
        for GivenBack { whole, hold, own } in lent {
            let _ = engine.give_back_members(whole.0, whole.1, own);
            holds.push((whole.0, whole.1, hold, RestoreMode::BindingOrValue));
        }
        let (bindings, values): (Vec<_>, Vec<_>) = holds
            .into_iter()
            .partition(|&(o, p, _, r)| r != RestoreMode::None && engine.base_is_bound(o, p));
        for (obj, prop, id, restore) in values.into_iter().chain(bindings) {
            let _ = engine.remove_override(obj, prop, id, restore);
        }
    }

    /// Gives one member of a value what the state says, and keeps what it
    /// had of its own.
    fn lend(&self, engine: &Engine, p: PendingMember) {
        let PendingMember {
            at,
            whole,
            member,
            lent,
            written,
            restore,
        } = p;
        // A plain value the member does not take leaves it as it is.
        let Ok(own) = engine.lend_member(whole.0, whole.1, &member, lent, &written) else {
            return;
        };
        let mut applied = self.applied.borrow_mut();
        // A later change of the same member takes the place of the earlier
        // one, which has what the member had before the state.
        let earlier = applied.iter_mut().find_map(|a| match a {
            Applied::Member {
                whole: w,
                member: m,
                restore,
                ..
            } if *w == whole && *m == member => Some(restore),
            _ => None,
        });
        if let Some(earlier) = earlier {
            *earlier = restore;
            return;
        }
        applied.push(Applied::Member {
            at,
            whole,
            member,
            own,
            restore,
        });
    }

    fn push(&self, engine: &Engine, p: Pending, what: Layer) {
        let Pending {
            target: obj,
            prop,
            content,
            restore,
            held,
            mut members,
        } = p;
        if let Ok(id) = engine.push_override_as_write(obj, prop, content) {
            // The property's own binding is not given back, so it says no
            // more of what it held while the item was made (qml6).
            if what == Layer::Property && restore == RestoreMode::None {
                engine.forget_held_warnings(obj, prop, BindingLayer::OWN);
            }
            // A later change of the same property (of a state that extends
            // another) takes the place of the earlier one, whose
            // `restoreEntryValues` then counts for nothing (qml6).
            if what == Layer::Property {
                let earlier = self.applied.borrow().iter().position(|a| {
                    matches!(a, Applied::Layer { obj: o, prop: p, what: Layer::Property, .. }
                        if *o == obj && *p == prop)
                });
                if let Some(i) = earlier
                    && let Applied::Layer {
                        id: under,
                        held: said,
                        members: before,
                        ..
                    } = self.applied.borrow_mut().remove(i)
                {
                    // It changed all that either of them does.
                    if before.is_empty() {
                        members.clear();
                    } else if !members.is_empty() {
                        members.extend(before);
                    }
                    let _ = engine.remove_override(obj, prop, under, RestoreMode::BindingOrValue);
                    engine.forget_held_warnings(obj, prop, said);
                }
            }
            self.applied.borrow_mut().push(Applied::Layer {
                obj,
                prop,
                id,
                restore,
                what,
                held,
                members,
            });
        }
    }

    /// Puts one change of the state entered in place.
    fn enter(&self, engine: &Engine, change: ObjectId, round: &mut Round, deferred: &[Atom]) {
        if is_a::<PropertyChanges>(engine, change) {
            self.enter_properties(engine, change, round);
            return;
        }
        // A script sees the values the state gave before it, and none of
        // its bindings: those go in once every change is in place (qml6).
        let script = is_a::<StateChangeScript>(engine, change);
        self.flush(engine, round, !script);
        if is_a::<AnchorChanges>(engine, change) {
            self.enter_anchors(engine, change, round);
        } else if is_a::<ParentChange>(engine, change) {
            self.enter_parent(engine, change, round);
        } else if is_a::<StateChangeScript>(engine, change) {
            let prop = StateChangeScript::SCRIPT.index;
            let name = text(engine, change, StateChangeScript::NAME.index);
            if !name.is_empty() {
                round.scripts.push((Atom::from(&*name), change, prop));
                // The transition runs it, in its own time.
                if deferred.iter().any(|d| **d == *name) {
                    return;
                }
            }
            if round.transition {
                round.later.push(change);
                return;
            }
            engine.run_script(change, prop);
        }
    }

    /// Puts the pending property changes in place, as Qt does: what each
    /// property shows is noted before any is changed, the last change of
    /// a property is the one that counts, and the plain values go in
    /// before the expressions. An expression that reads another property
    /// the state changes is then no loop through that one's binding.
    /// Without `bind` only the values go in, and the expressions wait.
    fn flush(&self, engine: &Engine, round: &mut Round, bind: bool) {
        let (lists, mut pending): (Vec<_>, Vec<_>) = std::mem::take(&mut round.pending)
            .into_iter()
            .partition(|p| engine.list_appends_through_hook(p.target, p.prop));
        let waiting = self.flush_lists(engine, lists, bind);
        for at in pending.iter().flat_map(Pending::places) {
            let whole = (at.target, at.prop);
            round.note(engine, whole, at.member.as_ref(), ChangeKind::Property);
        }
        for p in &mut pending {
            p.restore = round.restored(p.restore, (p.target, p.prop), None);
        }
        let mut lent = std::mem::take(&mut round.lent);
        for m in &mut lent {
            m.restore = round.restored(m.restore, m.whole, Some(&m.member));
        }
        // A value a later value replaces shows nothing; a binding a later
        // one replaces is still made first, for that one may read it. The
        // bindings go in after the values, so that a property the state
        // both binds and gives a value is bound, whichever comes first
        // (qml6).
        let mut i = 0;
        while i < pending.len() {
            let (target, prop) = (pending[i].target, pending[i].prop);
            let value = matches!(pending[i].content, OverrideContent::Value(_));
            if value
                && pending[i + 1..].iter().any(|p| {
                    p.target == target
                        && p.prop == prop
                        && matches!(p.content, OverrideContent::Value(_))
                })
            {
                pending.remove(i);
            } else {
                i += 1;
            }
        }
        let mut i = 0;
        while i < lent.len() {
            let (m, others) = (&lent[i], &lent[i + 1..]);
            let replaced = others.iter().any(|o| o.is_of(m) && o.is_value());
            if m.is_value() && (replaced || lent.iter().any(|o| o.is_of(m) && !o.is_value())) {
                lent.remove(i);
            } else {
                i += 1;
            }
        }
        let (member_values, member_exprs): (Vec<_>, Vec<_>) =
            lent.into_iter().partition(PendingMember::is_value);
        let (values, exprs): (Vec<_>, Vec<_>) = pending
            .into_iter()
            .partition(|p| matches!(p.content, OverrideContent::Value(_)));
        let is_at = |p: &Pending, at: &Place| (p.target, p.prop) == (at.target, at.prop);
        round.bound.retain(|at| {
            !values.iter().any(|p| is_at(p, at)) || exprs.iter().any(|p| is_at(p, at))
        });
        // Every property the state binds is off its own binding before any
        // value goes in or any of the state's bindings runs, so that one
        // which reads another the state changes sees what it shows, is no
        // loop through its own binding, and tells no change it does not
        // keep (qml6).
        let binds = exprs.len() + member_exprs.len();
        let held = bind && binds > 0 && binds + values.len() + member_values.len() > 1;
        let holds: Vec<_> = if held {
            exprs
                .iter()
                .filter_map(|p| {
                    let now = engine.untrack(|| engine.peek(p.target, p.prop));
                    let id = engine
                        .push_override_as_write(p.target, p.prop, OverrideContent::Value(now))
                        .ok()?;
                    Some((p.target, p.prop, id))
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut member_holds: Vec<((ObjectId, PropIndex), OverrideId)> = Vec::new();
        for m in member_exprs.iter().filter(|_| held) {
            if member_holds.iter().any(|(whole, _)| *whole == m.whole) {
                continue;
            }
            let (obj, prop) = m.whole;
            let now = engine.untrack(|| engine.peek(obj, prop));
            if let Ok(id) = engine.push_hold(obj, prop, OverrideContent::Value(now)) {
                member_holds.push((m.whole, id));
            }
        }
        for p in values {
            self.push(engine, p, Layer::Property);
        }
        for m in member_values {
            self.lend(engine, m);
        }
        if !bind {
            round.pending = exprs;
            round.pending.extend(waiting);
            round.lent = member_exprs;
            return;
        }
        round.bound.extend(exprs.iter().flat_map(Pending::places));
        round
            .bound
            .extend(member_exprs.iter().map(|m| m.place(engine)));
        for p in exprs {
            self.push(engine, p, Layer::Property);
        }
        for m in member_exprs {
            self.lend(engine, m);
        }
        for (obj, prop, id) in holds {
            let _ = engine.remove_override(obj, prop, id, RestoreMode::None);
        }
        for ((obj, prop), id) in member_holds {
            let _ = engine.remove_override(obj, prop, id, RestoreMode::BindingOrValue);
        }
    }

    /// Gives the lists whose entries go in one by one (`children`) what the
    /// state says, the last of what it says of each. Nothing animates one.
    /// Without `bind` the expressions wait, and are given back.
    fn flush_lists(&self, engine: &Engine, mut lists: Vec<Pending>, bind: bool) -> Vec<Pending> {
        let mut i = 0;
        while i < lists.len() {
            let at = (lists[i].target, lists[i].prop);
            if lists[i + 1..].iter().any(|p| (p.target, p.prop) == at) {
                lists.remove(i);
            } else {
                i += 1;
            }
        }
        let (now, waiting): (Vec<_>, Vec<_>) = lists
            .into_iter()
            .partition(|p| bind || matches!(p.content, OverrideContent::Value(_)));
        for p in now {
            let Pending {
                target: obj,
                prop,
                content,
                restore,
                held,
            } = p;
            if let Ok(covered) = engine.cover_list(obj, prop, content) {
                self.applied.borrow_mut().push(Applied::List {
                    covered,
                    obj,
                    prop,
                    restore,
                    held,
                });
            }
        }
        waiting
    }

    fn enter_properties(&self, engine: &Engine, change: ObjectId, round: &mut Round) {
        let Ok(members) = engine.with::<PropertyChanges, _>(change, |pc| pc.members.clone()) else {
            return;
        };
        let aimed = engine
            .untrack(|| engine.read(change, PropertyChanges::TARGET.index))
            .as_object()
            .filter(|t| engine.is_alive(*t));
        let flag = |p: PropIndex| engine.untrack(|| engine.read(change, p)).to_boolean();
        let explicit = flag(PropertyChanges::EXPLICIT.index);
        let restore = if flag(PropertyChanges::RESTORE_ENTRY_VALUES.index) {
            RestoreMode::BindingOrValue
        } else {
            RestoreMode::None
        };
        let mut parts: Vec<Part> = Vec::new();
        for ForeignMember {
            object,
            id,
            name,
            attached,
            value,
            at,
        } in members
        {
            // Qt 6.11: `border.width` is the target's when there is one,
            // whatever has the id `border`.
            let (aim, name) = match (aimed, id) {
                (Some(t), Some(id)) => (Some(t), format!("{id}.{name}")),
                _ => (object.or(aimed), name),
            };
            let Some(mut target) = aim.filter(|t| engine.is_alive(*t)) else {
                continue;
            };
            if let Some(meta) = &attached {
                match engine.attached_object(target, meta) {
                    Ok(a) => target = a,
                    Err(_) => continue,
                }
            }
            if let ForeignValue::Handler(h) = value {
                match engine.signal_index(target, &name) {
                    Ok(s) => {
                        let h = move |e: &Engine, args: &[Value]| h(e, args);
                        if let Ok(id) = engine.stand_in_handler(target, s, h) {
                            self.applied.borrow_mut().push(Applied::Handler(id));
                        }
                    }
                    Err(_) => engine.log(
                        LogLevel::Warning,
                        "qml",
                        format!(
                            "{at}: QML PropertyChanges: Cannot assign to non-existent property \"{}\"",
                            handler_name(&name)
                        ),
                    ),
                }
                continue;
            }
            // `button.opacity` where `button` holds an object (an alias of
            // a child, say): the change is to that object's property.
            let named = Named::of(engine, change, target, &name);
            // What a file may not assign a state does not take over: the
            // target works it out itself (qml6 warns and leaves it).
            if named.is_read_only(engine) {
                engine.log(
                    LogLevel::Warning,
                    "qml",
                    format!(
                        "{at}: QML PropertyChanges: Cannot assign to read-only property \"{name}\""
                    ),
                );
                continue;
            }
            let Some(place) = place_of(engine, &named) else {
                engine.log(
                    LogLevel::Warning,
                    "qml",
                    format!(
                        "{at}: QML PropertyChanges: Cannot assign to non-existent property \"{name}\""
                    ),
                );
                continue;
            };
            let Place { target, prop, .. } = place;
            // Members of one value go in together, below.
            if let Some(member) = place.member {
                let slot = match parts
                    .iter()
                    .position(|p| p.target == target && p.prop == prop)
                {
                    Some(i) => i,
                    None => {
                        parts.push(Part {
                            target,
                            prop,
                            ty: type_of(engine, target, prop),
                            members: Vec::new(),
                        });
                        parts.len() - 1
                    }
                };
                let value = match value {
                    ForeignValue::Value(v) if !explicit && is_expression(&v) => {
                        ForeignValue::Binding(Rc::new(move |_, _| Some(v.clone())))
                    }
                    value => value,
                };
                parts[slot].members.push(PartMember {
                    name: member,
                    value,
                    at,
                    last: None,
                    refused: None,
                });
                continue;
            }
            if is_item(engine, target) {
                let _ = init_item(engine, target);
            }
            let ty = type_of(engine, target, prop);
            let at = at.to_string();
            // An alias of one member of a value (`property alias px:
            // label.font.pixelSize`) changes that member alone too.
            if let (whole, Some(member)) = engine.member_place(target, prop) {
                round.note(engine, (target, prop), None, ChangeKind::Property);
                if round.whole_given(engine, whole).is_none()
                    && engine.can_lend_members(whole.0, whole.1)
                {
                    let shown = engine.untrack(|| engine.read(target, prop));
                    let holds = type_of(engine, whole.0, whole.1);
                    let ty = member_type(&holds, &member, Some(&shown));
                    if let Some(lent) = lent_of(engine, &at, &ty, value, explicit) {
                        round.lent.push(PendingMember {
                            at: (target, prop),
                            whole,
                            member,
                            lent,
                            written: at,
                            restore,
                        });
                    }
                    continue;
                }
            }
            let mut held = BindingLayer::OWN;
            let content = match value {
                // `undefined` takes the property back to what it is
                // without a value, which only a binding's value does.
                ForeignValue::Value(Value::Undefined) => {
                    OverrideContent::Binding(Box::new(|_| Value::Undefined))
                }
                ForeignValue::Value(v) if !explicit && is_expression(&v) => {
                    match given_as(engine, &at, &ty, Some(v)) {
                        Some(v) => OverrideContent::Value(v),
                        None => continue,
                    }
                }
                // A plain value, and one worked out once, is a variant.
                ForeignValue::Value(v) => match variant_as(engine, &at, &ty, v) {
                    Some(v) => OverrideContent::Value(v),
                    None => continue,
                },
                ForeignValue::Binding(f) if explicit => {
                    let v = engine.untrack(|| f(engine, &asked_once(&ty)));
                    match v.and_then(|v| variant_as(engine, &at, &ty, v)) {
                        Some(v) => OverrideContent::Value(v),
                        None => continue,
                    }
                }
                ForeignValue::Binding(f) => {
                    // A run that failed keeps the value of the last that
                    // did not, or what the property shows.
                    let mut last: Option<Value> = None;
                    let ask = asked(&ty);
                    // Held while the item is made, as a declared binding's
                    // are, so that one taken off before then says nothing
                    // (qml6).
                    let layer = engine.new_binding_layer();
                    held = layer;
                    OverrideContent::Binding(Box::new(move |e| {
                        let v = e.run_layer_binding(target, prop, layer, || {
                            given_as(e, &at, &ty, f(e, &ask))
                        });
                        if let Some(v) = v {
                            last = Some(v);
                        }
                        last.clone().unwrap_or_else(|| e.peek(target, prop))
                    }))
                }
                // Put in place above.
                ForeignValue::Handler(_) => continue,
            };
            round.give(
                engine,
                Pending {
                    target,
                    prop,
                    content,
                    restore,
                    held,
                    members: Vec::new(),
                },
            );
        }
        for Part {
            target,
            prop,
            ty,
            mut members,
        } in parts
        {
            if is_item(engine, target) {
                let _ = init_item(engine, target);
            }
            // Ends an animation of one of them that is on its way.
            for m in &members {
                let kind = ChangeKind::Property;
                round.note(engine, (target, prop), Some(&m.name), kind);
            }
            let (whole, _) = engine.member_place(target, prop);
            let shown = || engine.untrack(|| engine.read(target, prop));
            let mut names: Vec<Atom> = members.iter().map(|m| m.name.clone()).collect();
            let base = match round.whole_given(engine, whole) {
                Some(OverrideContent::Value(v)) => {
                    names.clear();
                    v.clone()
                }
                // Qt 6.12: what a state binds a whole value to has the last
                // word over its members, whichever comes first.
                Some(_) => continue,
                None if engine.can_lend_members(whole.0, whole.1) => {
                    let shown = shown();
                    for m in members {
                        let ty = member_type(&ty, &m.name, shown.member(&m.name).as_ref());
                        if let Some(lent) = lent_of(engine, &m.at, &ty, m.value, explicit) {
                            round.lent.push(PendingMember {
                                at: (target, prop),
                                whole,
                                member: m.name,
                                lent,
                                written: m.at,
                                restore,
                            });
                        }
                    }
                    continue;
                }
                None => shown(),
            };
            let mut held = BindingLayer::OWN;
            let content = if explicit
                || members
                    .iter()
                    .all(|m| matches!(m.value, ForeignValue::Value(_)))
            {
                let tell = if explicit { Tell::None } else { Tell::New };
                OverrideContent::Value(
                    engine.untrack(|| with_members(engine, &ty, base, &mut members, tell)),
                )
            } else {
                // One layer for the whole value: what the members read
                // is followed, and the other members are what they were.
                let layer = engine.new_binding_layer();
                held = layer;
                OverrideContent::Binding(Box::new(move |e| {
                    let tell = match e.holds_binding_warnings(target, prop, layer) {
                        true => Tell::All,
                        false => Tell::New,
                    };
                    e.run_layer_binding(target, prop, layer, || {
                        with_members(e, &ty, base.clone(), &mut members, tell)
                    })
                }))
            };
            round.give(
                engine,
                Pending {
                    target,
                    prop,
                    content,
                    restore,
                    held,
                    members: names,
                },
            );
        }
    }

    fn enter_anchors(&self, engine: &Engine, change: ObjectId, round: &mut Round) {
        let target = engine
            .untrack(|| engine.read(change, AnchorChanges::TARGET.index))
            .as_object()
            .filter(|t| engine.is_alive(*t) && is_item(engine, *t));
        let Some(target) = target else {
            return;
        };
        let _ = init_item(engine, target);
        if !round.anchored.contains(&target) {
            round.anchored.push(target);
        }
        let a = AnchorProps::get();
        for (line, to) in [
            ("anchors.left", a.left),
            ("anchors.right", a.right),
            ("anchors.top", a.top),
            ("anchors.bottom", a.bottom),
            ("anchors.horizontalCenter", a.horizontal_center),
            ("anchors.verticalCenter", a.vertical_center),
            ("anchors.baseline", a.baseline),
        ] {
            let Ok(from) = engine.property_index(change, line) else {
                continue;
            };
            let taken = move |e: &Engine| {
                e.with::<AnchorChanges, _>(change, |c| c.takes_off(from))
                    .unwrap_or(false)
            };
            // A line that was taken back holds `undefined` as one nobody
            // named does, and is the opposite: the anchor goes.
            let off = taken(engine)
                && matches!(
                    engine.untrack(|| engine.read(change, from)),
                    Value::Undefined
                );
            if !off && is_unset(engine, change, from) {
                continue;
            }
            // Followed: the line may be an expression. `undefined` takes
            // the anchor off, as it does written in the item.
            let mut kept = None;
            let content = OverrideContent::Binding(Box::new(move |e| {
                if off {
                    return Value::Undefined;
                }
                // Taken back while the state lasts: Qt goes on with the
                // anchor the state gave until the state is entered again.
                if let Some(kept) = &kept
                    && taken(e)
                {
                    return Value::clone(kept);
                }
                let now = e.read(change, from);
                kept = Some(now.clone());
                now
            }));
            let pending = Pending {
                target,
                prop: to,
                content,
                restore: RestoreMode::BindingOrValue,
                held: BindingLayer::OWN,
                members: Vec::new(),
            };
            self.push(engine, pending, Layer::Anchor);
        }
    }

    fn enter_parent(&self, engine: &Engine, change: ObjectId, round: &mut Round) {
        let read = |p: PropIndex| engine.untrack(|| engine.read(change, p));
        let target = read(ParentChange::TARGET.index)
            .as_object()
            .filter(|t| engine.is_alive(*t) && is_item(engine, *t));
        let parent = read(ParentChange::PARENT.index)
            .as_object()
            .filter(|p| engine.is_alive(*p) && is_item(engine, *p));
        let (Some(target), Some(parent)) = (target, parent) else {
            return;
        };
        let _ = init_item(engine, target);
        let old = engine.untrack(|| engine.visual_parent(target));
        // Where the item is now, as its new parent sees it: there it
        // stays, or from there it is moved.
        let place = engine.untrack(|| {
            let here = Point::new(
                engine.read(target, Item::X.index).to_number(),
                engine.read(target, Item::Y.index).to_number(),
            );
            let out = old.map_or(Affine::IDENTITY, |o| scene_transform(engine, o));
            scene_transform(engine, parent).inverse() * (out * here)
        });
        if crate::tree::set_parent_item(engine, target, Some(parent)).is_err() {
            return;
        }
        self.applied
            .borrow_mut()
            .push(Applied::Parent { target, old });
        for (given, prop, kept) in [
            (ParentChange::X.index, Item::X.index, Some(place.x)),
            (ParentChange::Y.index, Item::Y.index, Some(place.y)),
            (ParentChange::WIDTH.index, Item::WIDTH.index, None),
            (ParentChange::HEIGHT.index, Item::HEIGHT.index, None),
            (ParentChange::SCALE.index, Item::SCALE.index, None),
            (ParentChange::ROTATION.index, Item::ROTATION.index, None),
        ] {
            let set = !is_unset(engine, change, given);
            let content = match kept {
                _ if set => OverrideContent::Binding(Box::new(move |e| e.read(change, given))),
                Some(v) => OverrideContent::Value(Value::Real(v)),
                None => continue,
            };
            match kept {
                Some(v) => {
                    round.start_at(engine, target, prop, Value::Real(v), ChangeKind::Parent);
                }
                None => round.note(engine, (target, prop), None, ChangeKind::Parent),
            }
            let pending = Pending {
                target,
                prop,
                content,
                restore: RestoreMode::BindingOrValue,
                held: BindingLayer::OWN,
                members: Vec::new(),
            };
            self.push(engine, pending, Layer::Parent);
        }
    }

    /// Takes the anchors the state gives out of the way, for a transition
    /// to show where they put each item.
    fn suspend(&self, engine: &Engine, changes: &mut Changes, round: &Round) -> Held {
        // Where the new anchors put each item, worked out while they are
        // in force; then they are taken out of the way, so that the item
        // stays where it is until an AnchorAnimation moves it or the
        // transition is over.
        let mut suspended = Vec::new();
        let a = AnchorProps::get();
        for item in round.anchored.iter().filter(|i| engine.is_alive(**i)) {
            let geometry = [
                Item::X.index,
                Item::WIDTH.index,
                Item::Y.index,
                Item::HEIGHT.index,
            ];
            for (prop, to) in geometry.into_iter().zip(anchors::resolve(engine, *item)) {
                if let Some(to) = to {
                    changes.list.push(Change {
                        at: Place::of(*item, prop),
                        to: Value::Real(to),
                        kind: ChangeKind::Anchor,
                    });
                }
            }
            let lines = [
                a.left,
                a.right,
                a.top,
                a.bottom,
                a.horizontal_center,
                a.vertical_center,
                a.baseline,
            ];
            for prop in lines {
                let none = OverrideContent::Value(Value::Undefined);
                if let Ok(id) = engine.push_override_as_write(*item, prop, none) {
                    suspended.push((*item, prop, id));
                }
            }
            for prop in [a.fill, a.center_in] {
                let none = OverrideContent::Value(Value::Null);
                if let Ok(id) = engine.push_override_as_write(*item, prop, none) {
                    suspended.push((*item, prop, id));
                }
            }
        }
        Held {
            holds: Vec::new(),
            suspended,
            bound: round.bound.clone(),
            changed: Vec::new(),
        }
    }

    /// Shows the change with `transition`.
    fn run(
        self: &Rc<Self>,
        engine: &Engine,
        transition: ObjectId,
        anims: &[ObjectId],
        changes: &Changes,
        held: Held,
    ) {
        let Held {
            holds,
            suspended,
            bound,
            changed,
        } = held;
        let timeline = Timed::of_transition(engine, anims, changes);
        let mut moved = Vec::new();
        timeline.moved(&mut moved);
        let mut given = Vec::new();
        timeline.given(&mut given);
        given.retain(|at| !bound.iter().any(|b| b.meets(at)));
        // What the transition does not name has its new value at once,
        // or is its Behavior's to take there; what the state binds waits
        // for the transition's end.
        let (holds, rest): (Vec<_>, Vec<_>) = holds
            .into_iter()
            .partition(|h| moved.contains(&h.at) || bound.iter().any(|b| b.meets(&h.at)));
        // Qt 6.11: a value the state gives whole, of which the transition
        // moves a member (or the other way round), shows once the
        // transition has begun, from what was there before.
        let (begun, rest): (Vec<_>, Vec<_>) = rest
            .into_iter()
            .partition(|h| moved.iter().any(|m| m.meets(&h.at)));
        for hold in rest {
            hold.let_go(engine);
        }
        let busy: Vec<&Place> = moved.iter().chain(&bound).collect();
        follow_changes(engine, &changed, &busy);
        let serial = self.serial.get() + 1;
        self.serial.set(serial);
        *self.running.borrow_mut() = Some(Running {
            transition,
            holds,
            suspended,
            given,
        });
        transition::show_running(engine, transition, true);
        let me = Rc::clone(self);
        let done: driver::Done = Rc::new(move |e| {
            if me.serial.get() == serial {
                me.settle(e);
            }
        });
        driver::start_timeline(engine, transition, timeline, Some(done));
        for hold in begun {
            hold.let_go(engine);
        }
        // Qt 6.11: what an action gives of its own stays only where the
        // transition is over as it begins; one that runs on ends at the
        // state's values.
        if self.serial.get() == serial
            && let Some(run) = &mut *self.running.borrow_mut()
        {
            run.given.clear();
        }
    }
}
