//! The platform of one engine: the services a host installs, and the way
//! work done away from the Engine thread comes back to it.
//!
//! A service that waits on the system (a dialog, a download, a disk) does
//! so on a thread of its own and hands its answer back as a [`Job`] through
//! a bounded inbox. The host's frame drains it ([`Platform::deliver`]); the
//! inbox wakes the host when something arrives, so nothing polls.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use ljos_engine::{Atom, Engine, LogLevel, ObjectId};
use ljos_runtime::{DrainBudget, SendError, SystemClock, TIMER_GRANULARITY, UiHandle, UiInbox};

use crate::badge::{BadgeService, RecordedBadge};
use crate::clipboard::{ClipboardService, MemoryClipboard};
use crate::dialogs::{DialogService, NoSystemDialogs};
use crate::drop::{DragOutService, DropAction, ExternalDrag};
use crate::fetch::{Cancel, FetchError, Fetcher, NoNetwork, Request, Response};
use crate::icon::Icon;
use crate::menu_bar::{MenuBarService, RecordedMenuBar};
use crate::open_url::{OpenUrlService, RecordedUrls};
use crate::paths::PathEnv;
use crate::permissions::{PermissionService, UngatedPermissions};
use crate::sensors::{NoSensors, SensorService};
use crate::toolbar::{RecordedToolbars, ToolbarService};
use crate::window_handle::NativeWindow;

/// The log category of platform services.
pub const CATEGORY: &str = "ljos.platform";

/// Work for the Engine thread, sent from another.
pub type Job = Box<dyn FnOnce(&Engine) + Send>;

/// Answers that may wait in the inbox at once. A sender that finds it full
/// waits its turn: answers are few and none may be lost. The Engine thread
/// cannot wait for itself, so what it answers past the bound waits in
/// [`Signal::local`] instead.
const INBOX: usize = 256;

/// How long [`Platform::finish`] waits for an answer before it gives up.
const FINISH_TIMEOUT: Duration = Duration::from_secs(10);
/// How long it waits at most: answers that keep coming do not keep it for
/// good when one of them is never going to.
const FINISH_LIMIT: Duration = Duration::from_secs(60);
/// How long [`Platform::finish_with`] waits between calls of its hook.
const SERVE_SLICE: Duration = Duration::from_millis(2);
/// How long [`Platform::finish`] waits on work that may never end (a
/// browser running a page whose scripts never stop) from when it was
/// promised or last [renewed](Platform::renew): long enough for what was
/// just asked of it to show, short enough that a test's time passing is
/// not held by it.
pub const BUSY_WAIT: Duration = Duration::from_secs(5);

type Waker = Arc<dyn Fn() + Send + Sync>;

/// What answering threads share with the engine's side.
#[derive(Default)]
struct Signal {
    /// Bumped at least once for each answer sent, and for each [`Nudge`];
    /// [`Platform::finish`] and [`Platform::deliver_until`] sleep until it
    /// changes and never read it as a number.
    sent: Mutex<u64>,
    arrived: Condvar,
    waker: Mutex<Option<Waker>>,
    /// Answers the Engine thread sent while the inbox was full. Only that
    /// thread adds to it, once per [`Platform::expect`] it made itself, so
    /// it grows with the engine's own work and never with another
    /// thread's: senders elsewhere still wait for room.
    local: Mutex<Vec<Job>>,
}

impl Signal {
    fn count(&self) -> u64 {
        *self.sent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sent_one(&self) {
        *self.sent.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.arrived.notify_all();
    }

    fn wake(&self) {
        // Outside the lock: a waker may take its time.
        let waker = self
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(w) = waker {
            w();
        }
    }
}

/// A promise of one answer for the Engine thread. Made on the Engine
/// thread by [`Platform::expect`], sent to wherever the answer is made,
/// and kept with [`Reply::send`]. One dropped unkept still counts as
/// answered, so [`Platform::finish`] never waits for it.
pub struct Reply {
    post: Post,
    kept: bool,
    /// Its entry in [`Platform::promises`].
    id: u64,
}

/// An answer promised and not delivered yet, as [`Platform::promises`]
/// lists it: something that will wake the Engine thread.
#[derive(Clone, Debug)]
pub struct Promise {
    /// What is awaited (`fetch <url>`, `XmlListModel source`); `an answer`
    /// when whoever promised it did not say.
    pub what: Cow<'static, str>,
    /// The object it is for, when whoever promised it said.
    pub owner: Option<ObjectId>,
    /// When it was promised.
    pub since: Instant,
    /// Kept open for news that may never come (a screen reader that may
    /// ask), not for an answer under way: the application waits on it
    /// without anything being scheduled.
    pub standing: bool,
    /// Work that may never end (a browser running a page that never
    /// stops), not an answer: [`Platform::finish`] waits on it for
    /// [`BUSY_WAIT`] from [`Promise::since`], and no longer.
    pub busy: bool,
}

/// The way into the inbox, from any thread, as often as there is news.
/// Unlike a [`Reply`] it promises nothing, so [`Platform::finish`] does not
/// wait for it: a stream (a sensor's readings, the desktop's settings, a
/// camera's frames) has no last answer to wait for. Whoever posts a stream
/// keeps it bounded: a newer item replaces one whose job has not run yet,
/// so one job is in the inbox at most. Made by [`Platform::poster`].
#[derive(Clone)]
pub struct Post {
    tx: UiHandle<Job>,
    signal: Arc<Signal>,
    /// Where it was made: the one thread that drains the inbox.
    engine: ThreadId,
}

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reply").field("kept", &self.kept).finish()
    }
}

impl Reply {
    /// Hands `job` to the Engine thread, which runs it at its next frame.
    pub fn send(mut self, job: impl FnOnce(&Engine) + Send + 'static) {
        self.kept = true;
        let id = self.id;
        self.post.post(Box::new(move |e: &Engine| {
            Platform::of(e).answered(id);
            job(e);
        }));
    }
}

impl Reply {
    /// Lets the reply go unsent, for an answer the Engine thread has
    /// already stopped waiting for ([`Platform::cancel_request`]).
    fn abandon(mut self) {
        self.kept = true;
    }
}

/// Wakes [`Platform::deliver_until`] from any thread without sending
/// anything. Made by [`Platform::nudger`].
#[derive(Clone)]
pub struct Nudge(Arc<Signal>);

impl Nudge {
    pub fn nudge(&self) {
        self.0.sent_one();
    }
}

impl std::fmt::Debug for Nudge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Nudge").finish_non_exhaustive()
    }
}

/// A request [`Platform::request_cancellable`] sent, to cancel it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestId(u64);

impl std::fmt::Debug for Post {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Post").finish_non_exhaustive()
    }
}

impl Post {
    /// Hands `job` to the Engine thread, which runs it at its next frame.
    /// Off that thread it waits while the inbox is full; on it, it never
    /// waits.
    pub fn send(&self, job: impl FnOnce(&Engine) + Send + 'static) {
        self.post(Box::new(job));
    }

    pub(crate) fn post(&self, job: Job) {
        // Off the Engine thread waiting costs the UI nothing, and the frame
        // that drains wakes it. An error is only ever a gone engine, and
        // with it whoever wanted the answer.
        if std::thread::current().id() != self.engine {
            if self.tx.send_blocking(job).is_ok() {
                self.signal.sent_one();
            }
            return;
        }
        // On the Engine thread a full inbox would wait for itself. The
        // answer is not run here either: it may be dropped in the middle
        // of the engine's own work, and an answer runs at the next frame.
        let mut local = self
            .signal
            .local
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Behind what already waits there, so this thread's answers keep
        // their order.
        let job = if local.is_empty() {
            match self.tx.send(job) {
                Ok(()) => {
                    drop(local);
                    self.signal.sent_one();
                    return;
                }
                Err(SendError::Full(job)) => job,
                Err(SendError::Disconnected(_)) => return,
            }
        } else {
            job
        };
        if self.tx.is_closed() {
            return;
        }
        local.push(job);
        drop(local);
        self.signal.sent_one();
        self.signal.wake();
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        if !self.kept {
            let id = self.id;
            self.post
                .post(Box::new(move |e: &Engine| Platform::of(e).answered(id)));
        }
    }
}

/// What takes a drag from another application; true when a target took it.
pub(crate) type DropHandler = Rc<dyn Fn(&Engine, &ExternalDrag) -> Option<DropAction>>;

/// The platform services of one engine. See the module documentation.
pub struct Platform {
    inbox: UiInbox<Job>,
    tx: UiHandle<Job>,
    signal: Arc<Signal>,
    /// Answers promised and not delivered yet, by [`Reply::id`].
    promises: RefCell<HashMap<u64, Promise>>,
    next_promise: Cell<u64>,
    held: Cell<bool>,
    clipboard: RefCell<Rc<dyn ClipboardService>>,
    dialogs: RefCell<Rc<dyn DialogService>>,
    permissions: RefCell<Rc<dyn PermissionService>>,
    fetcher: RefCell<Arc<dyn Fetcher>>,
    /// Whether `XMLHttpRequest` reads local files: `QML_XHR_ALLOW_FILE_READ`.
    local_file_read: Cell<bool>,
    /// Where `fetch` reads and writes files: nowhere until the host says.
    file_grants: RefCell<crate::FileGrants>,
    open_url: RefCell<Rc<dyn OpenUrlService>>,
    badge: RefCell<Rc<dyn BadgeService>>,
    menu_bar: RefCell<Rc<dyn MenuBarService>>,
    toolbars: RefCell<Rc<dyn ToolbarService>>,
    sensors: RefCell<Rc<dyn SensorService>>,
    badge_number: Cell<u32>,
    env: RefCell<Rc<PathEnv>>,
    plugin_name: RefCell<Atom>,
    os: RefCell<Atom>,
    application: RefCell<Option<(String, String)>>,
    desktop_file_name: RefCell<Option<String>>,
    drop_handler: RefCell<Option<DropHandler>>,
    drag_out: RefCell<Option<Rc<dyn DragOutService>>>,
    pub(crate) external_drops: RefCell<crate::drop::ExternalDrops>,
    fetches: RefCell<HashMap<u64, FetchDone>>,
    // A parallel map to `fetches`, not one map of an enum: a request's
    // answer is a Response where a fetch's is bytes, and each delivery
    // stays statically typed instead of matching away a wrong variant.
    requests: RefCell<HashMap<u64, RequestDone>>,
    /// What stops each request that may be cancelled, with its entry in
    /// [`Platform::promises`], until its answer is delivered.
    cancels: RefCell<HashMap<u64, (Cancel, u64)>>,
    next_fetch: Cell<u64>,
    resources: RefCell<HashMap<String, Rc<[u8]>>>,
    /// Bytes held elsewhere (the files a pack carries, in the program or
    /// read once), copied for whoever reads one: the one copy is kept
    /// where it is.
    kept_resources: RefCell<HashMap<String, ljos_engine::ResourceBytes>>,
    /// Files a program keeps inside itself, where they are until it is
    /// built: one by its address, and a prefix naming a directory's.
    resource_files: RefCell<HashMap<String, PathBuf>>,
    resource_dirs: RefCell<Vec<(String, PathBuf)>>,
    /// Files laid over the program's own ([`Platform::lay_files_over`]).
    laid: RefCell<Option<Overlay>>,
    window_hooks: RefCell<Vec<WindowHook>>,
    application_icon: RefCell<Option<Icon>>,
    window_icons: RefCell<HashMap<ObjectId, Icon>>,
    /// Counts the changes to the icons, for a host to see that there are.
    icons_changed: Cell<u64>,
}

type WindowHook = Box<dyn FnMut(&Engine, Option<ObjectId>, &dyn NativeWindow)>;
type FetchDone = Box<dyn FnOnce(&Engine, Result<Vec<u8>, FetchError>)>;
type RequestDone = Box<dyn FnOnce(&Engine, Result<Response, FetchError>)>;

impl std::fmt::Debug for Platform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Platform")
            .field("pending", &self.pending())
            .field("held", &self.held.get())
            .field("plugin_name", &self.plugin_name.borrow())
            .field("os", &self.os.borrow())
            .finish_non_exhaustive()
    }
}

impl Default for Platform {
    fn default() -> Self {
        let signal = Arc::new(Signal::default());
        let hook = Arc::clone(&signal);
        // Counted as well as woken: a sender with a handle of its own (a
        // worker's answers) sends past `Post`, and what waits on the count
        // ([`Platform::finish`], [`Platform::deliver_until`]) still hears it.
        // A `Post` into an empty inbox is counted twice, here and by
        // itself: harmless, as the count is only watched for a change.
        let (inbox, tx) = UiInbox::channel_with_wake(
            INBOX,
            Arc::new(move || {
                hook.sent_one();
                hook.wake();
            }),
        );
        // An answer is a closure: there is no kind to tell apart.
        inbox.observe_as("platform", None);
        Platform {
            inbox,
            tx,
            signal,
            promises: RefCell::new(HashMap::new()),
            next_promise: Cell::new(0),
            held: Cell::new(false),
            clipboard: RefCell::new(Rc::new(MemoryClipboard::default())),
            dialogs: RefCell::new(Rc::new(NoSystemDialogs)),
            permissions: RefCell::new(Rc::new(UngatedPermissions)),
            fetcher: RefCell::new(Arc::new(NoNetwork)),
            local_file_read: Cell::new(
                std::env::var_os("QML_XHR_ALLOW_FILE_READ").is_some_and(|v| v == "1"),
            ),
            file_grants: RefCell::default(),
            open_url: RefCell::new(Rc::new(RecordedUrls::default())),
            badge: RefCell::new(Rc::new(RecordedBadge::default())),
            menu_bar: RefCell::new(Rc::new(RecordedMenuBar::default())),
            toolbars: RefCell::new(Rc::new(RecordedToolbars::default())),
            sensors: RefCell::new(Rc::new(NoSensors)),
            badge_number: Cell::new(0),
            env: RefCell::new(Rc::new(PathEnv::for_process())),
            // What a run without a window system is called (Qt.platform).
            plugin_name: RefCell::new(Atom::from("offscreen")),
            os: RefCell::new(Atom::from(crate::os())),
            application: RefCell::new(None),
            desktop_file_name: RefCell::new(None),
            drop_handler: RefCell::new(None),
            drag_out: RefCell::new(None),
            external_drops: RefCell::default(),
            fetches: RefCell::new(HashMap::new()),
            requests: RefCell::new(HashMap::new()),
            cancels: RefCell::new(HashMap::new()),
            next_fetch: Cell::new(0),
            resources: RefCell::new(HashMap::new()),
            kept_resources: RefCell::new(HashMap::new()),
            resource_files: RefCell::new(HashMap::new()),
            resource_dirs: RefCell::new(Vec::new()),
            laid: RefCell::new(None),
            window_hooks: RefCell::new(Vec::new()),
            application_icon: RefCell::new(None),
            window_icons: RefCell::new(HashMap::new()),
            icons_changed: Cell::new(0),
        }
    }
}

impl Platform {
    pub fn of(engine: &Engine) -> Rc<Platform> {
        engine.extension::<Platform>()
    }

    /// Promises an answer: what is sent through the [`Reply`] runs on the
    /// Engine thread at the next frame. [`Platform::expect_for`] says what
    /// it is and for whom.
    pub fn expect(&self) -> Reply {
        self.promise(Cow::Borrowed("an answer"), None, false, false)
    }

    /// [`Platform::expect`], saying what is awaited and the object it is
    /// for, as [`Platform::promises`] lists it.
    pub fn expect_for(&self, what: impl Into<Cow<'static, str>>, owner: Option<ObjectId>) -> Reply {
        self.promise(what.into(), owner, false, false)
    }

    /// A promise kept open for news that may never come, as a screen
    /// reader that may ask: [`Promise::standing`].
    pub fn expect_standing(&self, what: impl Into<Cow<'static, str>>) -> Reply {
        self.promise(what.into(), None, true, false)
    }

    /// A promise for work that may never end, as a browser's while a page
    /// runs: [`Promise::busy`]. Whoever holds it [renews](Platform::renew)
    /// it when it is asked for more.
    pub fn expect_busy(&self, what: impl Into<Cow<'static, str>>) -> Reply {
        self.promise(what.into(), None, false, true)
    }

    /// [`Platform::expect_busy`] for work last asked for at `since`: more
    /// of the same work, promised again after it settled, is waited on
    /// only for what is left of [`BUSY_WAIT`] from then, not afresh.
    pub fn expect_busy_since(&self, what: impl Into<Cow<'static, str>>, since: Instant) -> Reply {
        let reply = self.expect_busy(what);
        if let Some(p) = self.promises.borrow_mut().get_mut(&reply.id) {
            p.since = since.min(p.since);
        }
        reply
    }

    /// Waits on `reply` afresh, as a busy one is when its work was asked
    /// for again: [`Promise::since`] is now.
    pub fn renew(&self, reply: &Reply) {
        if let Some(p) = self.promises.borrow_mut().get_mut(&reply.id) {
            p.since = Instant::now();
        }
    }

    fn promise(
        &self,
        what: Cow<'static, str>,
        owner: Option<ObjectId>,
        standing: bool,
        busy: bool,
    ) -> Reply {
        let id = self.next_promise.get();
        self.next_promise.set(id + 1);
        self.promises.borrow_mut().insert(
            id,
            Promise {
                what,
                owner,
                since: Instant::now(),
                standing,
                busy,
            },
        );
        Reply {
            post: self.poster(),
            kept: false,
            id,
        }
    }

    /// The answers promised and not delivered yet, the oldest first.
    pub fn promises(&self) -> Vec<Promise> {
        let mut all: Vec<(u64, Promise)> = self
            .promises
            .borrow()
            .iter()
            .map(|(id, p)| (*id, p.clone()))
            .collect();
        all.sort_by_key(|(id, _)| *id);
        all.into_iter().map(|(_, p)| p).collect()
    }

    /// A way into the inbox for news that keeps coming. Made on the Engine
    /// thread.
    pub fn poster(&self) -> Post {
        Post {
            tx: self.tx.clone(),
            signal: Arc::clone(&self.signal),
            engine: std::thread::current().id(),
        }
    }

    /// The inbox itself, for a sender that waits on its own terms when it
    /// is full (a worker that stops while it waits) and promises nothing:
    /// what it sends runs on the Engine thread at the next frame, as a
    /// [`Post`]'s does, and is delivered by [`Platform::deliver`].
    pub fn handle(&self) -> UiHandle<Job> {
        self.tx.clone()
    }

    /// What tells [`Platform::deliver_until`] to look again, from any
    /// thread: work that ends without sending anything (a worker that
    /// comes to rest) is still news to whoever waits for it.
    pub fn nudger(&self) -> Nudge {
        Nudge(Arc::clone(&self.signal))
    }

    /// Delivers what arrives, held or not, as [`Platform::finish`] does,
    /// until `done` holds or `deadline` passes, sleeping between: true
    /// when `done` held. For a harness whose time passes while threads of
    /// the application work (a worker's script), so that they get that
    /// time and no more. Held answers are delivered too: a worker that
    /// says more than the inbox holds waits for room, and would wait out
    /// the whole time unheard. It wakes on every answer and every
    /// [`Nudge`], so nothing polls.
    pub fn deliver_until(
        &self,
        engine: &Engine,
        deadline: Instant,
        done: &mut dyn FnMut(&Engine) -> bool,
    ) -> bool {
        self.deliver_while(engine, &mut |e| (!done(e)).then_some(deadline))
    }

    /// [`Platform::deliver_until`] with a deadline `until` reads again
    /// after each delivery, as what was delivered may move it (a timer
    /// started for an answer): `None` once nothing is waited for. True
    /// when it said so, false when the deadline passed.
    pub fn deliver_while(
        &self,
        engine: &Engine,
        until: &mut dyn FnMut(&Engine) -> Option<Instant>,
    ) -> bool {
        loop {
            let seen = self.signal.count();
            self.deliver_now(engine);
            let Some(deadline) = until(engine) else {
                return true;
            };
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let sent = self
                .signal
                .sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let _ = self
                .signal
                .arrived
                .wait_timeout_while(sent, deadline - now, |n| *n == seen)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether nothing waits in the inbox to be delivered.
    pub fn is_drained(&self) -> bool {
        !self.has_arrived()
    }

    fn answered(&self, id: u64) {
        self.promises.borrow_mut().remove(&id);
    }

    /// Answers promised that have not been delivered.
    pub fn pending(&self) -> usize {
        self.promises.borrow().len()
    }

    /// The promises [`Platform::finish`] still waits on: every pending one
    /// but busy work promised or renewed [`BUSY_WAIT`] ago or longer.
    pub fn awaited(&self) -> usize {
        self.awaiting(Instant::now()).0
    }

    /// [`Platform::awaited`] at `now`, and when the first busy promise it
    /// counts stops being waited on.
    fn awaiting(&self, now: Instant) -> (usize, Option<Instant>) {
        let mut count = 0;
        let mut until: Option<Instant> = None;
        for p in self.promises.borrow().values() {
            if !p.busy {
                count += 1;
                continue;
            }
            let end = p.since + BUSY_WAIT;
            if end > now {
                count += 1;
                until = Some(until.map_or(end, |u| u.min(end)));
            }
        }
        (count, until)
    }

    /// Whether answers wait for a frame to deliver them.
    pub fn has_answers(&self) -> bool {
        !self.held.get() && self.has_arrived()
    }

    fn has_arrived(&self) -> bool {
        !self.inbox.is_empty()
            || !self
                .signal
                .local
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty()
    }

    /// Called when an answer arrives, from the thread that sent it. A host
    /// asks for a frame here.
    pub fn set_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
        *self
            .signal
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(waker));
        if self.has_arrived() {
            self.signal.wake();
        }
    }

    /// Keeps answers back until [`Platform::finish`]: a test sees the
    /// moment before they arrive, as a user would on a slow system.
    pub fn set_held(&self, held: bool) {
        self.held.set(held);
    }

    pub fn is_held(&self) -> bool {
        self.held.get()
    }

    /// Runs the answers that have arrived and returns how many there were.
    /// The scene calls it at the start of a frame; it never waits. A job
    /// that panics is reported through the engine's fault handler
    /// ([`Engine::turn`]); the rest still run.
    pub fn deliver(&self, engine: &Engine) -> usize {
        if self.held.get() {
            return 0;
        }
        self.deliver_now(engine)
    }

    fn deliver_now(&self, engine: &Engine) -> usize {
        let mut jobs = Vec::new();
        // Most passes find it empty, and a clock is not made for nothing.
        if !self.inbox.is_empty() {
            self.inbox
                .drain(DrainBudget::UNLIMITED, &SystemClock::new(), |j| {
                    jobs.push(j)
                });
        }
        // The Engine thread's own answers past the bound came after the
        // inbox filled.
        jobs.append(
            &mut self
                .signal
                .local
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        let count = jobs.len();
        // Each job is a turn of its own: one that panics is reported as a
        // fault and counts as done, and the jobs after it still run. A
        // job already answered its promise before its own code started.
        for job in jobs {
            engine.turn(None, || job(engine));
        }
        count
    }

    /// Waits until every promised answer has come back and runs them,
    /// held or not. For tests and harnesses: a UI thread that must stay
    /// responsive never calls it. Gives up, with a warning, after 10 s
    /// without an answer or 60 s in all. Busy work is waited on only for
    /// [`BUSY_WAIT`] ([`Platform::awaited`]), and its news delivered
    /// meanwhile. While it waits it runs, as a frame would, the engine's
    /// timers due when it began, and every timer armed while it waits, by
    /// the news it delivers or by the timers it runs, each once it is due:
    /// what they do may be what answers. Timers armed before it began that
    /// only come due as time passes while it waits are left for the next
    /// frame. A repeating `Timer` is one timer on every tick: started
    /// while it waits, it keeps ticking; started before, it ticks only if
    /// due when it began.
    pub fn finish(&self, engine: &Engine) {
        self.finish_waiting(engine, FINISH_TIMEOUT, FINISH_LIMIT, &mut || {});
    }

    /// [`Platform::finish`] that calls `between` on this thread every few
    /// milliseconds while it waits: a harness serves there what the
    /// outstanding answers wait on (a fake server it runs on this thread),
    /// which it could not while blocked.
    pub fn finish_with(&self, engine: &Engine, between: &mut dyn FnMut()) {
        self.finish_waiting(engine, SERVE_SLICE, FINISH_LIMIT, between);
    }

    fn finish_waiting(
        &self,
        engine: &Engine,
        slice: Duration,
        limit: Duration,
        between: &mut dyn FnMut(),
    ) {
        let started = Instant::now();
        let mut quiet = Duration::ZERO;
        // Busy work this finish waited on: if it is still under way when
        // waiting ends, the step goes on before it is done, and says so.
        let mut busy = Vec::new();
        // The engine's work due when waiting began, as the scheduler
        // rounds a deadline: what comes due later, on a clock that runs
        // on while this waits, is the next frame's, not this wait's.
        let due = engine.now().round_up_to(TIMER_GRANULARITY);
        // Timers first armed from here on are this wait's, at their own
        // deadline: the news it delivers asks for them, or the timers it
        // runs do, and a clock that runs on puts them after `due`. A
        // repeat keeps when its timer was first armed, so one from before
        // stays before.
        let first = engine.next_timer_id();
        loop {
            let seen = self.signal.count();
            self.deliver_now(engine);
            let now = Instant::now();
            self.busy_awaited(now, &mut busy);
            let (awaited, busy_until) = self.awaiting(now);
            if awaited == 0 {
                self.left_busy(engine, &busy, started);
                return;
            }
            // What the engine has due may be what answers: a page's news
            // that sends it elsewhere, the going handed on at once, ends
            // the old page's promise. A running app does that work at its
            // next frame while it waits, and so does this: what was due
            // when it began, and what was armed since, once that is due.
            // What it posts ends the wait below.
            let made = first..engine.next_timer_id();
            let by = engine.now().round_up_to(TIMER_GRANULARITY);
            engine.turn(None, || engine.advance_timers_made(due, made, by));
            between();
            // Not past the moment busy work stops being waited on: what is
            // left after it may already be answered. Nor past the moment
            // the next timer armed here comes due, which may answer too.
            let wait = busy_until.map_or(slice, |u| slice.min(u.saturating_duration_since(now)));
            let wait = engine
                .next_timer_made(first..engine.next_timer_id())
                .map_or(wait, |at| wait.min(at - engine.now()));
            let sent = self
                .signal
                .sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let (_sent, timeout) = self
                .signal
                .arrived
                .wait_timeout_while(sent, wait, |n| *n == seen)
                .unwrap_or_else(PoisonError::into_inner);
            quiet = if timeout.timed_out() {
                quiet + wait
            } else {
                Duration::ZERO
            };
            if quiet >= FINISH_TIMEOUT || started.elapsed() >= limit {
                engine.log(
                    LogLevel::Warning,
                    CATEGORY,
                    format!(
                        "gave up waiting for {} platform answer(s): {}",
                        self.awaited(),
                        self.awaited_names(Instant::now()),
                    ),
                );
                self.left_busy(engine, &busy, started);
                return;
            }
        }
    }

    /// What is still waited on at `now`, by what it is and whom it is
    /// for, oldest first: the cause of a step that went on without it.
    fn awaited_names(&self, now: Instant) -> String {
        let promises = self.promises.borrow();
        let mut awaited: Vec<_> = promises
            .values()
            .filter(|p| !p.busy || p.since + BUSY_WAIT > now)
            .collect();
        awaited.sort_by_key(|p| p.since);
        awaited
            .iter()
            .map(|p| match p.owner {
                Some(o) => format!("\"{}\" for {o:?}", p.what),
                None => format!("\"{}\"", p.what),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Adds to `ids` the busy promises waited on at `now`.
    fn busy_awaited(&self, now: Instant, ids: &mut Vec<u64>) {
        for (id, p) in self.promises.borrow().iter() {
            if p.busy && p.since + BUSY_WAIT > now && !ids.contains(id) {
                ids.push(*id);
            }
        }
    }

    /// Names each of `ids` still promised and no longer waited on: busy
    /// work [`Platform::finish`] stopped waiting for at [`BUSY_WAIT`],
    /// though it had not settled. What follows may come before that work
    /// was done (a page that had not answered yet on a slow machine), and
    /// the log says why.
    fn left_busy(&self, engine: &Engine, ids: &[u64], started: Instant) {
        let now = Instant::now();
        let left: Vec<String> = {
            let promises = self.promises.borrow();
            let mut left: Vec<_> = ids
                .iter()
                .filter_map(|id| promises.get(id))
                .filter(|p| p.since + BUSY_WAIT <= now)
                .collect();
            left.sort_by_key(|p| p.since);
            left.iter()
                .map(|p| {
                    let owner = p.owner.map(|o| format!(" for {o:?}")).unwrap_or_default();
                    format!(
                        "stopped waiting for busy work \"{}\"{owner} after {:.1} s: \
                         still under way {:.1} s after it was promised or last asked \
                         for more (the bound is {} s), so what follows may come \
                         before it is done",
                        p.what,
                        now.duration_since(started).as_secs_f64(),
                        now.duration_since(p.since).as_secs_f64(),
                        BUSY_WAIT.as_secs_f64(),
                    )
                })
                .collect()
        };
        for message in left {
            engine.log(LogLevel::Warning, CATEGORY, message);
        }
    }

    pub fn clipboard(&self) -> Rc<dyn ClipboardService> {
        Rc::clone(&self.clipboard.borrow())
    }

    pub fn set_clipboard(&self, service: Rc<dyn ClipboardService>) {
        *self.clipboard.borrow_mut() = service;
    }

    pub fn dialogs(&self) -> Rc<dyn DialogService> {
        Rc::clone(&self.dialogs.borrow())
    }

    pub fn set_dialogs(&self, service: Rc<dyn DialogService>) {
        *self.dialogs.borrow_mut() = service;
    }

    pub fn permissions(&self) -> Rc<dyn PermissionService> {
        Rc::clone(&self.permissions.borrow())
    }

    /// The system's guard over the camera, the microphone and the rest.
    /// Objects made before it was installed keep the status they read.
    pub fn set_permissions(&self, service: Rc<dyn PermissionService>) {
        *self.permissions.borrow_mut() = service;
    }

    /// Whether `XMLHttpRequest` reads local files.
    pub fn local_file_read(&self) -> bool {
        self.local_file_read.get()
    }

    /// Says whether `XMLHttpRequest` reads local files, as
    /// `QML_XHR_ALLOW_FILE_READ` said when the engine started.
    pub fn set_local_file_read(&self, on: bool) {
        self.local_file_read.set(on);
    }

    /// Lets a script's `fetch` read or write the files of `scope`
    /// (`ljos run --allow-read`, `--allow-write`). A host says this before
    /// the application runs; what it was let, it is let for the run. The
    /// program's own files it reads anyway. `XMLHttpRequest`'s reads keep
    /// to [`Platform::local_file_read`], as Qt's do.
    pub fn allow_files(&self, access: crate::FileAccess, scope: crate::FileScope) {
        self.file_grants.borrow_mut().allow(access, scope);
    }

    /// Where a script's `fetch` may read and write files.
    pub fn file_grants(&self) -> crate::FileGrants {
        self.file_grants.borrow().clone()
    }

    /// The installed fetcher, for work that fetches on a thread of its
    /// own rather than through [`Platform::fetch`].
    pub fn fetcher(&self) -> Arc<dyn Fetcher> {
        Arc::clone(&self.fetcher.borrow())
    }

    pub fn set_fetcher(&self, fetcher: Arc<dyn Fetcher>) {
        *self.fetcher.borrow_mut() = fetcher;
    }

    /// What opens a URL in the user's application for it. Until a host
    /// installs one it is a [`RecordedUrls`], which opens nothing.
    pub fn open_url(&self) -> Rc<dyn OpenUrlService> {
        Rc::clone(&self.open_url.borrow())
    }

    pub fn set_open_url(&self, service: Rc<dyn OpenUrlService>) {
        *self.open_url.borrow_mut() = service;
    }

    /// Shows `count` on the application's icon, as
    /// `QGuiApplication::setBadgeNumber` does; 0 clears it. Where the
    /// desktop has no badge the count is only kept.
    pub fn set_badge_number(&self, count: u32) {
        self.badge_number.set(count);
        let service = Rc::clone(&self.badge.borrow());
        service.show(count);
    }

    /// The count last set with [`Platform::set_badge_number`]; 0 when
    /// there is no badge.
    pub fn badge_number(&self) -> u32 {
        self.badge_number.get()
    }

    /// What shows the badge. Until a host installs one it is a
    /// [`RecordedBadge`], which shows nothing.
    pub fn badge(&self) -> Rc<dyn BadgeService> {
        Rc::clone(&self.badge.borrow())
    }

    /// Installs what shows the badge, and shows it the count already set,
    /// so a count set before the host started is not lost.
    pub fn set_badge(&self, service: Rc<dyn BadgeService>) {
        *self.badge.borrow_mut() = Rc::clone(&service);
        let count = self.badge_number.get();
        if count != 0 {
            service.show(count);
        }
    }

    /// What shows the system's menu bar. Until a host installs one it is a
    /// [`RecordedMenuBar`] that says the system has none, and a `MenuBar`
    /// is in its window.
    pub fn menu_bar(&self) -> Rc<dyn MenuBarService> {
        Rc::clone(&self.menu_bar.borrow())
    }

    /// Installs what shows the system's menu bar. A `MenuBar` asks when it
    /// is made, so a host installs it before the QML is loaded.
    pub fn set_menu_bar(&self, service: Rc<dyn MenuBarService>) {
        *self.menu_bar.borrow_mut() = service;
    }

    /// What shows the system's toolbars. Until a host installs one it is a
    /// [`RecordedToolbars`] that says the system has none, and a `ToolBar`
    /// is drawn in its window.
    pub fn toolbars(&self) -> Rc<dyn ToolbarService> {
        Rc::clone(&self.toolbars.borrow())
    }

    /// Installs what shows the system's toolbars. A `ToolBar` asks when it
    /// is complete, so a host installs it before the QML is loaded.
    pub fn set_toolbars(&self, service: Rc<dyn ToolbarService>) {
        *self.toolbars.borrow_mut() = service;
    }

    /// Calls `hook` with each window the host opens for the application,
    /// as it opens it and before anything is drawn into it: the QML
    /// `Window` it is for (`None` for the window a host gives a root that
    /// is a plain item) and the platform's window, for what only the
    /// platform's own API does. A window the host opens again in another's
    /// place (one whose colour stops or starts letting what is behind it
    /// through) is handed over again. Hooks run in the order they were
    /// given; a host without native windows calls none.
    pub fn on_native_window(
        &self,
        hook: impl FnMut(&Engine, Option<ObjectId>, &dyn NativeWindow) + 'static,
    ) {
        self.window_hooks.borrow_mut().push(Box::new(hook));
    }

    /// For a host: hands a window it has just opened to the application's
    /// hooks ([`Platform::on_native_window`]).
    pub fn native_window_opened(
        &self,
        engine: &Engine,
        window: Option<ObjectId>,
        native: &dyn NativeWindow,
    ) {
        // Out of the cell while they run, so that a hook may add another.
        let mut hooks = std::mem::take(&mut *self.window_hooks.borrow_mut());
        for hook in &mut hooks {
            hook(engine, window, native);
        }
        let mut kept = self.window_hooks.borrow_mut();
        hooks.append(&mut kept);
        *kept = hooks;
    }

    /// What reads the device's sensors. Until a host installs one it is
    /// [`NoSensors`]: a desktop without any, where no sensor starts.
    pub fn sensors(&self) -> Rc<dyn SensorService> {
        Rc::clone(&self.sensors.borrow())
    }

    /// Sensors made before it was installed keep the backend they found;
    /// one started afterwards asks this one.
    pub fn set_sensors(&self, service: Rc<dyn SensorService>) {
        *self.sensors.borrow_mut() = service;
    }

    /// Where the user's directories are.
    pub fn env(&self) -> Rc<PathEnv> {
        Rc::clone(&self.env.borrow())
    }

    pub fn set_env(&self, env: PathEnv) {
        *self.env.borrow_mut() = Rc::new(env);
    }

    /// `Qt.platform.pluginName`: the window system the application shows
    /// its windows with. A host with windows says which.
    pub fn plugin_name(&self) -> Atom {
        self.plugin_name.borrow().clone()
    }

    pub fn set_plugin_name(&self, name: &str) {
        *self.plugin_name.borrow_mut() = Atom::from(name);
    }

    /// `Qt.platform.os`: the system the application runs on, named as Qt
    /// names it (`osx`, `linux`, `windows`). The one it was built for
    /// unless a test or a render says another, to see a scene as it is on
    /// that system.
    pub fn os(&self) -> Atom {
        self.os.borrow().clone()
    }

    /// Names the system `Qt.platform.os` says. It is read when the first
    /// script runs, so it is said before any QML is loaded; said later, it
    /// changes nothing the application sees: [`crate::set_os`] says it to
    /// scripts already running.
    pub fn set_os(&self, name: &str) {
        *self.os.borrow_mut() = Atom::from(name);
    }

    /// Names the application for where its settings and data go, for a
    /// host that knows them before any QML sets `Qt.application`.
    pub fn set_application(&self, organization: &str, name: &str) {
        *self.application.borrow_mut() = Some((organization.to_owned(), name.to_owned()));
    }

    /// The organization and the application, as the host or
    /// `Qt.application` gives them; the program's name when neither does.
    pub fn application(&self, engine: &Engine) -> (String, String) {
        if let Some(names) = self.application.borrow().clone() {
            return names;
        }
        let read = |what: &str| {
            let src = format!(
                "(typeof Qt === 'object' && Qt.application && Qt.application.{what}) || ''"
            );
            engine
                .untrack(|| engine.eval_js(&src))
                .map(|v| v.to_js_string().to_string())
                .unwrap_or_default()
        };
        let organization = read("organization");
        let mut name = read("name");
        if name.is_empty() {
            name = program_name();
        }
        (organization, name)
    }

    /// Names the application's desktop entry, as
    /// `QGuiApplication::setDesktopFileName` does: the base name of its
    /// `.desktop` file (`org.example.Notes`), by which the desktop finds
    /// its icon, groups its windows and shows its badge. A trailing
    /// `.desktop` is dropped.
    pub fn set_desktop_file_name(&self, name: &str) {
        let name = name.strip_suffix(".desktop").unwrap_or(name);
        *self.desktop_file_name.borrow_mut() = Some(name.to_owned());
    }

    /// The base name of the application's desktop entry: what
    /// [`Platform::set_desktop_file_name`] gave, or the program's file
    /// name without its extension. The shell gives it to every window as
    /// its Wayland app id and X11 class.
    pub fn desktop_file_name(&self) -> String {
        if let Some(name) = self.desktop_file_name.borrow().clone() {
            return name;
        }
        program_name()
    }

    /// Gives the application an icon of its own, for the desktop to show
    /// for it and for each of its windows that has none of its own
    /// ([`Platform::set_window_icon`]): the Dock's on macOS, the task
    /// bar's and the title bar's on Windows and X11, and on Wayland the
    /// one a compositor with `xdg-toplevel-icon-v1` shows. Without one the
    /// desktop finds the icon by the desktop entry
    /// ([`Platform::desktop_file_name`]), or by the bundle on macOS.
    /// `None` gives that back.
    pub fn set_application_icon(&self, icon: Option<Icon>) {
        *self.application_icon.borrow_mut() = icon;
        self.icons_changed.set(self.icons_changed.get() + 1);
    }

    /// The icon [`Platform::set_application_icon`] gave.
    pub fn application_icon(&self) -> Option<Icon> {
        self.application_icon.borrow().clone()
    }

    /// Gives the QML `Window` `window` an icon of its own, in place of the
    /// application's; `None` gives it the application's again. Kept
    /// while the window is hidden, and for a window that is not open yet.
    pub fn set_window_icon(&self, window: ObjectId, icon: Option<Icon>) {
        let mut icons = self.window_icons.borrow_mut();
        match icon {
            Some(icon) => icons.insert(window, icon),
            None => icons.remove(&window),
        };
        self.icons_changed.set(self.icons_changed.get() + 1);
    }

    /// The icon the window shows: its own, or else the application's.
    /// `window` is `None` for the window a host gives a root that is a
    /// plain item.
    pub fn window_icon(&self, window: Option<ObjectId>) -> Option<Icon> {
        window
            .and_then(|w| self.window_icons.borrow().get(&w).cloned())
            .or_else(|| self.application_icon())
    }

    /// Changes with every icon given: a host compares it with the one it
    /// last saw to know whether to show the icons again.
    pub fn icons_changed(&self) -> u64 {
        self.icons_changed.get()
    }

    /// Who hears of drags from other applications: the drag-and-drop of
    /// `ljos_quick` installs itself here. It returns the action the target
    /// under the drag takes it with, or took the drop with.
    pub fn set_drop_handler(
        &self,
        handler: impl Fn(&Engine, &ExternalDrag) -> Option<DropAction> + 'static,
    ) {
        *self.drop_handler.borrow_mut() = Some(Rc::new(handler));
    }

    pub(crate) fn drop_handler(&self) -> Option<DropHandler> {
        self.drop_handler.borrow().clone()
    }

    /// The host's window system carries drags out of the application
    /// (`None`: it does not, and they stay in the window).
    pub fn set_drag_out(&self, service: Option<Rc<dyn DragOutService>>) {
        *self.drag_out.borrow_mut() = service;
    }

    /// The way drags leave the application, when the host has one.
    pub fn drag_out(&self) -> Option<Rc<dyn DragOutService>> {
        self.drag_out.borrow().clone()
    }

    /// Gives `url` these bytes instead of what a file or the network has:
    /// for resources compiled into a binary, and for harnesses.
    pub fn register_resource(&self, url: &str, bytes: impl Into<Rc<[u8]>>) {
        self.resources
            .borrow_mut()
            .insert(url.to_owned(), bytes.into());
    }

    /// [`register_resource`](Self::register_resource) of bytes held
    /// elsewhere (a file a pack carries), copied only when one is read: a
    /// file is read once or twice where it is loaded, and a pack's are
    /// many and mostly never read.
    pub fn register_kept_resource(&self, url: &str, bytes: impl Into<ljos_engine::ResourceBytes>) {
        self.kept_resources
            .borrow_mut()
            .insert(url.to_owned(), bytes.into());
    }

    /// The bytes registered for `url`, if any. None for a URL files laid
    /// over the program's answer ([`Platform::lay_files_over`]): what
    /// they say of it is [`Platform::file_of`]'s.
    pub fn resource(&self, url: &str) -> Option<Rc<[u8]>> {
        if self.laid_over(url).is_some() {
            return None;
        }
        if let Some(bytes) = self.resources.borrow().get(url) {
            return Some(Rc::clone(bytes));
        }
        self.kept_resources
            .borrow()
            .get(url)
            .map(|b| Rc::from(&**b))
    }

    /// Makes `url` name the file at `path`: a file the program keeps
    /// inside itself once built, run from where the build would take it.
    pub fn register_resource_file(&self, url: &str, path: impl Into<PathBuf>) {
        self.resource_files
            .borrow_mut()
            .insert(url.to_owned(), path.into());
    }

    /// Makes every URL under `prefix` (`qrc:/qt/qml/Shapes/`) name the file
    /// at the same place under `dir`.
    pub fn mount_resources(&self, prefix: &str, dir: impl Into<PathBuf>) {
        let mut prefix = prefix.to_owned();
        if !prefix.ends_with('/') {
            prefix.push('/');
        }
        self.resource_dirs.borrow_mut().push((prefix, dir.into()));
    }

    /// Lays files over the program's own (None: takes them away): a URL
    /// `overlay` answers names what it says, over the bytes or the file
    /// registered for it and over the disk, until it answers None again.
    /// For files a program's user changes it with, beside the QML they
    /// keep over the program's; a URL it refuses names nothing. Asked on
    /// every load of a URL, so it answers from what it already knows or
    /// from one look at the disk.
    pub fn lay_files_over(&self, overlay: Option<Overlay>) {
        *self.laid.borrow_mut() = overlay;
    }

    /// What lays files over the program's own, if anything does.
    pub fn overlay(&self) -> Option<Overlay> {
        self.laid.borrow().clone()
    }

    /// What the files laid over the program's say of `url`; None where
    /// they say nothing, and the program's own stands.
    pub fn laid_over(&self, url: &str) -> Option<Laid> {
        let overlay = self.laid.borrow().clone()?;
        overlay(url)
    }

    /// The file [`Platform::register_resource_file`] or
    /// [`Platform::mount_resources`] gives `url`. These are the program's own
    /// files, so no sandbox applies; a URL that climbs out of its directory
    /// names nothing. A path to show or to watch, read through
    /// [`Platform::mounted_opener`].
    pub fn mounted_file(&self, url: &str) -> Option<PathBuf> {
        match self.laid_over(url) {
            Some(laid) => laid.file(),
            None => self.own_mounted_file(url),
        }
    }

    /// As [`Platform::mounted_file`], beneath the files laid over the
    /// program's: for a caller that asked [`Platform::laid_over`] already.
    pub fn own_mounted_file(&self, url: &str) -> Option<PathBuf> {
        if let Some(path) = self.resource_files.borrow().get(url) {
            return Some(path.clone());
        }
        mounted(&self.resource_dirs.borrow(), url)
    }

    /// The local file `url` names: a program's own file, a `file:` URL or a
    /// plain path, as this run's sandbox sees it. `None` for any other URL.
    /// A path to show or to watch: a laid file's may be swapped for a link
    /// after it was looked up, so it is read through [`Platform::opener_of`].
    pub fn file_of(&self, url: &str) -> Option<PathBuf> {
        match self.laid_over(url) {
            Some(laid) => laid.file(),
            None => self.own_file_of(url),
        }
    }

    /// As [`Platform::file_of`], beneath the files laid over the program's:
    /// where a file is written, which a laid file never is.
    pub fn own_file_of(&self, url: &str) -> Option<PathBuf> {
        self.own_mounted_file(url)
            .or_else(|| ljos_engine::url_path(url).and_then(|p| self.env().real(&p).ok()))
    }

    /// How [`Platform::file_of`]'s file is opened, on any thread; None where
    /// `url` names no local file. One laid over the program's is opened
    /// through its [`LaidFile::open`], which checks where it is once it is
    /// open, and one refused fails to open. What reads a file reads it
    /// through this, never by [`Platform::file_of`]'s path.
    pub fn opener_of(&self, url: &str) -> Option<Opener> {
        match self.laid_over(url) {
            Some(laid) => Some(laid.opener()),
            None => self.own_file_of(url).map(opener_at),
        }
    }

    /// As [`Platform::opener_of`], for [`Platform::mounted_file`]'s file.
    pub fn mounted_opener(&self, url: &str) -> Option<Opener> {
        match self.laid_over(url) {
            Some(laid) => Some(laid.opener()),
            None => self.own_mounted_file(url).map(opener_at),
        }
    }

    /// [`Platform::opener_of`]'s file, open for reading. Anything but a
    /// regular file is an error, and is not waited for.
    pub fn open_file_of(&self, url: &str) -> Option<std::io::Result<std::fs::File>> {
        self.opener_of(url).map(|open| open())
    }

    /// Fetches `url` on a thread of its own; `done` runs on the Engine
    /// thread with the bytes or why there are none.
    pub fn fetch(
        &self,
        url: &str,
        done: impl FnOnce(&Engine, Result<Vec<u8>, FetchError>) + 'static,
    ) {
        self.fetch_for(None, url, done);
    }

    /// [`Platform::fetch`] for `owner`, as [`Platform::promises`] lists it.
    pub fn fetch_for(
        &self,
        owner: Option<ObjectId>,
        url: &str,
        done: impl FnOnce(&Engine, Result<Vec<u8>, FetchError>) + 'static,
    ) {
        let id = self.next_fetch_id();
        self.fetches.borrow_mut().insert(id, Box::new(done));
        let reply = self.expect_for(format!("fetch {url}"), owner);
        let fetcher = Arc::clone(&self.fetcher.borrow());
        let url = url.to_owned();
        let spawned = std::thread::Builder::new()
            .name("ljos-fetch".to_owned())
            .spawn(move || {
                let result = fetcher.fetch(&url);
                reply.send(move |e| {
                    let done = Platform::of(e).fetches.borrow_mut().remove(&id);
                    if let Some(done) = done {
                        done(e, result);
                    }
                });
            });
        if let Err(err) = spawned {
            // The Reply went down with the closure, which counts it.
            let failed = FetchError::Failed(format!("no thread to fetch with: {err}"));
            if let Some(done) = self.fetches.borrow_mut().remove(&id) {
                self.fail_later(done, failed);
            }
        }
    }

    /// Sends `request` on a thread of its own; `done` runs on the Engine
    /// thread with the response or why there is none. [`Platform::fetch`]
    /// for a plain read; this where the method, headers, body or status
    /// matter.
    pub fn request(
        &self,
        request: Request,
        done: impl FnOnce(&Engine, Result<Response, FetchError>) + 'static,
    ) {
        let label = format!("{} {}", request.method, request.url);
        let fetcher = Arc::clone(&self.fetcher.borrow());
        self.on_thread(label, move || fetcher.request(&request), done);
    }

    /// [`Platform::request`] that [`Platform::cancel_request`] can stop:
    /// what a script's `fetch` with an `AbortSignal` sends.
    pub fn request_cancellable(
        &self,
        request: Request,
        done: impl FnOnce(&Engine, Result<Response, FetchError>) + 'static,
    ) -> RequestId {
        let label = format!("{} {}", request.method, request.url);
        let fetcher = Arc::clone(&self.fetcher.borrow());
        let cancel = Cancel::new();
        let token = cancel.clone();
        let work = move || fetcher.request_cancellable(&request, &token);
        RequestId(self.spawn_request(label, Some(cancel), work, done))
    }

    /// [`Platform::request_cancellable`] for a local file: the program's
    /// own, or one a `file:` URL names, read and written where
    /// [`Platform::allow_files`] lets. A URL a server answers is given back.
    pub(crate) fn request_file(
        &self,
        request: Request,
        done: impl FnOnce(&Engine, Result<Response, FetchError>) + 'static,
    ) -> Result<RequestId, Request> {
        let Some(target) = crate::file_access::target(self, &request.url) else {
            return Err(request);
        };
        let label = format!("{} {}", request.method, request.url);
        let grants = self.file_grants();
        let env = PathEnv::clone(&self.env());
        // A file is read in one go, so there is no read to stop at; a
        // cancelled one is answered to nobody. A write or removal looks at
        // it before it changes the disk.
        let cancel = Cancel::new();
        let token = cancel.clone();
        let work = move || crate::file_access::serve(&request, target, &grants, &env, &token);
        Ok(RequestId(self.spawn_request(
            label,
            Some(cancel),
            work,
            done,
        )))
    }

    /// Stops a request [`Platform::request_cancellable`] sent: its `done`
    /// never runs, nothing waits for its answer any more, and its thread
    /// stops at its next read. A request already answered is left as it is.
    pub fn cancel_request(&self, id: RequestId) {
        let Some((cancel, promise)) = self.cancels.borrow_mut().remove(&id.0) else {
            return;
        };
        cancel.cancel();
        // Dropped outside the borrow: what `done` holds may be anything.
        let done = self.requests.borrow_mut().remove(&id.0);
        drop(done);
        self.answered(promise);
    }

    /// Runs `work` on a thread of its own and gives `done` its answer on
    /// the Engine thread; `label` is what [`Platform::promises`] says.
    pub(crate) fn on_thread(
        &self,
        label: String,
        work: impl FnOnce() -> Result<Response, FetchError> + Send + 'static,
        done: impl FnOnce(&Engine, Result<Response, FetchError>) + 'static,
    ) {
        self.spawn_request(label, None, work, done);
    }

    fn spawn_request(
        &self,
        label: String,
        cancel: Option<Cancel>,
        work: impl FnOnce() -> Result<Response, FetchError> + Send + 'static,
        done: impl FnOnce(&Engine, Result<Response, FetchError>) + 'static,
    ) -> u64 {
        let id = self.next_fetch_id();
        self.requests.borrow_mut().insert(id, Box::new(done));
        let reply = self.expect_for(label, None);
        if let Some(cancel) = &cancel {
            self.cancels
                .borrow_mut()
                .insert(id, (cancel.clone(), reply.id));
        }
        let spawned = std::thread::Builder::new()
            .name("ljos-request".to_owned())
            .spawn(move || {
                let result = work();
                // Cancelled, the Engine thread has already stopped waiting
                // for this answer: sending it would only wake it for nothing.
                if cancel.as_ref().is_some_and(Cancel::is_cancelled) {
                    reply.abandon();
                    return;
                }
                reply.send(move |e| {
                    let platform = Platform::of(e);
                    platform.cancels.borrow_mut().remove(&id);
                    let done = platform.requests.borrow_mut().remove(&id);
                    if let Some(done) = done {
                        done(e, result);
                    }
                });
            });
        if let Err(err) = spawned {
            // The Reply went down with the closure, which counts it.
            self.cancels.borrow_mut().remove(&id);
            let failed = FetchError::Failed(format!("no thread to fetch with: {err}"));
            if let Some(done) = self.requests.borrow_mut().remove(&id) {
                self.fail_request_later(done, failed);
            }
        }
        id
    }

    /// A key for a fetch or request waiting for its answer.
    fn next_fetch_id(&self) -> u64 {
        let id = self.next_fetch.get();
        self.next_fetch.set(id + 1);
        id
    }

    fn fail_request_later(&self, done: RequestDone, error: FetchError) {
        // Not now: whoever asked is still in the middle of asking.
        let id = self.next_fetch_id();
        self.requests.borrow_mut().insert(id, done);
        self.expect().send(move |e| {
            let done = Platform::of(e).requests.borrow_mut().remove(&id);
            if let Some(done) = done {
                done(e, Err(error));
            }
        });
    }

    fn fail_later(&self, done: FetchDone, error: FetchError) {
        // Not now: whoever asked is still in the middle of asking.
        let id = self.next_fetch_id();
        self.fetches.borrow_mut().insert(id, done);
        self.expect().send(move |e| {
            let done = Platform::of(e).fetches.borrow_mut().remove(&id);
            if let Some(done) = done {
                done(e, Err(error));
            }
        });
    }
}

/// What an application is called before anything names it: the
/// program's file name without its extension. On Android every
/// application is the system's `app_process64`, which the system then
/// names by the application's id: that name is the application's.
pub fn program_name() -> String {
    #[cfg(target_os = "android")]
    if let Some(id) = std::fs::read("/proc/self/cmdline")
        .ok()
        .and_then(|cmdline| process_name(&cmdline))
    {
        return id;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "ljos".to_owned())
}

/// The application's id in the name Android gives its process
/// (`/proc/self/cmdline`): `dev.ljos.app`, or `dev.ljos.app:sync` for a
/// process of its own the application runs. `None` before the system named
/// it, while it is still the program's path.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn process_name(cmdline: &[u8]) -> Option<String> {
    let first = cmdline.split(|b| *b == 0).next()?;
    let name = std::str::from_utf8(first).ok()?;
    let id = name.split(':').next()?;
    (!id.is_empty() && !id.contains('/')).then(|| id.to_owned())
}

/// The nearest object `obj` is declared in, itself first, that is an
/// `Item`: what a drawn dialog shows over.
pub(crate) fn item_of(engine: &Engine, obj: ObjectId) -> Option<ObjectId> {
    let mut at = Some(obj);
    while let Some(o) = at {
        if engine.meta_of(o).is_some_and(|m| m.inherits_name("Item")) {
            return Some(o);
        }
        at = engine.owner(o);
    }
    None
}

/// What files laid over a program's own say of a URL
/// ([`Platform::lay_files_over`]).
#[derive(Debug, Clone)]
pub enum Laid {
    /// The URL names this file, over whatever else it named.
    File(LaidFile),
    /// The URL names nothing: what lies over it was refused (and told).
    Refused,
}

impl Laid {
    /// The file it names, if any: where it was when it was looked up.
    /// What reads it reads it through [`LaidFile::open`], which checks
    /// where it is once it is open.
    #[must_use]
    pub fn file(self) -> Option<PathBuf> {
        match self {
            Self::File(file) => Some(file.path),
            Self::Refused => None,
        }
    }

    #[must_use]
    pub fn is_refused(&self) -> bool {
        matches!(self, Self::Refused)
    }

    /// How it is opened: through the file's checked opener, or, refused,
    /// not at all.
    #[must_use]
    pub fn opener(self) -> Opener {
        match self {
            Self::File(file) => file.open,
            Self::Refused => Arc::new(|| {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "refused",
                ))
            }),
        }
    }
}

/// Opens the program's own file at `path`, refusing anything but a
/// regular file before it is opened: a pipe opened waits for a writer.
fn opener_at(path: PathBuf) -> Opener {
    Arc::new(move || {
        if !std::fs::metadata(&path)?.is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "not a file",
            ));
        }
        std::fs::File::open(&path)
    })
}

/// A file laid over a program's own: where it is, and how it is opened.
/// Its opener checks where the open file really is, so a link swapped in
/// after it was looked up is not read; a read on any thread.
#[derive(Clone)]
pub struct LaidFile {
    path: PathBuf,
    open: Opener,
}

/// Opens a laid file, checked: [`LaidFile::new`].
pub type Opener = Arc<dyn Fn() -> std::io::Result<std::fs::File> + Send + Sync>;

impl LaidFile {
    /// The file at `path` (links resolved), which `open` opens and checks.
    pub fn new(path: impl Into<PathBuf>, open: Opener) -> Self {
        Self {
            path: path.into(),
            open,
        }
    }

    #[must_use]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// The file, open, once its opener found it where it may be.
    pub fn open(&self) -> std::io::Result<std::fs::File> {
        (self.open)()
    }

    /// Its bytes, read from [`LaidFile::open`]'s file.
    pub fn read(&self) -> std::io::Result<Vec<u8>> {
        use std::io::Read as _;
        let mut bytes = Vec::new();
        self.open()?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

impl std::fmt::Debug for LaidFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LaidFile").field(&self.path).finish()
    }
}

/// What lays files over a program's own: asked of a URL, on the UI thread.
pub type Overlay = Rc<dyn Fn(&str) -> Option<Laid>>;

/// The file under the longest of `dirs`' prefixes that `url` starts with,
/// if the rest of `url` stays inside that directory.
pub fn mounted(dirs: &[(String, PathBuf)], url: &str) -> Option<PathBuf> {
    let url = url.split(['?', '#']).next().unwrap_or(url);
    let (prefix, dir) = dirs
        .iter()
        .filter(|(prefix, _)| url.starts_with(prefix.as_str()))
        .max_by_key(|(prefix, _)| prefix.len())?;
    let rest = &url[prefix.len()..];
    (!rest.is_empty() && !rest.split('/').any(|part| part == "..")).then(|| dir.join(rest))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use super::*;
    use crate::fetch::Method;

    #[test]
    fn an_android_process_is_named_by_the_applications_id() {
        assert_eq!(
            process_name(b"dev.ljos.scenarios\0").as_deref(),
            Some("dev.ljos.scenarios")
        );
        assert_eq!(
            process_name(b"dev.ljos.scenarios:sync\0").as_deref(),
            Some("dev.ljos.scenarios")
        );
        // Before the system names it, the process is still the program.
        assert_eq!(process_name(b"/system/bin/app_process64\0-Xzygote\0"), None);
        assert_eq!(process_name(b""), None);
    }

    #[test]
    fn a_steady_stream_of_signals_does_not_hold_finish_up() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let _never = platform.promise("never answered".into(), None, false, false);
        let started = Instant::now();
        let signal = Arc::clone(&platform.signal);
        platform.finish_waiting(&engine, SERVE_SLICE, Duration::from_millis(50), &mut || {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "the stream is still holding finish up"
            );
            signal.sent_one();
        });
        assert_eq!(platform.pending(), 1);
        assert!(engine.take_log().iter().any(|e| {
            e.message
                .contains("gave up waiting for 1 platform answer(s): \"never answered\"")
        }));
    }

    #[test]
    fn work_due_now_that_answers_is_done_and_not_waited_for() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        // The answer is in the engine's own hands, due at once, as a page
        // the app was told to leave and is going from at its next turn.
        // A test's clock, which stands while finish waits.
        engine.set_clock(Rc::new(ljos_runtime::VirtualClock::starting_at(
            ljos_runtime::Time::from_millis(40),
        )));
        let reply = platform.expect_for("the page left", None);
        engine.call_at(engine.now(), move |_| drop(reply));
        let started = Instant::now();
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(
            started.elapsed() < FINISH_TIMEOUT,
            "finish waited {:?} for work it had due",
            started.elapsed()
        );
        let log = engine.take_log();
        assert!(log.is_empty(), "{log:?}");
    }

    #[test]
    fn work_that_comes_due_while_finish_waits_is_left_for_later() {
        // A clock that runs on while finish waits, moved by the test.
        let engine = Engine::new();
        let clock = ljos_runtime::VirtualClock::starting_at(ljos_runtime::Time::from_millis(40));
        engine.set_clock(Rc::new(clock.clone()));
        let platform = Platform::of(&engine);
        let first = platform.expect_for("answered first", None);
        let second = platform.expect_for("answered second", None);
        let fired = Rc::new(Cell::new(false));
        let mark = Rc::clone(&fired);
        engine.call_at(engine.now() + Duration::from_millis(50), move |_| {
            mark.set(true);
        });
        // The first answer comes once the timer is due, and the second
        // after it, so finish waits again with the timer due.
        let post = platform.poster();
        platform.poster().send(move |_| {
            clock.advance(Duration::from_millis(100));
            drop(first);
            post.send(move |_| drop(second));
        });
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(!fired.get(), "a timer due after finish began fired in it");
        assert!(engine.take_log().is_empty());
    }

    /// Moves `clock` by `by` in a job of its own: time that passes while
    /// finish waits, on a test's clock.
    fn pass(e: &Engine, clock: &ljos_runtime::VirtualClock, by: Duration) {
        let clock = clock.clone();
        Platform::of(e).poster().send(move |_| clock.advance(by));
    }

    #[test]
    fn work_news_asks_for_later_is_done_once_it_is_due() {
        let engine = Engine::new();
        let clock = ljos_runtime::VirtualClock::starting_at(ljos_runtime::Time::from_millis(40));
        engine.set_clock(Rc::new(clock.clone()));
        let platform = Platform::of(&engine);
        let reply = platform.expect_for("the page left", None);
        // Armed before finish began, as due as the answer: still left
        // for the next frame.
        let fired = Rc::new(Cell::new(false));
        let mark = Rc::clone(&fired);
        engine.call_at(engine.now() + Duration::from_millis(5), move |_| {
            mark.set(true);
        });
        // The news asks for the going 5 ms on, and time passes.
        platform.poster().send(move |e| {
            e.call_at(e.now() + Duration::from_millis(5), move |_| drop(reply));
            pass(e, &clock, Duration::from_millis(5));
        });
        let started = Instant::now();
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(
            started.elapsed() < FINISH_TIMEOUT,
            "finish waited {:?} for work its news asked for",
            started.elapsed()
        );
        assert!(
            !fired.get(),
            "a timer armed before finish began fired in it"
        );
        assert!(engine.take_log().is_empty());
    }

    #[test]
    fn work_the_work_news_asks_for_asks_for_is_done_once_it_is_due() {
        let engine = Engine::new();
        let clock = ljos_runtime::VirtualClock::starting_at(ljos_runtime::Time::from_millis(40));
        engine.set_clock(Rc::new(clock.clone()));
        let platform = Platform::of(&engine);
        let reply = platform.expect_for("the page left", None);
        // The news asks for work 5 ms on, and that work asks for the
        // going 5 ms after it: a cascade, with time passing for each.
        platform.poster().send(move |e| {
            let then = clock.clone();
            e.call_at(e.now() + Duration::from_millis(5), move |e| {
                e.call_at(e.now() + Duration::from_millis(5), move |_| drop(reply));
                pass(e, &then, Duration::from_millis(5));
            });
            pass(e, &clock, Duration::from_millis(5));
        });
        let started = Instant::now();
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(
            started.elapsed() < FINISH_TIMEOUT,
            "finish waited {:?} for work its timers asked for",
            started.elapsed()
        );
        assert!(engine.take_log().is_empty());
    }

    /// A repeating `Timer` every `interval` ms, running from now, and the
    /// count of its ticks.
    fn ticking(engine: &Engine, interval: i32) -> (ObjectId, Arc<AtomicU32>) {
        let timer = engine
            .create_native(
                ljos_engine::Timer {
                    interval,
                    repeat: true,
                    running: true,
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let ticks = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&ticks);
        engine
            .connect_by_name(timer, "triggered", move |_, _| {
                count.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        (timer, ticks)
    }

    #[test]
    fn a_repeating_timer_started_before_finish_is_not_pulled_forward() {
        let engine = Engine::new();
        let clock = ljos_runtime::VirtualClock::starting_at(ljos_runtime::Time::from_millis(40));
        engine.set_clock(Rc::new(clock.clone()));
        let platform = Platform::of(&engine);
        // Due as finish begins, so it ticks once; its next tick, armed
        // in that tick, is still the same timer: armed before finish.
        let (_timer, ticks) = ticking(&engine, 5);
        clock.advance(Duration::from_millis(5));
        let reply = platform.expect_for("the page left", None);
        // The news lets the next tick come due before the answer comes.
        let post = platform.poster();
        platform.poster().send(move |_| {
            clock.advance(Duration::from_millis(5));
            post.send(move |_| drop(reply));
        });
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert_eq!(
            ticks.load(Ordering::SeqCst),
            1,
            "a tick that came due as time passed ran"
        );
        assert!(engine.take_log().is_empty());
    }

    #[test]
    fn a_repeating_timer_news_starts_keeps_ticking_once_due() {
        let engine = Engine::new();
        let clock = ljos_runtime::VirtualClock::starting_at(ljos_runtime::Time::from_millis(40));
        engine.set_clock(Rc::new(clock.clone()));
        let platform = Platform::of(&engine);
        let reply = platform.expect_for("the third tick", None);
        let ticked = Arc::new(AtomicU32::new(0));
        let seen = Arc::clone(&ticked);
        // The news starts a timer every 5 ms, and time passes for each
        // tick: the third answers.
        platform.poster().send(move |e| {
            let (timer, ticks) = ticking(e, 5);
            let reply = RefCell::new(Some(reply));
            let on = clock.clone();
            e.connect_by_name(timer, "triggered", move |e, _| {
                let n = ticks.load(Ordering::SeqCst);
                seen.store(n, Ordering::SeqCst);
                if n == 3 {
                    drop(reply.borrow_mut().take());
                } else {
                    pass(e, &on, Duration::from_millis(5));
                }
            })
            .unwrap();
            pass(e, &clock, Duration::from_millis(5));
        });
        let began = Instant::now();
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(
            began.elapsed() < FINISH_TIMEOUT,
            "finish waited {:?} for the ticks of a timer its news started",
            began.elapsed()
        );
        assert_eq!(ticked.load(Ordering::SeqCst), 3);
        assert!(engine.take_log().is_empty());
    }

    #[test]
    fn work_news_asks_for_at_once_is_done_on_a_clock_that_runs_on() {
        // The system clock: the going is asked for after finish began,
        // at a later time than any due then.
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let reply = platform.expect_for("the page left", None);
        // What the news asks for later stays for later.
        let later = Arc::new(AtomicBool::new(false));
        let mark = Arc::clone(&later);
        platform.poster().send(move |e| {
            std::thread::sleep(2 * TIMER_GRANULARITY);
            e.call_at(e.now() + Duration::from_secs(3600), move |_| {
                mark.store(true, Ordering::SeqCst);
            });
            e.call_at(e.now(), move |_| drop(reply));
        });
        let started = Instant::now();
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(
            started.elapsed() < FINISH_TIMEOUT,
            "finish waited {:?} for work its news asked for",
            started.elapsed()
        );
        assert!(!later.load(Ordering::SeqCst));
        assert!(engine.take_log().is_empty());
    }

    /// Echoes what it was asked, as a 201, without a network.
    struct Echo;

    impl Fetcher for Echo {
        fn fetch(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            Ok(url.as_bytes().to_vec())
        }

        fn request(&self, request: &Request) -> Result<Response, FetchError> {
            Ok(Response {
                status: 201,
                headers: vec![("x-method".to_owned(), request.method.to_string())],
                body: request.body.clone(),
                url: None,
            })
        }
    }

    #[test]
    fn a_request_is_delivered_on_the_engine_thread() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        platform.set_fetcher(Arc::new(Echo));
        type Delivered = Rc<RefCell<Option<Result<Response, FetchError>>>>;
        let got: Delivered = Rc::new(RefCell::new(None));
        let put = Rc::clone(&got);
        platform.request(
            Request::new(Method::Post, "http://127.0.0.1/x").json("{}"),
            move |_, result| *put.borrow_mut() = Some(result),
        );
        platform.finish(&engine);
        let response = got.borrow().as_ref().unwrap().as_ref().unwrap().clone();
        assert_eq!(response.status, 201);
        assert!(response.ok());
        assert_eq!(response.header("X-Method"), Some("POST"));
        assert_eq!(response.text(), "{}");
        assert_eq!(platform.pending(), 0);
    }

    #[test]
    fn busy_work_is_waited_on_for_a_while_and_not_given_up_on() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        // Before the promise: finish waits from when it was made.
        let started = Instant::now();
        let busy = platform.expect_busy("a browser's work");
        let signal = Arc::clone(&platform.signal);
        // News keeps coming, as a page that never stops paints: it does
        // not keep finish waiting past the bound.
        platform.finish_waiting(&engine, SERVE_SLICE, FINISH_LIMIT, &mut || {
            signal.sent_one()
        });
        let took = started.elapsed();
        assert!(took >= BUSY_WAIT, "waited only {took:?}");
        assert!(took < BUSY_WAIT + Duration::from_secs(5), "waited {took:?}");
        assert_eq!(platform.pending(), 1);
        assert_eq!(platform.awaited(), 0);
        // Still under way when waiting ended: the log says so, by name.
        let left = left_busy_warnings(&engine);
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].contains("\"a browser's work\""), "{}", left[0]);
        // Nor is it waited on again, at the next finish, which says
        // nothing: it did not wait on it.
        let started = Instant::now();
        platform.finish(&engine);
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(
            engine
                .take_log()
                .iter()
                .all(|e| e.level != LogLevel::Warning)
        );
        // Asked for more, it is waited on again.
        platform.renew(&busy);
        assert_eq!(platform.awaited(), 1);
        assert!(platform.promises()[0].busy);
        drop(busy);
        platform.finish(&engine);
        assert_eq!(platform.pending(), 0);
        assert!(
            engine
                .take_log()
                .iter()
                .all(|e| e.level != LogLevel::Warning)
        );
    }

    #[test]
    fn busy_work_promised_again_is_waited_on_from_when_it_was_asked_for() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let asked = Instant::now();
        // Promised again just after it was asked for: what is left of the
        // bound is waited on.
        let busy = platform.expect_busy_since("a browser's work", asked);
        assert_eq!(platform.awaited(), 1);
        drop(busy);
        platform.finish(&engine);
        // Promised again once the bound has passed since it was asked for,
        // as a browser that keeps asking for work of its own is: not
        // waited on, though it is still promised.
        let long_ago = Instant::now()
            .checked_sub(BUSY_WAIT)
            .expect("a clock that has run for BUSY_WAIT");
        let busy = platform.expect_busy_since("a browser's work", long_ago);
        assert_eq!(platform.pending(), 1);
        assert_eq!(platform.awaited(), 0);
        let started = Instant::now();
        platform.finish(&engine);
        assert!(started.elapsed() < Duration::from_secs(1));
        // Asked for more, it is waited on again.
        platform.renew(&busy);
        assert_eq!(platform.awaited(), 1);
    }

    /// The warnings that name busy work still under way when waiting ended.
    fn left_busy_warnings(engine: &Engine) -> Vec<String> {
        engine
            .take_log()
            .into_iter()
            .filter(|e| e.level == LogLevel::Warning)
            .map(|e| e.message.to_string())
            .filter(|m| m.starts_with("stopped waiting for busy work"))
            .collect()
    }

    #[test]
    fn busy_work_still_under_way_when_waiting_ends_is_named_with_how_long() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let _settled = platform.expect_busy("work that settles");
        drop(_settled);
        let _busy = platform.expect_busy("a page that has not answered");
        platform.finish(&engine);
        let left = left_busy_warnings(&engine);
        assert_eq!(left.len(), 1, "only what is still under way: {left:?}");
        let message = &left[0];
        assert!(
            message.contains("\"a page that has not answered\""),
            "{message}"
        );
        // How long this finish waited, and how long since it was asked for.
        let seconds = |after: &str| -> f64 {
            let (_, rest) = message
                .split_once(after)
                .unwrap_or_else(|| panic!("{message}"));
            rest.split(' ')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or_else(|| panic!("{message}"))
        };
        let bound = BUSY_WAIT.as_secs_f64();
        assert!(seconds("\" after ") >= bound, "{message}");
        assert!(seconds("under way ") >= bound, "{message}");
        assert!(
            message.contains(&format!("the bound is {bound} s")),
            "{message}"
        );
    }

    #[test]
    fn busy_work_gone_quiet_is_not_waited_on_past_the_bound() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let started = Instant::now();
        let _busy = platform.expect_busy("a browser's work");
        platform.finish(&engine);
        let took = started.elapsed();
        assert!(took >= BUSY_WAIT, "waited only {took:?}");
        assert!(took < BUSY_WAIT + Duration::from_secs(5), "waited {took:?}");
        let left = left_busy_warnings(&engine);
        assert_eq!(left.len(), 1, "{left:?}");
    }

    #[test]
    fn a_promise_is_listed_with_what_and_whom_until_it_is_answered() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        platform.set_fetcher(Arc::new(Echo));
        platform.set_held(true);
        // Any key will do: the platform only keeps it.
        let owner = ObjectId::default();
        platform.fetch_for(Some(owner), "http://127.0.0.1/a", |_, _| {});
        let standing = platform.expect_standing("screen reader");
        let listed = platform.promises();
        assert_eq!(listed.len(), 2, "{listed:?}");
        assert_eq!(listed[0].what, "fetch http://127.0.0.1/a");
        assert_eq!(listed[0].owner, Some(owner));
        assert!(!listed[0].standing);
        assert_eq!(listed[1].what, "screen reader");
        assert!(listed[1].standing);
        drop(standing);
        platform.finish(&engine);
        assert!(platform.promises().is_empty());
        assert_eq!(platform.pending(), 0);
    }

    #[test]
    fn a_failed_request_is_delivered_too() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        // The default fetcher is NoNetwork.
        type Delivered = Rc<RefCell<Option<Result<Response, FetchError>>>>;
        let got: Delivered = Rc::new(RefCell::new(None));
        let put = Rc::clone(&got);
        platform.request(
            Request::new(Method::Delete, "http://127.0.0.1/x"),
            move |_, result| {
                *put.borrow_mut() = Some(result);
            },
        );
        platform.finish(&engine);
        assert_eq!(
            got.borrow().as_ref().unwrap().as_ref().unwrap_err(),
            &FetchError::NoNetwork("http://127.0.0.1/x".to_owned())
        );
    }

    #[test]
    fn a_panicking_job_is_a_fault_and_the_rest_of_the_batch_runs() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let heard = Rc::new(Cell::new(0u32));
        let count = Rc::clone(&heard);
        engine.set_fault_handler(move |_, _| count.set(count.get() + 1));
        let (first, second) = (platform.expect(), platform.expect());
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mark = Arc::clone(&ran);
        std::thread::spawn(move || {
            first.send(|_| panic!("the first job panicked"));
            second.send(move |_| mark.store(true, std::sync::atomic::Ordering::SeqCst));
        })
        .join()
        .unwrap();

        assert_eq!(platform.deliver(&engine), 2);
        assert!(
            ran.load(std::sync::atomic::Ordering::SeqCst),
            "the second job ran"
        );
        assert_eq!(platform.pending(), 0);
        let faults = engine.faults();
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].message(), "the first job panicked");
        engine.deliver_faults();
        assert_eq!(heard.get(), 1);
        // Nothing is left to wait for.
        platform.finish(&engine);
    }

    #[test]
    fn a_panicking_fetch_callback_is_a_fault() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let after = Rc::new(Cell::new(false));
        let mark = Rc::clone(&after);
        // The default fetcher is NoNetwork.
        platform.fetch("https://example.invalid/x", |_, _| {
            panic!("the fetch callback panicked")
        });
        platform.request(
            Request::new(Method::Get, "https://example.invalid/y"),
            move |_, _| mark.set(true),
        );
        platform.finish(&engine);
        assert!(after.get(), "the other answer was delivered");
        assert_eq!(platform.pending(), 0);
        let faults = engine.faults();
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].message(), "the fetch callback panicked");
    }

    #[test]
    fn the_engine_thread_answers_past_a_full_inbox_without_waiting() {
        // The engine lives on a thread of its own, so a hang is a test
        // failure after the guard's timeout instead of a stuck run.
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let engine = Engine::new();
            let platform = Platform::of(&engine);
            let order = Arc::new(Mutex::new(Vec::new()));
            for i in 0..INBOX + 3 {
                let order = Arc::clone(&order);
                platform
                    .expect()
                    .send(move |_| order.lock().unwrap().push(i));
            }
            // Dropped unkept on a full inbox: still counts as answered.
            drop(platform.expect());
            assert_eq!(platform.pending(), INBOX + 4);
            assert!(platform.has_answers());
            assert_eq!(platform.deliver(&engine), INBOX + 4);
            assert_eq!(platform.pending(), 0);
            let ran = order.lock().unwrap().clone();
            done.send(ran).unwrap();
        });
        let ran = finished
            .recv_timeout(Duration::from_secs(20))
            .expect("the Engine thread waited for its own inbox");
        assert_eq!(ran, (0..INBOX + 3).collect::<Vec<_>>());
    }

    #[test]
    fn more_answers_than_the_inbox_holds_wait_their_turn() {
        let engine = Engine::new();
        let platform = Platform::of(&engine);
        let replies: Vec<Reply> = (0..INBOX * 2 + 3).map(|_| platform.expect()).collect();
        let total = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let sum = Arc::clone(&total);
        let sender = std::thread::spawn(move || {
            for reply in replies {
                let sum = Arc::clone(&sum);
                reply.send(move |_| {
                    sum.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                });
            }
        });
        platform.finish(&engine);
        sender.join().unwrap();
        assert_eq!(
            total.load(std::sync::atomic::Ordering::SeqCst),
            INBOX * 2 + 3
        );
        assert_eq!(platform.pending(), 0);
    }
}
