//! `Binding` (QtQml): a value for a property of another object, for as
//! long as `when` is true.
//!
//! It is one layer on the property's override layer, as a change of a
//! state is: what the property had before is underneath, a binding there
//! goes on following what it reads, and `restoreMode` says what of it
//! shows again when the `Binding` lets go. What was written or bound to the
//! property after the `Binding` last gave it a value stays instead, unless
//! it is that very value.
//!
//! Several may hold one property, and let go in any order: one that is under
//! another leaves to the layer beneath it what was given over its value.
//! Qt instead keeps in each what the property had when it was taken, so a
//! value can come back there that only a `Binding` gave that has long let go.
//!
//! A list whose entries go in one by one (`children`) has no value to lay
//! another over: it is given the entries, and the ones it had when they go.
//!
//! `Binding { box.width: 10 }` gives properties of other objects, by
//! their ids: each is a layer of its own, under the one `when`.

use ljos_engine::{
    Atom, CoveredList, Cx, Engine, EngineError, ForeignMember, ForeignValue, LjosObject, LogLevel,
    ObjectId, OverrideContent, OverrideId, PropIndex, PropertyFlags, QtObject, RestoreMode,
    TypeTag, Value, ljos_impl,
};
use ljos_reactive::WriteKind;

use crate::animation::driver;
use crate::enums::EnumTable;
use crate::item::{init_item, is_item};
use crate::named::Named;

pub(crate) fn binding_enums() -> EnumTable {
    vec![(
        "RestoreMode",
        vec![
            ("RestoreNone", 0),
            ("RestoreBinding", 1),
            ("RestoreValue", 2),
            ("RestoreBindingOrValue", 3),
        ],
    )]
}

/// How it holds one property.
#[derive(Clone, Debug)]
enum Hold {
    Layer(OverrideId),
    /// A list whose entries go in one by one.
    List(CoveredList),
}

/// Gives `p` of `t` what `content` says until [`let_go`].
fn hold(engine: &Engine, t: ObjectId, p: PropIndex, content: OverrideContent) -> Option<Hold> {
    if engine.list_appends_through_hook(t, p) {
        let covered = engine.cover_list(t, p, content).ok()?;
        return Some(Hold::List(covered));
    }
    let id = engine.push_override_to_let_go(t, p, content).ok()?;
    Some(Hold::Layer(id))
}

fn let_go(engine: &Engine, t: ObjectId, p: PropIndex, hold: Hold, mode: RestoreMode) {
    let _ = match hold {
        Hold::Layer(id) => engine.let_go_override(t, p, id, mode),
        Hold::List(covered) => engine.let_go_list(covered, mode),
    };
}

/// `Binding` (QtQml).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQml",
    name = "Binding",
    extends = QtObject,
    enums = binding_enums
)]
pub struct Binding {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub target: Option<ObjectId>,
    /// The property's name, dotted for one of a group (`border.width`).
    #[ljos(notify)]
    pub property: Atom,
    #[ljos(notify, write = value_written)]
    pub value: Value,
    #[ljos(notify)]
    pub when: bool,
    /// `Binding.RestoreMode`: what the property has when `when` turns
    /// false.
    #[ljos(notify, enumeration = "RestoreMode")]
    pub restore_mode: i32,
    /// A new `value` is passed on with the next frame, and only the last
    /// of several that came before it.
    #[ljos(notify)]
    pub delayed: bool,
    /// Its layer, while it holds the property.
    #[ljos(skip)]
    held: Option<(ObjectId, PropIndex, Hold)>,
    /// A delayed value is on its way.
    #[ljos(skip)]
    waiting: bool,
    #[ljos(skip)]
    warned: bool,
    /// What it gives other objects (`box.width: 10`).
    #[ljos(skip)]
    members: Vec<ForeignMember>,
    /// Their layers, while it holds them.
    #[ljos(skip)]
    holds: Option<Vec<(ObjectId, PropIndex, Hold)>>,
    #[ljos(skip)]
    complete: bool,
    /// `value` was given, even as undefined: until it is, the Binding
    /// takes no property (qml6).
    #[ljos(skip)]
    given: bool,
}

impl Default for Binding {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            target: None,
            property: Atom::EMPTY,
            value: Value::Undefined,
            when: true,
            restore_mode: 3,
            delayed: false,
            held: None,
            waiting: false,
            warned: false,
            members: Vec::new(),
            holds: None,
            complete: false,
            given: false,
        }
    }
}

fn value_written(cx: &Cx, v: Value) -> Option<Value> {
    let _ = cx.with_mut(|b: &mut Binding| b.given = true);
    Some(v)
}

#[ljos_impl]
impl Binding {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (engine, me) = (cx.engine, cx.this);
        for p in [
            Binding::TARGET.index,
            Binding::PROPERTY.index,
            Binding::WHEN.index,
        ] {
            engine.watch(me, p, move |e, _| sync(e, me))?;
        }
        engine.watch(me, Binding::VALUE.index, move |e, _| pass_on(e, me))?;
        let _ = engine.with_mut::<Binding, _>(me, |b| b.complete = true);
        sync(engine, me);
        Ok(())
    }
}

/// `Binding on width { }`: the property it is declared on is its target.
pub(crate) fn aim(engine: &Engine, binding: ObjectId, target: ObjectId, prop: PropIndex) -> bool {
    let name = engine
        .meta_of(target)
        .and_then(|m| m.property(prop).map(|p| p.name.to_string()));
    let Some(name) = name else {
        return false;
    };
    for (p, v) in [
        (Binding::TARGET.index, Value::Object(target)),
        (Binding::PROPERTY.index, Value::string(name)),
    ] {
        let _ = engine.write_internal(binding, p, v, WriteKind::Initial);
    }
    true
}

/// The object and property `name` names on `target`: one of its own,
/// dotted for one of a group (`border.width`), one of an object it holds
/// (`button.opacity`), or one a type attaches to it (`Accessible.name`),
/// made on first use as QML makes it where it is written. A type's name is
/// capitalised; a property's is not. None, with a warning, of one that is
/// not there and one a file may not assign.
fn property_of(
    engine: &Engine,
    me: ObjectId,
    target: ObjectId,
    name: &str,
) -> Option<(ObjectId, PropIndex)> {
    let attacher = name
        .split_once('.')
        .filter(|(ty, _)| ty.starts_with(|c: char| c.is_ascii_uppercase()))
        .and_then(|(ty, rest)| Some((engine.lookup_type_any(ty)?, rest)));
    let (aim, shown) = match attacher {
        Some((attacher, rest)) => {
            let attached = engine.attached_object(target, &attacher).ok();
            let aim = attached.map(|attached| Named::on(engine, me, attached, rest));
            (aim, (target, name))
        }
        None => {
            let aim = Named::of(engine, me, target, name);
            (Some(aim), (aim.object, aim.name))
        }
    };
    if aim.is_some_and(|aim| aim.is_read_only(engine)) {
        warn_once(engine, me, shown, Wrong::ReadOnly);
        return None;
    }
    let Some((object, prop)) = aim.and_then(|aim| Some((aim.object, aim.prop?))) else {
        warn_once(engine, me, (target, name), Wrong::Missing);
        return None;
    };
    // A property that never changes after creation is read without a
    // dependency, so a layer on it would go unseen, also one put there
    // while the object is made.
    let is_constant = engine
        .meta_of(object)
        .and_then(|m| m.property(prop).map(|p| p.flags))
        .is_some_and(|f| f.contains(PropertyFlags::CONSTANT));
    if is_constant {
        warn_once(engine, me, shown, Wrong::ReadOnly);
        return None;
    }
    Some((object, prop))
}

fn held(engine: &Engine, me: ObjectId) -> Option<(ObjectId, PropIndex, Hold)> {
    engine
        .with::<Binding, _>(me, |b| b.held.clone())
        .ok()
        .flatten()
}

/// Takes or lets go of the property, as `target`, `property` and `when`
/// say now.
fn sync(engine: &Engine, me: ObjectId) {
    sync_members(engine, me);
    let read = |p: PropIndex| engine.untrack(|| engine.read(me, p));
    let target = read(Binding::TARGET.index)
        .as_object()
        .filter(|t| engine.is_alive(*t));
    let name = read(Binding::PROPERTY.index).to_js_string();
    let aim = match target {
        Some(t) if !name.is_empty() => property_of(engine, me, t, &name),
        _ => None,
    };
    let given = engine.with::<Binding, _>(me, |b| b.given).unwrap_or(false);
    let want = aim.filter(|_| given && read(Binding::WHEN.index).to_boolean());
    let has = held(engine, me);
    if has.as_ref().map(|(t, p, _)| (*t, *p)) == want {
        return;
    }
    engine.batch(|| {
        if let Some((t, p, by)) = has {
            let_go(engine, t, p, by, restore_mode(engine, me));
        }
        let mut now = None;
        if let Some((t, p)) = want {
            if is_item(engine, t) {
                let _ = init_item(engine, t);
            }
            // Taking the property is never delayed, only a later value.
            let v = as_variant(engine, t, p, read(Binding::VALUE.index))
                .unwrap_or_else(|| engine.untrack(|| engine.read(t, p)));
            now = hold(engine, t, p, OverrideContent::Value(v)).map(|by| (t, p, by));
        }
        let _ = engine.with_mut::<Binding, _>(me, |b| {
            b.held = now;
            b.waiting = false;
        });
    });
}

/// Takes `member` (one given again by a reload takes the place of the one
/// of its name).
pub(crate) fn keep(engine: &Engine, me: ObjectId, member: ForeignMember) {
    let complete = engine
        .with_mut::<Binding, _>(me, |b| {
            match b
                .members
                .iter()
                .position(|m| m.object == member.object && m.name == member.name)
            {
                Some(i) => b.members[i] = member,
                None => b.members.push(member),
            }
            b.complete
        })
        .unwrap_or(false);
    if complete {
        engine.batch(|| {
            let mode = restore_mode(engine, me);
            let_go_of_members(engine, me, mode);
            sync(engine, me);
        });
    }
}

fn restore_mode(engine: &Engine, me: ObjectId) -> RestoreMode {
    let mode = engine
        .untrack(|| engine.read(me, Binding::RESTORE_MODE.index))
        .to_number() as i32;
    match mode {
        0 => RestoreMode::None,
        1 => RestoreMode::Binding,
        2 => RestoreMode::Value,
        _ => RestoreMode::BindingOrValue,
    }
}

fn let_go_of_members(engine: &Engine, me: ObjectId, mode: RestoreMode) {
    let holds = engine
        .with_mut::<Binding, _>(me, |b| b.holds.take())
        .ok()
        .flatten();
    for (t, p, by) in holds.into_iter().flatten().rev() {
        let_go(engine, t, p, by, mode);
    }
}

/// Holds or lets go of what it gives other objects, as `when` says now.
fn sync_members(engine: &Engine, me: ObjectId) {
    let Ok((members, has)) =
        engine.with::<Binding, _>(me, |b| (b.members.clone(), b.holds.is_some()))
    else {
        return;
    };
    if members.is_empty() {
        return;
    }
    let want = engine
        .untrack(|| engine.read(me, Binding::WHEN.index))
        .to_boolean();
    if want == has {
        return;
    }
    if !want {
        let_go_of_members(engine, me, restore_mode(engine, me));
        return;
    }
    let mut holds = Vec::new();
    for ForeignMember {
        object,
        name,
        value,
        ..
    } in members
    {
        let Some((t, p)) = object
            .filter(|t| engine.is_alive(*t))
            .and_then(|t| property_of(engine, me, t, &name))
        else {
            continue;
        };
        if is_item(engine, t) {
            let _ = init_item(engine, t);
        }
        let ty = engine
            .meta_of(t)
            .and_then(|m| m.property(p).map(|p| p.ty.clone()))
            .unwrap_or(TypeTag::Var);
        let content = match value {
            ForeignValue::Value(v) => OverrideContent::Value(v),
            ForeignValue::Binding(f) => {
                // A run that failed keeps the value of the last that did
                // not.
                let mut last = engine.untrack(|| engine.read(t, p));
                OverrideContent::Binding(Box::new(move |e| {
                    if let Some(v) = f(e, &ty) {
                        last = v;
                    }
                    last.clone()
                }))
            }
            ForeignValue::Handler(_) => continue,
        };
        if let Some(by) = hold(engine, t, p, content) {
            holds.push((t, p, by));
        }
    }
    let _ = engine.with_mut::<Binding, _>(me, |b| b.holds = Some(holds));
}

/// Why a Binding takes no property of its target.
#[derive(Clone, Copy)]
enum Wrong {
    Missing,
    ReadOnly,
}

fn warn_once(engine: &Engine, me: ObjectId, (object, name): (ObjectId, &str), wrong: Wrong) {
    let first = engine
        .with_mut::<Binding, _>(me, |b| !std::mem::replace(&mut b.warned, true))
        .unwrap_or(false);
    if !first {
        return;
    }
    let ty = engine
        .meta_of(object)
        .map(|m| m.name.to_string())
        .unwrap_or_default();
    let at = engine.declared_at(me).unwrap_or_default();
    let binding = engine.warning_type_name(me, "Binding");
    let message = match wrong {
        Wrong::Missing => format!("{at}QML {binding}: Property '{name}' does not exist on {ty}."),
        Wrong::ReadOnly => format!("{at}QML {binding}: Property '{name}' on {ty} is read-only."),
    };
    engine.log(LogLevel::Warning, "qml", message);
}

/// `value` changed: passed on to the property held, or the first given
/// takes it.
fn pass_on(engine: &Engine, me: ObjectId) {
    if held(engine, me).is_none() {
        sync(engine, me);
        return;
    }
    let delayed = engine
        .untrack(|| engine.read(me, Binding::DELAYED.index))
        .to_boolean();
    if !delayed {
        write(engine, me);
        return;
    }
    let already = engine
        .with_mut::<Binding, _>(me, |b| std::mem::replace(&mut b.waiting, true))
        .unwrap_or(true);
    if already {
        return;
    }
    driver::later(
        engine,
        Box::new(move |e| {
            // Unless it let go of the property meanwhile.
            let still = e
                .with_mut::<Binding, _>(me, |b| std::mem::take(&mut b.waiting))
                .unwrap_or(false);
            if still {
                write(e, me);
            }
        }),
    );
}

fn write(engine: &Engine, me: ObjectId) {
    let Some((t, p, by)) = held(engine, me) else {
        return;
    };
    let v = engine.untrack(|| engine.read(me, Binding::VALUE.index));
    if let Some(v) = as_variant(engine, t, p, v) {
        let _ = match by {
            Hold::Layer(id) => engine.write_internal(t, p, v, WriteKind::Override(id)),
            Hold::List(covered) => engine.write_cover(covered, v),
        };
    }
}

/// What `value`, a variant, gives the property: a number given an int is
/// rounded rather than truncated, and NaN gives nothing (qml6). A list
/// whose entries go in one by one takes it as it is.
// Qt 6.11: a `var` holding an array empties `children` and gives it
// nothing; here it gives its items, as `Binding { box.children: [a] }` does.
fn as_variant(engine: &Engine, t: ObjectId, p: PropIndex, v: Value) -> Option<Value> {
    if engine.list_appends_through_hook(t, p) {
        return Some(v);
    }
    match engine
        .meta_of(t)
        .and_then(|m| m.property(p).map(|p| p.ty.clone()))
    {
        Some(ty) => ty.from_variant(v),
        None => Some(v),
    }
}
