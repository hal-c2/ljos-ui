//! The animation types, as the desktop's are: the objects hold what the
//! file wrote, the [`driver`](super::driver) carries it out.

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, Interception, LjosList, LjosObject, LjosType, ObjectId,
    PropIndex, QtObject, Value, ljos_impl,
};

use super::driver;
use super::easing::{Curve, easing_enums};
use crate::EnumTable;
use crate::item::is_unset;

pub(crate) fn animation_enums() -> EnumTable {
    vec![("Loops", vec![("Infinite", -2)])]
}

/// `Animation`: what every animation type has.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Animation",
    extends = QtObject,
    uncreatable,
    enums = animation_enums
)]
pub struct Animation {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub running: bool,
    #[ljos(notify, write = paused_written)]
    pub paused: bool,
    /// How many passes; negative ([`Animation.Infinite`](animation_enums))
    /// for no end.
    #[ljos(notify)]
    pub loops: i32,
    #[ljos(notify)]
    pub always_run_to_end: bool,
    /// The property it was declared `on` (`NumberAnimation on x`): it
    /// starts by itself and animates that property unless told otherwise.
    #[ljos(skip)]
    pub(crate) on: Option<(ObjectId, PropIndex)>,
    /// `paused: true` was written while `running` was not true yet.
    #[ljos(skip)]
    paused_first: bool,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            running: false,
            paused: false,
            loops: 1,
            always_run_to_end: false,
            on: None,
            paused_first: false,
        }
    }
}

/// Qt gives an object's written values in the order opposite to the one
/// they are written in, and a pause given before the run is refused: of
/// `running` and `paused`, only `paused: true; running: true` starts
/// paused. The order written is kept for [`Animation::completed`].
fn paused_written(cx: &Cx, v: bool) -> Option<bool> {
    let _ = cx.with_mut(|a: &mut Animation| a.paused_first = v && !a.running);
    Some(v)
}

/// `start()`, for native code.
pub fn start_animation(engine: &Engine, anim: ObjectId) {
    driver::start(engine, anim);
}

/// `stop()`, for native code.
pub fn stop_animation(engine: &Engine, anim: ObjectId) {
    driver::stop(engine, anim);
}

#[ljos_impl]
impl Animation {
    #[ljos(signal)]
    fn started();

    #[ljos(signal)]
    fn stopped();

    #[ljos(signal)]
    fn finished();

    #[ljos(invokable)]
    fn start(cx: &Cx) -> Result<(), EngineError> {
        driver::start(cx.engine, cx.this);
        Ok(())
    }

    #[ljos(invokable)]
    fn stop(cx: &Cx) -> Result<(), EngineError> {
        driver::stop(cx.engine, cx.this);
        Ok(())
    }

    #[ljos(invokable)]
    fn pause(cx: &Cx) -> Result<(), EngineError> {
        driver::set_paused(cx.engine, cx.this, true);
        Ok(())
    }

    #[ljos(invokable)]
    fn resume(cx: &Cx) -> Result<(), EngineError> {
        driver::set_paused(cx.engine, cx.this, false);
        Ok(())
    }

    #[ljos(invokable)]
    fn restart(cx: &Cx) -> Result<(), EngineError> {
        driver::stop(cx.engine, cx.this);
        driver::start(cx.engine, cx.this);
        Ok(())
    }

    #[ljos(invokable)]
    fn complete(cx: &Cx) -> Result<(), EngineError> {
        driver::complete(cx.engine, cx.this);
        Ok(())
    }

    /// From here on `running` and `paused` do what the methods do,
    /// whoever sets them.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let me = cx.this;
        let engine = cx.engine;
        let managed = is_managed(engine, me);
        let source = cx.with(|a: &Animation| a.on.is_some())?;
        let running = cx.get(Animation::RUNNING)?;
        let paused = cx.get(Animation::PAUSED)?;
        let start_paused = cx.with(|a: &Animation| a.paused_first)? && running && !managed;
        if paused && !start_paused {
            // What Qt says of the pause it gives before the run.
            driver::set_paused(engine, me, true);
            cx.set(Animation::PAUSED, false)?;
        }
        // A write is the method call, with the method's order of signals;
        // the animation stores the value itself.
        engine.set_interceptor(
            me,
            Animation::RUNNING.index,
            Some(Rc::new(move |e, v, how| match how {
                Interception::Write => {
                    if v.to_boolean() {
                        driver::start(e, me);
                    } else {
                        driver::stop(e, me);
                    }
                    true
                }
                // Stored first; the watch below follows it.
                Interception::Binding => false,
            })),
        );
        engine.set_interceptor(
            me,
            Animation::PAUSED.index,
            Some(Rc::new(move |e, v, how| match how {
                Interception::Write => {
                    driver::set_paused(e, me, v.to_boolean());
                    true
                }
                Interception::Binding => false,
            })),
        );
        // A binding's new value arrives here. So does every value the
        // driver writes, which by then is what the animation is doing.
        engine.watch(me, Animation::RUNNING.index, move |e, v| {
            let want = v.to_boolean();
            if want != driver::is_running(e, me) {
                if want {
                    driver::start(e, me);
                } else {
                    driver::stop(e, me);
                }
            }
        })?;
        engine.watch(me, Animation::PAUSED.index, move |e, v| {
            let want = v.to_boolean();
            if want != driver::is_paused(e, me) {
                driver::set_paused(e, me, want);
            }
        })?;
        if managed {
            return Ok(());
        }
        if running || (source && is_unset(engine, me, Animation::RUNNING.index)) {
            driver::start(engine, me);
            if start_paused {
                driver::set_paused(engine, me, true);
            }
        }
        Ok(())
    }
}

pub(crate) fn is_a<T: LjosType>(engine: &Engine, obj: ObjectId) -> bool {
    engine.inherits(obj, T::static_meta())
}

/// Whether something else runs this animation: the group it is in, or
/// the `Behavior` it belongs to. Such an animation never starts by itself.
pub(crate) fn is_managed(engine: &Engine, anim: ObjectId) -> bool {
    let Some(owner) = engine.owner(anim) else {
        return false;
    };
    if is_a::<SequentialAnimation>(engine, owner)
        || is_a::<ParallelAnimation>(engine, owner)
        || is_a::<super::transition::Transition>(engine, owner)
    {
        return matches!(
            engine.untrack(|| engine.read_by_name(owner, "animations")),
            Value::List(l) if l.iter().any(|v| v.as_object() == Some(anim))
        );
    }
    is_a::<super::behavior::Behavior>(engine, owner)
        && engine
            .untrack(|| engine.read_by_name(owner, "animation"))
            .as_object()
            == Some(anim)
}

/// `Easing`: the namespace of the curve names.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Easing",
    extends = QtObject,
    uncreatable,
    enums = easing_enums
)]
pub struct Easing {
    #[ljos(base)]
    pub object: QtObject,
}

/// The `easing` group of a [`PropertyAnimation`].
#[derive(Debug, LjosObject)]
#[ljos(name = "EasingCurve", uncreatable, plain_object, enums = easing_enums)]
pub struct EasingGroup {
    /// `Easing.Type`.
    #[ljos(notify, rename = "type", enumeration = "Type")]
    pub ty: i32,
    #[ljos(notify)]
    pub amplitude: f64,
    #[ljos(notify)]
    pub overshoot: f64,
    #[ljos(notify)]
    pub period: f64,
    /// Control points of `Easing.BezierSpline`.
    #[ljos(notify)]
    pub bezier_curve: Vec<Value>,
}

impl Default for EasingGroup {
    fn default() -> Self {
        let c = Curve::default();
        Self {
            ty: c.ty,
            amplitude: c.amplitude,
            overshoot: c.overshoot,
            period: c.period,
            bezier_curve: Vec::new(),
        }
    }
}

/// `PropertyAnimation`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "PropertyAnimation", extends = Animation)]
pub struct PropertyAnimation {
    #[ljos(base)]
    pub animation: Animation,
    #[ljos(notify)]
    pub target: Option<ObjectId>,
    #[ljos(list, nulls, holds = "QtObject")]
    pub targets: LjosList,
    #[ljos(notify)]
    pub property: Atom,
    #[ljos(notify)]
    pub properties: Atom,
    /// `undefined`: the value the property has when the animation begins.
    #[ljos(notify)]
    pub from: Value,
    /// `undefined`: the property is left alone.
    #[ljos(notify)]
    pub to: Value,
    /// Milliseconds.
    #[ljos(notify)]
    pub duration: i32,
    #[ljos(group)]
    pub easing: EasingGroup,
}

impl Default for PropertyAnimation {
    fn default() -> Self {
        Self {
            animation: Animation::default(),
            target: None,
            targets: LjosList::new(),
            property: Atom::EMPTY,
            properties: Atom::EMPTY,
            from: Value::Undefined,
            to: Value::Undefined,
            duration: 250,
            easing: EasingGroup::default(),
        }
    }
}

/// `NumberAnimation`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "NumberAnimation", extends = PropertyAnimation)]
pub struct NumberAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
}

/// `ColorAnimation`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "ColorAnimation", extends = PropertyAnimation)]
pub struct ColorAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
}

/// `SequentialAnimation`: one child after the other.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "SequentialAnimation",
    extends = Animation,
    default = "animations"
)]
pub struct SequentialAnimation {
    #[ljos(base)]
    pub animation: Animation,
    #[ljos(list, holds = "Animation")]
    pub animations: LjosList,
}

/// `ParallelAnimation`: all children at once.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ParallelAnimation",
    extends = Animation,
    default = "animations"
)]
pub struct ParallelAnimation {
    #[ljos(base)]
    pub animation: Animation,
    #[ljos(list, holds = "Animation")]
    pub animations: LjosList,
}

/// `PauseAnimation`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "PauseAnimation", extends = Animation)]
pub struct PauseAnimation {
    #[ljos(base)]
    pub animation: Animation,
    /// Milliseconds.
    #[ljos(notify)]
    pub duration: i32,
}

impl Default for PauseAnimation {
    fn default() -> Self {
        Self {
            animation: Animation::default(),
            duration: 250,
        }
    }
}
