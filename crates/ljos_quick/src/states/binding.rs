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
//!
//! One member of a value (`font.pixelSize`) is no layer: it is held alone
//! ([`Engine::hold_member`]), and the others stay what they are.

use ljos_engine::{
    Atom, CoveredList, Cx, Engine, EngineError, ForeignMember, ForeignValue, HeldMember, Lent,
    LjosObject, LogLevel, ObjectId, OverrideContent, OverrideId, PropIndex, PropertyFlags,
    QtObject, RestoreMode, TypeTag, Value, ljos_impl,
};
use ljos_reactive::WriteKind;

use crate::animation::driver;
use crate::enums::EnumTable;
use crate::item::{init_item, is_item};
use crate::matrix::MATRIX;
use crate::named::{Named, type_of};

use super::group::lent_of;
use super::place::{Place, keep_member, place_of};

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

/// What a Binding has on a place while it holds it.
#[derive(Debug)]
enum Hold {
    Layer(ObjectId, PropIndex, OverrideId),
    /// A list whose entries go in one by one.
    List(CoveredList),
    Member(HeldMember),
}

impl Hold {
    /// Gives the whole of `p` of `t` what `content` says until
    /// [`Hold::let_go`].
    fn whole(engine: &Engine, t: ObjectId, p: PropIndex, content: OverrideContent) -> Option<Self> {
        if engine.list_appends_through_hook(t, p) {
            return engine.cover_list(t, p, content).ok().map(Hold::List);
        }
        let id = engine.push_override_to_let_go(t, p, content).ok()?;
        Some(Hold::Layer(t, p, id))
    }

    fn let_go(self, engine: &Engine, mode: RestoreMode) {
        match self {
            Hold::Layer(t, p, id) => {
                let _ = engine.let_go_override(t, p, id, mode);
            }
            Hold::List(covered) => {
                let _ = engine.let_go_list(covered, mode);
            }
            Hold::Member(held) => engine.let_go_member(held, mode),
        }
    }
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
    /// The property it holds, while it does.
    #[ljos(skip)]
    held: Option<(Place, Hold)>,
    /// A delayed value is on its way.
    #[ljos(skip)]
    waiting: bool,
    /// The target and the name it last said it cannot take, until `when`
    /// turns false: qml6 says it again each time it turns true, and not for
    /// a new value.
    #[ljos(skip)]
    refused: Option<(ObjectId, Atom)>,
    /// What it gives other objects (`box.width: 10`).
    #[ljos(skip)]
    members: Vec<ForeignMember>,
    /// What it has on them, while it holds them.
    #[ljos(skip)]
    holds: Option<Vec<Hold>>,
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
            refused: None,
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

/// The place `name` names on `target`: one of its own, dotted for one of a
/// group (`border.width`), one of an object it holds (`button.opacity`), a
/// member of a value (`font.pixelSize`), or one of what a type attaches to it
/// (`Accessible.name`), made on first use as QML makes it where it is
/// written. A type's name is capitalised, a property's is not, and it is one
/// the Binding's own file imports. The error is what the Binding is to say of
/// a name that is not there or that a file may not assign.
fn aim_at(engine: &Engine, me: ObjectId, target: ObjectId, name: &str) -> Result<Place, String> {
    let attacher = name
        .starts_with(|c: char| c.is_ascii_uppercase())
        .then(|| engine.type_of_path(me, name))
        .flatten();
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
    let read_only = || Err(refusal(engine, me, shown, Wrong::ReadOnly));
    if aim.is_some_and(|aim| aim.is_read_only(engine)) {
        return read_only();
    }
    let Some(place) = aim.and_then(|aim| place_of(engine, &aim)) else {
        return Err(refusal(engine, me, (target, name), Wrong::Missing));
    };
    // A property that never changes after creation is read without a
    // dependency, so a layer on it would go unseen, also one put there
    // while the object is made.
    let is_constant = engine
        .meta_of(place.target)
        .and_then(|m| m.property(place.prop).map(|p| p.flags))
        .is_some_and(|f| f.contains(PropertyFlags::CONSTANT));
    if is_constant {
        return read_only();
    }
    // An alias of one member of a value is that member.
    Ok(match engine.member_place(place.target, place.prop) {
        ((target, prop), member @ Some(_)) => Place {
            target,
            prop,
            member,
        },
        _ => place,
    })
}

/// The place `target` and `property` name, which the Binding `me` says once
/// if it cannot take it.
fn aimed(engine: &Engine, me: ObjectId, target: ObjectId, name: &str) -> Option<Place> {
    let aim = aim_at(engine, me, target, name);
    let refused = aim.is_err().then(|| (target, Atom::new(name)));
    let before = engine
        .with_mut::<Binding, _>(me, |b| std::mem::replace(&mut b.refused, refused.clone()))
        .ok()
        .flatten();
    match aim {
        Ok(place) => return Some(place),
        Err(why) if before != refused => engine.log(LogLevel::Warning, "qml", why),
        Err(_) => {}
    }
    None
}

/// Takes `place` for what `value` gives.
fn take(engine: &Engine, me: ObjectId, place: &Place) -> Option<Hold> {
    let Place { target, prop, .. } = *place;
    if is_item(engine, target) {
        let _ = init_item(engine, target);
    }
    let hold = |v: Value| match &place.member {
        Some(member) => {
            let at = engine.declared_at(me).unwrap_or_default();
            let held = engine.hold_member(target, prop, member, Lent::Value(v), &at);
            held.ok().map(Hold::Member)
        }
        None => Hold::whole(engine, target, prop, OverrideContent::Value(v)),
    };
    // Taking the property is never delayed, only a later value.
    let ty = place.ty(engine);
    let (stays, lent) = match given(engine, me, place) {
        Some(v) if ends_own(&ty, &v) => (ty.coerce(&v).ok(), None),
        v => (None, v),
    };
    if let Some(held) = lent.and_then(&hold) {
        return Some(held);
    }
    // What the property refuses leaves what is shown, and ends its own
    // binding too.
    let v = stays.or_else(|| place.shown(engine))?;
    let _ = place.assign(engine, v.clone());
    hold(v)
}

/// Whether `v`, given to a place of the type `ty`, ends the binding the place
/// had of its own, which does not come back when the Binding lets go.
// Qt 6.11: NaN of a real and a `var` does, null given to an object, and what
// is of another type given to a value type, unless it is a text or a script's
// object or array.
fn ends_own(ty: &TypeTag, v: &Value) -> bool {
    let of_the_type = match ty {
        TypeTag::Var | TypeTag::Real => {
            return matches!(ty.coerce(v), Ok(Value::Real(n)) if n.is_nan());
        }
        TypeTag::Object(_) => return matches!(v, Value::Null),
        TypeTag::Color => matches!(v, Value::Color(_)),
        TypeTag::Font => matches!(v, Value::Font(_)),
        TypeTag::Point => matches!(v, Value::Point(_) | Value::IntPoint(_)),
        TypeTag::Size => matches!(v, Value::Size(_) | Value::IntSize(_)),
        TypeTag::Rect => matches!(v, Value::Rect(_)),
        TypeTag::Vector2d => matches!(v, Value::Vector2d(_)),
        TypeTag::Vector3d => matches!(v, Value::Vector3d(_)),
        TypeTag::Vector4d => matches!(v, Value::Vector4d(_)),
        TypeTag::Quaternion => matches!(v, Value::Quaternion(_)),
        TypeTag::Custom(name) => {
            matches!(v, Value::Custom(c) if c.ty().name() == name.as_str())
        }
        _ => return false,
    };
    // `undefined` and a script's own object that got here are refused.
    let converts = matches!(
        v,
        Value::Undefined | Value::String(_) | Value::List(_) | Value::Map(_) | Value::Js(_)
    );
    !of_the_type && !converts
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
    let want = if read(Binding::WHEN.index).to_boolean() {
        target
            .filter(|_| !name.is_empty())
            .and_then(|t| aimed(engine, me, t, &name))
            .filter(|_| engine.with::<Binding, _>(me, |b| b.given).unwrap_or(false))
    } else {
        let _ = engine.with_mut::<Binding, _>(me, |b| b.refused = None);
        None
    };
    let same = engine.with::<Binding, _>(me, |b| b.held.as_ref().map(|(p, _)| p) == want.as_ref());
    if same.unwrap_or(true) {
        return;
    }
    engine.batch(|| {
        let has = engine.with_mut::<Binding, _>(me, |b| b.held.take());
        if let Some((_, hold)) = has.ok().flatten() {
            hold.let_go(engine, restore_mode(engine, me));
        }
        let now = want.and_then(|place| {
            let hold = take(engine, me, &place)?;
            Some((place, hold))
        });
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
            keep_member(&mut b.members, member);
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
    for hold in holds.into_iter().flatten().rev() {
        hold.let_go(engine, mode);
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
        attached,
        value,
        at,
        ..
    } in members
    {
        let Some(t) = object.filter(|t| engine.is_alive(*t)) else {
            continue;
        };
        let t = match &attached {
            Some(meta) => match engine.attached_object(t, meta) {
                Ok(t) => t,
                Err(_) => continue,
            },
            None => t,
        };
        let place = match aim_at(engine, me, t, &name) {
            Ok(place) => place,
            Err(why) => {
                engine.log(LogLevel::Warning, "qml", why);
                continue;
            }
        };
        let Place {
            target: t, prop: p, ..
        } = place;
        if is_item(engine, t) {
            let _ = init_item(engine, t);
        }
        if let Some(member) = &place.member {
            let lent = lent_of(engine, &at, &place.ty(engine), value, false);
            let held = lent.map(|lent| engine.hold_member(t, p, member, lent, &at));
            if let Some(Ok(held)) = held {
                holds.push(Hold::Member(held));
            }
            continue;
        }
        let ty = type_of(engine, t, p);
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
        holds.extend(Hold::whole(engine, t, p, content));
    }
    let _ = engine.with_mut::<Binding, _>(me, |b| b.holds = Some(holds));
}

/// Why a Binding takes no property of its target.
#[derive(Clone, Copy)]
enum Wrong {
    Missing,
    ReadOnly,
}

/// What it says of the `name` of `object` that it does not take.
fn refusal(
    engine: &Engine,
    me: ObjectId,
    (object, name): (ObjectId, &str),
    wrong: Wrong,
) -> String {
    let ty = engine
        .meta_of(object)
        .map(|m| m.name.to_string())
        .unwrap_or_default();
    let at = engine.declared_at(me).unwrap_or_default();
    let binding = engine.warning_type_name(me, "Binding");
    match wrong {
        Wrong::Missing => format!("{at}QML {binding}: Property '{name}' does not exist on {ty}."),
        Wrong::ReadOnly => format!("{at}QML {binding}: Property '{name}' on {ty} is read-only."),
    }
}

/// `value` changed: passed on to the property held, or the first given
/// takes it.
fn pass_on(engine: &Engine, me: ObjectId) {
    let holds = engine.with::<Binding, _>(me, |b| b.held.is_some());
    if !holds.unwrap_or(false) {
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
    // What the value changes runs after it is back in its place.
    engine.batch(|| {
        let has = engine.with_mut::<Binding, _>(me, |b| b.held.take());
        let Some((place, mut hold)) = has.ok().flatten() else {
            return;
        };
        if let Some(v) = given(engine, me, &place) {
            match &mut hold {
                Hold::Layer(t, p, id) => {
                    let _ = engine.write_internal(*t, *p, v, WriteKind::Override(*id));
                }
                Hold::List(covered) => {
                    let _ = engine.write_cover(*covered, v);
                }
                Hold::Member(held) => engine.give_held_member(held, v),
            }
        }
        let _ = engine.with_mut::<Binding, _>(me, |b| b.held = Some((place, hold)));
    });
}

/// What `value`, a variant, gives the place ([`TypeTag::from_variant`]), a
/// member as a whole property: `None` leaves it what it is, without a word
/// (qml6). A list whose entries go in one by one takes it as it is.
// Qt 6.11: a `var` holding an array empties `children` and gives it
// nothing; here it gives its items, as `Binding { box.children: [a] }` does.
fn given(engine: &Engine, me: ObjectId, place: &Place) -> Option<Value> {
    let v = engine.untrack(|| engine.read(me, Binding::VALUE.index));
    if place.member.is_none() && engine.list_appends_through_hook(place.target, place.prop) {
        return Some(v);
    }
    let ty = place.ty(engine);
    let function = engine.is_callable(&v);
    let class = engine.js_qt_class(&v);
    let matrix = matches!(&ty, TypeTag::Custom(name) if name.as_str() == MATRIX.name());
    let is_value = matrix
        || matches!(
            ty,
            TypeTag::Color
                | TypeTag::Font
                | TypeTag::Point
                | TypeTag::Size
                | TypeTag::Rect
                | TypeTag::Vector2d
                | TypeTag::Vector3d
                | TypeTag::Vector4d
                | TypeTag::Quaternion
        );
    let v = match &ty {
        // As a url the engine holds.
        TypeTag::Real | TypeTag::Bool if class == Some("QUrl") => return None,
        TypeTag::Var | TypeTag::Data | TypeTag::Copied | TypeTag::Promise | TypeTag::Bool => v,
        TypeTag::Real if function => Value::Real(f64::NAN),
        // A script's object is the number JavaScript makes of it.
        TypeTag::Real => engine.js_number(&v).map_or(v, Value::Real),
        // Qt 6.11: a function is null to a value type, and so are it and
        // `undefined` to a list declared in QML, which has one entry then;
        // a script and a state are refused both.
        TypeTag::List(Some(of)) if function || matches!(v, Value::Undefined) => {
            engine
                .list_takes(place.target, place.prop, &Value::Null)?
                .ok()?;
            match of.as_str() {
                "var" => Value::list(vec![v]),
                _ => Value::Null,
            }
        }
        _ if is_value && function => Value::Null,
        // No colour, as null is none.
        TypeTag::Color if matches!(class, Some("QDateTime" | "QUrl")) => Value::Null,
        // Qt 6.11: any array is the type's empty value.
        _ if is_value && engine.is_js_array(&v) => Value::list(Vec::new()),
        _ if function => return None,
        _ => v,
    };
    match &place.member {
        Some(_) => {
            let v = ty.from_variant(engine.typed(engine.plain(&v), &ty))?;
            ty.coerce(&v).ok()
        }
        None => ty.from_variant(engine.typed(v, &ty)),
    }
}
