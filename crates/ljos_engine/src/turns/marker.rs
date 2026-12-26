//! The marker a UI thread writes its turn into, and the watchdog thread
//! that reads every marker with a threshold (the module above says why).
//!
//! Both need threads and an operating system's clock and timers, so they
//! are built with the standard library only; without it the engine still
//! times its turns against a budget, and [`TurnMarker`] has no value.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::thread::Thread;
use std::time::{Duration, Instant};

#[cfg(kernel_timer)]
use super::timer;
use super::{Cause, Phase, TurnInProgress};

type Reporter = Arc<dyn Fn(&str) + Send + Sync>;

struct Shared {
    /// Outermost turns begun.
    turn: AtomicU64,
    /// When the turn in progress began, in nanoseconds since [`epoch`]
    /// plus one; 0 while none runs.
    started: AtomicU64,
    phase: AtomicU8,
    cause: Mutex<Cause>,
    /// The last turn the watchdog reported.
    reported: AtomicU64,
    /// In milliseconds; 0 when the watchdog does not watch this marker.
    threshold: AtomicU64,
    reporter: Mutex<Option<Reporter>>,
    /// The engine is gone.
    closed: AtomicBool,
    #[cfg(kernel_timer)]
    timer: OnceLock<timer::Timer>,
}

#[cfg(kernel_timer)]
impl Drop for Shared {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.get() {
            timer.remove();
        }
    }
}

/// What the UI thread of one engine is doing, readable from any thread.
/// Made by [`Engine::watch_turns`] or [`Engine::turn_marker`].
#[derive(Clone)]
pub struct TurnMarker(Arc<Shared>);

impl fmt::Debug for TurnMarker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TurnMarker")
            .field("in_progress", &self.in_progress())
            .finish()
    }
}

/// The instant markers count from: an `Instant` does not fit an atomic.
fn epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

fn since_epoch(at: Instant) -> u64 {
    u64::try_from(at.saturating_duration_since(epoch()).as_nanos()).unwrap_or(u64::MAX)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl TurnMarker {
    pub(super) fn new() -> TurnMarker {
        TurnMarker(Arc::new(Shared {
            turn: AtomicU64::new(0),
            started: AtomicU64::new(0),
            phase: AtomicU8::new(Phase::Idle as u8),
            cause: Mutex::new(Cause::default()),
            reported: AtomicU64::new(0),
            threshold: AtomicU64::new(0),
            reporter: Mutex::new(None),
            closed: AtomicBool::new(false),
            #[cfg(kernel_timer)]
            timer: OnceLock::new(),
        }))
    }

    /// The turn in progress, if one is.
    pub fn in_progress(&self) -> Option<TurnInProgress> {
        let s = &self.0;
        let turn = s.turn.load(Ordering::Acquire);
        let started = s.started.load(Ordering::Acquire);
        if started == 0 || s.closed.load(Ordering::Acquire) {
            return None;
        }
        let since = epoch() + Duration::from_nanos(started - 1);
        let started_by = lock(&s.cause).to_string();
        Some(TurnInProgress {
            turn,
            running: since.elapsed(),
            phase: Phase::from_u8(s.phase.load(Ordering::Relaxed)),
            started_by,
        })
    }

    /// The phase the UI thread is in now.
    pub fn phase(&self) -> Phase {
        Phase::from_u8(self.0.phase.load(Ordering::Relaxed))
    }

    /// Where the watchdog's reports go, instead of standard error. Called
    /// on the watchdog's thread, with the turn still running.
    pub fn set_reporter(&self, report: impl Fn(&str) + Send + Sync + 'static) {
        *lock(&self.0.reporter) = Some(Arc::new(report));
    }

    /// How long a turn runs before the watchdog reports it. `None` stops
    /// watching this marker; it is still written, for the inspector.
    pub fn set_threshold(&self, threshold: Option<Duration>) {
        let ms = threshold.map_or(0, |t| (t.as_millis() as u64).max(1));
        #[cfg(kernel_timer)]
        if ms > 0 {
            self.0.timer.get_or_init(|| watchdog().waiter.timer());
        }
        self.0.threshold.store(ms, Ordering::Release);
        if ms > 0 {
            watchdog().watch(&self.0);
        }
        #[cfg(kernel_timer)]
        if ms == 0 && self.0.timer.get().is_some() {
            watchdog().disable(&self.0);
        }
    }

    pub fn threshold(&self) -> Option<Duration> {
        match self.0.threshold.load(Ordering::Acquire) {
            0 => None,
            ms => Some(Duration::from_millis(ms)),
        }
    }

    /// Whether the watchdog reported turn `turn`.
    pub(super) fn reported(&self, turn: u64) -> bool {
        self.0.reported.load(Ordering::Acquire) == turn
    }

    pub(super) fn begin(&self, at: Instant, phase: Phase, cause: Cause) -> u64 {
        let s = &self.0;
        *lock(&s.cause) = cause;
        s.phase.store(phase as u8, Ordering::Relaxed);
        let threshold = s.threshold.load(Ordering::Relaxed);
        #[cfg(kernel_timer)]
        let _watched = (threshold > 0).then(|| lock(&watchdog().markers));
        let turn = s.turn.fetch_add(1, Ordering::AcqRel) + 1;
        let ns = since_epoch(at);
        s.started.store(ns + 1, Ordering::SeqCst);
        if threshold > 0 {
            #[cfg(kernel_timer)]
            if let Some(timer) = s.timer.get() {
                timer.arm(Duration::from_millis(threshold));
            }
            #[cfg(not(kernel_timer))]
            {
                let threshold = Duration::from_millis(threshold).as_nanos();
                let threshold = u64::try_from(threshold).unwrap_or(u64::MAX);
                watchdog().turn_began(ns.saturating_add(threshold));
            }
        }
        turn
    }

    pub(super) fn handler(&self, cause: &Cause) {
        *lock(&self.0.cause) = cause.clone();
    }

    /// The phase is now `phase`; the one it was in, to come back to.
    pub(super) fn swap_phase(&self, phase: Phase) -> u8 {
        self.0.phase.swap(phase as u8, Ordering::Relaxed)
    }

    /// The phase is `prev` again, which [`swap_phase`](Self::swap_phase)
    /// returned.
    pub(super) fn restore_phase(&self, prev: u8) {
        self.0.phase.store(prev, Ordering::Relaxed);
    }

    /// The engine is gone: nothing runs on this marker again.
    pub(super) fn close(&self) {
        self.end();
        self.0.closed.store(true, Ordering::Release);
    }

    pub(super) fn end(&self) {
        #[cfg(kernel_timer)]
        let _watched = self.0.timer.get().map(|timer| {
            let watched = lock(&watchdog().markers);
            timer.disarm();
            watched
        });
        self.0.started.store(0, Ordering::Release);
        self.0.phase.store(Phase::Idle as u8, Ordering::Relaxed);
    }
}

/// The one watchdog thread of the process: it watches every marker with a
/// threshold.
struct Watchdog {
    markers: Mutex<Vec<Watched>>,
    thread: OnceLock<Thread>,
    #[cfg(kernel_timer)]
    waiter: timer::Waiter,
    #[cfg(not(kernel_timer))]
    /// When the thread will next wake, in nanoseconds since [`epoch`];
    /// `u64::MAX` while it is parked with no turn to watch.
    next_wake: AtomicU64,
    #[cfg(all(test, kernel_timer))]
    wakes: AtomicU64,
    #[cfg(all(test, kernel_timer))]
    check_points: Mutex<Vec<std::sync::mpsc::Sender<()>>>,
}

struct Watched {
    marker: Weak<Shared>,
    /// The turn last reported, and when it is due to be again.
    turn: u64,
    again: Duration,
    #[cfg(kernel_timer)]
    timer: timer::Timer,
}

fn watchdog() -> &'static Watchdog {
    static WATCHDOG: OnceLock<Watchdog> = OnceLock::new();
    WATCHDOG.get_or_init(|| Watchdog {
        markers: Mutex::new(Vec::new()),
        thread: OnceLock::new(),
        #[cfg(kernel_timer)]
        waiter: timer::Waiter::new(),
        #[cfg(not(kernel_timer))]
        next_wake: AtomicU64::new(u64::MAX),
        #[cfg(all(test, kernel_timer))]
        wakes: AtomicU64::new(0),
        #[cfg(all(test, kernel_timer))]
        check_points: Mutex::new(Vec::new()),
    })
}

impl Watchdog {
    fn start(&'static self) {
        self.thread.get_or_init(|| {
            // The first turn watched may be the app's work.
            let _work = ljos_runtime::RuntimeWork::begin();
            std::thread::Builder::new()
                .name("ljos-turn-watchdog".into())
                .spawn(move || self.run())
                .expect("the watchdog thread starts")
                .thread()
                .clone()
        });
    }
}

#[cfg(kernel_timer)]
impl Watchdog {
    fn watch(&'static self, marker: &Arc<Shared>) {
        {
            let mut all = lock(&self.markers);
            all.retain(|w| w.marker.strong_count() > 0);
            if !all.iter().any(|w| w.marker.as_ptr() == Arc::as_ptr(marker)) {
                all.push(Watched {
                    marker: Arc::downgrade(marker),
                    turn: 0,
                    again: Duration::ZERO,
                    timer: marker
                        .timer
                        .get()
                        .expect("a watched marker has a timer")
                        .clone(),
                });
            }
            let threshold = marker.threshold.load(Ordering::Acquire);
            if let Some(now) = TurnMarker(Arc::clone(marker)).in_progress() {
                let until = Duration::from_millis(threshold).saturating_sub(now.running);
                marker
                    .timer
                    .get()
                    .expect("a watched marker has a timer")
                    .arm(until);
            }
        }
        self.start();
        self.waiter.changed();
    }

    fn disable(&self, marker: &Shared) {
        if let Some(timer) = marker.timer.get() {
            let _watched = lock(&self.markers);
            timer.disarm();
            self.waiter.changed();
        }
    }

    fn run(&self) {
        loop {
            let timers: Vec<_> = lock(&self.markers)
                .iter()
                .map(|w| w.timer.clone())
                .collect();
            match self.waiter.wait(&timers) {
                timer::Wake::Changed => self.check(),
                timer::Wake::Fired(index) => {
                    debug_assert!(index < timers.len());
                    self.check();
                }
            }
            #[cfg(test)]
            {
                self.wakes.fetch_add(1, Ordering::Relaxed);
                for check_point in lock(&self.check_points).drain(..) {
                    let _ = check_point.send(());
                }
            }
        }
    }

    fn check(&self) {
        let mut due: Vec<(Arc<Shared>, String)> = Vec::new();
        {
            let mut all = lock(&self.markers);
            all.retain(|w| {
                w.marker
                    .upgrade()
                    .is_some_and(|s| s.threshold.load(Ordering::Acquire) != 0)
            });
            for w in all.iter_mut() {
                let Some(s) = w.marker.upgrade() else {
                    continue;
                };
                let threshold = s.threshold.load(Ordering::Acquire);
                let marker = TurnMarker(s);
                let Some(now) = marker.in_progress() else {
                    continue;
                };
                if w.turn != now.turn {
                    w.turn = now.turn;
                    w.again = Duration::from_millis(threshold);
                }
                if now.running >= w.again {
                    due.push((Arc::clone(&marker.0), stuck_text(&now)));
                    marker.0.reported.store(now.turn, Ordering::Release);
                    w.again *= 2;
                    w.timer.arm(w.again.saturating_sub(now.running));
                }
            }
        }
        // Reported outside the lock: a reporter is the host's code.
        for (s, text) in due {
            let reporter = lock(&s.reporter).clone();
            match reporter {
                Some(r) => r(&text),
                None => eprintln!("warning: {text}"),
            }
        }
    }

    #[cfg(test)]
    fn check_point(&self) -> std::sync::mpsc::Receiver<()> {
        let (send, receive) = std::sync::mpsc::channel();
        lock(&self.check_points).push(send);
        self.waiter.changed();
        receive
    }
}

#[cfg(not(kernel_timer))]
impl Watchdog {
    fn watch(&'static self, marker: &Arc<Shared>) {
        {
            let mut all = lock(&self.markers);
            all.retain(|w| w.marker.strong_count() > 0);
            if !all.iter().any(|w| w.marker.as_ptr() == Arc::as_ptr(marker)) {
                all.push(Watched {
                    marker: Arc::downgrade(marker),
                    turn: 0,
                    again: Duration::ZERO,
                });
            }
        }
        self.start();
        if let Some(thread) = self.thread.get() {
            thread.unpark();
        }
    }

    /// A marker's turn began: wakes the thread only if its scheduled wake
    /// is later than this turn's first deadline.
    fn turn_began(&self, deadline: u64) {
        if self.next_wake.load(Ordering::SeqCst) > deadline
            && let Some(t) = self.thread.get()
        {
            t.unpark();
        }
    }

    fn run(&self) {
        loop {
            // While awake every new turn unparks: a turn that begins after
            // `check` looked would otherwise wait out a wake computed
            // without it. The unpark only makes the next park return.
            self.next_wake.store(u64::MAX, Ordering::SeqCst);
            match self.check() {
                Some(wait) => {
                    let wake = Instant::now().checked_add(wait);
                    self.next_wake
                        .store(wake.map_or(u64::MAX, since_epoch), Ordering::SeqCst);
                    std::thread::park_timeout(wait);
                }
                None => {
                    // A turn that began since the first look already has a
                    // deadline to sleep for instead of parking here.
                    if self.check().is_none() {
                        std::thread::park();
                    }
                }
            }
        }
    }

    /// Reports what is due and says how long until the next deadline;
    /// `None` when no watched turn runs.
    fn check(&self) -> Option<Duration> {
        let mut due: Vec<(Arc<Shared>, String)> = Vec::new();
        let mut next: Option<Duration> = None;
        {
            let mut all = lock(&self.markers);
            all.retain(|w| w.marker.strong_count() > 0);
            for w in all.iter_mut() {
                let Some(s) = w.marker.upgrade() else {
                    continue;
                };
                let threshold = s.threshold.load(Ordering::Acquire);
                if threshold == 0 {
                    continue;
                }
                let marker = TurnMarker(s);
                let Some(now) = marker.in_progress() else {
                    continue;
                };
                if w.turn != now.turn {
                    w.turn = now.turn;
                    w.again = Duration::from_millis(threshold);
                }
                if now.running >= w.again {
                    due.push((Arc::clone(&marker.0), stuck_text(&now)));
                    marker.0.reported.store(now.turn, Ordering::Release);
                    w.again *= 2;
                }
                let wait = w.again.saturating_sub(now.running);
                next = Some(next.map_or(wait, |n| n.min(wait)));
            }
        }
        // Reported outside the lock: a reporter is the host's code.
        for (s, text) in due {
            let reporter = lock(&s.reporter).clone();
            match reporter {
                Some(r) => r(&text),
                None => eprintln!("warning: {text}"),
            }
        }
        next
    }
}

fn stuck_text(t: &TurnInProgress) -> String {
    format!(
        "the UI thread is stuck: turn {} has run for {} ms and has not ended. It was started by \
         {} and is in phase {}",
        t.turn,
        t.running.as_millis(),
        t.started_by,
        t.phase
    )
}

#[cfg(all(test, kernel_timer))]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const PATIENCE: Duration = Duration::from_secs(30);
    const THRESHOLD: Duration = Duration::from_millis(20);

    fn test_watchdog() -> (&'static Watchdog, TurnMarker) {
        let watchdog = Box::leak(Box::new(Watchdog {
            markers: Mutex::new(Vec::new()),
            thread: OnceLock::new(),
            waiter: timer::Waiter::new(),
            wakes: AtomicU64::new(0),
            check_points: Mutex::new(Vec::new()),
        }));
        let marker = TurnMarker::new();
        marker.0.threshold.store(20, Ordering::Release);
        marker.0.timer.get_or_init(|| watchdog.waiter.timer());
        lock(&watchdog.markers).push(Watched {
            marker: Arc::downgrade(&marker.0),
            turn: 0,
            again: Duration::ZERO,
            timer: marker.0.timer.get().unwrap().clone(),
        });
        watchdog.start();
        (watchdog, marker)
    }

    fn begin(marker: &TurnMarker) {
        marker.begin(Instant::now(), Phase::Host, Cause::default());
    }

    #[test]
    fn one_hundred_short_turns_cause_no_watchdog_wakes() {
        let (watchdog, marker) = test_watchdog();
        let before = watchdog.wakes.load(Ordering::Relaxed);

        for _ in 0..100 {
            begin(&marker);
            marker.end();
        }

        let checked = watchdog.check_point();
        checked
            .recv_timeout(PATIENCE)
            .expect("the watchdog did not reach the test checkpoint after 100 short turns");
        let wakes = watchdog.wakes.load(Ordering::Relaxed) - before - 1;
        assert_eq!(wakes, 0, "100 short turns caused {wakes} watchdog wakes");
    }

    #[test]
    fn a_turn_past_its_threshold_is_reported_again_at_double() {
        let (_watchdog, marker) = test_watchdog();
        let (send, receive) = mpsc::channel();
        let reports = Arc::new(Mutex::new(Vec::new()));
        let reported = Arc::clone(&reports);
        let started = Instant::now();
        marker.set_reporter(move |text| {
            let mut reports = lock(&reported);
            reports.push((text.to_owned(), started.elapsed()));
            if reports.len() == 2 {
                let _ = send.send(reports.clone());
            }
        });

        marker.begin(started, Phase::Host, Cause::default());
        let reports = receive.recv_timeout(PATIENCE).unwrap_or_else(|error| {
            panic!("a 20 ms threshold did not produce two reports while the turn ran: {error}; saw {reports:?}")
        });
        assert!(
            marker.in_progress().is_some(),
            "the turn ended before its reports"
        );
        assert!(
            reports[0]
                .0
                .starts_with("the UI thread is stuck: turn 1 has run for "),
            "{reports:?}"
        );
        assert!(
            reports[0].1 >= THRESHOLD,
            "the first report came before its threshold: {reports:?}"
        );
        assert!(
            reports[1].1 >= THRESHOLD * 2,
            "the second report did not wait for the doubled threshold: {reports:?}"
        );
        marker.end();
    }

    #[test]
    fn a_turn_that_ends_before_its_threshold_is_never_reported() {
        let (watchdog, marker) = test_watchdog();
        let (send, receive) = mpsc::channel();
        marker.set_reporter(move |text| {
            let _ = send.send(text.to_owned());
        });

        begin(&marker);
        marker.end();

        let checked = watchdog.check_point();
        checked
            .recv_timeout(PATIENCE)
            .expect("the watchdog did not reach the test checkpoint after the short turn");
        assert_eq!(
            receive.try_recv().ok(),
            None,
            "a turn that ended before its 20 ms threshold was reported"
        );
    }
}
