//! Two slots for updates and a trial (ARCHITECTURE §12.2): the update a
//! program runs, the one before it, and a new one that runs on trial
//! until it has shown it starts well.
//!
//! The slots are a directory of the program's choosing with `a.pack`,
//! `b.pack` and a state file, `state`: a line `ljos-slots 1`, then a line
//! for each of `active`, `previous` and `trial` (`a`, `b` or `none`; an
//! active `none` is the pack the program was built with) and `trying`
//! (`0` or `1`). Every file is written whole to a file beside it, synced
//! and renamed over it, so a program that dies while it writes leaves the
//! old one or the new one, never part of either. An update is stored as
//! it was received, signed or not, and checked at every start
//! ([`check`](super::check)).
//!
//! A trial is marked as trying before it runs. A start that finds it
//! still trying knows the program ran it and ended without promoting it,
//! by a crash or by never showing it was healthy, and rolls it back.
//! [`Trial`] promotes it once the program has run it a quiet while with
//! no supervisor down and no fault that reached the application, and,
//! when the program asks, once it says the update is healthy.

use std::cell::RefCell;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use crate::{Engine, LogLevel};

/// How long a program runs an update on trial before it is promoted.
pub const TRIAL_QUIET: Duration = Duration::from_secs(30);

/// The variable that sets [`TRIAL_QUIET`] otherwise, in milliseconds, for
/// tests and for whoever runs the program: it wins over what the program
/// asked for.
pub const TRIAL_MS_VAR: &str = "LJOS_UPDATE_TRIAL_MS";

/// The first line of the state file, which names its layout.
const HEADER: &str = "ljos-slots 1";

/// The state file's name.
const STATE: &str = "state";

/// One of the two slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    A,
    B,
}

impl Slot {
    /// The file the slot's update is stored in.
    pub fn file_name(self) -> &'static str {
        match self {
            Slot::A => "a.pack",
            Slot::B => "b.pack",
        }
    }

    fn other(self) -> Self {
        match self {
            Slot::A => Slot::B,
            Slot::B => Slot::A,
        }
    }

    fn word(slot: Option<Self>) -> &'static str {
        match slot {
            Some(Slot::A) => "a",
            Some(Slot::B) => "b",
            None => "none",
        }
    }

    fn parse(word: &str) -> Option<Option<Self>> {
        match word {
            "a" => Some(Some(Slot::A)),
            "b" => Some(Some(Slot::B)),
            "none" => Some(None),
            _ => None,
        }
    }
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Slot::word(Some(*self)))
    }
}

/// What the slots hold, as their state file says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The slot the program runs, or none for the pack it was built with.
    pub active: Option<Slot>,
    /// The slot it ran before, which a roll back returns to; none, when
    /// something is active, for the pack it was built with.
    pub previous: Option<Slot>,
    /// The slot of an update on trial.
    pub trial: Option<Slot>,
    /// The trial was started and has not been promoted.
    pub trying: bool,
}

impl State {
    fn to_text(self) -> String {
        format!(
            "{HEADER}\nactive {}\nprevious {}\ntrial {}\ntrying {}\n",
            Slot::word(self.active),
            Slot::word(self.previous),
            Slot::word(self.trial),
            u8::from(self.trying)
        )
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut state = State::default();
        let mut seen = [false; 4];
        for line in lines {
            let (key, value) = line.split_once(' ')?;
            let at = match key {
                "active" => {
                    state.active = Slot::parse(value)?;
                    0
                }
                "previous" => {
                    state.previous = Slot::parse(value)?;
                    1
                }
                "trial" => {
                    state.trial = Slot::parse(value)?;
                    2
                }
                "trying" => {
                    state.trying = match value {
                        "0" => false,
                        "1" => true,
                        _ => return None,
                    };
                    3
                }
                _ => return None,
            };
            if std::mem::replace(&mut seen[at], true) {
                return None;
            }
        }
        // Two names for one slot would run one update as another.
        let clash = |a: Option<Slot>, b: Option<Slot>| a.is_some() && a == b;
        let sound = seen.iter().all(|&seen| seen)
            && !clash(state.active, state.previous)
            && !clash(state.active, state.trial)
            && !clash(state.previous, state.trial)
            && (state.trial.is_some() || !state.trying);
        sound.then_some(state)
    }
}

/// What a start runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pack {
    /// The pack the program was built with.
    BuiltIn,
    /// The update the program runs.
    Active { slot: Slot, bytes: Vec<u8> },
    /// An update on trial, now marked as trying.
    Trial { slot: Slot, bytes: Vec<u8> },
}

/// What [`Slots::start`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub pack: Pack,
    /// The slot of a trial this start rolled back: the program ran it and
    /// ended without promoting it.
    pub rolled_back: Option<Slot>,
}

/// What [`Slots::roll_back`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RolledBack {
    /// The update on trial was dropped; the active one stays.
    Trial(Slot),
    /// The active update was dropped for the one before it.
    ToPrevious { dropped: Slot, now: Slot },
    /// The active update was dropped for the pack the program was built
    /// with.
    ToBuiltIn(Slot),
    /// The program already runs the pack it was built with.
    Nothing,
}

impl fmt::Display for RolledBack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RolledBack::Trial(slot) => write!(f, "the update on trial in slot {slot} was dropped"),
            RolledBack::ToPrevious { dropped, now } => write!(
                f,
                "the update in slot {dropped} was dropped for the one before it, in slot {now}"
            ),
            RolledBack::ToBuiltIn(slot) => write!(
                f,
                "the update in slot {slot} was dropped for the pack the program was built with"
            ),
            RolledBack::Nothing => f.write_str("the program runs the pack it was built with"),
        }
    }
}

/// A program's two slots for updates and its trial, in a directory.
#[derive(Debug)]
pub struct Slots {
    dir: PathBuf,
    state: State,
}

impl Slots {
    /// The slots in `dir`, made when there are none. A state file that is
    /// not one this version wrote is an error, so that no update runs as
    /// another.
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        let state = match fs::read_to_string(dir.join(STATE)) {
            Ok(text) => State::parse(&text).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{} is not a state file of update slots (`{HEADER}`)",
                        dir.join(STATE).display()
                    ),
                )
            })?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => State::default(),
            Err(e) => return Err(e),
        };
        Ok(Self { dir, state })
    }

    /// What the slots hold.
    pub fn state(&self) -> State {
        self.state
    }

    /// The directory the slots are in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where `slot`'s update is stored.
    pub fn path(&self, slot: Slot) -> PathBuf {
        self.dir.join(slot.file_name())
    }

    /// Stores `bytes`, an update as it was received, in the slot the
    /// program does not run, to run on trial at the next start. It
    /// replaces a trial not yet started, and the update before the active
    /// one when that was in the slot.
    pub fn stage(&mut self, bytes: &[u8]) -> io::Result<Slot> {
        let slot = self.state.active.map_or(Slot::A, Slot::other);
        let mut next = self.state;
        // Not tried while it is written: a start between the two writes
        // finds no trial, or the old one, never this one half written.
        next.trial = None;
        next.trying = false;
        if next.previous == Some(slot) {
            next.previous = None;
        }
        self.save(next)?;
        write_whole(&self.dir, slot.file_name(), bytes)?;
        next.trial = Some(slot);
        self.save(next)?;
        Ok(slot)
    }

    /// What this start runs. A trial still trying is rolled back first:
    /// the program ran it and ended without promoting it. A trial not yet
    /// started is marked as trying, and that is written, before it is
    /// handed back to run.
    pub fn start(&mut self) -> io::Result<Start> {
        let mut rolled_back = None;
        if let Some(slot) = self.state.trial {
            if self.state.trying {
                let mut next = self.state;
                next.trial = None;
                next.trying = false;
                self.save(next)?;
                rolled_back = Some(slot);
            } else {
                let mut next = self.state;
                next.trying = true;
                self.save(next)?;
                let bytes = fs::read(self.path(slot))?;
                return Ok(Start {
                    pack: Pack::Trial { slot, bytes },
                    rolled_back,
                });
            }
        }
        let pack = match self.state.active {
            Some(slot) => Pack::Active {
                slot,
                bytes: fs::read(self.path(slot))?,
            },
            None => Pack::BuiltIn,
        };
        Ok(Start { pack, rolled_back })
    }

    /// Keeps the update on trial: it becomes the active one, and the
    /// active one the one before it. False when there is no trial.
    pub fn promote(&mut self) -> io::Result<bool> {
        let Some(slot) = self.state.trial else {
            return Ok(false);
        };
        self.save(State {
            active: Some(slot),
            previous: self.state.active,
            trial: None,
            trying: false,
        })?;
        Ok(true)
    }

    /// Rolls back, as the program or its server asks: drops the update on
    /// trial when there is one, else the active one for the one before
    /// it, else for the pack the program was built with.
    pub fn roll_back(&mut self) -> io::Result<RolledBack> {
        let state = self.state;
        let (next, done) = match (state.trial, state.active) {
            (Some(trial), _) => (
                State {
                    trial: None,
                    trying: false,
                    ..state
                },
                RolledBack::Trial(trial),
            ),
            (None, Some(active)) => (
                State {
                    active: state.previous,
                    previous: None,
                    ..state
                },
                match state.previous {
                    Some(now) => RolledBack::ToPrevious {
                        dropped: active,
                        now,
                    },
                    None => RolledBack::ToBuiltIn(active),
                },
            ),
            (None, None) => return Ok(RolledBack::Nothing),
        };
        self.save(next)?;
        Ok(done)
    }

    fn save(&mut self, state: State) -> io::Result<()> {
        write_whole(&self.dir, STATE, state.to_text().as_bytes())?;
        self.state = state;
        Ok(())
    }
}

/// Writes `name` in `dir` whole: to a file beside it, synced, renamed over
/// it, and the directory synced so the rename itself survives a crash.
fn write_whole(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let temporary = dir.join(format!("{name}.new"));
    let mut file = fs::File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, dir.join(name))?;
    sync_dir(dir)
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> io::Result<()> {
    fs::File::open(dir)?.sync_all()
}

// Windows renames durably with the file's own sync, and cannot open a
// directory as a file to sync it.
#[cfg(not(unix))]
fn sync_dir(_: &Path) -> io::Result<()> {
    Ok(())
}

/// A program's update on trial, as it runs (ARCHITECTURE §12.2): promoted
/// once the program has run it [`quiet`](Self::begin) long with no
/// supervisor down and no fault that reached the application
/// ([`Engine::application_fault`]), and, when it is held, once the program
/// also says it is healthy ([`healthy`](Self::healthy)); rolled back at
/// once when either is so then. One not promoted when the program ends is
/// rolled back at its next start. Nothing polls: the quiet's end is a
/// timer of the engine's.
#[derive(Debug, Default)]
pub struct Trial {
    on: RefCell<Option<OnTrial>>,
}

#[derive(Debug)]
struct OnTrial {
    dir: PathBuf,
    slot: Slot,
    held: bool,
    said_healthy: bool,
    quiet_over: bool,
}

impl Trial {
    /// The engine's trial.
    pub fn of(engine: &Engine) -> Rc<Self> {
        engine.extension::<Self>()
    }

    /// Starts the trial of `slot` of the slots in `dir`, which the engine
    /// runs: its quiet ends `quiet` from now. A `held` trial waits, after
    /// that, for the program to say it is healthy.
    pub fn begin(engine: &Engine, dir: PathBuf, slot: Slot, quiet: Duration, held: bool) {
        let trial = Self::of(engine);
        *trial.on.borrow_mut() = Some(OnTrial {
            dir,
            slot,
            held,
            said_healthy: false,
            quiet_over: false,
        });
        let at = engine.now() + quiet;
        engine.call_at(at, |engine| {
            let trial = Trial::of(engine);
            if let Some(on) = trial.on.borrow_mut().as_mut() {
                on.quiet_over = true;
            }
            trial.decide(engine);
        });
    }

    /// Whether an update is on trial and not yet promoted or rolled back.
    pub fn is_on(&self) -> bool {
        self.on.borrow().is_some()
    }

    /// The program says the update on trial is healthy (its server
    /// answered, say): a held trial is promoted once its quiet is over too.
    pub fn healthy(&self, engine: &Engine) {
        if let Some(on) = self.on.borrow_mut().as_mut() {
            on.said_healthy = true;
        }
        self.decide(engine);
    }

    /// The program rolls the update on trial back as it runs; it runs on
    /// until it ends, and its next start runs the update before it.
    pub fn roll_back(&self, engine: &Engine, why: &str) {
        if let Some(on) = self.on.borrow_mut().take() {
            Self::roll(engine, &on, why);
        }
    }

    fn decide(&self, engine: &Engine) {
        let ready = self
            .on
            .borrow()
            .as_ref()
            .is_some_and(|on| on.quiet_over && (!on.held || on.said_healthy));
        if !ready {
            return;
        }
        let Some(on) = self.on.borrow_mut().take() else {
            return;
        };
        let down: Vec<String> = engine
            .supervisors()
            .into_iter()
            .filter(|sup| sup.down)
            .map(|sup| sup.name)
            .collect();
        if !down.is_empty() {
            Self::roll(
                engine,
                &on,
                &format!("the supervisor {} gave up", down.join(", ")),
            );
            return;
        }
        // A boundary that gave up with none around it handed its fault to
        // the application, and one that shows no fault of its own is not
        // counted down: the fault no boundary took says so for both.
        if let Some(fault) = engine.application_fault() {
            Self::roll(
                engine,
                &on,
                &format!("a fault no supervisor took: {}", fault.fault),
            );
            return;
        }
        let path = on.dir.join(on.slot.file_name());
        match Slots::open(&on.dir).and_then(|mut slots| slots.promote()) {
            Ok(_) => engine.log(
                LogLevel::Info,
                "qml",
                format!(
                    "the update {} was promoted after a healthy start",
                    path.display()
                ),
            ),
            Err(e) => engine.log(
                LogLevel::Critical,
                "qml",
                format!(
                    "the update {} could not be promoted: {e}; it is rolled back at the next start",
                    path.display()
                ),
            ),
        }
    }

    fn roll(engine: &Engine, on: &OnTrial, why: &str) {
        let path = on.dir.join(on.slot.file_name());
        let message = match Slots::open(&on.dir).and_then(|mut slots| slots.roll_back()) {
            Ok(_) => format!(
                "the update {} on trial was rolled back: {why}; the next start runs the one before it",
                path.display()
            ),
            Err(e) => format!(
                "the update {} on trial could not be rolled back ({why}): {e}; the next start rolls it back",
                path.display()
            ),
        };
        engine.log(LogLevel::Critical, "qml", message);
    }
}

/// How long a trial's quiet lasts: [`TRIAL_MS_VAR`] when it is set to a
/// number, else `asked`.
pub fn trial_quiet(asked: Duration) -> Duration {
    std::env::var(TRIAL_MS_VAR)
        .ok()
        .and_then(|ms| ms.trim().parse().ok())
        .map_or(asked, Duration::from_millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots() -> (tempfile_free::Dir, Slots) {
        let dir = tempfile_free::Dir::new();
        let slots = Slots::open(dir.path()).unwrap();
        (dir, slots)
    }

    /// A directory under the target's temporary directory, removed after:
    /// the engine has no tempfile among its dependencies.
    mod tempfile_free {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicUsize, Ordering};

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "ljos-slots-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                let _ = std::fs::remove_dir_all(&path);
                Self(path)
            }

            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    fn reopen(slots: &Slots) -> Slots {
        Slots::open(slots.dir()).unwrap()
    }

    #[test]
    fn new_slots_run_the_built_in_pack() {
        let (_dir, mut slots) = slots();
        assert_eq!(slots.state(), State::default());
        let start = slots.start().unwrap();
        assert_eq!(start.pack, Pack::BuiltIn);
        assert_eq!(start.rolled_back, None);
    }

    #[test]
    fn a_staged_update_is_marked_trying_before_it_runs() {
        let (_dir, mut slots) = slots();
        assert_eq!(slots.stage(b"second").unwrap(), Slot::A);
        let start = slots.start().unwrap();
        assert_eq!(
            start.pack,
            Pack::Trial {
                slot: Slot::A,
                bytes: b"second".to_vec()
            }
        );
        // On disk, as a crash right now would leave it.
        assert!(reopen(&slots).state().trying);
    }

    #[test]
    fn a_trial_still_trying_at_a_start_is_rolled_back() {
        let (_dir, mut slots) = slots();
        slots.stage(b"second").unwrap();
        slots.start().unwrap();
        let mut slots = reopen(&slots);
        let start = slots.start().unwrap();
        assert_eq!(start.pack, Pack::BuiltIn);
        assert_eq!(start.rolled_back, Some(Slot::A));
        assert_eq!(reopen(&slots).state(), State::default());
    }

    #[test]
    fn a_promoted_trial_runs_at_every_start_and_keeps_the_one_before() {
        let (_dir, mut slots) = slots();
        slots.stage(b"second").unwrap();
        slots.start().unwrap();
        assert!(slots.promote().unwrap());
        slots.stage(b"third").unwrap();
        slots.start().unwrap();
        assert!(slots.promote().unwrap());
        let mut slots = reopen(&slots);
        assert_eq!(
            slots.state(),
            State {
                active: Some(Slot::B),
                previous: Some(Slot::A),
                trial: None,
                trying: false
            }
        );
        let start = slots.start().unwrap();
        assert_eq!(
            start.pack,
            Pack::Active {
                slot: Slot::B,
                bytes: b"third".to_vec()
            }
        );
    }

    #[test]
    fn a_forced_roll_back_drops_the_trial_then_the_active_then_reaches_the_built_in() {
        let (_dir, mut slots) = slots();
        slots.stage(b"second").unwrap();
        slots.start().unwrap();
        slots.promote().unwrap();
        slots.stage(b"third").unwrap();
        slots.start().unwrap();
        slots.promote().unwrap();
        slots.stage(b"fourth").unwrap();
        // The stage took the slot of the update before the active one.
        assert_eq!(slots.state().previous, None);
        assert_eq!(slots.roll_back().unwrap(), RolledBack::Trial(Slot::A));
        assert_eq!(slots.roll_back().unwrap(), RolledBack::ToBuiltIn(Slot::B));
        assert_eq!(slots.roll_back().unwrap(), RolledBack::Nothing);
        assert_eq!(slots.start().unwrap().pack, Pack::BuiltIn);
    }

    #[test]
    fn a_roll_back_returns_to_the_update_before() {
        let (_dir, mut slots) = slots();
        slots.stage(b"second").unwrap();
        slots.start().unwrap();
        slots.promote().unwrap();
        slots.stage(b"third").unwrap();
        slots.start().unwrap();
        slots.promote().unwrap();
        assert_eq!(
            slots.roll_back().unwrap(),
            RolledBack::ToPrevious {
                dropped: Slot::B,
                now: Slot::A
            }
        );
        assert_eq!(
            reopen(&slots).start().unwrap().pack,
            Pack::Active {
                slot: Slot::A,
                bytes: b"second".to_vec()
            }
        );
    }

    #[test]
    fn a_state_file_that_is_not_one_is_refused() {
        let (dir, slots) = slots();
        drop(slots);
        for text in [
            "",
            "ljos-slots 2\nactive none\nprevious none\ntrial none\ntrying 0\n",
            "ljos-slots 1\nactive a\nprevious a\ntrial none\ntrying 0\n",
            "ljos-slots 1\nactive none\nprevious none\ntrial none\ntrying 1\n",
            "ljos-slots 1\nactive none\nprevious none\ntrial none\n",
            "ljos-slots 1\nactive c\nprevious none\ntrial none\ntrying 0\n",
        ] {
            std::fs::write(dir.path().join(STATE), text).unwrap();
            let refused = Slots::open(dir.path()).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidData, "{text:?}");
        }
        let sound = State {
            active: Some(Slot::A),
            previous: None,
            trial: Some(Slot::B),
            trying: true,
        };
        assert_eq!(State::parse(&sound.to_text()), Some(sound));
    }

    /// An engine on a clock the test moves, with `slots` staged and
    /// started, so its update in slot A is on trial.
    fn on_trial(slots: &mut Slots) -> (Engine, ljos_runtime::VirtualClock) {
        slots.stage(b"second").unwrap();
        slots.start().unwrap();
        let engine = Engine::new();
        let clock = ljos_runtime::VirtualClock::new();
        engine.set_clock(Rc::new(clock.clone()));
        (engine, clock)
    }

    fn wait(engine: &Engine, clock: &ljos_runtime::VirtualClock, ms: u64) {
        clock.advance_ms(ms);
        engine.advance_timers(engine.now());
    }

    #[test]
    fn a_trial_not_held_is_promoted_once_its_quiet_is_over() {
        let (dir, mut slots) = slots();
        let (engine, clock) = on_trial(&mut slots);
        Trial::begin(
            &engine,
            dir.path().to_owned(),
            Slot::A,
            Duration::from_millis(10),
            false,
        );
        wait(&engine, &clock, 5);
        assert!(Trial::of(&engine).is_on());
        wait(&engine, &clock, 10);
        assert!(!Trial::of(&engine).is_on());
        assert_eq!(reopen(&slots).state().active, Some(Slot::A));
    }

    #[test]
    fn a_held_trial_is_promoted_only_once_the_program_says_it_is_healthy() {
        let (dir, mut slots) = slots();
        let (engine, clock) = on_trial(&mut slots);
        Trial::begin(
            &engine,
            dir.path().to_owned(),
            Slot::A,
            Duration::from_millis(10),
            true,
        );
        // Its quiet is over, but the program has not said it is healthy.
        wait(&engine, &clock, 20);
        assert!(Trial::of(&engine).is_on());
        let state = reopen(&slots).state();
        assert_eq!(
            (state.active, state.trial, state.trying),
            (None, Some(Slot::A), true)
        );
        Trial::of(&engine).healthy(&engine);
        assert!(!Trial::of(&engine).is_on());
        let state = reopen(&slots).state();
        assert_eq!((state.active, state.trial), (Some(Slot::A), None));
    }

    #[test]
    fn a_held_trial_said_healthy_early_is_promoted_when_its_quiet_is_over() {
        let (dir, mut slots) = slots();
        let (engine, clock) = on_trial(&mut slots);
        Trial::begin(
            &engine,
            dir.path().to_owned(),
            Slot::A,
            Duration::from_millis(10),
            true,
        );
        Trial::of(&engine).healthy(&engine);
        // Healthy is not enough before the quiet is over.
        assert!(Trial::of(&engine).is_on());
        assert_eq!(reopen(&slots).state().active, None);
        wait(&engine, &clock, 20);
        assert!(!Trial::of(&engine).is_on());
        assert_eq!(reopen(&slots).state().active, Some(Slot::A));
    }

    #[test]
    fn a_held_trial_never_said_healthy_is_rolled_back_at_the_next_start() {
        let (dir, mut slots) = slots();
        let (engine, clock) = on_trial(&mut slots);
        Trial::begin(
            &engine,
            dir.path().to_owned(),
            Slot::A,
            Duration::from_millis(10),
            true,
        );
        wait(&engine, &clock, 1_000);
        // The program ends here, its trial undecided.
        drop(engine);
        let start = reopen(&slots).start().unwrap();
        assert_eq!(start.pack, Pack::BuiltIn);
        assert_eq!(start.rolled_back, Some(Slot::A));
    }
}
