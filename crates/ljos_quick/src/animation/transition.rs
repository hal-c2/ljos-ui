//! `Transition`: animations that something else starts, on an object it
//! names.
//!
//! The type holds its animations; [`run_transition`] runs them all at
//! once, the way a `Behavior` runs its one: as driven runs, which show
//! `running` and emit nothing. An animation that names no target moves
//! the object the transition is run on, and only the properties it names;
//! [`run_transition_to`] gives such an animation a property and a value
//! to move it to instead, as a `Behavior` does.
//!
//! A popup runs its `enter` and `exit` transitions this way, and a view
//! the ones for its delegates.
//!
//! Between two states it is different ([`crate::states`]): one of the
//! transitions of the item is chosen by `from` and `to` ([`choose`]), and
//! its animations move what the change of state changed, as one timeline
//! under the transition.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-transition.html.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use ljos_engine::{Atom, Engine, LjosList, LjosObject, ObjectId, PropIndex, QtObject, Value};
use ljos_reactive::WriteKind;

use super::driver;
use super::motion;
use super::timeline::{Defaults, NO_PROPERTY, Timed, passage_of};

/// `Transition` (QtQuick).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Transition",
    extends = QtObject,
    default = "animations"
)]
pub struct Transition {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(list, nulls, holds = "Animation")]
    pub animations: LjosList,
    /// A transition that is not enabled is over as soon as it is run.
    #[ljos(notify)]
    pub enabled: bool,
    /// The states it leads from: names with commas between, `*` for any.
    #[ljos(notify)]
    pub from: Atom,
    /// The states it leads to, written as `from` is.
    #[ljos(notify)]
    pub to: Atom,
    /// It is also for the way back, run in the opposite order.
    #[ljos(notify)]
    pub reversible: bool,
    #[ljos(notify, readonly)]
    pub running: bool,
    /// Counts the runs, so that the end of an animation of a run that was
    /// stopped or replaced is not taken for the end of the present one.
    #[ljos(skip)]
    run: Rc<Cell<u64>>,
    /// The object reduced motion fades in place of a passage that would
    /// move it, and the opacity it had: given back when the run is
    /// stopped or the way out is over.
    #[ljos(skip)]
    faded: Rc<Cell<Option<(ObjectId, f64)>>>,
    /// The passages run beside one another ([`run_passage_beside`]).
    #[ljos(skip)]
    passing: Rc<Passing>,
}

/// The passages of a transition that run beside one another.
#[derive(Default)]
struct Passing {
    list: RefCell<Vec<Rc<Way>>>,
}

/// The passage each object is on, of whichever transition, and the
/// number the next passage is given. One per engine: the driver keeps one
/// run per object, so a passage that starts on an object that is on
/// another transition's (an exit on the way in) ends that one, with its
/// end, before the driver replaces it.
#[derive(Default)]
struct Passages {
    on: RefCell<HashMap<ObjectId, Rc<Way>>>,
    next: Cell<u64>,
}

/// One run of a transition on one object, beside its runs on others.
struct Way {
    id: u64,
    transition: ObjectId,
    target: ObjectId,
    /// Not kept by its runs: a transition may go before they are over.
    passing: Weak<Passing>,
    /// What reduced motion faded, and the opacity it had.
    give_back: Option<(ObjectId, f64)>,
    /// Off the lists: over, or ended before.
    left: Cell<bool>,
    done: Box<dyn Fn(&Engine)>,
}

impl Way {
    /// Takes the run off the lists, without a word to who started it.
    /// False if it was off them.
    fn leave(&self, engine: &Engine) -> bool {
        if self.left.replace(true) {
            return false;
        }
        {
            let passages = engine.extension::<Passages>();
            let mut on = passages.on.borrow_mut();
            if on.get(&self.target).is_some_and(|w| w.id == self.id) {
                on.remove(&self.target);
            }
        }
        restore(engine, self.give_back);
        if let Some(passing) = self.passing.upgrade() {
            let none = {
                let mut list = passing.list.borrow_mut();
                list.retain(|w| w.id != self.id);
                list.is_empty()
            };
            if none {
                show_running(engine, self.transition, false);
            }
        }
        true
    }

    fn end(&self, engine: &Engine) {
        if self.leave(engine) {
            (self.done)(engine);
        }
    }
}

impl std::fmt::Debug for Passing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Passing")
            .field("running", &self.list.borrow().len())
            .finish()
    }
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            animations: LjosList::new(),
            enabled: true,
            from: Atom::from("*"),
            to: Atom::from("*"),
            reversible: false,
            running: false,
            run: Rc::default(),
            faded: Rc::default(),
            passing: Rc::default(),
        }
    }
}

pub(crate) fn show_running(engine: &Engine, transition: ObjectId, on: bool) {
    if engine.is_alive(transition) {
        let _ = engine.write_internal(
            transition,
            Transition::RUNNING.index,
            Value::Bool(on),
            WriteKind::Host,
        );
    }
}

pub(crate) fn animations(engine: &Engine, transition: ObjectId) -> Vec<ObjectId> {
    match engine.untrack(|| engine.read(transition, Transition::ANIMATIONS.index)) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|a| engine.is_alive(*a))
            .collect(),
        _ => Vec::new(),
    }
}

/// Runs the animations of `transition` on `target`, all at once, and
/// calls `done` when the last of them has ended: before this returns if
/// none takes time (no animations, a transition that is not enabled, or
/// with reduced motion one that only moves). A run of it that is under way is replaced, and its
/// `done` is never called. Nothing if `transition` is no `Transition`.
pub fn run_transition(
    engine: &Engine,
    transition: ObjectId,
    target: ObjectId,
    done: impl Fn(&Engine) + 'static,
) {
    let defaults = Defaults {
        obj: target,
        prop: NO_PROPERTY,
        to: None,
        place: None,
        aimed: None,
    };
    run(engine, transition, &defaults, Rc::new(done));
}

/// Runs `transition` as [`run_transition`] does, except that an animation
/// that names no property moves `prop` of `target` to `to`, as one in a
/// `Behavior` does; with nothing to run, `prop` is `to` at once. A control
/// whose own value a transition animates (a swipe's position) runs it this
/// way.
pub fn run_transition_to(
    engine: &Engine,
    transition: ObjectId,
    target: ObjectId,
    prop: PropIndex,
    to: Value,
    done: impl Fn(&Engine) + 'static,
) {
    let defaults = Defaults {
        obj: target,
        prop,
        to: Some(to),
        place: None,
        aimed: None,
    };
    run(engine, transition, &defaults, Rc::new(done));
}

/// Which way an object goes when a transition is run on it as a passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    /// It comes into view: a popup opens, a page is pushed.
    Enter,
    /// It goes out of view.
    Exit,
}

/// Runs `transition` on `target` as [`run_transition`] does, for an object
/// coming into view or going out of it. With reduced motion a passage
/// that would move `target` (grow it, slide it) and does not fade it
/// fades it instead, where it ends ([`Passage::Enter`]: from transparent
/// to the opacity it has) or where it is ([`Passage::Exit`]: to
/// transparent, and then the movement, which is at its end at once, and
/// the opacity it had back). `done` is called when the fade is over too,
/// so that what the end of the passage tells comes when it is seen to end.
pub fn run_passage(
    engine: &Engine,
    transition: ObjectId,
    target: ObjectId,
    passage: Passage,
    done: impl Fn(&Engine) + 'static,
) {
    let Ok((run, faded)) =
        engine.with::<Transition, _>(transition, |t| (t.run.clone(), t.faded.clone()))
    else {
        return;
    };
    let enabled = engine
        .untrack(|| engine.read(transition, Transition::ENABLED.index))
        .to_boolean();
    let calm = enabled && crate::system_prefs::reduced_motion_now(engine);
    let (moves, fades) = if calm {
        passage_of(engine, &animations(engine, transition), target)
    } else {
        (false, false)
    };
    let opacity = engine
        .property_index(target, "opacity")
        .ok()
        .map(|p| engine.untrack(|| engine.read(target, p)).to_number());
    let (Some(opacity), true, false) = (opacity, moves, fades) else {
        run_transition(engine, transition, target, done);
        return;
    };
    let (from, to) = match passage {
        Passage::Enter => (0.0, opacity),
        Passage::Exit => (opacity, 0.0),
    };
    let micros = i64::from(motion::REDUCED_FADE_MAX_MS) * 1000;
    let Some(fade) = Timed::fade(engine, target, from, to, micros) else {
        run_transition(engine, transition, target, done);
        return;
    };
    let done: Rc<dyn Fn(&Engine)> = Rc::new(done);
    match passage {
        Passage::Enter => {
            // The movement is at its end at once; the passage is over when
            // the fade is too.
            let left = Rc::new(Cell::new(2u8));
            let part = {
                let (left, done) = (left.clone(), done.clone());
                Rc::new(move |e: &Engine| {
                    left.set(left.get().saturating_sub(1));
                    if left.get() == 0 {
                        show_running(e, transition, false);
                        done(e);
                    }
                })
            };
            run_transition(engine, transition, target, {
                let part = part.clone();
                move |e| part(e)
            });
            let id = run.get();
            faded.set(Some((target, opacity)));
            show_running(engine, transition, true);
            let ended: driver::Done = Rc::new(move |e| {
                if run.get() == id {
                    faded.set(None);
                    part(e);
                }
            });
            driver::start_timeline(engine, transition, fade, Some(ended));
        }
        Passage::Exit => {
            stop_run(engine, transition);
            let id = run.get();
            faded.set(Some((target, opacity)));
            show_running(engine, transition, true);
            let ended: driver::Done = Rc::new(move |e| {
                if run.get() != id {
                    return;
                }
                // Starting the transition stops what ran before it, which
                // would give the opacity back while it is still to be
                // seen.
                let saved = faded.take();
                let over = Rc::new(Cell::new(false));
                run_transition(e, transition, target, {
                    let (faded, over, done) = (faded.clone(), over.clone(), done.clone());
                    move |e| {
                        over.set(true);
                        restore(e, faded.take().or(saved));
                        done(e);
                    }
                });
                if !over.get() {
                    faded.set(saved);
                }
            });
            driver::start_timeline(engine, transition, fade, Some(ended));
        }
    }
}

/// Runs `transition` on `target` as [`run_passage`] does, as a run of its
/// own beside the runs of it on other objects: the items a view lets in
/// or out at once each have their passage. A new passage of `target`
/// ends the one it is on, of this transition or another. `done` is called when the passage is over, and
/// also when it is ended before ([`stop_transition`]), so that what waits
/// for an object's way out is never left waiting.
pub fn run_passage_beside(
    engine: &Engine,
    transition: ObjectId,
    target: ObjectId,
    passage: Passage,
    done: impl Fn(&Engine) + 'static,
) {
    if engine.with::<Transition, _>(transition, |_| ()).is_err() {
        return;
    }
    end_passage(engine, target);
    let anims = to_run(engine, transition);
    if anims.is_empty() {
        done(engine);
        return;
    }
    let ready = passage_to(engine, &anims, target, passage, None);
    run_beside(engine, transition, target, ready, done);
}

/// What `transition` runs now: its animations, none while it is not
/// enabled.
pub(crate) fn to_run(engine: &Engine, transition: ObjectId) -> Vec<ObjectId> {
    let enabled = engine
        .untrack(|| engine.read(transition, Transition::ENABLED.index))
        .to_boolean();
    if enabled {
        animations(engine, transition)
    } else {
        Vec::new()
    }
}

/// A timeline made for one object, for [`run_beside`].
pub(crate) struct Ready {
    pub timeline: Timed,
    /// What reduced motion fades in place of a movement, and the opacity
    /// it has back when that is over.
    give_back: Option<(ObjectId, f64)>,
}

impl From<Timed> for Ready {
    fn from(timeline: Timed) -> Self {
        Self {
            timeline,
            give_back: None,
        }
    }
}

/// The timeline of a passage of `target` through `anims`, with reduced
/// motion as [`run_passage`] has it. With `place`, an animation of the
/// target's `x` or `y` that says no end ends there.
pub(crate) fn passage_to(
    engine: &Engine,
    anims: &[ObjectId],
    target: ObjectId,
    passage: Passage,
    place: Option<[f64; 2]>,
) -> Ready {
    let defaults = Defaults {
        obj: target,
        prop: NO_PROPERTY,
        to: None,
        place,
        aimed: None,
    };
    let movement = Timed::of_passage(engine, anims, &defaults);
    // With reduced motion a passage that moves and does not fade fades,
    // as `run_passage` has it.
    let (moves, fades) = if crate::system_prefs::reduced_motion_now(engine) {
        passage_of(engine, anims, target)
    } else {
        (false, false)
    };
    let opacity = engine
        .property_index(target, "opacity")
        .ok()
        .map(|p| engine.untrack(|| engine.read(target, p)).to_number())
        .filter(|_| moves && !fades);
    let micros = i64::from(motion::REDUCED_FADE_MAX_MS) * 1000;
    let (timeline, give_back) = match (opacity, passage) {
        (Some(o), Passage::Enter) => match Timed::fade(engine, target, 0.0, o, micros) {
            Some(fade) => (Timed::together(vec![movement, fade]), None),
            None => (movement, None),
        },
        // Faded where it is, then the movement, which is at its end at
        // once, and the opacity it had back.
        (Some(o), Passage::Exit) => match Timed::fade(engine, target, o, 0.0, micros) {
            Some(fade) => (Timed::in_turn(vec![fade, movement]), Some((target, o))),
            None => (movement, None),
        },
        (None, _) => (movement, None),
    };
    Ready {
        timeline,
        give_back,
    }
}

/// Runs `ready` on `target` as a run of `transition` of its own, beside
/// those on other objects: `running` is true while one of them goes on.
/// The run `target` is on is ended first. `done` as
/// [`run_passage_beside`] calls it.
pub(crate) fn run_beside(
    engine: &Engine,
    transition: ObjectId,
    target: ObjectId,
    ready: Ready,
    done: impl Fn(&Engine) + 'static,
) {
    let Ok(passing) = engine.with::<Transition, _>(transition, |t| t.passing.clone()) else {
        return;
    };
    end_passage(engine, target);
    let passages = engine.extension::<Passages>();
    let id = passages.next.get();
    passages.next.set(id + 1);
    let way = Rc::new(Way {
        id,
        transition,
        target,
        passing: Rc::downgrade(&passing),
        give_back: ready.give_back,
        left: Cell::new(false),
        done: Box::new(done),
    });
    passing.list.borrow_mut().push(Rc::clone(&way));
    passages.on.borrow_mut().insert(target, Rc::clone(&way));
    show_running(engine, transition, true);
    driver::start_timeline(
        engine,
        target,
        ready.timeline,
        Some(Rc::new(move |e| way.end(e))),
    );
}

fn passage_on(engine: &Engine, target: ObjectId) -> Option<Rc<Way>> {
    let passages = engine.extension::<Passages>();
    let on = passages.on.borrow();
    on.get(&target).cloned()
}

/// Whether `target` is on a run [`run_beside`] began.
pub(crate) fn is_passing(engine: &Engine, target: ObjectId) -> bool {
    engine
        .extension::<Passages>()
        .on
        .borrow()
        .contains_key(&target)
}

/// Ends the run [`run_beside`] began on `target` where it is, and calls
/// its end. False if there is none.
pub(crate) fn end_passage(engine: &Engine, target: ObjectId) -> bool {
    let Some(way) = passage_on(engine, target) else {
        return false;
    };
    driver::forget_driven(engine, target);
    way.end(engine);
    true
}

/// [`end_passage`] of `run`, unless another began on `target` since.
pub(crate) fn end_passage_run(engine: &Engine, target: ObjectId, run: &driver::RunRef) {
    let way = passage_on(engine, target);
    if run.forget(engine)
        && let Some(way) = way
    {
        way.end(engine);
    }
}

/// Ends the run on a `target` that is being destroyed: what its end was
/// to do to it is not done.
pub(crate) fn drop_passage(engine: &Engine, target: ObjectId) {
    if let Some(way) = passage_on(engine, target) {
        driver::forget_driven(engine, target);
        way.leave(engine);
    }
}

/// Ends every run [`run_beside`] has of `transition`, each where it is,
/// and calls their ends.
fn end_passages(engine: &Engine, passing: &Passing) {
    let ways: Vec<Rc<Way>> = passing.list.borrow().clone();
    for way in ways {
        if !way.left.get() {
            driver::forget_driven(engine, way.target);
            way.end(engine);
        }
    }
}

/// Gives a faded object back the opacity it had.
fn restore(engine: &Engine, faded: Option<(ObjectId, f64)>) {
    if let Some((obj, opacity)) = faded
        && engine.is_alive(obj)
        && let Ok(p) = engine.property_index(obj, "opacity")
    {
        let _ = engine.write_internal(obj, p, Value::Real(opacity), WriteKind::Animation);
    }
}

fn run(engine: &Engine, transition: ObjectId, defaults: &Defaults, done: Rc<dyn Fn(&Engine)>) {
    let Ok(run) = engine.with::<Transition, _>(transition, |t| t.run.clone()) else {
        return;
    };
    stop_run(engine, transition);
    let id = run.get();
    let anims = to_run(engine, transition);
    if anims.is_empty() {
        // What a `Behavior` without an animation does: the value is there
        // at once.
        if let Some(to) = &defaults.to
            && defaults.prop != NO_PROPERTY
            && engine.is_alive(defaults.obj)
        {
            let _ = engine.write_internal(
                defaults.obj,
                defaults.prop,
                to.clone(),
                WriteKind::Animation,
            );
        }
        done(engine);
        return;
    }
    show_running(engine, transition, true);
    let left = Rc::new(Cell::new(anims.len()));
    for anim in anims {
        let (now, left, done) = (run.clone(), left.clone(), done.clone());
        let ended: driver::Done = Rc::new(move |e| {
            if now.get() != id {
                return;
            }
            left.set(left.get().saturating_sub(1));
            if left.get() == 0 {
                show_running(e, transition, false);
                done(e);
            }
        });
        driver::start_driven(engine, anim, defaults, Some(ended));
        if run.get() != id {
            // Something an animation did stopped the transition.
            return;
        }
    }
}

/// Ends a run of `transition` where it is: the properties stay as they
/// are, and what was to be called at the end of the run is not called.
/// What reduced motion faded in place of a passage has its opacity back.
/// The passages [`run_passage_beside`] runs of it end too, and theirs is
/// called.
pub fn stop_transition(engine: &Engine, transition: ObjectId) {
    stop_run(engine, transition);
    if let Ok(passing) = engine.with::<Transition, _>(transition, |t| t.passing.clone()) {
        end_passages(engine, &passing);
    }
}

/// [`stop_transition`] of the one run that starting another replaces.
fn stop_run(engine: &Engine, transition: ObjectId) {
    let Ok((run, faded)) =
        engine.with::<Transition, _>(transition, |t| (t.run.clone(), t.faded.clone()))
    else {
        return;
    };
    run.set(run.get() + 1);
    if let Some(was) = faded.take() {
        driver::forget_driven(engine, transition);
        restore(engine, Some(was));
    }
    for anim in animations(engine, transition) {
        driver::stop_driven(engine, anim);
    }
    show_running(engine, transition, false);
}

/// How well a `from` or `to` fits a state: 0 for `*`, 1 if it names the
/// state (the base state's name is the empty string), `None` if neither.
fn fit(pattern: &str, state: &str) -> Option<u8> {
    if pattern == "*" {
        Some(0)
    } else if pattern.split(',').any(|name| name.trim() == state) {
        Some(1)
    } else {
        None
    }
}

/// The transition for a change of state from `from` to `to`, and whether
/// it runs reversed: the enabled one that names the most of the two
/// states, the first of those in the list; as itself before reversed.
pub(crate) fn choose(
    engine: &Engine,
    transitions: &[ObjectId],
    from: &str,
    to: &str,
) -> Option<(ObjectId, bool)> {
    let mut best: Option<(u8, bool, ObjectId)> = None;
    for t in transitions {
        let read = |p: ljos_engine::PropIndex| engine.untrack(|| engine.read(*t, p));
        if !engine.is_alive(*t) || !read(Transition::ENABLED.index).to_boolean() {
            continue;
        }
        let pf = read(Transition::FROM.index).to_js_string();
        let pt = read(Transition::TO.index).to_js_string();
        let forward = fit(&pf, from).zip(fit(&pt, to)).map(|(a, b)| a + b);
        let back = if read(Transition::REVERSIBLE.index).to_boolean() {
            fit(&pf, to).zip(fit(&pt, from)).map(|(a, b)| a + b)
        } else {
            None
        };
        for (score, reversed) in [(forward, false), (back, true)] {
            let Some(score) = score else {
                continue;
            };
            let better = match best {
                None => true,
                Some((s, r, _)) => score > s || (score == s && r && !reversed),
            };
            if better {
                best = Some((score, reversed, *t));
            }
        }
    }
    best.map(|(_, reversed, t)| (t, reversed))
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn a_star_fits_every_state_and_a_name_fits_better() {
        assert_eq!(fit("*", "a"), Some(0));
        assert_eq!(fit("*", ""), Some(0));
        assert_eq!(fit("a", "a"), Some(1));
        assert_eq!(fit("a", "b"), None);
    }

    #[test]
    fn a_list_fits_each_state_it_names() {
        assert_eq!(fit("b,c", "c"), Some(1));
        assert_eq!(fit("b, c", "c"), Some(1));
        assert_eq!(fit("b,c", "d"), None);
    }

    #[test]
    fn the_empty_name_is_the_base_state() {
        assert_eq!(fit("", ""), Some(1));
        assert_eq!(fit("", "a"), None);
        assert_eq!(fit("a", ""), None);
    }
}
