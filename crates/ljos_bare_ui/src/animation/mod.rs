//! Animations on a device: the desktop's (`ljos_quick`'s) types, names,
//! defaults and values at the same times, stepped by the host's clock.
//!
//! A host steps them with [`step`], which also fires the engine's timers,
//! and sleeps until the time it returns: the next frame while something
//! moves, the next timer when nothing does, `None` when neither waits.
//! A still program takes no frames.
//!
//! Here: `Animation`, `PropertyAnimation`, `NumberAnimation`,
//! `ColorAnimation`, `SequentialAnimation`, `ParallelAnimation`,
//! `PauseAnimation`, `Behavior` and `Easing` (every curve, with
//! `amplitude`, `period`, `overshoot` and `bezierCurve`), and the
//! `Transition` and attached `ViewTransition` that what arranges children
//! runs for a child it places ([`transition`]).
//!
//! Left out, as no device program uses them yet: the Animators,
//! `SmoothedAnimation`, `SpringAnimation`, `RotationAnimation`,
//! `AnchorAnimation`, `ParentAnimation`, `Vector3dAnimation`, states and
//! the transitions between them, `ScriptAction`, `PropertyAction`, `AnimationController`,
//! `FrameAnimation`, an animation or Behavior on a member of a value
//! (`font.pixelSize`), a run that rests between passes without frames,
//! and a change of reduced motion reaching runs already under way (it
//! applies from their next start). While a run is under way frames come
//! at the frame interval, during a `PauseAnimation` in it too.

mod behavior;
mod driver;
mod easing;
mod motion;
mod timeline;
pub(crate) mod transition;
mod types;

// `module!` expands to `vec![…]`.
use alloc::vec;

use ljos_engine::{Engine, ObjectId};
use ljos_runtime::Time;

pub use behavior::{Behavior, BehaviorTarget};
pub use driver::{
    DEFAULT_FRAME_INTERVAL, advance, next_deadline, reduced_motion, running_count,
    set_frame_interval, set_reduced_motion,
};
pub use easing::{BEZIER_SPLINE, Curve, NAMES};
pub use motion::REDUCED_FADE_MAX_MS;
pub use transition::{Transition, ViewTransition, ViewTransitionAttached};
pub use types::{
    Animation, ColorAnimation, Easing, EasingGroup, NumberAnimation, ParallelAnimation,
    PauseAnimation, PropertyAnimation, SequentialAnimation, start_animation, stop_animation,
};

use types::is_a;

/// Registers the animation types under `QtQuick` and `Ljos.Ui`, and what
/// `on` does with them (`NumberAnimation on x`, `Behavior on x`).
pub fn register_animation(engine: &Engine) {
    let d = engine.extension::<driver::Driver>();
    if d.registered.replace(true) {
        return;
    }
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [
        Animation, PropertyAnimation, NumberAnimation, ColorAnimation, SequentialAnimation,
        ParallelAnimation, PauseAnimation, Behavior, Easing, Transition, ViewTransition,
    ]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Animation, PropertyAnimation, NumberAnimation, ColorAnimation, SequentialAnimation,
        ParallelAnimation, PauseAnimation, Behavior, Easing, Transition, ViewTransition,
    ]));
    engine.on_value_source(|e, source, target, prop| {
        if is_a::<Behavior>(e, source) {
            behavior::attach(e, source, target, prop);
            true
        } else if is_a::<Animation>(e, source) {
            e.with_mut::<Animation, _>(source, |a| a.on = Some((target, prop)))
                .is_ok()
        } else {
            false
        }
    });
}

/// One step of a program's time: the engine's timers that are due fire,
/// then every animation is brought to `now`. Returns when to step next:
/// the earlier of the next timer and the next frame, `None` when nothing
/// waits.
pub fn step(engine: &Engine, now: Time) -> Option<Time> {
    engine.advance_timers(now);
    advance(engine, now);
    next_wake(engine)
}

/// When [`step`] must next run, without stepping: the earlier of the
/// engine's next timer and the next animation frame.
pub fn next_wake(engine: &Engine) -> Option<Time> {
    match (engine.next_timer_deadline(), next_deadline(engine)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Whether `anim` is running now (what `running` shows, without reading
/// it through a binding).
pub fn is_running(engine: &Engine, anim: ObjectId) -> bool {
    driver::is_running(engine, anim)
}
