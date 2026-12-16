//! A deadline for every scenario, so that a run never hangs its job.
//!
//! Scenarios run one at a time on the main thread, and a step that blocks
//! (a wait that never ends, a lock never let go, a process that never
//! answers) blocks the whole run with it. Nothing on that thread can notice,
//! so a thread of its own keeps the time: when a scenario runs past
//! `LJOS_BDD_SCENARIO_DEADLINE` seconds it says which scenario and which step
//! on stderr and ends the process with [`OVERRUN_EXIT`]. It cannot fail just
//! that scenario and go on, as the step that blocks never gives the thread
//! back. The end of the run (web pages closing, CEF shutting down) has a
//! deadline of its own.
//!
//! A run can also be stopped from outside before any one scenario's
//! deadline: the time a CI step allows runs out while every scenario is
//! merely slow. [`report_when_stopped`] makes such a stop say what ran and
//! how far the run got, where it would otherwise end with nothing said.
//!
//! The step that runs is told by the steps themselves: [`watched_steps`]
//! registers every step through one function that tells the watchdog the
//! step's line before it calls the step. (cucumber's writer is no use for
//! this: it is handed a scenario's step events only once the scenario has
//! finished.)

use std::{
    any::{Any, TypeId},
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock, PoisonError, Weak},
    time::{Duration, Instant},
};

use cucumber::{
    codegen::{LocalBoxFuture, StepConstructor as _, WorldInventory},
    step,
};

/// What a scenario that runs past its deadline ends the process with, as
/// `timeout(1)` does.
pub const OVERRUN_EXIT: i32 = 124;

/// The variable that sets the deadline, in seconds; `0` sets none.
pub const TIMEOUT_VAR: &str = "LJOS_BDD_SCENARIO_DEADLINE";

/// The slowest scenarios of the ledger take seconds, so this is far past
/// any that is merely slow: a deadline is for a run that hangs.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);

/// The watchdog that ends this process, so a step can ask it how long the
/// scenario has left. A run has one; other watchdogs (tests') do not end
/// the process and are not asked.
static ENDS_THE_RUN: OnceLock<Weak<Shared>> = OnceLock::new();

/// How long what runs now (a scenario or a phase) has left before the
/// watchdog that ends the process fires; `None` when none keeps its time.
///
/// A step that waits on something that may never end gives up within
/// this, so it fails its scenario as itself rather than having the
/// watchdog end the run naming only the step.
#[must_use]
pub fn time_left() -> Option<Duration> {
    ENDS_THE_RUN.get()?.upgrade()?.time_left()
}

/// Tells the watchdog that ends the run what the step that runs is busy
/// with until the guard drops, and the file `log` its output goes to: a
/// deadline that passes meanwhile names it, how long it ran and the last
/// line it wrote.
#[must_use = "the note lasts as long as the guard"]
pub fn busy(what: &str, log: Option<&Path>) -> BusyGuard {
    // Not through a `Watchdog`: dropping one may stop the clock.
    match ENDS_THE_RUN.get().and_then(Weak::upgrade) {
        Some(shared) => shared.busy(what, log, false),
        None => BusyGuard { shared: None },
    }
}

/// [`busy`] with a build that links a program as it ships (LTO), whose
/// time does not count against the deadline until the guard drops: a
/// linker doing its work for minutes is not a run that hangs, which is
/// what the deadline is for. What bounds the build is what bounds the
/// run: CI's step stops it from outside, and the report of that stop
/// names the build ([`report_when_stopped`]).
#[must_use = "the clock stays stopped as long as the guard"]
pub fn building(what: &str, log: Option<&Path>) -> BusyGuard {
    match ENDS_THE_RUN.get().and_then(Weak::upgrade) {
        Some(shared) => shared.busy(what, log, true),
        None => BusyGuard { shared: None },
    }
}

/// Clears what [`busy`] noted when it drops.
#[derive(Debug)]
pub struct BusyGuard {
    shared: Option<Weak<Shared>>,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.as_ref().and_then(Weak::upgrade) {
            let mut state = shared.lock();
            if let Some(busy) = state.busy.take()
                && busy.stops_clock
                && let Some((_, since, _)) = &mut state.running
            {
                // The clock goes on from where it stopped.
                *since += busy.since.elapsed();
            }
            shared.changed.notify_all();
        }
    }
}

/// The deadline `LJOS_BDD_SCENARIO_DEADLINE` asks for, `None` for none.
///
/// # Errors
/// When the variable is set to something other than whole seconds.
pub fn timeout_from_env() -> Result<Option<Duration>, String> {
    parse_timeout(std::env::var(TIMEOUT_VAR).ok().as_deref())
}

fn parse_timeout(value: Option<&str>) -> Result<Option<Duration>, String> {
    match value.map(str::trim) {
        None | Some("") => Ok(Some(DEFAULT_TIMEOUT)),
        Some(text) => match text.parse::<u64>() {
            Ok(0) => Ok(None),
            Ok(secs) => Ok(Some(Duration::from_secs(secs))),
            Err(_) => Err(format!(
                "{TIMEOUT_VAR}={text:?} is not a whole number of seconds"
            )),
        },
    }
}

/// One step of a scenario, as the report names it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    line: usize,
    keyword: String,
    text: String,
}

/// What runs now.
#[derive(Clone, Debug)]
enum Running {
    Scenario {
        feature: PathBuf,
        line: usize,
        keyword: String,
        name: String,
        /// Backgrounds first, then the scenario's own.
        steps: Vec<Step>,
        /// The index of the step that runs or ran last; `steps.len()`
        /// before the first.
        at: usize,
        /// Whether that step still runs.
        in_step: bool,
    },
    /// Something between or after scenarios, such as closing web pages.
    Phase(String),
}

/// What the step that runs is busy with, told by the step: a build that
/// takes minutes says so, and where its output goes, so a run it ends
/// says it was the build and how far the build got.
#[derive(Clone, Debug)]
struct Busy {
    what: String,
    log: Option<PathBuf>,
    since: Instant,
    /// Whether the scenario's clock stands still meanwhile ([`building`]).
    stops_clock: bool,
}

#[derive(Default)]
struct State {
    running: Option<(Running, Instant, Duration)>,
    busy: Option<Busy>,
    /// How many scenarios have started, for a stop's report.
    started: usize,
    closed: bool,
}

type Overrun = Box<dyn Fn(&str) + Send + Sync>;

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    root: PathBuf,
    deadline: Duration,
    overrun: Overrun,
    born: Instant,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn busy(self: &Arc<Self>, what: &str, log: Option<&Path>, stops_clock: bool) -> BusyGuard {
        self.lock().busy = Some(Busy {
            what: what.to_owned(),
            log: log.map(Path::to_path_buf),
            since: Instant::now(),
            stops_clock,
        });
        self.changed.notify_all();
        BusyGuard {
            shared: Some(Arc::downgrade(self)),
        }
    }

    fn time_left(&self) -> Option<Duration> {
        let state = self.lock();
        let (_, since, deadline) = state.running.as_ref()?;
        Some(deadline.saturating_sub(counted(since, state.busy.as_ref())))
    }
}

/// Keeps the time of every scenario. Cloning it shares the same clock.
#[derive(Clone)]
pub struct Watchdog {
    shared: Option<Arc<Shared>>,
}

impl std::fmt::Debug for Watchdog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watchdog")
            .field("deadline", &self.shared.as_ref().map(|s| s.deadline))
            .finish_non_exhaustive()
    }
}

impl Watchdog {
    /// A watchdog that never fires.
    #[must_use]
    pub fn off() -> Self {
        Self { shared: None }
    }

    /// Fires `deadline` after a scenario or phase starts, if it has not
    /// finished: prints which on stderr and ends the process with
    /// [`OVERRUN_EXIT`]. Paths are shown relative to `root`.
    #[must_use]
    pub fn start(deadline: Duration, root: &Path) -> Self {
        let dog = Self::with_overrun(
            deadline,
            root,
            Box::new(|report| {
                eprintln!("{report}");
                exit_now(OVERRUN_EXIT);
            }),
        );
        if let Some(shared) = &dog.shared {
            let _ = ENDS_THE_RUN.set(Arc::downgrade(shared));
        }
        dog
    }

    /// How long what runs now has left; `None` when nothing runs or this
    /// watchdog never fires.
    #[cfg(test)]
    fn time_left(&self) -> Option<Duration> {
        self.shared.as_ref()?.time_left()
    }

    /// [`Watchdog::start`] that calls `overrun` with the report instead of
    /// ending the process. After it returns, the scenario no longer counts.
    #[must_use]
    pub fn with_overrun(deadline: Duration, root: &Path, overrun: Overrun) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            root: root.to_path_buf(),
            deadline,
            overrun,
            born: Instant::now(),
        });
        let keeper = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("ljos-bdd-watchdog".to_owned())
            .spawn(move || keep_time(&keeper))
            .expect("start the scenario watchdog");
        Self {
            shared: Some(shared),
        }
    }

    fn set(&self, running: Option<Running>, deadline: Option<Duration>) {
        let Some(shared) = &self.shared else { return };
        let mut state = shared.lock();
        state.running = running.map(|r| (r, Instant::now(), deadline.unwrap_or(shared.deadline)));
        shared.changed.notify_all();
    }

    /// A scenario starts: its clock starts now.
    pub fn scenario(
        &self,
        feature: &gherkin::Feature,
        rule: Option<&gherkin::Rule>,
        scenario: &gherkin::Scenario,
    ) {
        let Some(shared) = &self.shared else { return };
        let step = |s: &gherkin::Step| Step {
            line: s.position.line,
            keyword: s.keyword.trim().to_owned(),
            text: s.value.clone(),
        };
        let steps: Vec<Step> = [
            feature.background.as_ref(),
            rule.and_then(|r| r.background.as_ref()),
        ]
        .into_iter()
        .flatten()
        .flat_map(|b| &b.steps)
        .chain(&scenario.steps)
        .map(step)
        .collect();
        shared.lock().started += 1;
        self.set(
            Some(Running::Scenario {
                feature: feature.path.clone().unwrap_or_default(),
                line: scenario.position.line,
                keyword: scenario.keyword.clone(),
                name: scenario.name.clone(),
                at: steps.len(),
                in_step: false,
                steps,
            }),
            None,
        );
    }

    /// Something other than a scenario starts, with a deadline of its own.
    pub fn phase(&self, what: &str, deadline: Duration) {
        self.set(Some(Running::Phase(what.to_owned())), Some(deadline));
    }

    /// The step that runs is busy with `what` until the guard drops; with
    /// `stops_clock`, its time does not count.
    #[cfg(test)]
    fn busy(&self, what: &str, log: Option<&Path>, stops_clock: bool) -> BusyGuard {
        match &self.shared {
            Some(shared) => shared.busy(what, log, stops_clock),
            None => BusyGuard { shared: None },
        }
    }

    /// Nothing runs now.
    pub fn idle(&self) {
        self.set(None, None);
    }

    /// The step at `line` of the scenario that runs has started.
    fn step_started(&self, line: usize) {
        let Some(shared) = &self.shared else { return };
        let mut state = shared.lock();
        if let Some((
            Running::Scenario {
                steps, at, in_step, ..
            },
            _,
            _,
        )) = &mut state.running
        {
            *in_step = true;
            // Several steps on one line cannot be told apart, so the next
            // one on it after the last is taken.
            let after = if *at < steps.len() { *at + 1 } else { 0 };
            if let Some(i) = (after..steps.len())
                .chain(0..after)
                .find(|&i| steps[i].line == line)
            {
                *at = i;
            }
        }
    }

    /// The step that ran has returned.
    fn step_finished(&self) {
        let Some(shared) = &self.shared else { return };
        if let Some((Running::Scenario { in_step, .. }, _, _)) = &mut shared.lock().running {
            *in_step = false;
        }
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        // The last one stops the thread. (One kept by `watched_steps` lives
        // as long as its thread, and so does the watchdog's: it sleeps.)
        if let Some(shared) = &self.shared
            && Arc::strong_count(shared) == 2
        {
            shared.lock().closed = true;
            shared.changed.notify_all();
        }
    }
}

fn keep_time(shared: &Shared) {
    let mut state = shared.lock();
    loop {
        if state.closed {
            return;
        }
        let Some((running, since, deadline)) = &state.running else {
            state = shared
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        if state.busy.as_ref().is_some_and(|b| b.stops_clock) {
            state = shared
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            continue;
        }
        let elapsed = since.elapsed();
        if elapsed < *deadline {
            let left = *deadline - elapsed;
            state = shared
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            continue;
        }
        let mut report = report(running, *deadline, &shared.root);
        if let Some(busy) = &state.busy {
            report.push_str(&busy_note(busy));
        }
        state.running = None;
        state.busy = None;
        drop(state);
        (shared.overrun)(&report);
        state = shared.lock();
    }
}

/// What the watchdog prints: the first line says what happened, the next
/// say where, as `path:line` so that an editor or CI log links them.
fn report(running: &Running, deadline: Duration, root: &Path) -> String {
    let secs = deadline.as_secs();
    match running {
        Running::Scenario { .. } => format!(
            "ljos-bdd: a scenario ran past its deadline of {secs} s ({TIMEOUT_VAR}) and failed; \
             the run ends here\n{}",
            whereabouts(running, root)
        ),
        Running::Phase(what) => {
            format!("ljos-bdd: {what} ran past its deadline of {secs} s; the run ends here")
        }
    }
}

/// Where the run is: for a scenario, its file and line and the step that
/// runs or ran last, one line each.
fn whereabouts(running: &Running, root: &Path) -> String {
    match running {
        Running::Scenario {
            feature,
            line,
            keyword,
            name,
            steps,
            at,
            in_step,
        } => {
            let path = feature.strip_prefix(root).unwrap_or(feature).display();
            let mut out = format!("  scenario: {path}:{line}: {keyword}: {name}\n");
            let step = |s: &Step| {
                format!(
                    "{} of {}: {path}:{}: {} {}",
                    at + 1,
                    steps.len(),
                    s.line,
                    s.keyword,
                    s.text
                )
            };
            match (steps.get(*at), in_step) {
                (Some(s), true) => out.push_str(&format!("  step {}", step(s))),
                (Some(s), false) => out.push_str(&format!(
                    "  after step {}\n  (no step runs: its World is being dropped, \
                     or the next scenario's made)",
                    step(s)
                )),
                (None, _) => out.push_str("  before its first step (its backends starting)"),
            }
            out
        }
        Running::Phase(what) => format!("  {what}"),
    }
}

/// What a run stopped by `signal` prints: how long it ran, how many
/// scenarios started, and what ran when the signal came and for how long.
fn stopped_report(shared: &Shared, signal: &str) -> String {
    let state = shared.lock();
    let ran = shared.born.elapsed().as_secs();
    let mut out = format!(
        "ljos-bdd: the run was stopped by {signal} after {} min {} s, {} scenarios in; \
         the run ends here",
        ran / 60,
        ran % 60,
        state.started
    );
    match &state.running {
        Some((running, since, _)) => {
            out.push_str(&format!(
                "\n  running for {} s:\n{}",
                since.elapsed().as_secs(),
                whereabouts(running, &shared.root)
            ));
            if let Some(busy) = &state.busy {
                out.push_str(&busy_note(busy));
            }
        }
        None => out.push_str("\n  between scenarios"),
    }
    out
}

/// What a stop does with its report and the signal's number.
pub type Stopped = Box<dyn Fn(&str, i32) + Send>;

/// The write end of the pipe the signal handler tells the stop thread
/// through; -1 before [`report_when_stopped_with`] makes it.
#[cfg(unix)]
static STOP_PIPE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

#[cfg(unix)]
extern "C" fn on_stop_signal(signal: libc::c_int) {
    let fd = STOP_PIPE.load(std::sync::atomic::Ordering::Relaxed);
    if fd >= 0 {
        // Signals are small numbers; one byte carries any this handles.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = signal as u8;
        // SAFETY: `write` is async-signal-safe, and the pipe stays open
        // for the life of the process.
        unsafe {
            libc::write(fd, (&raw const byte).cast(), 1);
        }
    }
}

/// When the run is stopped from outside (SIGTERM, SIGINT or SIGHUP, as
/// `timeout(1)` or CI sends when the time it allows runs out), prints on
/// stderr what ran and how far the run got, and ends the process with
/// 128 + the signal's number, as a shell reports a death by that signal.
/// Without this the run would end saying nothing of where it was.
pub fn report_when_stopped(dog: &Watchdog) {
    report_when_stopped_with(
        dog,
        Box::new(|report, signal| {
            eprintln!("{report}");
            exit_now(128 + signal);
        }),
    );
}

/// [`report_when_stopped`] that calls `stopped` instead. Once per process:
/// a later call does nothing.
pub fn report_when_stopped_with(dog: &Watchdog, stopped: Stopped) {
    #[cfg(unix)]
    {
        use std::sync::atomic::Ordering;
        let Some(shared) = &dog.shared else { return };
        if STOP_PIPE.load(Ordering::Relaxed) >= 0 {
            return;
        }
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: `fds` has room for the two ends `pipe` writes.
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            eprintln!(
                "ljos-bdd: no pipe for the stop report ({}); a stopped run will say nothing",
                std::io::Error::last_os_error()
            );
            return;
        }
        for fd in fds {
            // SAFETY: `fd` is an end of the pipe just made. Neither end is
            // for the programs a scenario starts.
            unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        }
        STOP_PIPE.store(fds[1], Ordering::Relaxed);
        let read_end = fds[0];
        // Weak, as the watchdog's thread stops when the last strong one goes.
        let shared = Arc::downgrade(shared);
        std::thread::Builder::new()
            .name("ljos-bdd-stop".to_owned())
            .spawn(move || {
                loop {
                    let mut byte = 0u8;
                    // SAFETY: one byte into `byte`, from the pipe's read end.
                    let n = unsafe { libc::read(read_end, (&raw mut byte).cast(), 1) };
                    if n == 1 {
                        let signal = libc::c_int::from(byte);
                        let name = match signal {
                            libc::SIGTERM => "SIGTERM",
                            libc::SIGINT => "SIGINT",
                            libc::SIGHUP => "SIGHUP",
                            _ => "a signal",
                        };
                        let report = shared.upgrade().map_or_else(
                            || format!("ljos-bdd: the run was stopped by {name}"),
                            |s| stopped_report(&s, name),
                        );
                        stopped(&report, signal);
                    } else if n == 0
                        || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                    {
                        return;
                    }
                }
            })
            .expect("start the stop reporter");
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            // SAFETY: a zeroed sigaction with only the handler and its
            // flags set is a valid one; the handler only writes a byte.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_stop_signal as extern "C" fn(libc::c_int) as usize;
                action.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&raw mut action.sa_mask);
                libc::sigaction(signal, &raw const action, std::ptr::null_mut());
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (dog, stopped);
    }
}

/// How much of the time since `since` counts against the deadline: none
/// of what a build that stops the clock has taken so far.
fn counted(since: &Instant, busy: Option<&Busy>) -> Duration {
    match busy {
        Some(b) if b.stops_clock => b.since.saturating_duration_since(*since),
        _ => since.elapsed(),
    }
}

/// What the report adds for a step busy with something that takes long:
/// what, for how long, and the last line its output has.
fn busy_note(busy: &Busy) -> String {
    let mut out = format!(
        "\n  while {} (for {} s)",
        busy.what,
        busy.since.elapsed().as_secs()
    );
    if let Some(log) = &busy.log {
        let last = std::fs::read(log).ok().and_then(|bytes| {
            String::from_utf8_lossy(&bytes)
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_owned)
        });
        match last {
            Some(line) => out.push_str(&format!(
                "\n  its output: {}; its last line: {line}",
                log.display()
            )),
            None => out.push_str(&format!("\n  its output: {} (empty)", log.display())),
        }
    }
    out
}

/// Ends the process at once: exit handlers are not run, as one that waits
/// on what hangs (a web engine's threads) would hang the exit as well.
fn exit_now(code: i32) -> ! {
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    #[cfg(unix)]
    // SAFETY: `_exit` takes any status and does not return.
    unsafe {
        libc::_exit(code)
    }
    #[cfg(not(unix))]
    std::process::exit(code)
}

thread_local! {
    /// The steps as registered, by World, for [`watched`] to call; and the
    /// watchdog it tells.
    static WATCHED: RefCell<HashMap<TypeId, Box<dyn Any>>> = RefCell::new(HashMap::new());
}

struct Watched<W> {
    dog: Watchdog,
    steps: step::Collection<W>,
    /// The step each text found, as finding one tries every expression.
    found: HashMap<(u8, String), step::Step<W>>,
}

/// Every step of `W`, each registered through [`watched`], which tells
/// `dog` that it starts and then calls it, on this thread. A step matches
/// as it would have, ambiguities and all: the expressions are the same.
#[must_use]
pub fn watched_steps<W: WorldInventory + std::fmt::Debug + 'static>(
    dog: &Watchdog,
) -> step::Collection<W> {
    let mut out = step::Collection::new();
    for s in cucumber::codegen::inventory::iter::<W::Given> {
        let (loc, regex, _) = s.inner();
        out = out.given(Some(loc), regex(), watched::<W>);
    }
    for s in cucumber::codegen::inventory::iter::<W::When> {
        let (loc, regex, _) = s.inner();
        out = out.when(Some(loc), regex(), watched::<W>);
    }
    for s in cucumber::codegen::inventory::iter::<W::Then> {
        let (loc, regex, _) = s.inner();
        out = out.then(Some(loc), regex(), watched::<W>);
    }
    let watched = Watched {
        dog: dog.clone(),
        steps: W::collection(),
        found: HashMap::new(),
    };
    WATCHED.with(|w| w.borrow_mut().insert(TypeId::of::<W>(), Box::new(watched)));
    out
}

fn watched<W: 'static>(world: &mut W, ctx: step::Context) -> LocalBoxFuture<'_, ()> {
    let kind = match ctx.step.ty {
        gherkin::StepType::Given => 0,
        gherkin::StepType::When => 1,
        gherkin::StepType::Then => 2,
    };
    let found = WATCHED.with(|w| {
        let mut w = w.borrow_mut();
        let w = w
            .get_mut(&TypeId::of::<W>())?
            .downcast_mut::<Watched<W>>()?;
        w.dog.step_started(ctx.step.position.line);
        let key = (kind, ctx.step.value.clone());
        if let Some(f) = w.found.get(&key) {
            return Some((*f, w.dog.clone()));
        }
        let f = *w.steps.find(&ctx.step).ok()??.0;
        w.found.insert(key, f);
        Some((f, w.dog.clone()))
    });
    match found {
        Some((f, dog)) => Box::pin(async move {
            f(world, ctx).await;
            dog.step_finished();
        }),
        // Only a step that matched reaches here, and the same expressions
        // found it.
        None => panic!("no step matches {:?}", ctx.step.value),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn scenario(steps: &[&str]) -> Running {
        Running::Scenario {
            feature: PathBuf::from("/w/features/pdf/views.feature"),
            line: 12,
            keyword: "Scenario".into(),
            name: "A view opens".into(),
            steps: steps
                .iter()
                .enumerate()
                .map(|(i, s)| Step {
                    line: 13 + i,
                    keyword: "Given".into(),
                    text: (*s).into(),
                })
                .collect(),
            at: steps.len(),
            in_step: false,
        }
    }

    #[test]
    fn the_deadline_is_five_minutes_unless_set() {
        assert_eq!(parse_timeout(None), Ok(Some(DEFAULT_TIMEOUT)));
        assert_eq!(parse_timeout(Some("")), Ok(Some(DEFAULT_TIMEOUT)));
        assert_eq!(
            parse_timeout(Some(" 30 ")),
            Ok(Some(Duration::from_secs(30)))
        );
        assert_eq!(parse_timeout(Some("0")), Ok(None));
        assert!(parse_timeout(Some("5m")).is_err());
    }

    fn at(running: &mut Running, step: usize, running_now: bool) {
        if let Running::Scenario { at, in_step, .. } = running {
            *at = step;
            *in_step = running_now;
        }
    }

    #[test]
    fn the_report_names_the_file_line_scenario_and_step() {
        let mut running = scenario(&["a", "b", "c"]);
        at(&mut running, 1, true);
        let text = report(&running, Duration::from_secs(600), Path::new("/w"));
        assert_eq!(
            text,
            "ljos-bdd: a scenario ran past its deadline of 600 s (LJOS_BDD_SCENARIO_DEADLINE) and \
             failed; the run ends here\n  scenario: features/pdf/views.feature:12: Scenario: A \
             view opens\n  step 2 of 3: features/pdf/views.feature:14: Given b"
        );
    }

    #[test]
    fn a_scenario_between_steps_says_after_which() {
        let mut running = scenario(&["a"]);
        at(&mut running, 0, false);
        let text = report(&running, Duration::from_secs(1), Path::new("/w"));
        assert!(
            text.ends_with(
                "  after step 1 of 1: features/pdf/views.feature:13: Given a\n  (no step runs: \
                 its World is being dropped, or the next scenario's made)"
            ),
            "{text}"
        );
        let text = report(&scenario(&["a"]), Duration::from_secs(1), Path::new("/w"));
        assert!(
            text.ends_with("  before its first step (its backends starting)"),
            "{text}"
        );
    }

    fn firing(deadline: Duration) -> (Watchdog, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let dog = Watchdog::with_overrun(
            deadline,
            Path::new("/w"),
            Box::new(move |r| {
                let _ = tx.lock().unwrap().send(r.to_owned());
            }),
        );
        (dog, rx)
    }

    #[test]
    fn a_phase_past_its_deadline_fires_once() {
        let (dog, rx) = firing(Duration::from_secs(3600));
        dog.phase("closing web pages", Duration::from_millis(20));
        let report = rx.recv_timeout(Duration::from_secs(30)).expect("it fires");
        assert_eq!(
            report,
            "ljos-bdd: closing web pages ran past its deadline of 0 s; the run ends here"
        );
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    }

    #[test]
    fn the_time_left_counts_from_the_start_of_what_runs() {
        let (dog, _rx) = firing(Duration::from_secs(3600));
        assert_eq!(dog.time_left(), None, "nothing runs");
        dog.set(Some(scenario(&["a"])), None);
        std::thread::sleep(Duration::from_millis(50));
        let left = dog.time_left().expect("a scenario runs");
        assert!(left <= Duration::from_millis(3_600_000 - 50), "{left:?}");
        dog.idle();
        assert_eq!(dog.time_left(), None, "nothing runs");
        assert_eq!(Watchdog::off().time_left(), None, "it never fires");
    }

    #[test]
    fn the_next_scenario_starts_a_new_clock() {
        let (dog, rx) = firing(Duration::from_millis(300));
        dog.set(Some(scenario(&["a"])), None);
        std::thread::sleep(Duration::from_millis(200));
        dog.set(Some(scenario(&["b"])), None);
        std::thread::sleep(Duration::from_millis(200));
        dog.idle();
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
    }

    #[test]
    fn a_step_busy_with_a_build_says_so_and_how_far_it_got() {
        let dir = std::env::temp_dir().join(format!("ljos-bdd-busy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("bundle.log");
        std::fs::write(
            &log,
            "   Compiling ljos_engine v0.1.0\n   Compiling ljos_dylib v0.1.0\n\n",
        )
        .unwrap();
        let (dog, rx) = firing(Duration::from_millis(50));
        dog.set(Some(scenario(&["a"])), None);
        dog.step_started(13);
        let _busy = dog.busy(
            "building the set with flags --dylib --inspector",
            Some(&log),
            false,
        );
        let report = rx.recv_timeout(Duration::from_secs(30)).expect("it fires");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            report.contains(
                "step 1 of 1: features/pdf/views.feature:13: Given a\n  while building the set \
                 with flags --dylib --inspector (for 0 s)\n  its output: "
            ),
            "{report}"
        );
        assert!(
            report.ends_with("bundle.log; its last line: Compiling ljos_dylib v0.1.0"),
            "{report}"
        );
    }

    #[test]
    fn a_stop_says_how_far_the_run_got_and_what_ran() {
        let (dog, _rx) = firing(Duration::from_secs(3600));
        let shared = dog.shared.clone().unwrap();
        let text = stopped_report(&shared, "SIGTERM");
        assert_eq!(
            text,
            "ljos-bdd: the run was stopped by SIGTERM after 0 min 0 s, 0 scenarios in; the run \
             ends here\n  between scenarios"
        );
        shared.lock().started = 20_766;
        let mut running = scenario(&["a", "b"]);
        at(&mut running, 1, true);
        dog.set(Some(running), None);
        let text = stopped_report(&shared, "SIGTERM");
        assert_eq!(
            text,
            "ljos-bdd: the run was stopped by SIGTERM after 0 min 0 s, 20766 scenarios in; the \
             run ends here\n  running for 0 s:\n  scenario: features/pdf/views.feature:12: \
             Scenario: A view opens\n  step 2 of 2: features/pdf/views.feature:14: Given b"
        );
    }

    /// Set in the child [`a_signal_from_outside_reports_what_ran`] starts.
    #[cfg(unix)]
    const STOP_CHILD_VAR: &str = "LJOS_BDD_STOP_CHILD";

    /// The handlers [`report_when_stopped`] installs are the whole
    /// process's and stay, so the signal is sent to a child of its own: in
    /// this test binary they would swallow every later SIGINT or SIGTERM.
    #[cfg(unix)]
    #[test]
    fn a_signal_from_outside_reports_what_ran() {
        if std::env::var_os(STOP_CHILD_VAR).is_some() {
            let (dog, _rx) = firing(Duration::from_secs(3600));
            report_when_stopped(&dog);
            let mut running = scenario(&["a"]);
            at(&mut running, 0, true);
            dog.set(Some(running), None);
            // SAFETY: the handler installed above only writes to its pipe.
            unsafe { libc::raise(libc::SIGTERM) };
            std::thread::sleep(Duration::from_secs(30));
            panic!("the stop reporter did not end the process");
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "watchdog::tests::a_signal_from_outside_reports_what_ran",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(STOP_CHILD_VAR, "1")
            .output()
            .expect("run the child");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(128 + libc::SIGTERM), "{stderr}");
        let report = stderr
            .lines()
            .skip_while(|l| !l.starts_with("ljos-bdd: the run was stopped by SIGTERM"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            report.ends_with("step 1 of 1: features/pdf/views.feature:13: Given a"),
            "{stderr}"
        );
    }

    #[test]
    fn a_busy_note_ends_with_its_guard() {
        let (dog, rx) = firing(Duration::from_millis(50));
        dog.set(Some(scenario(&["a"])), None);
        drop(dog.busy("building", None, false));
        let report = rx.recv_timeout(Duration::from_secs(30)).expect("it fires");
        assert!(!report.contains("while"), "{report}");
    }

    #[test]
    fn a_build_that_links_a_program_does_not_count_against_the_deadline() {
        let (dog, rx) = firing(Duration::from_millis(1000));
        dog.set(Some(scenario(&["a"])), None);
        std::thread::sleep(Duration::from_millis(100));
        let building = dog.busy("building a program", None, true);
        let left = dog.time_left().expect("a scenario runs");
        std::thread::sleep(Duration::from_millis(1500));
        assert!(rx.try_recv().is_err(), "the clock stood still");
        assert_eq!(dog.time_left(), Some(left), "the clock stood still");
        drop(building);
        let left = dog.time_left().expect("a scenario runs");
        assert!(left > Duration::from_millis(500), "{left:?}");
        let report = rx
            .recv_timeout(Duration::from_secs(30))
            .expect("it fires after");
        assert!(!report.contains("while"), "{report}");
    }

    #[test]
    fn the_step_that_runs_is_told_by_its_line() {
        let (dog, rx) = firing(Duration::from_millis(50));
        dog.set(Some(scenario(&["a", "b", "c"])), None);
        dog.step_started(13);
        dog.step_finished();
        dog.step_started(15);
        let report = rx.recv_timeout(Duration::from_secs(30)).expect("it fires");
        assert!(
            report.ends_with("step 3 of 3: features/pdf/views.feature:15: Given c"),
            "{report}"
        );
    }
}
