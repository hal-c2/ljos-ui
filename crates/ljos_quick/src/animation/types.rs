//! The animation types: `Animation` and what derives from it.
//!
//! The objects only hold what QML wrote. What an animation does is worked
//! out when it starts ([`super::timeline`]) and carried out by the
//! [`driver`](super::driver).

use std::rc::Rc;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, Interception, LjosList, LjosObject, ObjectId, PropIndex,
    QtObject, Value, ljos_impl,
};

use super::driver;
use super::easing::easing_enums;
use crate::enums::EnumTable;
use crate::item::{is_a, is_unset};

pub(crate) fn animation_enums() -> EnumTable {
    vec![("Loops", vec![("Infinite", -2)])]
}

/// `Animation` (QtQuick): what every animation type has.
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
    /// What a derived type asks of the run.
    #[ljos(skip)]
    pub way: Way,
}

/// `start()`, for native code.
pub fn start_animation(engine: &Engine, anim: ObjectId) {
    driver::start(engine, anim);
}

/// `stop()`, for native code.
pub fn stop_animation(engine: &Engine, anim: ObjectId) {
    driver::stop(engine, anim);
}

/// Asked at each start for what an animation animates unless told otherwise.
pub type DefaultOn = fn(&Engine, ObjectId) -> Option<(ObjectId, PropIndex)>;

/// What a type derived from `Animation` outside this crate changes about how
/// a run goes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Way {
    /// `finished` comes after every `stopped`, told to stop or not.
    pub every_stop_finishes: bool,
    /// One pass, whatever `loops` says; the type counts them itself.
    pub single_pass: bool,
    /// What it animates when no target is given, as for `Behavior on x`
    /// but not starting by itself.
    pub default_on: Option<DefaultOn>,
    /// Whether the run that stopped reached its end; read in `stopped`.
    pub ended_by_itself: bool,
    /// Set in `stopped`: the `finished` after it does not come.
    pub hold_finished: bool,
    /// What it moves is time passing, not something on the screen (how
    /// long a delay button has been held): reduced motion leaves its pace
    /// alone, as it does a run without end, since at its end at once it
    /// would say nothing true.
    pub keeps_time: bool,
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
            way: Way::default(),
        }
    }
}

/// Qt gives an object's written values in the order opposite to the one
/// they are written in, and a pause given before the run is refused: of
/// `running` and `paused`, only `paused: true; running: true` starts
/// paused. Values are given here in the order written, so the order is
/// kept for [`Animation::completed`].
fn paused_written(cx: &Cx, v: bool) -> Option<bool> {
    let _ = cx.with_mut(|a: &mut Animation| a.paused_first = v && !a.running);
    Some(v)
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

/// Whether something else runs this animation: the group or the
/// `Transition` it is in, or the `Behavior` it belongs to. Such an
/// animation never starts by itself.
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

/// `Easing` (QtQuick): the namespace of the curve names.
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
        let c = super::easing::Curve::default();
        Self {
            ty: c.ty,
            amplitude: c.amplitude,
            overshoot: c.overshoot,
            period: c.period,
            bezier_curve: Vec::new(),
        }
    }
}

/// `PropertyAnimation` (QtQuick).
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

/// `NumberAnimation` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "NumberAnimation", extends = PropertyAnimation)]
pub struct NumberAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
}

/// `ColorAnimation` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "ColorAnimation", extends = PropertyAnimation)]
pub struct ColorAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
}

pub(crate) fn rotation_enums() -> EnumTable {
    vec![(
        "RotationDirection",
        vec![
            ("Numerical", 0),
            ("Shortest", 1),
            ("Clockwise", 2),
            ("Counterclockwise", 3),
        ],
    )]
}

/// `RotationAnimation` (QtQuick): an angle, and which way round it turns.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "RotationAnimation",
    extends = PropertyAnimation,
    enums = rotation_enums
)]
pub struct RotationAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
    /// `RotationAnimation.RotationDirection`.
    #[ljos(notify, enumeration = "RotationDirection")]
    pub direction: i32,
}

/// `Vector3dAnimation` (QtQuick): a PropertyAnimation on a `vector3d`,
/// each component moving on its own.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Vector3dAnimation", extends = PropertyAnimation)]
pub struct Vector3dAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
}

pub(crate) fn quaternion_enums() -> EnumTable {
    vec![("Type", vec![("Slerp", 0), ("Nlerp", 1)])]
}

/// `QuaternionAnimation` (QtQuick3D): turns a `quaternion` property
/// along an arc. Its type lives here, beside the other animations it
/// runs with, and the QtQuick3D module crate registers it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick3D",
    name = "QuaternionAnimation",
    extends = PropertyAnimation,
    enums = quaternion_enums
)]
pub struct QuaternionAnimation {
    #[ljos(base)]
    pub base: PropertyAnimation,
    /// `QuaternionAnimation.Type`: Slerp or Nlerp.
    #[ljos(notify, rename = "type", enumeration = "Type")]
    pub kind: i32,
    /// `from` as turns in degrees about X, Y and Z, when `from` is not
    /// given.
    #[ljos(notify)]
    pub from_x_rotation: f64,
    #[ljos(notify)]
    pub from_y_rotation: f64,
    #[ljos(notify)]
    pub from_z_rotation: f64,
    #[ljos(notify)]
    pub to_x_rotation: f64,
    #[ljos(notify)]
    pub to_y_rotation: f64,
    #[ljos(notify)]
    pub to_z_rotation: f64,
}

/// `Animator` (QtQuick): moves one property of an item as a
/// NumberAnimation would, but the property keeps its old value until the
/// animator ends; only the picture moves on the way
/// ([`super::shown`]).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "Animator", extends = Animation, uncreatable)]
pub struct Animator {
    #[ljos(base)]
    pub animation: Animation,
    #[ljos(notify, object = "Item")]
    pub target: Option<ObjectId>,
    /// Never written: the value the property has when the animator begins.
    #[ljos(notify)]
    pub from: f64,
    /// Never written: what a Behavior or a state gives, else 0.
    #[ljos(notify)]
    pub to: f64,
    /// Milliseconds.
    #[ljos(notify)]
    pub duration: i32,
    #[ljos(group)]
    pub easing: EasingGroup,
}

impl Default for Animator {
    fn default() -> Self {
        Self {
            animation: Animation::default(),
            target: None,
            from: 0.0,
            to: 0.0,
            duration: 250,
            easing: EasingGroup::default(),
        }
    }
}

/// `OpacityAnimator` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "OpacityAnimator", extends = Animator)]
pub struct OpacityAnimator {
    #[ljos(base)]
    pub base: Animator,
}

/// `XAnimator` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "XAnimator", extends = Animator)]
pub struct XAnimator {
    #[ljos(base)]
    pub base: Animator,
}

/// `YAnimator` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "YAnimator", extends = Animator)]
pub struct YAnimator {
    #[ljos(base)]
    pub base: Animator,
}

/// `ScaleAnimator` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "ScaleAnimator", extends = Animator)]
pub struct ScaleAnimator {
    #[ljos(base)]
    pub base: Animator,
}

/// `RotationAnimator` (QtQuick): turns `rotation` the way `direction`
/// says, as a RotationAnimation does.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "RotationAnimator",
    extends = Animator,
    enums = rotation_enums
)]
pub struct RotationAnimator {
    #[ljos(base)]
    pub base: Animator,
    /// `RotationAnimator.RotationDirection`.
    #[ljos(notify, enumeration = "RotationDirection")]
    pub direction: i32,
}

/// `UniformAnimator` (QtQuick): moves the property of a ShaderEffect that
/// `uniform` names.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "UniformAnimator", extends = Animator)]
pub struct UniformAnimator {
    #[ljos(base)]
    pub base: Animator,
    #[ljos(notify)]
    pub uniform: Atom,
}

pub(crate) fn smoothed_enums() -> EnumTable {
    vec![(
        "ReversingMode",
        vec![("Eased", 0), ("Immediate", 1), ("Sync", 2)],
    )]
}

/// `SmoothedAnimation` (QtQuick): to a value at a velocity, speeding up
/// and slowing down on the way ([`super::smooth`]).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "SmoothedAnimation",
    extends = NumberAnimation,
    enums = smoothed_enums
)]
pub struct SmoothedAnimation {
    #[ljos(base)]
    pub base: NumberAnimation,
    /// Units per second; -1 for none.
    #[ljos(notify)]
    pub velocity: f64,
    /// `SmoothedAnimation.ReversingMode`.
    #[ljos(notify, enumeration = "ReversingMode")]
    pub reversing_mode: i32,
    /// Milliseconds; -1 for none.
    #[ljos(notify)]
    pub maximum_easing_time: f64,
    /// The speed each property it moved had when it was last looked at.
    /// Kept after the run: the next one sets out at that speed, which is
    /// what makes a new value on the way a smooth change of course.
    #[ljos(skip)]
    pub(crate) speeds: Vec<((ObjectId, PropIndex), f64)>,
}

impl Default for SmoothedAnimation {
    fn default() -> Self {
        let mut base = NumberAnimation::default();
        // No duration: the velocity says how long it takes.
        base.base.duration = -1;
        Self {
            base,
            velocity: 200.0,
            reversing_mode: 0,
            maximum_easing_time: -1.0,
            speeds: Vec::new(),
        }
    }
}

impl SmoothedAnimation {
    pub(crate) fn speed(&self, of: (ObjectId, PropIndex)) -> f64 {
        self.speeds
            .iter()
            .find(|(k, _)| *k == of)
            .map_or(0.0, |(_, v)| *v)
    }

    pub(crate) fn set_speed(&mut self, of: (ObjectId, PropIndex), speed: f64) {
        match self.speeds.iter_mut().find(|(k, _)| *k == of) {
            Some((_, v)) => *v = speed,
            None => self.speeds.push((of, speed)),
        }
    }
}

/// `SpringAnimation` (QtQuick): pulled to a value the way a spring would
/// pull it, past it and back ([`super::spring`]).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "SpringAnimation", extends = NumberAnimation)]
pub struct SpringAnimation {
    #[ljos(base)]
    pub base: NumberAnimation,
    /// How hard it pulls; 0 for no spring, which leaves the velocity.
    #[ljos(notify)]
    pub spring: f64,
    #[ljos(notify)]
    pub damping: f64,
    #[ljos(notify)]
    pub mass: f64,
    /// Nearer to the value and slower than this, it is there.
    #[ljos(notify)]
    pub epsilon: f64,
    /// 0 for none.
    #[ljos(notify)]
    pub modulus: f64,
    /// Units per second, the most it may move at; 0 for no limit.
    #[ljos(notify)]
    pub velocity: f64,
    /// Where each property it moved was when it was last looked at, and
    /// how fast. Kept after the run: the next one sets out at that speed
    /// (a new value on the way does not stop the swing), and from that
    /// place where the property could only show it rounded.
    #[ljos(skip)]
    pub(crate) last: Vec<((ObjectId, PropIndex), (f64, f64))>,
}

impl Default for SpringAnimation {
    fn default() -> Self {
        Self {
            base: NumberAnimation::default(),
            spring: 0.0,
            damping: 0.0,
            mass: 1.0,
            epsilon: 0.01,
            modulus: 0.0,
            velocity: 0.0,
            last: Vec::new(),
        }
    }
}

impl SpringAnimation {
    /// The value and the speed `of` had when this animation last moved it.
    pub(crate) fn last(&self, of: (ObjectId, PropIndex)) -> Option<(f64, f64)> {
        self.last.iter().find(|(k, _)| *k == of).map(|(_, v)| *v)
    }

    pub(crate) fn set_last(&mut self, of: (ObjectId, PropIndex), state: (f64, f64)) {
        match self.last.iter_mut().find(|(k, _)| *k == of) {
            Some((_, v)) => *v = state,
            None => self.last.push((of, state)),
        }
    }
}

/// `SequentialAnimation` (QtQuick): one child after the other.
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

/// `ParallelAnimation` (QtQuick): all children at once.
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

/// `PauseAnimation` (QtQuick).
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

/// `ScriptAction` (QtQuick): a statement that runs when its turn comes.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "ScriptAction", extends = Animation)]
pub struct ScriptAction {
    #[ljos(base)]
    pub animation: Animation,
    /// Kept by the engine as a statement ([`Engine::run_script`]); the
    /// field holds nothing.
    #[ljos(notify)]
    pub script: Value,
    /// The `StateChangeScript` to run instead, inside a transition.
    #[ljos(notify)]
    pub script_name: Atom,
}

/// `PropertyAction` (QtQuick): sets properties when its turn comes.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "PropertyAction", extends = Animation)]
pub struct PropertyAction {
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
    #[ljos(notify)]
    pub value: Value,
}

/// `AnchorAnimation` (QtQuick): in a transition, moves the items a state
/// anchored otherwise from where they were to where they now belong.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "AnchorAnimation", extends = Animation)]
pub struct AnchorAnimation {
    #[ljos(base)]
    pub animation: Animation,
    /// The items it moves; none: every item the state anchored otherwise.
    #[ljos(list, nulls, holds = "Item")]
    pub targets: LjosList,
    /// Milliseconds.
    #[ljos(notify)]
    pub duration: i32,
    #[ljos(group)]
    pub easing: EasingGroup,
}

impl Default for AnchorAnimation {
    fn default() -> Self {
        Self {
            animation: Animation::default(),
            targets: LjosList::new(),
            duration: 250,
            easing: EasingGroup::default(),
        }
    }
}

/// `ParentAnimation` (QtQuick): in a transition, what is inside it moves
/// an item a state gave another parent from where it was on screen to
/// its place there.
///
/// It runs its animations all at once, which is what a
/// `ParallelAnimation` does: so it is one here.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ParentAnimation",
    extends = ParallelAnimation,
    default = "animations"
)]
pub struct ParentAnimation {
    #[ljos(base)]
    pub base: ParallelAnimation,
    /// Stored: the item is the one the state reparents.
    #[ljos(notify, object = "Item")]
    pub target: Option<ObjectId>,
    /// Stored: the parent is the one the state gives.
    #[ljos(notify, object = "Item")]
    pub new_parent: Option<ObjectId>,
    /// Stored.
    #[ljos(notify, object = "Item")]
    pub via: Option<ObjectId>,
}
