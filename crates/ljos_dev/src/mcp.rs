//! The MCP inspector of a running application (ARCHITECTURE.md §19.4 to
//! §19.7).
//!
//! ```text
//! client ── HTTP on loopback, bearer token ──▶ server thread
//!   InspectorSurface: is there such a tool, does this connection hold its
//!   capability, are the arguments right
//!     └─ UiHandle<request> (16 places; full is `busy`) ── wake ──▶ UI thread
//!          Inspector::pump: copy what the scene shows, answer; a snapshot
//!          is written by a Deferred job that yields; an act is run as an
//!          event, an assignment or a script and answered once the frame
//!          has settled
//! ```
//!
//! **Capabilities.** A connection holds the capabilities it was started
//! with (`--mcp=inspect,input,mutate,eval`) and no other: `inspect` reads,
//! `input` makes events like a person's, `mutate` assigns and calls and
//! reloads, `eval` runs script. None implies another; in particular `eval`
//! is never given by `mutate`. A tool without its capability is refused by
//! name, with how to grant it, before anything is sent to the UI thread.
//!
//! **Idle.** Nothing here has a timer. The UI thread runs for the
//! inspector when a request arrives (the inbox's wake hook) and while a
//! snapshot job has more to write; with a client connected and asking
//! nothing, [`Inspector::pump`] is not called, and if it is it returns at
//! once. The accessibility tree the outline is made from is switched on
//! for one request and given back before `pump` returns.
//!
//! **What is never shown.** The text of a field whose `echoMode` is not
//! `Normal` (and of every editable field when
//! [`InspectorConfig::redact_all`] is set), with what is selected in it
//! and what an input method composes there, is `<redacted>` in outlines,
//! searches, properties, pictures and in what the acts report back, and
//! so is any name or string property that is exactly that text, and the
//! text wherever it is part of a property's value, an expression or what
//! a script answers (a key of an object included). A title, a name, an
//! objectName and an id are masked where a secret is part of them. A
//! picture paints over the field and every item whose value, name or
//! description was masked, not only the field. A script
//! cannot be held to the mask, so `app_eval` is refused under `redact_all`
//! and in a field that hides its text; elsewhere what it returns has the
//! secrets masked wherever they occur in a string. A method or signal
//! handler is script too, so `app_invoke` is refused under `redact_all`.
//! A refusal is masked as an answer is, with the secrets from before the
//! act and after it.
//! What the application logged (`app_logs`, `ljos://app/logs`), the
//! faults it threw (`app_processes`) and where its routers are and have
//! been (`app_routes`) are masked with every secret the inspector has seen
//! a field hold, the ones changed or cleared since too.

mod act;
mod app;
mod args;
mod audit;
mod capture;
mod components;
mod edits;
mod export;
mod frames;
mod growth;
mod held;
mod holders;
mod hot;
mod logs;
mod mappings;
mod marks;
mod memory;
mod models;
mod modules;
mod objects;
mod observe;
mod one_wake;
mod paint;
mod process;
mod redact;
mod reload;
mod room;
mod routes;
mod rust_heap;
mod script;
mod surface;
mod timeline;
mod told;
mod tools;
mod trace;
mod values;
mod wakes;
mod watch;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use ljos_compiler::CompileFault;
use ljos_engine::{Engine, LogEntry, ObjectId, ReloadFault};
use ljos_mcp_core::{
    ErrorCode, LineOptions, OutlineOptions, OutlineWriter, RefTable, SurfaceError, ToolReply, delta,
};
use ljos_quick::QuickScene;
use ljos_runtime::{
    Clock, DrainBudget, FrameBudget, FrameReport, Job, JobCx, JobPoll, Lane, ProcId, Scheduler,
    UiInbox, VirtualClock, WakeHook,
};
use serde_json::json;
use tokio::sync::oneshot;

pub use args::{
    FIRST_ACT, INSTRUCTIONS, MAX_LOG_LINES, MAX_NODES, MAX_SCREENSHOT_SIDE, SERVER_NAME, TOOLS,
};
pub use export::TraceDir;
pub use ljos_mcp_core::glue::http::{
    HttpConfig, HttpError, HttpServer, LAN_WARNING, Listen, bind_policy,
};
pub use ljos_mcp_core::{
    CALLS_PER_SECOND, Cap, CapSet, DEFAULT_CALLS_PER_SECOND, ParseCapError, RateError,
    SOCKET_PATH_MAX, SocketPathError, check_calls_per_second, check_socket_path,
    parse_calls_per_second,
};
pub use memory::WindowMemory;
pub use observe::ProcessSource;
pub use paint::{Drawn, PaintReport, PainterInfo, Scene3dFrame, StartupStep};
pub use rust_heap::CountingAlloc;
pub use script::{Cheaper, CheaperForm, ScriptAdvisor, ScriptPlace, set_script_advisor};
pub use surface::{INBOX_CAPACITY, InspectorSurface, MAX_SNAPSHOT_JOBS};
pub use wakes::HostWake;
pub use watch::{PointerSeen, Rest, WOKE_KEPT, Woke, WokeBy};

use args::{Act, Include as Col, Kind, Resource, SnapshotArgs};
use capture::{Capture, Lease};
use frames::FrameLog;
use logs::LogRing;
use paint::{PaintStats, Startup};
use reload::{ReloadFeed, Warnings};
use surface::{Answer, DevReq, SlotGuard};
use tools::{Look, Target};
use watch::ChangeFeed;

use crate::top::{FrameStats, INSPECTOR_PROC};

/// References the inspector remembers. An older one is stale.
const REFS: usize = 4096;
/// Snapshots kept to continue (`cursor`) or to compare with (`since`).
const KEPT_SNAPSHOTS: usize = 4;
/// Lines a `since` answer lists before it says "and more".
const MAX_DELTA_LINES: usize = 200;
/// Nodes a snapshot job writes between two looks at its budget, and the
/// most it writes before it lets the frame go on.
const STEP_NODES: usize = 32;
const CHUNK_NODES: usize = 256;
/// The part of a frame the inspector's jobs may take.
const SLICE: Duration = Duration::from_millis(4);

/// How an inspector is started.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectorConfig {
    /// Mask the value of every editable field, not only of password
    /// fields (`--mcp-redact`).
    pub redact_all: bool,
    /// How long a client waits for the UI thread before it is told
    /// `timeout`.
    pub timeout: Duration,
    /// Whether the application's clock is one a test moves. Only said in
    /// `app_status`.
    pub virtual_clock: bool,
    /// What a picture is drawn on where the application draws nothing.
    pub background: [u8; 3],
    /// Where `app_frames`' `export` writes trace files.
    pub exports: TraceDir,
    /// Where `app_processes` reads the threads, memory and CPU time of the
    /// process from.
    pub process_source: ProcessSource,
}

impl Default for InspectorConfig {
    fn default() -> Self {
        InspectorConfig {
            redact_all: false,
            timeout: Duration::from_secs(5),
            virtual_clock: false,
            background: [0xff, 0xff, 0xff],
            exports: TraceDir::Nowhere,
            process_source: ProcessSource::Platform,
        }
    }
}

/// How an outline was asked for, so that its next part is written the
/// same way.
#[derive(Clone, Copy, Debug)]
struct View {
    root_id: u64,
    max_depth: Option<u32>,
    line: LineOptions,
    max_nodes: usize,
}

impl View {
    /// The whole outline, as `app_snapshot` without arguments asks for it.
    fn whole(capture: &Capture) -> View {
        View {
            root_id: capture.node(0).id,
            max_depth: None,
            line: LineOptions::default(),
            max_nodes: MAX_NODES,
        }
    }
}

/// The object `what` names for `tool`: a handle as it is, a locator in
/// the scene as `capture` saw it.
fn object_named(
    engine: &Engine,
    scene: &QuickScene,
    capture: Option<&Rc<Capture>>,
    refs: &mut RefTable,
    what: &str,
    tool: &str,
) -> Result<ObjectId, SurfaceError> {
    if let Some(found) = objects::parse_handle(engine, what) {
        return found;
    }
    let Some(capture) = capture else {
        return Err(SurfaceError::new(
            ErrorCode::Internal,
            "the scene was not looked at for a target that needs it",
        ));
    };
    Look {
        engine,
        scene,
        capture,
        refs,
    }
    .object(what, tool)
}

struct Kept {
    epoch: u64,
    capture: Rc<Capture>,
    view: View,
}

/// Writes one part of an outline, a few nodes per frame.
struct SnapshotJob {
    capture: Rc<Capture>,
    writer: Option<OutlineWriter>,
    /// `None` for the tree resource.
    epoch: Option<u64>,
    picture: Option<Vec<u8>>,
    per_copy: usize,
    reply: Option<oneshot::Sender<Answer>>,
    deadline: Instant,
    _slot: Option<SlotGuard>,
}

impl Job<RefTable> for SnapshotJob {
    fn lane(&self) -> Lane {
        Lane::Deferred
    }

    fn owner(&self) -> ProcId {
        INSPECTOR_PROC
    }

    fn poll(&mut self, cx: &mut JobCx<'_, RefTable>) -> JobPoll {
        let waiting = self.reply.as_ref().is_some_and(|r| !r.is_closed());
        if !waiting || Instant::now() >= self.deadline {
            // Nobody reads the answer any more.
            if let Some(reply) = self.reply.take() {
                let _ = reply.send(Err(timed_out()));
            }
            return JobPoll::Done;
        }
        let Some(writer) = self.writer.as_mut() else {
            return JobPoll::Done;
        };
        let mut written = 0;
        loop {
            if writer.step(&self.capture.tree, cx.ctx, STEP_NODES) {
                break;
            }
            written += STEP_NODES;
            if written >= CHUNK_NODES || cx.budget.check() {
                return JobPoll::Yield;
            }
        }
        if let (Some(writer), Some(reply)) = (self.writer.take(), self.reply.take()) {
            let _ = reply.send(Ok(tools::snapshot_reply(
                writer.finish(),
                self.epoch,
                self.per_copy,
                self.picture.take(),
            )));
        }
        JobPoll::Done
    }
}

fn timed_out() -> SurfaceError {
    SurfaceError::new(
        ErrorCode::Timeout,
        "the application's UI thread came to this request after the client had stopped waiting",
    )
}

/// An `app_reload` or an `app_alias` waiting for the host to read the
/// changed files.
struct Parked {
    reply: oneshot::Sender<Answer>,
    deadline: Instant,
}

/// What an `app_alias` asks the host to set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasRequest {
    pub module: String,
    /// None: the module is imported from the import path again. A
    /// relative directory is from the project's.
    pub dir: Option<PathBuf>,
}

/// An `app_resize` waiting for the platform to give the window its size.
struct ParkedResize {
    reply: oneshot::Sender<Answer>,
    deadline: Instant,
    size: [f64; 2],
}

/// An `app_metrics` `memory` waiting for the host to say what its windows hold.
struct ParkedMemory {
    reply: oneshot::Sender<Answer>,
    args: memory::MemoryArgs,
    per_copy: usize,
}

/// The inspector's side on the UI thread. The host makes one, hands the
/// [`InspectorSurface`] to a server ([`serve`]) or an in-process client,
/// and calls [`pump`](Self::pump) when woken.
pub struct Inspector {
    cfg: InspectorConfig,
    inbox: UiInbox<DevReq>,
    wake: WakeHook,
    jobs: Scheduler<RefTable>,
    refs: RefTable,
    epoch: u64,
    kept: VecDeque<Kept>,
    /// Whether outlines list the items that take the pointer and have no
    /// accessible node: what the last `app_snapshot` that said asked for.
    pointer_lines: bool,
    logs: Rc<RefCell<LogRing>>,
    /// What the fields hold while an acting `app_audit` lets the
    /// application run.
    secret_watch: capture::SecretWatch,
    /// What `app_trace` wrote down.
    traces: Rc<RefCell<trace::TraceLog>>,
    stats: FrameStats,
    /// What the inspector did since the host last asked
    /// ([`take_work`](Self::take_work)).
    work: Option<FrameReport>,
    /// The clock `app_advance` moves; none on the system clock.
    vclock: Option<VirtualClock>,
    feed: Arc<ReloadFeed>,
    /// The warnings last told ([`set_warnings`](Self::set_warnings)),
    /// masked when told and again with each secret learned after them.
    /// The compiler's own text is never kept: the book forgets old secrets,
    /// and masking that text anew would tell a forgotten one.
    warnings: RefCell<Option<Vec<CompileFault>>>,
    /// Every secret a told warning has quoted, in a book of its own. A
    /// later change may bring a warning back, after changes that did not
    /// quote it and after the inspector's book forgot its secret: this
    /// masks it still. Few secrets are ever quoted; the bounds are the
    /// book's, and once they made it forget one, [`told`](Self::told) is
    /// what keeps a warning masked.
    quoted: RefCell<redact::SecretBook>,
    /// What the log's book knows, for the server's thread: the mailboxes
    /// it tells may be named after what a field holds.
    masks: Arc<redact::SharedMasks>,
    /// Every warning told, as it was told: one that comes back is told
    /// from this, not masked anew from the compiler's text.
    told: RefCell<told::ToldWarnings>,
    /// What the routers' strings were masked as: their history outlives
    /// what the log's book of secrets keeps.
    route_masks: RefCell<routes::RouteMasks>,
    /// How many of the warnings last told were withheld
    /// ([`set_warnings`](Self::set_warnings)).
    withheld: usize,
    /// What `app_watch` waits on.
    changes: Arc<ChangeFeed>,
    /// The reload generation and error as of the last [`observe`](Self::observe).
    seen: Option<(u64, Option<ReloadFault>)>,
    parked: Option<Parked>,
    /// The reload count when the last `app_reload` or `app_alias` was
    /// answered. A reload since then is what the next one answers with,
    /// even when the host applied it before taking that call up: a save
    /// whose quiet time ends while the call is on its way, or in the
    /// moment between the file being written and the call made, is the
    /// agent's own write, not "unchanged".
    reload_answered: u64,
    reload_wanted: bool,
    alias_wanted: Option<AliasRequest>,
    /// The host gives the primary window the size `app_resize` asks for.
    resizes_window: bool,
    resize_wanted: Option<[f64; 2]>,
    parked_resize: Option<ParkedResize>,
    /// The host says what each window's renderer keeps, when asked
    /// ([`finish_memory`](Self::finish_memory)).
    measures_render: bool,
    parked_memory: Vec<ParkedMemory>,
    /// How many windows the application has, as the host last said.
    windows: usize,
    /// What paints the primary window, as the host said.
    painter: Option<PainterInfo>,
    startup: Startup,
    paint: PaintStats,
    frames: FrameLog,
    /// What `app_frames` recorded.
    timeline: timeline::Timeline,
    /// The UI thread's wakes `app_frames` keeps with `wakes`.
    wakes: wakes::Wakes,
    /// The engine's turn marker, shared with the surface.
    marker: Arc<OnceLock<ljos_engine::TurnMarker>>,
    /// What the application offers agents itself, shared with the surface.
    app: Arc<app::AppOffer>,
    /// Who asked the engine to profile bindings (`app_frames`' `bindings`).
    hot: hot::Hot,
    /// The components' instances sampled for `app_frames`' `growth`.
    growth: growth::Growth,
    /// Properties assigned by `app_set_property`, so that `app_inspect`
    /// can say they were assigned by devtools and not by the application.
    edits: edits::Edits,
    /// The model each client follows (`app_objects`' `model` with a
    /// `holder`).
    models: models::Follows,
    marks: marks::Marks,
    /// When the host wakes to collect what the scripts left behind, as it
    /// last said ([`record_collect_due`](Self::record_collect_due)).
    collect_due: Option<Instant>,
    /// The mailbox and timer counters move while an inspector is served
    /// (`ljos_runtime::observe`).
    _observing: ljos_runtime::ObserveGuard,
}

impl fmt::Debug for Inspector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inspector")
            .field("cfg", &self.cfg)
            .field("queued", &self.inbox.len())
            .field("jobs", &self.jobs.len())
            .field("epoch", &self.epoch)
            .finish_non_exhaustive()
    }
}

/// Which outline columns were asked for.
fn line_options(include: &[Col]) -> LineOptions {
    LineOptions {
        bounds: include.contains(&Col::Bounds),
        types: include.contains(&Col::Types),
        description: include.contains(&Col::Description),
    }
}

/// The longest an outline may be so that its footer fits with it.
fn outline_bytes(per_copy: usize) -> usize {
    (per_copy / 8 * 7).saturating_sub(512).max(256)
}

impl Inspector {
    /// An inspector and the surface a server offers for it. `wake` makes
    /// the UI thread run (a repaint request); it is called from the
    /// server's thread when a request arrives, and from `pump` while a
    /// snapshot is not finished.
    pub fn new(cfg: InspectorConfig, wake: WakeHook) -> (Inspector, Arc<InspectorSurface>) {
        let (inbox, handle) = UiInbox::channel_with_wake(INBOX_CAPACITY, wake.clone());
        inbox.observe_as("inspector", Some(observe::request_kind));
        let feed = ReloadFeed::new();
        // The process's start-up waits: an application is not asleep while
        // one of its threads still waits on what it asked as it started.
        let changes = ChangeFeed::with_waits(ljos_platform::StartupWaits::global());
        let marker = Arc::new(OnceLock::new());
        let masks = Arc::new(redact::SharedMasks::default());
        let app = app::AppOffer::new();
        let surface = Arc::new(InspectorSurface::new(
            handle,
            cfg.timeout,
            feed.clone(),
            changes.clone(),
            marker.clone(),
            masks.clone(),
            app.clone(),
        ));
        let traces = trace::TraceLog::new(changes.clone(), cfg.redact_all);
        let changes_for_models = changes.clone();
        let inspector = Inspector {
            cfg,
            inbox,
            wake,
            jobs: Scheduler::new(),
            refs: RefTable::new(REFS),
            epoch: 0,
            kept: VecDeque::new(),
            pointer_lines: false,
            logs: Rc::new(RefCell::new(LogRing::default())),
            secret_watch: capture::SecretWatch::default(),
            traces,
            stats: FrameStats::new(),
            work: None,
            vclock: None,
            feed,
            warnings: RefCell::new(None),
            quoted: RefCell::new(redact::SecretBook::default()),
            masks,
            told: RefCell::new(told::ToldWarnings::default()),
            route_masks: RefCell::new(routes::RouteMasks::default()),
            withheld: 0,
            changes,
            seen: None,
            parked: None,
            reload_answered: 0,
            reload_wanted: false,
            alias_wanted: None,
            resizes_window: false,
            resize_wanted: None,
            parked_resize: None,
            measures_render: false,
            parked_memory: Vec::new(),
            windows: 1,
            painter: None,
            startup: Startup::default(),
            paint: PaintStats::default(),
            frames: FrameLog::default(),
            timeline: timeline::Timeline::default(),
            wakes: wakes::Wakes::default(),
            marker,
            app,
            hot: hot::Hot::default(),
            growth: growth::Growth::default(),
            edits: edits::Edits::default(),
            models: models::Follows::new(changes_for_models),
            marks: marks::Marks::default(),
            collect_due: None,
            _observing: ljos_runtime::observe::enable(),
        };
        (inspector, surface)
    }

    /// Says that the application runs on `clock`, which `app_advance` may
    /// move. Without it that tool is `unavailable`.
    pub fn set_virtual_clock(&mut self, clock: VirtualClock) {
        self.cfg.virtual_clock = true;
        self.vclock = Some(clock);
    }

    /// Says whether the host watches the files and so can reload them when
    /// asked ([`take_reload_request`](Self::take_reload_request)). Without
    /// it `app_reload` is `unavailable`.
    pub fn set_watched(&mut self, watched: bool) {
        self.feed.set_watched(watched);
    }

    /// Says which modules the host imports from a directory of their own
    /// (`DevSession::aliases`), by module: each module and its directory.
    /// `app_status` lists them. Tell it at the start and after every
    /// alias an agent set.
    pub fn set_aliases<'a>(&mut self, aliases: impl IntoIterator<Item = (&'a str, &'a Path)>) {
        let aliases = aliases
            .into_iter()
            .map(|(module, dir)| (module.to_owned(), dir.display().to_string()))
            .collect();
        self.feed.set_aliases(aliases);
    }

    /// Says the compiler's warnings on what runs (`DevSession::take_warnings`):
    /// all of them, none included, in the order they are to be listed, as
    /// the bound cuts from the end. Tell them at the start and after every
    /// change, before [`finish_reload`](Self::finish_reload), and give only
    /// what the compiler said: clients take the list as the compiler's, so
    /// no text of the application's log may be in it. `app_status` and the
    /// answers of `app_reload` and `app_alias` have them, masked and bounded.
    pub fn set_warnings(&mut self, warnings: &[CompileFault]) {
        // A warning told before is told from what was told: the secret it
        // quoted may be in no book any more. One never told is masked from
        // the compiler's text with what the books hold. Once the book of
        // quoted secrets has forgotten one, a warning never told may quote
        // it, so it is withheld: not listed, and counted as omitted. A
        // secret no warning quoted is masked while the log's book holds it,
        // as a logged line is: the books are bounded.
        let forgot = self.quoted.borrow().forgot();
        let mut tellable: Vec<(&CompileFault, CompileFault)> = {
            let told = self.told.borrow();
            warnings
                .iter()
                .filter_map(|raw| match told.get(raw) {
                    Some(was) => Some((raw, was)),
                    None if forgot => None,
                    None => Some((raw, raw.clone())),
                })
                .collect()
        };
        self.withheld = warnings.len() - tellable.len();
        let quoted = {
            let logs = self.logs.borrow();
            let before = self.quoted.borrow();
            quoted_by(
                logs.book().secrets().iter().chain(before.secrets()),
                tellable.iter().map(|(_, fault)| fault),
            )
        };
        let mut told = self.told.borrow_mut();
        for (raw, fault) in &mut tellable {
            redact::mask_text(&mut fault.file, &quoted);
            redact::mask_text(&mut fault.message, &quoted);
            told.keep(raw, fault);
        }
        drop(told);
        self.quoted.borrow_mut().learn(&quoted);
        *self.warnings.borrow_mut() = Some(tellable.into_iter().map(|(_, f)| f).collect());
        self.tell_warnings();
    }

    /// Tells the warnings, which are masked already, to the reload feed,
    /// those withheld counted as omitted.
    fn tell_warnings(&self) {
        let warnings = self.warnings.borrow();
        let Some(warnings) = warnings.as_deref() else {
            return;
        };
        self.feed
            .set_warnings(Warnings::bounded(warnings, |_| {}).withheld(self.withheld));
    }

    /// Makes `secrets` known to the log, and masks the new ones in what
    /// was told before they were: a warning may quote what a field holds.
    fn learn<'a>(&self, engine: &Engine, secrets: impl IntoIterator<Item = &'a String>) {
        let secrets: Vec<&String> = secrets.into_iter().collect();
        {
            // The book may forget a secret as it learns: what the routers
            // hold is masked with all it knows first, and kept so.
            let logs = self.logs.borrow();
            let book = logs.book();
            let fresh: Vec<String> = secrets
                .iter()
                .filter(|s| !s.is_empty() && !book.knows(s))
                .flat_map(|s| std::iter::once((*s).clone()).chain(ljos_route::encoded_forms(s)))
                .collect();
            if fresh.is_empty() {
                return;
            }
            let mut all: Vec<&str> = book
                .secrets()
                .iter()
                .chain(&fresh)
                .map(String::as_str)
                .collect();
            all.sort_by_key(|s| std::cmp::Reverse(s.len()));
            self.route_masks.borrow_mut().keep(engine, &all);
        }
        let new = self.logs.borrow_mut().learn(secrets);
        if new.is_empty() {
            return;
        }
        self.masks.publish(self.logs.borrow().book());
        let mut told = self.told.borrow_mut();
        if let Some(warnings) = self.warnings.borrow_mut().as_mut() {
            self.quoted
                .borrow_mut()
                .learn(&quoted_by(&new, warnings.iter().chain(told.faults())));
            for fault in warnings {
                redact::mask_text(&mut fault.file, &new);
                redact::mask_text(&mut fault.message, &new);
            }
        }
        // A warning told before and not now may come back.
        told.mask(&new);
        drop(told);
        self.tell_warnings();
    }

    /// Says that the host has a platform window and gives it the size
    /// `app_resize` asks for ([`take_resize_request`](Self::take_resize_request)),
    /// laying the scene out at the size the platform then gives. Without
    /// it the tool sizes the scene alone, as for a host with no window.
    pub fn set_resizes_window(&mut self) {
        self.resizes_window = true;
    }

    /// Says that the host draws its windows and tells, when an
    /// `app_metrics` `memory` waits ([`waits_for_memory`](Self::waits_for_memory)),
    /// what each one's scene and renderer hold
    /// ([`finish_memory`](Self::finish_memory)). Without it the tool tells
    /// of the inspector's scene alone, with nothing drawing it.
    pub fn set_measures_render(&mut self) {
        self.measures_render = true;
    }

    /// Whether an `app_metrics` `memory` waits for the host to say what its windows
    /// hold.
    pub fn waits_for_memory(&self) -> bool {
        !self.parked_memory.is_empty()
    }

    /// Answers the `app_metrics` `memory` requests that wait, with what the host's
    /// windows hold, the primary one first.
    pub fn finish_memory(&mut self, engine: &Engine, windows: &[WindowMemory]) {
        let driver = self.painter.as_ref().and_then(|p| p.adapter.as_deref());
        for parked in std::mem::take(&mut self.parked_memory) {
            let _ = parked.reply.send(Ok(memory::memory(
                engine,
                windows,
                &parked.args,
                driver,
                parked.per_copy,
            )));
        }
    }

    /// Says how many windows the application has. The inspector sees the
    /// scene of the primary window only; `app_status` tells a client how
    /// many there are so that it does not take the one it sees for all.
    pub fn set_windows(&mut self, count: usize) {
        self.windows = count.max(1);
    }

    /// Says what paints the primary window, for `app_status`.
    pub fn set_painter(&mut self, painter: PainterInfo) {
        self.painter = Some(painter);
    }

    /// Records when a step of the start-up ended, timed from when the host
    /// started, for `app_status`. A step recorded again keeps its first
    /// time.
    pub fn record_startup(&mut self, step: StartupStep, at: Duration) {
        self.startup.record(step, at);
    }

    /// Records a pass of the primary window the host painted, found
    /// unchanged or lost, for `app_metrics`; one that presented its
    /// picture is a paint `app_watch` counts.
    pub fn record_paint(&mut self, report: &PaintReport) {
        if report.drawn.presented() {
            self.changes.paint();
        }
        self.paint.record(report);
        self.frames.record_paint(report);
        self.timeline.record_paint(None, report);
    }

    /// Records a pass of another window the host painted, for `app_frames`
    /// only: the paint totals are the main window's.
    pub fn record_window_paint(&mut self, window: Option<ObjectId>, report: &PaintReport) {
        self.timeline.record_paint(window, report);
    }

    /// Whether a client records frames: only then does the host time the
    /// passes over other windows.
    pub fn records_frames(&self) -> bool {
        self.timeline.recording()
    }

    /// Whether a client keeps the UI thread's wakes: only then does the
    /// host gather what it saw in a turn of its loop for
    /// [`Inspector::record_wake`].
    pub fn records_wakes(&self) -> bool {
        self.wakes.recording()
    }

    /// A turn of the host's loop ended: what the host saw in it, with what
    /// the inspector saw since the last ([`Inspector::pump`],
    /// [`Inspector::record_scene_frames`]). Does nothing while no client
    /// keeps wakes.
    pub fn record_wake(&mut self, engine: &Engine, host: &HostWake) {
        if self.wakes.record(host, engine.take_journal()) {
            self.changes.wake();
        }
    }

    /// The host's loop goes to sleep: when it wakes by itself next, and
    /// where the primary window's pointer was, for `app_watch`'s `rests`.
    pub fn record_rest(&mut self, engine: &Engine, rest: Rest) {
        let animating = ljos_quick::running_animations(engine)
            .iter()
            .any(|(_, paused)| !paused);
        self.changes.rested(rest, animating);
    }

    /// The host's loop woke, by what: `app_watch`'s `woke` names the
    /// latest, whether or not a client keeps wakes.
    pub fn record_woke(&self, woke: Woke) {
        self.changes.woke(woke);
    }

    /// The host's loop goes to sleep and wakes at `due` (if not sooner)
    /// to collect what the scripts left behind; `None` when it has
    /// nothing to collect. `app_processes` lists it as a waker.
    pub fn record_collect_due(&mut self, due: Option<Instant>) {
        self.collect_due = due;
    }

    /// Whether a client follows items with `app_watch`: only then need the
    /// host work out where a pass changed the picture and tell
    /// [`Inspector::record_changed`].
    pub fn watches_items(&self) -> bool {
        self.changes.follows_any()
    }

    /// A pass of the primary window changed the picture in `areas`, boxes
    /// `[x, y, width, height]` in the window's points, or all of it for
    /// `None`. Each followed item that is shown and lies in one of them
    /// was drawn again.
    pub fn record_changed(&mut self, engine: &Engine, areas: Option<&[[f64; 4]]>) {
        let followed = self.changes.followed_items();
        if followed.is_empty() {
            return;
        }
        let meets = |a: &[f64; 4], b: &[f64; 4]| {
            a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
        };
        let drawn: Vec<String> = engine.untrack(|| {
            followed
                .into_iter()
                .filter(|h| {
                    let Some(obj) = objects::object_of(h) else {
                        return false;
                    };
                    if !engine.is_alive(obj) || !tools::visible_to_the_top(engine, obj) {
                        return false;
                    }
                    let item = tools::window_box(engine, obj);
                    match areas {
                        None => true,
                        Some(areas) => areas.iter().any(|a| meets(a, &item)),
                    }
                })
                .collect()
        });
        self.changes.drawn_again(&drawn);
    }

    /// Says how long a frame may take before `app_metrics` logs it as
    /// slow: a frame of the primary window's display. 1/60 s until told.
    pub fn set_frame_budget(&mut self, budget: Duration) {
        self.frames.set_budget(budget);
    }

    /// Notes a reload that happened since the last call, so that clients
    /// are told. The host calls this after every reload outcome it has
    /// handled, applied or failed, and whenever it has run a frame; it
    /// compares two numbers and does nothing else. A client that waits for
    /// a reload sleeps until this publishes one: nothing wakes the host on
    /// its behalf, so a host that does not call this leaves it waiting out
    /// its time.
    pub fn observe(&mut self, engine: &Engine) {
        if self.marker.get().is_none() {
            // The watchdog is on while an inspector is attached, unless its
            // variable turns it off; the marker is written either way, for
            // a request that times out to say what the UI thread is doing.
            let marker = match ljos_engine::watchdog_threshold(true) {
                Some(threshold) => engine.watch_turns(threshold),
                None => engine.turn_marker(),
            };
            let _ = self.marker.set(marker);
        }
        // What the application offers agents is published before anything
        // waits on it: a tool that came with this step is listed now.
        self.app.publish(engine);
        let generation = engine.reload_generation();
        let Some((was, was_error)) = self.seen.as_mut() else {
            // The first look is the baseline: what happened before the
            // inspector attached is not an event.
            self.feed.baseline(generation);
            self.seen = Some((generation, engine.last_reload_error()));
            return;
        };
        if generation != *was {
            *was = generation;
            *was_error = engine.last_reload_error();
            self.feed.applied(generation);
            self.changes.reload();
        } else {
            // Lent, not copied: this runs after every frame, and an error
            // stands for many of them.
            engine.with_last_reload_error(|error| match error {
                Some(e) if was_error.as_ref() != Some(e) => {
                    *was_error = Some(e.clone());
                    self.feed.failed(e.to_string());
                    self.changes.reload();
                }
                Some(_) => {}
                None => *was_error = None,
            });
        }
    }

    /// Whether an agent asked for a reload that the host has not done. The
    /// host reads the changed files now, however recent the change
    /// ([`DevSession::reload_now`](crate::DevSession::reload_now)), applies
    /// what that brings and calls [`finish_reload`](Self::finish_reload)
    /// once [`DevSession::take_flushed`](crate::DevSession::take_flushed)
    /// says it is done.
    pub fn take_reload_request(&mut self) -> bool {
        std::mem::take(&mut self.reload_wanted)
    }

    /// The alias an agent asked for that the host has not set. The host
    /// sets it ([`DevSession::set_alias`](crate::DevSession::set_alias)),
    /// which reloads as [`take_reload_request`](Self::take_reload_request)'s
    /// reload does, and answers as for that one with
    /// [`finish_reload`](Self::finish_reload); when the alias is not taken,
    /// with [`refuse_alias`](Self::refuse_alias).
    pub fn take_alias_request(&mut self) -> Option<AliasRequest> {
        self.alias_wanted.take()
    }

    /// Answers the `app_alias` that was waiting with why the host did not
    /// take the alias; nothing was reloaded.
    pub fn refuse_alias(&mut self, why: &ljos_compiler::AliasError) {
        let Some(parked) = self.parked.take() else {
            return;
        };
        let code = match why {
            ljos_compiler::AliasError::Outside { .. } => ErrorCode::PathDenied,
            _ => ErrorCode::InvalidArgument,
        };
        let _ = parked
            .reply
            .send(Err(SurfaceError::new(code, why.to_string())));
    }

    /// Answers the `app_reload` that was waiting, with how the reload went.
    /// `scene` is the one that runs now: the warnings the answer gives may
    /// quote what one of its fields holds, which no look has seen yet.
    pub fn finish_reload(&mut self, engine: &Engine, scene: &QuickScene) {
        self.observe(engine);
        let Some(parked) = self.parked.take() else {
            return;
        };
        let secrets = capture::secrets(engine, scene, self.cfg.redact_all);
        self.learn(engine, &secrets);
        let now = self.feed.state();
        let mut value = match &now.last {
            Some(o) if now.seq != self.reload_answered => {
                if o.applied {
                    json!({ "outcome": "applied", "generation": now.generation })
                } else {
                    json!({
                        "outcome": "failed",
                        "generation": now.generation,
                        "message": o.message,
                    })
                }
            }
            // Nothing new, but the files may be what they were when the
            // reload before failed: "unchanged" would hide that.
            _ => match engine.last_reload_error() {
                Some(fault) => json!({
                    "outcome": "failed",
                    "generation": now.generation,
                    "message": fault.to_string(),
                }),
                None => json!({ "outcome": "unchanged", "generation": now.generation }),
            },
        };
        now.write_warnings(&mut value);
        let text = match value["outcome"].as_str() {
            Some("applied") => format!("reloaded; generation {}", now.generation),
            Some("failed") => format!(
                "the reload failed and the application goes on as it was: {}",
                value["message"].as_str().unwrap_or_default()
            ),
            _ => "no file changed; nothing was reloaded".to_string(),
        };
        // A client that stopped waiting was told nothing: what it missed is
        // still the next call's to tell.
        if parked
            .reply
            .send(Ok(ToolReply::from(value).with_text(text)))
            .is_ok()
        {
            self.reload_answered = now.seq;
        }
    }

    /// The size an agent asked the primary window to have, that the host
    /// has not asked of the platform yet.
    pub fn take_resize_request(&mut self) -> Option<[f64; 2]> {
        self.resize_wanted.take()
    }

    /// Whether an `app_resize` waits for the window to have its size.
    pub fn waits_for_resize(&self) -> bool {
        self.parked_resize.is_some()
    }

    /// Answers the `app_resize` that waits, once the scene has the size
    /// asked for, or with the size it has when `settled`: the platform
    /// gave another size, or said nothing in the time it is given.
    pub fn finish_resize(&mut self, scene: &QuickScene, settled: bool) {
        let Some(parked) = &self.parked_resize else {
            return;
        };
        let viewport = scene.viewport();
        let has = [viewport.width(), viewport.height()];
        let there = has
            .iter()
            .zip(parked.size)
            .all(|(has, asked)| (has - asked).abs() < 0.5);
        if !there && !settled && Instant::now() < parked.deadline {
            return;
        }
        let Some(parked) = self.parked_resize.take() else {
            return;
        };
        let _ = parked
            .reply
            .send(Ok(resized(parked.size, has, scene.scale_factor())));
    }

    /// Asks the host for the window's new size and answers once it has it.
    fn start_resize(
        &mut self,
        scene: &mut QuickScene,
        a: &args::ResizeArgs,
        reply: oneshot::Sender<Answer>,
        deadline: Instant,
    ) {
        if let Some(scale) = a.scale {
            scene.set_scale_factor(scale as f32);
        }
        let size = [f64::from(a.width), f64::from(a.height)];
        // A later size is what the window ends up with: the one asked
        // before is answered now, with what it has.
        if let Some(before) = self.parked_resize.take() {
            let viewport = scene.viewport();
            let has = [viewport.width(), viewport.height()];
            let _ = before
                .reply
                .send(Ok(resized(before.size, has, scene.scale_factor())));
        }
        self.parked_resize = Some(ParkedResize {
            reply,
            deadline,
            size,
        });
        self.resize_wanted = Some(size);
        (self.wake)();
    }

    /// Parks the call until the host has read the files again: an
    /// `app_reload`, or an `app_alias` with what it asks.
    fn start_reload(
        &mut self,
        reply: oneshot::Sender<Answer>,
        deadline: Instant,
        alias: Option<AliasRequest>,
    ) {
        let state = self.feed.state();
        if !state.watched {
            let _ = reply.send(Err(SurfaceError::unavailable(
                "this application does not watch its files, so there is nothing to reload. Start \
                 it with `--watch` (`ljos run --watch`)",
            )));
            return;
        }
        if self
            .parked
            .as_ref()
            .is_some_and(|p| !p.reply.is_closed() && Instant::now() < p.deadline)
        {
            let _ = reply.send(Err(SurfaceError::new(
                ErrorCode::Busy,
                "another `app_reload` or `app_alias` is waiting for the application; ask again \
                 when it is answered",
            )));
            return;
        }
        self.parked = Some(Parked { reply, deadline });
        match alias {
            Some(alias) => self.alias_wanted = Some(alias),
            None => self.reload_wanted = true,
        }
        // The host reads the files the next time it runs.
        (self.wake)();
    }

    /// Has `app_logs` read the engine's log, whatever else hears it: the
    /// feed is a listener, so a log handler set before or after does not
    /// take it away. `also` hears each line too.
    pub fn watch_log(&self, engine: &Engine, mut also: impl FnMut(&LogEntry) + 'static) {
        let ring = self.logs.clone();
        let changes = self.changes.clone();
        engine.add_log_listener_with_origin(move |entry, at| {
            ring.borrow_mut().push(entry, at);
            changes.log();
            also(entry);
        });
    }

    /// Records where the time of the scene's frames in this pass went, for
    /// `app_frames`, with how many messages the host took from other
    /// threads. Call it at the end of every pass, before painting; while
    /// nobody records, the scene keeps no times and this does nothing.
    pub fn record_scene_frames(&mut self, scene: &mut QuickScene, drained: usize) {
        if let Some(times) = scene.take_frame_times() {
            self.wakes.ran(&times, drained);
            self.timeline.record(times, drained, None);
        }
    }

    /// As [`Inspector::record_scene_frames`], for the scene of another
    /// window, which `app_frames` does not reach (see
    /// [`Inspector::time_window`]). `ran` says whether the pass ran a frame
    /// of that scene: it is counted for `app_watch` whether or not anyone
    /// records, since what the frame changed is the application's.
    pub fn record_window_frames(
        &mut self,
        window: Option<ObjectId>,
        scene: &mut QuickScene,
        ran: bool,
    ) {
        if ran {
            self.changes.frame();
        }
        if let Some(times) = scene.take_frame_times() {
            self.wakes.ran(&times, 0);
            self.timeline.record(times, 0, window);
        }
    }

    /// Times the scene of another window exactly while a client records
    /// frames or keeps wakes; call it before its frame runs.
    pub fn time_window(&self, engine: &Engine, scene: &mut QuickScene) {
        let on = self.timeline.recording() || self.wakes.recording();
        if on != scene.is_timed() {
            scene.set_timed(engine, on);
        }
    }

    /// Records a frame the host ran, for `app_metrics`.
    pub fn record_frame(&mut self, report: &FrameReport) {
        self.changes.frame();
        self.stats.record(report);
        self.frames.record_frame(report);
    }

    /// The work the inspector did since this was last called, by lane and
    /// under its own name ([`crate::top::INSPECTOR_PROC`]): for a host whose `top`
    /// overlay shows what ran in a frame, and must show an agent's looking
    /// as that and not as the application's. `app_metrics` has it already.
    pub fn take_work(&mut self) -> Option<FrameReport> {
        self.work.take()
    }

    fn note_work(&mut self, work: &FrameReport) {
        self.stats.record_work(work);
        crate::top::add_work(self.work.get_or_insert_with(FrameReport::default), work);
    }

    /// Whether a call to [`pump`](Self::pump) would do anything.
    pub fn has_work(&self) -> bool {
        !self.inbox.is_empty() || !self.jobs.is_empty()
    }

    /// Answers what was asked since the last call and lets the snapshot
    /// jobs write for a slice of the frame. Returns at once when there is
    /// nothing to do. Call it before the frame is painted: a request that
    /// looks at the scene leaves it asking for a frame.
    pub fn pump(&mut self, engine: &Engine, scene: &mut QuickScene, clock: &dyn Clock) {
        self.observe(engine);
        self.growth.tick(engine);
        if !self.has_work() {
            return;
        }
        let started = Instant::now();
        let mut requests = Vec::new();
        let drain = self
            .inbox
            .drain(DrainBudget::count(INBOX_CAPACITY), clock, |r| {
                requests.push(r)
            });
        let answered = requests.len();
        let asked_by: Vec<_> = requests.iter().map(|r| r.client.clone()).collect();
        let mut lease: Option<Lease> = None;
        let mut capture: Option<Rc<Capture>> = None;
        for request in &requests {
            if let Kind::Snapshot(SnapshotArgs {
                pointer: Some(on), ..
            }) = &request.kind
            {
                self.pointer_lines = *on;
            }
        }
        for request in requests {
            // A withdrawal is owed as a release is: it is what stops a
            // person being asked about a call nobody waits for.
            let owed = matches!(
                request.kind,
                Kind::Release(_) | Kind::App(args::App::Withdraw { .. })
            );
            if !owed && (Instant::now() >= request.deadline || request.reply.is_closed()) {
                let _ = request.reply.send(Err(timed_out()));
                continue;
            }
            if needs_scene(&request.kind) && capture.is_none() {
                lease = Some(Lease::take(engine, scene, clock));
                capture = Some(Rc::new(capture::capture(
                    engine,
                    scene,
                    self.cfg.redact_all,
                    self.pointer_lines,
                )));
            }
            if let Some(c) = &capture {
                self.learn(engine, &c.secrets);
                self.traces.borrow_mut().learn(&c.secrets);
            }
            self.answer(engine, scene, clock, &mut capture, request);
            // An act may have left a field holding another secret.
            if let Some(c) = &capture {
                self.learn(engine, &c.secrets);
                self.traces.borrow_mut().learn(&c.secrets);
            }
        }
        if let Some(lease) = lease {
            lease.release(engine, scene);
        }
        if answered > 0 {
            self.wakes.asked(&asked_by);
            self.timeline.asked(asked_by);
            // What the inspector did itself is in the measurements it
            // gives, under its own name: an agent that looks at where the
            // time went must be able to tell its own looking apart.
            let spent = started.elapsed();
            let mut work = FrameReport::default();
            work.per_lane[Lane::Deferred.index()] = spent;
            work.top_owners.push((INSPECTOR_PROC, spent));
            work.jobs_polled = answered;
            work.jobs_done = answered;
            work.drained = drain.drained;
            work.drain_time = drain.elapsed;
            self.note_work(&work);
        }
        if !self.jobs.is_empty() {
            let report =
                self.jobs
                    .run_frame(&mut self.refs, FrameBudget::new(clock.now(), SLICE), clock);
            self.note_work(&report);
        }
        if self.has_work() {
            (self.wake)();
        }
    }

    /// `app_frames` with `wakes`. The scenes are timed while wakes are
    /// kept: their frames say whether a timer or an animation woke them.
    fn answer_wakes(
        &mut self,
        engine: &Engine,
        scene: &mut QuickScene,
        args: &timeline::FramesArgs,
        per_copy: usize,
    ) -> Result<ToolReply, SurfaceError> {
        if let Some(record) = args.record {
            self.wakes.ask(record, args.holder.as_deref())?;
            self.time_window(engine, scene);
            engine.set_journaled(self.wakes.recording());
        }
        if args.wake.is_some() || args.last_input {
            return self.wakes.answer_one(engine, args.wake, args.max);
        }
        Ok(self.wakes.answer(args.since, args.max, per_copy))
    }

    fn next_epoch(&mut self) -> u64 {
        self.epoch += 1;
        self.epoch
    }

    fn keep(&mut self, epoch: u64, capture: Rc<Capture>, view: View) {
        if self.kept.len() == KEPT_SNAPSHOTS {
            self.kept.pop_front();
        }
        self.kept.push_back(Kept {
            epoch,
            capture,
            view,
        });
    }

    fn answer(
        &mut self,
        engine: &Engine,
        scene: &mut QuickScene,
        clock: &dyn Clock,
        capture: &mut Option<Rc<Capture>>,
        request: DevReq,
    ) {
        let DevReq {
            kind,
            reply,
            deadline,
            slot,
            per_copy,
            caps,
            client: _,
        } = request;
        let kind = match kind {
            Kind::Release(holder) => {
                for part in releases(holder) {
                    let (reply, _answer) = oneshot::channel();
                    let part = DevReq {
                        kind: part,
                        reply,
                        deadline,
                        slot: None,
                        per_copy,
                        caps,
                        client: None,
                    };
                    self.answer(engine, scene, clock, capture, part);
                }
                let _ = reply.send(Ok(ToolReply::from(json!({}))));
                return;
            }
            Kind::App(call) => {
                // What a call changes is the application's doing, as an
                // act's is: a watch that follows it hears of it after.
                self.changes.stirred();
                app::answer_on_ui(engine, &self.changes, call, reply);
                return;
            }
            kind => kind,
        };
        if let Kind::Act(act) = &kind {
            // Before the answer goes: a watch that follows it must not be
            // told of the rest before this.
            self.changes.stirred();
            if matches!(act, Act::Reload) {
                self.start_reload(reply, deadline, None);
                return;
            }
            if let Act::Alias(a) = act {
                let alias = AliasRequest {
                    module: a.module.clone(),
                    dir: a.dir.as_ref().map(PathBuf::from),
                };
                self.start_reload(reply, deadline, Some(alias));
                return;
            }
            if let Act::Resize(a) = act
                && self.resizes_window
            {
                self.start_resize(scene, a, reply, deadline);
                return;
            }
            let Some(before) = capture.clone() else {
                let _ = reply.send(Err(SurfaceError::new(
                    ErrorCode::Internal,
                    "the scene was not looked at for an act that needs it",
                )));
                return;
            };
            let (answer, after) = self.run_act(engine, scene, clock, before, act, per_copy);
            // The next request of this round sees what the act did.
            *capture = Some(after);
            let _ = reply.send(answer);
            return;
        }
        if let Kind::Memory(args) = &kind {
            if self.measures_render {
                // The host answers it once this pass is over, when it can
                // look at every window and what draws it.
                self.parked_memory.push(ParkedMemory {
                    reply,
                    args: args.clone(),
                    per_copy,
                });
                (self.wake)();
                return;
            }
            let windows = [WindowMemory {
                window: None,
                scene: scene.memory(),
                render: None,
            }];
            let driver = self.painter.as_ref().and_then(|p| p.adapter.as_deref());
            let _ = reply.send(Ok(memory::memory(engine, &windows, args, driver, per_copy)));
            return;
        }
        if let Kind::Frames(args) = &kind {
            let script = matches!(args.mode(), Ok(timeline::Mode::Script));
            if script && capture.is_none() {
                // A worker's name may be bound to what a field holds.
                let now = capture::secrets(engine, scene, self.cfg.redact_all);
                self.learn(engine, &now);
            }
            let answer = args.mode().and_then(|mode| match mode {
                timeline::Mode::Frames => {
                    let keeps = self.wakes.recording();
                    timeline::frames(engine, scene, &mut self.timeline, args, keeps, per_copy)
                }
                timeline::Mode::Wakes => self.answer_wakes(engine, scene, args, per_copy),
                timeline::Mode::Bindings => {
                    if let Some(record) = args.record {
                        self.hot.ask(engine, record, args.holder.as_deref())?;
                    }
                    Ok(self
                        .hot
                        .answer(engine, args.sort.unwrap_or_default(), args.max))
                }
                timeline::Mode::Script => {
                    let t = script::Thresholds::of(args.min_run_ms, args.min_share)?;
                    if let Some(record) = args.record {
                        self.hot.ask(engine, record, args.holder.as_deref())?;
                    }
                    Ok(script::answer(engine, self.hot.recording(), t, args.max))
                }
                timeline::Mode::Growth => {
                    if let Some(record) = args.record {
                        self.growth.ask(engine, record, args.holder.as_deref())?;
                    }
                    Ok(self.growth.answer(engine, args.max))
                }
                timeline::Mode::Export(name) => {
                    export::export(engine, &self.cfg.exports, name, &self.timeline, &self.wakes)
                }
            });
            let answer = match answer {
                Ok(mut r) if script => {
                    let book = self.logs.borrow();
                    let book = book.book();
                    book.mask_json(&mut r.structured);
                    // The text names a worker's script by the last part of
                    // its path, which a secret spanning a `/` no longer
                    // matches once cut: it is said again from the masked
                    // paths, and masked as the rest is.
                    let mut text = script::text(&r.structured);
                    book.mask_text(&mut text);
                    r.text = Some(text);
                    Ok(r)
                }
                answer => answer,
            };
            let _ = reply.send(answer);
            return;
        }
        if let Kind::Audit(args) = &kind {
            // A finding can repeat what the application threw, which may
            // hold what a field holds now.
            if capture.is_none() {
                let now = capture::secrets(engine, scene, self.cfg.redact_all);
                self.learn(engine, &now);
            }
            self.secret_watch.start(engine, scene, self.cfg.redact_all);
            let answer = args.options().and_then(|mut options| {
                // An application on a clock a test moves may be let run on
                // it; one on the wall clock may not.
                options.clock = ljos_audit::AppClock(self.vclock.clone());
                let root = match (&args.root, capture.as_ref()) {
                    (Some(what), Some(seen)) => Some(
                        Look {
                            engine,
                            scene,
                            capture: seen,
                            refs: &mut self.refs,
                        }
                        .object(what, "app_audit")?,
                    ),
                    _ => None,
                };
                let (reply, until) = audit::audit(engine, scene, clock.now(), options, root);
                // A clock a test moves goes on from where the acting checks
                // left the scene; the system clock catches up by itself.
                if let Some(v) = &self.vclock {
                    v.set(until);
                }
                Ok(reply)
            });
            // A later request of this round sees the scene as the audit
            // left it, which is as it was, framed again.
            if capture.is_some() {
                *capture = Some(Rc::new(capture::capture(
                    engine,
                    scene,
                    self.cfg.redact_all,
                    self.pointer_lines,
                )));
            }
            // Masked as what the application logged or threw is, with what
            // the fields held at any moment an acting audit let it run
            // (fields made meanwhile included) and what they hold now.
            let heard = self.secret_watch.stop(engine);
            let now = capture::secrets(engine, scene, self.cfg.redact_all);
            self.learn(engine, heard.iter().chain(&now));
            let book = self.logs.borrow();
            let book = book.book();
            let answer = match answer {
                Ok(mut r) => {
                    book.mask_json(&mut r.structured);
                    if let Some(text) = r.text.as_mut() {
                        book.mask_text(text);
                    }
                    Ok(r)
                }
                Err(mut e) => {
                    book.mask_error(&mut e);
                    Err(e)
                }
            };
            let _ = reply.send(answer);
            return;
        }
        let scene: &QuickScene = scene;
        let capture = capture.as_ref();
        let repeats_the_app = matches!(
            kind,
            Kind::Logs(_)
                | Kind::Resource(Resource::Logs | Resource::Reload)
                | Kind::Processes(_)
                | Kind::Routes(_)
        );
        if repeats_the_app && capture.is_none() {
            // What the application logged or threw, or a warning quotes, may
            // hold what a field holds now, which no look at the scene has
            // seen yet; so may a location the application wrote it into.
            let now = capture::secrets(engine, scene, self.cfg.redact_all);
            self.learn(engine, &now);
        }
        let queued = self.inbox.len();
        let capacity = self.inbox.capacity();
        let background = self.cfg.background;
        let virtual_clock = self.cfg.virtual_clock;
        // Everything but a snapshot is answered here and now.
        let now: Answer = match (&kind, capture) {
            (Kind::Logs(args), _) => Ok(self.logs.borrow().answer(args, per_copy)),
            (Kind::Resource(Resource::Logs), _) => Ok(self
                .logs
                .borrow()
                .answer(&args::LogsArgs::default(), per_copy)),
            (Kind::Resource(Resource::Reload), _) => {
                self.observe(engine);
                let value = self.feed.state().json(false);
                let text = tools::pretty(&value);
                Ok(ToolReply::from(value).with_text(text))
            }
            (Kind::Routes(_), _) => {
                // A location, its search and the history are the
                // application's strings: a field's text may be in them.
                let logs = self.logs.borrow();
                Ok(routes::routes(
                    engine,
                    &self.route_masks.borrow(),
                    logs.book().secrets(),
                ))
            }
            (Kind::Modules(_), _) => Ok(modules::modules(engine)),
            (Kind::Metrics, _) => Ok(tools::metrics(
                engine,
                &self.stats,
                &self.paint,
                &self.frames,
                queued,
                capacity,
                false,
            )),
            (Kind::Processes(args), _) => Ok(observe::processes(
                engine,
                self.logs.borrow().book(),
                &self.stats,
                observe::ProcessActivity {
                    pending_requests: ljos_platform::Platform::of(engine).pending(),
                    // Frames asked for by more requests or by motion.
                    queued_work: queued > 0 || ljos_quick::running_animation_count(engine) > 0,
                    watching: self.feed.state().watched,
                    source: self.cfg.process_source,
                    collect_due: self.collect_due,
                },
                args,
                per_copy,
            )),
            (Kind::Objects(args), _) if args.release => {
                if let Some(holder) = &args.holder {
                    self.models.end(holder);
                    self.marks.end(holder);
                }
                Ok(ToolReply::from(json!({})))
            }
            (Kind::Objects(args), _) if args.mark => {
                self.marks.mark(engine, args.holder.as_deref())
            }
            (Kind::Objects(args), _) if args.since_mark => {
                self.marks.since(engine, args.holder.as_deref(), args.max)
            }
            (Kind::Objects(args), _) if args.models => Ok(models::list(engine, args.max, per_copy)),
            (Kind::Objects(args), _) if args.components => Ok(components::list(engine, per_copy)),
            (Kind::Objects(args), _) if args.component.is_some() => components::instances(
                engine,
                args.component.as_deref().unwrap_or_default(),
                args.offset,
                args.limit,
            ),
            (Kind::Objects(args), capture) if args.model.is_some() => {
                let what = args.model.as_deref().unwrap_or_default();
                let found =
                    object_named(engine, scene, capture, &mut self.refs, what, "app_objects");
                found
                    .and_then(|obj| {
                        models::rows(engine, obj, what, args.offset, args.limit, per_copy)
                    })
                    .map(|(reply, model)| {
                        if let Some(holder) = &args.holder {
                            self.models.follow(holder, &model);
                        }
                        reply
                    })
            }
            (Kind::Objects(args), capture) => {
                let found = match capture {
                    Some(capture) if objects::needs_scene(args) => {
                        let mut look = Look {
                            engine,
                            scene,
                            capture,
                            refs: &mut self.refs,
                        };
                        let what = args.root.as_deref().unwrap_or_default();
                        look.object(what, "app_objects").map(Some)
                    }
                    _ => Ok(None),
                };
                // The secrets of the fields now, and of every look before.
                let now = match capture {
                    Some(c) => c.secrets.clone(),
                    None => capture::secrets(engine, scene, self.cfg.redact_all),
                };
                self.learn(engine, &now);
                let secrets = self.logs.borrow().book().secrets().to_vec();
                found.and_then(|found| {
                    objects::objects(engine, scene, args, found, &secrets, per_copy)
                })
            }
            (Kind::Trace(args), capture) => {
                let found = args
                    .target
                    .as_deref()
                    .map(|what| {
                        object_named(engine, scene, capture, &mut self.refs, what, "app_trace")
                    })
                    .transpose();
                found.and_then(|found| {
                    trace::trace(engine, scene.root(), &self.traces, args, found, per_copy)
                })
            }
            // The server answers it without the UI thread.
            (Kind::Watch(_), _) => Err(SurfaceError::new(
                ErrorCode::Internal,
                "a watch reached the UI thread",
            )),
            (Kind::Resource(Resource::Metrics), _) => Ok(tools::metrics(
                engine,
                &self.stats,
                &self.paint,
                &self.frames,
                queued,
                capacity,
                true,
            )),
            (Kind::Snapshot(args), capture) => {
                match self.start_snapshot(engine, scene, capture, args, per_copy) {
                    Ok(Started::Answer(reply)) => Ok(reply),
                    Ok(Started::Write {
                        capture,
                        options,
                        epoch,
                        picture,
                    }) => {
                        self.jobs.spawn(Box::new(SnapshotJob {
                            writer: Some(OutlineWriter::new(&capture.tree, options)),
                            capture,
                            epoch: Some(epoch),
                            picture,
                            per_copy,
                            reply: Some(reply),
                            deadline,
                            _slot: slot,
                        }));
                        return;
                    }
                    Err(e) => Err(e),
                }
            }
            (Kind::Resource(Resource::Tree), Some(capture)) => {
                let options = OutlineOptions::whole(MAX_NODES, outline_bytes(per_copy));
                self.jobs.spawn(Box::new(SnapshotJob {
                    writer: Some(OutlineWriter::new(&capture.tree, options)),
                    capture: capture.clone(),
                    epoch: None,
                    picture: None,
                    per_copy,
                    reply: Some(reply),
                    deadline,
                    _slot: slot,
                }));
                return;
            }
            (kind, Some(capture)) => {
                let reload = self.feed.state().json(false);
                let windows = self.windows;
                let host = paint::status(self.painter.as_ref(), &self.startup);
                let mut look = Look {
                    engine,
                    scene,
                    capture,
                    refs: &mut self.refs,
                };
                match kind {
                    Kind::Status(_) => look.status(virtual_clock, caps, &reload, windows, host),
                    Kind::Find(args) => look.find(args, per_copy),
                    Kind::Inspect(args) => look.inspect(args, per_copy, &self.edits),
                    Kind::Screenshot(args) => look.screenshot(args, background),
                    // Answered above.
                    _ => Err(SurfaceError::new(
                        ErrorCode::Internal,
                        "request not handled",
                    )),
                }
            }
            (_, None) => Err(SurfaceError::new(
                ErrorCode::Internal,
                "the scene was not looked at for a request that needs it",
            )),
        };
        let now = match now {
            Err(mut e) if repeats_the_app => {
                self.logs.borrow().book().mask_error(&mut e);
                Err(e)
            }
            now => now,
        };
        let _ = reply.send(now);
    }

    fn start_snapshot(
        &mut self,
        engine: &Engine,
        scene: &QuickScene,
        capture: Option<&Rc<Capture>>,
        args: &SnapshotArgs,
        per_copy: usize,
    ) -> Result<Started, SurfaceError> {
        let max_bytes = outline_bytes(per_copy);
        let picture = |look: &mut Look<'_>, background| -> Result<Option<Vec<u8>>, SurfaceError> {
            if !args.image {
                return Ok(None);
            }
            let shot = look.screenshot(&args::ScreenshotArgs::default(), background)?;
            Ok(shot.images.into_iter().next().map(|i| i.data))
        };
        if let Some(cursor) = &args.cursor {
            let (epoch, skip) = tools::parse_cursor(cursor)?;
            let Some(kept) = self.kept.iter().find(|k| k.epoch == epoch) else {
                return Err(SurfaceError::invalid_argument(format!(
                    "snapshot {epoch} is not kept any more (the last {KEPT_SNAPSHOTS} are), so \
                     cursor `{cursor}` cannot be continued. Take a new `app_snapshot`"
                )));
            };
            let view = kept.view;
            let kept_capture = kept.capture.clone();
            let Some(root) = kept_capture.tree.index_of(view.root_id) else {
                return Err(SurfaceError::new(
                    ErrorCode::Internal,
                    "the snapshot lost the item it starts at",
                ));
            };
            let picture = match capture {
                Some(now) => picture(
                    &mut Look {
                        engine,
                        scene,
                        capture: now,
                        refs: &mut self.refs,
                    },
                    self.cfg.background,
                )?,
                None => None,
            };
            return Ok(Started::Write {
                options: OutlineOptions {
                    root,
                    max_depth: view.max_depth,
                    max_nodes: args.max_nodes.unwrap_or(view.max_nodes).min(MAX_NODES),
                    max_bytes,
                    skip,
                    line: view.line,
                },
                capture: kept_capture,
                epoch,
                picture,
            });
        }
        let Some(capture) = capture else {
            return Err(SurfaceError::new(
                ErrorCode::Internal,
                "the scene was not looked at for a snapshot",
            ));
        };
        let whole = View::whole(capture);
        if let Some(since) = args.since {
            let Some(old) = self.kept.iter().find(|k| k.epoch == since) else {
                return Err(SurfaceError::not_found(format!(
                    "snapshot {since} is not kept (the last {KEPT_SNAPSHOTS} are, and the newest \
                     is {}), so there is nothing to compare with. Take a whole `app_snapshot`",
                    self.epoch
                )));
            };
            let old = old.capture.clone();
            let changes = delta(
                &old.tree,
                &capture.tree,
                since,
                &mut self.refs,
                MAX_DELTA_LINES,
            );
            let epoch = self.next_epoch();
            self.keep(epoch, capture.clone(), whole);
            let mut reply = tools::delta_reply(changes, since, epoch);
            if let Some(png) = picture(
                &mut Look {
                    engine,
                    scene,
                    capture,
                    refs: &mut self.refs,
                },
                self.cfg.background,
            )? {
                reply = reply.with_image("image/png", png);
            }
            return Ok(Started::Answer(reply));
        }
        let mut look = Look {
            engine,
            scene,
            capture,
            refs: &mut self.refs,
        };
        let root = match &args.root {
            None => 0,
            Some(what) => match look.resolve(what, "app_snapshot")? {
                Target::Node(index) => index,
                Target::Unlisted(_) => {
                    return Err(SurfaceError::not_found(format!(
                        "`{what}` is not in the outline (it has no role, or it is not shown), so \
                         no outline starts at it. `app_inspect` can still look at it"
                    )));
                }
            },
        };
        let picture = picture(&mut look, self.cfg.background)?;
        let view = View {
            root_id: capture.node(root).id,
            max_depth: args.depth,
            line: line_options(&args.include),
            max_nodes: args.max_nodes.unwrap_or(MAX_NODES).min(MAX_NODES),
        };
        let epoch = self.next_epoch();
        self.keep(epoch, capture.clone(), view);
        Ok(Started::Write {
            options: OutlineOptions {
                root,
                max_depth: view.max_depth,
                max_nodes: view.max_nodes,
                max_bytes,
                skip: 0,
                line: view.line,
            },
            capture: capture.clone(),
            epoch,
            picture,
        })
    }
}

/// How a snapshot request goes on.
enum Started {
    /// Answered already (`since`).
    Answer(ToolReply),
    /// An outline to write over the next frames.
    Write {
        capture: Rc<Capture>,
        options: OutlineOptions,
        epoch: u64,
        picture: Option<Vec<u8>>,
    },
}

/// What letting go of `holder` is made of: its traces, each recording of
/// `app_frames`, and the model and mark it followed.
fn releases(holder: String) -> [Kind; 6] {
    let traces = Kind::Trace(trace::TraceArgs {
        stop: true,
        release: true,
        holder: Some(holder.clone()),
        ..Default::default()
    });
    let stop = |mode: fn(&mut timeline::FramesArgs)| {
        let mut a = timeline::FramesArgs {
            record: Some(false),
            holder: Some(holder.clone()),
            max: Some(1),
            ..Default::default()
        };
        mode(&mut a);
        Kind::Frames(a)
    };
    let frames = stop(|_| {});
    let wakes = stop(|a| a.wakes = true);
    let bindings = stop(|a| a.bindings = true);
    let growth = stop(|a| a.growth = true);
    let models = Kind::Objects(objects::ObjectsArgs {
        release: true,
        holder: Some(holder),
        ..Default::default()
    });
    [traces, frames, wakes, bindings, growth, models]
}

/// Whether answering needs the scene looked at now. The log and the
/// measurements do not, and neither does the next part of a snapshot
/// already taken.
fn needs_scene(kind: &Kind) -> bool {
    match kind {
        Kind::Logs(_)
        | Kind::Metrics
        | Kind::Processes(_)
        | Kind::Watch(_)
        | Kind::Frames(_)
        | Kind::Memory(_)
        | Kind::Routes(_)
        | Kind::Modules(_)
        | Kind::App(_)
        | Kind::Release(_) => false,
        Kind::Objects(args) => objects::needs_scene(args),
        // A locator is found in what was looked at.
        Kind::Audit(args) => args.root.is_some(),
        Kind::Trace(args) => trace::needs_scene(args),
        Kind::Resource(r) => *r == Resource::Tree,
        Kind::Snapshot(args) => args.cursor.is_none() || args.image,
        Kind::Act(act) => !matches!(act, Act::Reload | Act::Alias(_)),
        Kind::Status(_) | Kind::Find(_) | Kind::Inspect(_) | Kind::Screenshot(_) => true,
    }
}

/// The answer to an `app_resize` the platform was asked for: the size the
/// window has, which the platform may have made another than `asked`.
fn resized(asked: [f64; 2], has: [f64; 2], scale: f32) -> ToolReply {
    let [width, height] = has.map(f64::round);
    let text = if has
        .iter()
        .zip(asked)
        .all(|(has, asked)| (has - asked).abs() < 0.5)
    {
        format!("resized the window to {width}x{height}")
    } else {
        format!(
            "asked for {}x{}; the platform gave the window {width}x{height}",
            asked[0], asked[1]
        )
    };
    ToolReply::from(json!({
        "width": tools::num(width),
        "height": tools::num(height),
        "scale": tools::num(f64::from(scale)),
        "asked": { "width": asked[0], "height": asked[1] },
    }))
    .with_text(text)
}

/// Where a served inspector writes its token file unless told otherwise:
/// `target/ljos/mcp-<pid>.json` below `dir`.
pub fn default_token_file(dir: impl Into<PathBuf>) -> PathBuf {
    dir.into()
        .join("target")
        .join("ljos")
        .join(format!("mcp-{}.json", std::process::id()))
}

/// Serves `surface` to clients on this machine: on a loopback port (`0`
/// lets the system pick) or a Unix socket only its owner can open. The
/// address and a token made for this start are written to `token_file`,
/// which only its owner can read; a client without the token, or one that
/// is a web page (`Origin`) or asks for another host name, is turned away.
/// Dropping the server stops it and removes the file; the files of earlier
/// starts that were killed before they could are removed here.
///
/// The server has a thread of its own that sleeps in the kernel until a
/// client writes; it does not touch the application.
///
/// Clients hold the capability `inspect` and no other; [`serve_as`] grants
/// more.
pub fn serve(
    surface: Arc<InspectorSurface>,
    listen: Listen,
    token_file: impl Into<PathBuf>,
) -> Result<HttpServer, HttpError> {
    serve_as(surface, listen, token_file, CapSet::of([Cap::Inspect]))
}

/// As [`serve`], with every client holding `caps`.
pub fn serve_as(
    surface: Arc<InspectorSurface>,
    listen: Listen,
    token_file: impl Into<PathBuf>,
    caps: CapSet,
) -> Result<HttpServer, HttpError> {
    let mut config = HttpConfig::loopback(caps);
    config.listen = listen;
    serve_with(surface, config, token_file)
}

/// As [`serve_as`], with everything about the transport given: the address
/// (and the word that lets it be one beyond this machine), and whether the
/// token file is removed when a signal ends the process.
pub fn serve_with(
    surface: Arc<InspectorSurface>,
    config: HttpConfig,
    token_file: impl Into<PathBuf>,
) -> Result<HttpServer, HttpError> {
    let token_file = token_file.into();
    forget_dead_starts(&token_file);
    HttpServer::start(surface, config.token_file(token_file))
}

/// The process id in a token file's name, when it is named as
/// [`default_token_file`] names it.
fn start_of(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    name.strip_prefix("mcp-")?
        .strip_suffix(".json")?
        .parse()
        .ok()
}

/// Removes the token files that earlier starts left next to `token_file`.
/// A server removes its own when it stops, but one that was killed (Ctrl-C
/// in the terminal) could not, and a client that looks in the directory
/// would find an address where nothing listens. Only files named for a
/// process the system says is gone are touched.
fn forget_dead_starts(token_file: &Path) {
    if start_of(token_file).is_none() {
        return;
    }
    let Some(entries) = token_file
        .parent()
        .and_then(|dir| std::fs::read_dir(dir).ok())
    else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(pid) = start_of(&path)
            && ljos_mcp_core::process_alive(pid) == Some(false)
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Those of `secrets` that `warnings` quote, longest first, each once.
fn quoted_by<'a, 'w>(
    secrets: impl IntoIterator<Item = &'a String>,
    warnings: impl IntoIterator<Item = &'w CompileFault>,
) -> Vec<String> {
    let warnings: Vec<&CompileFault> = warnings.into_iter().collect();
    let mut quoted: Vec<String> = secrets
        .into_iter()
        .filter(|s| {
            warnings
                .iter()
                .any(|w| w.file.contains(s.as_str()) || w.message.contains(s.as_str()))
        })
        .cloned()
        .collect();
    quoted.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    quoted.dedup();
    quoted
}
