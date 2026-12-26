//! When a page hears of what Rust did, and how long an effect lives. The
//! rules only, so that they are tested without a page; `web/store.rs` and
//! `web/effect.rs` give them the faces and the kernel.
//!
//! - What a call into Rust changes is told as the outermost call ends, so
//!   no struct is lent while a handler runs.
//! - An effect's run only reads: a kernel lets no signal be written while it
//!   computes. What a run does to a face, and what it tells, waits for the
//!   `tell` the kernel gives after it, or for the end of the call the run
//!   was in.
//! - The newest wins: what a handler changes or destroys while things are
//!   told is not overtaken by what was still to be told of it.
//! - What a run or a handler left when it panicked is told with whatever is
//!   told next.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A setting that holds while something runs, and goes back however that
/// ends.
#[derive(Debug, Default)]
pub struct During(Cell<bool>);

impl During {
    pub const fn new() -> Self {
        Self(Cell::new(false))
    }

    pub fn get(&self) -> bool {
        self.0.get()
    }

    pub fn run<R>(&self, on: bool, work: impl FnOnce() -> R) -> R {
        struct Back<'a>(&'a Cell<bool>, bool);
        impl Drop for Back<'_> {
            fn drop(&mut self) {
                self.0.set(self.1);
            }
        }
        let _back = Back(&self.0, self.0.replace(on));
        work()
    }
}

/// What one object has to tell: each property with where it ended, and
/// after them the signals, in the order they were emitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told<V> {
    pub properties: Vec<(u32, V)>,
    pub signals: Vec<(&'static str, V)>,
}

/// What is done to a face, and waits while an effect runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Later<V> {
    Set(&'static str, V),
    Call(&'static str, Option<V>),
}

/// Who hears. It may call back in: nothing is borrowed while it does.
pub trait Page<Id, V> {
    fn later(&self, id: Id, what: Later<V>);
    fn told(&self, id: Id, told: Told<V>);
}

type Batch<Id, T> = Vec<(Id, T)>;

/// What waits, and what is being told of it, by the flushes under way. Those
/// batches are kept last first, to hand out from the end: every module links
/// this, and a `VecDeque` is more code than one `reverse`.
#[derive(Debug)]
struct Queue<Id, T> {
    waiting: RefCell<Batch<Id, T>>,
    going: RefCell<Vec<Batch<Id, T>>>,
}

/// One flush's place in [`Queue::going`]. What it has not handed out as it
/// ends, which is by a panic, waits again.
struct Going<'a, Id, T> {
    queue: &'a Queue<Id, T>,
    level: usize,
    /// Puts what was left before what waits, which is newer.
    before: fn(Batch<Id, T>, &mut Batch<Id, T>),
}

impl<Id, T> Drop for Going<'_, Id, T> {
    fn drop(&mut self) {
        let left = self.queue.going.borrow_mut().pop();
        // Where a panic ends the program, as on the web, nothing is ever
        // left, and no module links what puts it back.
        if cfg!(panic = "unwind")
            && let Some(mut left) = left.filter(|left| !left.is_empty())
        {
            left.reverse();
            (self.before)(left, &mut self.queue.waiting.borrow_mut());
        }
    }
}

impl<Id, T> Queue<Id, T> {
    const fn new() -> Self {
        Self {
            waiting: RefCell::new(Vec::new()),
            going: RefCell::new(Vec::new()),
        }
    }

    fn is_empty(&self) -> bool {
        self.waiting.borrow().is_empty()
    }

    /// Hands out what waits now. Nothing is borrowed meanwhile, so `tell`
    /// may add to it, drop from it, and hand out what it added itself.
    fn each(&self, before: fn(Batch<Id, T>, &mut Batch<Id, T>), mut tell: impl FnMut(Id, T)) {
        let mut batch = self.waiting.take();
        batch.reverse();
        self.going.borrow_mut().push(batch);
        let going = Going {
            queue: self,
            level: self.going.borrow().len() - 1,
            before,
        };
        loop {
            let next = self.going.borrow_mut()[going.level].pop();
            let Some((id, what)) = next else { break };
            tell(id, what);
        }
    }

    /// Keeps what `keep` does of all that was not handed out yet.
    fn retain(&self, mut keep: impl FnMut(&Id, &mut T) -> bool) {
        self.waiting
            .borrow_mut()
            .retain_mut(|(id, what)| keep(id, what));
        self.retain_going(keep);
    }

    /// The same of what flushes under way have yet to hand out.
    fn retain_going(&self, mut keep: impl FnMut(&Id, &mut T) -> bool) {
        for batch in self.going.borrow_mut().iter_mut() {
            batch.retain_mut(|(id, what)| keep(id, what));
        }
    }
}

/// What waits to be told.
#[derive(Debug)]
pub struct Tells<Id, V> {
    /// The calls and effect runs under way.
    depth: Cell<u32>,
    reading: During,
    later: Queue<Id, Later<V>>,
    pending: Queue<Id, Told<V>>,
}

impl<Id: Copy + PartialEq, V> Default for Tells<Id, V> {
    fn default() -> Self {
        Self::new()
    }
}

struct Entered<'a>(&'a Cell<u32>);

impl Drop for Entered<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

impl<Id: Copy + PartialEq, V> Tells<Id, V> {
    pub const fn new() -> Self {
        Self {
            depth: Cell::new(0),
            reading: During::new(),
            later: Queue::new(),
            pending: Queue::new(),
        }
    }

    /// A call into Rust begins.
    pub fn enter(&self) {
        self.depth.set(self.depth.get() + 1);
    }

    /// It ends, and the outermost tells everything.
    pub fn leave(&self, page: &impl Page<Id, V>) {
        self.depth.set(self.depth.get() - 1);
        if self.depth.get() == 0 {
            self.flush(page);
        }
    }

    /// Runs what an effect does. A call in it is never the outermost, so
    /// nothing is told before it is over, and nothing by its end either:
    /// the kernel still computes.
    pub fn while_reading<R>(&self, f: impl FnOnce() -> R) -> R {
        self.enter();
        let _entered = Entered(&self.depth);
        self.reading.run(true, f)
    }

    /// Tells what effects left, unless a call or a run is under way, whose
    /// own end is when that is told.
    pub fn tell_all(&self, page: &impl Page<Id, V>) {
        self.enter();
        self.leave(page);
    }

    /// Gives `what` back when it is to be done now, as no effect runs.
    pub fn later(&self, id: Id, what: Later<V>) -> Option<Later<V>> {
        if self.reading.get() {
            self.later.waiting.borrow_mut().push((id, what));
            return None;
        }
        if let Later::Set(name, _) = &what {
            self.later
                .retain(|who, old| *who != id || !matches!(old, Later::Set(n, _) if *n == *name));
        }
        Some(what)
    }

    fn of(&self, id: Id, f: impl FnOnce(&mut Told<V>)) {
        let mut pending = self.pending.waiting.borrow_mut();
        let at = pending.iter().position(|(who, _)| *who == id);
        let at = at.unwrap_or_else(|| {
            let told = Told {
                properties: Vec::new(),
                signals: Vec::new(),
            };
            pending.push((id, told));
            pending.len() - 1
        });
        f(&mut pending[at].1);
    }

    /// A property changed. Told once, with where it ended, in the place its
    /// object got with its first change.
    pub fn property(&self, id: Id, index: u32, value: V) {
        self.pending.retain_going(|who, told| {
            if *who == id {
                told.properties.retain(|(k, _)| *k != index);
            }
            !(told.properties.is_empty() && told.signals.is_empty())
        });
        self.of(id, |told| {
            match told.properties.iter_mut().find(|(k, _)| *k == index) {
                Some(known) => known.1 = value,
                None => told.properties.push((index, value)),
            }
        });
    }

    pub fn signal(&self, id: Id, name: &'static str, args: V) {
        self.of(id, |told| told.signals.push((name, args)));
    }

    /// The object is gone. Its id may be the next one's, which must not hear
    /// what was this one's.
    pub fn forget(&self, id: Id) {
        self.later.retain(|who, _| *who != id);
        self.pending.retain(|who, _| *who != id);
    }

    fn flush(&self, page: &impl Page<Id, V>) {
        // A handler may call back in: that call is an outermost one, which
        // tells of itself before it returns.
        while !(self.later.is_empty() && self.pending.is_empty()) {
            self.later.each(
                |mut left, waiting| {
                    left.append(waiting);
                    *waiting = left;
                },
                |id, what| page.later(id, what),
            );
            self.pending
                .each(Self::told_before, |id, told| page.told(id, told));
        }
    }

    /// Each object stays one entry, as [`Self::of`] finds only the first. No
    /// property is in both: one that is set leaves what is being told.
    fn told_before(mut left: Batch<Id, Told<V>>, waiting: &mut Batch<Id, Told<V>>) {
        for (id, newer) in waiting.drain(..) {
            match left.iter_mut().find(|(who, _)| *who == id) {
                Some((_, told)) => {
                    told.properties.extend(newer.properties);
                    told.signals.extend(newer.signals);
                }
                None => left.push((id, newer)),
            }
        }
        *waiting = left;
    }
}

#[derive(Debug)]
struct Life {
    alive: Cell<bool>,
    running: During,
}

/// An effect's own side of [`Effects`]: whether it still runs.
#[derive(Clone, Debug)]
pub struct Run(Rc<Life>);

impl Run {
    /// Runs `f`, unless the effect was stopped. One that a run of itself
    /// asks for is the kernel's to give later.
    pub fn run(&self, f: impl FnOnce()) {
        if self.0.alive.get() && !self.0.running.get() {
            self.0.running.run(true, f);
        }
    }
}

struct Known<Id, T> {
    owner: Id,
    life: Rc<Life>,
    held: Option<T>,
}

/// The effects there are, each with the `T` that ends it in the kernel.
/// Whoever is given a `T` back ends it: nothing here calls out.
pub struct Effects<Id, T> {
    made: Cell<u32>,
    /// By number, which only grows.
    known: RefCell<Vec<(u32, Known<Id, T>)>>,
}

impl<Id, T> std::fmt::Debug for Effects<Id, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Effects")
            .field("made", &self.made)
            .finish_non_exhaustive()
    }
}

impl<Id: Copy + PartialEq, T> Default for Effects<Id, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id: Copy + PartialEq, T> Effects<Id, T> {
    pub const fn new() -> Self {
        Self {
            made: Cell::new(0),
            known: RefCell::new(Vec::new()),
        }
    }

    /// A new effect of `owner`, before the kernel is asked for it, as the
    /// kernel may run it before it answers.
    pub fn start(&self, owner: Id) -> (u32, Run) {
        let node = self.made.get() + 1;
        self.made.set(node);
        let life = Rc::new(Life {
            alive: Cell::new(true),
            running: During::new(),
        });
        let known = Known {
            owner,
            life: Rc::clone(&life),
            held: None,
        };
        self.known.borrow_mut().push((node, known));
        (node, Run(life))
    }

    /// What ends `node`, as the kernel gave it. Given back when its first
    /// run already ended it (it destroyed its owner).
    pub fn hold(&self, node: u32, held: T) -> Option<T> {
        let mut known = self.known.borrow_mut();
        let at = known.binary_search_by_key(&node, |(made, _)| *made);
        match at.map(|at| &mut known[at].1) {
            Ok(effect) if effect.life.alive.get() => {
                effect.held = Some(held);
                None
            }
            _ => {
                known.retain(|(made, _)| *made != node);
                Some(held)
            }
        }
    }

    /// `node` runs no more. One that stops itself is ended by
    /// [`Effects::told`], so that what this run did is still told.
    pub fn stop(&self, node: u32) -> Option<T> {
        self.end(node, |life| {
            life.alive.set(false);
            !life.running.get()
        })
    }

    /// A run of `node` was told: it is over if it stopped itself.
    pub fn told(&self, node: u32) -> Option<T> {
        self.end(node, |life| !(life.alive.get() || life.running.get()))
    }

    /// Forgets `node` if it `is_over`, and gives what it held.
    fn end(&self, node: u32, is_over: impl FnOnce(&Life) -> bool) -> Option<T> {
        let mut known = self.known.borrow_mut();
        let at = known.binary_search_by_key(&node, |(made, _)| *made).ok()?;
        if !is_over(&known[at].1.life) {
            return None;
        }
        known.remove(at).1.held
    }

    /// `owner` is gone and its effects with it, one that is running too.
    pub fn free(&self, owner: Id) -> Vec<T> {
        let mut known = self.known.borrow_mut();
        let mut ended = Vec::new();
        known.retain_mut(|(_, effect)| {
            let stays = effect.owner != owner;
            if !stays {
                effect.life.alive.set(false);
                ended.extend(effect.held.take());
            }
            stays
        });
        ended
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    type Heard = Box<dyn Fn(&World, u32)>;

    /// A page that writes down what it hears, with the engine's side of a
    /// call and the kernel's side of an effect.
    #[derive(Default)]
    struct World {
        tells: Tells<u32, i32>,
        effects: Effects<u32, u32>,
        heard: RefCell<Vec<String>>,
        /// What a handler does as an object's telling reaches it.
        handler: RefCell<Option<Heard>>,
        ended: RefCell<Vec<u32>>,
    }

    impl Page<u32, i32> for World {
        fn later(&self, id: u32, what: Later<i32>) {
            assert!(!self.tells.reading.get(), "a face is written in a run");
            self.say(match &what {
                Later::Set(name, value) => format!("{id}.{name} = {value}"),
                Later::Call(name, _) => format!("{id}.{name}()"),
            });
            assert_ne!(what, Later::Call("$panics", None), "in a face");
        }

        fn told(&self, id: u32, told: Told<i32>) {
            assert!(!self.tells.reading.get(), "a handler runs in a run");
            for (index, value) in told.properties {
                self.say(format!("{id}#{index} is {value}"));
            }
            for (name, _) in told.signals {
                self.say(format!("{id} {name}"));
            }
            let handler = self.handler.take();
            if let Some(handler) = handler {
                handler(self, id);
            }
        }
    }

    impl World {
        fn say(&self, what: String) {
            self.heard.borrow_mut().push(what);
        }

        fn heard(&self) -> Vec<String> {
            self.heard.take()
        }

        fn call(&self, f: impl FnOnce()) {
            self.tells.enter();
            f();
            self.tells.leave(self);
        }

        /// As `Engine::set` of a base's property.
        fn set(&self, id: u32, name: &'static str, value: i32) {
            self.call(|| {
                if let Some(now) = self.tells.later(id, Later::Set(name, value)) {
                    self.later(id, now);
                }
            });
        }

        /// As the setter of a type's own property.
        fn own(&self, id: u32, index: u32, value: i32) {
            self.call(|| self.tells.property(id, index, value));
        }

        /// What the kernel does with an effect: `run`, and later `tell`.
        fn runs(&self, run: &Run, f: impl FnOnce()) {
            run.run(|| self.tells.while_reading(f));
        }

        fn tell(&self, node: u32) {
            self.tells.tell_all(self);
            self.ended.borrow_mut().extend(self.effects.told(node));
        }

        fn effect(&self, owner: u32) -> (u32, Run) {
            let (node, run) = self.effects.start(owner);
            assert_eq!(self.effects.hold(node, node), None);
            (node, run)
        }

        /// Nothing runs, and only so much waits for a face.
        fn at_rest_but_for(&self, waiting: usize) {
            assert_eq!(self.tells.depth.get(), 0);
            assert!(!self.tells.reading.get());
            assert_eq!(self.tells.later.waiting.borrow().len(), waiting);
        }

        fn at_rest(&self) {
            self.at_rest_but_for(0);
            assert!(self.tells.pending.is_empty());
            assert!(self.tells.later.going.borrow().is_empty());
            assert!(self.tells.pending.going.borrow().is_empty());
        }
    }

    #[test]
    fn the_outermost_call_tells_each_property_once_and_then_the_signals() {
        let w = World::default();
        w.call(|| {
            w.own(1, 0, 10);
            w.call(|| w.tells.signal(1, "clicked", 0));
            w.own(2, 0, 5);
            w.own(1, 0, 11);
            assert_eq!(w.heard(), [""; 0]);
        });
        assert_eq!(w.heard(), ["1#0 is 11", "1 clicked", "2#0 is 5"]);
        w.at_rest();
    }

    #[test]
    fn a_property_set_again_keeps_its_place() {
        let w = World::default();
        w.call(|| {
            w.own(1, 0, 1);
            w.own(2, 0, 2);
            w.own(2, 1, 3);
            w.own(1, 0, 4);
            w.own(2, 0, 5);
        });
        assert_eq!(w.heard(), ["1#0 is 4", "2#0 is 5", "2#1 is 3"]);
        w.at_rest();
    }

    #[test]
    fn a_handler_that_calls_back_in_is_told_before_that_call_returns() {
        let w = World::default();
        *w.handler.borrow_mut() = Some(Box::new(|w: &World, id: u32| {
            w.own(id, 7, 1);
            w.say("the handler goes on".to_owned());
        }));
        w.call(|| {
            w.own(1, 0, 1);
            w.own(2, 0, 2);
        });
        assert_eq!(
            w.heard(),
            ["1#0 is 1", "1#7 is 1", "the handler goes on", "2#0 is 2"]
        );
        w.at_rest();
    }

    #[test]
    fn what_a_handler_changes_is_not_overtaken_by_what_it_was() {
        let w = World::default();
        *w.handler.borrow_mut() = Some(Box::new(|w: &World, _: u32| w.own(2, 0, 20)));
        w.call(|| {
            w.own(1, 0, 1);
            w.own(2, 0, 2);
            w.own(2, 1, 3);
        });
        assert_eq!(w.heard(), ["1#0 is 1", "2#0 is 20", "2#1 is 3"]);

        let (node, run) = w.effect(1);
        w.runs(&run, || w.set(1, "implicitWidth", 40));
        w.set(1, "implicitWidth", 50);
        w.tell(node);
        assert_eq!(w.heard(), ["1.implicitWidth = 50"]);
        w.at_rest();
    }

    #[test]
    fn an_object_a_handler_destroys_leaves_the_next_one_nothing() {
        let w = World::default();
        *w.handler.borrow_mut() = Some(Box::new(|w: &World, _: u32| {
            w.tells.forget(2);
            // The next object has its id.
            w.own(2, 0, 20);
        }));
        w.call(|| {
            w.own(1, 0, 1);
            w.own(2, 0, 2);
            w.own(2, 1, 3);
        });
        assert_eq!(w.heard(), ["1#0 is 1", "2#0 is 20"]);
        w.at_rest();
    }

    #[test]
    fn what_an_effect_does_waits_until_it_is_told() {
        let w = World::default();
        let (node, run) = w.effect(1);
        w.runs(&run, || {
            // Each of these is a call of its own, which is not the outermost.
            w.set(1, "implicitWidth", 40);
            w.own(1, 0, 1);
            w.set(1, "implicitWidth", 50);
            let repaint = w.tells.later(1, Later::Call("$repaint", None));
            assert_eq!(repaint, None);
            assert_eq!(w.heard(), [""; 0]);
        });
        assert_eq!(w.heard(), [""; 0], "the kernel still computes");
        w.tell(node);
        assert_eq!(
            w.heard(),
            [
                "1.implicitWidth = 40",
                "1.implicitWidth = 50",
                "1.$repaint()",
                "1#0 is 1"
            ]
        );
        w.set(1, "width", 3);
        assert_eq!(w.heard(), ["1.width = 3"], "and at once outside one");
        w.at_rest();
    }

    #[test]
    fn an_effect_made_in_a_call_is_told_as_the_call_ends() {
        let w = World::default();
        let (node, run) = w.effect(1);
        w.call(|| {
            w.runs(&run, || w.set(1, "implicitWidth", 40));
            w.tell(node);
            assert_eq!(w.heard(), [""; 0]);
        });
        assert_eq!(w.heard(), ["1.implicitWidth = 40"]);
        w.at_rest();
    }

    #[test]
    fn an_effect_in_another_waits_for_the_outer_one() {
        let w = World::default();
        let (outer, runs_outer) = w.effect(1);
        let (inner, runs_inner) = w.effect(2);
        w.runs(&runs_outer, || {
            w.runs(&runs_inner, || w.set(2, "implicitWidth", 2));
            w.tell(inner);
            // The inner one's end is not the outer one's.
            w.set(1, "implicitWidth", 1);
            w.own(1, 0, 1);
            assert_eq!(w.heard(), [""; 0]);
        });
        w.tell(outer);
        assert_eq!(
            w.heard(),
            ["2.implicitWidth = 2", "1.implicitWidth = 1", "1#0 is 1"]
        );
        w.at_rest();
    }

    #[test]
    fn an_effect_a_telling_runs_is_told_after_it() {
        let w = World::default();
        let (node, run) = w.effect(2);
        *w.handler.borrow_mut() = Some(Box::new(move |w: &World, _: u32| {
            w.runs(&run, || w.set(2, "implicitWidth", 2));
            w.tell(node);
        }));
        w.own(1, 0, 1);
        assert_eq!(w.heard(), ["1#0 is 1", "2.implicitWidth = 2"]);
        w.at_rest();
    }

    #[test]
    fn what_a_run_left_with_no_tell_is_told_with_the_next_call() {
        let w = World::default();
        let (_, run) = w.effect(1);
        w.runs(&run, || {
            w.set(1, "implicitWidth", 40);
            // Returns early, and the kernel never tells.
        });
        w.at_rest_but_for(1);
        w.own(2, 0, 1);
        assert_eq!(w.heard(), ["1.implicitWidth = 40", "2#0 is 1"]);
        w.at_rest();
    }

    #[test]
    fn a_run_that_panics_leaves_nothing_shut() {
        let w = World::default();
        let (node, run) = w.effect(1);
        let caught = catch_unwind(AssertUnwindSafe(|| {
            w.runs(&run, || {
                w.set(1, "implicitWidth", 40);
                panic!("in an effect");
            });
        }));
        assert!(caught.is_err());
        w.at_rest_but_for(1);
        let again = Cell::new(false);
        w.runs(&run, || again.set(true));
        assert!(again.get(), "it runs again");
        w.tell(node);
        assert_eq!(w.heard(), ["1.implicitWidth = 40"]);
        w.at_rest();
    }

    fn panics(f: impl FnOnce()) {
        assert!(catch_unwind(AssertUnwindSafe(f)).is_err());
    }

    #[test]
    fn what_a_handler_that_panics_left_is_told_next() {
        let w = World::default();
        *w.handler.borrow_mut() = Some(Box::new(|_: &World, _: u32| panic!("in a handler")));
        panics(|| {
            w.call(|| {
                w.own(1, 0, 1);
                w.own(2, 0, 2);
                w.own(2, 1, 3);
                w.tells.signal(2, "clicked", 0);
                w.own(3, 0, 3);
            });
        });
        assert_eq!(w.heard(), ["1#0 is 1"]);
        w.own(2, 1, 30);
        assert_eq!(
            w.heard(),
            ["2#0 is 2", "2#1 is 30", "2 clicked", "3#0 is 3"]
        );
        w.at_rest();
    }

    #[test]
    fn what_a_face_that_panics_left_is_done_next() {
        let w = World::default();
        let (node, run) = w.effect(1);
        w.runs(&run, || {
            w.set(1, "implicitWidth", 40);
            assert_eq!(w.tells.later(1, Later::Call("$panics", None)), None);
            w.set(1, "implicitHeight", 30);
            w.set(2, "implicitWidth", 20);
            w.own(1, 0, 1);
        });
        panics(|| w.tell(node));
        assert_eq!(w.heard(), ["1.implicitWidth = 40", "1.$panics()"]);
        w.at_rest_but_for(2);
        // Set by now, so what was left of it is not done after it.
        w.set(2, "implicitWidth", 21);
        assert_eq!(
            w.heard(),
            ["2.implicitWidth = 21", "1.implicitHeight = 30", "1#0 is 1"]
        );
        w.at_rest();
    }

    #[test]
    fn a_panic_in_a_flush_in_another_loses_neither_s_rest() {
        let w = World::default();
        *w.handler.borrow_mut() = Some(Box::new(|w: &World, _: u32| {
            *w.handler.borrow_mut() = Some(Box::new(|_: &World, _: u32| panic!("in a handler")));
            w.call(|| {
                w.own(3, 0, 3);
                w.own(4, 0, 4);
                w.own(2, 0, 20);
                w.tells.signal(2, "again", 0);
            });
        }));
        panics(|| {
            w.call(|| {
                w.own(1, 0, 1);
                w.own(2, 0, 2);
                w.own(2, 1, 5);
                w.tells.signal(2, "clicked", 0);
            });
        });
        assert_eq!(w.heard(), ["1#0 is 1", "3#0 is 3"]);
        w.tells.tell_all(&w);
        assert_eq!(
            w.heard(),
            ["2#1 is 5", "2#0 is 20", "2 clicked", "2 again", "4#0 is 4"]
        );
        w.at_rest();
    }

    #[test]
    fn a_stopped_effect_runs_no_more() {
        let w = World::default();
        let (node, run) = w.effect(1);
        assert_eq!(w.effects.stop(node), Some(node));
        w.runs(&run, || unreachable!("it was stopped"));
        assert_eq!(w.effects.stop(node), None, "once");
        assert_eq!(w.effects.told(node), None);
    }

    #[test]
    fn an_effect_that_stops_itself_is_told_and_then_ended() {
        let w = World::default();
        let (node, run) = w.effect(1);
        w.runs(&run, || {
            assert_eq!(w.effects.stop(node), None, "not under its own feet");
            w.set(1, "implicitWidth", 40);
        });
        assert!(w.ended.borrow().is_empty());
        w.runs(&run, || unreachable!("it was stopped"));
        w.tell(node);
        assert_eq!(w.heard(), ["1.implicitWidth = 40"]);
        assert_eq!(w.ended.take(), [node]);
        w.at_rest();
    }

    #[test]
    fn a_run_does_not_run_in_itself() {
        let w = World::default();
        let (_, run) = w.effect(1);
        let runs = Cell::new(0);
        w.runs(&run, || {
            runs.set(runs.get() + 1);
            w.runs(&run, || runs.set(runs.get() + 1));
        });
        assert_eq!(runs.get(), 1);
    }

    #[test]
    fn effects_end_with_their_object_and_what_it_had_to_tell_is_forgotten() {
        let w = World::default();
        let (first, runs_first) = w.effect(1);
        let (second, runs_second) = w.effect(1);
        let (others, runs_others) = w.effect(2);
        w.runs(&runs_first, || {
            w.set(1, "implicitWidth", 40);
            w.own(1, 0, 1);
            w.own(2, 0, 2);
            assert_eq!(w.effects.free(1), [first, second], "the running one too");
            w.tells.forget(1);
        });
        w.runs(&runs_first, || unreachable!("its object is gone"));
        w.runs(&runs_second, || unreachable!("its object is gone"));
        // The next object has its id, and hears nothing that was its own.
        w.tell(others);
        assert_eq!(w.heard(), ["2#0 is 2"]);
        let ran = Cell::new(false);
        w.runs(&runs_others, || ran.set(true));
        assert!(ran.get());
        w.at_rest();
    }

    #[test]
    fn an_effect_whose_first_run_ends_its_object_is_given_back() {
        let w = World::default();
        let (node, run) = w.effects.start(1);
        w.runs(&run, || assert_eq!(w.effects.free(1), [0; 0]));
        assert_eq!(w.effects.hold(node, node), Some(node));
        assert_eq!(w.effects.stop(node), None);
    }

    #[test]
    fn reads_are_followed_for_as_long_as_they_should_be() {
        let following = During::new();
        following.run(true, || {
            assert!(following.get());
            following.run(false, || {
                assert!(!following.get(), "untracked");
                // An effect made in an untracked part follows what it reads.
                following.run(true, || assert!(following.get()));
                assert!(!following.get());
            });
            assert!(following.get());
        });
        let caught = catch_unwind(AssertUnwindSafe(|| {
            following.run::<()>(true, || panic!("in a read"));
        }));
        assert!(caught.is_err());
        assert!(!following.get());
    }
}
