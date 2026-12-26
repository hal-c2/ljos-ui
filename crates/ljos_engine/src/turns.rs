//! A turn that runs long, and one that never ends (ARCHITECTURE.md §9).
//!
//! Everything a host runs on the UI thread runs in a turn
//! ([`Engine::turn`], [`Engine::begin_turn`]): a closure, an inbox
//! message, a QML handler, a frame of the scene. If that code blocks, the
//! window freezes. Two things say so:
//!
//! - **The budget.** The outermost turn is timed; one that ran past the
//!   budget ([`Engine::set_turn_budget`]) is a warning through
//!   [`Engine::warn`] when it ends, naming what ran. While journaled, a
//!   turn of host code (a closure, a message) is a [`JournalKind::Host`]
//!   entry, so `app_frames` can say where a wake's time went.
//! - **The watchdog.** A turn that never ends never warns when it ends.
//!   The UI thread writes what it is doing into a [`TurnMarker`]: the
//!   turn, when it started, what started it and the phase it is in. A
//!   thread of its own reads it and reports a turn past its threshold
//!   while the turn still runs; an inspector whose request was not
//!   answered reads it to say what the UI thread is stuck in.
//!
//! # What it costs
//!
//! With no budget, no marker and no journal, a turn pays a counter and a
//! flag. Otherwise the outermost turn reads the clock where it starts and
//! where it ends, and nested turns, handlers and bindings read none. A
//! phase is one relaxed store, made only while a marker is attached.
//!
//! The watchdog never polls (rule 6): on Linux, Android, macOS, iOS and
//! Windows the UI thread arms a one-shot kernel timer for an outermost turn
//! and disarms it when the turn ends. The watchdog blocks on those timers,
//! waking only for a firing timer or a marker being added or removed. Other
//! targets sleep until the deadline of the turn in progress and park while
//! no turn runs.
//!
//! [`JournalKind::Host`]: crate::JournalKind::Host

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell, RefCell};
use core::fmt;
use core::time::Duration;

use ljos_runtime::time::Instant;
use ljos_runtime::{Clock, Time};

use crate::atom::Atom;
use crate::engine::Engine;
use crate::ids::ObjectId;
use crate::journal::JournalRun;
use crate::rarely::Rarely;

#[cfg(feature = "std")]
mod marker;
#[cfg(not(feature = "std"))]
#[path = "turns/marker_absent.rs"]
mod marker;
mod record;
#[cfg(kernel_timer)]
mod timer;

pub use marker::TurnMarker;

use record::Recorder;
pub use record::{KEPT_TURNS, RecordedHandler, RecordedTurn, TurnRecord};

/// The budget of a debug build's shell ([`Engine::watch_turns_by_default`]).
pub const DEFAULT_TURN_BUDGET: Duration = Duration::from_millis(100);
/// How long a turn runs before the watchdog reports it, unless told
/// otherwise.
pub const DEFAULT_WATCHDOG_THRESHOLD: Duration = Duration::from_secs(1);
/// Sets the budget in milliseconds; `0` turns it off.
pub const BUDGET_VARIABLE: &str = "LJOS_TURN_BUDGET_MS";
/// Sets the watchdog's threshold in milliseconds; `0` turns it off.
pub const WATCHDOG_VARIABLE: &str = "LJOS_TURN_WATCHDOG_MS";
/// Sets, in milliseconds, how long one run of script may take before it is
/// interrupted; `0` leaves the default. For a machine far slower than the
/// ones the default is meant for (an emulated one), where a script that
/// finishes in time elsewhere would be stopped half way.
pub const JS_SLICE_VARIABLE: &str = "LJOS_JS_SLICE_MS";
/// How often a long turn may be warned of. A frame that is slow every time
/// would otherwise fill the log; the ones left out are counted.
const WARN_EVERY: Duration = Duration::from_secs(1);

/// What started a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnCause {
    /// A closure the host runs ([`Engine::turn`]), or code of the object
    /// the turn is for.
    Host,
    /// A message from another thread. `kind` is what the mailbox's
    /// [`UiInbox::observe_as`](ljos_runtime::UiInbox::observe_as) names
    /// it, if it names kinds.
    Message {
        mailbox: &'static str,
        kind: Option<&'static str>,
    },
    /// A frame of the scene.
    Frame,
}

/// What the UI thread is doing in a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Phase {
    /// No turn runs.
    Idle,
    /// Host code: a closure, the handling of a message.
    Host,
    /// A QML signal handler.
    Handler,
    /// A binding.
    Binding,
    /// Passing `visible` and `enabled` down the item tree.
    Inherit,
    /// The scene's other work in a frame: timers, animations, deletes.
    Frame,
    /// Layouts and positioners laying their items out.
    Polish,
    /// Objects being made.
    Create,
    /// Items being moved and sized.
    Layout,
    /// What is drawn being put together.
    Render,
}

impl Phase {
    const ALL: [Phase; 10] = [
        Phase::Idle,
        Phase::Host,
        Phase::Handler,
        Phase::Binding,
        Phase::Inherit,
        Phase::Frame,
        Phase::Polish,
        Phase::Create,
        Phase::Layout,
        Phase::Render,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Host => "host code",
            Phase::Handler => "handler",
            Phase::Binding => "binding",
            Phase::Inherit => "inherit/visibility",
            Phase::Frame => "frame",
            Phase::Polish => "polish",
            Phase::Create => "create",
            Phase::Layout => "layout",
            Phase::Render => "render",
        }
    }

    /// What a marker stored; markers need the standard library.
    #[cfg(feature = "std")]
    fn from_u8(n: u8) -> Phase {
        Phase::ALL.get(n as usize).copied().unwrap_or(Phase::Idle)
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Where an object is declared, kept as the engine has it: an atom is
/// shared, so taking it costs no allocation.
#[derive(Clone, Debug, Default)]
struct Place {
    url: Atom,
    line: u32,
    column: u32,
}

/// What ran in a turn, in parts: written as a turn starts and put into
/// words only when someone asks.
#[derive(Clone, Debug, Default)]
struct Cause {
    message: Option<(&'static str, Option<&'static str>)>,
    frame: bool,
    origin: Option<ObjectId>,
    /// What `origin` is called: its type as the turn starts, the whole
    /// label ([`Engine::label_of`]) in a warning. The watchdog cannot ask
    /// the engine, so a marker keeps the type.
    label: Option<Atom>,
    place: Option<Place>,
    /// The signal whose QML handler ran first, as `clicked` for
    /// `onClicked`.
    handler: Option<Atom>,
}

impl Cause {
    fn of(cause: TurnCause, origin: Option<ObjectId>) -> Cause {
        Cause {
            message: match cause {
                TurnCause::Message { mailbox, kind } => Some((mailbox, kind)),
                _ => None,
            },
            frame: cause == TurnCause::Frame,
            origin,
            ..Cause::default()
        }
    }

    fn is_host(&self) -> bool {
        !self.frame && self.origin.is_none()
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((mailbox, kind)) = self.message {
            match kind {
                Some(kind) => write!(f, "message `{kind}` of mailbox `{mailbox}`")?,
                None => write!(f, "a message of mailbox `{mailbox}`")?,
            }
        } else if self.frame {
            f.write_str("a frame of the scene")?;
        } else if self.origin.is_none() && self.handler.is_none() {
            f.write_str("host code run with `Engine::turn`")?;
        }
        let mut said = self.message.is_some() || self.frame || self.origin.is_none();
        if let Some(handler) = &self.handler {
            if said {
                f.write_str(", in ")?;
            }
            write!(f, "handler {}", crate::qtqml::handler_name(handler))?;
            said = true;
        }
        if self.origin.is_some() {
            f.write_str(if said { " of " } else { "code of " })?;
            match (&self.label, self.origin) {
                (Some(label), _) => write!(f, "{label}")?,
                (None, Some(o)) => write!(f, "object {o:?}")?,
                (None, None) => {}
            }
            if let Some(p) = &self.place {
                write!(f, " declared at {}:{}:{}", p.url, p.line, p.column)?;
            }
        }
        Ok(())
    }
}

/// The turn the UI thread is in, as another thread sees it
/// ([`TurnMarker::in_progress`]).
#[derive(Clone, Debug)]
pub struct TurnInProgress {
    /// Counts the engine's turns from 1.
    pub turn: u64,
    /// How long it has run.
    pub running: Duration,
    pub phase: Phase,
    /// What started it, in words: `message `Slow` of mailbox `application``.
    pub started_by: String,
}

impl fmt::Display for TurnInProgress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "turn {} has run for {} ms, started by {}, and is in phase {}",
            self.turn,
            self.running.as_millis(),
            self.started_by,
            self.phase
        )
    }
}

/// The phase in progress until dropped; the one before comes back then.
#[must_use = "the phase ends when the guard is dropped"]
#[derive(Debug)]
pub struct PhaseGuard<'a> {
    marker: Option<&'a TurnMarker>,
    prev: u8,
    /// The engine recording the handler this guard is for.
    recorded: Option<&'a Engine>,
}

impl Drop for PhaseGuard<'_> {
    fn drop(&mut self) {
        if let Some(m) = self.marker {
            m.restore_phase(self.prev);
        }
        if let Some(e) = self.recorded {
            e.end_recorded_handler();
        }
    }
}

/// A turn in progress until dropped ([`Engine::begin_turn`]).
#[must_use = "the turn ends when the guard is dropped"]
pub struct TurnGuard<'a> {
    engine: &'a Engine,
    /// Only the outermost turn is timed.
    outer: bool,
    _journaled: Option<JournalRun<'a>>,
}

impl fmt::Debug for TurnGuard<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TurnGuard")
            .field("outer", &self.outer)
            .finish_non_exhaustive()
    }
}

impl Drop for TurnGuard<'_> {
    fn drop(&mut self) {
        let t = &self.engine.inner.turns;
        // Within the turn: it may run a script, which is no turn of its own.
        #[cfg(feature = "js")]
        if self.outer {
            self.engine.settle_let_go();
        }
        t.depth.set(t.depth.get() - 1);
        if self.outer {
            self.engine.end_turn();
            self.engine.timers_turn_ended();
        }
    }
}

/// What turns are timed on when it is not the machine's clock
/// ([`Engine::set_turn_clock`]).
#[derive(Default)]
struct GivenClock {
    clock: RefCell<Option<Rc<dyn Clock>>>,
    /// The clock that the turn in progress began on, and when: it ends on
    /// the same one, whatever is set while it runs.
    began: RefCell<Option<(Rc<dyn Clock>, Time)>>,
}

#[derive(Default)]
pub(crate) struct TurnState {
    depth: Cell<u32>,
    pub(crate) at_end: RefCell<Vec<ObjectId>>,
    /// The objects of the scripts that a script let go of in this turn
    /// ([`Engine::leave_to_scripts`]): whether they go is asked at its end.
    #[cfg(feature = "js")]
    pub(crate) let_go: RefCell<Vec<ObjectId>>,
    budget: Cell<Option<Duration>>,
    /// When the outermost turn began; `None` when it is not timed.
    started: Cell<Option<Instant>>,
    /// Made by a test that times turns on a clock of its own.
    given: Rarely<GivenClock>,
    /// The marker's number of the turn in progress.
    turn: Cell<u64>,
    /// What the turn in progress ran, for its warning.
    cause: RefCell<Cause>,
    marker: OnceCell<TurnMarker>,
    last_warned: Cell<Option<Instant>>,
    /// Warnings not given since the last one.
    unwarned: Cell<u32>,
    /// What turns did, while [`Engine::record_turns`] has it recorded.
    record: RefCell<Option<Recorder>>,
}

impl Drop for TurnState {
    fn drop(&mut self) {
        if let Some(m) = self.marker.get() {
            m.close();
        }
    }
}

/// A duration given in milliseconds by `variable`: `Some(None)` for 0,
/// `None` when it is not set or not a number.
pub(crate) fn from_env(variable: &str) -> Option<Option<Duration>> {
    let ms: u64 = crate::env::var(variable)?.trim().parse().ok()?;
    Some((ms > 0).then(|| Duration::from_millis(ms)))
}

/// The watchdog's threshold for a host that has it on unless told
/// otherwise when `on`: [`WATCHDOG_VARIABLE`] when it is set (0 turns the
/// watchdog off), else [`DEFAULT_WATCHDOG_THRESHOLD`] when `on`.
pub fn watchdog_threshold(on: bool) -> Option<Duration> {
    from_env(WATCHDOG_VARIABLE).unwrap_or(on.then_some(DEFAULT_WATCHDOG_THRESHOLD))
}

impl Engine {
    /// Warns of a turn that ran longer than `budget` when it ends, naming
    /// what it ran. `None`, the default, times nothing.
    pub fn set_turn_budget(&self, budget: Option<Duration>) {
        self.inner.turns.budget.set(budget);
    }

    pub fn turn_budget(&self) -> Option<Duration> {
        self.inner.turns.budget.get()
    }

    /// Times turns on `clock` instead of the machine's, from the next one
    /// on; `None`, the default, is the machine's. For a test of what is said
    /// of a turn's time, the budget's warning and [`TurnRecord`]'s times:
    /// on a clock it moves, a turn takes as long as the test says on every
    /// machine. The watchdog and the journal stay on the machine's clock,
    /// and timers have their own ([`Engine::set_clock`]).
    pub fn set_turn_clock(&self, clock: Option<Rc<dyn Clock>>) {
        *self.inner.turns.given.made().clock.borrow_mut() = clock;
    }

    /// What a host's shell turns on: in a debug build a budget of
    /// [`DEFAULT_TURN_BUDGET`] and the watchdog at
    /// [`DEFAULT_WATCHDOG_THRESHOLD`]; in a release build neither. Either
    /// is set by its variable ([`BUDGET_VARIABLE`], [`WATCHDOG_VARIABLE`])
    /// when that is set, in either build.
    pub fn watch_turns_by_default(&self) {
        let debug = cfg!(debug_assertions);
        let budget = from_env(BUDGET_VARIABLE).unwrap_or(debug.then_some(DEFAULT_TURN_BUDGET));
        self.set_turn_budget(budget);
        #[cfg(feature = "std")]
        if let Some(threshold) = watchdog_threshold(debug) {
            self.watch_turns(threshold);
        }
    }

    /// The marker the UI thread writes what it does into, made on the
    /// first call. Writing it costs a little in every turn from then on,
    /// so only what reads it (an inspector, the watchdog) asks for it.
    /// Only with the standard library, since what reads it is a thread.
    #[cfg(feature = "std")]
    pub fn turn_marker(&self) -> TurnMarker {
        self.inner.turns.marker.get_or_init(TurnMarker::new).clone()
    }

    /// Has the watchdog report a turn that runs past `threshold`, while it
    /// still runs, on standard error unless the marker has a reporter
    /// ([`TurnMarker::set_reporter`]). Its report is reported again each
    /// time the turn's time doubles.
    #[cfg(feature = "std")]
    pub fn watch_turns(&self, threshold: Duration) -> TurnMarker {
        let marker = self.turn_marker();
        if marker.threshold().is_none() {
            marker.set_threshold(Some(threshold));
        }
        marker
    }

    /// Whether a turn is in progress.
    pub fn in_turn(&self) -> bool {
        self.inner.turns.depth.get() > 0
    }

    /// Starts a turn, which ends when the guard is dropped. For what a host
    /// runs that is not a closure ([`Engine::turn`] is), such as a frame.
    /// Unlike [`Engine::turn`] it catches no panic.
    pub fn begin_turn(&self, cause: TurnCause, origin: Option<ObjectId>) -> TurnGuard<'_> {
        let t = &self.inner.turns;
        let depth = t.depth.get();
        t.depth.set(depth + 1);
        if depth == 0 {
            self.timers_turn_began();
        }
        if depth > 0 {
            return TurnGuard {
                engine: self,
                outer: false,
                _journaled: None,
            };
        }
        let marker = t.marker.get();
        let journaled = self.is_journaled();
        let recording = self.begin_recorded_turn();
        if t.budget.get().is_none() && marker.is_none() && !journaled && !recording {
            return TurnGuard {
                engine: self,
                outer: true,
                _journaled: None,
            };
        }
        let at = Instant::now();
        t.started.set(Some(at));
        if let Some(given) = t.given.get() {
            let clock = given.clock.borrow().clone();
            *given.began.borrow_mut() = clock.map(|clock| {
                let began = clock.now();
                (clock, began)
            });
        }
        let mut c = Cause::of(cause, origin);
        if let Some(m) = marker {
            // Named now: the watchdog cannot ask the engine, and the
            // object may be gone by the time anyone reads it. Atoms are
            // shared, so this allocates nothing.
            if let Some(o) = origin {
                (c.label, c.place) = self.type_and_place(o);
            }
            let phase = match cause {
                TurnCause::Frame => Phase::Frame,
                _ if origin.is_some() => Phase::Handler,
                _ => Phase::Host,
            };
            t.turn.set(m.begin(at, phase, c.clone()));
        }
        let journal = (journaled && c.is_host()).then(|| self.journal_host(&c));
        *t.cause.borrow_mut() = c;
        TurnGuard {
            engine: self,
            outer: true,
            _journaled: journal.flatten(),
        }
    }

    fn end_turn(&self) {
        let t = &self.inner.turns;
        let at_end = core::mem::take(&mut *t.at_end.borrow_mut());
        for obj in at_end {
            self.destroy(obj);
        }
        let Some(started) = t.started.take() else {
            return;
        };
        let took = match t.given.get().and_then(|given| given.began.take()) {
            Some((clock, began)) => clock.now().saturating_since(began),
            None => started.elapsed(),
        };
        // This turn's state is taken before it is named, which can start
        // another turn that sets its own.
        let mut c = t.cause.take();
        let reported = match t.marker.get() {
            Some(m) => {
                m.end();
                m.reported(t.turn.get())
            }
            None => false,
        };
        if self.recording_turn() {
            self.end_recorded_turn(took, &c);
        }
        let over = t.budget.get().is_some_and(|b| took > b);
        if !(over || reported) {
            return;
        }
        let now = Instant::now();
        if !reported
            && t.last_warned
                .get()
                .is_some_and(|w| now.duration_since(w) < WARN_EVERY)
        {
            t.unwarned.set(t.unwarned.get() + 1);
            return;
        }
        t.last_warned.set(Some(now));
        if let Some(o) = c.origin {
            let (ty, place) = self.type_and_place(o);
            // The whole label now, which a turn could not afford to make.
            c.label = self.label_of(o).map(|l| Atom::new(&l)).or(ty).or(c.label);
            c.place = place.or(c.place);
        }
        let mut text = match (t.budget.get(), over) {
            (Some(b), true) => format!(
                "a turn of the UI thread took {} ms, longer than its budget of {} ms: {c}",
                took.as_millis(),
                b.as_millis()
            ),
            _ => format!("a turn of the UI thread took {} ms: {c}", took.as_millis()),
        };
        if reported {
            text.push_str("; the watchdog reported it while it ran");
        }
        let unwarned = t.unwarned.replace(0);
        if unwarned > 0 {
            text.push_str(&format!(
                " ({unwarned} more turns over the budget in the second before)"
            ));
        }
        self.warn(text);
    }

    /// The QML handler `name` of the object whose code runs starts. The
    /// first one in a turn, and its object, name the turn.
    pub(crate) fn turn_handler(
        &self,
        name: &Atom,
        obj: ObjectId,
        at: impl FnOnce() -> Option<String>,
    ) -> PhaseGuard<'_> {
        let t = &self.inner.turns;
        let recorded = self.begin_recorded_handler(name, obj, at);
        if t.started.get().is_some() {
            let mut c = t.cause.borrow_mut();
            if c.handler.is_none() {
                c.handler = Some(name.clone());
                if c.origin.is_none() {
                    c.origin = Some(obj);
                    (c.label, c.place) = self.type_and_place(obj);
                }
                if let Some(m) = t.marker.get() {
                    m.handler(&c);
                }
            }
        }
        let mut guard = self.enter_phase(Phase::Handler);
        guard.recorded = recorded.then_some(self);
        guard
    }

    /// The UI thread is in `phase` until the guard is dropped. Nothing
    /// while no marker is attached.
    pub fn enter_phase(&self, phase: Phase) -> PhaseGuard<'_> {
        let marker = self.inner.turns.marker.get();
        let prev = match marker {
            Some(m) => m.swap_phase(phase),
            None => 0,
        };
        PhaseGuard {
            marker,
            prev,
            recorded: None,
        }
    }

    /// `obj`'s type and where it is declared, as the engine keeps them.
    fn type_and_place(&self, obj: ObjectId) -> (Option<Atom>, Option<Place>) {
        let Ok(store) = self.inner.store.try_borrow() else {
            return (None, None);
        };
        let Some(o) = store.objects.get(obj) else {
            return (None, None);
        };
        let place = o.location().map(|l| Place {
            url: l.url,
            line: l.line,
            column: l.column,
        });
        (Some(o.meta.name.clone()), place)
    }

    fn journal_host(&self, c: &Cause) -> Option<JournalRun<'_>> {
        let (ty, name) = match c.message {
            Some((mailbox, kind)) => (mailbox, kind.unwrap_or("message")),
            None => ("host", "turn"),
        };
        self.journal_host_run(ty, name)
    }
}
