//! The seam between a view and what shows its pages.
//!
//! A [`Browser`] lives on the Engine thread and is told what the view
//! wants (a URL, a size, a key). What it has to say comes back as
//! [`Event`]s through a [`Sink`], from whatever thread it is on: they wait
//! in the sink and one job on the Engine thread applies all that came
//! since the last, so a busy page costs one wake per frame and an idle
//! one none.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use ljos_engine::{Engine, ObjectId};
use ljos_platform::{Platform, Post};
use ljos_render::ImageHandle;

use crate::types::{ProfileSpec, Script};

/// How a load ended or that it started, as `WebEngineLoadingInfo` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    Started = 0,
    Stopped = 1,
    Succeeded = 2,
    Failed = 3,
}

/// What a backend has to say about its page.
#[derive(Debug)]
pub enum Event {
    /// A load of the main frame began.
    LoadStarted {
        url: String,
    },
    /// A load of the main frame ended.
    LoadEnded {
        url: String,
        status: LoadStatus,
        code: i32,
        error: String,
        domain: i32,
        /// Where the view is back at, when it said it was at a page that
        /// did not come.
        at: Option<String>,
    },
    /// The view kept its main frame from going to `url`, and no load had
    /// begun; the page is at `at`, when there is one.
    Rejected {
        url: String,
        at: Option<String>,
    },
    /// Where the page is now.
    Url(String),
    Title(String),
    /// From 0 to 1.
    Progress(f64),
    /// The history around the page.
    Navigation {
        back: bool,
        forward: bool,
    },
    /// The page as it looks now.
    Frame(ImageHandle),
    /// What a script wrote to the console: 0 info, 1 warning, 2 error.
    Console {
        level: i32,
        message: String,
        line: i32,
        source: String,
    },
    /// What a script run with [`Browser::run_script`] gave back; `None`
    /// when it threw or gave nothing a script can be handed.
    ScriptResult {
        id: u64,
        value: Option<serde_json::Value>,
    },
    /// The page asks for a new window. (This and the questions below are
    /// only CEF's: the system WebView opens windows in the same view and
    /// refuses what pages ask.)
    #[cfg_attr(not(web_cef), allow(dead_code))]
    NewWindow {
        url: String,
        destination: i32,
        geometry: (f64, f64, f64, f64),
        user_initiated: bool,
    },
    /// The page asks to be closed (`window.close()`).
    CloseRequested,
    /// The process that drew the page went away.
    Crashed {
        status: i32,
        code: i32,
    },
    /// The page asks to be allowed something, a `WebEnginePermission.
    /// PermissionType`; it waits for [`Browser::answer`] with `id`.
    #[cfg_attr(not(web_cef), allow(dead_code))]
    Permission {
        id: u64,
        origin: String,
        kind: i32,
    },
    /// The question `id` is no longer asked (the page went).
    #[cfg_attr(not(web_cef), allow(dead_code))]
    PermissionGone {
        id: u64,
    },
    /// The page asks to be shown a screen or a window, and its sound when
    /// `audio`; it waits for [`Browser::answer`] with `id`.
    #[cfg_attr(not(web_cef), allow(dead_code))]
    DesktopMedia {
        id: u64,
        audio: bool,
    },
    /// What the page the view shows posted to it (`ljosHost.postMessage`),
    /// as JSON.
    Message(String),
    /// What the engine's log is to say of how the backend served the
    /// page, as why a page's question went on without the view asked.
    Note(String),
}

/// How many messages from a page wait for the Engine thread at most: a
/// page posting in a loop faster than the view takes them loses the rest,
/// and the log says so once, rather than the queue growing without end.
pub const MESSAGES_WAITING: usize = 4096;

/// How many bytes of JSON one message from a page may be: the page writes
/// it, so a larger one is dropped where it arrives, as a message past
/// [`MESSAGES_WAITING`] is, and the log says so.
pub const MESSAGE_BYTES_MAX: usize = 16 << 20;

/// How many bytes of JSON from a page wait for the Engine thread at most,
/// so that [`MESSAGES_WAITING`] messages of up to [`MESSAGE_BYTES_MAX`]
/// each do not add up to gigabytes.
pub const MESSAGE_BYTES_WAITING: usize = 64 << 20;

/// Where a page is about to go, as the view is asked about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Navigation {
    pub url: String,
    /// A `WebEngineNavigationRequest.NavigationType`.
    pub kind: i32,
    pub main_frame: bool,
    pub form_data: bool,
}

/// A press, a move or a release of the pointer, in the view's own
/// logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouse {
    pub x: f64,
    pub y: f64,
    /// 0 left, 1 middle, 2 right.
    pub button: u8,
    pub kind: MouseKind,
    pub clicks: i32,
    pub modifiers: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    Press,
    Release,
    Move,
    Leave,
}

/// A key as the page is given it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub press: bool,
    /// A Windows virtual key code, which is what Chromium reads first.
    pub windows_code: i32,
    /// The platform's code of the physical key.
    pub native_code: i32,
    pub modifiers: u32,
    /// What the key types; empty for one that types nothing.
    pub text: String,
}

/// Modifier bits, as Chromium's event flags have them.
pub mod modifier {
    pub const SHIFT: u32 = 1 << 1;
    pub const CONTROL: u32 = 1 << 2;
    pub const ALT: u32 = 1 << 3;
    pub const LEFT_BUTTON: u32 = 1 << 4;
    pub const MIDDLE_BUTTON: u32 = 1 << 5;
    pub const RIGHT_BUTTON: u32 = 1 << 6;
    pub const COMMAND: u32 = 1 << 7;
}

/// What makes a browser.
#[derive(Clone, Debug)]
pub struct Start {
    pub url: String,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub zoom: f64,
    pub background: [u8; 4],
    pub profile: ProfileSpec,
    pub scripts: Vec<Script>,
    pub javascript: bool,
    /// Not honoured by the system WebView, which has no way to mute a page.
    #[cfg_attr(not(web_cef), allow(dead_code))]
    pub muted: bool,
    /// Whether the view cannot be seen as the browser is made, so a page
    /// nobody sees never starts drawing.
    pub hidden: bool,
    /// Whether the web engine shows a page of its own about a load that
    /// failed (`settings.errorPageEnabled`). The system WebView always
    /// does.
    #[cfg_attr(not(web_cef), allow(dead_code))]
    pub error_pages: bool,
}

/// What shows the pages of one view.
pub trait Browser {
    /// Goes to `url`, or runs it in the page shown when it is a script
    /// (`javascript:`): that is no load.
    fn navigate(&self, url: &str);
    /// Whether going to `url` only moves within the page the view shows:
    /// nobody is asked about that, and it is no load.
    fn within(&self, _url: &str) -> bool {
        false
    }
    /// The view was given `url` and rejected it. `true` when the browser
    /// says what became of that; the view does otherwise.
    fn turned_down(&self, _url: &str) -> bool {
        false
    }
    /// `settings.errorPageEnabled` changed, see [`Start::error_pages`].
    fn set_error_pages(&self, _on: bool) {}
    /// What the profile calls itself to the page shown and the ones after
    /// it, and the languages it asks for them in; told again unchanged, it
    /// is no news.
    fn set_agent(&self, _user_agent: &str, _accept_language: &str) {}
    /// `settings.javascriptEnabled` changed.
    fn set_javascript(&self, _on: bool) {}
    /// What a page with no background of its own is drawn on, as the
    /// red, green, blue and alpha of [`Start::background`].
    fn set_background(&self, _color: [u8; 4]) {}
    fn go_back(&self);
    fn go_forward(&self);
    fn reload(&self);
    fn stop(&self);
    /// The view's size in logical pixels, and how many device pixels make
    /// one.
    fn resize(&self, width: f64, height: f64, scale: f64);
    fn set_zoom(&self, factor: f64);
    /// Whether the view can be seen: a hidden page draws nothing.
    fn set_hidden(&self, hidden: bool);
    fn set_focus(&self, focus: bool);
    fn set_muted(&self, muted: bool);
    /// Runs `source` in the main frame in `world`; the result comes back
    /// as [`Event::ScriptResult`] with `id`, unless `id` is 0.
    fn run_script(&self, id: u64, source: &str, world: i32);
    /// The scripts every page gets from its next load on.
    fn set_scripts(&self, scripts: &[Script]);
    /// Hands `json`, a value written as JSON, to the page the view shows
    /// now, as a `message` event on its `ljosHost`.
    fn post_message(&self, json: &str);
    fn mouse(&self, event: Mouse);
    /// A turn of the wheel in pixels, at a point of the view.
    fn wheel(&self, x: f64, y: f64, dx: f64, dy: f64, modifiers: u32);
    fn key(&self, event: &Key);
    /// What an input method composes, with the cursor in it.
    fn compose(&self, text: &str, cursor: usize);
    /// What an input method commits.
    fn commit(&self, text: &str);
    /// The user pastes `text` into the page's focused field with the key
    /// `paste` (its press; its release comes as any key's): what the
    /// application's clipboard holds, which Chromium drawing off screen
    /// cannot read itself.
    fn paste(&self, text: &str, paste: &Key);
    /// Answers the question `id` a page asked ([`Event::Permission`],
    /// [`Event::DesktopMedia`]): allowed or not.
    fn answer(&self, id: u64, allow: bool);
    /// Forgets what the profile keeps of the answer to `origin` asking
    /// for `kind`, so it is asked again.
    fn forget_permission(&self, origin: &str, kind: i32);
    /// The page is drawn again as it is, even with nothing on it changed:
    /// a load that ended has its picture.
    fn redraw(&self);
    /// The address of the page's DevTools front end, for another view to
    /// load: it inspects this page; `None` when it cannot.
    fn dev_tools_url(&self) -> Option<String>;
    /// The page's DevTools front end no longer reaches it.
    fn close_dev_tools(&self);
    /// The browser goes: no event comes from it after this.
    fn close(&self);
}

/// Where a backend's events for one view go, from any thread.
#[derive(Clone)]
pub struct Sink {
    view: ObjectId,
    post: Post,
    queue: Arc<Mutex<Queue>>,
}

/// The events not handed over yet, and what of them a page posted.
#[derive(Default)]
struct Queue {
    events: VecDeque<Event>,
    /// The [`Event::Message`]s in `events`, and their bytes of JSON.
    messages: usize,
    bytes: usize,
    /// A message was dropped since the view last took the queue: the log
    /// has said so, and is not to say it again for every one.
    dropping: bool,
    /// The view is being handed some of `events`, and what comes meanwhile
    /// waits for its turn.
    delivering: bool,
    /// The browser went: nothing more of it reaches the view, which may
    /// show another by now.
    closed: bool,
}

impl std::fmt::Debug for Sink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sink").field("view", &self.view).finish()
    }
}

impl Sink {
    /// The view the events are for.
    #[cfg_attr(not(web_cef), allow(dead_code))]
    pub fn view(&self) -> ObjectId {
        self.view
    }

    pub(crate) fn new(engine: &Engine, view: ObjectId) -> Sink {
        Sink {
            view,
            post: Platform::of(engine).poster(),
            queue: Arc::default(),
        }
    }

    /// What the log is to say of the events not handed over yet.
    #[cfg(test)]
    pub(crate) fn notes(&self) -> Vec<String> {
        let queue = self.lock();
        queue
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Note(note) => Some(note.clone()),
                _ => None,
            })
            .collect()
    }

    /// The messages from the page not handed over yet.
    #[cfg(test)]
    fn messages(&self) -> usize {
        let queue = self.lock();
        queue
            .events
            .iter()
            .filter(|e| matches!(e, Event::Message(_)))
            .count()
    }

    /// The browser goes: the view hears nothing of it from now on, not
    /// even what waits to be handed over.
    #[cfg_attr(not(any(web_cef, web_system)), allow(dead_code))]
    pub fn close(&self) {
        let mut queue = self.lock();
        queue.closed = true;
        queue.events.clear();
        queue.messages = 0;
        queue.bytes = 0;
    }

    /// Hands `event` to the view; the first of a batch wakes the Engine
    /// thread, the rest wait with it.
    pub fn send(&self, event: Event) {
        let mut queue = self.lock();
        if queue.closed {
            return;
        }
        let first = queue.events.is_empty();
        // A newer picture of the page makes an older one not shown yet
        // worth nothing.
        if let Event::Frame(_) = event {
            queue.events.retain(|e| !matches!(e, Event::Frame(_)));
        }
        if let Event::Message(json) = &event {
            let bytes = queue.bytes.saturating_add(json.len());
            if json.len() > MESSAGE_BYTES_MAX
                || queue.messages >= MESSAGES_WAITING
                || bytes > MESSAGE_BYTES_WAITING
            {
                if !queue.dropping {
                    queue.dropping = true;
                    queue.events.push_back(Event::Note(format!(
                        "a page posted a message larger than {MESSAGE_BYTES_MAX} bytes, or more \
                         than its view took in time ({MESSAGES_WAITING} messages or \
                         {MESSAGE_BYTES_WAITING} bytes wait at most): such messages are dropped \
                         until the view takes the queue"
                    )));
                }
                // A note pushed into an empty queue still has to wake the
                // view.
                drop(queue);
                if first {
                    self.wake();
                }
                return;
            }
            queue.messages += 1;
            queue.bytes = bytes;
        }
        queue.events.push_back(event);
        drop(queue);
        if first {
            self.wake();
        }
    }

    /// Hands the view what waits for it now, on the Engine thread. What it
    /// does about a page has to happen before the web engine goes on: a
    /// load it stops as it hears of it can be over by the next turn of the
    /// event loop.
    pub(crate) fn deliver(&self, e: &Engine) {
        let waiting = {
            let mut queue = self.lock();
            // The view is hearing something already, and this is what came
            // of that.
            if queue.delivering {
                return;
            }
            queue.delivering = true;
            queue.dropping = false;
            queue.events.len()
        };
        // Not what comes meanwhile, or a page and a view answering each
        // other would never let the event loop go on.
        for _ in 0..waiting {
            // Out of the lock: what the view does about it may send more.
            let next = self.lock().take();
            let Some(event) = next else { break };
            crate::view::apply(e, self.view, event);
        }
        let more = {
            let mut queue = self.lock();
            queue.delivering = false;
            !queue.events.is_empty()
        };
        if more {
            self.wake();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks the Engine thread to take the queue, once for a batch.
    fn wake(&self) {
        let sink = self.clone();
        self.post.send(move |e| sink.deliver(e));
    }
}

impl Queue {
    /// The event that came first.
    fn take(&mut self) -> Option<Event> {
        let event = self.events.pop_front();
        if let Some(Event::Message(json)) = &event {
            self.messages -= 1;
            self.bytes -= json.len();
        }
        event
    }
}

/// How long a view waits for the storage of a profile made a moment ago,
/// unless [`set_profile_wait`] says otherwise.
pub const PROFILE_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// What [`set_profile_wait`] set, in milliseconds; `u64::MAX` for
/// [`PROFILE_WAIT`].
static PROFILE_WAIT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

/// How long a view waits for the storage of a profile made a moment ago
/// before its page fails; `None` is [`PROFILE_WAIT`]. CEF readies storage
/// with work it does not announce, and never readies storage it cannot
/// set up. A view that stopped waiting makes its browser again for its
/// next page. One that waits no time stops at once: its first page fails
/// unless the profile was ready.
pub fn set_profile_wait(wait: Option<std::time::Duration>) {
    let ms = wait.map_or(u64::MAX, |w| {
        u64::try_from(w.as_millis()).unwrap_or(u64::MAX - 1)
    });
    PROFILE_WAIT_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
}

/// How long a view waits for a new profile's storage now.
#[cfg(web_cef)]
pub(crate) fn profile_wait() -> std::time::Duration {
    match PROFILE_WAIT_MS.load(std::sync::atomic::Ordering::Relaxed) {
        u64::MAX => PROFILE_WAIT,
        ms => std::time::Duration::from_millis(ms),
    }
}

/// Whether profiles made from now on are held unready (see
/// [`hold_new_profiles`]).
static HOLD_PROFILES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// For tests: a profile kept on disk made while this is on stays unready
/// after the web engine has readied its storage, until [`let_profile_go`] lets it
/// go. CEF readies storage with work it does not announce, at no moment a
/// test can name; held, a view of the profile waits for as long as the
/// test says, and is shown when the test says. A held profile is no work
/// of the web engine's from when it is made, readied yet or not: a view
/// waiting for it keeps nothing awake, and its wait does not run out until
/// the profile is let go. A wait of no time still fails the page at once.
/// Turning it off holds no later profile and lets none go.
pub fn hold_new_profiles(hold: bool) {
    HOLD_PROFILES.store(hold, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a profile kept on disk made now is held (see
/// [`hold_new_profiles`]).
pub fn holding_profiles() -> bool {
    HOLD_PROFILES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the web engine has readied the storage of the profile kept on
/// disk named `storage_name`, held or not. Without a web engine it never has.
pub fn profile_readied(storage_name: &str) -> bool {
    #[cfg(web_cef)]
    {
        crate::cef::profile_readied(storage_name)
    }
    #[cfg(not(web_cef))]
    {
        let _ = storage_name;
        false
    }
}

/// Lets go the profile kept on disk named `storage_name` if it is held and the web
/// engine has readied it: it is ready now, and the views waiting for it
/// are made. `false` when nothing was let go. Called on the Engine
/// thread, which makes the views' browsers.
pub fn let_profile_go(storage_name: &str) -> bool {
    #[cfg(web_cef)]
    {
        crate::cef::let_profile_go(storage_name)
    }
    #[cfg(not(web_cef))]
    {
        let _ = storage_name;
        false
    }
}

/// Why a view cannot show pages; `None` when it can.
pub fn unavailable() -> Option<String> {
    #[cfg(web_cef)]
    {
        crate::cef::unavailable()
    }
    #[cfg(web_system)]
    {
        crate::system::android::unavailable()
    }
    #[cfg(not(any(web_cef, web_system)))]
    {
        Some("this build has no web engine (build with the `webengine` feature)".to_owned())
    }
}

/// Closes every page and shuts the web engine down, on the thread that
/// showed pages; a no-op on any other thread, or when none was shown.
/// Returns whether it shut a web engine down.
pub fn shutdown() -> bool {
    #[cfg(web_cef)]
    {
        crate::cef::shutdown()
    }
    #[cfg(not(web_cef))]
    {
        false
    }
}

/// A browser for `view`, or why there is none.
pub(crate) fn start(
    engine: &Engine,
    view: ObjectId,
    start: Start,
) -> Result<std::rc::Rc<dyn Browser>, String> {
    let sink = Sink::new(engine, view);
    #[cfg(web_cef)]
    {
        crate::cef::start(engine, sink, start)
    }
    #[cfg(web_system)]
    {
        let _ = engine;
        crate::system::android::start(sink, start)
    }
    #[cfg(not(any(web_cef, web_system)))]
    {
        let _ = (sink, start);
        Err(unavailable().unwrap_or_default())
    }
}

/// Empties the HTTP cache of the profile `spec` describes.
pub(crate) fn clear_http_cache(engine: &Engine, spec: ProfileSpec) {
    #[cfg(web_cef)]
    crate::cef::clear_http_cache(engine, &spec);
    // Every view of an app shares the system's one cache.
    #[cfg(web_system)]
    {
        let _ = (engine, spec);
        crate::system::android::clear_http_cache();
    }
    #[cfg(not(any(web_cef, web_system)))]
    let _ = (engine, spec);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sink(engine: &Engine) -> Sink {
        Sink::new(engine, ObjectId::default())
    }

    #[test]
    fn a_page_s_messages_up_to_the_bound_all_wait_and_nothing_is_said() {
        let engine = Engine::new();
        let sink = sink(&engine);
        for i in 0..MESSAGES_WAITING {
            sink.send(Event::Message(i.to_string()));
        }
        assert_eq!(sink.messages(), MESSAGES_WAITING);
        assert_eq!(sink.notes(), Vec::<String>::new());
    }

    #[test]
    fn a_browser_that_went_says_nothing_more_not_even_what_waited() {
        let engine = Engine::new();
        let sink = sink(&engine);
        sink.send(Event::Message("before".to_owned()));
        sink.close();
        assert_eq!(sink.messages(), 0);
        sink.send(Event::Message("after".to_owned()));
        assert_eq!(sink.messages(), 0);
        assert!(sink.lock().events.is_empty());
    }

    #[test]
    fn a_message_past_the_bound_is_dropped_and_said_once() {
        let engine = Engine::new();
        let sink = sink(&engine);
        for i in 0..MESSAGES_WAITING + 3 {
            sink.send(Event::Message(i.to_string()));
        }
        assert_eq!(sink.messages(), MESSAGES_WAITING);
        let notes = sink.notes();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("dropped"), "{notes:?}");
    }

    #[test]
    fn a_message_larger_than_the_cap_is_dropped_and_said_once() {
        let engine = Engine::new();
        let sink = sink(&engine);
        let big = "x".repeat(MESSAGE_BYTES_MAX + 1);
        sink.send(Event::Message(big.clone()));
        sink.send(Event::Message(big));
        sink.send(Event::Message("x".repeat(MESSAGE_BYTES_MAX)));
        assert_eq!(sink.messages(), 1, "one at the cap is taken");
        let notes = sink.notes();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("larger than"), "{notes:?}");
    }

    #[test]
    fn messages_are_bounded_by_the_bytes_waiting_too() {
        let engine = Engine::new();
        let sink = sink(&engine);
        let quarter = "x".repeat(MESSAGE_BYTES_WAITING / 4);
        for _ in 0..4 {
            sink.send(Event::Message(quarter.clone()));
        }
        assert_eq!(sink.notes(), Vec::<String>::new());
        sink.send(Event::Message("1".to_owned()));
        assert_eq!(sink.messages(), 4);
        assert_eq!(sink.notes().len(), 1);
    }

    #[test]
    fn a_queue_the_view_took_has_room_again() {
        let engine = Engine::new();
        let sink = sink(&engine);
        for _ in 0..2 {
            for i in 0..MESSAGES_WAITING + 1 {
                sink.send(Event::Message(i.to_string()));
            }
            assert_eq!(sink.messages(), MESSAGES_WAITING);
            assert_eq!(sink.notes().len(), 1);
            sink.deliver(&engine);
            assert_eq!(sink.messages(), 0);
        }
        let queue = sink.lock();
        assert_eq!((queue.messages, queue.bytes), (0, 0));
    }

    #[test]
    fn what_comes_as_the_view_is_handed_events_waits_for_its_turn() {
        let engine = Engine::new();
        let sink = sink(&engine);
        sink.send(Event::CloseRequested);
        sink.lock().delivering = true;
        sink.deliver(&engine);
        assert_eq!(sink.lock().events.len(), 1);
        sink.lock().delivering = false;
        sink.deliver(&engine);
        assert_eq!(sink.lock().events.len(), 0);
    }
}
