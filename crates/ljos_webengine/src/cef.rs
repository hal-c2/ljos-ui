//! Pages shown by the Chromium Embedded Framework, drawn off-screen.
//!
//! CEF runs on the Engine thread with an external message pump: it says
//! when it next has work ([`want_work`]), a thread waits for that
//! moment and posts one job that does the work. Nothing runs between, so
//! an idle page costs nothing. Each view has a windowless browser whose
//! pictures (BGRA with the rectangles that changed) become successive
//! images of the view; only the changed rectangles reach the GPU.
//!
//! Scripts go through the DevTools protocol on the browser side, so the
//! helper process is CEF and nothing more: `Runtime.evaluate` runs
//! `runJavaScript`, `Page.addScriptToEvaluateOnNewDocument` installs
//! `userScripts`, and worlds other than the page's are isolated worlds
//! named for their number.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{CString, c_char, c_int};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use ::cef::*;
use ljos_engine::{Engine, LogLevel, ObjectId, WeakEngine};
use ljos_platform::{Platform, Post, Reply};
use ljos_render::{ImageHandle, PixelRect};
use serde_json::{Value as Json, json};

use crate::backend::{
    self, Browser as Page, Event as Ev, Key as PageKey, LoadStatus, Mouse as PageMouse, MouseKind,
    Navigation, Sink, Start,
};
use crate::host::{HOST, POSTING, deliver_script};
use crate::loads::{Loads, Reload, Reloading, same_url};
use crate::types::{
    DEFERRED, DOCUMENT_CREATION, DOCUMENT_READY, ProfileSpec, Script, WebEngineProfile,
    permissions_policy,
};
use crate::view::{RELOAD_NAVIGATION, is_script};

#[cfg(target_os = "linux")]
mod glib;
mod inspector;
#[cfg(target_os = "macos")]
mod mac_app;

use inspector::Inspector;

/// The name of the helper executable CEF starts its other processes from.
pub const HELPER: &str = if cfg!(windows) {
    "ljos-webengine-helper.exe"
} else {
    "ljos-webengine-helper"
};

/// Where CEF's files and the helper are.
struct Layout {
    runtime: PathBuf,
    helper: PathBuf,
    /// On macOS: the application bundle and the framework in it.
    bundle: Option<(PathBuf, PathBuf)>,
}

fn layout() -> &'static Result<Layout, String> {
    static LAYOUT: OnceLock<Result<Layout, String>> = OnceLock::new();
    LAYOUT.get_or_init(find_layout)
}

fn find_layout() -> Result<Layout, String> {
    let exe = std::env::current_exe().map_err(|e| format!("no executable path: {e}"))?;
    if cfg!(target_os = "macos") {
        return mac_layout(&exe);
    }
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let runtime = std::env::var_os("LJOS_CEF_DIR")
        .map(PathBuf::from)
        .or_else(loaded_libcef_dir)
        .unwrap_or_else(|| exe_dir.clone());
    if !runtime.join("resources.pak").is_file() {
        return Err(format!(
            "CEF's resources.pak is not in {} (set LJOS_CEF_DIR to the directory with libcef)",
            runtime.display()
        ));
    }
    let helper = std::env::var_os("LJOS_WEBENGINE_HELPER")
        .map(PathBuf::from)
        .or_else(|| {
            // A test runs from `deps/`, beside which cargo puts the helper.
            // A set has it beside libcef (`ljos bundle --dylib`).
            [Some(exe_dir.as_path()), exe_dir.parent(), Some(&runtime)]
                .into_iter()
                .flatten()
                .map(|d| d.join(HELPER))
                .find(|p| p.is_file())
        })
        .ok_or_else(|| {
            format!(
                "the helper {HELPER} is not beside {} (build it with \
                 `cargo build -p ljos_webengine --features cef --bin ljos-webengine-helper`, \
                 or set LJOS_WEBENGINE_HELPER)",
                exe.display()
            )
        })?;
    if !helper.is_file() {
        return Err(format!("the helper {} is not there", helper.display()));
    }
    Ok(Layout {
        runtime,
        helper,
        bundle: None,
    })
}

/// On macOS CEF is a framework inside the application's bundle, and its
/// processes start from the bundle's helper applications
/// (`crate::mac_bundle`): all of it is found from the executable.
fn mac_layout(exe: &Path) -> Result<Layout, String> {
    use crate::mac_bundle::{bundle_of, framework_of, helper_executable};
    let bundle = bundle_of(exe).ok_or_else(|| {
        format!(
            "on macOS CEF runs from an application bundle with helper apps, and {} is not in \
             one: make one with `ljos-webengine-bundle {}` (or `mise run webengine:build`) \
             and run the executable inside it",
            exe.display(),
            exe.display()
        )
    })?;
    let framework = framework_of(exe).filter(|f| f.is_dir()).ok_or_else(|| {
        format!(
            "{} has no CEF framework in Contents/Frameworks",
            bundle.display()
        )
    })?;
    let helper = std::env::var_os("LJOS_WEBENGINE_HELPER")
        .map(PathBuf::from)
        .or_else(|| helper_executable(exe))
        .filter(|h| h.is_file())
        .ok_or_else(|| format!("{} has no helper application", bundle.display()))?;
    Ok(Layout {
        runtime: framework.join("Resources"),
        helper,
        bundle: Some((bundle, framework)),
    })
}

/// Loads CEF's framework from the bundle, once: on macOS it is not linked
/// but loaded at run time, before CEF is called.
#[cfg(target_os = "macos")]
fn load_framework() -> Result<(), String> {
    static LOADED: OnceLock<bool> = OnceLock::new();
    let loaded = *LOADED.get_or_init(|| {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let loader = ::cef::library_loader::LibraryLoader::new(&exe, false);
        let loaded = loader.load();
        // It unloads the framework when dropped; CEF stays for the
        // process.
        std::mem::forget(loader);
        loaded
    });
    if loaded {
        Ok(())
    } else {
        Err("CEF's framework in the application bundle did not load".to_owned())
    }
}

/// The directory of the libcef this process loaded, which has CEF's
/// resources beside it.
fn loaded_libcef_dir() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines()
        .filter_map(|l| l.split_whitespace().nth(5))
        .find(|p| p.ends_with("/libcef.so"))
        .and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
}

pub(crate) fn unavailable() -> Option<String> {
    if let Err(why) = layout() {
        return Some(why.clone());
    }
    GLOBAL.with(|g| match &*g.borrow() {
        Some(Err(why)) => Some(why.clone()),
        _ => None,
    })
}

// --- the message pump -------------------------------------------------------

/// When CEF next wants its work done, and whether a job to do it waits.
///
/// CEF asks for work from its own threads when they hand the UI thread
/// something, but not for what the UI thread leaves itself (delayed
/// tasks, work a turn ran out of time for). So after each turn a
/// follow-up comes [`FOLLOW_UP`] later, for as long as CEF or the view
/// keeps asking; [`QUIET_TURNS`] follow-ups in a row that nobody asked
/// for mean the browser has settled, and the pump sleeps until asked.
struct Pump {
    state: Mutex<PumpState>,
    wake: Condvar,
    /// Into the engine whose thread CEF runs on: the newest that made a
    /// browser (a test makes one engine after another on one thread).
    post: Mutex<Option<Post>>,
}

#[derive(Default)]
struct PumpState {
    due: Option<Instant>,
    posted: bool,
    /// Something asked for work since the last turn.
    asked: bool,
    /// Follow-ups in a row that nobody asked for.
    quiet: u32,
}

const FOLLOW_UP: Duration = Duration::from_millis(33);
const QUIET_TURNS: u32 = 30;

static PUMP: OnceLock<Arc<Pump>> = OnceLock::new();

/// On the Engine thread: its platform, and while the browser works, the
/// answer it is promised. A harness waits for what is promised, as a user
/// waits for a page, so a test's time passes once the browser has settled.
/// A page whose scripts never stop never lets it settle, so the promise is
/// busy work: waited on while a browser starts or loads, and after that
/// for a while from when the view last told the browser something, and no
/// longer. The third is that time (or when a page last loaded, or the
/// engine came): work the browser asks for on its own account is waited
/// on from then.
type Awake = (
    Option<std::rc::Rc<Platform>>,
    Option<Reply>,
    Option<Instant>,
);

thread_local! {
    /// See [`Awake`].
    static AWAKE: RefCell<Awake> = const { RefCell::new((None, None, None)) };
}

/// The browser has work: promised to the Engine thread, when this is it.
/// `told`: the view told it something, so what follows is awaited afresh.
/// Otherwise it is the browser's own work, awaited from when it was last
/// told something: a browser that keeps asking for work of its own (an
/// idle DevTools front end does, a few times a second) would otherwise
/// settle and be promised again over and over, each time waited on anew,
/// and a harness's wait would never end.
fn hold_awake(told: bool) {
    let _ = AWAKE.try_with(|a| {
        let mut a = a.borrow_mut();
        let (Some(platform), held, told_at) = &mut *a else {
            return;
        };
        if told {
            *told_at = Some(Instant::now());
        }
        match held {
            Some(reply) if told => platform.renew(reply),
            Some(_) => {}
            None => {
                let since = told_at.unwrap_or_else(Instant::now);
                *held = Some(platform.expect_busy_since("the web engine's work", since));
            }
        }
    });
}

/// The browser has settled.
fn release_awake() {
    let reply = AWAKE.try_with(|a| a.borrow_mut().1.take()).ok().flatten();
    drop(reply);
}

/// The view told the browser something: work for its UI thread that CEF
/// does not announce, awaited afresh.
fn told_work() {
    want_work(0, true);
}

/// The browser was told something on its own account (a reply to what it
/// said, a page's question passed on): work for its UI thread that CEF
/// does not announce, which does not wait on it afresh, or a page that
/// keeps asking would keep its view busy for good.
fn own_work() {
    want_work(0, false);
}

/// Work is wanted in `delay_ms`: CEF asks, from any thread, or (`told`)
/// the view told the browser something.
fn want_work(delay_ms: i64, told: bool) {
    let Some(pump) = PUMP.get() else {
        return;
    };
    let due = Instant::now() + Duration::from_millis(delay_ms.max(0) as u64);
    hold_awake(told);
    let mut st = pump.state.lock().unwrap_or_else(PoisonError::into_inner);
    st.asked = true;
    if st.due.is_none_or(|d| due < d) {
        st.due = Some(due);
        pump.wake.notify_one();
    }
}

/// Whether a browser is starting or loading a page: work that was asked
/// for and ends, so it is waited on to the end.
fn loading() -> bool {
    GLOBAL
        .try_with(|g| match g.try_borrow().as_deref() {
            Ok(Some(Ok(global))) => global.browsers.iter().any(|shared| {
                // A view whose browser could not be made boots nothing.
                let live = Shared::lock(&shared.browser).is_some()
                    || Shared::lock(&shared.unborn)
                        .as_ref()
                        .is_some_and(|u| u.waiting.is_some() && !u.held());
                live && !shared.closing.load(Ordering::Relaxed)
                    && (shared.booting() || Shared::lock(&shared.loads).under_way())
            }),
            _ => false,
        })
        .unwrap_or(false)
}

/// Whether a view waits for its profile's request context, which CEF
/// readies with work it does not announce. One that has waited
/// [`crate::set_profile_wait`]'s time stops waiting, and its page fails:
/// one CEF never readies (storage it cannot set up) would otherwise keep
/// the pump turning for good.
fn unborn() -> bool {
    let now = Instant::now();
    let (waiting, late) = GLOBAL
        .try_with(|g| match g.try_borrow().as_deref() {
            Ok(Some(Ok(global))) => {
                let mut waiting = false;
                let mut late = Vec::new();
                for shared in &global.browsers {
                    let mut unborn = Shared::lock(&shared.unborn);
                    let Some(u) = unborn.as_mut() else {
                        continue;
                    };
                    match u.waiting {
                        // A profile held unready is no work of the web
                        // engine's, and its view's wait does not run out
                        // until the test lets it go: CEF's own work can
                        // keep the machine's clock running past any wait.
                        Some(w) if w.over(now) && !u.held() => {
                            u.waiting = None;
                            late.push((shared.clone(), w.wait));
                        }
                        Some(_) => waiting |= !u.held(),
                        None => {}
                    }
                }
                (waiting, late)
            }
            _ => (false, Vec::new()),
        })
        .unwrap_or_default();
    // Failed with the Global let go: the view hears of it on its own.
    for (shared, wait) in late {
        not_born(&shared, &not_ready(wait));
    }
    waiting
}

/// Why a view whose profile was not ready after `wait` shows no page.
fn not_ready(wait: Duration) -> String {
    format!(
        "its profile's storage was not ready after {} s",
        wait.as_secs_f64()
    )
}

/// A view's wait for its profile, starting now; `None` when it may not
/// wait at all.
fn waiting_from(wait: Duration) -> Option<Waiting> {
    (!wait.is_zero()).then(|| Waiting {
        since: Instant::now(),
        wait,
    })
}

/// How long a view waits for its profile, from when. The wait is the one
/// set when it started: a view already waiting keeps it when
/// [`crate::set_profile_wait`] changes it.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    since: Instant,
    wait: Duration,
}

impl Waiting {
    fn over(self, now: Instant) -> bool {
        now.duration_since(self.since) >= self.wait
    }
}

/// After a turn: a follow-up, unless the browser has been quiet long
/// enough.
fn follow_up(pump: &Pump) {
    let waiting = unborn();
    let mut st = pump.state.lock().unwrap_or_else(PoisonError::into_inner);
    if std::mem::take(&mut st.asked) || waiting {
        st.quiet = 0;
    } else {
        st.quiet += 1;
        if st.quiet >= QUIET_TURNS {
            drop(st);
            release_awake();
            return;
        }
    }
    let due = Instant::now() + FOLLOW_UP;
    if st.due.is_none_or(|d| due < d) {
        st.due = Some(due);
        pump.wake.notify_one();
    }
}

fn start_pump() -> Arc<Pump> {
    let pump = Arc::new(Pump {
        state: Mutex::default(),
        wake: Condvar::new(),
        post: Mutex::default(),
    });
    let p = pump.clone();
    std::thread::Builder::new()
        .name("ljos-webengine-pump".into())
        .spawn(move || {
            let mut st = p.state.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                match st.due {
                    None => st = p.wake.wait(st).unwrap_or_else(PoisonError::into_inner),
                    Some(due) => {
                        let now = Instant::now();
                        if due > now {
                            st = p
                                .wake
                                .wait_timeout(st, due - now)
                                .unwrap_or_else(PoisonError::into_inner)
                                .0;
                            continue;
                        }
                        st.due = None;
                        let post = p
                            .post
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .clone();
                        if let Some(post) = post
                            && !std::mem::replace(&mut st.posted, true)
                        {
                            // A full inbox makes the send wait, and whoever
                            // asks for work meanwhile (CEF's threads, the
                            // Engine thread) must not wait on this lock.
                            drop(st);
                            let q = p.clone();
                            post.send(move |_| {
                                q.state
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .posted = false;
                                hold_awake(false);
                                do_message_loop_work();
                                glib_turn();
                                if loading() {
                                    hold_awake(true);
                                }
                                follow_up(&q);
                            });
                            st = p.state.lock().unwrap_or_else(PoisonError::into_inner);
                        }
                    }
                }
            }
        })
        .expect("a thread for CEF's message pump");
    pump
}

/// On CEF's UI thread, after its work: the glib sources Chromium reads
/// the display from, which CEF's work leaves to the embedder (see
/// [`glib`]), and what to wait on for them until the next turn.
#[cfg(target_os = "linux")]
fn glib_turn() {
    thread_local! {
        static GLIB: RefCell<Option<Option<glib::Glib>>> = const { RefCell::new(None) };
    }
    let wait = GLIB.with(|g| {
        g.borrow_mut()
            .get_or_insert_with(glib::Glib::on_this_thread)
            .as_mut()
            .map(glib::Glib::turn)
    });
    if let Some(wait) = wait {
        glib::watch(wait, glib_due);
    }
}

#[cfg(not(target_os = "linux"))]
fn glib_turn() {}

/// A glib source of the UI thread is ready: a turn of glib alone. It is
/// no work CEF asked for, so it neither holds the browser awake nor runs
/// CEF's work; what a source hands Chromium asks CEF for work of its own.
#[cfg(target_os = "linux")]
fn glib_due() {
    let Some(pump) = PUMP.get() else {
        return;
    };
    let post = pump
        .post
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(post) = post {
        post.send(|_| glib_turn());
    }
}

/// CEF's work is done on `e`'s thread, and promised to it.
fn pump_into(e: &Engine) {
    let pump = PUMP.get_or_init(start_pump);
    let platform = Platform::of(e);
    let same = AWAKE
        .try_with(|a| {
            a.borrow()
                .0
                .as_ref()
                .is_some_and(|p| std::rc::Rc::ptr_eq(p, &platform))
        })
        .unwrap_or(false);
    if same {
        return;
    }
    *pump.post.lock().unwrap_or_else(PoisonError::into_inner) = Some(platform.poster());
    // A job handed to an engine that has gone never ran.
    pump.state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .posted = false;
    let _ = AWAKE.try_with(|a| *a.borrow_mut() = (Some(platform), None, Some(Instant::now())));
}

// --- start-up ---------------------------------------------------------------

struct Global {
    root: PathBuf,
    /// Where Chromium keeps the HTTP caches of the process
    /// (`--disk-cache-dir`), when it was told: empty for beside each
    /// profile.
    disk_cache: String,
    contexts: HashMap<String, Profile>,
    /// Answers a profile keeps only while the application runs, forgotten
    /// as CEF shuts down: what was asked, by whom, in which profile.
    this_run: Vec<(RequestContext, String, i32)>,
    /// Answers Chromium has for a profile that keeps none: the view that
    /// asked keeps them for its pages, and they go before the profile's
    /// next browser is made, and as CEF shuts down. Chromium asks only
    /// while it has no answer, and forgetting one as the page is given it
    /// takes it from the page too.
    every_time: Vec<(RequestContext, String, i32)>,
    /// Where each profile on disk writes down the answers it is not to
    /// keep (see [`FORGET_FILE`]).
    journals: Vec<(RequestContext, PathBuf)>,
    pages: Vec<std::rc::Weak<CefPage>>,
    /// Every browser made, until CEF says it has closed: a page whose
    /// engine has gone still has one, closing, that [`shutdown`] waits for.
    browsers: Vec<Arc<Shared>>,
}

thread_local! {
    static GLOBAL: RefCell<Option<Result<Global, String>>> = const { RefCell::new(None) };
}

wrap_app! {
    struct LjosApp;
    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(PumpHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct PumpHandler;
    impl BrowserProcessHandler {
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            want_work(delay_ms, false);
        }
    }
}

fn cef_string(s: &str) -> CefString {
    CefString::from(s)
}

fn path_string(p: &Path) -> CefString {
    CefString::from(p.to_string_lossy().as_ref())
}

/// Where a profile on disk was told to keep what it keeps, when it was.
fn named_storage(spec: &ProfileSpec) -> Option<&Path> {
    let path = Path::new(&spec.storage_path);
    (!spec.off_the_record && path.is_absolute()).then_some(path)
}

/// The profile whose place CEF starts from: the first profile made that
/// names where it keeps its data, else the starting view's. Views start
/// in no particular order, so the one starting CEF may be off the record,
/// or of a profile made after the one the application named first; that
/// one still gets its directory.
fn root_profile(e: &Engine, starting: &ProfileSpec) -> ProfileSpec {
    // Objects are kept in no order of their making.
    e.object_ids()
        .into_iter()
        .filter(|&id| e.is::<WebEngineProfile>(id))
        .map(|id| (WebEngineProfile::made(e, id), WebEngineProfile::spec(e, id)))
        .filter(|(_, spec)| named_storage(spec).is_some())
        .min_by_key(|(made, _)| *made)
        .map_or_else(|| starting.clone(), |(_, spec)| spec)
}

/// Where profiles keep what they keep. CEF keeps every profile of a
/// process under one directory, chosen as it starts: the place the first
/// profile on disk names is that directory (see [`root_profile`]), so an
/// application that names where its profile goes has it there. Profiles
/// made later, naming somewhere else, are kept under it and say so. One
/// running copy of an app holds it; a second runs from a directory of its
/// own and keeps nothing.
fn root_cache_path(e: &Engine, first: &ProfileSpec) -> PathBuf {
    let root = if let Some(named) = named_storage(first) {
        named.to_path_buf()
    } else if let Some(root) = std::env::var_os("LJOS_WEBENGINE_ROOT") {
        return PathBuf::from(root);
    } else {
        default_root()
    };
    if held_by_another_process(&root) {
        let app = app_name();
        let own = std::env::temp_dir().join(format!("ljos-webengine-{app}-{}", std::process::id()));
        e.log(
            LogLevel::Warning,
            crate::CATEGORY,
            format!(
                "{} is in use by another copy of this app; this one keeps its pages' data in {} until it ends",
                root.display(),
                own.display()
            ),
        );
        return own;
    }
    root
}

fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "ljos".to_owned())
}

/// The application's own data directory, as the platform names it.
fn default_root() -> PathBuf {
    let data = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    }
    .unwrap_or_else(std::env::temp_dir);
    data.join(app_name()).join("ljos-webengine")
}

/// Chromium marks the directory it runs from with a link to
/// "host-pid"; a second process may not use it.
fn held_by_another_process(root: &Path) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let Ok(target) = std::fs::read_link(root.join("SingletonLock")) else {
        return false;
    };
    let target = target.to_string_lossy();
    let Some(pid) = target
        .rsplit('-')
        .next()
        .and_then(|p| p.parse::<u32>().ok())
    else {
        return false;
    };
    pid != std::process::id() && Path::new(&format!("/proc/{pid}")).exists()
}

/// Chromium puts a socket in a new directory of the temporary one, and a
/// socket's path has at most 107 bytes. A temporary directory too deep for
/// that is swapped for the user's runtime directory, which is meant for
/// sockets.
fn short_temp_dir() {
    const ROOM: usize = 107 - "/org.chromium.Chromium.XXXXXX/SingletonSocket".len();
    let tmp = std::env::temp_dir();
    if tmp.as_os_str().len() <= ROOM {
        return;
    }
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR").filter(|r| r.len() <= ROOM) {
        // SAFETY: set once, before CEF starts any thread, from the thread
        // that starts it; nothing else in Ljós writes the environment.
        unsafe { std::env::set_var("TMPDIR", run) };
    }
}

// Left to itself, Chromium picks Wayland when the session says it is
// one (XDG_SESSION_TYPE), even with no Wayland display to reach, and
// then exits. It is told to use what the window itself can reach, as
// winit chooses: Wayland, else X11, else no display at all, which an
// off-screen page does not need.
fn ozone_platform(words: &[String]) -> Option<&'static str> {
    if !cfg!(target_os = "linux") || words.iter().any(|w| w.starts_with("--ozone-platform")) {
        return None;
    }
    let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    Some(if set("WAYLAND_DISPLAY") {
        "wayland"
    } else if set("DISPLAY") {
        "x11"
    } else {
        "headless"
    })
}

/// Whether Chromium runs with no display, as it does with
/// `--ozone-platform=headless` (the last such word wins). There it refuses
/// a page its location and reading the clipboard by itself unless the
/// profile has an answer, so the view is asked first (see [`ASK_FIRST`])
/// and its answer is the profile's.
fn runs_headless(words: &[String]) -> bool {
    words
        .iter()
        .rev()
        .find_map(|w| w.strip_prefix("--ozone-platform="))
        == Some("headless")
}

/// Set once Chromium starts with no display ([`runs_headless`]): a file's
/// page is then asked about by the view first as well, since Chromium
/// asks nobody.
static NO_DISPLAY: AtomicBool = AtomicBool::new(false);

/// What a page cannot have when Chromium runs with no display. A profile
/// keeps no answer for a page from a file, so Chromium refuses it even
/// one the view granted.
fn headless_warning(words: &[String]) -> Option<String> {
    runs_headless(words).then(|| {
        "the web engine runs with no display (--ozone-platform=headless): Chromium refuses \
         a page from a file its location and reading the clipboard, even when the view \
         grants them; run it with a Wayland or X11 display for those"
            .to_owned()
    })
}

/// The switch that keeps Chromium out of the login keychain, when the
/// engine runs on macOS, no profile keeps cookies on disk, and the
/// switches given leave it out.
///
/// Chromium on macOS reads the key that encrypts a profile's cookies from
/// a keychain item named "Chromium Safe Storage" as it starts, and macOS
/// asks the person for their login password before it hands the item to
/// a program it has not been told to trust (#586). A profile off the
/// record keeps no cookies on disk, so the prompt asks for a key that
/// encrypts nothing, and the item is one every CEF program shares, not
/// the application's own. A profile on disk keeps the keychain's key:
/// what it keeps stays encrypted with a key only the person's login
/// unlocks, and the person is asked once, with the application's name.
///
/// The switch is the process's, given as CEF starts, so the profiles made
/// by then decide it. A profile on disk made later is kept with the mock
/// keychain's fixed key, protected by the profile directory's permissions
/// as on Linux with no keyring. Chromium drops the cookies it cannot
/// decrypt, so a profile that was kept with one key loses its cookies
/// once when it is next opened with the other.
fn keychain_switch(macos: bool, on_disk: bool, words: &[String]) -> Option<&'static str> {
    const MOCK: &str = "--use-mock-keychain";
    let asked = words
        .iter()
        .any(|w| w == MOCK || w.starts_with("--use-mock-keychain="));
    (macos && !on_disk && !asked).then_some(MOCK)
}

/// Whether a profile the application has made by now, or the one CEF is
/// starting for, keeps what it keeps on disk.
fn any_profile_on_disk(e: &Engine, starting: &ProfileSpec) -> bool {
    !starting.off_the_record
        || e.object_ids()
            .into_iter()
            .filter(|&id| e.is::<WebEngineProfile>(id))
            .any(|id| !WebEngineProfile::spec(e, id).off_the_record)
}

fn initialize_cef(e: &Engine, first: &ProfileSpec) -> Result<Global, String> {
    let layout = layout().as_ref().map_err(Clone::clone)?;
    #[cfg(target_os = "macos")]
    {
        load_framework()?;
        // Before CEF starts: Chromium asks NSApp about the events it is
        // sending from the first one it handles.
        if let Err(why) = mac_app::answer_cef_app_protocol() {
            e.log(LogLevel::Warning, crate::CATEGORY, why);
        }
    }
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    pump_into(e);
    let first = &root_profile(e, first);

    // CEF reads switches from the command line it is given: the
    // executable and what LJOS_WEBENGINE_CHROMIUM_FLAGS asks for, never
    // the app's own arguments.
    let mut words = vec![
        std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "ljos".into()),
    ];
    if let Ok(flags) = std::env::var("LJOS_WEBENGINE_CHROMIUM_FLAGS") {
        words.extend(flags.split_whitespace().map(str::to_owned));
    }
    if let Some(platform) = ozone_platform(&words) {
        words.push(format!("--ozone-platform={platform}"));
    }
    NO_DISPLAY.store(runs_headless(&words), Ordering::Relaxed);
    if let Some(why) = headless_warning(&words) {
        e.log(LogLevel::Warning, crate::CATEGORY, why);
    }
    // Chromium has one place for the HTTP caches of a process, given as
    // it starts: the one the first profile on disk names.
    let disk_cache = match words
        .iter()
        .rev()
        .find_map(|w| w.strip_prefix("--disk-cache-dir="))
    {
        Some(asked) => asked.to_owned(),
        None if !first.off_the_record && Path::new(&first.cache_path).is_absolute() => {
            words.push(format!("--disk-cache-dir={}", first.cache_path));
            first.cache_path.clone()
        }
        None => String::new(),
    };
    // Chromium tries a page that failed again by itself, later and later,
    // for as long as it is shown. A view's load fails once and stays
    // failed until the application or the person reloads it, and a
    // browser trying again keeps CEF's work (and a test waiting on it)
    // going for minutes.
    if !words.iter().any(|w| w.ends_with("-auto-reload")) {
        words.push("--disable-auto-reload".to_owned());
    }
    let on_disk = any_profile_on_disk(e, first);
    if let Some(switch) = keychain_switch(cfg!(target_os = "macos"), on_disk, &words) {
        words.push(switch.to_owned());
    }
    let words: &'static [CString] = Vec::leak(
        words
            .into_iter()
            .filter_map(|w| CString::new(w).ok())
            .collect(),
    );
    let argv: &'static mut [*const c_char] =
        Vec::leak(words.iter().map(|w| w.as_ptr()).collect::<Vec<_>>());
    let args = MainArgs {
        argc: argv.len() as c_int,
        argv: argv.as_mut_ptr() as *mut *mut c_char,
    };

    short_temp_dir();
    let root = root_cache_path(e, first);
    let _ = std::fs::create_dir_all(&root);
    let settings = Settings {
        no_sandbox: 1,
        browser_subprocess_path: path_string(&layout.helper),
        multi_threaded_message_loop: 0,
        external_message_pump: 1,
        windowless_rendering_enabled: 1,
        command_line_args_disabled: 0,
        root_cache_path: path_string(&root),
        resources_dir_path: path_string(&layout.runtime),
        locales_dir_path: path_string(&layout.runtime.join("locales")),
        // On macOS the resources are the framework's own, which CEF finds
        // from these.
        framework_dir_path: layout
            .bundle
            .as_ref()
            .map(|(_, framework)| path_string(framework))
            .unwrap_or_default(),
        main_bundle_path: layout
            .bundle
            .as_ref()
            .map(|(bundle, _)| path_string(bundle))
            .unwrap_or_default(),
        log_file: path_string(&root.join("cef.log")),
        log_severity: LogSeverity::from(sys::cef_log_severity_t::LOGSEVERITY_ERROR),
        ..Default::default()
    };
    let mut app = LjosApp::new();
    if initialize(
        Some(&args),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    ) != 1
    {
        return Err(format!(
            "CEF did not start (see {})",
            root.join("cef.log").display()
        ));
    }
    Ok(Global {
        root,
        disk_cache,
        contexts: HashMap::new(),
        this_run: Vec::new(),
        every_time: Vec::new(),
        journals: Vec::new(),
        pages: Vec::new(),
        browsers: Vec::new(),
    })
}

/// CEF, started the first time a view needs it, for the profile of that
/// view.
fn with_global<R>(
    e: &Engine,
    first: &ProfileSpec,
    f: impl FnOnce(&mut Global) -> R,
) -> Result<R, String> {
    GLOBAL.with(|g| {
        let mut g = g.borrow_mut();
        let g = g.get_or_insert_with(|| initialize_cef(e, first));
        match g {
            Ok(g) => Ok(f(g)),
            Err(why) => Err(why.clone()),
        }
    })
}

/// A profile's request context. CEF readies one some time after making
/// it, and makes no browser in it before then: a view of a profile made a
/// moment ago waits for it (see [`Shared::unborn`]).
struct Profile {
    context: RequestContext,
    ready: Arc<Mutex<Readiness>>,
}

#[derive(Default)]
struct Readiness {
    ready: bool,
    /// Held unready by [`crate::hold_new_profiles`], from when the profile
    /// is made until a test lets it go.
    held: bool,
    /// Views whose browser waits for the context.
    waiting: Vec<std::sync::Weak<Shared>>,
}

wrap_request_context_handler! {
    struct ProfileReady {
        ready: Arc<Mutex<Readiness>>,
        journal: Option<PathBuf>,
        name: String,
        held: bool
    }
    impl RequestContextHandler {
        fn on_request_context_initialized(&self, context: Option<&mut RequestContext>) {
            // What a run that ended without shutting down left the
            // profile is forgotten before any page of this one is shown.
            if let (Some(context), Some(journal)) = (context.as_deref(), &self.journal) {
                for (origin, kind) in read_journal(journal) {
                    forget_answer(context, &origin, kind);
                }
                let _ = std::fs::remove_file(journal);
            }
            let mut readied = Shared::lock(&READIED);
            readied.storage.insert(self.name.clone());
            if self.held {
                readied.held.push((self.name.clone(), self.ready.clone()));
                return;
            }
            drop(readied);
            now_ready(&self.ready);
        }
    }
}

/// What tells one profile from another: pages of the same key share one.
fn profile_key(spec: &ProfileSpec) -> String {
    if spec.off_the_record {
        format!("\0otr:{}", spec.storage_name)
    } else {
        spec.storage_name.clone()
    }
}

/// The profiles kept on disk whose storage CEF has readied, by storage
/// name, and those of them [`crate::hold_new_profiles`] holds unready. One
/// kept off the record is neither: it has the same storage name as the one
/// on disk, and asking after that name means the one on disk.
#[derive(Default)]
struct Readied {
    storage: HashSet<String>,
    held: Vec<(String, Arc<Mutex<Readiness>>)>,
}

static READIED: LazyLock<Mutex<Readied>> = LazyLock::new(Mutex::default);

/// A profile is ready: the views that waited for it are made.
fn now_ready(ready: &Mutex<Readiness>) {
    let waiting = {
        let mut r = Shared::lock(ready);
        r.ready = true;
        r.held = false;
        std::mem::take(&mut r.waiting)
    };
    for shared in waiting.iter().filter_map(std::sync::Weak::upgrade) {
        born(&shared);
    }
}

pub(crate) fn profile_readied(storage_name: &str) -> bool {
    Shared::lock(&READIED).storage.contains(storage_name)
}

pub(crate) fn let_profile_go(storage_name: &str) -> bool {
    let gone: Vec<_> = {
        let mut readied = Shared::lock(&READIED);
        let (gone, kept) = std::mem::take(&mut readied.held)
            .into_iter()
            .partition(|(name, _)| name == storage_name);
        readied.held = kept;
        gone
    };
    for (_, ready) in &gone {
        now_ready(ready);
    }
    !gone.is_empty()
}

/// The request context of a profile: one per storage name, so views of
/// one profile share cookies and caches. One kept off the record is in
/// memory only.
fn context_for(
    e: &Engine,
    g: &mut Global,
    spec: &ProfileSpec,
) -> Option<(RequestContext, Arc<Mutex<Readiness>>)> {
    let key = profile_key(spec);
    if let Some(p) = g.contexts.get(&key) {
        return Some((p.context.clone(), p.ready.clone()));
    }
    if !spec.off_the_record {
        for why in ignored_paths(spec, &g.disk_cache) {
            e.log(LogLevel::Warning, crate::CATEGORY, why);
        }
    }
    let cache = if spec.off_the_record {
        String::new()
    } else {
        // CEF keeps a profile only under its root, which is where the
        // first profile asked to be.
        let path = match named_storage(spec) {
            Some(wanted) if wanted.starts_with(&g.root) => wanted.to_path_buf(),
            named => {
                let own = g.root.join(&spec.storage_name);
                if let Some(wanted) = named {
                    e.log(
                        LogLevel::Warning,
                        crate::CATEGORY,
                        format!(
                            "profile {:?} keeps its pages' data in {}, not {}: the web engine keeps every profile of a process under {}, where the first one is",
                            spec.storage_name,
                            own.display(),
                            wanted.display(),
                            g.root.display()
                        ),
                    );
                }
                own
            }
        };
        path.to_string_lossy().into_owned()
    };
    let settings = RequestContextSettings {
        cache_path: cef_string(&cache),
        persist_session_cookies: (!spec.off_the_record) as c_int,
        accept_language_list: cef_string(&spec.accept_language),
        ..Default::default()
    };
    // Held from the start, not from when CEF readies it: a view waiting
    // for it is no work of the web engine's however late CEF is.
    let held = crate::backend::holding_profiles() && !spec.off_the_record;
    let ready = Arc::new(Mutex::new(Readiness {
        held,
        ..Readiness::default()
    }));
    let journal = (!cache.is_empty()).then(|| Path::new(&cache).join(FORGET_FILE));
    let mut handler = ProfileReady::new(
        ready.clone(),
        journal.clone(),
        // Keyed as `g.contexts` is, so an off-the-record profile never
        // answers for the one on disk of its name.
        profile_key(spec),
        held,
    );
    let context = request_context_create_context(Some(&settings), Some(&mut handler))?;
    if let Some(journal) = journal {
        g.journals.push((context.clone(), journal));
    }
    g.contexts.insert(
        key,
        Profile {
            context: context.clone(),
            ready: ready.clone(),
        },
    );
    Some((context, ready))
}

/// What a profile on disk was told about where to keep things that the
/// web engine cannot do, each said once as its context is made: a path
/// must be absolute to mean anywhere, and the process has one HTTP cache
/// directory, the first profile's.
fn ignored_paths(spec: &ProfileSpec, disk_cache: &str) -> Vec<String> {
    let mut out = Vec::new();
    let name = &spec.storage_name;
    if !spec.storage_path.is_empty() && !Path::new(&spec.storage_path).is_absolute() {
        out.push(format!(
            "profile {name:?} ignores its persistentStoragePath {:?}: it is not an absolute path",
            spec.storage_path
        ));
    }
    if spec.cache_path.is_empty() {
        return out;
    }
    if !Path::new(&spec.cache_path).is_absolute() {
        out.push(format!(
            "profile {name:?} ignores its cachePath {:?}: it is not an absolute path",
            spec.cache_path
        ));
    } else if spec.cache_path != disk_cache {
        let instead = if disk_cache.is_empty() {
            "beside its data".to_owned()
        } else {
            format!("in {disk_cache}")
        };
        out.push(format!(
            "profile {name:?} ignores its cachePath {:?} and caches {instead}: the web engine has one HTTP cache directory per process, named by the first profile on disk",
            spec.cache_path
        ));
    }
    out
}

// --- one view's browser -----------------------------------------------------

/// The view's size, as CEF asks for it from its own callbacks.
#[derive(Clone, Copy)]
struct Geometry {
    width: f64,
    height: f64,
    scale: f64,
}

/// A picture of a `<select>`'s list, drawn over the page.
struct Popup {
    rect: Option<Rect>,
    shown: bool,
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

/// What a DevTools call is for.
enum Pending {
    Eval(u64),
    Isolated(i32),
    AddScript,
    FrameTree,
    /// The renderer of the boot page has what every page gets; refused, it
    /// says nothing of the renderer there is now (see [`Boot::refused`]).
    Boot,
    /// The blank page is out of the history.
    Forgot,
    /// The page heard whether it may do what it asked for; refused, the
    /// page waits on, and nothing else would say so.
    Answered,
    /// As [`Pending::Answered`], for the page of this origin, which asked
    /// for a `WebEnginePermission.PermissionType` the profile is not to
    /// keep.
    Heard(String, i32),
    /// The page asked Chromium to read the clipboard as one with the
    /// focus (see [`pass_to_chromium`]): it has Chromium's answer, and is
    /// focused as it is again once no other such read waits
    /// ([`Dev::focused`]); then as the one inside.
    Focused(Box<Pending>),
    /// What every page of the view is to get so that its questions come
    /// to the view, named as the log names it: refused, every question
    /// goes to Chromium unasked, and nothing else would say so.
    Setup(&'static str),
    /// Whether the page of this origin ran [`ASK_FIRST`]: one that did not
    /// has its questions answered by Chromium unasked, and nothing else
    /// would say so. [`Began`] is how the view stood as the page began,
    /// for the log to say if it did not.
    AsksFirst(String, Began),
    Ignore,
}

/// How a view stood as one of its pages began, which the log gives with
/// a page that began without [`ASK_FIRST`] (#542): the next time one
/// does, it says whether that page came before the renderer had what
/// every page gets, or long after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Began {
    /// [`Pending::Setup`] calls not answered yet: what every page gets,
    /// not yet known to be in the renderer.
    setup: usize,
    /// [`Dev::adding`].
    adding: usize,
    /// The blank page the view begins on, and what it waits for, were
    /// done ([`Boot::done`]).
    booted: bool,
    /// Since the view's browser was made, if [`attach`] saw it made.
    since: Option<Duration>,
}

impl fmt::Display for Began {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} of the calls that give every page the script were unanswered, as were {} of \
             the view's own scripts; its blank first page was {}",
            self.setup,
            self.adding,
            if self.booted { "done" } else { "not done" },
        )?;
        match self.since {
            Some(since) => write!(f, ", {} ms after its browser was made", since.as_millis()),
            None => Ok(()),
        }
    }
}

#[derive(Default)]
struct Dev {
    next_id: i32,
    pending: HashMap<i32, Pending>,
    main_frame: Option<String>,
    /// The isolated world's context in the main frame, by world number.
    contexts: HashMap<i32, i64>,
    /// Scripts waiting for their world to be made.
    waiting: HashMap<i32, Vec<(u64, String)>>,
    /// Worlds every new document gets.
    worlds: HashSet<i32>,
    /// The `userScripts` now installed.
    installed: Vec<String>,
    /// `userScripts` sent and not yet answered: not yet in the renderer.
    adding: usize,
    /// The origin of every context scripts run in, in any frame.
    origins: HashMap<i64, String>,
    /// The frame of every context that is its document's own world, not
    /// an isolated one: a message is taken only from the main frame's.
    page_worlds: HashMap<i64, String>,
    /// Reads Chromium hears as from a page with the focus, not yet
    /// answered. Focus emulation is one switch for the page, so it is on
    /// from the first until the last has its answer: a page may read
    /// twice at once, and each of its frames may.
    focused: usize,
    /// When [`attach`] began the view's browser: [`Began::since`].
    made: Option<Instant>,
}

impl Dev {
    fn call(&mut self, method: &str, params: Json, pending: Pending) -> Vec<u8> {
        self.next_id += 1;
        let id = self.next_id;
        self.pending.insert(id, pending);
        serde_json::to_vec(&json!({ "id": id, "method": method, "params": params }))
            .unwrap_or_default()
    }

    /// The world `world` in every document from the next on.
    fn world_for_new_documents(&mut self, world: i32, out: &mut Vec<Vec<u8>>) {
        if world != 0 && self.worlds.insert(world) {
            out.push(self.call(
                "Page.addScriptToEvaluateOnNewDocument",
                json!({ "source": "", "worldName": world_name(world) }),
                Pending::Ignore,
            ));
        }
    }
}

fn world_name(world: i32) -> String {
    format!("ljos-world-{world}")
}

/// The pictures a page painted, in two buffers taking turns: the one on
/// screen, which a display list may still be drawing, and the one before,
/// which nothing draws by the next paint and is written again in place.
#[derive(Default)]
struct Frames {
    shown: Option<ImageHandle>,
    /// The picture before `shown`, and where `shown` differs from it.
    spare: Option<(ImageHandle, Vec<PixelRect>)>,
}

/// How long the profile of a view keeps what the view answered a page
/// (`WebEngineProfile.persistentPermissionsPolicy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keep {
    /// The profile keeps nothing: only the view answered remembers, while
    /// it lives, so its pages are not asked again and another view's are.
    Never,
    /// Until the application ends, of a profile on disk.
    ThisRun,
    /// As long as the profile does: on disk, or in memory for one off the
    /// record, which ends with the application anyway.
    Always,
}

impl Keep {
    fn of(spec: &ProfileSpec) -> Self {
        match spec.permissions_policy {
            permissions_policy::ASK_EVERY_TIME => Keep::Never,
            permissions_policy::STORE_IN_MEMORY if !spec.off_the_record => Keep::ThisRun,
            _ => Keep::Always,
        }
    }
}

struct Shared {
    /// What the profile keeps of the view's answers.
    keep: Keep,
    /// What the view answered, by origin and permission type, when the
    /// profile keeps nothing ([`Keep::Never`]).
    answered: Mutex<HashMap<(String, i32), bool>>,
    sink: Sink,
    geometry: Mutex<Geometry>,
    zoom: Mutex<f64>,
    frame: Mutex<Frames>,
    popup: Mutex<Popup>,
    /// The loads of the main frame, and what the view was told of them.
    loads: Mutex<Loads>,
    dev: Mutex<Dev>,
    closing: AtomicBool,
    browser: Mutex<Option<::cef::Browser>>,
    observer: Mutex<Option<Registration>>,
    /// The URL the view was given, and asked about: the browser going
    /// there is not asked about again. Only that URL, and only until the
    /// main frame starts there or shows it within the document; a load
    /// refused before it starts leaves it here, and the page going
    /// anywhere else is asked about.
    typed: Mutex<Option<String>>,
    /// What the page asked and the view has not answered yet, by the id
    /// the view answers with.
    asked: Mutex<HashMap<u64, Asked>>,
    boot: Mutex<Boot>,
    /// What makes the browser, while its profile's request context is not
    /// ready yet; what the view asks meanwhile is kept here.
    unborn: Mutex<Option<Unborn>>,
    /// A browser CEF makes for the view, not made yet: what it gets once
    /// it is (see [`adopt`]).
    adopting: Mutex<Option<(Start, Made)>>,
    /// The new windows this page opened in views that CEF has not made
    /// yet, by CEF's popup id, with the address each was to show.
    popups: Mutex<HashMap<c_int, (std::sync::Weak<Shared>, String)>>,
    /// Which profile the page is in (see [`profile_key`]).
    profile: OnceLock<String>,
    /// The page's DevTools, while a view shows them.
    inspector: Mutex<Option<Arc<Inspector>>>,
    /// The view's own user agent override (see [`agent_params`]), put back
    /// after a front end that changed it goes.
    agent: Mutex<Json>,
    /// Pages run their scripts (`settings.javascriptEnabled`).
    javascript: AtomicBool,
    /// What a page with no background of its own is drawn on.
    background: Mutex<[u8; 4]>,
    /// The background the browser was made with. One made on an opaque
    /// colour never shows what is behind it (see [`Shared::can_draw_on`]).
    made_on: Mutex<[u8; 4]>,
    /// The log has said that of this browser.
    said_opaque: AtomicBool,
    /// Chromium shows a page of its own about a load that failed
    /// (`settings.errorPageEnabled`); see [`document_paused`].
    error_pages: AtomicBool,
    /// What the view told the browser from inside one of CEF's callbacks,
    /// in order, until that returns.
    acts: Mutex<Vec<Act>>,
}

/// How the browser a view shows its pages in came to be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Made {
    /// The view asked for it: it starts on a blank page (see [`Boot`]).
    Asked,
    /// A page opened it for its new window, and shows what that page
    /// asked for in it.
    Opened,
}

/// A browser waiting for its profile (see [`Profile`]), or one that could
/// not be made, which the view's next page makes again.
struct Unborn {
    start: Start,
    context: RequestContext,
    ready: Arc<Mutex<Readiness>>,
    focus: Option<bool>,
    /// Its wait for the profile; `None` once it stopped waiting with no
    /// browser made.
    waiting: Option<Waiting>,
}

impl Unborn {
    /// Its profile is held unready (see [`crate::hold_new_profiles`]).
    fn held(&self) -> bool {
        Shared::lock(&self.ready).held
    }
}

/// The blank page a browser starts on. What every page gets (the
/// notifications script, the view's scripts) is told to a renderer that
/// is not there yet, and may reach it after the first page's scripts ran;
/// on a blank page it is in before any page of the view's loads. The view
/// hears nothing of that page.
#[derive(Default)]
struct Boot {
    /// Calls the renderer answers after what every page gets, not yet
    /// answered: one when the browser is made, and one more each time the
    /// view's scripts change after the browser is made and before its
    /// first page loads. Scripts set before the browser is made are in its
    /// start, and are told before the first call.
    untold: usize,
    /// How many of those calls Chromium refused, as it does when the
    /// renderer they were for is not the blank page's any more: each is
    /// asked again, up to [`BOOT_ASKED_AGAIN`] times.
    refused: usize,
    /// The blank page loaded.
    loaded: bool,
    /// Where the view asked to go before both: it goes there then.
    url: Option<String>,
    /// The scripts the view was given as its URL before both: they run in
    /// the blank page then, before the view goes anywhere.
    scripts: Vec<String>,
    /// The blank page is still in the history behind the view's pages.
    behind: bool,
    /// The view's first page began: a redirect before the blank page goes
    /// is a later page.
    begun: bool,
    /// The view's first page asked for the blank page to go.
    forgetting: bool,
    /// The view asked for a picture before there was one to draw: the
    /// page is drawn once the blank one is in.
    redraw: bool,
}

impl Boot {
    fn done(&self) -> bool {
        self.untold == 0 && self.loaded
    }

    /// Whether a main frame going to `url` is the view's first page, which
    /// it is only once.
    fn first_page_began(&mut self, url: &str) -> bool {
        if !self.behind || self.begun || url == "about:blank" {
            return false;
        }
        self.begun = true;
        true
    }
}

/// How often a view asks again whether the renderer has what every page
/// gets. A renderer is swapped once as the blank page loads; one that
/// refuses this often is not going to say, and the first page goes anyway.
const BOOT_ASKED_AGAIN: usize = 8;

/// Asks whether the renderer has what every page gets: it answers this
/// after all that came before it.
fn ask_booted(dev: &mut Dev) -> Vec<u8> {
    dev.call(
        "Runtime.evaluate",
        json!({ "expression": "0" }),
        Pending::Boot,
    )
}

/// Every new document gets `scripts`; while the view's first page still
/// waits for the blank one, it waits for these too.
fn install_before_first_page(
    dev: &mut Dev,
    boot: &mut Boot,
    scripts: &[Script],
    out: &mut Vec<Vec<u8>>,
) {
    install_scripts(dev, scripts, false, out);
    if !boot.done() {
        boot.untold += 1;
        out.push(ask_booted(dev));
    }
}

/// A question of the page waiting for the view's answer.
enum Asked {
    Prompt {
        prompt: u64,
        callback: PermissionPromptCallback,
        /// Who asked, and the `WebEnginePermission.PermissionType` of
        /// what: what the profile keeps of the answer.
        origin: String,
        kind: i32,
    },
    Media {
        callback: MediaAccessCallback,
        /// What the page asked for, all of it given if allowed.
        flags: u32,
        /// The frame that asked; its document going refuses the question.
        frame: String,
    },
    /// Asked by the page's script of [`ASK_FIRST`] before Chromium hears
    /// of it: to show notifications, which CEF never asks about, or for
    /// its location or to read the clipboard, which Chromium with no
    /// display refuses unasked unless the profile has an answer. The
    /// page's call waits there until the view answers.
    Scripted {
        /// Where the page's script runs.
        context: i64,
        /// The question's number there.
        number: u64,
        origin: String,
        /// The `WebEnginePermission.PermissionType`.
        kind: i32,
    },
}

impl Asked {
    /// Who asks, for what; a camera or microphone is asked each time.
    fn key(&self) -> Option<(String, i32)> {
        match self {
            Asked::Prompt { origin, kind, .. } => Some((origin.clone(), *kind)),
            Asked::Scripted { origin, kind, .. } => Some((origin.clone(), *kind)),
            Asked::Media { .. } => None,
        }
    }

    /// The question goes to the view, or is answered as the view answered
    /// it before, if it is to be.
    fn ask(self, shared: &Shared, id: u64) {
        let before = self
            .key()
            .and_then(|key| Shared::lock(&shared.answered).get(&key).copied());
        if let Some(allow) = before {
            // Chromium's own prompt as well as the script's: either way
            // the view hears nothing of it.
            if let Some((origin, kind)) = self.key() {
                shared.sink.send(Ev::Note(not_asked(
                    &origin,
                    kind,
                    Unasked::AnsweredBefore(allow),
                )));
            }
            self.answer(allow, shared);
            return;
        }
        let event = match &self {
            Asked::Prompt { origin, kind, .. } => Ev::Permission {
                id,
                origin: origin.clone(),
                kind: *kind,
            },
            Asked::Scripted { origin, kind, .. } => Ev::Permission {
                id,
                origin: origin.clone(),
                kind: *kind,
            },
            Asked::Media { .. } => return,
        };
        Shared::lock(&shared.asked).insert(id, self);
        shared.sink.send(event);
    }

    fn answer(self, allow: bool, shared: &Shared) {
        told_work();
        let key = self.key();
        let give = |write: &dyn Fn() -> std::io::Result<()>| {
            written_then_kept(&shared.answered, shared.keep, key.clone(), allow, write)
        };
        match self {
            Asked::Prompt {
                callback,
                origin,
                kind,
                ..
            } => {
                // Chromium keeps the answer as the origin's; what the
                // profile is not to keep goes once the page has it. One it
                // could not write down might outlive a run that ends
                // badly, so the page has no answer from the view at all.
                if let Err(why) = give(&|| write_down(shared, &origin, kind)) {
                    not_written(&origin, &why);
                    callback.cont(PermissionRequestResult::IGNORE);
                    return;
                }
                callback.cont(if allow {
                    PermissionRequestResult::ACCEPT
                } else {
                    PermissionRequestResult::DENY
                });
                kept(shared, &origin, kind);
            }
            Asked::Media {
                callback, flags, ..
            } if allow => callback.cont(flags),
            Asked::Media { callback, .. } => callback.cancel(),
            Asked::Scripted {
                context,
                number,
                origin,
                kind,
            } => {
                // The profile keeps the answer, as it does one to a prompt,
                // and Chromium follows it without asking again. It keeps
                // none for a file's page: notifications are refused it
                // below, and with no display Chromium refuses it the rest
                // (see the binding).
                let profile = if origin.starts_with("file:") {
                    None
                } else {
                    shared.host().and_then(|h| h.request_context())
                };
                let written = give(&|| match profile {
                    Some(_) => write_down(shared, &origin, kind),
                    None => Ok(()),
                });
                if let Some(profile) = profile {
                    if let Err(why) = written {
                        // Chromium is not told: the page hears what it
                        // had, and nothing is left to forget.
                        not_written(&origin, &why);
                        pass_to_chromium(shared, context, number, Pending::Answered);
                        return;
                    }
                    let origin = cef_string(&origin);
                    for setting in content_settings(kind) {
                        profile.set_content_setting(
                            Some(&origin),
                            Some(&origin),
                            *setting,
                            if allow {
                                ContentSettingValues::ALLOW
                            } else {
                                ContentSettingValues::BLOCK
                            },
                        );
                    }
                }
                // Chromium refuses a file's page whatever the view said,
                // but only once the page has been seen for a while: one
                // nobody sees would wait for ever.
                if kind == NOTIFICATIONS_KIND && origin.starts_with("file:") {
                    refuse_page(shared, context, number);
                    return;
                }
                // The page asks Chromium now, which says what the view
                // did; what the profile is not to keep goes once it has.
                let then = if shared.keep == Keep::Always || origin.starts_with("file:") {
                    Pending::Answered
                } else {
                    Pending::Heard(origin, kind)
                };
                // Chromium reads the clipboard only for a page with the
                // focus, which the view's question may have taken; the
                // page had it when it asked (see the binding).
                let then = if allow && kind == CLIPBOARD_READ_KIND {
                    Pending::Focused(Box::new(then))
                } else {
                    then
                };
                pass_to_chromium(shared, context, number, then);
            }
        }
    }
}

/// The view's answer is written down to be forgotten, by `write`, and only
/// then remembered by a view whose profile keeps nothing: one that could
/// not be written is not given, so a page asking again is asked again.
/// `answered` is not held while the disk is written to.
fn written_then_kept(
    answered: &Mutex<HashMap<(String, i32), bool>>,
    keep: Keep,
    key: Option<(String, i32)>,
    allow: bool,
    write: &dyn Fn() -> std::io::Result<()>,
) -> std::io::Result<()> {
    write()?;
    if keep == Keep::Never
        && let Some(key) = key
    {
        Shared::lock(answered).insert(key, allow);
    }
    Ok(())
}

/// The page has the view's answer to `origin` asking for `kind`: the
/// profile keeps it as long as it is to.
fn kept(shared: &Shared, origin: &str, kind: i32) {
    if shared.keep == Keep::Always {
        return;
    }
    let Some(context) = shared.host().and_then(|h| h.request_context()) else {
        return;
    };
    GLOBAL.with(|g| {
        if let Some(Ok(g)) = &mut *g.borrow_mut() {
            let kept = (context, origin.to_owned(), kind);
            let list = match shared.keep {
                Keep::Never => &mut g.every_time,
                _ => &mut g.this_run,
            };
            push_once(list, kept, same_context);
        }
    });
}

fn same_context(a: &RequestContext, b: &RequestContext) -> bool {
    a.is_same(Some(&mut b.clone())) == 1
}

/// A page that asks again, as one that keeps asking for notifications
/// does, is answered again: what its profile is to forget is listed once.
/// Whether it was new.
fn push_once<C>(
    list: &mut Vec<(C, String, i32)>,
    kept: (C, String, i32),
    same: impl Fn(&C, &C) -> bool,
) -> bool {
    let listed = list
        .iter()
        .any(|(c, origin, kind)| *kind == kept.2 && *origin == kept.1 && same(c, &kept.0));
    if !listed {
        list.push(kept);
    }
    !listed
}

/// The file in a profile's directory listing the answers Chromium keeps
/// on disk that the profile is not to keep. Each is written there before
/// the page has it and forgotten as the application shuts down; an
/// application that ends without shutting down leaves them listed, and
/// they are forgotten as the profile is next made.
const FORGET_FILE: &str = "ljos-forget-answers";

/// `origin` is to be given an answer to asking for `kind` that its profile
/// on disk is not to keep: it goes in the profile's journal first, so a
/// run that ends any way at all has it forgotten.
fn write_down(shared: &Shared, origin: &str, kind: i32) -> std::io::Result<()> {
    if shared.keep == Keep::Always {
        return Ok(());
    }
    let Some(mut context) = shared.host().and_then(|h| h.request_context()) else {
        return Ok(());
    };
    // One already listed is in the journal since it was first given.
    let journal = GLOBAL.with(|g| match g.try_borrow().as_deref() {
        Ok(Some(Ok(g)))
            if !g.this_run.iter().chain(&g.every_time).any(|(c, o, k)| {
                *k == kind && o == origin && c.is_same(Some(&mut context)) == 1
            }) =>
        {
            g.journals
                .iter()
                .find(|(c, _)| c.is_same(Some(&mut context)) == 1)
                .map(|(_, path)| path.clone())
        }
        _ => None,
    });
    match journal {
        Some(journal) => append_journal(&journal, origin, kind),
        None => Ok(()),
    }
}

fn append_journal(journal: &Path, origin: &str, kind: i32) -> std::io::Result<()> {
    use std::io::Write as _;
    let line = format!("{kind}\t{origin}\n");
    if let Some(dir) = journal.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(journal)?;
    file.write_all(line.as_bytes())?;
    file.sync_data()
}

/// The view's answer to `origin` could not be written down to be forgotten.
fn not_written(origin: &str, why: &std::io::Error) {
    eprintln!(
        "ljos_webengine: the answer to {origin} was not given: its profile could not write it down to forget it ({why})"
    );
}

/// The answers a journal lists; a line that is not one is skipped.
fn read_journal(journal: &Path) -> Vec<(String, i32)> {
    std::fs::read_to_string(journal)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (kind, origin) = line.split_once('\t')?;
            Some((origin.to_owned(), kind.parse().ok()?))
        })
        .collect()
}

/// The profile of `context` forgets what `origin` was answered asking for
/// `kind`: the page is asked again.
fn forget_answer(context: &RequestContext, origin: &str, kind: i32) {
    let origin = cef_string(origin);
    for setting in content_settings(kind) {
        context.set_content_setting(
            Some(&origin),
            Some(&origin),
            *setting,
            ContentSettingValues::DEFAULT,
        );
    }
}

/// The page's question `number` in `context` goes on to Chromium; `then`
/// is done once the page has Chromium's answer. A [`Pending::Focused`]
/// one is heard by Chromium as from a page with the focus, which Chromium
/// looks at as the page's call starts, before this call is answered.
fn pass_to_chromium(shared: &Shared, context: i64, number: u64, then: Pending) {
    answer_page(shared, context, &number.to_string(), then);
}

/// The page's question `number` in `context`, for notifications, is
/// refused without Chromium hearing of it.
fn refuse_page(shared: &Shared, context: i64, number: u64) {
    let refused = format!("{number}, \"denied\"");
    answer_page(shared, context, &refused, Pending::Answered);
}

/// The script of [`ASK_FIRST`] in `context` is told `answer`: a question's
/// number, and what the page hears if Chromium is not to be asked.
fn answer_page(shared: &Shared, context: i64, answer: &str, then: Pending) {
    let mut dev = Shared::lock(&shared.dev);
    let mut out = Vec::new();
    if matches!(then, Pending::Focused(_)) {
        dev.focused += 1;
        if dev.focused == 1 {
            out.push(focus_emulated(&mut dev, true));
        }
    }
    out.push(dev.call(
        "Runtime.evaluate",
        json!({
            "expression": format!("globalThis.{ANSWERED}({answer})"),
            "contextId": context,
            "awaitPromise": true,
        }),
        then,
    ));
    drop(dev);
    shared.send_dev(out);
}

/// Whether the page is taken to have the focus whatever it has.
fn focus_emulated(dev: &mut Dev, on: bool) -> Vec<u8> {
    dev.call(
        "Emulation.setFocusEmulationEnabled",
        json!({ "enabled": on }),
        Pending::Ignore,
    )
}

/// What a page's script calls to ask the view, with `kind:number`.
const ASKING: &str = "__ljosPermission";
/// What the view calls in the page's script when it answered.
const ANSWERED: &str = "__ljosAnswered";

/// Every document's way of asking for notifications, its location or to
/// read the clipboard, which asks the view first while the page has no
/// answer yet, with the `WebEnginePermission.PermissionType` and the
/// question's number; the page's call goes on to Chromium once the view
/// answered. Chromium with no display refuses a page its location and the
/// clipboard without asking anyone, but follows an answer the profile has,
/// so the view's answer is the profile's before Chromium hears of it, and
/// a view is asked the same way with a display or without. The binding is
/// looked for when the page asks: it may come to a new document after this
/// script does. `EVERY_TIME` is whether the view is asked even then, as a
/// profile that keeps no answer is: Chromium has the last one until the
/// view's forgetting reaches it, which a page asking again at once comes
/// before.
const ASK_FIRST: &str = r#"((EVERY_TIME, MARK) => {
  const waiting = new Map();
  let next = 0;
  // Settles once the page has its answer: Chromium's, or `refused` in its
  // place.
  Object.defineProperty(globalThis, "__ljosAnswered", {
    value: (number, refused) => {
      const question = waiting.get(number);
      waiting.delete(number);
      if (!question) return;
      question.go(refused);
      return question.answer.then(() => true, () => false);
    }
  });
  // The view's log says why a question goes to Chromium without the view
  // asked (`unasked_in_console`); the console is the one the page had
  // before its own scripts ran, and `MARK` is known to this script alone
  // (`null` when the view could not make one: then nothing is said). The
  // view cannot tell which frame wrote a console line, so the line names
  // the frame's origin: its document's, which a srcdoc frame inherits
  // where its address (`about:srcdoc`) would say "null".
  const info = console.info.bind(console);
  const origin = self.origin;
  const unasked = (kind, why) => {
    if (MARK !== null) info(MARK + kind + " " + why + " " + origin);
  };
  // `call` once the view has answered `kind`, if `unanswered` says the
  // page has no answer yet; what `call` gives is what the page is given.
  const first = (kind, unanswered, call) => {
    const asking = globalThis.__ljosPermission;
    const question = {};
    let ask;
    try { ask = EVERY_TIME || unanswered(); } catch { ask = true; }
    if (typeof asking !== "function") unasked(kind, "binding");
    const asked = typeof asking !== "function"
      ? Promise.resolve()
      : Promise.resolve(ask).then(ask => {
          if (!ask) return unasked(kind, "answered");
          return new Promise(go => {
            const number = ++next;
            question.go = go;
            waiting.set(number, question);
            asking(kind + ":" + number);
          });
        });
    const answer = asked.then(refused => refused === undefined ? call() : refused);
    question.answer = answer;
    return answer;
  };
  // Whether the page has no answer to `name` yet; one that cannot tell
  // asks.
  const prompting = name => () => {
    const permissions = globalThis.navigator && navigator.permissions;
    return permissions && typeof permissions.query === "function"
      ? permissions.query({ name }).then(s => s.state === "prompt", () => true)
      : true;
  };

  const N = globalThis.Notification;
  if (N && typeof N.requestPermission === "function") {
    const request = N.requestPermission.bind(N);
    N.requestPermission = function requestPermission(callback) {
      const answer = first(7, () => N.permission === "default", () => request());
      if (typeof callback === "function") answer.then(callback);
      return answer;
    };
  }

  const G = globalThis.Geolocation && Geolocation.prototype;
  if (G && typeof G.getCurrentPosition === "function" && typeof G.watchPosition === "function") {
    const current = G.getCurrentPosition, watch = G.watchPosition, clear = G.clearWatch;
    const location = prompting("geolocation");
    // A call Chromium would refuse at once (no callback) is refused at once.
    G.getCurrentPosition = function getCurrentPosition(...args) {
      if (typeof args[0] !== "function") return current.apply(this, args);
      first(8, location, () => { current.apply(this, args); });
    };
    // A watch is the page's own number, its Chromium one once asked.
    const watches = new Map();
    let watched = 0;
    G.watchPosition = function watchPosition(...args) {
      if (typeof args[0] !== "function") return watch.apply(this, args);
      const id = ++watched;
      watches.set(id, undefined);
      first(8, location, () => { if (watches.has(id)) watches.set(id, watch.apply(this, args)); });
      return id;
    };
    // The id is a Web IDL long, as Chromium's is: "1" is the watch 1.
    G.clearWatch = function clearWatch(id) {
      id = id | 0;
      const real = watches.get(id);
      watches.delete(id);
      if (real !== undefined) clear.call(this, real);
    };
  }

  // Chromium refuses a page without the focus the clipboard before
  // asking anyone, and so does this; one with it keeps it for Chromium
  // until the page hears (see `pass_to_chromium`).
  const C = globalThis.Clipboard && Clipboard.prototype;
  const focused = globalThis.Document && Document.prototype.hasFocus;
  if (C) {
    const clipboard = prompting("clipboard-read");
    for (const name of ["read", "readText"]) {
      const read = C[name];
      if (typeof read !== "function") continue;
      C[name] = { [name](...args) {
        if (typeof focused === "function" && !focused.call(document)) {
          unasked(9, "unfocused");
          return read.apply(this, args);
        }
        return first(9, clipboard, () => read.apply(this, args));
      } }[name];
    }
  }
})"#;

/// [`ASK_FIRST`] for a profile that keeps answers as `keep` says.
fn ask_first_script(keep: Keep) -> String {
    let mark = serde_json::to_string(&unasked_mark()).expect("a mark is JSON");
    format!("{ASK_FIRST}({}, {mark});", keep == Keep::Never)
}

/// The ids of the questions pages ask, unique in the process.
static QUESTIONS: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// The engine of each browser's view, to ask the view there and then
    /// what the browser may do; CEF calls on the Engine thread.
    static ENGINES: RefCell<Vec<(std::sync::Weak<Shared>, WeakEngine)>> =
        const { RefCell::new(Vec::new()) };
}

/// The engine `shared`'s view lives in, while it does.
fn engine_of(shared: &Shared) -> Option<Engine> {
    ENGINES.with(|engines| {
        engines
            .borrow()
            .iter()
            .find(|(s, _)| std::ptr::eq(s.as_ptr(), shared))
            .and_then(|(_, e)| e.upgrade())
    })
}

impl Shared {
    fn lock<'a, T>(m: &'a Mutex<T>) -> std::sync::MutexGuard<'a, T> {
        m.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The browser's host, for telling it something on its own account:
    /// what it is told becomes work for its UI thread that CEF does not
    /// announce. What the view tells it goes through [`CefPage::host`].
    fn host(&self) -> Option<BrowserHost> {
        own_work();
        Self::lock(&self.browser).as_ref().and_then(|b| b.host())
    }

    /// A view's side of a browser not made yet: on its blank first page.
    fn new(keep: Keep, sink: Sink, geometry: Geometry, zoom: f64) -> Self {
        Self {
            keep,
            sink,
            geometry: Mutex::new(geometry),
            zoom: Mutex::new(zoom),
            frame: Mutex::default(),
            popup: Mutex::new(Popup {
                rect: None,
                shown: false,
                pixels: Vec::new(),
                width: 0,
                height: 0,
            }),
            loads: Mutex::default(),
            dev: Mutex::default(),
            closing: AtomicBool::new(false),
            browser: Mutex::default(),
            observer: Mutex::default(),
            typed: Mutex::default(),
            asked: Mutex::default(),
            answered: Mutex::default(),
            boot: Mutex::new(Boot {
                behind: true,
                ..Boot::default()
            }),
            unborn: Mutex::default(),
            adopting: Mutex::default(),
            popups: Mutex::default(),
            profile: OnceLock::new(),
            inspector: Mutex::default(),
            agent: Mutex::new(agent_params("", "")),
            javascript: AtomicBool::new(true),
            background: Mutex::default(),
            made_on: Mutex::default(),
            said_opaque: AtomicBool::new(false),
            error_pages: AtomicBool::new(true),
            acts: Mutex::default(),
        }
    }

    fn send_dev(&self, messages: Vec<Vec<u8>>) {
        if messages.is_empty() {
            return;
        }
        if let Some(host) = self.host() {
            for m in messages {
                host.send_dev_tools_message(Some(&m));
            }
        }
    }

    /// What the page's DevTools front end sent, passed to the page.
    fn pass_inspected(&self) {
        // A browser waiting for its profile hears them once it is made.
        if Self::lock(&self.browser).is_none() {
            return;
        }
        let Some(inspector) = Self::lock(&self.inspector).clone() else {
            return;
        };
        let mut out = {
            let mut dev = Self::lock(&self.dev);
            inspector.take(|| {
                dev.next_id += 1;
                dev.next_id
            })
        };
        // What one that went left is put back before what the next sent.
        let mut messages = self.undo(&out.left);
        messages.append(&mut out.messages);
        self.send_dev(messages);
    }

    /// The page's DevTools front end, if any, goes.
    fn close_inspector(&self) {
        // Let go before the page is told anything: CEF may answer at once,
        // and the answer is passed on under this same lock.
        let inspector = Self::lock(&self.inspector).take();
        if let Some(inspector) = inspector {
            inspector.close();
            let left = inspector.left();
            if !self.closing.load(Ordering::Relaxed) && Self::lock(&self.browser).is_some() {
                let out = self.undo(&left);
                self.send_dev(out);
            }
        }
    }

    /// The calls that put back what front ends that went changed: a page
    /// stopped at one's breakpoint goes on, its highlight and emulation
    /// go, and the domains it turned on go off. The view's own stay on.
    fn undo(&self, left: &BTreeSet<String>) -> Vec<Vec<u8>> {
        if left.is_empty() {
            return Vec::new();
        }
        let mut dev = Self::lock(&self.dev);
        let mut out: Vec<Vec<u8>> = inspector::undo(left)
            .into_iter()
            .map(|(method, params)| dev.call(&method, params, Pending::Ignore))
            .collect();
        if left.iter().any(|m| inspector::AGENT.contains(&m.as_str())) {
            let agent = Self::lock(&self.agent).clone();
            out.push(dev.call("Emulation.setUserAgentOverride", agent, Pending::Ignore));
        }
        if left.contains(SCRIPTS_OFF) && !self.javascript.load(Ordering::Relaxed) {
            out.push(scripts_off(&mut dev, true));
        }
        let color = *Self::lock(&self.background);
        if left.contains(DRAW_ON) && color != *Self::lock(&self.made_on) && self.can_draw_on(color)
        {
            out.push(draw_on(&mut dev, color));
        }
        if left.iter().any(|m| m.starts_with("Fetch.")) && !self.error_pages.load(Ordering::Relaxed)
        {
            out.push(hold_documents(&mut dev, true));
        }
        out
    }

    /// Whether the browser can draw its pages on `color`: Chromium composes
    /// one made on an opaque colour over that colour, whatever its pages
    /// are told since. Making every browser see-through instead would lose
    /// the dark canvas of a page whose `color-scheme` is dark, which
    /// Chromium only gives one made opaque.
    fn can_draw_on(&self, color: [u8; 4]) -> bool {
        color[3] == u8::MAX || Self::lock(&self.made_on)[3] != u8::MAX
    }

    /// The call that draws the view's pages on `color`; when the browser
    /// cannot, none, and the log says so once.
    fn draw(&self, color: [u8; 4]) -> Option<Vec<u8>> {
        if self.can_draw_on(color) {
            return Some(draw_on(&mut Self::lock(&self.dev), color));
        }
        if !self.said_opaque.swap(true, Ordering::Relaxed)
            && let Some(e) = engine_of(self)
        {
            e.log(
                LogLevel::Warning,
                crate::CATEGORY,
                "WebEngineView.backgroundColor: a view whose browser was made on an opaque \
                 colour cannot become see-through; it stays on the colour it had",
            );
        }
        None
    }

    /// Whether the browser is still on its blank first page.
    fn booting(&self) -> bool {
        !Self::lock(&self.boot).done()
    }

    /// One more of what the blank page waits for came; once all have,
    /// the view's first page loads, unless the view has let this browser go
    /// meanwhile: it closes, but may have its blank page still.
    fn boot_step(&self, step: impl FnOnce(&mut Boot)) {
        if self.closing.load(Ordering::Relaxed) {
            return;
        }
        let next = {
            let mut boot = Self::lock(&self.boot);
            if boot.done() {
                return;
            }
            step(&mut boot);
            if !boot.done() {
                return;
            }
            (
                std::mem::take(&mut boot.scripts),
                boot.url.take(),
                std::mem::take(&mut boot.redraw),
            )
        };
        let (scripts, url, redraw) = next;
        for script in &scripts {
            self.run(script);
        }
        if let Some(url) = url {
            self.load(&url);
        } else if redraw || !scripts.is_empty() {
            self.redraw();
        }
    }

    /// The view's browser is being made, to show `url` once the blank page
    /// is in.
    fn begins_with(&self, url: &str) {
        if url.is_empty() {
            return;
        }
        if is_script(url) {
            Self::lock(&self.boot).scripts.push(url.to_owned());
            return;
        }
        self.load_step(|l| l.go(url));
        Self::lock(&self.boot).url = Some(url.to_owned());
    }

    /// The blank page leaves the history as the view's first page comes in,
    /// while that is the only page after it: later the first page would go
    /// with it. Asked again once the page is done, had Chromium refused.
    fn forget_blank(&self) {
        {
            let mut boot = Self::lock(&self.boot);
            if !boot.behind || boot.forgetting {
                return;
            }
            boot.forgetting = true;
        }
        let m =
            Self::lock(&self.dev).call("Page.resetNavigationHistory", json!({}), Pending::Forgot);
        self.send_dev(vec![m]);
    }

    /// The page is drawn again as it is.
    fn redraw(&self) {
        if let Some(host) = self.host() {
            host.invalidate(PaintElementType::from(
                sys::cef_paint_element_type_t::PET_VIEW,
            ));
        }
    }

    fn main_frame(&self) -> Option<Frame> {
        Self::lock(&self.browser)
            .as_ref()
            .and_then(|b| b.main_frame())
    }

    /// The main frame goes to `url`, a page the view asked for.
    fn load(&self, url: &str) {
        if let Some(frame) = self.main_frame() {
            *Self::lock(&self.typed) = Some(url.to_owned());
            frame.load_url(Some(&cef_string(url)));
        }
    }

    /// `script`, a `javascript:` address, runs in the page shown. It is no
    /// load, and one on its way goes on; Chromium runs it rather than a
    /// call of DevTools, as text it gives replaces the page.
    fn run(&self, script: &str) {
        if let Some(frame) = self.main_frame() {
            frame.load_url(Some(&cef_string(script)));
        }
    }

    /// The view hears what `step` makes of its loads. It is said while they
    /// are locked, so what the view hears is in the order it happened.
    fn load_step(&self, step: impl FnOnce(&mut Loads) -> Vec<Ev>) {
        let mut loads = Self::lock(&self.loads);
        for event in step(&mut loads) {
            self.sink.send(event);
        }
    }

    /// The view hears what waits for it before the callback of CEF's that
    /// this ends goes on, so what it does about that is in time: a page can
    /// be done by the next turn of the event loop. `within` says what CEF
    /// can be told meanwhile.
    ///
    /// Not while the view is telling the browser something: what comes of
    /// that at once reaches it when it is done.
    fn deliver(&self, within: Within) {
        if self.closing.load(Ordering::Relaxed)
            || TELLING.get() > 0
            || WITHIN.get() != Within::Nothing
        {
            return;
        }
        if let Some(e) = engine_of(self) {
            let _within = within.enter();
            self.sink.deliver(&e);
        }
    }

    /// Chromium stops asking an origin whose last few questions went
    /// unanswered or dismissed, and refuses it by itself for days. A view
    /// is asked every time: what the profile keeps is what views answered.
    fn forget_embargo(&self, url: &str) {
        let Some(context) = self.host().and_then(|h| h.request_context()) else {
            return;
        };
        let url = cef_string(url);
        let kind = ContentSettingTypes::PERMISSION_AUTOBLOCKER_DATA;
        if context
            .website_setting(Some(&url), Some(&url), kind)
            .is_some()
        {
            context.set_website_setting(Some(&url), Some(&url), kind, None);
        }
    }

    fn apply_zoom(&self, host: &BrowserHost) {
        let factor = *Self::lock(&self.zoom);
        host.set_zoom_level(factor.ln() / 1.2f64.ln());
    }
}

/// What the page asked and nobody answered is refused: the page goes.
/// Nobody decided, so the profile keeps no answer and the origin's next
/// page is asked again.
fn refuse_asked(shared: &Shared) {
    let asked = std::mem::take(&mut *Shared::lock(&shared.asked));
    for (_, a) in asked {
        match a {
            // DENY would be kept as the origin's answer.
            Asked::Prompt { callback, .. } => {
                told_work();
                callback.cont(PermissionRequestResult::IGNORE);
            }
            Asked::Scripted { .. } => {}
            a => a.answer(false, shared),
        }
    }
}

/// What the view tells its browser about where it is to go.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Act {
    Go(String),
    Back,
    Forward,
    Reload,
    Stop,
}

/// Which of CEF's callbacks the view is hearing something from, by what the
/// browser can be told before it returns. Chromium is in the middle of its
/// own work there, and what it is working on must not go away under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Within {
    Nothing,
    /// A page came in, or is done: its load can be stopped there and then.
    Shown,
    /// Chromium is making or ending a load.
    Making,
}

thread_local! {
    static WITHIN: Cell<Within> = const { Cell::new(Within::Nothing) };
    /// The calls of the view's to its browser that have not returned.
    static TELLING: Cell<u32> = const { Cell::new(0) };
}

/// Puts [`WITHIN`] back.
struct Entered(Within);

impl Within {
    fn enter(self) -> Entered {
        Entered(WITHIN.replace(self))
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        WITHIN.set(self.0);
    }
}

/// The view is telling its browser something while this lives.
struct Telling;

impl Telling {
    fn new() -> Telling {
        TELLING.set(TELLING.get() + 1);
        Telling
    }
}

impl Drop for Telling {
    fn drop(&mut self) {
        TELLING.set(TELLING.get() - 1);
    }
}

wrap_task! {
    // Tells the browser what waits in `Shared::acts`.
    struct ActLater { shared: std::sync::Weak<Shared> }
    impl Task {
        fn execute(&self) {
            let Some(shared) = self.shared.upgrade() else { return };
            let acts = std::mem::take(&mut *Shared::lock(&shared.acts));
            if let Some(page) = page_of(&shared) {
                for act in acts {
                    page.act(act);
                }
            }
        }
    }
}

wrap_task! {
    struct CloseLater { host: BrowserHost }
    impl Task {
        fn execute(&self) {
            self.host.close_browser(1);
        }
    }
}

/// The page `shared` is the CEF side of, while the view has it.
fn page_of(shared: &Arc<Shared>) -> Option<std::rc::Rc<CefPage>> {
    GLOBAL.with(|g| match g.try_borrow().ok()?.as_ref()? {
        Ok(g) => g
            .pages
            .iter()
            .filter_map(std::rc::Weak::upgrade)
            .find(|p| Arc::ptr_eq(&p.shared, shared)),
        Err(_) => None,
    })
}

/// A view's browser, as the view sees it.
pub(crate) struct CefPage {
    shared: Arc<Shared>,
}

fn string_of(s: Option<&CefString>) -> String {
    s.map(|s| s.to_string()).unwrap_or_default()
}

fn frame_url(frame: &Frame) -> String {
    CefString::from(&frame.url()).to_string()
}

/// Which frame this is, for as long as it shows one document in one
/// process.
fn frame_id(frame: &Frame) -> String {
    CefString::from(&frame.identifier()).to_string()
}

fn is_main(frame: Option<&mut Frame>) -> Option<String> {
    let frame = frame?;
    (frame.is_main() == 1).then(|| frame_url(frame))
}

/// The address of the page `browser` shows, given its main frame's. A
/// page's source is shown in a frame at the page's own address; the
/// history entry keeps the `view-source:` it was asked for, and so does
/// the view's `url`, to tell the source from the page.
// Qt 6.11: a load's `loadingChanged` still names the page's own address,
// so only the view's address goes through here.
fn shown_url(browser: Option<&Browser>, url: String) -> String {
    let shown = browser
        .and_then(|b| b.host())
        .and_then(|h| h.visible_navigation_entry())
        .map(|entry| CefString::from(&entry.display_url()).to_string());
    match shown {
        Some(shown)
            if shown
                .strip_prefix(VIEW_SOURCE)
                .is_some_and(|inner| same_url(inner, &url)) =>
        {
            shown
        }
        _ => url,
    }
}

const VIEW_SOURCE: &str = "view-source:";

wrap_client! {
    struct PageClient { shared: Arc<Shared> }
    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> {
            Some(PageRender::new(self.shared.clone()))
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(PageLoad::new(self.shared.clone()))
        }
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(PageDisplay::new(self.shared.clone()))
        }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(PageLifeSpan::new(self.shared.clone()))
        }
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(PageRequests::new(self.shared.clone()))
        }
        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(PagePermissions::new(self.shared.clone()))
        }
        fn frame_handler(&self) -> Option<FrameHandler> {
            Some(PageFrames::new(self.shared.clone()))
        }
    }
}

wrap_frame_handler! {
    struct PageFrames { shared: Arc<Shared> }
    impl FrameHandler {
        // A frame that leaves for another process, or is taken out of
        // the page, never starts a load of its own to say so.
        fn on_frame_detached(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>) {
            if let Some(frame) = frame {
                media_gone(&self.shared, Some(&frame_id(frame)));
            }
        }
    }
}

wrap_render_handler! {
    struct PageRender { shared: Arc<Shared> }
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            let g = *Shared::lock(&self.shared.geometry);
            if let Some(rect) = rect {
                *rect = Rect {
                    x: 0,
                    y: 0,
                    width: (g.width.round() as c_int).max(1),
                    height: (g.height.round() as c_int).max(1),
                };
            }
        }

        fn screen_info(
            &self,
            _browser: Option<&mut Browser>,
            screen_info: Option<&mut ScreenInfo>,
        ) -> c_int {
            let g = *Shared::lock(&self.shared.geometry);
            let Some(info) = screen_info else {
                return 0;
            };
            info.device_scale_factor = g.scale as f32;
            let r = Rect {
                x: 0,
                y: 0,
                width: (g.width.round() as c_int).max(1),
                height: (g.height.round() as c_int).max(1),
            };
            info.rect = r.clone();
            info.available_rect = r;
            1
        }

        fn on_popup_show(&self, browser: Option<&mut Browser>, show: c_int) {
            let mut p = Shared::lock(&self.shared.popup);
            p.shown = show != 0;
            if !p.shown {
                p.rect = None;
                p.pixels.clear();
            }
            drop(p);
            // The page is drawn again, with the list or without it.
            if let Some(host) = browser.and_then(|b| b.host()) {
                host.invalidate(PaintElementType::from(sys::cef_paint_element_type_t::PET_VIEW));
            }
        }

        fn on_popup_size(&self, _browser: Option<&mut Browser>, rect: Option<&Rect>) {
            Shared::lock(&self.shared.popup).rect = rect.cloned();
        }

        fn on_paint(
            &self,
            browser: Option<&mut Browser>,
            type_: PaintElementType,
            dirty_rects: Option<&[Rect]>,
            buffer: *const u8,
            width: c_int,
            height: c_int,
        ) {
            if buffer.is_null() || width <= 0 || height <= 0 || self.shared.booting() {
                return;
            }
            let (w, h) = (width as u32, height as u32);
            // SAFETY: CEF hands a `width` × `height` BGRA picture, valid
            // for this call.
            let bgra = unsafe { std::slice::from_raw_parts(buffer, w as usize * h as usize * 4) };
            if *type_.as_ref() == sys::cef_paint_element_type_t::PET_POPUP {
                let mut p = Shared::lock(&self.shared.popup);
                p.pixels.clear();
                p.pixels.extend_from_slice(bgra);
                p.width = w;
                p.height = h;
                drop(p);
                if let Some(host) = browser.and_then(|b| b.host()) {
                    host.invalidate(PaintElementType::from(
                        sys::cef_paint_element_type_t::PET_VIEW,
                    ));
                }
                return;
            }
            paint_view(&self.shared, bgra, w, h, dirty_rects.unwrap_or(&[]));
        }
    }
}

fn pixel_rect(r: &Rect, w: u32, h: u32) -> Option<PixelRect> {
    let x0 = r.x.clamp(0, w as c_int) as u32;
    let y0 = r.y.clamp(0, h as c_int) as u32;
    let x1 = (r.x + r.width).clamp(0, w as c_int) as u32;
    let y1 = (r.y + r.height).clamp(0, h as c_int) as u32;
    (x1 > x0 && y1 > y0).then_some(PixelRect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

/// Copies `r` of a BGRA picture `src_w` wide into an RGBA one `dst_w`
/// wide at (`dx`, `dy`). Both are premultiplied, as CEF draws them.
fn copy_bgra(dst: &mut [u8], dst_w: u32, src: &[u8], src_w: u32, r: PixelRect, dx: u32, dy: u32) {
    for row in 0..r.height {
        let s = ((r.y + row) as usize * src_w as usize + r.x as usize) * 4;
        let d = ((dy + row) as usize * dst_w as usize + dx as usize) * 4;
        let n = r.width as usize * 4;
        let (Some(src), Some(dst)) = (src.get(s..s + n), dst.get_mut(d..d + n)) else {
            return;
        };
        for (d, s) in dst
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0)
        {
            *d = [s[2], s[1], s[0], s[3]];
        }
    }
}

fn paint_view(shared: &Shared, bgra: &[u8], w: u32, h: u32, dirty: &[Rect]) {
    let mut damage: Vec<PixelRect> = dirty.iter().filter_map(|r| pixel_rect(r, w, h)).collect();
    // The list of an open `<select>` goes over the page where it is.
    let popup = {
        let p = Shared::lock(&shared.popup);
        let scale = Shared::lock(&shared.geometry).scale;
        match (&p.rect, p.shown && !p.pixels.is_empty()) {
            (Some(r), true) => {
                let at = Rect {
                    x: (r.x as f64 * scale).round() as c_int,
                    y: (r.y as f64 * scale).round() as c_int,
                    width: p.width as c_int,
                    height: p.height as c_int,
                };
                pixel_rect(&at, w, h).map(|clip| (clip, at, p.pixels.clone(), p.width))
            }
            _ => None,
        }
    };
    if let Some((clip, ..)) = &popup {
        damage.push(*clip);
    }
    let write = |data: &mut [u8], damage: &[PixelRect]| {
        for r in damage {
            copy_bgra(data, w, bgra, w, *r, r.x, r.y);
        }
        if let Some((clip, at, pixels, pw)) = &popup {
            let src = PixelRect {
                x: clip.x - at.x.max(0) as u32 + (-at.x.min(0)) as u32,
                y: clip.y - at.y.max(0) as u32 + (-at.y.min(0)) as u32,
                width: clip.width,
                height: clip.height,
            };
            copy_bgra(data, w, pixels, *pw, src, clip.x, clip.y);
        }
    };
    let mut frames = Shared::lock(&shared.frame);
    let spare = frames.spare.take();
    let image = match frames.shown.take() {
        Some(shown) if shown.width() == w && shown.height() == h => {
            // The spare buffer is two pictures behind: it is brought up to
            // date where the shown one changed and where this one does.
            let (data, stale) = match spare {
                Some((old, since)) if old.width() == w && old.height() == h => {
                    let mut stale = since;
                    stale.extend_from_slice(&damage);
                    (old.into_data(), stale)
                }
                // The first time, or after a resize: there is no spare yet.
                _ => (shown.data().to_vec(), damage.clone()),
            };
            let mut data = data;
            write(&mut data, &stale);
            let Ok(image) = shown.successor_with(&damage, data) else {
                return;
            };
            frames.spare = Some((shown, damage));
            image
        }
        _ => {
            let mut data = vec![0; w as usize * h as usize * 4];
            write(
                &mut data,
                &[PixelRect {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                }],
            );
            let Ok(image) = ImageHandle::from_premultiplied(w, h, data) else {
                return;
            };
            image.set_live();
            image
        }
    };
    frames.shown = Some(image.clone());
    drop(frames);
    shared.sink.send(Ev::Frame(image));
}

wrap_load_handler! {
    struct PageLoad { shared: Arc<Shared> }
    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: c_int,
            can_go_back: c_int,
            can_go_forward: c_int,
        ) {
            if is_loading == 0 && self.shared.booting() {
                self.shared.boot_step(|b| b.loaded = true);
                return;
            }
            if self.shared.booting() {
                return;
            }
            // One stopped on its way left the blank page the one shown.
            if is_loading == 0 && Shared::lock(&self.shared.loads).showing() {
                self.shared.forget_blank();
            }
            // The blank page behind the first is no page to go back to.
            let behind = Shared::lock(&self.shared.boot).behind;
            let can_go_back = if behind { 0 } else { can_go_back };
            let url = browser
                .as_ref()
                .and_then(|b| b.main_frame())
                .map(|f| frame_url(&f))
                .unwrap_or_default();
            // Going from a page to its own source changes no frame's
            // address, so Chromium may name the page before the history
            // entry for its source is in; once loading stops it is.
            let source = (is_loading == 0)
                .then(|| shown_url(browser.as_deref(), url.clone()))
                .filter(|shown| *shown != url);
            self.shared.load_step(|l| l.loading(is_loading != 0, &url));
            if let Some(source) = source {
                self.shared.load_step(|l| l.at(&source));
            }
            self.shared.sink.send(Ev::Navigation {
                back: can_go_back != 0,
                forward: can_go_forward != 0,
            });
            self.shared.deliver(Within::Making);
        }

        fn on_load_start(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            if self.shared.booting() {
                return;
            }
            let Some(frame) = frame else {
                return;
            };
            self.shared.forget_embargo(&frame_url(frame));
            if frame.is_main() != 1 {
                // Only that frame's document goes.
                media_gone(&self.shared, Some(&frame_id(frame)));
                return;
            }
            media_gone(&self.shared, None);
            let url = frame_url(frame);
            self.shared.load_step(|l| l.came_in(&url));
            if let Some(host) = browser.and_then(|b| b.host()) {
                // Chromium zooms by site; a view keeps its zoom on every page.
                self.shared.apply_zoom(&host);
            }
            self.shared.deliver(Within::Shown);
        }

        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            http_status_code: c_int,
        ) {
            if self.shared.booting() {
                return;
            }
            let Some(url) = is_main(frame) else {
                return;
            };
            self.shared.load_step(|l| l.finished(&url, http_status_code));
            self.shared.deliver(Within::Shown);
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            _error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            if self.shared.booting() {
                return;
            }
            let Some(shown) = is_main(frame) else {
                return;
            };
            let code = *error_code.as_ref() as i32;
            let url = string_of(failed_url);
            self.shared.load_step(|l| l.failed(&url, code, &shown));
            self.shared.deliver(Within::Making);
        }
    }
}

wrap_display_handler! {
    struct PageDisplay { shared: Arc<Shared> }
    impl DisplayHandler {
        fn on_address_change(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            if !self.shared.booting() && is_main(frame).is_some() {
                let url = shown_url(browser.as_deref(), string_of(url));
                if url != "about:blank" {
                    self.shared.forget_blank();
                }
                // A load within the document never passes
                // `on_before_browse`: once the view's URL is there, the
                // page going there again is the page's own and is asked.
                let mut typed = Shared::lock(&self.shared.typed);
                if typed.as_deref().is_some_and(|t| same_url(t, &url)) {
                    *typed = None;
                }
                drop(typed);
                self.shared.load_step(|l| l.at(&url));
                self.shared.deliver(Within::Shown);
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if !self.shared.booting() {
                self.shared.sink.send(Ev::Title(string_of(title)));
            }
        }

        fn on_loading_progress_change(&self, _browser: Option<&mut Browser>, progress: f64) {
            if !self.shared.booting() {
                self.shared.sink.send(Ev::Progress(progress));
            }
        }

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            level: LogSeverity,
            message: Option<&CefString>,
            source: Option<&CefString>,
            line: c_int,
        ) -> c_int {
            use sys::cef_log_severity_t as L;
            if self.shared.booting() {
                return 0;
            }
            let message = string_of(message);
            if let Some((kind, why, origin)) = unasked_in_console(&message) {
                self.shared
                    .sink
                    .send(Ev::Note(not_asked(&origin, kind, why)));
                return 1;
            }
            let level = match *level.as_ref() {
                L::LOGSEVERITY_WARNING => 1,
                L::LOGSEVERITY_ERROR | L::LOGSEVERITY_FATAL => 2,
                _ => 0,
            };
            self.shared.sink.send(Ev::Console {
                level,
                message,
                line,
                source: string_of(source),
            });
            // The view says it; CEF need not log it too.
            1
        }
    }
}

wrap_life_span_handler! {
    struct PageLifeSpan { shared: Arc<Shared> }
    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            popup_id: c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
            popup_features: Option<&PopupFeatures>,
            window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut c_int>,
        ) -> c_int {
            let destination = destination_of(&target_disposition).unwrap_or(0);
            let geometry = popup_features.map_or((0.0, 0.0, 0.0, 0.0), |f| {
                (f.x as f64, f.y as f64, f.width as f64, f.height as f64)
            });
            let url = string_of(target_url);
            let user_initiated = user_gesture != 0;
            // The view is asked there and then: a page opened in the
            // view it names is the popup itself, which its opener can
            // reach (`window.opener`), and only CEF can make that.
            let Some(e) = engine_of(&self.shared) else {
                self.shared.sink.send(Ev::NewWindow {
                    url,
                    destination,
                    geometry,
                    user_initiated,
                });
                return 1;
            };
            let me = self.shared.sink.view();
            let _within = Within::Making.enter();
            let opened =
                crate::view::ask_new_window(&e, me, &url, destination, geometry, user_initiated)
                    .filter(|view| same_profile(&e, &self.shared, *view));
            // The handler took away the view that asked (unloaded it, or
            // removed its row): its browser closes once the turn ends or
            // the row's view lays out, and a window made now might run its
            // first script before that and see an opener, as CEF happened
            // to order the two. The view goes to the address instead, a
            // page with no opener, and the page that asked gets no window
            // to reach.
            if let Some(view) = opened
                && crate::view::going(&e, me)
            {
                crate::view::open_address(&e, view, &url);
                return 1;
            }
            let opened = opened.and_then(|view| adopt(&e, view, Made::Opened).map(|a| (view, a)));
            let (Some((view, adopted)), Some(window_info), Some(client), Some(settings)) =
                (opened, window_info, client, settings)
            else {
                // Nobody opened it, or not then: CEF makes no window.
                return 1;
            };
            *window_info = adopted.window;
            *client = Some(adopted.client);
            // CEF hands over the opener's settings: the popup gets its
            // own view's, as a browser that view made would.
            settings.windowless_frame_rate = adopted.settings.windowless_frame_rate;
            settings.background_color = adopted.settings.background_color;
            // Off from the start, as the page may be here before it can be
            // told: a popup's view that turns scripts on runs them in the
            // next browser it has, not in this one.
            settings.javascript = adopted.settings.javascript;
            {
                let mut popups = Shared::lock(&self.shared.popups);
                popups.retain(|_, (s, _)| {
                    s.upgrade()
                        .is_some_and(|s| Shared::lock(&s.adopting).is_some())
                });
                popups.insert(popup_id, (Arc::downgrade(&adopted.shared), url));
            }
            crate::view::show_in(&e, view, adopted.page);
            0
        }

        fn on_before_popup_aborted(&self, _browser: Option<&mut Browser>, popup_id: c_int) {
            // CEF did not make the window after all: the view that was to
            // show it shows the page in a browser of its own instead, so it
            // is not left with a page nothing will ever make.
            let Some((adopted, url)) = Shared::lock(&self.shared.popups)
                .remove(&popup_id)
                .and_then(|(s, url)| s.upgrade().map(|s| (s, url)))
            else {
                return;
            };
            let Some((mut start, _)) = Shared::lock(&adopted.adopting).take() else {
                return;
            };
            let Some(e) = engine_of(&adopted) else {
                return;
            };
            if adopted.closing.load(Ordering::Relaxed) {
                return;
            }
            *Shared::lock(&adopted.boot) = Boot {
                behind: true,
                ..Boot::default()
            };
            start.url = url.clone();
            if let Err(why) = begin(&e, &adopted, start) {
                adopted.begins_with(&url);
                not_born(&adopted, &why);
            }
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let adopting = Shared::lock(&self.shared.adopting).take();
            if let (Some((start, made)), Some(browser)) = (adopting, browser) {
                // The view let its page go while CEF was making it: nobody
                // would ever close it. It is the view's browser until CEF
                // says it closed, so shutting down waits for it too.
                if self.shared.closing.load(Ordering::Relaxed) {
                    let host = browser.host();
                    *Shared::lock(&self.shared.browser) = Some(browser.clone());
                    if let Some(host) = host {
                        host.close_browser(1);
                    }
                    return;
                }
                attach(&self.shared, browser.clone(), &start, made);
            }
        }

        fn do_close(&self, _browser: Option<&mut Browser>) -> c_int {
            if self.shared.closing.load(Ordering::Relaxed) {
                return 0;
            }
            // The page called window.close(): the app decides.
            self.shared.sink.send(Ev::CloseRequested);
            1
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            refuse_asked(&self.shared);
            self.shared.close_inspector();
            Shared::lock(&self.shared.observer).take();
            Shared::lock(&self.shared.browser).take();
        }
    }
}

/// The `WebEngineNavigationRequest.NavigationType` of a navigation that
/// came with `transition`.
fn navigation_kind(transition: TransitionType, redirect: bool) -> i32 {
    // The transition is a source with qualifier bits on it, which the
    // enum CEF's bindings read it as has no variants for: its bits are
    // read as the number it is.
    // SAFETY: `cef_transition_type_t` is `repr(u32)`, so the value is
    // four bytes that are a `u32`.
    let raw: u32 = unsafe { std::mem::transmute_copy(transition.as_ref()) };
    let source = raw & 0xFF;
    if redirect {
        6
    } else if raw & 0x0100_0000 != 0 {
        3
    } else {
        match source {
            8 => RELOAD_NAVIGATION,
            7 => 2,
            0 => 0,
            1 => 1,
            _ => 5,
        }
    }
}

/// The `WebEnginePermission.PermissionType` of what a prompt asks for, as
/// CEF's `cef_permission_request_types_t` bits say; `None` for what a view
/// has no word for.
fn permission_kind(requested: u32) -> Option<i32> {
    const CAMERA: u32 = 4;
    const MIC: u32 = 4096;
    Some(match requested {
        r if r == CAMERA | MIC => CAMERA_AND_MICROPHONE_KIND,
        MIC => MICROPHONE_KIND,
        CAMERA => CAMERA_KIND,
        131_072 => MOUSE_LOCK_KIND,
        32_768 => NOTIFICATIONS_KIND,
        256 => GEOLOCATION_KIND,
        16 => CLIPBOARD_READ_KIND,
        128 => LOCAL_FONTS_KIND,
        _ => return None,
    })
}

/// The content settings a profile keeps the answer to a
/// `WebEnginePermission.PermissionType` in.
fn content_settings(kind: i32) -> &'static [ContentSettingTypes] {
    match kind {
        MICROPHONE_KIND => &[ContentSettingTypes::MEDIASTREAM_MIC],
        CAMERA_KIND => &[ContentSettingTypes::MEDIASTREAM_CAMERA],
        CAMERA_AND_MICROPHONE_KIND => &[
            ContentSettingTypes::MEDIASTREAM_MIC,
            ContentSettingTypes::MEDIASTREAM_CAMERA,
        ],
        SCREEN_KIND | SCREEN_AND_SOUND_KIND => &[ContentSettingTypes::DISPLAY_CAPTURE],
        MOUSE_LOCK_KIND => &[ContentSettingTypes::POINTER_LOCK],
        NOTIFICATIONS_KIND => &[ContentSettingTypes::NOTIFICATIONS],
        GEOLOCATION_KIND => &[ContentSettingTypes::GEOLOCATION],
        CLIPBOARD_READ_KIND => &[ContentSettingTypes::CLIPBOARD_READ_WRITE],
        LOCAL_FONTS_KIND => &[ContentSettingTypes::LOCAL_FONTS],
        _ => &[],
    }
}

/// `cef_media_access_permission_types_t`.
const DEVICE_AUDIO: u32 = 1;
const DEVICE_VIDEO: u32 = 2;
const DESKTOP_AUDIO: u32 = 4;
const DESKTOP_VIDEO: u32 = 8;

// A page asks to be allowed something: the view is asked, and the page
// waits for its answer, however long that is.
wrap_permission_handler! {
    struct PagePermissions { shared: Arc<Shared> }
    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> c_int {
            let Some(callback) = callback else {
                return 0;
            };
            // A question with no frame is still the view's; only the page
            // going refuses it.
            let frame = frame.map(|f| frame_id(f)).unwrap_or_default();
            let id = QUESTIONS.fetch_add(1, Ordering::Relaxed);
            let r = requested_permissions;
            let event = if r & (DESKTOP_AUDIO | DESKTOP_VIDEO) != 0 {
                Ev::DesktopMedia {
                    id,
                    audio: r & DESKTOP_AUDIO != 0,
                }
            } else {
                let kind = match (r & DEVICE_AUDIO != 0, r & DEVICE_VIDEO != 0) {
                    (true, true) => 3,
                    (true, false) => 1,
                    (false, true) => 2,
                    (false, false) => return 0,
                };
                Ev::Permission {
                    id,
                    origin: string_of(requesting_origin),
                    kind,
                }
            };
            Shared::lock(&self.shared.asked).insert(
                id,
                Asked::Media {
                    callback: callback.clone(),
                    flags: r,
                    frame,
                },
            );
            self.shared.sink.send(event);
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> c_int {
            let Some(callback) = callback else {
                return 0;
            };
            let Some(kind) = permission_kind(requested_permissions) else {
                // What a view cannot be asked about is not allowed.
                callback.cont(PermissionRequestResult::DENY);
                return 1;
            };
            let id = QUESTIONS.fetch_add(1, Ordering::Relaxed);
            Asked::Prompt {
                prompt: prompt_id,
                callback: callback.clone(),
                origin: string_of(requesting_origin),
                kind,
            }
            .ask(&self.shared, id);
            1
        }

        fn on_dismiss_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            prompt_id: u64,
            _result: PermissionRequestResult,
        ) {
            let mut asked = Shared::lock(&self.shared.asked);
            let gone: Vec<u64> = asked
                .iter()
                .filter(|(_, a)| matches!(a, Asked::Prompt { prompt, .. } if *prompt == prompt_id))
                .map(|(id, _)| *id)
                .collect();
            for id in gone {
                asked.remove(&id);
                self.shared.sink.send(Ev::PermissionGone { id });
            }
        }
    }
}

/// The `WebEngineNewWindowRequest` destination a disposition asks for,
/// when it asks for a window other than the page's own.
fn destination_of(disposition: &WindowOpenDisposition) -> Option<i32> {
    use sys::cef_window_open_disposition_t as D;
    match *disposition.as_ref() {
        D::CEF_WOD_NEW_WINDOW => Some(0),
        D::CEF_WOD_NEW_FOREGROUND_TAB => Some(1),
        D::CEF_WOD_NEW_POPUP => Some(2),
        D::CEF_WOD_NEW_BACKGROUND_TAB => Some(3),
        _ => None,
    }
}

wrap_request_handler! {
    struct PageRequests { shared: Arc<Shared> }
    impl RequestHandler {
        // The view is asked where a page or a frame of it goes, before it
        // goes: there and then, so it hears of it before the load.
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: c_int,
            is_redirect: c_int,
        ) -> c_int {
            let (Some(frame), Some(request)) = (frame, request) else {
                return 0;
            };
            if self.shared.booting() {
                return 0;
            }
            let main_frame = frame.is_main() == 1;
            let url = CefString::from(&request.url()).to_string();
            let mut rewritten = false;
            if main_frame && is_redirect == 0 {
                let typed = Shared::lock(&self.shared.typed).take();
                if typed.as_deref().is_some_and(|t| same_url(t, &url)) {
                    return 0;
                }
                // `view-source:` goes to the page it shows the source of.
                rewritten = typed.is_some();
            }
            let Some(e) = engine_of(&self.shared) else {
                return 0;
            };
            let nav = Navigation {
                url: url.clone(),
                kind: navigation_kind(request.transition_type(), is_redirect != 0),
                main_frame,
                form_data: request.post_data().is_some(),
            };
            let goes = {
                let _within = Within::Making.enter();
                crate::view::ask_navigation(&e, self.shared.sink.view(), nav)
            };
            if main_frame {
                self.shared.load_step(|l| match (goes, is_redirect != 0) {
                    (true, true) => {
                        l.redirected(&url);
                        Vec::new()
                    }
                    (true, false) => l.leaving(&url, rewritten),
                    (false, redirect) => l.rejected(&url, redirect),
                });
                self.shared.deliver(Within::Making);
            }
            c_int::from(!goes)
        }

        // A link clicked holding Ctrl or Shift, or with the middle button,
        // asks for another window here rather than as a popup. The view
        // is asked, as for a popup, and the page stays where it is.
        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
        ) -> c_int {
            let Some(destination) = destination_of(&target_disposition) else {
                return 0;
            };
            self.shared.sink.send(Ev::NewWindow {
                url: string_of(target_url),
                destination,
                geometry: (0.0, 0.0, 0.0, 0.0),
                user_initiated: user_gesture != 0,
            });
            1
        }

        fn on_render_process_terminated(
            &self,
            _browser: Option<&mut Browser>,
            status: TerminationStatus,
            error_code: c_int,
            _error_string: Option<&CefString>,
        ) {
            self.shared.sink.send(Ev::Crashed {
                status: *status.as_ref() as i32,
                code: error_code,
            });
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            is_navigation: c_int,
            _is_download: c_int,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut c_int>,
        ) -> Option<ResourceRequestHandler> {
            let main = frame.is_some_and(|f| f.is_main() == 1);
            (is_navigation == 1 && main).then(|| PageResponses::new(self.shared.clone()))
        }
    }
}

// Hears the status a page of the main frame comes with: a server's
// error with no body is a failure Chromium names without it.
wrap_resource_request_handler! {
    struct PageResponses { shared: Arc<Shared> }
    impl ResourceRequestHandler {
        // Left out, CEF's binding would answer RV_CANCEL and every load
        // would stop before it began.
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE)
        }

        fn on_resource_response(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            response: Option<&mut Response>,
        ) -> c_int {
            if let Some(r) = response {
                Shared::lock(&self.shared.loads).answered(r.status());
            }
            0
        }
    }
}

wrap_dev_tools_message_observer! {
    struct PageDevTools { shared: Arc<Shared> }
    impl DevToolsMessageObserver {
        fn on_dev_tools_message(
            &self,
            _browser: Option<&mut Browser>,
            message: Option<&[u8]>,
        ) -> c_int {
            let inspector = Shared::lock(&self.shared.inspector).clone();
            match (inspector, message) {
                // An answer to the front end is its alone; the view hears
                // its own answers, and every event, as it would without it.
                (Some(inspector), Some(message)) => c_int::from(inspector.heard(message)),
                _ => 0,
            }
        }

        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: c_int,
            success: c_int,
            result: Option<&[u8]>,
        ) {
            let result: Json = result
                .and_then(|r| serde_json::from_slice(r).ok())
                .unwrap_or(Json::Null);
            if dev_result(&self.shared, message_id, success != 0, result) {
                let mut task = BootTold::new(Arc::downgrade(&self.shared));
                post_task(ThreadId::UI, Some(&mut task));
            }
        }

        fn on_dev_tools_event(
            &self,
            _browser: Option<&mut Browser>,
            method: Option<&CefString>,
            params: Option<&[u8]>,
        ) {
            let params: Json = params
                .and_then(|r| serde_json::from_slice(r).ok())
                .unwrap_or(Json::Null);
            dev_event(&self.shared, &string_of(method), &params);
        }
    }
}

wrap_task! {
    struct PassInspected { shared: std::sync::Weak<Shared> }
    impl Task {
        fn execute(&self) {
            if let Some(shared) = self.shared.upgrade() {
                shared.pass_inspected();
            }
        }
    }
}

wrap_task! {
    // The view's first page may load as this is known. A load has Chromium
    // tell its DevTools observers of it at once: one begun as it tells of
    // the answer would have it tell of the one within the other, which it
    // logs as an error.
    struct BootTold { shared: std::sync::Weak<Shared> }
    impl Task {
        fn execute(&self) {
            if let Some(shared) = self.shared.upgrade() {
                shared.boot_step(|b| b.untold = b.untold.saturating_sub(1));
            }
        }
    }
}

/// Chromium answered the call `id`. Whether that settles one of the calls
/// the first page waits for (see [`Boot::untold`]), which the caller counts
/// once Chromium is done telling.
fn dev_result(shared: &Shared, id: i32, success: bool, result: Json) -> bool {
    let mut out = Vec::new();
    // Scripts whose result goes to the view once the lock is let go.
    let mut answered = Vec::new();
    let mut booted = false;
    let mut heard = None;
    // What the log is told of the call, once the lock is let go.
    let mut note = None;
    {
        let mut dev = Shared::lock(&shared.dev);
        let mut pending = dev.pending.remove(&id);
        if let Some(Pending::Focused(then)) = pending {
            dev.focused = dev.focused.saturating_sub(1);
            if dev.focused == 0 {
                out.push(focus_emulated(&mut dev, false));
            }
            pending = Some(*then);
        }
        match pending {
            Some(Pending::Eval(script)) => answered.push((script, success)),
            Some(Pending::Isolated(world)) => {
                let waiting = dev.waiting.remove(&world).unwrap_or_default();
                match result["executionContextId"].as_i64().filter(|_| success) {
                    Some(context) => {
                        dev.contexts.insert(world, context);
                        for (script, source) in waiting {
                            out.push(evaluate(&mut dev, script, &source, Some(context)));
                        }
                    }
                    None => {
                        note = Some(no_world(world, waiting.len(), &result));
                        answered.extend(waiting.into_iter().map(|(s, _)| (s, false)));
                    }
                }
            }
            Some(Pending::AddScript) => {
                dev.adding = dev.adding.saturating_sub(1);
                if let Some(id) = result["identifier"].as_str() {
                    dev.installed.push(id.to_owned());
                }
            }
            Some(Pending::FrameTree) => {
                if let Some(id) = result["frameTree"]["frame"]["id"].as_str() {
                    dev.main_frame = Some(id.to_owned());
                }
            }
            Some(Pending::Boot) if success => booted = true,
            // What came before the question may still be on its way to the
            // renderer that took over, so its answer is not in yet.
            Some(Pending::Boot) => {
                let again = {
                    let mut boot = Shared::lock(&shared.boot);
                    boot.refused += 1;
                    boot.refused <= BOOT_ASKED_AGAIN
                };
                if again {
                    out.push(ask_booted(&mut dev));
                } else {
                    booted = true;
                }
                note = Some(boot_refused(&result, again));
            }
            Some(Pending::Forgot) if success => {
                Shared::lock(&shared.boot).behind = false;
                // The browser's own answer is the one before: the page is
                // the only one left.
                shared.sink.send(Ev::Navigation {
                    back: false,
                    forward: false,
                });
            }
            // Asked again when the page is done.
            Some(Pending::Forgot) => Shared::lock(&shared.boot).forgetting = false,
            Some(Pending::Answered) if !success => note = Some(page_not_told(&result)),
            Some(Pending::Heard(origin, kind)) => {
                heard = Some((origin, kind));
                if !success {
                    note = Some(page_not_told(&result));
                }
            }
            Some(Pending::Setup(what)) if !success => note = Some(setup_refused(what, &result)),
            Some(Pending::AsksFirst(origin, began))
                if success && result["result"]["value"].as_str() == Some("undefined") =>
            {
                note = Some(without_asking_script(&origin, began));
            }
            Some(
                Pending::Ignore
                | Pending::Answered
                | Pending::Setup(_)
                | Pending::AsksFirst(..)
                | Pending::Focused(_),
            )
            | None => {}
        }
    }
    for (script, success) in answered {
        script_result(shared, script, success, &result);
    }
    shared.send_dev(out);
    if let Some((origin, kind)) = heard {
        kept(shared, &origin, kind);
    }
    if let Some(note) = note {
        shared.sink.send(Ev::Note(note));
    }
    booted
}

/// Chromium's own reason for refusing a call.
fn refusal(result: &Json) -> &str {
    result["message"].as_str().unwrap_or("no reason given")
}

/// What the engine's log says when Chromium refused to say whether the
/// renderer has what every page gets; `again`: it is asked again.
fn boot_refused(result: &Json, again: bool) -> String {
    let why = refusal(result);
    let then = if again {
        "it is asked again"
    } else {
        "the view's first page goes without waiting longer, and may miss the view's scripts"
    };
    format!(
        "WebEngineView: Chromium did not say whether its blank first page has what every page \
         gets ({why}): {then}"
    )
}

/// What the engine's log says when `scripts` that were to run in `world`
/// cannot, as Chromium did not make it.
fn no_world(world: i32, scripts: usize, result: &Json) -> String {
    format!(
        "WebEngineView: Chromium made no world {world} in the page ({}): {scripts} scripts for \
         it did not run, and answer undefined",
        refusal(result)
    )
}

/// What the engine's log says when a page did not hear the answer to what
/// it asked for, as one that is gone does not.
fn page_not_told(result: &Json) -> String {
    format!(
        "WebEngineView: a page did not hear whether it may do what it asked for ({})",
        refusal(result)
    )
}

/// What the engine's log says when Chromium refused `what` (see
/// [`Pending::Setup`]), with Chromium's own reason.
fn setup_refused(what: &str, result: &Json) -> String {
    let why = refusal(result);
    format!(
        "WebEngineView: Chromium refused {what} ({why}), and the view is not asked: \
         Chromium answers every page's question itself"
    )
}

/// The origin of a new context that is the main frame's page in its own
/// world, of an origin that can be allowed anything or a file: its
/// document ran [`ASK_FIRST`] before its own scripts, unless Chromium
/// began it before the script was in the renderer, which the view then
/// asks the page. A file's page asks the view through the script as a
/// served one does, so one that began without it is as silent a refusal
/// (#1415).
fn asks_first_in(context: &Json, main_frame: Option<&str>) -> Option<String> {
    let aux = &context["auxData"];
    let main = main_frame.is_some() && aux["frameId"].as_str() == main_frame;
    if !main || aux["isDefault"].as_bool() != Some(true) {
        return None;
    }
    let origin = context["origin"].as_str()?;
    url::Url::parse(origin)
        .ok()
        .filter(|u| u.origin().is_tuple() || u.scheme() == "file")
        .map(|_| origin.to_owned())
}

/// What the engine's log says of a page of `origin` that began without
/// [`ASK_FIRST`]: what it asks for goes to Chromium, which answers it
/// itself (notifications at once, refused, as CEF never asks about them).
/// Why a page begins without it is not known yet (#542); how the view
/// stood as it began ([`Began`]) is what tells a page that came too early
/// from one Chromium began without its scripts later on.
fn without_asking_script(origin: &str, began: Began) -> String {
    format!(
        "WebEngineView: {origin:?}'s page began without the script that asks the view first, \
         and the view is not asked: Chromium answers what it asks for notifications, its \
         location or the clipboard itself (as it began, {began})"
    )
}

/// How the view stands as a page begins: [`Began`].
fn began(dev: &Dev, boot: &Boot) -> Began {
    Began {
        setup: dev
            .pending
            .values()
            .filter(|p| matches!(p, Pending::Setup(_)))
            .count(),
        adding: dev.adding,
        booted: boot.done(),
        since: dev.made.map(|made| made.elapsed()),
    }
}

/// A main frame began: if it is the view's first page and `adding` of
/// its scripts were not in the renderer yet, they miss that page, and the
/// log says where. Scripts set while a later page loads run from the next.
fn scripts_missed(shared: &Shared, frame: &Json, adding: usize) {
    let url = frame["url"].as_str().unwrap_or_default();
    if !Shared::lock(&shared.boot).first_page_began(url) || adding == 0 {
        return;
    }
    if let Some(e) = engine_of(shared) {
        e.log(
            LogLevel::Warning,
            crate::CATEGORY,
            format!(
                "WebEngineView's first page {url} began (loader {}) before {adding} of its \
                 scripts reached the renderer; they run from its next page on",
                frame["loaderId"].as_str().unwrap_or("?")
            ),
        );
    }
}

fn dev_event(shared: &Shared, method: &str, params: &Json) {
    let mut dev = Shared::lock(&shared.dev);
    match method {
        "Page.frameNavigated" => {
            let frame = &params["frame"];
            if frame.get("parentId").is_none()
                && let Some(id) = frame["id"].as_str()
            {
                dev.main_frame = Some(id.to_owned());
                let adding = dev.adding;
                drop(dev);
                scripts_missed(shared, frame, adding);
            }
        }
        "Runtime.executionContextCreated" => {
            let c = &params["context"];
            if let (Some(id), Some(origin)) = (c["id"].as_i64(), c["origin"].as_str()) {
                dev.origins.insert(id, origin.to_owned());
            }
            if let (Some(id), Some(frame), Some(true)) = (
                c["id"].as_i64(),
                c["auxData"]["frameId"].as_str(),
                c["auxData"]["isDefault"].as_bool(),
            ) {
                dev.page_worlds.insert(id, frame.to_owned());
            }
            let main = c["auxData"]["frameId"].as_str() == dev.main_frame.as_deref();
            if let (true, Some(name), Some(id)) = (main, c["name"].as_str(), c["id"].as_i64())
                && let Some(world) = name
                    .strip_prefix("ljos-world-")
                    .and_then(|w| w.parse::<i32>().ok())
            {
                dev.contexts.insert(world, id);
            }
            // A page asks the view only through the script every document
            // gets; one that missed it says so in the log.
            if let (Some(origin), Some(id)) = (
                asks_first_in(c, dev.main_frame.as_deref()),
                c["id"].as_i64(),
            ) {
                // Dev before boot, as `attach` takes them.
                let began = began(&dev, &Shared::lock(&shared.boot));
                let call = dev.call(
                    "Runtime.evaluate",
                    json!({
                        "expression": format!("typeof globalThis.{ANSWERED}"),
                        "contextId": id,
                        "returnByValue": true,
                    }),
                    Pending::AsksFirst(origin, began),
                );
                drop(dev);
                shared.send_dev(vec![call]);
            }
        }
        "Runtime.executionContextDestroyed" => {
            if let Some(gone) = params["executionContextId"].as_i64() {
                dev.contexts.retain(|_, c| *c != gone);
                dev.origins.remove(&gone);
                dev.page_worlds.remove(&gone);
                drop(dev);
                scripted_gone(shared, Some(gone));
            }
        }
        "Runtime.executionContextsCleared" => {
            dev.contexts.clear();
            dev.origins.clear();
            dev.page_worlds.clear();
            drop(dev);
            scripted_gone(shared, None);
        }
        "Fetch.requestPaused" => {
            let main_frame = dev.main_frame.clone();
            drop(dev);
            document_paused(shared, params, main_frame.as_deref());
        }
        "Runtime.bindingCalled" if params["name"].as_str() == Some(POSTING) => {
            // The binding is on every frame's global; only the page the
            // view shows talks to it (`HOST` gives no other frame a way).
            let from_page = params["executionContextId"]
                .as_i64()
                .and_then(|c| dev.page_worlds.get(&c))
                .is_some_and(|frame| dev.main_frame.as_deref() == Some(frame));
            drop(dev);
            if from_page && let Some(payload) = params["payload"].as_str() {
                shared.sink.send(Ev::Message(payload.to_owned()));
            }
        }
        "Runtime.bindingCalled" if params["name"].as_str() == Some(ASKING) => {
            // Who asks is the context's origin, not what its script says.
            let context = params["executionContextId"].as_i64();
            let origin = context.and_then(|c| dev.origins.get(&c)).cloned();
            drop(dev);
            let payload = params["payload"].as_str().unwrap_or("");
            let (kind, number) = asked_in_script(payload);
            let (Some(context), Some(number), Some(origin)) = (context, number, origin) else {
                let missing = match (context, number) {
                    (None, _) => "in no context",
                    (_, None) => "with no question the view can read",
                    _ => "in a context the view does not know",
                };
                shared
                    .sink
                    .send(Ev::Note(unanswered_note(payload, missing)));
                return;
            };
            // A page with no origin of its own (a sandboxed frame, data:)
            // has nothing to be allowed: Chromium refuses it. Nor is a
            // file's page given an answer here to anything but
            // notifications: a profile keeps none for a file's origin, so
            // Chromium asks the view itself where it has a display. With
            // none it asks nobody, so the view is asked here, and only a
            // refusal reaches the page as the view meant it.
            let asks_itself = origin.starts_with("file:") && !NO_DISPLAY.load(Ordering::Relaxed);
            let kind = match scripted_kind(kind, payload, &origin, asks_itself) {
                Ok(kind) => kind,
                Err(note) => {
                    shared.sink.send(Ev::Note(note));
                    pass_to_chromium(shared, context, number, Pending::Answered);
                    return;
                }
            };
            if origin.is_empty() || origin == "null" {
                shared
                    .sink
                    .send(Ev::Note(not_asked(&origin, kind, Unasked::NoOrigin)));
                pass_to_chromium(shared, context, number, Pending::Answered);
                return;
            }
            // As a URL, the way a view is told an origin.
            let origin = format!("{origin}/");
            let id = QUESTIONS.fetch_add(1, Ordering::Relaxed);
            Asked::Scripted {
                context,
                number,
                origin,
                kind,
            }
            .ask(shared, id);
        }
        _ => {}
    }
}

/// Has Chromium hold every document until [`document_paused`] says it goes
/// on, or no longer.
fn hold_documents(dev: &mut Dev, hold: bool) -> Vec<u8> {
    let (method, params) = if hold {
        let documents = json!({
            "urlPattern": "*",
            "resourceType": "Document",
            "requestStage": "Response",
        });
        ("Fetch.enable", json!({ "patterns": [documents] }))
    } else {
        ("Fetch.disable", json!({}))
    };
    dev.call(method, params, Pending::Ignore)
}

wrap_task! {
    // Chromium answers a call about a held document before the call
    // returns: made as Chromium tells of that document, it would have to
    // tell of the one within the other, which it logs as an error.
    struct AnswerHeld { host: BrowserHost, answer: Vec<u8> }
    impl Task {
        fn execute(&self) {
            self.host.send_dev_tools_message(Some(&self.answer));
        }
    }
}

/// A document's server answered, or could not be reached, and Chromium
/// waits to be told what of it: while a view's error pages are off. A page
/// that could not be reached is stopped here, before Chromium puts a page of
/// its own in place of the one shown; everything else goes on.
///
/// Chromium does not say here how a request failed when the error is none
/// of the common ones. Those go on, and leave the view empty.
fn document_paused(shared: &Shared, params: &Json, main_frame: Option<&str>) {
    // Chromium lets go of what it held when it is told to hold no more.
    if shared.error_pages.load(Ordering::Relaxed) {
        return;
    }
    let Some(paused) = paused(params, main_frame) else {
        return;
    };
    let kept_out = paused.kept_out.is_some();
    if let Some((url, code)) = paused.kept_out {
        shared.load_step(|l| l.kept_out(&url, code));
    }
    let answer = Shared::lock(&shared.dev).call(paused.method, paused.params, Pending::Ignore);
    // Ahead of what the view asks for as it hears of the failure.
    if let Some(host) = shared.host() {
        let mut task = AnswerHeld::new(host, answer);
        post_task(ThreadId::UI, Some(&mut task));
    }
    if kept_out {
        shared.deliver(Within::Making);
    }
}

/// What a document Chromium waits with is answered.
#[derive(Debug, PartialEq)]
struct Paused {
    method: &'static str,
    params: Json,
    /// The view's own page that could not be reached, and with what code.
    kept_out: Option<(String, i32)>,
}

/// The answer to `Fetch.requestPaused` with `params`, in a page whose main
/// frame is `main_frame`; `None` for a request the view did not ask to hold.
fn paused(params: &Json, main_frame: Option<&str>) -> Option<Paused> {
    let request = params["requestId"].as_str()?;
    let failed = params["responseErrorReason"].as_str();
    // One a DevTools front end holds, for its own reasons.
    if failed.is_none() && params["responseStatusCode"].is_null() {
        return None;
    }
    let main = main_frame.is_some() && params["frameId"].as_str() == main_frame;
    let url = format!(
        "{}{}",
        params["request"]["url"].as_str().unwrap_or_default(),
        params["request"]["urlFragment"]
            .as_str()
            .unwrap_or_default(),
    );
    let code = failed
        .filter(|_| main)
        .and_then(|reason| crate::errors::code_of_reason(reason, &url));
    Some(match code {
        Some(code) => Paused {
            method: "Fetch.failRequest",
            params: json!({ "requestId": request, "errorReason": "Aborted" }),
            kept_out: Some((url, code)),
        },
        None => Paused {
            method: "Fetch.continueRequest",
            params: json!({ "requestId": request }),
            kept_out: None,
        },
    })
}

/// What the page before asked for its camera, microphone or screen is
/// refused: a document that is gone cannot be given them. With `only`,
/// just what that frame asked for, its own document gone.
fn media_gone(shared: &Shared, only: Option<&str>) {
    let gone: Vec<(u64, Asked)> = {
        let mut asked = Shared::lock(&shared.asked);
        let ids: Vec<u64> = asked
            .iter()
            .filter(|(_, a)| match a {
                Asked::Media { frame, .. } => only.is_none_or(|only| only == frame),
                _ => false,
            })
            .map(|(id, _)| *id)
            .collect();
        ids.into_iter()
            .filter_map(|id| asked.remove(&id).map(|a| (id, a)))
            .collect()
    };
    for (id, a) in gone {
        a.answer(false, shared);
        shared.sink.send(Ev::PermissionGone { id });
    }
}

// `WebEnginePermission.PermissionType`, named once for every table that
// maps to or from it.
/// `WebEnginePermission.MediaAudioCapture`.
const MICROPHONE_KIND: i32 = 1;
/// `WebEnginePermission.MediaVideoCapture`.
const CAMERA_KIND: i32 = 2;
/// `WebEnginePermission.MediaAudioVideoCapture`.
const CAMERA_AND_MICROPHONE_KIND: i32 = 3;
/// `WebEnginePermission.DesktopVideoCapture`.
const SCREEN_KIND: i32 = 4;
/// `WebEnginePermission.DesktopAudioVideoCapture`.
const SCREEN_AND_SOUND_KIND: i32 = 5;
/// `WebEnginePermission.MouseLock`.
const MOUSE_LOCK_KIND: i32 = 6;
/// `WebEnginePermission.Notifications`.
const NOTIFICATIONS_KIND: i32 = 7;
/// `WebEnginePermission.Geolocation`.
const GEOLOCATION_KIND: i32 = 8;
/// `WebEnginePermission.ClipboardReadWrite`.
const CLIPBOARD_READ_KIND: i32 = 9;
/// `WebEnginePermission.LocalFontsAccess`.
const LOCAL_FONTS_KIND: i32 = 10;

/// What [`ASK_FIRST`]'s script asks the view, `kind:number`: the
/// `WebEnginePermission.PermissionType`, when it is one the script asks
/// about, and the question's number.
fn asked_in_script(payload: &str) -> (Option<i32>, Option<u64>) {
    let (kind, number) = payload.split_once(':').unwrap_or(("", payload));
    let kind = kind.parse::<i32>().ok().filter(|k| matches!(k, 7..=9));
    (kind, number.parse::<u64>().ok())
}

/// The kind of a scripted question of `payload` (read as `kind`) from
/// `origin` that the view is asked about, or what the log says of one
/// that goes on to Chromium instead. `asks_itself`: Chromium asks the
/// view itself about `origin`'s page.
fn scripted_kind(
    kind: Option<i32>,
    payload: &str,
    origin: &str,
    asks_itself: bool,
) -> Result<i32, String> {
    match kind {
        Some(kind) if kind == NOTIFICATIONS_KIND || !asks_itself => Ok(kind),
        Some(kind) => Err(not_asked(origin, kind, Unasked::File)),
        // The page wrote the kind: a number is a kind to name, anything
        // else may be anything, a secret too, so only its length is said.
        None => {
            let (written, _) = payload.split_once(':').unwrap_or(("", payload));
            Err(match written.parse::<i32>() {
                Ok(kind) => not_asked(origin, kind, Unasked::NotScripted),
                Err(_) => {
                    let length = written.chars().count();
                    format!(
                        "WebEngineView: {origin:?} asked for a permission the view cannot read \
                         ({length} characters, not logged), and the view is not asked: \
                         Chromium answers it"
                    )
                }
            })
        }
    }
}

/// Why a page's question went on to Chromium, which answers it itself,
/// without the view asked: what the engine's log says of it, so a page
/// refused where a view should have been asked says which way it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unasked {
    /// [`ASK_FIRST`]'s script found no [`ASKING`] in the page's context.
    NoBinding,
    /// The page had an answer already, as the script reads it.
    Answered,
    /// The page has no origin of its own to be allowed anything.
    NoOrigin,
    /// A file's page, which Chromium asks the view about itself.
    File,
    /// A page without the focus read the clipboard, which Chromium
    /// refuses before asking anyone.
    Unfocused,
    /// The view answered this origin before, allowing it or not.
    AnsweredBefore(bool),
    /// A kind the script does not ask the view about.
    NotScripted,
}

/// How the engine's log says that `origin`'s question for `kind` went on
/// without the view asked, and why.
fn not_asked(origin: &str, kind: i32, why: Unasked) -> String {
    let what = match kind {
        MICROPHONE_KIND => "the microphone".to_owned(),
        CAMERA_KIND => "the camera".to_owned(),
        CAMERA_AND_MICROPHONE_KIND => "the camera and the microphone".to_owned(),
        SCREEN_KIND => "the screen".to_owned(),
        SCREEN_AND_SOUND_KIND => "the screen and its sound".to_owned(),
        MOUSE_LOCK_KIND => "the mouse".to_owned(),
        NOTIFICATIONS_KIND => "notifications".to_owned(),
        GEOLOCATION_KIND => "its location".to_owned(),
        CLIPBOARD_READ_KIND => "the clipboard".to_owned(),
        LOCAL_FONTS_KIND => "the list of installed fonts".to_owned(),
        _ => format!("permission {kind}"),
    };
    let why = match why {
        Unasked::NoBinding => format!("{ASKING} was not yet a function in the page's context"),
        Unasked::Answered if kind == NOTIFICATIONS_KIND => {
            "the page had an answer already: Notification.permission was not \"default\"".to_owned()
        }
        Unasked::Answered => {
            "the page had an answer already: its permission's state was not \"prompt\"".to_owned()
        }
        Unasked::NoOrigin => "the page has no origin of its own".to_owned(),
        Unasked::File => "Chromium asks the view itself about a file's page".to_owned(),
        Unasked::Unfocused => {
            "the page did not have the focus, which Chromium refuses unasked".to_owned()
        }
        Unasked::AnsweredBefore(true) => "the view allowed it before".to_owned(),
        Unasked::AnsweredBefore(false) => "the view refused it before".to_owned(),
        Unasked::NotScripted => {
            "the view is asked only about notifications, its location and the clipboard, \
             and Chromium answers the rest"
                .to_owned()
        }
    };
    format!("WebEngineView: {origin:?} asked for {what}, and the view is not asked: {why}")
}

/// A page's question the view cannot take, `missing` saying why: it is
/// never answered. The page wrote `payload`, so the log keeps only its
/// start.
fn unanswered_note(payload: &str, missing: &str) -> String {
    // Only its length: what a page passes may be anything, a secret too.
    let length = payload.chars().count();
    format!(
        "WebEngineView: a page called {ASKING} ({length} characters, not logged) {missing}, \
         and the view is not asked: it is never answered"
    )
}

/// The console line [`ASK_FIRST`]'s script writes when a question goes to
/// Chromium without the view asked, as [`unasked_mark`] then `kind why
/// origin`; the page's console does not show it. Any other line is the
/// page's, which cannot know the mark. The origin is the writing frame's,
/// kept to an origin (`"null"` for an opaque one, `"unknown"` for what is
/// none), so a path or query never reaches the log.
fn unasked_in_console(message: &str) -> Option<(i32, Unasked, String)> {
    let rest = message.strip_prefix(unasked_mark()?)?;
    let mut words = rest.splitn(3, ' ');
    let (kind, why) = (words.next()?, words.next()?);
    let origin = match words.next() {
        Some("null") => "null".to_owned(),
        Some(o) => url::Url::parse(o)
            .ok()
            .map(|u| u.origin())
            .filter(|o| o.is_tuple())
            .map_or_else(|| "unknown".to_owned(), |o| o.ascii_serialization()),
        None => "unknown".to_owned(),
    };
    let (kind, _) = asked_in_script(&format!("{kind}:0"));
    let why = match why {
        "binding" => Unasked::NoBinding,
        "answered" => Unasked::Answered,
        "unfocused" => Unasked::Unfocused,
        _ => return None,
    };
    Some((kind?, why, origin))
}

/// What starts [`unasked_in_console`]'s line: secret to the process, so a
/// page's own line never reads as the script's.
/// `None` without the system's randomness: a mark a page could guess
/// would let it write the view's log, so then there is none, the script
/// says nothing and every console line is the page's.
fn unasked_mark() -> Option<&'static str> {
    static MARK: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    MARK.get_or_init(|| {
        let mut secret = [0u8; 8];
        getrandom::fill(&mut secret).ok()?;
        Some(format!(
            "\u{1}ljos-unasked-{:016x} ",
            u64::from_ne_bytes(secret)
        ))
    })
    .as_deref()
}

/// The questions the page's script asked where scripts ran in `context`
/// (in any, with `None`) are no longer asked: the page went.
fn scripted_gone(shared: &Shared, context: Option<i64>) {
    let mut asked = Shared::lock(&shared.asked);
    let gone: Vec<u64> = asked
        .iter()
        .filter(|(_, a)| {
            matches!(a, Asked::Scripted { context: c, .. } if context.is_none_or(|g| g == *c))
        })
        .map(|(id, _)| *id)
        .collect();
    for id in gone {
        asked.remove(&id);
        shared.sink.send(Ev::PermissionGone { id });
    }
}

fn evaluate(dev: &mut Dev, script: u64, source: &str, context: Option<i64>) -> Vec<u8> {
    let mut params = json!({ "expression": source, "returnByValue": true });
    if let Some(c) = context {
        params["contextId"] = json!(c);
    }
    dev.call("Runtime.evaluate", params, Pending::Eval(script))
}

/// What `Runtime.evaluate` gave back, to the view; a script that threw
/// says so on the console, as one the page ran would.
fn script_result(shared: &Shared, script: u64, success: bool, result: &Json) {
    if let Some(ex) = result.get("exceptionDetails") {
        let what = ex["exception"]["description"]
            .as_str()
            .and_then(|d| d.lines().next())
            .or_else(|| ex["text"].as_str())
            .unwrap_or("exception");
        shared.sink.send(Ev::Console {
            level: 2,
            message: format!("Uncaught {what}"),
            line: ex["lineNumber"].as_i64().unwrap_or(0) as i32 + 1,
            source: ex["url"].as_str().unwrap_or_default().to_owned(),
        });
    }
    if script == 0 {
        return;
    }
    let value = (success && result.get("exceptionDetails").is_none())
        .then(|| result["result"].get("value").cloned())
        .flatten();
    shared.sink.send(Ev::ScriptResult { id: script, value });
}

/// The source the page is given for `script`: run where its injection
/// point says, and only in the main frame unless it runs in all.
fn script_source(script: &Script) -> String {
    let body = &script.source;
    let timed = match script.injection_point {
        DOCUMENT_CREATION => body.clone(),
        DOCUMENT_READY => format!(
            "(function(){{const run=function(){{\n{body}\n}};\
             if(document.readyState==='loading')\
             document.addEventListener('DOMContentLoaded',run,{{once:true}});else run();}})();"
        ),
        // Deferred: once the page has loaded, or half a second after its
        // document is ready, whichever is first.
        d => {
            debug_assert_eq!(d, DEFERRED);
            format!(
                "(function(){{let done=false;const run=function(){{if(done)return;done=true;\n{body}\n}};\
                 if(document.readyState==='complete'){{run();return;}}\
                 window.addEventListener('load',run,{{once:true}});\
                 const soon=function(){{setTimeout(run,500);}};\
                 if(document.readyState==='loading')\
                 document.addEventListener('DOMContentLoaded',soon,{{once:true}});else soon();}})();"
            )
        }
    };
    if script.sub_frames {
        timed
    } else {
        format!("if (window === window.top) {{\n{timed}\n}}")
    }
}

/// Every new document gets `scripts`; with `now`, the documents there
/// already do too.
fn install_scripts(dev: &mut Dev, scripts: &[Script], now: bool, out: &mut Vec<Vec<u8>>) {
    for id in std::mem::take(&mut dev.installed) {
        out.push(dev.call(
            "Page.removeScriptToEvaluateOnNewDocument",
            json!({ "identifier": id }),
            Pending::Ignore,
        ));
    }
    for s in scripts {
        let mut params = json!({ "source": script_source(s), "runImmediately": now });
        if s.world != 0 {
            dev.world_for_new_documents(s.world, out);
            params["worldName"] = json!(world_name(s.world));
        }
        dev.adding += 1;
        out.push(dev.call(
            "Page.addScriptToEvaluateOnNewDocument",
            params,
            Pending::AddScript,
        ));
    }
}

fn mouse_event(m: &PageMouse) -> MouseEvent {
    MouseEvent {
        x: m.x.round() as c_int,
        y: m.y.round() as c_int,
        modifiers: m.modifiers,
    }
}

pub(crate) fn start(e: &Engine, sink: Sink, start: Start) -> Result<std::rc::Rc<dyn Page>, String> {
    pump_into(e);
    let shared = shared_for(e, sink, &start);
    begin(e, &shared, start)?;
    let page = std::rc::Rc::new(CefPage { shared });
    register(e, &page)?;
    Ok(page)
}

/// `shared`'s browser is made, or waits for its profile to be ready.
fn begin(e: &Engine, shared: &Arc<Shared>, mut start: Start) -> Result<(), String> {
    let profile = with_global(e, &start.profile, |g| context_for(e, g, &start.profile))?;
    let unready = profile.as_ref().is_some_and(|(_, ready)| {
        let mut r = Shared::lock(ready);
        if !r.ready {
            r.waiting.push(Arc::downgrade(shared));
        }
        !r.ready
    });
    match profile {
        Some((context, ready)) if unready => {
            // The first page waits as it does for the blank one.
            shared.begins_with(&std::mem::take(&mut start.url));
            let wait = crate::backend::profile_wait();
            *Shared::lock(&shared.unborn) = Some(Unborn {
                start,
                context,
                ready,
                focus: None,
                waiting: waiting_from(wait),
            });
            // Still made once the profile is ready, for its next page.
            wait_for_profile(shared, wait);
        }
        profile => make_browser(shared, &start, profile.map(|(c, _)| c))?,
    }
    Ok(())
}

/// The view's browser is made, now that its profile is ready. One that
/// cannot be made fails the page it waited to show and stays unborn, not
/// waiting: the view's next page makes it again, as a view whose browser
/// could not be started starts it again.
fn born(shared: &Arc<Shared>) {
    let Some(mut u) = Shared::lock(&shared.unborn).take() else {
        return;
    };
    if shared.closing.load(Ordering::Relaxed) {
        return;
    }
    match make_browser(shared, &u.start, Some(u.context.clone())) {
        Ok(()) => {
            if let (Some(focus), Some(host)) = (u.focus, shared.host()) {
                host.set_focus(focus as c_int);
            }
        }
        Err(why) => {
            u.waiting = None;
            *Shared::lock(&shared.unborn) = Some(u);
            not_born(shared, &why);
        }
    }
}

/// A view's browser was not made (`why`): the page it waited to show
/// fails, once.
fn not_born(shared: &Arc<Shared>, why: &str) {
    let url = {
        let mut boot = Shared::lock(&shared.boot);
        // The view's next page is not the one they were for.
        boot.scripts.clear();
        boot.url.take()
    };
    if let Some(e) = engine_of(shared) {
        e.log(
            LogLevel::Warning,
            crate::CATEGORY,
            format!(
                "WebEngineView cannot show {}: {why}",
                url.as_deref().unwrap_or("a page")
            ),
        );
    }
    if let Some(url) = url {
        shared.load_step(|l| l.dropped(&url, LoadStatus::Failed, -2));
    }
}

/// A view with no browser that stopped waiting is asked for a page: its
/// browser is made again, at once in a profile that is ready by now, or
/// once it is.
fn reborn(shared: &Arc<Shared>) {
    let wait = crate::backend::profile_wait();
    let ready = {
        let mut unborn = Shared::lock(&shared.unborn);
        let Some(u) = unborn.as_mut().filter(|u| u.waiting.is_none()) else {
            return;
        };
        let mut r = Shared::lock(&u.ready);
        if !r.ready {
            r.waiting.retain(|w| w.strong_count() > 0);
            if !r
                .waiting
                .iter()
                .any(|w| std::ptr::eq(w.as_ptr(), Arc::as_ptr(shared)))
            {
                r.waiting.push(Arc::downgrade(shared));
            }
            u.waiting = waiting_from(wait);
        }
        r.ready
    };
    if ready {
        born(shared);
    } else {
        wait_for_profile(shared, wait);
    }
}

/// A view whose profile is not ready waits `wait` for it, or, when that is
/// no time, fails its page now; a view's first page and its next one wait
/// alike.
fn wait_for_profile(shared: &Arc<Shared>, wait: Duration) {
    if wait.is_zero() {
        not_born(shared, &not_ready(wait));
    } else {
        // CEF readies the context with work it does not announce.
        told_work();
    }
}

/// The view's browser, on its blank first page, and what every page of it
/// gets.
fn make_browser(
    shared: &Arc<Shared>,
    start: &Start,
    mut context: Option<RequestContext>,
) -> Result<(), String> {
    let window = WindowInfo::default().set_as_windowless(Default::default());
    // The view may have changed its colour while it waited for its profile.
    let color = *Shared::lock(&shared.background);
    *Shared::lock(&shared.made_on) = color;
    let mut settings = settings_for(start);
    settings.background_color = argb(color);
    // What starts with scripts off never runs any. This one is told, with
    // the rest of what its pages get, and can be told otherwise later.
    settings.javascript = State::from(sys::cef_state_t::STATE_ENABLED);
    let mut client = PageClient::new(shared.clone());
    let browser = browser_host_create_browser_sync(
        Some(&window),
        Some(&mut client),
        Some(&cef_string("")),
        Some(&settings),
        None,
        context.as_mut(),
    )
    .ok_or_else(|| "CEF made no browser".to_owned())?;
    if browser.host().is_none() {
        return Err("a browser with no host".to_owned());
    }
    attach(shared, browser, start, Made::Asked);
    Ok(())
}

/// A view's side of a browser, for the view `sink` tells.
fn shared_for(e: &Engine, sink: Sink, start: &Start) -> Arc<Shared> {
    let shared = Arc::new(Shared::new(
        Keep::of(&start.profile),
        sink,
        Geometry {
            width: start.width,
            height: start.height,
            scale: if start.scale > 0.0 { start.scale } else { 1.0 },
        },
        start.zoom,
    ));
    let _ = shared.profile.set(profile_key(&start.profile));
    shared
        .error_pages
        .store(start.error_pages, Ordering::Relaxed);
    let profile = &start.profile;
    *Shared::lock(&shared.agent) = agent_params(&profile.user_agent, &profile.accept_language);
    shared.javascript.store(start.javascript, Ordering::Relaxed);
    *Shared::lock(&shared.background) = start.background;
    ENGINES.with(|engines| {
        let mut engines = engines.borrow_mut();
        engines.retain(|(s, _)| s.strong_count() > 0);
        engines.push((Arc::downgrade(&shared), e.downgrade()));
    });
    shared
}

fn argb([r, g, b, a]: [u8; 4]) -> u32 {
    u32::from_be_bytes([a, r, g, b])
}

fn settings_for(start: &Start) -> BrowserSettings {
    let state = |on: bool| {
        State::from(if on {
            sys::cef_state_t::STATE_ENABLED
        } else {
            sys::cef_state_t::STATE_DISABLED
        })
    };
    BrowserSettings {
        windowless_frame_rate: 60,
        background_color: argb(start.background),
        javascript: state(start.javascript),
        ..Default::default()
    }
}

/// What `Emulation.setUserAgentOverride` is told of a profile; an empty
/// agent is no override at all.
fn agent_params(user_agent: &str, accept_language: &str) -> Json {
    let mut params = json!({ "userAgent": user_agent });
    if !accept_language.is_empty() {
        params["acceptLanguage"] = json!(accept_language);
    }
    params
}

const SCRIPTS_OFF: &str = "Emulation.setScriptExecutionDisabled";

fn scripts_off(dev: &mut Dev, off: bool) -> Vec<u8> {
    dev.call(SCRIPTS_OFF, json!({ "value": off }), Pending::Ignore)
}

const DRAW_ON: &str = "Emulation.setDefaultBackgroundColorOverride";

fn draw_on(dev: &mut Dev, [r, g, b, a]: [u8; 4]) -> Vec<u8> {
    let color = json!({ "r": r, "g": g, "b": b, "a": f64::from(a) / 255.0 });
    dev.call(DRAW_ON, json!({ "color": color }), Pending::Ignore)
}

/// `browser` becomes the one `shared`'s view shows, with what every page
/// of the view gets.
fn attach(shared: &Arc<Shared>, browser: ::cef::Browser, start: &Start, made: Made) {
    let Some(host) = browser.host() else {
        return;
    };
    let mut observer = PageDevTools::new(shared.clone());
    *Shared::lock(&shared.observer) = host.add_dev_tools_message_observer(Some(&mut observer));
    *Shared::lock(&shared.browser) = Some(browser);

    let mut out = Vec::new();
    // As the view has it now: a popup's may have changed since CEF was told.
    let color = *Shared::lock(&shared.background);
    if color != *Shared::lock(&shared.made_on) {
        out.extend(shared.draw(color));
    }
    // What every page of this view gets, before the first one loads.
    {
        let mut dev = Shared::lock(&shared.dev);
        dev.made = Some(Instant::now());
        out.push(dev.call("Runtime.enable", json!({}), Pending::Ignore));
        out.push(dev.call("Page.enable", json!({}), Pending::Ignore));
        out.push(dev.call(
            "Runtime.addBinding",
            json!({ "name": ASKING }),
            Pending::Setup(ASKING),
        ));
        out.push(dev.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": ask_first_script(shared.keep) }),
            Pending::Setup("the script that asks the view first"),
        ));
        out.push(dev.call(
            "Runtime.addBinding",
            json!({ "name": POSTING }),
            Pending::Setup(POSTING),
        ));
        out.push(dev.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": HOST }),
            Pending::Setup("the page's way to its view"),
        ));
        // As the view has them now: it may have waited for its profile.
        let agent = Shared::lock(&shared.agent).clone();
        if agent != agent_params("", "") {
            out.push(dev.call("Emulation.setUserAgentOverride", agent, Pending::Ignore));
        }
        if !shared.javascript.load(Ordering::Relaxed) {
            out.push(scripts_off(&mut dev, true));
        }
        if !shared.error_pages.load(Ordering::Relaxed) {
            out.push(hold_documents(&mut dev, true));
        }
        // A page opened in a new window is under way: its scripts run
        // from now on.
        if made == Made::Opened {
            install_scripts(&mut dev, &start.scripts, true, &mut out);
        }
        out.push(dev.call("Page.getFrameTree", json!({}), Pending::FrameTree));
    }
    if made == Made::Asked {
        let mut dev = Shared::lock(&shared.dev);
        // In before the view's first page, which waits for the blank one
        // and for the renderer to have these (see `Boot`).
        install_before_first_page(
            &mut dev,
            &mut Shared::lock(&shared.boot),
            &start.scripts,
            &mut out,
        );
        shared.begins_with(&start.url);
        out.push(dev.call(
            "Page.navigate",
            json!({ "url": "about:blank" }),
            Pending::Ignore,
        ));
    }
    // Told before the first page is asked for: the effect that tells a
    // view's browser it is hidden ran before there was one.
    if start.hidden {
        host.was_hidden(1);
    }
    told_work();
    shared.send_dev(out);
    host.set_audio_muted(start.muted as c_int);
    let mut profile = host.request_context();
    GLOBAL.with(|g| {
        if let Ok(Some(Ok(g))) = g.try_borrow_mut().as_deref_mut() {
            // A new view of a profile that keeps no answer is asked again.
            g.every_time.retain(|(context, origin, kind)| {
                let same = context.is_same(profile.as_mut()) == 1;
                if same {
                    forget_answer(context, origin, *kind);
                }
                !same
            });
        }
    });
    // A DevTools front end that came first.
    shared.pass_inspected();
}

/// `page` is closed with the others when the web engine shuts down.
fn register(e: &Engine, page: &std::rc::Rc<CefPage>) -> Result<(), String> {
    with_global(e, &ProfileSpec::default(), |g| {
        g.pages.retain(|p| p.strong_count() > 0);
        g.pages.push(std::rc::Rc::downgrade(page));
        g.browsers.retain(|b| {
            Shared::lock(&b.browser).is_some()
                || Shared::lock(&b.unborn).is_some()
                || Shared::lock(&b.adopting).is_some()
        });
        g.browsers.push(page.shared.clone());
    })
}

/// Whether `view` would show its pages in the profile `opener`'s page is
/// in: a page opened in a view of another profile is not shown there.
// Qt 6.11: openIn on a view of another profile leaves that view as it
// was, showing nothing of the request.
fn same_profile(e: &Engine, opener: &Shared, view: ObjectId) -> bool {
    let theirs = crate::view::start_for(e, view).map(|s| profile_key(&s.profile));
    let same = theirs.as_ref() == opener.profile.get();
    if !same {
        e.log(
            LogLevel::Warning,
            crate::CATEGORY,
            "WebEngineNewWindowRequest.openIn: a page cannot open in a view of another profile"
                .to_owned(),
        );
    }
    same
}

/// What CEF is given to make a browser of its own (a page's new window)
/// for a view, and the page that view shows it as.
struct Adopted {
    page: std::rc::Rc<dyn Page>,
    shared: Arc<Shared>,
    window: WindowInfo,
    client: Client,
    settings: BrowserSettings,
}

/// A page of `view`'s for a browser CEF is about to make: once CEF has
/// made it, the view shows it as it does one it asked for, but without
/// the blank page first, which would be the one shown.
fn adopt(e: &Engine, view: ObjectId, made: Made) -> Option<Adopted> {
    let start = crate::view::start_for(e, view)?;
    let shared = shared_for(e, Sink::new(e, view), &start);
    {
        let mut boot = Shared::lock(&shared.boot);
        boot.loaded = true;
        boot.behind = false;
    }
    let settings = settings_for(&start);
    *Shared::lock(&shared.made_on) = start.background;
    *Shared::lock(&shared.adopting) = Some((start, made));
    let client = PageClient::new(shared.clone());
    let page = std::rc::Rc::new(CefPage {
        shared: shared.clone(),
    });
    register(e, &page).ok()?;
    Some(Adopted {
        page,
        shared,
        window: WindowInfo::default().set_as_windowless(Default::default()),
        client,
        settings,
    })
}

impl CefPage {
    /// The page shown moves to `url`, which is within it. That is no load,
    /// and nobody is asked: the browser goes there of itself.
    // Qt 6.11: the load on its way to another page is stopped.
    fn move_within(&self, url: &str) {
        let (there, waiting) = {
            let loads = Shared::lock(&self.shared.loads);
            (loads.is_at(url), loads.waiting())
        };
        self.shared.load_step(Loads::moved_within);
        // As the view wrote it; Chromium says how it writes it.
        self.shared.sink.send(Ev::Url(url.to_owned()));
        Shared::lock(&self.shared.typed).take();
        if !there {
            let frame = self.browser().and_then(|b| b.main_frame());
            if let Some(frame) = frame {
                frame.load_url(Some(&cef_string(url)));
            }
        } else if waiting {
            // Told to go where it is, the browser would load it again.
            self.halt();
        }
    }

    /// Loads the view's first page, which is not in yet, once more. The
    /// browser, asked to reload, would load the blank page it shows.
    fn reload_first(&self, reload: &Reloading) {
        let url = reload.url.as_str();
        let goes = engine_of(&self.shared).is_none_or(|e| {
            let nav = Navigation {
                url: url.to_owned(),
                kind: RELOAD_NAVIGATION,
                main_frame: true,
                form_data: false,
            };
            crate::view::ask_navigation(&e, self.shared.sink.view(), nav)
        });
        let left = Shared::lock(&self.shared.loads).reload(reload, goes);
        match left {
            Reload::Nothing => {}
            Reload::Go => self.navigate(url),
            // The browser was not asked for it yet.
            Reload::Again if self.shared.booting() => {}
            Reload::Again => {
                // Chromium drops a navigation to the address it is on its
                // way to when it is asked for soon after that one: the
                // request before goes first.
                Shared::lock(&self.shared.loads).anew();
                if let Some(b) = self.browser() {
                    b.stop_load();
                }
                self.shared.load(url);
            }
            Reload::Stop => self.stop(),
            Reload::Reject => self.shared.load_step(|l| l.rejected(url, false)),
        }
    }

    /// Whether `act` waits: the view does it as it hears something from
    /// inside one of CEF's callbacks, and Chromium cannot take it there, or
    /// something it told the browser before waits. It is done as soon as
    /// the callback returns.
    fn later(&self, act: Act) -> bool {
        let now = match WITHIN.get() {
            Within::Nothing => true,
            Within::Shown => act == Act::Stop,
            Within::Making => false,
        };
        let mut acts = Shared::lock(&self.shared.acts);
        if now && acts.is_empty() {
            return false;
        }
        acts.push(act);
        if acts.len() == 1 {
            told_work();
            let mut task = ActLater::new(Arc::downgrade(&self.shared));
            post_task(ThreadId::UI, Some(&mut task));
        }
        true
    }

    fn act(&self, act: Act) {
        match act {
            Act::Go(url) => self.navigate(&url),
            Act::Back => self.go_back(),
            Act::Forward => self.go_forward(),
            Act::Reload => self.reload(),
            Act::Stop => self.stop(),
        }
    }

    /// Stops what the browser is loading, or was to load once the blank page
    /// is in, which then never loads.
    fn halt(&self) {
        if Shared::lock(&self.shared.boot).url.take().is_some() {
            return;
        }
        if let Some(b) = self.browser() {
            b.stop_load();
        }
    }

    fn browser(&self) -> Option<::cef::Browser> {
        told_work();
        Shared::lock(&self.shared.browser).clone()
    }

    fn host(&self) -> Option<BrowserHost> {
        told_work();
        self.shared.host()
    }

    /// DevTools messages the view sends, as [`CefPage::host`] tells.
    fn send_dev(&self, messages: Vec<Vec<u8>>) {
        told_work();
        self.shared.send_dev(messages);
    }
}

/// Pastes `text` into the focused element as a paste from the clipboard
/// does: the paste key's `keydown` (`down`, its init), then where the page
/// lets that go by a `paste` event carrying the text, and where it lets
/// that go by too the text typed in.
const PASTE: &str = r#"(text, down) => {
  let at = document.activeElement || document.body;
  while (at && at.shadowRoot && at.shadowRoot.activeElement) at = at.shadowRoot.activeElement;
  if (!at) return;
  const flags = { bubbles: true, cancelable: true, composed: true };
  if (!at.dispatchEvent(new KeyboardEvent("keydown", { ...flags, ...down }))) return;
  const data = new DataTransfer();
  data.setData("text/plain", text);
  if (at.dispatchEvent(new ClipboardEvent("paste", { ...flags, clipboardData: data })))
    document.execCommand("insertText", false, text);
}"#;

/// What a page's `KeyboardEvent` says of the key Chromium is told of as
/// `k`: the letter and Insert keys paste.
fn keydown_init(k: &PageKey) -> Json {
    let shift = k.modifiers & backend::modifier::SHIFT != 0;
    let (key, code) = match u8::try_from(k.windows_code) {
        Ok(c @ b'A'..=b'Z') => {
            let c = char::from(c);
            let key = if shift { c } else { c.to_ascii_lowercase() };
            (key.to_string(), format!("Key{c}"))
        }
        _ if k.windows_code == 0x2d => ("Insert".to_owned(), "Insert".to_owned()),
        _ => ("Unidentified".to_owned(), String::new()),
    };
    json!({
        "key": key,
        "code": code,
        "keyCode": k.windows_code,
        "which": k.windows_code,
        "shiftKey": shift,
        "ctrlKey": k.modifiers & backend::modifier::CONTROL != 0,
        "altKey": k.modifiers & backend::modifier::ALT != 0,
        "metaKey": k.modifiers & backend::modifier::COMMAND != 0,
    })
}

impl Page for CefPage {
    fn navigate(&self, url: &str) {
        if self.browser().is_none() && Shared::lock(&self.shared.unborn).is_none() {
            return;
        }
        if self.later(Act::Go(url.to_owned())) {
            return;
        }
        let _telling = Telling::new();
        if is_script(url) {
            let mut boot = Shared::lock(&self.shared.boot);
            if boot.done() {
                drop(boot);
                self.shared.run(url);
            } else {
                boot.scripts.push(url.to_owned());
                drop(boot);
                reborn(&self.shared);
            }
            return;
        }
        if self.within(url) {
            self.move_within(url);
            return;
        }
        self.shared.load_step(|l| l.go(url));
        {
            let mut boot = Shared::lock(&self.shared.boot);
            if !boot.done() {
                boot.url = Some(url.to_owned());
                drop(boot);
                reborn(&self.shared);
                return;
            }
        }
        self.shared.load(url);
    }

    fn within(&self, url: &str) -> bool {
        Shared::lock(&self.shared.loads).within(url)
    }

    fn turned_down(&self, url: &str) -> bool {
        let _telling = Telling::new();
        let waiting = Shared::lock(&self.shared.loads).waiting();
        self.shared.load_step(|l| l.turned_down(url));
        if waiting {
            self.halt();
        }
        true
    }

    fn set_error_pages(&self, on: bool) {
        if self.shared.error_pages.swap(on, Ordering::Relaxed) == on {
            return;
        }
        // One not made yet is told as it is made.
        if self.browser().is_some() {
            let hold = hold_documents(&mut Shared::lock(&self.shared.dev), !on);
            self.send_dev(vec![hold]);
        }
    }

    fn set_agent(&self, user_agent: &str, accept_language: &str) {
        let agent = agent_params(user_agent, accept_language);
        if std::mem::replace(&mut *Shared::lock(&self.shared.agent), agent.clone()) == agent {
            return;
        }
        // One not made yet is told as it is made, here and below.
        if self.browser().is_some() {
            let agent = Shared::lock(&self.shared.dev).call(
                "Emulation.setUserAgentOverride",
                agent,
                Pending::Ignore,
            );
            self.send_dev(vec![agent]);
        }
    }

    // Qt 6.11: the page shown keeps what its scripts made; the next one,
    // or this one loaded again, runs them or not.
    fn set_javascript(&self, on: bool) {
        if self.shared.javascript.swap(on, Ordering::Relaxed) == on {
            return;
        }
        if self.browser().is_some() {
            let off = scripts_off(&mut Shared::lock(&self.shared.dev), !on);
            self.send_dev(vec![off]);
        }
    }

    fn set_background(&self, color: [u8; 4]) {
        if std::mem::replace(&mut *Shared::lock(&self.shared.background), color) == color {
            return;
        }
        if self.browser().is_some() {
            let draw = self.shared.draw(color);
            self.send_dev(draw.into_iter().collect());
        }
    }

    fn go_back(&self) {
        if self.later(Act::Back) {
            return;
        }
        let _telling = Telling::new();
        if let Some(b) = self.browser()
            && b.can_go_back() == 1
        {
            b.go_back();
        }
    }

    fn go_forward(&self) {
        if self.later(Act::Forward) {
            return;
        }
        let _telling = Telling::new();
        if let Some(b) = self.browser()
            && b.can_go_forward() == 1
        {
            b.go_forward();
        }
    }

    fn reload(&self) {
        if self.later(Act::Reload) {
            return;
        }
        let _telling = Telling::new();
        let first = Shared::lock(&self.shared.loads).reloading();
        if let Some(first) = first {
            self.reload_first(&first);
            return;
        }
        // A window's first page the browser has to load again, on its way or
        // not.
        Shared::lock(&self.shared.loads).again();
        if let Some(b) = self.browser() {
            b.reload();
        }
    }

    fn stop(&self) {
        // Told now, also where the browser is told later: a reload the view is
        // being asked about is of a load that is to end.
        Shared::lock(&self.shared.loads).stopping();
        if self.later(Act::Stop) {
            return;
        }
        let _telling = Telling::new();
        // A page still waiting for the blank one never loads.
        let held = Shared::lock(&self.shared.boot).url.take();
        if let Some(url) = held {
            self.shared
                .load_step(|l| l.dropped(&url, LoadStatus::Stopped, -3));
            return;
        }
        Shared::lock(&self.shared.loads).halt();
        self.halt();
    }

    fn resize(&self, width: f64, height: f64, scale: f64) {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        let rescaled = {
            let mut g = Shared::lock(&self.shared.geometry);
            let rescaled = g.scale != scale;
            *g = Geometry {
                width,
                height,
                scale,
            };
            rescaled
        };
        if let Some(host) = self.host() {
            if rescaled {
                host.notify_screen_info_changed();
            }
            host.was_resized();
        }
    }

    fn set_zoom(&self, factor: f64) {
        *Shared::lock(&self.shared.zoom) = factor;
        if let Some(host) = self.host() {
            self.shared.apply_zoom(&host);
        }
    }

    fn set_hidden(&self, hidden: bool) {
        // A popup being adopted is shown as its start says once made.
        if let Some((start, _)) = Shared::lock(&self.shared.adopting).as_mut() {
            start.hidden = hidden;
            return;
        }
        if let Some(u) = Shared::lock(&self.shared.unborn).as_mut() {
            u.start.hidden = hidden;
            return;
        }
        if let Some(host) = self.host() {
            host.was_hidden(hidden as c_int);
        }
    }

    fn set_focus(&self, focus: bool) {
        if let Some(u) = Shared::lock(&self.shared.unborn).as_mut() {
            u.focus = Some(focus);
            return;
        }
        if let Some(host) = self.host() {
            host.set_focus(focus as c_int);
        }
    }

    fn set_muted(&self, muted: bool) {
        if let Some((start, _)) = Shared::lock(&self.shared.adopting).as_mut() {
            start.muted = muted;
            return;
        }
        if let Some(u) = Shared::lock(&self.shared.unborn).as_mut() {
            u.start.muted = muted;
            return;
        }
        if let Some(host) = self.host() {
            host.set_audio_muted(muted as c_int);
        }
    }

    fn run_script(&self, id: u64, source: &str, world: i32) {
        // Qt 6.11: nor is one run while the view's pages run no scripts.
        if self.browser().is_none() || !self.shared.javascript.load(Ordering::Relaxed) {
            // No page to run in: not yet, or a browser that was not made.
            script_result(&self.shared, id, false, &Json::Null);
            return;
        }
        let mut out = Vec::new();
        {
            let mut dev = Shared::lock(&self.shared.dev);
            if world == 0 {
                out.push(evaluate(&mut dev, id, source, None));
            } else if let Some(&context) = dev.contexts.get(&world) {
                out.push(evaluate(&mut dev, id, source, Some(context)));
            } else {
                dev.world_for_new_documents(world, &mut out);
                let first = !dev.waiting.contains_key(&world);
                dev.waiting
                    .entry(world)
                    .or_default()
                    .push((id, source.to_owned()));
                if first {
                    match dev.main_frame.clone() {
                        Some(frame) => out.push(dev.call(
                            "Page.createIsolatedWorld",
                            json!({ "frameId": frame, "worldName": world_name(world) }),
                            Pending::Isolated(world),
                        )),
                        None => {
                            dev.waiting.remove(&world);
                            drop(dev);
                            script_result(&self.shared, id, false, &Json::Null);
                        }
                    }
                }
            }
        }
        self.send_dev(out);
    }

    fn post_message(&self, json: &str) {
        if self.browser().is_none() {
            return;
        }
        let call = {
            let mut dev = Shared::lock(&self.shared.dev);
            dev.call(
                "Runtime.evaluate",
                json!({ "expression": deliver_script(json) }),
                Pending::Ignore,
            )
        };
        self.send_dev(vec![call]);
    }

    fn set_scripts(&self, scripts: &[Script]) {
        // A popup being adopted gets its start's scripts once made.
        if let Some((start, _)) = Shared::lock(&self.shared.adopting).as_mut() {
            start.scripts = scripts.to_vec();
            return;
        }
        if let Some(u) = Shared::lock(&self.shared.unborn).as_mut() {
            u.start.scripts = scripts.to_vec();
            return;
        }
        let mut out = Vec::new();
        install_before_first_page(
            &mut Shared::lock(&self.shared.dev),
            &mut Shared::lock(&self.shared.boot),
            scripts,
            &mut out,
        );
        self.send_dev(out);
    }

    fn mouse(&self, m: PageMouse) {
        let Some(host) = self.host() else {
            return;
        };
        let ev = mouse_event(&m);
        use sys::cef_mouse_button_type_t as B;
        let button = MouseButtonType::from(match m.button {
            1 => B::MBT_MIDDLE,
            2 => B::MBT_RIGHT,
            _ => B::MBT_LEFT,
        });
        match m.kind {
            MouseKind::Press => host.send_mouse_click_event(Some(&ev), button, 0, m.clicks.max(1)),
            MouseKind::Release => {
                host.send_mouse_click_event(Some(&ev), button, 1, m.clicks.max(1))
            }
            MouseKind::Move => host.send_mouse_move_event(Some(&ev), 0),
            MouseKind::Leave => host.send_mouse_move_event(Some(&ev), 1),
        }
    }

    fn wheel(&self, x: f64, y: f64, dx: f64, dy: f64, modifiers: u32) {
        if let Some(host) = self.host() {
            let ev = MouseEvent {
                x: x.round() as c_int,
                y: y.round() as c_int,
                modifiers,
            };
            host.send_mouse_wheel_event(Some(&ev), dx.round() as c_int, dy.round() as c_int);
        }
    }

    fn key(&self, k: &PageKey) {
        let Some(host) = self.host() else {
            return;
        };
        use sys::cef_key_event_type_t as T;
        let mut ev = KeyEvent {
            type_: KeyEventType::from(if k.press {
                T::KEYEVENT_RAWKEYDOWN
            } else {
                T::KEYEVENT_KEYUP
            }),
            modifiers: k.modifiers,
            windows_key_code: k.windows_code,
            native_key_code: k.native_code,
            ..Default::default()
        };
        host.send_key_event(Some(&ev));
        // What the key types follows its press. Chromium on Linux types
        // nothing held with Control, so a character AltGr composes, which
        // arrives as Control and Alt, is typed without them.
        if k.press && !k.text.is_empty() {
            let altgr = backend::modifier::CONTROL | backend::modifier::ALT;
            if k.modifiers & altgr == altgr {
                ev.modifiers &= !altgr;
            }
            for unit in k.text.encode_utf16() {
                ev.type_ = KeyEventType::from(T::KEYEVENT_CHAR);
                ev.character = unit;
                ev.unmodified_character = unit;
                host.send_key_event(Some(&ev));
            }
        }
    }

    fn compose(&self, text: &str, cursor: usize) {
        let Some(host) = self.host() else {
            return;
        };
        let len = text.encode_utf16().count() as u32;
        let cursor = text
            .chars()
            .take(cursor)
            .map(char::len_utf16)
            .sum::<usize>() as u32;
        let underline = CompositionUnderline {
            range: Range { from: 0, to: len },
            color: 0xff00_0000,
            ..Default::default()
        };
        let none = Range {
            from: u32::MAX,
            to: u32::MAX,
        };
        host.ime_set_composition(
            Some(&cef_string(text)),
            Some(&[underline]),
            Some(&none),
            Some(&Range {
                from: cursor,
                to: cursor,
            }),
        );
    }

    fn commit(&self, text: &str) {
        if let Some(host) = self.host() {
            let none = Range {
                from: u32::MAX,
                to: u32::MAX,
            };
            host.ime_commit_text(Some(&cef_string(text)), Some(&none), 0);
        }
    }

    fn paste(&self, text: &str, paste: &PageKey) {
        let Some(frame) = self
            .browser()
            .and_then(|b| b.focused_frame().or_else(|| b.main_frame()))
        else {
            return;
        };
        let text = Json::String(text.to_owned());
        let down = keydown_init(paste);
        frame.execute_java_script(
            Some(&cef_string(&format!("({PASTE})({text}, {down})"))),
            None,
            0,
        );
    }

    fn answer(&self, id: u64, allow: bool) {
        let asked = Shared::lock(&self.shared.asked).remove(&id);
        if let Some(a) = asked {
            a.answer(allow, &self.shared);
        }
    }

    fn forget_permission(&self, origin: &str, kind: i32) {
        Shared::lock(&self.shared.answered).remove(&(origin.to_owned(), kind));
        if let Some(context) = self.host().and_then(|h| h.request_context()) {
            forget_answer(&context, origin, kind);
        }
    }

    fn redraw(&self) {
        {
            let mut boot = Shared::lock(&self.shared.boot);
            if !boot.done() {
                // Nothing of the blank page is drawn.
                boot.redraw = true;
                return;
            }
        }
        told_work();
        self.shared.redraw();
    }

    fn dev_tools_url(&self) -> Option<String> {
        if self.shared.closing.load(Ordering::Relaxed) {
            return None;
        }
        let mut held = Shared::lock(&self.shared.inspector);
        if let Some(inspector) = &*held {
            return Some(inspector.address());
        }
        // CEF shows its own DevTools in a window of their own when the
        // browser is windowless: the front end is a page of the other
        // view's instead, talking to this one through the inspector.
        let shared = Arc::downgrade(&self.shared);
        let inspector = Inspector::start(move || {
            let mut task = PassInspected::new(shared.clone());
            post_task(ThreadId::UI, Some(&mut task));
        })
        .ok()?;
        let url = inspector.address();
        *held = Some(inspector);
        Some(url)
    }

    fn close_dev_tools(&self) {
        // The view's word: what puts back what the front end changed is
        // waited on, as the rest the view tells the browser is.
        told_work();
        self.shared.close_inspector();
    }

    fn close(&self) {
        if self.shared.closing.swap(true, Ordering::Relaxed) {
            return;
        }
        self.shared.sink.close();
        refuse_asked(&self.shared);
        Shared::lock(&self.shared.unborn).take();
        self.shared.close_inspector();
        let Some(host) = self.host() else { return };
        if WITHIN.get() == Within::Nothing {
            host.close_browser(1);
        } else {
            // Chromium is not done with the browser.
            post_task(ThreadId::UI, Some(&mut CloseLater::new(host)));
        }
    }
}

impl Drop for CefPage {
    fn drop(&mut self) {
        self.close();
    }
}

// --- shutting down ----------------------------------------------------------

/// How long [`shutdown`] waits for browsers to say they have closed.
const CLOSE_DEADLINE: Duration = Duration::from_secs(10);

/// Closes every browser still open, waits until CEF says each has closed,
/// and shuts CEF down. A browser whose view has gone was told to close,
/// but its engine no longer runs CEF's work, so nothing finished closing
/// it; and a process that ends with CEF running hangs in its exit, waiting
/// on CEF's threads. So the work is done here, on this thread, until every
/// browser has closed: CEF must shut down on the thread that started it,
/// which is the only thread whose [`GLOBAL`] holds it.
///
/// Returns whether CEF had started here and has shut down; after it, no
/// page can show in this process.
pub(crate) fn shutdown() -> bool {
    let taken = GLOBAL.with(|g| {
        let mut g = g.borrow_mut();
        match g.take() {
            Some(Ok(global)) => {
                *g = Some(Err("the web engine has shut down".to_owned()));
                Some(global)
            }
            other => {
                *g = other;
                None
            }
        }
    });
    let Some(global) = taken else {
        return false;
    };
    // The work is done here from now on: never posted to an engine.
    if let Some(pump) = PUMP.get() {
        pump.post
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
    let _ = AWAKE.try_with(|a| *a.borrow_mut() = (None, None, None));
    let Global {
        contexts,
        this_run,
        every_time,
        journals,
        pages,
        browsers,
        ..
    } = global;
    for (context, origin, kind) in this_run.iter().chain(&every_time) {
        forget_answer(context, origin, *kind);
    }
    // The forgetting is on disk only once CEF has shut down and written
    // the profiles' Preferences: until then a journal stays, so a run
    // that ends sooner forgets the same answers again next time.
    let journals: Vec<PathBuf> = journals.into_iter().map(|(_, path)| path).collect();
    drop(this_run);
    drop(every_time);
    for shared in &browsers {
        shared.closing.store(true, Ordering::Relaxed);
        let host = Shared::lock(&shared.browser)
            .as_ref()
            .and_then(|b| b.host());
        if let Some(host) = host {
            host.close_browser(1);
        }
    }
    let open = || {
        browsers
            .iter()
            .filter(|b| Shared::lock(&b.browser).is_some())
            .count()
    };
    let started = Instant::now();
    while open() > 0 && started.elapsed() < CLOSE_DEADLINE {
        do_message_loop_work();
        std::thread::sleep(Duration::from_millis(5));
    }
    let left = open();
    if left > 0 {
        // CEF cannot shut down with a browser open; the process ends
        // without it, as it did before there was a shutdown.
        eprintln!(
            "ljos_webengine: {left} browser(s) did not close within {} s; CEF was not shut down",
            CLOSE_DEADLINE.as_secs()
        );
        return false;
    }
    drop(pages);
    drop(browsers);
    drop(contexts);
    // What closing left for the UI thread, before CEF stops.
    for _ in 0..10 {
        do_message_loop_work();
    }
    ::cef::shutdown();
    for journal in &journals {
        let _ = std::fs::remove_file(journal);
    }
    true
}

/// Empties the HTTP cache: Chromium's is the browser's, so any page of
/// the profile can ask.
pub(crate) fn clear_http_cache(e: &Engine, _spec: &ProfileSpec) {
    let pages: Vec<_> = GLOBAL.with(|g| match &*g.borrow() {
        Some(Ok(g)) => g.pages.iter().filter_map(std::rc::Weak::upgrade).collect(),
        _ => Vec::new(),
    });
    let _ = e;
    if let Some(page) = pages.first() {
        let m = Shared::lock(&page.shared.dev).call(
            "Network.clearBrowserCache",
            json!({}),
            Pending::Ignore,
        );
        page.send_dev(vec![m]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos_engine::ObjectId;

    #[test]
    fn the_asking_script_calls_the_names_the_view_uses() {
        assert!(ASK_FIRST.contains(&format!("globalThis.{ASKING};")));
        assert!(ASK_FIRST.contains(&format!("\"{ANSWERED}\"")));
        assert!(ASK_FIRST.contains("value: (number, refused) =>"));
    }

    #[test]
    fn the_asking_script_says_why_it_did_not_ask_as_the_view_reads_it() {
        assert!(ASK_FIRST.contains("info(MARK + kind"));
        assert!(ASK_FIRST.contains("if (MARK !== null)"));
        assert!(ASK_FIRST.contains("const origin = self.origin;"));
        let mark = unasked_mark().expect("the system has randomness");
        assert!(ask_first_script(Keep::Never).contains(&serde_json::to_string(mark).unwrap()));
        for why in ["binding", "answered"] {
            assert!(ASK_FIRST.contains(&format!("unasked(kind, \"{why}\")")));
        }
        assert!(ASK_FIRST.contains("unasked(9, \"unfocused\")"));
        let read = |line: &str| unasked_in_console(&format!("{mark}{line}"));
        assert_eq!(
            read("7 binding https://a.example:8443"),
            Some((7, Unasked::NoBinding, "https://a.example:8443".to_owned()))
        );
        assert_eq!(
            read("9 answered https://a.example/path?q=1"),
            Some((9, Unasked::Answered, "https://a.example".to_owned()))
        );
        assert_eq!(
            read("9 unfocused null"),
            Some((9, Unasked::Unfocused, "null".to_owned()))
        );
        assert_eq!(
            read("9 unfocused"),
            Some((9, Unasked::Unfocused, "unknown".to_owned()))
        );
        assert_eq!(
            read("8 binding file:///home/x"),
            Some((8, Unasked::NoBinding, "unknown".to_owned()))
        );
        // What else a page writes is the page's: it cannot know the mark.
        assert_eq!(unasked_in_console("ljos-unasked 7 binding"), None);
        assert_eq!(unasked_in_console("\u{1}ljos-unasked 7 binding"), None);
        assert_eq!(unasked_in_console(&format!("{mark}1 binding")), None);
        assert_eq!(unasked_in_console(&format!("{mark}7 anything")), None);
    }

    #[test]
    fn the_main_frames_page_of_an_origin_is_checked_for_the_asking_script() {
        let context = |frame: &str, default: bool, origin: &str| {
            json!({
                "id": 3,
                "origin": origin,
                "auxData": { "frameId": frame, "isDefault": default },
            })
        };
        let main = Some("F1");
        assert_eq!(
            asks_first_in(&context("F1", true, "http://127.0.0.1:8000"), main),
            Some("http://127.0.0.1:8000".to_owned())
        );
        // A file's page asks through the script too.
        assert_eq!(
            asks_first_in(&context("F1", true, "file://"), main),
            Some("file://".to_owned())
        );
        // A frame inside it, a world of the view's own scripts, a page
        // with no origin to be allowed anything, or no main frame known.
        assert_eq!(
            asks_first_in(&context("F2", true, "http://a.example"), main),
            None
        );
        assert_eq!(
            asks_first_in(&context("F1", false, "http://a.example"), main),
            None
        );
        for origin in ["null", "", "://", "data:"] {
            assert_eq!(
                asks_first_in(&context("F1", true, origin), main),
                None,
                "{origin}"
            );
        }
        assert_eq!(
            asks_first_in(&context("F1", true, "http://a.example"), None),
            None
        );
        // Read by the scenarios that check nothing went unasked.
        let note = without_asking_script("http://a.example", Began::default());
        assert!(note.contains("the view is not asked"), "{note}");
    }

    #[test]
    fn the_log_says_which_way_a_question_went_unasked() {
        let line = not_asked("http://127.0.0.1:8000/", 7, Unasked::NoOrigin);
        assert_eq!(
            line,
            "WebEngineView: \"http://127.0.0.1:8000/\" asked for notifications, \
             and the view is not asked: the page has no origin of its own"
        );
        let lines = [
            not_asked("o", 8, Unasked::NoBinding),
            not_asked("o", 9, Unasked::Answered),
            not_asked("o", 9, Unasked::File),
            not_asked("o", 8, Unasked::AnsweredBefore(true)),
            not_asked("o", 8, Unasked::AnsweredBefore(false)),
            not_asked("o", 9, Unasked::Unfocused),
            not_asked("o", 10, Unasked::AnsweredBefore(false)),
            unanswered_note("7:x", "with no question the view can read"),
        ];
        assert!(lines[0].contains("__ljosPermission was not yet a function"));
        assert!(lines[1].contains("the clipboard"));
        assert!(lines[3].ends_with("allowed it before"));
        assert!(lines[4].ends_with("refused it before"));
        assert!(lines[5].ends_with("did not have the focus, which Chromium refuses unasked"));
        assert!(lines[6].contains("asked for the list of installed fonts"));
        assert!(lines[7].contains("(3 characters, not logged) with no question the view can read"));
        assert!(!lines[7].contains("7:x"));
        // The scenarios look for one phrase in every one of them.
        assert!(lines.iter().all(|l| l.contains("the view is not asked")));
        // A page's own words never reach the log.
        let long = unanswered_note(&"secret".repeat(1000), "in no context");
        assert!(!long.contains("secret"));
        assert!(long.contains("(6000 characters, not logged) in no context"));
        // Every kind a prompt can bring has a name, and the same kind
        // that `permission_kind` gives.
        assert!(
            not_asked(
                "o",
                permission_kind(4 | 4096).unwrap(),
                Unasked::AnsweredBefore(true)
            )
            .contains("asked for the camera and the microphone,")
        );
        for kind in 1..=10 {
            let line = not_asked("o", kind, Unasked::AnsweredBefore(true));
            assert!(!line.contains("asked for permission"), "{line}");
        }
    }

    #[test]
    fn a_question_of_a_kind_the_view_is_not_asked_about_is_told() {
        let route = |payload: &str, asks_itself| {
            let (kind, _) = asked_in_script(payload);
            scripted_kind(kind, payload, "https://a.example", asks_itself)
        };
        assert_eq!(route("8:3", false), Ok(8));
        assert_eq!(route("7:3", true), Ok(7));
        let Err(file) = route("8:3", true) else {
            panic!("a file's page asked for its location goes on untold");
        };
        assert!(file.contains("asks the view itself"), "{file}");
        // A kind the script never asks about, written by the page: the
        // number is a kind, so it is named.
        let Err(other) = route("1:3", false) else {
            panic!("a question for the microphone goes on untold");
        };
        assert!(other.contains("asked for the microphone"), "{other}");
        assert!(other.contains("the view is not asked"), "{other}");
        // No kind at all: only its length, as for a question with no number.
        let Err(unread) = route("secret:3", false) else {
            panic!("a question of no kind the view can read goes on untold");
        };
        assert!(!unread.contains("secret"), "{unread}");
        assert!(unread.contains("the view is not asked"), "{unread}");
    }

    #[test]
    fn the_asking_script_says_what_it_asks_and_its_number() {
        assert_eq!(asked_in_script("8:3"), (Some(8), Some(3)));
        assert_eq!(asked_in_script("7:12"), (Some(7), Some(12)));
        assert_eq!(asked_in_script("9:1"), (Some(9), Some(1)));
        // Only what the script asks about; the page still goes on.
        assert_eq!(asked_in_script("1:4"), (None, Some(4)));
        assert_eq!(asked_in_script("5"), (None, Some(5)));
        assert_eq!(asked_in_script("x"), (None, None));
    }

    #[test]
    fn a_journal_lists_the_answers_written_down() {
        let dir = tempfile::tempdir().expect("a directory");
        let journal = dir.path().join(FORGET_FILE);
        assert!(read_journal(&journal).is_empty());
        append_journal(&journal, "https://a.example", 7).expect("written");
        append_journal(&journal, "http://127.0.0.1:8080", 8).expect("written");
        let mut text = std::fs::read_to_string(&journal).unwrap();
        text.push_str("not an answer\n");
        std::fs::write(&journal, text).unwrap();
        assert_eq!(
            read_journal(&journal),
            [
                ("https://a.example".to_owned(), 7),
                ("http://127.0.0.1:8080".to_owned(), 8)
            ]
        );
    }

    #[test]
    fn a_wait_for_a_profile_keeps_the_time_it_started_with() {
        assert!(waiting_from(Duration::ZERO).is_none(), "no time is no wait");
        // What `unborn` checks a wait by: the time it started with, not
        // the setting now.
        let w = waiting_from(Duration::from_secs(10)).expect("a wait");
        assert!(!w.over(w.since + Duration::from_secs(1)));
        assert!(w.over(w.since + Duration::from_secs(10)));
    }

    #[test]
    fn two_answers_to_one_origin_are_written_at_once_with_answered_free() {
        // Answers run on the Engine thread today, so this pins down how long
        // `written_then_kept` holds `answered`, not a race the app has: a
        // writer that held it would keep any other locker waiting on disk.
        let answered = Mutex::new(HashMap::new());
        let key = ("https://a.example".to_owned(), 7);
        // Each write waits for the other to be writing too: with a lock
        // held across the write, the second could not start and the first
        // gives up.
        let writing = (Mutex::new(0), std::sync::Condvar::new());
        let write = || {
            let (count, met) = &writing;
            let mut n = Shared::lock(count);
            *n += 1;
            met.notify_all();
            let (n, waited) = met
                .wait_timeout_while(n, Duration::from_secs(10), |n| *n < 2)
                .unwrap_or_else(PoisonError::into_inner);
            drop(n);
            if waited.timed_out() {
                return Err(std::io::Error::other("the other answer never wrote"));
            }
            Ok(())
        };
        std::thread::scope(|s| {
            for allow in [true, false] {
                let (answered, key, write) = (&answered, key.clone(), &write);
                s.spawn(move || {
                    written_then_kept(answered, Keep::Never, Some(key), allow, write)
                        .expect("written")
                });
            }
        });
        // Both were written, so both were recorded: the map keeps one
        // answer for the origin, the one recorded last.
        let kept = Shared::lock(&answered).get(&key).copied();
        assert!(kept.is_some(), "an answer written down is remembered");
    }

    #[test]
    fn an_answer_not_written_down_is_not_remembered() {
        let key = || Some(("https://a.example".to_owned(), 7));
        let answered = Mutex::new(HashMap::new());
        let failed = || Err(std::io::Error::other("the disk is full"));
        assert!(written_then_kept(&answered, Keep::Never, key(), true, &failed).is_err());
        assert!(
            Shared::lock(&answered).is_empty(),
            "the view would answer again by itself"
        );
        // The disk is written with `answered` free: if it were held, this write fails.
        let unheld = || {
            drop(
                answered
                    .try_lock()
                    .map_err(|_| std::io::Error::other("held"))?,
            );
            Ok(())
        };
        assert!(written_then_kept(&answered, Keep::Never, key(), true, &unheld).is_ok());
        assert_eq!(Shared::lock(&answered).get(&key().unwrap()), Some(&true));
        let kept_by_profile = Mutex::new(HashMap::new());
        assert!(
            written_then_kept(&kept_by_profile, Keep::ThisRun, key(), true, &|| Ok(())).is_ok()
        );
        assert!(
            Shared::lock(&kept_by_profile).is_empty(),
            "the profile keeps it, not the view"
        );
    }

    #[test]
    fn a_journal_that_cannot_be_written_says_so() {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("a file");
        std::fs::write(&file, "").expect("a file");
        let journal = file.join(FORGET_FILE);
        assert!(append_journal(&journal, "https://a.example", 7).is_err());
    }

    // A profile's directory may not be there when the view answers: CEF
    // may not have made it yet, or it was removed while the app ran. The
    // journal is the web engine's own file, so the web engine makes its
    // directory rather than lose the answer.
    #[test]
    fn a_journal_in_a_directory_not_there_yet_is_written() {
        let dir = tempfile::tempdir().expect("a directory");
        let journal = dir.path().join("not yet").join(FORGET_FILE);
        append_journal(&journal, "https://a.example", 7).expect("written");
        assert_eq!(
            std::fs::read_to_string(&journal).expect("read"),
            "7\thttps://a.example\n"
        );
    }

    #[test]
    fn an_answer_given_again_is_listed_once() {
        let mut list = Vec::new();
        let same = |a: &u8, b: &u8| a == b;
        assert!(push_once(
            &mut list,
            (1, "https://a.example".into(), 8),
            same
        ));
        assert!(!push_once(
            &mut list,
            (1, "https://a.example".into(), 8),
            same
        ));
        assert!(push_once(
            &mut list,
            (1, "https://a.example".into(), 7),
            same
        ));
        assert!(push_once(
            &mut list,
            (2, "https://a.example".into(), 8),
            same
        ));
        assert!(push_once(
            &mut list,
            (1, "https://b.example".into(), 8),
            same
        ));
        assert_eq!(list.len(), 4);
    }

    #[test]
    fn a_profile_says_which_of_its_paths_it_cannot_keep() {
        let spec = |storage: &str, cache: &str| ProfileSpec {
            storage_name: "p".into(),
            off_the_record: false,
            storage_path: storage.into(),
            cache_path: cache.into(),
            ..ProfileSpec::default()
        };
        assert!(ignored_paths(&spec("", ""), "").is_empty());
        assert!(ignored_paths(&spec("/data/p", "/cache/p"), "/cache/p").is_empty());
        let relative = ignored_paths(&spec("data/p", "cache/p"), "");
        assert_eq!(relative.len(), 2, "{relative:?}");
        assert!(relative[0].contains("persistentStoragePath \"data/p\""));
        assert!(relative[1].contains("cachePath \"cache/p\""));
        let later = ignored_paths(&spec("/data/q", "/cache/q"), "/cache/p");
        assert_eq!(later.len(), 1, "{later:?}");
        assert!(later[0].contains("caches in /cache/p"), "{later:?}");
        let none = ignored_paths(&spec("/data/q", "/cache/q"), "");
        assert!(none[0].contains("caches beside its data"), "{none:?}");
    }

    #[test]
    fn an_engine_on_macos_asks_for_the_login_keychain_only_for_a_profile_on_disk() {
        let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(
            keychain_switch(true, false, &words(&["ljos"])),
            Some("--use-mock-keychain"),
            "off the record, Chromium would ask the login keychain for \"Chromium Safe \
             Storage\" as it starts, for a key that encrypts nothing"
        );
        assert_eq!(
            keychain_switch(true, true, &words(&["ljos"])),
            None,
            "a profile on disk keeps its cookies under the keychain's key"
        );
        assert_eq!(
            keychain_switch(true, false, &words(&["ljos", "--use-mock-keychain"])),
            None,
            "asked for already, through LJOS_WEBENGINE_CHROMIUM_FLAGS"
        );
        assert_eq!(
            keychain_switch(false, false, &words(&["ljos"])),
            None,
            "only macOS has the keychain"
        );
    }

    #[test]
    fn the_profiles_made_when_the_engine_starts_decide_whether_it_keeps_the_keychain() {
        let made = |e: &Engine, storage_name: &str, off_the_record: bool| {
            let mut profile = WebEngineProfile::default();
            profile.storage_name = storage_name.into();
            profile.off_the_record = off_the_record;
            e.create_native(profile, None).expect("a profile");
        };
        let default = ProfileSpec::default();
        let kept = ProfileSpec {
            storage_name: "Kept".into(),
            off_the_record: false,
            ..Default::default()
        };
        let e = Engine::new();
        assert!(
            !any_profile_on_disk(&e, &default),
            "the default profile keeps nothing"
        );
        assert!(
            any_profile_on_disk(&e, &kept),
            "the starting view's own profile is on disk"
        );
        // A profile with no storage name keeps nothing on disk, whatever
        // its offTheRecord says, and one off the record keeps nothing.
        made(&e, "", false);
        made(&e, "Kept", true);
        assert!(!any_profile_on_disk(&e, &default));
        // A profile on disk declared elsewhere, while the view starting
        // CEF has the default one.
        made(&e, "Kept", false);
        assert!(any_profile_on_disk(&e, &default));
    }

    #[test]
    fn an_engine_with_no_display_says_what_its_pages_are_refused() {
        let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let warned = headless_warning(&words(&["ljos", "--ozone-platform=headless"]))
            .expect("a warning with no display");
        assert!(
            warned.contains("from a file")
                && warned.contains("location")
                && warned.contains("clipboard"),
            "{warned}"
        );
        assert_eq!(
            headless_warning(&words(&["ljos", "--ozone-platform=wayland"])),
            None
        );
        assert_eq!(headless_warning(&words(&["ljos"])), None);
        // The last word Chromium is given is the one it follows.
        assert!(
            headless_warning(&words(&[
                "ljos",
                "--ozone-platform=x11",
                "--ozone-platform=headless"
            ]))
            .is_some()
        );
        assert_eq!(
            headless_warning(&words(&[
                "ljos",
                "--ozone-platform=headless",
                "--ozone-platform=x11"
            ])),
            None
        );
    }

    #[test]
    fn a_profile_that_keeps_no_answer_has_the_view_asked_every_time() {
        let mark = serde_json::to_string(&unasked_mark()).expect("a mark is JSON");
        assert_eq!(
            ask_first_script(Keep::Never),
            format!("{ASK_FIRST}(true, {mark});")
        );
        for keep in [Keep::ThisRun, Keep::Always] {
            assert_eq!(
                ask_first_script(keep),
                format!("{ASK_FIRST}(false, {mark});")
            );
        }
    }

    #[test]
    fn a_page_that_cannot_be_reached_is_kept_out_and_every_other_document_goes_on() {
        let page = |more: Json| {
            let mut params = json!({
                "requestId": "7",
                "frameId": "main",
                "request": { "url": "http://localhost/a", "urlFragment": "#x" },
            });
            for (key, value) in more.as_object().into_iter().flatten() {
                params[key] = value.clone();
            }
            paused(&params, Some("main"))
        };
        let goes_on = Some(Paused {
            method: "Fetch.continueRequest",
            params: json!({ "requestId": "7" }),
            kept_out: None,
        });
        assert_eq!(
            page(json!({ "responseErrorReason": "ConnectionRefused" })),
            Some(Paused {
                method: "Fetch.failRequest",
                params: json!({ "requestId": "7", "errorReason": "Aborted" }),
                kept_out: Some(("http://localhost/a#x".to_owned(), -102)),
            })
        );
        // The server answered, if only to say there is no such page.
        assert_eq!(page(json!({ "responseStatusCode": 200 })), goes_on);
        assert_eq!(page(json!({ "responseStatusCode": 404 })), goes_on);
        // A frame inside the page shows its own error.
        assert_eq!(
            page(json!({ "frameId": "inner", "responseErrorReason": "ConnectionRefused" })),
            goes_on
        );
        // An error DevTools has no name for.
        assert_eq!(page(json!({ "responseErrorReason": "Failed" })), goes_on);
        // Held before it was sent, which only a DevTools front end asks for.
        assert_eq!(page(json!({})), None);
    }

    #[test]
    fn what_a_page_may_be_asked_is_a_permission_type() {
        assert_eq!(permission_kind(4 | 4096), Some(3));
        assert_eq!(permission_kind(4096), Some(1));
        assert_eq!(permission_kind(256), Some(8));
        assert_eq!(permission_kind(1 << 30), None);
    }

    #[test]
    fn bgra_becomes_rgba_where_it_changed() {
        let src = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut dst = [0; 8];
        let r = PixelRect {
            x: 1,
            y: 0,
            width: 1,
            height: 1,
        };
        copy_bgra(&mut dst, 2, &src, 2, r, 1, 0);
        assert_eq!(dst, [0, 0, 0, 0, 7, 6, 5, 8]);
    }

    #[test]
    fn dirty_rects_are_clipped_to_the_picture() {
        let r = Rect {
            x: -2,
            y: 3,
            width: 10,
            height: 10,
        };
        assert_eq!(
            pixel_rect(&r, 4, 5),
            Some(PixelRect {
                x: 0,
                y: 3,
                width: 4,
                height: 2
            })
        );
        let off = Rect {
            x: 9,
            y: 0,
            width: 1,
            height: 1,
        };
        assert_eq!(pixel_rect(&off, 4, 5), None);
    }

    #[test]
    fn scripts_set_before_the_first_page_hold_it_until_the_renderer_has_them() {
        let script = Script {
            name: "mark".into(),
            source: "window.marked = 'yes'".into(),
            injection_point: DOCUMENT_CREATION,
            world: 0,
            sub_frames: false,
        };
        let method = |m: &[u8]| serde_json::from_slice::<Json>(m).unwrap()["method"].clone();
        let (mut dev, mut boot, mut out) = (Dev::default(), Boot::default(), Vec::new());
        // The browser is made with none; the blank page loads.
        install_before_first_page(&mut dev, &mut boot, &[], &mut out);
        boot.loaded = true;
        // The view is given its script after its browser is made.
        install_before_first_page(&mut dev, &mut boot, std::slice::from_ref(&script), &mut out);
        assert_eq!(
            out.iter().map(|m| method(m)).collect::<Vec<_>>(),
            [
                "Runtime.evaluate",
                "Page.addScriptToEvaluateOnNewDocument",
                "Runtime.evaluate"
            ]
        );
        assert_eq!(dev.adding, 1);
        // The first answer is not enough: the script is told after it.
        boot.untold -= 1;
        assert!(!boot.done());
        boot.untold -= 1;
        assert!(boot.done());
        // Once the first page goes, scripts wait for no page.
        out.clear();
        install_before_first_page(&mut dev, &mut boot, &[script], &mut out);
        assert_eq!(boot.untold, 0);
        assert!(out.iter().all(|m| method(m) != "Runtime.evaluate"));
    }

    /// A view with no browser, and what it told its browser.
    fn shared_of(engine: &Engine) -> Shared {
        let geometry = Geometry {
            width: 200.0,
            height: 100.0,
            scale: 1.0,
        };
        let sink = Sink::new(engine, ObjectId::default());
        Shared::new(Keep::Always, sink, geometry, 1.0)
    }

    /// The blank page's renderer is swapped as it loads: Chromium refuses
    /// the question the first one was asked, while the script told before
    /// it is on its way to the second (#1835).
    #[test]
    fn a_first_page_waits_on_when_the_renderer_it_asked_is_gone() {
        let engine = Engine::new();
        let shared = shared_of(&engine);
        let refused = json!({ "code": -32000, "message": "navigated" });
        let mut out = Vec::new();
        install_before_first_page(
            &mut Shared::lock(&shared.dev),
            &mut Shared::lock(&shared.boot),
            &[],
            &mut out,
        );
        shared.boot_step(|b| b.loaded = true);
        let first = Shared::lock(&shared.dev).next_id;
        let told = dev_result(&shared, first, false, refused.clone());
        assert!(!told, "nothing is known of the renderer");
        assert_eq!(
            shared.sink.notes(),
            [
                "WebEngineView: Chromium did not say whether its blank first page has what \
                 every page gets (navigated): it is asked again"
            ]
        );
        let again = Shared::lock(&shared.dev).next_id;
        assert_ne!(first, again, "it is asked again");
        let told = dev_result(&shared, again, true, json!({ "result": { "value": 0 } }));
        assert!(told);
        assert!(
            shared.booting(),
            "no page loads while Chromium tells of the answer"
        );
        shared.boot_step(|b| b.untold -= 1);
        assert!(!shared.booting());
    }

    #[test]
    fn a_first_page_goes_when_no_renderer_ever_says() {
        let engine = Engine::new();
        let shared = shared_of(&engine);
        install_before_first_page(
            &mut Shared::lock(&shared.dev),
            &mut Shared::lock(&shared.boot),
            &[],
            &mut Vec::new(),
        );
        shared.boot_step(|b| b.loaded = true);
        for refused in 0..=BOOT_ASKED_AGAIN {
            let asked = Shared::lock(&shared.dev).next_id;
            let told = dev_result(&shared, asked, false, Json::Null);
            assert_eq!(told, refused == BOOT_ASKED_AGAIN);
        }
        let notes = shared.sink.notes();
        assert_eq!(notes.len(), BOOT_ASKED_AGAIN + 1);
        assert!(
            notes[BOOT_ASKED_AGAIN].contains("goes without waiting longer"),
            "{notes:?}"
        );
    }

    /// Text a script gives replaces the page, so it is Chromium's to run;
    /// before there is a page, it waits for the blank one.
    #[test]
    fn a_script_given_before_the_first_page_waits_and_is_no_load() {
        let engine = Engine::new();
        let shared = shared_of(&engine);
        shared.begins_with("javascript:void 0");
        {
            let boot = Shared::lock(&shared.boot);
            assert_eq!(boot.scripts, ["javascript:void 0"]);
            assert_eq!(boot.url, None);
        }
        assert!(!Shared::lock(&shared.loads).under_way());
        // The page the view was going to is still gone to.
        shared.begins_with("https://a.example/");
        let boot = Shared::lock(&shared.boot);
        assert_eq!(boot.scripts.len(), 1);
        assert_eq!(boot.url.as_deref(), Some("https://a.example/"));
    }

    /// The last answer is counted in a task, and the view may close or show
    /// another browser before that runs.
    #[test]
    fn a_first_page_held_as_its_browser_closes_never_goes() {
        let engine = Engine::new();
        let shared = Arc::new(shared_of(&engine));
        shared.begins_with("javascript:void 0");
        shared.begins_with("https://a.example/");
        Shared::lock(&shared.boot).untold = 1;
        shared.boot_step(|b| b.loaded = true);
        assert!(shared.booting());
        let page = CefPage {
            shared: Arc::clone(&shared),
        };
        page.close();
        shared.boot_step(|b| b.untold -= 1);
        let boot = Shared::lock(&shared.boot);
        assert_eq!(boot.scripts, ["javascript:void 0"]);
        assert_eq!(boot.url.as_deref(), Some("https://a.example/"));
    }

    #[test]
    fn a_script_that_could_not_run_and_a_page_not_told_are_logged() {
        let engine = Engine::new();
        let shared = shared_of(&engine);
        let gone = json!({ "code": -32000, "message": "no frame" });
        let (world, told, kept) = {
            let mut dev = Shared::lock(&shared.dev);
            dev.waiting
                .insert(3, vec![(1, "a".into()), (2, "b".into())]);
            let mut ask = |pending| {
                dev.call("Runtime.evaluate", json!({}), pending);
                dev.next_id
            };
            (
                ask(Pending::Isolated(3)),
                ask(Pending::Answered),
                ask(Pending::Answered),
            )
        };
        dev_result(&shared, kept, true, json!({}));
        assert_eq!(shared.sink.notes(), Vec::<String>::new());
        dev_result(&shared, world, false, gone.clone());
        dev_result(&shared, told, false, gone);
        assert_eq!(
            shared.sink.notes(),
            [
                "WebEngineView: Chromium made no world 3 in the page (no frame): 2 scripts for \
                 it did not run, and answer undefined",
                "WebEngineView: a page did not hear whether it may do what it asked for (no \
                 frame)",
            ]
        );
    }

    #[test]
    fn only_the_views_first_page_is_its_first_page() {
        let mut boot = Boot {
            behind: true,
            ..Boot::default()
        };
        assert!(!boot.first_page_began("about:blank"));
        assert!(boot.first_page_began("file:///page.html"));
        // A redirect before the blank page is forgotten.
        assert!(!boot.first_page_began("file:///second.html"));
        // A popup has no blank page behind it.
        let mut adopted = Boot::default();
        assert!(!adopted.first_page_began("file:///page.html"));
    }

    #[test]
    fn scripts_wait_for_the_moment_they_ask_for() {
        let mut s = Script {
            name: String::new(),
            source: "x()".into(),
            injection_point: DOCUMENT_CREATION,
            world: 0,
            sub_frames: true,
        };
        assert_eq!(script_source(&s), "x()");
        s.injection_point = DOCUMENT_READY;
        assert!(script_source(&s).contains("DOMContentLoaded"));
        s.injection_point = DEFERRED;
        assert!(script_source(&s).contains("'load'"));
        s.sub_frames = false;
        assert!(script_source(&s).starts_with("if (window === window.top)"));
    }

    /// What `finish` waits for the browser from: when the view last told
    /// it something.
    fn busy_since(platform: &Platform) -> Option<Instant> {
        platform.promises().iter().find(|p| p.busy).map(|p| p.since)
    }

    /// A browser made see-through is drawn on any colour, one made opaque
    /// on any opaque one, and says once that it cannot be see-through.
    #[test]
    fn a_browser_made_opaque_stays_opaque() {
        let engine = Engine::new();
        let geometry = Geometry {
            width: 200.0,
            height: 100.0,
            scale: 1.0,
        };
        let sink = Sink::new(&engine, ObjectId::default());
        let shared = Arc::new(Shared::new(Keep::Always, sink, geometry, 1.0));
        ENGINES.with(|engines| {
            engines
                .borrow_mut()
                .push((Arc::downgrade(&shared), engine.downgrade()));
        });
        let said = || {
            let log = engine.log_snapshot();
            let opaque = log.iter().filter(|l| l.message.contains("see-through"));
            opaque.count()
        };
        let (red, clear) = ([255, 0, 0, 255], [0, 0, 0, 0]);
        assert!(shared.draw(red).is_some());
        assert!(shared.draw(clear).is_some());
        assert_eq!(said(), 0);
        *Shared::lock(&shared.made_on) = [255; 4];
        assert!(shared.draw(red).is_some());
        assert!(shared.draw(clear).is_none());
        assert!(shared.draw([255, 0, 0, 128]).is_none());
        assert_eq!(said(), 1);

        // What a front end drew the page on goes with it.
        let left = BTreeSet::from([DRAW_ON.to_owned()]);
        assert_eq!(shared.undo(&left).len(), 1, "the browser's own again");
        *Shared::lock(&shared.background) = red;
        assert_eq!(shared.undo(&left).len(), 2, "and the view's over it");
    }

    /// A new page of the main frame is asked for the script's answer; the
    /// log says so of one that has none, and nothing of one that has it.
    #[test]
    fn a_page_that_began_without_the_asking_script_is_logged() {
        let engine = Engine::new();
        let geometry = Geometry {
            width: 200.0,
            height: 100.0,
            scale: 1.0,
        };
        let sink = Sink::new(&engine, ObjectId::default());
        let shared = Shared::new(Keep::Always, sink, geometry, 1.0);
        Shared::lock(&shared.dev).main_frame = Some("F1".to_owned());
        let created = |id: i64| {
            json!({ "context": {
                "id": id,
                "origin": "http://a.example",
                "name": "",
                "auxData": { "frameId": "F1", "isDefault": true },
            } })
        };
        dev_event(&shared, "Runtime.executionContextCreated", &created(3));
        let with = Shared::lock(&shared.dev).next_id;
        dev_event(&shared, "Runtime.executionContextCreated", &created(4));
        let without = Shared::lock(&shared.dev).next_id;
        assert_ne!(with, without, "each page is asked");
        dev_result(
            &shared,
            with,
            true,
            json!({ "result": { "type": "string", "value": "function" } }),
        );
        assert_eq!(shared.sink.notes(), Vec::<String>::new());
        dev_result(
            &shared,
            without,
            true,
            json!({ "result": { "type": "string", "value": "undefined" } }),
        );
        assert_eq!(
            shared.sink.notes(),
            [without_asking_script("http://a.example", Began::default())]
        );
    }

    /// A page that began without the asking script says how the view
    /// stood then: whether what every page gets was still on its way to
    /// the renderer, the view's own scripts too, and whether the blank
    /// page was done (#542).
    #[test]
    fn a_page_without_the_asking_script_says_how_the_view_stood_as_it_began() {
        let engine = Engine::new();
        let geometry = Geometry {
            width: 200.0,
            height: 100.0,
            scale: 1.0,
        };
        let sink = Sink::new(&engine, ObjectId::default());
        let shared = Shared::new(Keep::Always, sink, geometry, 1.0);
        {
            let mut dev = Shared::lock(&shared.dev);
            dev.main_frame = Some("F1".to_owned());
            dev.made = Some(Instant::now());
            dev.adding = 2;
            dev.call(
                "Page.addScriptToEvaluateOnNewDocument",
                json!({}),
                Pending::Setup("the script that asks the view first"),
            );
        }
        Shared::lock(&shared.boot).untold = 1;
        let created = json!({ "context": {
            "id": 3,
            "origin": "http://a.example",
            "name": "",
            "auxData": { "frameId": "F1", "isDefault": true },
        } });
        dev_event(&shared, "Runtime.executionContextCreated", &created);
        let asked = Shared::lock(&shared.dev).next_id;
        dev_result(
            &shared,
            asked,
            true,
            json!({ "result": { "type": "string", "value": "undefined" } }),
        );
        let notes = shared.sink.notes();
        let [note] = notes.as_slice() else {
            panic!("one note, not {notes:?}");
        };
        assert!(
            note.contains(
                "as it began, 1 of the calls that give every page the script were unanswered, \
                 as were 2 of the view's own scripts; its blank first page was not done, "
            ) && note.contains(" ms after its browser was made)"),
            "{note}"
        );
    }

    #[test]
    fn how_a_view_stood_reads_whole() {
        let began = Began {
            setup: 0,
            adding: 0,
            booted: true,
            since: Some(Duration::from_millis(812)),
        };
        assert_eq!(
            began.to_string(),
            "0 of the calls that give every page the script were unanswered, as were 0 of the \
             view's own scripts; its blank first page was done, 812 ms after its browser was made"
        );
        assert_eq!(
            Began::default().to_string(),
            "0 of the calls that give every page the script were unanswered, as were 0 of the \
             view's own scripts; its blank first page was not done"
        );
    }

    #[test]
    fn what_every_page_gets_refused_is_logged_and_what_is_done_is_not() {
        let engine = Engine::new();
        let geometry = Geometry {
            width: 200.0,
            height: 100.0,
            scale: 1.0,
        };
        let sink = Sink::new(&engine, ObjectId::default());
        let shared = Shared::new(Keep::Always, sink, geometry, 1.0);
        let (binding, script) = {
            let mut dev = Shared::lock(&shared.dev);
            let _ = dev.call("Runtime.addBinding", json!({}), Pending::Setup(ASKING));
            let binding = dev.next_id;
            let _ = dev.call(
                "Page.addScriptToEvaluateOnNewDocument",
                json!({}),
                Pending::Setup("the script"),
            );
            (binding, dev.next_id)
        };
        dev_result(&shared, script, true, json!({ "identifier": "1" }));
        assert_eq!(shared.sink.notes(), Vec::<String>::new());
        dev_result(
            &shared,
            binding,
            false,
            json!({ "code": -32000, "message": "no target" }),
        );
        assert_eq!(
            shared.sink.notes(),
            [format!(
                "WebEngineView: Chromium refused {ASKING} (no target), and the view is not asked: \
                 Chromium answers every page's question itself"
            )]
        );
    }

    #[test]
    fn a_page_question_passed_on_does_not_extend_finish_and_the_view_telling_does() {
        let engine = Engine::new();
        pump_into(&engine);
        let platform = Platform::of(&engine);
        let geometry = Geometry {
            width: 200.0,
            height: 100.0,
            scale: 1.0,
        };
        let sink = Sink::new(&engine, ObjectId::default());
        let page = CefPage {
            shared: Arc::new(Shared::new(Keep::Always, sink, geometry, 1.0)),
        };
        // The view tells the browser something: its work is waited on.
        page.send_dev(Vec::new());
        let told = busy_since(&platform).expect("the view's word promises busy work");
        // Later, so that a renewal would show.
        std::thread::sleep(Duration::from_millis(20));
        let later = told + Duration::from_millis(20);
        // A page that keeps asking: what Chromium is told of it, on the
        // browser's own account, keeps no step waiting longer.
        pass_to_chromium(&page.shared, 1, 7, Pending::Ignore);
        pass_to_chromium(&page.shared, 1, 8, Pending::Ignore);
        assert_eq!(busy_since(&platform), Some(told));
        // The view telling it more is waited on afresh.
        page.send_dev(Vec::new());
        assert!(busy_since(&platform).is_some_and(|since| since >= later));
    }

    /// What `finish` waits for the browser's latest promised work from.
    fn newest_busy_since(platform: &Platform) -> Option<Instant> {
        platform
            .promises()
            .iter()
            .rev()
            .find(|p| p.busy)
            .map(|p| p.since)
    }

    #[test]
    fn the_browsers_own_work_after_it_settled_is_waited_on_from_when_it_was_told() {
        let engine = Engine::new();
        pump_into(&engine);
        let platform = Platform::of(&engine);
        let held = || AWAKE.with(|a| a.borrow().1.is_some());
        // The view tells the browser something, and the browser settles.
        told_work();
        let told = newest_busy_since(&platform).expect("the view's word promises busy work");
        release_awake();
        assert!(!held());
        std::thread::sleep(Duration::from_millis(20));
        let later = told + Duration::from_millis(20);
        // The browser asks for work of its own, as an idle DevTools front
        // end does a few times a second: promised again, but waited on
        // from when it was told, not afresh.
        want_work(0, false);
        assert!(held());
        assert_eq!(newest_busy_since(&platform), Some(told));
        release_awake();
        want_work(0, false);
        assert_eq!(newest_busy_since(&platform), Some(told));
        // The view telling it more is waited on afresh.
        told_work();
        assert!(newest_busy_since(&platform).is_some_and(|since| since >= later));
    }
}
