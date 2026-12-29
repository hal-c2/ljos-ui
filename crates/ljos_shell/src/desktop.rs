//! The shell's loop (ARCHITECTURE.md §7.3): what [`crate::run`] runs.
//!
//! One platform window for the root, and one for every other QML
//! `Window` that is shown. Each has an egui context, a view of its scene,
//! a painter and, while it is open, a surface. The loop sleeps: a window
//! is drawn when its context asks for a pass (input, a timer, an
//! animation, a message, dirty state) and at no other time.
//!
//! Every event of the host ends with [`ljos_host::Event::AboutToWait`],
//! and all the bookkeeping happens there ([`Desktop::settle`]): what the
//! windows of the application want is compared with what the platform
//! has, due passes are asked for, and the host is told when to wake.

mod drag;
mod input;
#[cfg(feature = "mcp")]
mod inspect;
mod slot;

use std::cell::{Cell, RefCell};
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::ViewportId;
use egui::accesskit::{TreeId, Uuid};
use egui_winit::winit::event::WindowEvent as RawEvent;
use egui_winit::winit::event_loop::EventLoopProxy;
use ljos_controls::{
    ApplicationState, Modality, ResizeEdges, ScreenSpec, WindowRequest, WindowSpec, WindowSystem,
};
use ljos_egui::{LjosView, ResizeMode};
use ljos_engine::{Engine, LogLevel, ObjectId};
use ljos_host::{
    AppState, Event, HostApp, HostControl, PlatformHost, ResizeEdge, Screen, Wake, WindowChange,
    WindowEvent, WindowId, WinitControl, WinitHost,
};
use ljos_quick::roots::RootSwaps;
use ljos_runtime::{MemoryPressure, SystemClock};

use self::input::{asks_paste, follow_modifiers, shows_an_act, starts_input};
#[cfg(feature = "mcp")]
use self::inspect::{Meter, is_an_act};
use self::slot::Slot;
use crate::present::{self, Frame};
use crate::repaint::RepaintSchedule;
use crate::surface::{self, Gpu, Painter, Starting, Surface};
use crate::{
    Exit, Hosting, Setup, SetupError, ShellApp, ShellConfig, ShellError, drags, wayland_drag,
    window_spec,
};

/// The log category of what the shell has to say.
const CATEGORY: &str = "ljos.shell";

/// What the log says, once, where [`WinitHost::draws_plain_frames`].
const PLAIN_FRAME: &str = "this compositor draws no title bars, and the program is built without \
    its own: windows have a plain frame that moves, resizes and closes them and shows no title; \
    the feature `title-bar` of the `ljos` crate adds the title bar";

/// How often what the windows want is compared with what they have
/// within one turn of the loop, when applying it changes it again (the
/// platform's size is written to the window, which is a change).
const ROUNDS: usize = 4;

/// How long the platform has to answer a size the application asked for.
/// After that the window is told the size it has: a tiling window manager
/// answers nothing when it refuses.
const SIZE_CHECK: Duration = Duration::from_millis(250);
/// How long an agent that asked for a window size (`app_resize`) waits
/// for the platform to give it, before it is answered with the size there
/// is. Longer than [`SIZE_CHECK`]: XWayland takes more than that.
#[cfg(feature = "mcp")]
const RESIZE_WAIT: Duration = Duration::from_secs(1);

/// How long the platform has to let a window draw before the window is
/// taken to be out of sight. Wayland lets a window draw when it is shown
/// and says nothing when it is not.
const STALL: Duration = Duration::from_millis(250);

/// How soon the loop is to wake by itself for drags from other
/// applications to be left to it, rather than to a thread that wakes for
/// everything any window hears (`wayland_drag`): a drag that comes in
/// meanwhile is heard that much later at most, about three frames.
const DRAGS_LEFT_TO_THE_LOOP: Duration = Duration::from_millis(50);

/// The shortest time between two passes that are not drawn, for the
/// root's window: its passes run the engine's timers and deliver the
/// messages, seen or not.
pub(crate) const HEARTBEAT: Duration = Duration::from_millis(16);

/// The same for another window that is out of sight: only its own
/// animations wait for it.
const BACKGROUND: Duration = Duration::from_millis(100);

/// The texture limit egui is told, which is also the width of its text
/// atlas: 256 KiB of atlas instead of 2 MiB at llvmpipe's 16384.
const EGUI_TEXTURE_SIDE: usize = 2048;

/// How long after start-up, or after a burst of background picture loads,
/// the memory they freed is given back ([`crate::give_back_freed_heap`]):
/// long enough that what follows at once (the first frames, the next
/// picture) reuses it instead.
pub(crate) const HEAP_TRIM_AFTER: Duration = Duration::from_secs(1);

/// How many objects must have gone since the heap was last given back for
/// it to be given back again: a page replaced or a loader emptied, not a
/// delegate scrolled out.
pub(crate) const OBJECTS_GONE_BEFORE_TRIM: usize = 1024;

/// How long the loop must have nothing to do before what the scripts left
/// behind is collected: longer than a frame, so that an animation is not
/// held up by it.
pub(crate) const REST_BEFORE_COLLECTING: Duration = Duration::from_millis(100);

/// What other threads, egui and the accessibility adapter post into the
/// loop.
pub(crate) enum ShellEvent {
    /// The host's waker fired; there is nothing to do but look.
    Wake,
    /// A context asked for a pass (`egui::Context::request_repaint`).
    Repaint {
        slot: u64,
        when: Instant,
        /// The context's pass count when it asked; `None` for a waker,
        /// which is never answered before it is heard.
        pass: Option<u64>,
        /// Asked for at once, not after a delay.
        at_once: bool,
    },
    AccessKit(accesskit_winit::Event),
    /// A step of a drag from another application, which the shell follows
    /// itself where winit does not (`drags`).
    Drag(drags::DragStep),
    /// A link another process of the application handed over
    /// (`instance.rs`).
    OpenUrl(String),
}

impl std::fmt::Debug for ShellEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShellEvent::Wake => f.write_str("Wake"),
            ShellEvent::Repaint { slot, .. } => write!(f, "Repaint({slot})"),
            ShellEvent::AccessKit(_) => f.write_str("AccessKit"),
            ShellEvent::Drag(_) => f.write_str("Drag"),
            ShellEvent::OpenUrl(url) => write!(f, "OpenUrl({url})"),
        }
    }
}

impl From<Wake> for ShellEvent {
    fn from(_: Wake) -> Self {
        ShellEvent::Wake
    }
}

impl From<accesskit_winit::Event> for ShellEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        ShellEvent::AccessKit(event)
    }
}

/// The way into the loop, for the repaint callbacks, which any thread may
/// call.
type Proxy = Arc<Mutex<EventLoopProxy<ShellEvent>>>;

type Control<'a> = WinitControl<'a, ShellEvent>;

thread_local! {
    /// The window whose pass runs on this thread, while egui runs it.
    static IN_PASS: Cell<Option<u64>> = const { Cell::new(None) };
}

/// A context for one window. Asking it for a repaint posts into the loop,
/// which is what wakes it. While its own pass runs, what it is asked is
/// not heard: egui asks for two more passes after each one with input,
/// and one more after each that asked for one at once, for widgets of its
/// own that answer a frame late. The scene answers in the pass, and says
/// what it wants next ([`LjosView::take_asked`]); everything else wakes the
/// loop with [`waker`].
fn new_context(key: u64, proxy: &Proxy) -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(ljos_egui::font_definitions());
    // A second pass when a widget asks to be laid out again, as egui's
    // own hosts allow.
    ctx.options_mut(|o| o.max_passes = NonZeroUsize::new(2).unwrap_or(NonZeroUsize::MIN));
    let proxy = Arc::clone(proxy);
    ctx.set_request_repaint_callback(move |info| {
        if IN_PASS.get() == Some(key) {
            return;
        }
        // A delay too long to say is "not before something else happens".
        let Some(when) = Instant::now().checked_add(info.delay) else {
            return;
        };
        // Poison is shrugged off: a wake must not be lost to a panic elsewhere.
        let proxy = crate::lock(&proxy);
        // Fails only when the loop has ended.
        drop(proxy.send_event(ShellEvent::Repaint {
            slot: key,
            when,
            pass: Some(info.current_cumulative_pass_nr),
            at_once: info.delay.is_zero(),
        }));
    });
    ctx
}

/// Wakes the loop for window `key` from any thread, without egui: once
/// egui has asked for a pass it hears no other request until the next
/// one, and the loop leaves out the passes egui asks for itself.
fn waker(key: u64, proxy: &Proxy) -> ljos_egui::Waker {
    let proxy = Arc::clone(proxy);
    Arc::new(move |delay| {
        let Some(when) = Instant::now().checked_add(delay) else {
            return;
        };
        let proxy = crate::lock(&proxy);
        // Fails only when the loop has ended.
        drop(proxy.send_event(ShellEvent::Repaint {
            slot: key,
            when,
            pass: None,
            at_once: delay.is_zero(),
        }));
    })
}

/// The AccessKit tree of window `key`'s scene. Never the nil id, which is
/// the tree of egui itself.
fn tree_id(key: u64) -> TreeId {
    const SCENES: u128 = 0x6c6a_6f73_7368_656c_6c00_0000_0000_0000;
    TreeId(Uuid::from_u128(SCENES | (u128::from(key) + 1)))
}

fn scaled(size: [f64; 2], by: f64) -> [f64; 2] {
    [size[0] * by, size[1] * by]
}

pub(crate) fn earlier(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The host's icon of the same pixels, which it shares.
fn host_icon(icon: &ljos_platform::Icon) -> ljos_host::Icon {
    ljos_host::Icon {
        width: icon.width(),
        height: icon.height(),
        rgba: Arc::clone(icon.rgba()),
    }
}

/// The view a window shows: its own, or the application's in the root's
/// window. Of the slot's view alone, so that the rest of the slot stays
/// free to borrow.
fn view_of<'a, M: Send + 'static>(
    view: &'a Option<LjosView>,
    app: &'a ShellApp<M>,
) -> &'a LjosView {
    view.as_ref().unwrap_or_else(|| app.view())
}

fn view_of_mut<'a, M: Send + 'static>(
    view: &'a mut Option<LjosView>,
    app: &'a mut ShellApp<M>,
) -> &'a mut LjosView {
    match view {
        Some(view) => view,
        None => app.view_mut(),
    }
}

/// What a pass put on the screen, whichever painter drew it.
#[derive(Clone, Copy)]
#[cfg_attr(
    not(feature = "mcp"),
    expect(dead_code, reason = "what a pass drew is told only to the inspector")
)]
enum Shown {
    /// No picture: the window shows the one before, or the painter could
    /// not draw into it (`lost`). The pass is paced as one undrawn.
    Nothing { lost: bool },
    /// A picture, whole or `part` of it. `steps.lost` when it was drawn but
    /// did not reach the window.
    Drawn { part: bool, steps: present::Steps },
}

/// Shows a window once there is a picture in it.
fn show_when_drawn(
    host: &mut Control<'_>,
    surface: &mut Surface,
    activate: &mut bool,
    screens_stale: &mut bool,
) {
    if !surface.shown {
        surface.shown = true;
        host.change_window(surface.id, WindowChange::Visible(true));
        if std::mem::take(activate) {
            host.change_window(surface.id, WindowChange::Activate);
        }
        // Only now does the platform say which display it is on.
        *screens_stale = true;
    }
}

/// Gives the root window's title bar insets to the scene's safe area in
/// the scene's units, again when egui's zoom has changed them since
/// (#731).
fn note_safe_area(safe_area: &mut Option<([f64; 4], Option<f32>)>, zoom: f32, engine: &Engine) {
    let Some((points, given)) = safe_area.as_mut() else {
        return;
    };
    if let Some([l, t, r, b]) = safe_area_in_units(*points, given, zoom) {
        ljos_quick::set_safe_area_insets(engine, l, t, r, b);
    }
}

/// Insets in the window's points as the scene's units at `zoom`, when
/// they were not `given` at that zoom already.
fn safe_area_in_units(points: [f64; 4], given: &mut Option<f32>, zoom: f32) -> Option<[f64; 4]> {
    if *given == Some(zoom) {
        return None;
    }
    *given = Some(zoom);
    Some(points.map(|n| n / f64::from(zoom)))
}

/// Tells the QML window the size its platform window has, when that is
/// another than it was last told, or the window was never told it
/// (`size_untold`), or `force`: the application wrote a size the platform
/// did not give. Until the platform says what size its window has, the
/// window stays untold. Whether the window has another size in pixels
/// than its painter knew, when the next pass draws all of it.
fn note_size(slot: &mut Slot, engine: &Engine, sys: &WindowSystem, force: bool) -> bool {
    let (Some(surface), Some(painter)) = (slot.surface.as_mut(), slot.painter.as_mut()) else {
        return false;
    };
    let Some((size, resized)) = surface.fit(&slot.ctx, painter) else {
        return false;
    };
    if force || slot.size_untold || slot.told_size != Some(size) {
        slot.told_size = Some(size);
        slot.size_untold = false;
        if let Some(win) = slot.window {
            sys.resized(engine, win, size);
        }
    }
    resized
}

/// Tells the QML window how its platform window is shown (its user
/// maximized it, or brought it back).
fn note_state(slot: &mut Slot, engine: &Engine, sys: &WindowSystem) {
    let Some(surface) = slot.surface.as_ref() else {
        return;
    };
    // Before it is on the screen the platform has not done what the
    // window was opened with.
    if !surface.shown {
        return;
    }
    let state = surface.shown_as(slot.told_state);
    if slot.told_state != Some(state) {
        slot.told_state = Some(state);
        if let Some(win) = slot.window.or(slot.plain_root_window) {
            sys.shown_as(engine, win, window_spec::show(state));
        }
    }
}

fn screen_spec(screen: &Screen) -> ScreenSpec {
    let scale = if screen.scale > 0.0 {
        screen.scale
    } else {
        1.0
    };
    ScreenSpec {
        name: screen.name.clone(),
        size: screen.logical_size(),
        position: [
            f64::from(screen.position[0]) / scale,
            f64::from(screen.position[1]) / scale,
        ],
        scale,
    }
}

/// The application behind the host.
struct Desktop<M> {
    app: ShellApp<M>,
    config: ShellConfig,
    /// The first is the root's window and is always there.
    slots: Vec<Slot>,
    repaints: RepaintSchedule<u64>,
    proxy: Proxy,
    /// The platform's windows are to be made what the application's want
    /// (`sync`): a QML window wants something else than its platform
    /// window has, or a window came or went.
    needs_sync: Rc<Cell<bool>>,
    /// The device of the first window that opened.
    gpu: Option<Gpu>,
    /// The graphics instances made while the application starts, until
    /// the first window takes one.
    starting: Option<Starting>,
    /// What draws the windows ([`surface::Chosen::from_env`]).
    painter_choice: surface::Choice,
    /// The shell chose the processor ([`surface::Chosen::automatic`]).
    painter_automatic: bool,
    /// A window drawn on the processor shows what only GL draws: every
    /// window goes to GL once the pass ends.
    to_gl: bool,
    /// A window with a frame has a plain one here
    /// ([`WinitHost::draws_plain_frames`]), which was not said yet.
    plain_frames: bool,
    /// Why the loop ended, when it was not asked to.
    failure: Rc<RefCell<Option<ShellError>>>,
    screens: Vec<Screen>,
    screens_stale: bool,
    /// The platform's count of icon changes when the icons were last
    /// shown ([`ljos_platform::Platform::icons_changed`]).
    icons_shown: u64,
    /// How many windows had closed when it was last asked whether the
    /// application ends.
    closes_seen: u64,
    /// The user closed the window of a root that is a plain item.
    root_closed: bool,
    next_key: u64,
    last_root: Option<ObjectId>,
    /// The size the first root that is a plain item said for itself, with
    /// [`ShellConfig::root_sized`]; read once, so that a reload does not
    /// undo what the user made of the window.
    root_size: Option<[f32; 2]>,
    /// Windows can be drawn into.
    live: bool,
    app_state: AppState,
    /// A window of the application has been shown. Until then it is
    /// starting, not hidden: what follows its lifecycle (a WebSocket) would
    /// otherwise close as it loads and open again with its first window.
    shown_once: bool,
    /// Windows that cannot be shown; each was said once.
    refused: Vec<ObjectId>,
    warned_hidden_root: bool,
    exiting: bool,
    /// What [`run`] returns, which outlives the application.
    exit: Rc<Cell<Exit>>,
    /// A window was drawn.
    drawn_once: bool,
    /// When the shell started: the inspector times the start-up from here.
    #[cfg(feature = "mcp")]
    began: Instant,
    /// When an agent that asked for a size of the primary window is
    /// answered with the size there is.
    #[cfg(feature = "mcp")]
    resize_due: Option<Instant>,
    /// What woke the loop in this turn and what it led to, gathered only
    /// while a client keeps the wakes ([`ShellApp::records_wakes`]).
    #[cfg(feature = "mcp")]
    wake: Option<ljos_dev::mcp::HostWake>,
    /// The scripts the windows may run on input were prepared
    /// ([`Engine::prepare_scripts`]).
    scripts_prepared: bool,
    /// When the heap is next given back to the system, once start-up, a
    /// burst of picture loads or of objects going is over.
    heap_trim: Option<Instant>,
    /// The most objects there were since the heap was last given back.
    objects_high: HighWater,
    /// Pictures were loading in the background at the last settle.
    loading: bool,
    /// When what the scripts left behind is next looked at.
    collect: AfterRest,
    /// What follows drags from other applications, where the shell does
    /// that itself. Shared with `drag_out`, which the Engine calls.
    drags: Rc<RefCell<Option<drags::Drags>>>,
    /// What carries the application's drags out of its windows, where
    /// the shell does.
    drag_out: Option<Rc<drags::DragOut>>,
    /// The window a drag from another application is over, by its key.
    drag_over: Option<u64>,
}

/// Something to do once the loop has rested for a while after it last
/// settled, and once a rest, when there is something to do. The wheel
/// turning settles the loop at every notch, with a rest between each and
/// the next that the loop cannot foresee: something done at the start of
/// every rest is done at every notch.
#[derive(Debug, Default)]
pub(crate) struct AfterRest {
    due: Option<Instant>,
}

impl AfterRest {
    /// The loop settled at `now`, with more to do before `rest` is over
    /// when `busy`, and something to do after it when `wanted`. True when
    /// the rest it waited for is over.
    ///
    /// A wake that is not busy leaves the rest as it was: what woke the
    /// loop (a question from an agent, a timer the system ran a little
    /// early) was not work, and starting the rest over at each would wake
    /// the loop a rest later, then again, for as long as it is asked.
    pub(crate) fn settled(
        &mut self,
        busy: bool,
        wanted: bool,
        now: Instant,
        rest: Duration,
    ) -> bool {
        match self.due {
            _ if busy || !wanted => {
                self.due = None;
                false
            }
            Some(t) if t <= now => {
                self.due = None;
                true
            }
            Some(_) => false,
            None => {
                self.due = Some(now + rest);
                false
            }
        }
    }

    pub(crate) fn next(&self) -> Option<Instant> {
        self.due
    }
}

/// The most of something there was since it was last reset: enough of
/// it gone says memory it held is free.
#[derive(Debug, Default)]
pub(crate) struct HighWater(usize);

impl HighWater {
    /// There are `now`. True when at least `gone` of the most there were
    /// went, which the next reset forgets.
    pub(crate) fn fell(&mut self, now: usize, gone: usize) -> bool {
        self.0 = self.0.max(now);
        self.0 - now >= gone
    }

    pub(crate) fn reset(&mut self, now: usize) {
        self.0 = now;
    }
}

impl<M> std::fmt::Debug for Desktop<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Desktop")
            .field("slots", &self.slots)
            .field("repaints", &self.repaints)
            .finish_non_exhaustive()
    }
}

impl<M: Send + 'static> Desktop<M> {
    fn new(
        app: ShellApp<M>,
        config: ShellConfig,
        ctx: egui::Context,
        proxy: Proxy,
        needs_sync: Rc<Cell<bool>>,
        failure: Rc<RefCell<Option<ShellError>>>,
        starting: Starting,
    ) -> Self {
        #[cfg(feature = "mcp")]
        let app = {
            let mut app = app;
            app.set_resizes_window();
            app.set_measures_render();
            app
        };
        Self {
            app,
            config,
            slots: vec![Slot::new(0, None, ctx, None)],
            repaints: RepaintSchedule::default(),
            proxy,
            needs_sync,
            gpu: None,
            painter_choice: starting.chosen().choice,
            painter_automatic: starting.chosen().automatic,
            to_gl: false,
            plain_frames: false,
            starting: Some(starting),
            failure,
            screens: Vec::new(),
            screens_stale: true,
            icons_shown: 0,
            closes_seen: 0,
            root_closed: false,
            next_key: 1,
            last_root: None,
            root_size: None,
            live: false,
            app_state: AppState::Inactive,
            shown_once: false,
            refused: Vec::new(),
            warned_hidden_root: false,
            exiting: false,
            exit: Rc::default(),
            drawn_once: false,
            // `run` says when the shell started.
            #[cfg(feature = "mcp")]
            began: Instant::now(),
            #[cfg(feature = "mcp")]
            resize_due: None,
            #[cfg(feature = "mcp")]
            wake: None,
            scripts_prepared: false,
            heap_trim: None,
            objects_high: HighWater::default(),
            collect: AfterRest::default(),
            loading: false,
            drags: Rc::default(),
            drag_out: None,
            drag_over: None,
        }
    }

    fn slot_of(&self, id: WindowId) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.surface.as_ref().is_some_and(|s| s.id == id))
    }

    /// The window the shell gives a root that is a plain item.
    fn root_spec(&self) -> WindowSpec {
        let [w, h] = self.root_size.unwrap_or(self.config.size);
        WindowSpec {
            title: self.config.title.clone(),
            size: [f64::from(w), f64::from(h)],
            position: None,
            min_size: self
                .config
                .min_size
                .map_or([0.0; 2], |[w, h]| [f64::from(w), f64::from(h)]),
            max_size: [None, None],
            visible: !self.root_closed,
            show: ljos_controls::WindowShow::Windowed,
            // `Qt.Window`.
            flags: 1,
            modality: Modality::NonModal,
            color: self.config.background.to_rgba8(),
            opacity: 1.0,
            transient_parent: None,
            backdrop: ljos_controls::WindowBackdrop::None,
            color_scheme: ljos_a11y::ColorScheme::Unknown,
        }
    }

    /// The `Window` QML sees for slot `i`, when that shows a plain root
    /// and QML asked for it.
    fn plain_root_window(&self, engine: &Engine, sys: &WindowSystem, i: usize) -> Option<ObjectId> {
        if i != 0 || self.slots[i].window.is_some() {
            return None;
        }
        sys.stand_in(engine, self.app.view().scene().root()?)
    }

    /// What window `i` is to be now; `None` when its QML window is gone.
    fn spec_of(&self, i: usize, engine: &Engine, sys: &WindowSystem) -> Option<WindowSpec> {
        let Some(win) = self.slots[i].window else {
            let mut spec = self.root_spec();
            // What the application asked of `Window.window`.
            if let Some(asked) = self
                .plain_root_window(engine, sys, i)
                .and_then(|w| sys.spec(engine, w))
            {
                if !asked.title.is_empty() {
                    spec.title = asked.title;
                }
                spec.show = asked.show;
                spec.visible &= asked.visible;
            }
            return Some(spec);
        };
        let mut spec = sys.spec(engine, win)?;
        if i == 0 {
            // What a root window leaves unsaid is the application's.
            if spec.title.is_empty() {
                spec.title.clone_from(&self.config.title);
            }
            if spec.size[0] <= 0.0 || spec.size[1] <= 0.0 {
                // A root put in the window of another keeps the size that
                // window has; the application's size is the one a window
                // is opened with.
                spec.size = self.slots[i].told_size.unwrap_or_else(|| {
                    let [w, h] = self.config.size;
                    [f64::from(w), f64::from(h)]
                });
            }
        }
        Some(spec)
    }

    /// Makes the platform's windows what the application's windows want.
    fn sync(&mut self, host: &mut Control<'_>, engine: &Rc<Engine>, sys: &WindowSystem) {
        self.needs_sync.set(false);
        // Before the windows are matched: the root the application put in
        // the window of the old one takes that platform window, where a
        // `Window` made and shown on its own would get one of its own.
        self.app.swap_roots();
        let root = self.app.view().scene().root();
        if root != self.last_root {
            // A scene's timers start in its first pass, and nothing else
            // asks for that one when the root has no window to open.
            self.repaints.request(self.slots[0].key, Instant::now());
        }
        self.last_root = root;
        let root_window = root.filter(|r| sys.spec(engine, *r).is_some());
        if self.config.root_sized
            && self.root_size.is_none()
            && let Some(root) = root.filter(|_| root_window.is_none())
        {
            // Before the view makes the root as large as the window, and
            // laid out, as a Text knows its implicit size only then: the
            // first frame is at the root's size, not the default.
            self.app.view_mut().scene_mut().lay_out(engine);
            let side = |name, or| {
                let n = engine.read_by_name(root, name).to_number();
                #[allow(clippy::cast_possible_truncation)]
                if n >= 1.0 { n.ceil() as f32 } else { or }
            };
            let [w, h] = self.config.size;
            self.root_size = Some([side("width", w), side("height", h)]);
        }
        if self.slots[0].window != root_window || self.slots[0].applied.is_none() {
            let slot = &mut self.slots[0];
            slot.window = root_window;
            // `told_size` stays: it is the size of the platform's window,
            // which another root in it does not change. A `Window` that
            // declares another size is asked of the platform (`change`)
            // against it; without it the declared size would pass for the
            // one the platform's window has, nothing would be asked, and the
            // `Window` would be told the old size (#606). The new `Window`
            // has not been told that size, though; it is once its spec is
            // applied, unless a size was asked, which the platform answers.
            slot.size_untold = root_window.is_some();
            slot.told_pos = None;
            slot.told_state = None;
            // A window's size is the platform's to say; a plain item is
            // as large as the window the shell made for it.
            self.app
                .view_mut()
                .set_resize_mode(if root_window.is_some() {
                    ResizeMode::Fill
                } else {
                    ResizeMode::RootToView
                });
            // The window is cleared to an opaque background (`apply`):
            // painting it again is one more pass over every pixel, which
            // a software rasteriser pays for in every frame.
            let opaque = self.config.background.to_rgba8()[3] == 255;
            let backdrop = root_window.is_none() && !opaque;
            self.app.set_backdrop(backdrop);
            // The window is cleared to what the view leaves for it, unless
            // a backdrop is painted between the two.
            self.app.view_mut().set_fold_backdrop(!backdrop);
        }

        let windows = sys.windows(engine);
        let mut i = 1;
        let mut gone = false;
        while i < self.slots.len() {
            let stays = self.slots[i]
                .window
                .is_some_and(|w| windows.contains(&w) && Some(w) != root_window);
            if stays {
                i += 1;
            } else {
                self.take_down(host, i);
                let slot = self.slots.remove(i);
                self.repaints.forget(slot.key);
                gone = true;
            }
        }
        // Once for all the windows that went, with their slots.
        if gone {
            crate::give_back_freed_heap();
        }
        self.refused.retain(|w| windows.contains(w));
        for win in &windows {
            let known = Some(*win) == root_window
                || self.refused.contains(win)
                || RootSwaps::of(engine).keeps_back(*win)
                || self.slots.iter().any(|s| s.window == Some(*win));
            // A window that was never shown needs nothing yet.
            if !known && sys.spec(engine, *win).is_some_and(|s| s.visible) {
                self.add_slot(*win, engine);
            }
        }

        self.slots[0].plain_root_window = self.plain_root_window(engine, sys, 0);
        for i in 0..self.slots.len() {
            if let Some(spec) = self.spec_of(i, engine, sys) {
                self.apply(host, i, spec, engine, sys);
            }
        }
        let slot = &mut self.slots[0];
        if slot.size_untold {
            note_size(slot, engine, sys, true);
        }

        let application_modal = windows.iter().any(|w| {
            sys.spec(engine, *w)
                .is_some_and(|s| s.visible && s.modality == Modality::Application)
        });
        for slot in &mut self.slots {
            slot.blocked = match slot.window {
                Some(win) => sys.blocked(engine, win),
                None => application_modal,
            };
        }

        if let Some(win) = root_window
            && !self.warned_hidden_root
            && self.slots[0].surface.is_none()
            && !self.slots[0].broken
            && sys.closed_count() == 0
        {
            self.warned_hidden_root = true;
            engine.log(
                LogLevel::Warning,
                CATEGORY,
                format!(
                    "the root {} is not visible: nothing is shown until its `visible` is true",
                    engine
                        .meta_of(win)
                        .map_or_else(|| "Window".to_owned(), |m| m.name.to_string())
                ),
            );
        }
    }

    /// A window of its own for `win`, which is shown for the first time.
    fn add_slot(&mut self, win: ObjectId, engine: &Rc<Engine>) {
        let key = self.next_key;
        self.next_key += 1;
        let ctx = new_context(key, &self.proxy);
        let view = LjosView::new(Rc::clone(engine), win);
        // Making a view made its scene the one the engine's timers wake.
        // That stays the root's: its passes run whether it is seen or
        // not, which no other window's do.
        self.app.view().scene().take_timer_wake(engine);
        match view {
            Ok(view) => {
                let mut view = view
                    .with_clock(Arc::clone(self.app.view().clock()))
                    .with_resize_mode(ResizeMode::Fill)
                    .with_accessibility_graft(tree_id(key));
                view.set_waker(waker(key, &self.proxy));
                view.bind_context(&ctx);
                // The window is cleared to what the view leaves for it.
                view.set_fold_backdrop(true);
                // The waker is the one a decoded picture wakes, and that
                // too stays the root's.
                let root = self.slots[0].key;
                self.app.view_mut().set_waker(waker(root, &self.proxy));
                self.slots.push(Slot::new(key, Some(win), ctx, Some(view)));
            }
            Err(e) => not_added(engine, &mut self.refused, win, &e),
        }
    }

    /// Opens, changes or closes the platform's window of slot `i` so that
    /// it is what `spec` says.
    fn apply(
        &mut self,
        host: &mut Control<'_>,
        i: usize,
        spec: WindowSpec,
        engine: &Engine,
        sys: &WindowSystem,
    ) {
        let caps = host.capabilities();
        let wants = spec.visible && self.live && !self.slots[i].broken;
        let open = self.slots[i].surface.is_some();
        match (open, wants) {
            (false, false) => {}
            (false, true) => self.open(host, i, &spec, engine, sys),
            (true, false) => self.hide(host, i),
            (true, true) => {
                let old = self.slots[i]
                    .applied
                    .clone()
                    .unwrap_or_else(|| spec.clone());
                if window_spec::needs_new_window(&old, &spec, caps) {
                    self.hide(host, i);
                    self.open(host, i, &spec, engine, sys);
                } else {
                    self.change(host, i, &old, &spec, engine, sys);
                }
            }
        }
        let slot = &mut self.slots[i];
        slot.clear = window_spec::clear(spec.color);
        slot.applied = Some(spec);
    }

    /// Tells an open window what changed between `old` and `new`.
    fn change(
        &mut self,
        host: &mut Control<'_>,
        i: usize,
        old: &WindowSpec,
        new: &WindowSpec,
        engine: &Engine,
        sys: &WindowSystem,
    ) {
        let caps = host.capabilities();
        let slot = &mut self.slots[i];
        let Some(id) = slot.surface.as_ref().map(|s| s.id) else {
            return;
        };
        // egui's points are the platform's logical pixels times its zoom.
        let zoom = f64::from(slot.ctx.zoom_factor());
        for change in window_spec::changes(old, new, caps) {
            let change = match change {
                // The platform's own moves and its user's maximizing are
                // written to the window, and are not asked back of it.
                WindowChange::Position(at) if slot.told_pos == Some(at) => continue,
                WindowChange::State(state) if slot.told_state == Some(state) => continue,
                WindowChange::State(state) => {
                    slot.told_state = Some(state);
                    WindowChange::State(state)
                }
                WindowChange::MinSize(size) => WindowChange::MinSize(size.map(|s| scaled(s, zoom))),
                WindowChange::MaxSize(size) => WindowChange::MaxSize(size.map(|s| scaled(s, zoom))),
                other => other,
            };
            host.change_window(id, change);
        }
        let has = slot.told_size.unwrap_or(new.size);
        if let Some(size) = window_spec::size_request(old, new, has) {
            host.change_window(id, WindowChange::Size(scaled(size, zoom)));
            // The window is told the size the platform gives, not the one
            // it has until then.
            slot.size_untold = false;
            // Some platforms resize at once and say nothing; others
            // answer later, or never when they refuse.
            note_size(slot, engine, sys, false);
            slot.size_check = Some(Instant::now() + SIZE_CHECK);
            self.repaints.request(slot.key, Instant::now());
        }
    }

    /// Opens the platform's window of slot `i`, unseen until the first
    /// picture is in it.
    fn open(
        &mut self,
        host: &mut Control<'_>,
        i: usize,
        spec: &WindowSpec,
        engine: &Engine,
        sys: &WindowSystem,
    ) {
        let caps = host.capabilities();
        let zoom = f64::from(self.slots[i].ctx.zoom_factor());
        let mut attrs = window_spec::attributes(spec, caps);
        attrs.size = attrs.size.map(|s| scaled(s, zoom));
        attrs.min_size = attrs.min_size.map(|s| scaled(s, zoom));
        attrs.max_size = attrs.max_size.map(|s| scaled(s, zoom));
        // Every window of the application goes by its desktop entry, which
        // is how the desktop finds its icon and its badge.
        let platform = ljos_platform::Platform::of(engine);
        attrs.app_id = Some(platform.desktop_file_name());
        let icons = platform.icons_changed();
        attrs.icon = platform
            .window_icon(self.slots[i].window)
            .map(|icon| host_icon(&icon));
        let id = match host.create_window(&attrs) {
            Ok(id) => id,
            Err(e) => return self.fail(host, i, ShellError::Window(e), engine),
        };
        let Some(window) = host.window(id).cloned() else {
            return;
        };
        if attrs.decorations && std::mem::take(&mut self.plain_frames) {
            engine.log(LogLevel::Warning, CATEGORY, PLAIN_FRAME);
        }
        if let Some(drags) = self.drags.borrow().as_ref()
            && let Err(why) = drags.window_opened(&window)
        {
            engine.log(LogLevel::Warning, CATEGORY, why);
        }
        let display = host.event_loop().owned_display_handle();
        if self.gpu.is_none() {
            // The drivers are still starting: the first frame's layout
            // and text need no device, and are done while they do.
            if self.starting.is_some() {
                let ppp = window.scale_factor() as f32 * self.slots[i].ctx.zoom_factor();
                let px = window.inner_size();
                let size = egui::vec2(px.width as f32, px.height as f32) / ppp;
                view_of_mut(&mut self.slots[i].view, &mut self.app).lay_out_ahead(size, ppp);
            }
            // Without a device from them, the painter makes its own and
            // says why there is none.
            self.gpu = self
                .starting
                .take()
                .and_then(|starting| starting.device_for(&window));
        }
        let slot = &mut self.slots[i];
        let attached = surface::attach(
            &mut slot.painter,
            &slot.ctx,
            &mut self.gpu,
            display,
            &window,
            self.painter_choice,
        );
        let painter = match (attached, slot.painter.as_ref()) {
            (Ok(refused), Some(painter)) => {
                if let Some(refused) = refused {
                    log_gl_refused(engine, painter, &refused.why);
                    self.painter_choice = surface::Built::HERE.after(&refused, self.painter_choice);
                }
                painter
            }
            (Err(e), _) => {
                drop(window);
                host.destroy_window(id);
                return self.fail(host, i, ShellError::Painter(e), engine);
            }
            (Ok(_), None) => return,
        };
        #[cfg(feature = "mcp")]
        if slot.is_root() {
            let info = painter.describe();
            self.app
                .record_startup(ljos_dev::mcp::StartupStep::Device, self.began.elapsed());
            if let Some(info) = info {
                self.app.set_painter(info);
            }
        }
        // Ljós's textures follow the GPU's limit; egui's follows a small
        // one, since egui makes its text atlas, which Ljós barely uses, as
        // wide as its limit.
        let side = painter.max_texture_side();
        if let Some(side) = side {
            ljos_render::b0::set_max_texture_side(&slot.ctx, side);
        }
        let mut state = egui_winit::State::new(
            slot.ctx.clone(),
            ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            host.event_loop().system_theme(),
            side.map(|s| s.min(EGUI_TEXTURE_SIDE)),
        );
        // egui-winit's own clipboard chords read its clipboard, which has
        // no system behind it here, and drop the press when it is empty
        // (#130); they swallow the Shift of Ctrl+Shift+V always. Off, every
        // chord reaches the scene as the key it is, and the scene's editors
        // copy, cut and paste through the platform's clipboard.
        state.set_clipboard_shortcuts(false);
        // While the window is unseen: the adapter has to be there before
        // the platform asks about the window.
        let accesskit = accesskit_winit::Adapter::with_event_loop_proxy(
            host.event_loop(),
            &window,
            host.proxy().clone(),
        );
        // Before the first picture, so that what the application does to the
        // platform's window is there when it is first seen.
        ljos_platform::Platform::of(engine).native_window_opened(engine, slot.window, &*window);
        slot.forget_platform();
        slot.surface = Some(Surface::new(id, window, state, accesskit));
        slot.told_state = Some(attrs.state);
        slot.told_icons = icons;
        note_size(slot, engine, sys, false);
        self.repaints.request(slot.key, Instant::now());
        self.screens_stale = true;
        self.tell_view(i);
    }

    /// Tells the view of slot `i` what its painter draws.
    fn tell_view(&mut self, i: usize) {
        let painter = self.slots[i].painter.as_ref();
        let fills = painter.is_some_and(Painter::fills_rects);
        let shaders = painter.is_some_and(Painter::draws_shaders);
        let scenes3d = painter.is_some_and(Painter::draws_3d);
        let materials = painter.is_some_and(Painter::draws_backdrop_materials);
        let blends = painter.is_some_and(Painter::draws_blend_modes);
        let encodes = !painter.is_some_and(Painter::draws_scene);
        let view = view_of_mut(&mut self.slots[i].view, &mut self.app);
        view.set_drawn(true);
        view.set_solid_rects(fills);
        view.set_draws_shaders(shaders);
        view.set_draws_scenes3d(scenes3d);
        view.set_draws_backdrop_materials(materials);
        view.set_draws_blend_modes(blends);
        view.set_encodes(encodes);
    }

    /// Hands every window drawn on the processor to GL, which the shell
    /// chose as EGL would draw in software too: a window shows what only
    /// GL draws. Starting EGL here takes as long as it would have at
    /// start-up, once.
    fn leave_processor(&mut self, host: &mut Control<'_>) {
        self.painter_automatic = false;
        self.painter_choice = surface::Choice::Gl;
        let engine = Rc::clone(self.app.engine());
        engine.log(
            LogLevel::Info,
            CATEGORY,
            "drawn with GL from now on: a window shows what the processor does not draw",
        );
        for i in 0..self.slots.len() {
            let slot = &mut self.slots[i];
            if !matches!(slot.painter, Some(Painter::Cpu(_))) {
                continue;
            }
            slot.painter = None;
            // A window not open gets its painter when it opens.
            let Some(window) = slot.surface.as_ref().map(|s| Arc::clone(&s.window)) else {
                continue;
            };
            let display = host.event_loop().owned_display_handle();
            match surface::attach(
                &mut slot.painter,
                &slot.ctx,
                &mut self.gpu,
                display,
                &window,
                self.painter_choice,
            ) {
                Ok(refused) => {
                    if let (Some(refused), Some(painter)) = (refused, &slot.painter) {
                        log_gl_refused(&engine, painter, &refused.why);
                        self.painter_choice =
                            surface::Built::HERE.after(&refused, self.painter_choice);
                    }
                }
                Err(e) => {
                    engine.log(
                        LogLevel::Warning,
                        CATEGORY,
                        format!("a window cannot be drawn: {e}"),
                    );
                    continue;
                }
            }
            if let Some(side) = slot.painter.as_ref().and_then(Painter::max_texture_side) {
                ljos_render::b0::set_max_texture_side(&slot.ctx, side);
            }
            resend_textures(&slot.ctx, view_of_mut(&mut slot.view, &mut self.app));
            slot.shown.forget();
            #[cfg(feature = "mcp")]
            if slot.is_root()
                && let Some(info) = slot.painter.as_ref().and_then(Painter::describe)
            {
                self.app.set_painter(info);
            }
            let key = slot.key;
            self.repaints.request(key, Instant::now());
            self.tell_view(i);
        }
    }

    /// The platform refused a window. Without the root's there is no
    /// application to show; another window is left out.
    fn fail(&mut self, host: &mut Control<'_>, i: usize, error: ShellError, engine: &Engine) {
        let slot = &mut self.slots[i];
        if i == 0 {
            slot.broken = true;
            *self.failure.borrow_mut() = Some(error);
            self.exiting = true;
            host.exit();
        } else {
            left_out(engine, &mut slot.broken, slot.window, &error);
        }
    }

    /// Takes the window of slot `i` off the screen, and gives the memory
    /// that freed back to the system.
    fn hide(&mut self, host: &mut Control<'_>, i: usize) {
        if self.take_down(host, i) {
            crate::give_back_freed_heap();
        }
    }

    /// [`Desktop::hide`] without giving memory back, for a caller that
    /// takes down several windows and gives it back once: true when slot
    /// `i` had a window. The surface goes before the window it draws into.
    fn take_down(&mut self, host: &mut Control<'_>, i: usize) -> bool {
        let slot = &mut self.slots[i];
        let Some(surface) = slot.surface.take() else {
            return false;
        };
        if let Some(painter) = slot.painter.as_mut() {
            // While the window's surface can still be made current.
            painter.trim_backdrops(MemoryPressure::Critical);
            painter.forget_window();
        }
        let id = surface.id;
        drop(surface);
        host.destroy_window(id);
        slot.forget_platform();
        // Nothing listens to a window that is not there; the next one
        // has an adapter of its own, which asks anew.
        slot.ctx.disable_accesskit();
        self.repaints.forget(slot.key);
        self.screens_stale = true;
        // What only drawing needs is built again when it is shown
        // (ARCHITECTURE §8.5); its scene keeps running meanwhile.
        let view = view_of_mut(&mut self.slots[i].view, &mut self.app);
        view.set_drawn(false);
        view.trim(MemoryPressure::Critical);
        true
    }

    /// The system is short of memory: hidden windows give back all they
    /// can rebuild, shown ones what they did not draw lately.
    fn trim(&mut self) {
        for i in 0..self.slots.len() {
            let level = crate::pressure::pressure_for(self.slots[i].surface.is_some());
            if let Some(painter) = &self.slots[i].painter {
                painter.trim_backdrops(level);
            }
            let view = view_of_mut(&mut self.slots[i].view, &mut self.app);
            view.trim(level);
        }
        // The script heap's garbage waits for the next object made past
        // QuickJS's threshold, which an idle app may not make for long.
        self.app.engine().collect_garbage();
        crate::give_back_freed_heap();
    }

    /// One pass of slot `i`: input, the scene, and (`paint`) the picture
    /// into its window. A pass that is not painted is for a window that
    /// cannot be seen, or that the root does not have: its scene runs all
    /// the same. Then the pictures the pass asked for start loading,
    /// drawn or not, so that none waits for a frame that never comes.
    /// A painted pass first waits a moment for the large pictures whose
    /// decode is under way, which Qt would show in that frame.
    fn pass(&mut self, host: &mut Control<'_>, i: usize, paint: bool) {
        if paint {
            let engine = Rc::clone(self.app.engine());
            let images = ljos_quick::ImageStore::of(&engine);
            if images.has_deferred() {
                // Laid out first, so that they decode at the size drawn.
                self.app.view_mut().scene_mut().lay_out(&engine);
            }
            if self.drawn_once {
                let moving = self.moving(i);
                images.wait_for_later_frame(&engine, moving);
            } else {
                images.wait_for_frame(&engine, ljos_quick::ImageStore::FIRST_FRAME_WAIT);
            }
        }
        self.run_pass(host, i, paint);
        if std::mem::take(&mut self.slots[i].swapped) {
            self.frame_swapped(i);
        }
        if std::mem::take(&mut self.to_gl) {
            self.leave_processor(host);
        }
        #[cfg(feature = "mcp")]
        if self.slots[i].is_root() && self.app.waits_for_resize() {
            // The pass that took the request has not asked the platform
            // yet: that is done once it ends (`serve_resize`).
            let settled = self.resize_due.is_some_and(|t| t <= Instant::now());
            self.app.finish_resize(settled);
            if !self.app.waits_for_resize() {
                self.resize_due = None;
            }
        }
        #[cfg(feature = "mcp")]
        if self.slots[i].is_root() && self.app.waits_for_memory() {
            self.serve_memory();
        }
        let slot = &mut self.slots[i];
        let view = view_of_mut(&mut slot.view, &mut self.app);
        if let Some(after) = view.take_asked() {
            let key = slot.key;
            self.asked(key, Instant::now() + after, after.is_zero());
        }
        let engine = self.app.engine();
        ljos_quick::ImageStore::of(engine).frame_drawn(engine);
    }

    /// Tells slot `i`'s QML window that its picture was shown. Only a
    /// picture that reached the window counts: none comes while the
    /// platform withholds the window's turn to draw, so a handler that
    /// paces itself by them rests with the window.
    fn frame_swapped(&self, i: usize) {
        let engine = Rc::clone(self.app.engine());
        let sys = WindowSystem::of(&engine);
        let win = self.slots[i]
            .window
            .or_else(|| self.plain_root_window(&engine, &sys, i));
        if let Some(win) = win
            && engine.is_alive(win)
            && let Err(e) = engine.emit_by_name(win, "frameSwapped", &[])
        {
            engine.log(LogLevel::Warning, CATEGORY, format!("frameSwapped: {e}"));
        }
    }

    /// Whether what slot `i` shows changes frame after frame: the pointer
    /// is held or wheeled, a finger is down, or the scene asks for the
    /// next frame within one, as a flick or an animation does.
    fn moving(&self, i: usize) -> bool {
        let slot = &self.slots[i];
        if slot.ctx.input(|input| input.pointer.any_down()) {
            return true;
        }
        let input = slot.surface.as_ref().is_some_and(|surface| {
            surface.state.egui_input().events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::MouseWheel { .. }
                        | egui::Event::Touch { .. }
                        | egui::Event::Zoom(_)
                        | egui::Event::Rotate(_)
                )
            })
        });
        let period = slot.frame_interval();
        let view = view_of(&slot.view, &self.app);
        input || view.wakes_in().is_some_and(|wake| wake <= period)
    }

    fn run_pass(&mut self, host: &mut Control<'_>, i: usize, paint: bool) {
        #[cfg(feature = "mcp")]
        self.note_wake(|w| w.passes += 1);
        let engine = Rc::clone(self.app.engine());
        let sys = WindowSystem::of(&engine);
        let Self {
            app,
            slots,
            repaints,
            config,
            screens_stale,
            ..
        } = self;
        let color_space = config.color_space;
        let slot = &mut slots[i];
        let began = Instant::now();
        // What was asked until now, this pass answers. egui forgets a
        // delayed repaint with every pass too, and is asked again.
        repaints.forget(slot.key);
        let ahead = std::mem::take(&mut slot.drawing_ahead);
        if paint && !ahead {
            // A redraw the shell did not ask for is the platform's: what
            // the window showed may be gone (exposed, resized).
            if slot.redraw_asked.is_none() {
                slot.forget_shown();
            }
            slot.redraw_asked = None;
            slot.stalled = false;
        } else if paint {
            // The platform was not asked for this one: what it was asked
            // for before still comes, at the display's frame.
        } else {
            slot.undrawn_pass_at = Some(Instant::now());
        }
        note_size(slot, &engine, &sys, false);

        let mut raw = match slot.surface.as_mut() {
            Some(surface) => {
                egui_winit::update_viewport_info(
                    &mut surface.info,
                    &slot.ctx,
                    &surface.window,
                    false,
                );
                let mut raw = surface.state.take_egui_input(&surface.window);
                raw.viewports.insert(ViewportId::ROOT, surface.info.clone());
                raw
            }
            None => {
                // No window: the scene is as large as it would be.
                let size = slot
                    .applied
                    .as_ref()
                    .map(|s| s.size)
                    .filter(|s| s[0] > 0.0 && s[1] > 0.0)
                    .map_or(config.size, |s| [s[0] as f32, s[1] as f32]);
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                    focused: false,
                    ..egui::RawInput::default()
                }
            }
        };
        raw.time = Some(began.duration_since(slot.started).as_secs_f64());

        IN_PASS.set(Some(slot.key));
        let output = match slot.view.as_mut() {
            None => slot.ctx.run_ui(raw, |ui| {
                // egui applies a change of zoom as the pass begins, so the
                // scene's units are known only now.
                note_safe_area(&mut slot.safe_area, ui.ctx().zoom_factor(), &engine);
                app.begin_pass();
                app.show(ui);
            }),
            Some(view) => {
                #[cfg(feature = "mcp")]
                app.time_window(view);
                #[cfg(feature = "mcp")]
                let before = view.stats().frames;
                let output = slot.ctx.run_ui(raw, |ui| {
                    view.show(ui);
                });
                #[cfg(feature = "mcp")]
                app.record_window_frames(slot.window, view, before);
                output
            }
        };
        IN_PASS.set(None);
        let egui::FullOutput {
            mut platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
        } = output;
        slot.pending.append(textures_delta);

        let Some(surface) = slot.surface.as_mut() else {
            surface::forget_freed(&mut slot.pending);
            surface::free_now(slot.painter.as_mut(), &mut slot.pending);
            return;
        };
        surface.info.events.clear();

        // egui's tree first, then the scene's, which hangs in it (§14).
        if let Some(mut root) = platform_output.accesskit_update.take() {
            // A screen reader says which window it is in by the title.
            let title = slot.applied.as_ref().map(|s| s.title.as_str());
            let id = egui::accesskit_root_id().accesskit_id();
            if let Some(title) = title.filter(|t| !t.is_empty())
                && let Some((_, node)) = root.nodes.iter_mut().find(|(n, _)| *n == id)
            {
                node.set_label(title);
            }
            let view = view_of_mut(&mut slot.view, app);
            let updates = view.graft_updates(root, &mut slot.tree_told);
            let again = crate::a11y_send::send(
                &mut surface.accesskit,
                updates,
                &mut slot.sent_root,
                &mut slot.tree_told,
            );
            if again {
                repaints.request(slot.key, Instant::now());
            }
        }
        // The clipboard is the platform's, which reads and writes the
        // system's only when asked. egui-winit's keeps a thread on the
        // window's own connection, which woke on every event it got.
        let clipboard = ljos_platform::Platform::of(&engine).clipboard();
        platform_output.commands.retain(|command| match command {
            egui::OutputCommand::CopyText(text) => {
                // As a copy in Qt, a write the system refuses is dropped.
                let _ = clipboard.set_text(ljos_platform::ClipboardMode::Clipboard, text);
                false
            }
            _ => true,
        });
        surface.state.handle_platform_output_with_event_loop(
            &surface.window,
            host.event_loop(),
            platform_output,
        );
        if let Some(out) = viewport_output.get(&ViewportId::ROOT) {
            egui_winit::process_viewport_commands(
                &slot.ctx,
                &mut surface.info,
                out.commands.iter().cloned(),
                &surface.window,
                &mut slot.actions,
            );
        }
        for action in slot.actions.drain(..) {
            let event = match action {
                egui_winit::ActionRequested::Cut => egui::Event::Cut,
                egui_winit::ActionRequested::Copy => egui::Event::Copy,
                egui_winit::ActionRequested::Paste => {
                    let text = ljos_platform::Platform::of(&engine)
                        .clipboard()
                        .text(ljos_platform::ClipboardMode::Clipboard);
                    match text.filter(|t| !t.is_empty()) {
                        Some(text) => egui::Event::Paste(text.replace("\r\n", "\n")),
                        None => continue,
                    }
                }
                // Pictures of a window are the development tools' to take.
                egui_winit::ActionRequested::Screenshot(_) => continue,
                // A hidden window shows nothing; the Engine's own dirty
                // state, not a widget, says when a frame is painted.
                egui_winit::ActionRequested::PaintWhileHidden => continue,
            };
            surface.state.egui_input_mut().events.push(event);
        }

        let Some(painter) = slot.painter.as_mut().filter(|_| paint) else {
            surface::forget_freed(&mut slot.pending);
            return;
        };
        let view = view_of(&slot.view, app);
        let clear = view.backdrop().unwrap_or(slot.clear);
        let wake = view.wakes_in();
        let now = Instant::now();
        // The root's always: its view is the application's. Another
        // window's only while a client records frames.
        #[cfg(feature = "mcp")]
        let measured = if slot.view.is_none() {
            app.inspected()
        } else {
            app.records_frames()
        };
        #[cfg(feature = "mcp")]
        let mut meter: Option<Meter> = None;
        // A program built without a GPU's painter has no other.
        #[cfg_attr(not(any(gl_painter, wgpu_painter)), allow(irrefutable_let_patterns))]
        let shown = if let Painter::Cpu(painter) = painter {
            // egui's pictures are never drawn: the scene is.
            slot.pending.clear();
            match view.scene().snapshot() {
                None => Shown::Nothing { lost: false },
                Some(snapshot) => {
                    let [r, g, b, a] = clear.to_array();
                    let clear = ljos_render::Rgba::from_premul(
                        f32::from(r) / 255.0,
                        f32::from(g) / 255.0,
                        f32::from(b) / 255.0,
                        f32::from(a) / 255.0,
                    );
                    if self.painter_automatic
                        && crate::cpu::leaves_out(snapshot, !shapes.is_empty(), clear)
                    {
                        // Not drawn: the window is drawn by GL in the next
                        // pass, which is the one told about.
                        self.to_gl = true;
                        repaints.request(slot.key, now);
                        return;
                    }
                    #[cfg(feature = "mcp")]
                    {
                        meter = measured.then(|| Meter::new(&slot.pending));
                    }
                    let mut warn = |what: String| engine.log(LogLevel::Warning, CATEGORY, what);
                    let drew = painter.draw(
                        snapshot,
                        pixels_per_point,
                        clear,
                        !shapes.is_empty(),
                        &surface.window,
                        &mut warn,
                    );
                    // An X server drops what is put in a window it has not
                    // mapped. It says so with a redraw, but one that may
                    // come together with a pass the scene asked for:
                    // nothing then tells that redraw from any other, and
                    // the window would stay black.
                    if matches!(drew, crate::cpu::Drew::Shown { .. }) && !surface.shown {
                        painter.forget();
                    }
                    match drew {
                        crate::cpu::Drew::Nothing => Shown::Nothing { lost: false },
                        crate::cpu::Drew::Lost => Shown::Nothing { lost: true },
                        crate::cpu::Drew::Shown { whole, steps } => Shown::Drawn {
                            part: !whole,
                            steps,
                        },
                    }
                }
            }
        } else {
            // Where a pass changed the picture is worked out for a painter
            // that draws all of it too while a client follows items in it.
            #[cfg(feature = "mcp")]
            let follows = slot.view.is_none() && app.watches_items();
            #[cfg(not(feature = "mcp"))]
            let follows = false;
            let px = surface.px();
            let change = if painter.wants_areas() || follows {
                slot.shown.change(&shapes, pixels_per_point, clear, px)
            } else {
                slot.shown
                    .whole_change(&shapes, pixels_per_point, clear, px)
            };
            #[cfg(feature = "mcp")]
            let changed = follows.then(|| change.boxes());
            let change = if painter.wants_areas() {
                change.with(painter.resampled(&shapes, &slot.pending, pixels_per_point))
            } else {
                change.whole()
            };
            let frame = painter.frame(change, &slot.pending, pixels_per_point);
            #[cfg(feature = "mcp")]
            {
                meter = measured.then(|| Meter::new(&slot.pending));
            }
            if frame == Frame::Nothing {
                painter.paint(
                    pixels_per_point,
                    clear,
                    &frame,
                    &[],
                    &mut slot.pending,
                    &surface.window,
                    color_space,
                );
                Shown::Nothing { lost: false }
            } else {
                let kept = slot.shown.keep(shapes, pixels_per_point, clear, px);
                painter.views_shown(kept);
                let shapes = if let Frame::Part(areas) = &frame {
                    let mut part = kept.to_vec();
                    present::clip_to(&mut part, areas, pixels_per_point);
                    painter.prepare(&part, pixels_per_point)
                } else {
                    painter.prepare(kept, pixels_per_point)
                };
                let primitives = present::tessellate(&slot.ctx, shapes, pixels_per_point);
                #[cfg(feature = "mcp")]
                if let Some(meter) = meter.as_mut() {
                    meter.built();
                }
                let steps = painter.paint(
                    pixels_per_point,
                    clear,
                    &frame,
                    &primitives,
                    &mut slot.pending,
                    &surface.window,
                    color_space,
                );
                // DebugView's numbers: a pass with no reading keeps the last.
                if let Some(scene) = steps.gpu_3d
                    && let Some(painter) = ljos_render::scene3d::painter()
                {
                    let post = steps.gpu_post.unwrap_or_default();
                    painter.set_gpu_seconds(
                        (scene + post).as_secs_f64(),
                        steps.gpu_post.map(|p| p.as_secs_f64()),
                    );
                }
                if steps.lost {
                    // Kept as shown by the pass that drew it, and it never
                    // was.
                    slot.shown.forget();
                }
                #[cfg(feature = "mcp")]
                if let Some(changed) = changed {
                    app.record_changed(&engine, changed.as_deref());
                }
                Shown::Drawn {
                    part: matches!(frame, Frame::Part(_)),
                    steps,
                }
            }
        };
        let swapped = matches!(&shown, Shown::Drawn { steps, .. } if !steps.lost);

        // Every painter's pass ends here, so that the inspector is told
        // of each the same way: a paint is a picture that reached the
        // window, once.
        #[cfg(feature = "mcp")]
        let asked = slot.asked.take();
        #[cfg(feature = "mcp")]
        if let Some(meter) = meter {
            use ljos_dev::mcp::Drawn;
            let (drawn, asked, steps) = match shown {
                Shown::Nothing { lost } => (
                    if lost { Drawn::Lost } else { Drawn::Unchanged },
                    None,
                    present::Steps::default(),
                ),
                Shown::Drawn { part, steps } => (
                    if steps.lost {
                        Drawn::Lost
                    } else if part {
                        Drawn::Part
                    } else {
                        Drawn::Whole
                    },
                    asked,
                    steps,
                ),
            };
            let report = meter.report(drawn, asked, steps);
            match slot.view {
                None => app.record_paint(&report),
                Some(_) => app.record_window_paint(slot.window, &report),
            }
        }
        if let Shown::Nothing { .. } = shown {
            if ahead {
                slot.drawn_ahead(now, false, wake);
            } else {
                slot.not_drawn(now, wake);
            }
            #[cfg(feature = "mcp")]
            if let Some(w) = self.wake.as_mut() {
                w.unchanged += 1;
            }
            return;
        }
        // The root's first frame is a step of the start-up whether or not
        // a client was inspecting then.
        #[cfg(feature = "mcp")]
        if slot.view.is_none() && !self.drawn_once {
            app.record_startup(ljos_dev::mcp::StartupStep::FirstFrame, self.began.elapsed());
        }
        show_when_drawn(host, surface, &mut slot.activate, screens_stale);
        // Said here, not when the state is next read: a first
        // `onFrameSwapped` that hides the window removes its surface
        // before then, and the application would never count as shown.
        self.shown_once = true;
        slot.swapped = swapped;
        if ahead {
            slot.drawn_ahead(Instant::now(), true, None);
        } else {
            slot.drawn(began, Instant::now());
        }
        #[cfg(feature = "mcp")]
        if let Some(w) = self.wake.as_mut() {
            w.drawn += 1;
        }
        if !std::mem::replace(&mut self.drawn_once, true) {
            self.heap_trim = Some(Instant::now() + HEAP_TRIM_AFTER);
        }
    }

    fn window_event(
        &mut self,
        host: &mut Control<'_>,
        id: WindowId,
        event: &WindowEvent,
        raw: Option<&RawEvent>,
    ) {
        let Some(i) = self.slot_of(id) else {
            return;
        };
        #[cfg(feature = "mcp")]
        if let Some(w) = self.wake.as_mut() {
            match event {
                // Not asked by the shell: the platform's own.
                WindowEvent::RedrawRequested if self.slots[i].redraw_asked.is_none() => {
                    w.redraws += 1;
                }
                WindowEvent::RedrawRequested => w.requested_redraws += 1,
                event if starts_input(event) => w.input += 1,
                _ => w.window += 1,
            }
        }
        let engine = Rc::clone(self.app.engine());
        let sys = WindowSystem::of(&engine);
        match event {
            WindowEvent::RedrawRequested => {
                self.slots[i].redraw_granted = true;
                return self.pass(host, i, true);
            }
            WindowEvent::CloseRequested => return self.close_requested(i, &engine, &sys),
            WindowEvent::Destroyed => return,
            _ => {}
        }
        let caps = host.capabilities();
        #[cfg(feature = "mcp")]
        if is_an_act(event) {
            self.app
                .record_startup(ljos_dev::mcp::StartupStep::FirstInput, self.began.elapsed());
        }
        let slot = &mut self.slots[i];
        if slot.blocked && starts_input(event) {
            return;
        }
        let Some(surface) = slot.surface.as_mut() else {
            return;
        };
        if slot.tree_told && matches!(event, WindowEvent::Focus(_)) {
            // The adapters before egui 0.37 could not take the window's
            // focus changing while the focus is in the scene's tree
            // (`LjosView::release_graft_focus`); those of 0.37 can, and the
            // release stays until a screen reader on a desktop has been
            // heard to do without it. The pass the change asks for says
            // where it is. An adapter that was not told the
            // trees has no focus to release, and must not hear of one
            // before it hears of them.
            let view = view_of_mut(&mut slot.view, &mut self.app);
            if let Some(release) = view.release_graft_focus() {
                surface.accesskit.update_if_active(|| release);
                slot.sent_root = None;
                self.repaints.request(slot.key, Instant::now());
            }
        }
        follow_modifiers(&mut slot.modifiers, event);
        if let WindowEvent::Key(key) = event
            && asks_paste(key, slot.modifiers, cfg!(target_os = "macos"))
        {
            // The press reaches the scene whatever the clipboard holds; the
            // text, when it holds some, is the engine's before the press
            // asks for it, as egui's paste event gives it under eframe.
            let text = ljos_platform::Platform::of(&engine)
                .clipboard()
                .text(ljos_platform::ClipboardMode::Clipboard);
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                ljos_quick::Clipboard::of(&engine).set_text(&engine, &text.replace("\r\n", "\n"));
            }
        }
        if let Some(raw) = raw {
            surface.accesskit.process_event(&surface.window, raw);
        }
        if let Some(raw) = raw
            && surface.state.on_window_event(&surface.window, raw).repaint
        {
            // The hold paces the passes egui asks for, until the scene's
            // next wish, which may be a long way off (a press waits for
            // its press-and-hold). What the platform said is heard now.
            slot.held = None;
            slot.heard |= shows_an_act(event);
            self.repaints.request(slot.key, Instant::now());
        }
        match *event {
            WindowEvent::Resized { .. } => {
                slot.shown.forget();
                if let Some(Painter::Cpu(painter)) = slot.painter.as_mut() {
                    painter.owe_frame();
                }
                slot.held = None;
                note_size(slot, &engine, &sys, false);
                note_state(slot, &engine, &sys);
                self.repaints.request(slot.key, Instant::now());
                self.screens_stale = true;
            }
            WindowEvent::Moved { x, y } if caps.window_position => {
                let scale = surface.window.scale_factor();
                let at = [
                    (f64::from(x) / scale).round(),
                    (f64::from(y) / scale).round(),
                ];
                if slot.told_pos != Some(at) {
                    slot.told_pos = Some(at);
                    if let Some(win) = slot.window {
                        sys.moved(&engine, win, at);
                    }
                }
                self.screens_stale = true;
            }
            WindowEvent::Focus(focused) => {
                note_state(slot, &engine, &sys);
                self.screens_stale = true;
                if !focused {
                    // The window that gets the focus hears of it next:
                    // this one is told now, with what was typed into it
                    // until here, so that no two windows are the active
                    // one in between. The picture follows.
                    let key = slot.key;
                    self.pass(host, i, false);
                    self.repaints.request(key, Instant::now());
                }
            }
            WindowEvent::Occluded(hidden) => {
                slot.occluded = hidden;
                surface.info.occluded = Some(hidden);
                slot.forget_shown();
                note_state(slot, &engine, &sys);
                self.repaints.request(slot.key, Instant::now());
            }
            // The safe area is the engine's one, so the root window's title
            // bar is the one that sets it (#731). The insets are kept in
            // points at the scale they were measured with; the next pass
            // gives them in the scene's units, which the zoom scales too.
            WindowEvent::Insets(insets) if slot.view.is_none() => {
                let scale = surface.window.scale_factor();
                slot.safe_area = Some((insets.safe_area().map(|n| n / scale), None));
                self.repaints.request(slot.key, Instant::now());
            }
            _ => {}
        }
    }

    /// The user asked for window `i` to be closed.
    fn close_requested(&mut self, i: usize, engine: &Engine, sys: &WindowSystem) {
        let slot = &self.slots[i];
        if slot.blocked {
            return;
        }
        match slot.window {
            // The window says whether it closes (`closing`), and hides
            // itself when it does.
            Some(win) => {
                sys.request_close(engine, win);
            }
            None => {
                self.root_closed = true;
                self.needs_sync.set(true);
            }
        }
    }

    fn accesskit_event(&mut self, event: accesskit_winit::Event) {
        let Some(slot) = self.slots.iter_mut().find(|s| {
            s.surface
                .as_ref()
                .is_some_and(|s| s.window.id() == event.window_id)
        }) else {
            return;
        };
        if hear_accessibility(slot, event.window_event) {
            self.repaints.request(slot.key, Instant::now());
        }
    }

    /// A context or a waker asked for a pass.
    fn repaint_asked(&mut self, key: u64, when: Instant, pass: Option<u64>, at_once: bool) {
        let Some(slot) = self.slots.iter().find(|s| s.key == key) else {
            return;
        };
        // A pass that ran since answered it, unless it was asked while
        // that pass ran.
        let now = slot.ctx.cumulative_pass_nr_for(ViewportId::ROOT);
        if pass.is_none_or(|pass| now == pass || now == pass + 1) {
            self.asked(key, when, at_once);
        }
    }

    /// Window `key` is to run a pass at `when`.
    fn asked(&mut self, key: u64, when: Instant, at_once: bool) {
        let Some(slot) = self.slots.iter_mut().find(|s| s.key == key) else {
            return;
        };
        if at_once && slot.is_root() && self.app.take_edited() {
            // A save of the application's QML, which the pass applies: the
            // developer's act, shown as a key is.
            slot.heard_act();
        } else if at_once {
            slot.asked_at_once();
        }
        #[cfg(feature = "mcp")]
        {
            slot.asked = earlier(slot.asked, Some(when));
        }
        let when = slot.wake_for(Instant::now(), when);
        self.repaints.request(key, when);
    }

    /// The displays, and which of them each window is on.
    fn read_screens(&mut self, host: &Control<'_>, engine: &Engine, sys: &WindowSystem) {
        let screens = host.screens();
        if !screens.is_empty() && screens != self.screens {
            let specs: Vec<ScreenSpec> = screens.iter().map(screen_spec).collect();
            sys.set_screens(engine, &specs);
            self.screens = screens;
            for slot in &mut self.slots {
                slot.screen = None;
            }
        }
        let Self {
            app,
            slots,
            screens,
            ..
        } = self;
        for slot in slots {
            let Some(on) = slot.surface.as_ref().and_then(|s| host.screen_of(s.id)) else {
                continue;
            };
            let index = screens
                .iter()
                .position(|s| s.name == on.name && s.position == on.position)
                .unwrap_or(0);
            if slot.screen != Some(index) {
                slot.screen = Some(index);
                if let Some(win) = slot.window {
                    sys.set_window_screen(engine, win, index);
                }
            }
            if let Some(hz) = on.refresh_hz
                && slot.refresh != Some(hz)
            {
                slot.refresh = Some(hz);
                // Animations step, and a frame may spend on creating
                // items, as often as the display shows one.
                #[cfg(feature = "mcp")]
                if slot.is_root() {
                    app.set_frame_budget(slot.frame_interval());
                }
                let view = view_of_mut(&mut slot.view, app);
                view.set_refresh_rate(hz);
            }
        }
    }

    /// What the windows asked for that is no property.
    fn serve_requests(&mut self, host: &mut Control<'_>, sys: &WindowSystem) {
        let engine = Rc::clone(self.app.engine());
        let plain = self.plain_root_window(&engine, sys, 0);
        for (win, request) in sys.take_requests() {
            let slot = if plain == Some(win) {
                Some(&mut self.slots[0])
            } else {
                self.slots.iter_mut().find(|s| s.window == Some(win))
            };
            let Some(slot) = slot else {
                continue;
            };
            let Some(surface) = slot.surface.as_ref() else {
                continue;
            };
            match request {
                WindowRequest::Activate if surface.shown => {
                    host.change_window(surface.id, WindowChange::Activate);
                }
                WindowRequest::Activate => slot.activate = true,
                WindowRequest::Alert => host.change_window(surface.id, WindowChange::Alert),
                // As a redraw the platform asks for: the picture is drawn
                // whole, once, when the window may draw.
                WindowRequest::Update => {
                    slot.asked_at_once();
                    slot.forget_shown();
                    self.repaints.request(slot.key, Instant::now());
                }
                // No desktop host restacks a window.
                WindowRequest::Raise | WindowRequest::Lower => {}
                WindowRequest::StartMove => host.change_window(surface.id, WindowChange::StartMove),
                WindowRequest::StartResize(edges) => {
                    host.change_window(surface.id, WindowChange::StartResize(resize_edge(edges)));
                }
                WindowRequest::TitleBarDoubleClick => {
                    host.change_window(surface.id, WindowChange::TitleBarDoubleClick);
                }
            }
        }
    }

    fn application_state(&self) -> ApplicationState {
        let shown = self
            .slots
            .iter()
            .any(|s| s.surface.as_ref().is_some_and(|s| s.shown));
        match self.app_state {
            _ if !shown && self.shown_once => ApplicationState::Hidden,
            AppState::Active => ApplicationState::Active,
            AppState::Inactive => ApplicationState::Inactive,
            AppState::Hidden => ApplicationState::Hidden,
            AppState::Suspended => ApplicationState::Suspended,
        }
    }

    fn end(&mut self, host: &mut Control<'_>) {
        self.exiting = true;
        self.exit.set(self.app.end());
        host.exit();
    }

    /// The application ends when it says so (`Qt.quit()`), and when its
    /// last window was closed unless it keeps running without one
    /// (`Qt.application.quitOnLastWindowClosed`). A window that is only
    /// hidden ends nothing.
    fn should_exit(&mut self, engine: &Engine, sys: &WindowSystem) -> bool {
        if engine.quit_requested() {
            return true;
        }
        let closed = sys.closed_count() + u64::from(self.root_closed);
        if closed == self.closes_seen {
            return false;
        }
        self.closes_seen = closed;
        let root_shown = self.slots[0].window.is_none()
            && !self.root_closed
            && self
                .plain_root_window(engine, sys, 0)
                .and_then(|w| sys.spec(engine, w))
                .is_none_or(|s| s.visible);
        let any_shown = sys
            .windows(engine)
            .iter()
            .any(|w| sys.spec(engine, *w).is_some_and(|s| s.visible));
        !root_shown && !any_shown && ljos_controls::quit_on_last_window_closed(engine)
    }

    /// The user opened the application again. A root that is an item
    /// and was closed has no window the application could show: it is
    /// shown again.
    fn reopened(&mut self, has_visible_windows: bool) {
        if self.root_closed && !has_visible_windows {
            self.root_closed = false;
            self.needs_sync.set(true);
        }
        ljos_controls::application_reopened(self.app.engine(), has_visible_windows);
    }

    /// Asks the platform to let the windows draw whose time has come, and
    /// runs the passes of those that cannot be seen. At the start of a
    /// turn (`early`) it only asks: asked then, the platform lets the
    /// window draw later in the same turn, after the turn's input; asked
    /// at its end, it took a turn of its own to hear yes, each frame. What
    /// it would run itself waits for the end of the turn, for the input.
    fn schedule(&mut self, host: &mut Control<'_>, now: Instant, early: bool) {
        let mut draw = Vec::new();
        for key in self.repaints.take_due(now) {
            let Some(i) = self.slots.iter().position(|s| s.key == key) else {
                continue;
            };
            let slot = &mut self.slots[i];
            let held = slot.held.filter(|t| *t > now);
            match (slot.surface.as_ref(), held) {
                // What the user did is shown at the display's next frame,
                // not at the one after (`Slot::draws_ahead`).
                (Some(_), _) if slot.draws_ahead() => {
                    if early {
                        self.repaints.request(key, now);
                    } else {
                        slot.drawing_ahead = true;
                        draw.push(i);
                    }
                }
                // The display would have held a drawn frame this long.
                (Some(_), Some(until)) if !slot.out_of_sight() => self.repaints.request(key, until),
                (Some(_), _) if early && !slot.out_of_sight() && slot.redraw_granted => {
                    self.repaints.request(key, now);
                }
                // The platform would answer at once: it is not asked.
                (Some(_), _) if !slot.out_of_sight() && slot.redraw_granted => {
                    slot.redraw_asked.get_or_insert(now);
                    draw.push(i);
                }
                (Some(surface), _) if !slot.out_of_sight() => {
                    host.request_redraw(surface.id);
                    slot.redraw_asked.get_or_insert(now);
                    #[cfg(feature = "mcp")]
                    if let Some(w) = self.wake.as_mut() {
                        w.redraws_asked += 1;
                    }
                }
                (Some(_), _) => slot.want_undrawn_pass(now),
                // The root's scene runs without a window: it is where
                // the timers and the messages are.
                (None, _) if slot.is_root() => slot.want_undrawn_pass(now),
                // Another window's scene waits until it is shown.
                (None, _) => {}
            }
        }
        if early {
            return;
        }
        let mut due = Vec::new();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if !slot.stalled && slot.redraw_asked.is_some_and(|t| now >= t + STALL) {
                // The request stays with the platform: when the window
                // can be seen again it is drawn, and no longer stalled.
                slot.stalled = true;
                // A window with no picture yet is not on the screen, so it
                // cannot be out of sight: nothing else says why it is blank.
                if slot.surface.as_ref().is_some_and(|s| !s.shown) {
                    self.app.engine().log(
                        LogLevel::Info,
                        CATEGORY,
                        format!(
                            "the platform has not let a new window draw its first \
                             picture in {} ms",
                            STALL.as_millis()
                        ),
                    );
                }
                slot.want_undrawn_pass(now);
            }
            if slot.undrawn_pass_due.is_some_and(|t| t <= now) {
                slot.undrawn_pass_due = None;
                due.push(i);
            }
        }
        for i in draw {
            self.pass(host, i, true);
        }
        for i in due {
            self.pass(host, i, false);
        }
    }

    /// When the loop has to wake by itself.
    fn next_wake(&self) -> Option<Instant> {
        let mut next = earlier(self.repaints.next(), self.heap_trim);
        for slot in &self.slots {
            let stall = slot
                .redraw_asked
                .filter(|_| !slot.stalled)
                .map(|t| t + STALL);
            for t in [slot.size_check, slot.undrawn_pass_due, stall] {
                next = earlier(next, t);
            }
        }
        #[cfg(feature = "mcp")]
        {
            next = earlier(next, self.resize_due);
        }
        next
    }

    /// Gives the platform the icons the application changed since they
    /// were last given: its own, and each open window's.
    fn show_icons(&mut self, host: &mut Control<'_>, engine: &Engine) {
        let platform = ljos_platform::Platform::of(engine);
        let changed = platform.icons_changed();
        if changed != self.icons_shown {
            self.icons_shown = changed;
            let icon = platform.application_icon().map(|i| host_icon(&i));
            host.set_application_icon(icon.as_ref());
        }
        for slot in &mut self.slots {
            if let Some(surface) = &slot.surface
                && slot.told_icons != changed
            {
                slot.told_icons = changed;
                let icon = platform.window_icon(slot.window).map(|i| host_icon(&i));
                host.change_window(surface.id, WindowChange::Icon(icon));
            }
        }
    }

    fn unsettled(&self) -> bool {
        self.needs_sync.get() || self.app.view().scene().root() != self.last_root
    }

    /// Everything that waited was delivered: the bookkeeping, and then
    /// the loop sleeps until the time given to the host.
    fn settle(&mut self, host: &mut Control<'_>) {
        if self.exiting {
            return;
        }
        // First: what they change is synced and asks for its pass below.
        self.app.take_answers();
        let engine = Rc::clone(self.app.engine());
        let sys = WindowSystem::of(&engine);
        // What the window system draws behind a window; nothing happens
        // unless that changed.
        let caps = host.capabilities();
        sys.set_backdrop_support(
            &engine,
            ljos_controls::BackdropSupport {
                blur: caps.blur_backdrop,
                glass: caps.glass_backdrop,
            },
        );
        let mut last = None;
        for _ in 0..ROUNDS {
            if self.unsettled() {
                self.sync(host, &engine, &sys);
                if self.exiting {
                    return;
                }
            }
            if std::mem::take(&mut self.screens_stale) {
                self.read_screens(host, &engine, &sys);
            }
            self.show_icons(host, &engine);
            self.serve_requests(host, &sys);
            #[cfg(feature = "mcp")]
            self.serve_resize(host, &engine, &sys);
            let now = Instant::now();
            last = Some(now);
            for slot in &mut self.slots {
                if slot.size_check.is_some_and(|t| t <= now) {
                    slot.size_check = None;
                    if note_size(slot, &engine, &sys, true) {
                        self.repaints.request(slot.key, now);
                    }
                }
            }
            // The pass at the size there is answers the agent that waits.
            #[cfg(feature = "mcp")]
            if self.resize_due.is_some_and(|t| t <= now)
                && let Some(slot) = self.slots.iter().find(|s| s.is_root())
            {
                self.repaints.request(slot.key, now);
            }
            sys.set_application_state(&engine, self.application_state());
            if self.should_exit(&engine, &sys) {
                self.end(host);
                return;
            }
            self.schedule(host, now, false);
            // A pass that was due ran just now, and what it ran may have
            // asked for the end (a timer's `Qt.quit()`, a message). Nothing
            // else wakes a window at rest to look.
            if self.should_exit(&engine, &sys) {
                self.end(host);
                return;
            }
            if !self.unsettled() {
                break;
            }
        }
        // Once, after the first frame is shown: the first click then runs
        // its handler and not the start of the JS host too.
        if self.drawn_once && !self.scripts_prepared {
            self.scripts_prepared = true;
            engine.prepare_scripts();
        }
        self.trim_heap_when_done(&engine);
        // The last round's time: what ran since is too short to matter
        // to a rest of seconds, and a pass reads no clock it need not.
        self.collect_scripts_when_resting(&engine, last.unwrap_or_else(Instant::now));
        let mut next = earlier(self.next_wake(), self.collect.next());
        if self.unsettled() {
            // Applying what the windows want keeps changing what they
            // want. Not in a spin: at the pace of the display.
            next = earlier(next, Some(Instant::now() + HEARTBEAT));
        }
        #[cfg(feature = "mcp")]
        self.record_rest(next);
        if let Some(drags) = self.drags.borrow_mut().as_mut() {
            let left = Instant::now() + DRAGS_LEFT_TO_THE_LOOP;
            let soon = next.is_some_and(|t| t <= left);
            let framed = self
                .slots
                .iter()
                .any(|s| s.redraw_asked.is_some() && !s.stalled);
            if framed && !soon {
                // A frame the display may withhold is no wake of the
                // loop's own: the loop wakes by then anyway, so a drag
                // is heard as soon as the thread would hear it. A frame
                // that comes first sets this wake again, and it never
                // fires while the display keeps its pace.
                next = Some(left);
            }
            drags.loop_wakes_soon(soon || framed);
        }
        host.wake_at(next);
    }

    /// Start-up, a burst of picture loads and a page of objects going
    /// free most of what they used (the GPU driver's shader compiles, QML
    /// being loaded, pictures being decoded, the objects and bindings of a
    /// page a `StackView` replaced), but glibc keeps freed memory inside
    /// its heaps. A while after each is over, it is given back. Each is an
    /// event: an application that sits idle, or animates, trims nothing
    /// more.
    fn trim_heap_when_done(&mut self, engine: &Engine) {
        let loading = ljos_quick::ImageStore::of(engine).pending() > 0;
        if std::mem::replace(&mut self.loading, loading) && !loading {
            self.heap_trim = Some(Instant::now() + HEAP_TRIM_AFTER);
        }
        let objects = engine.object_count();
        if self.objects_high.fell(objects, OBJECTS_GONE_BEFORE_TRIM) {
            // Pushed back while more go: one trim after the last.
            self.objects_high.reset(objects);
            self.heap_trim = Some(Instant::now() + HEAP_TRIM_AFTER);
        }
        if loading {
            // Not in the middle of a burst: its pictures reuse the room.
            self.heap_trim = self.heap_trim.map(|_| Instant::now() + HEAP_TRIM_AFTER);
        }
        if self.heap_trim.is_some_and(|t| t <= Instant::now()) {
            self.heap_trim = None;
            // Start-up is over and the window idle: what a first scroll
            // would otherwise compile is compiled now.
            for painter in self.slots.iter_mut().filter_map(|s| s.painter.as_mut()) {
                painter.warm();
            }
            crate::give_back_freed_heap();
        }
    }

    /// QuickJS collects by itself only after the heap grew by megabytes,
    /// and an application that then rests keeps all of it. What a burst
    /// of work left behind is collected once the loop has rested a while
    /// instead, and only once it grew: a collection walks the whole
    /// script heap, so it is not done at every rest of a scroll, and a
    /// loop whose scripts made nothing to collect is not woken for one.
    fn collect_scripts_when_resting(&mut self, engine: &Engine, now: Instant) {
        let soon = now + REST_BEFORE_COLLECTING;
        let busy = self.unsettled() || self.next_wake().is_some_and(|t| t < soon);
        let wanted = engine.wants_idle_collect();
        if self
            .collect
            .settled(busy, wanted, now, REST_BEFORE_COLLECTING)
        {
            engine.collect_if_idle();
        }
    }

    /// The loop ends. What draws goes while the display is still there.
    fn shut_down(&mut self) {
        self.exiting = true;
        // Before the loop lets its display go: the thread reads from it.
        let drags = self.drags.borrow_mut().take();
        if let Some(drags) = drags {
            drags.stop();
        }
        for slot in &mut self.slots {
            slot.surface = None;
            slot.painter = None;
        }
        self.gpu = None;
        self.starting = None;
    }
}

impl<M: Send + 'static> HostApp<WinitHost<ShellEvent>> for Desktop<M> {
    fn event(&mut self, host: &mut Control<'_>, event: Event<'_, RawEvent, ShellEvent>) {
        match event {
            Event::SurfaceCreated => {
                self.live = true;
                self.needs_sync.set(true);
                self.screens_stale = true;
            }
            Event::SurfaceDestroyed => {
                self.live = false;
                let mut hid = false;
                for i in 0..self.slots.len() {
                    hid |= self.take_down(host, i);
                }
                if hid {
                    crate::give_back_freed_heap();
                }
            }
            Event::Window { id, event, raw } => self.window_event(host, id, &event, raw),
            Event::AppState(state) => self.app_state = state,
            Event::User(ShellEvent::Repaint {
                slot,
                when,
                pass,
                at_once,
            }) => {
                #[cfg(feature = "mcp")]
                self.note_wake(|w| w.posted += 1);
                self.repaint_asked(slot, when, pass, at_once);
                // A message that finds the window's frame due asks for it
                // now, as a deadline's wake does: the platform's yes comes
                // later in this turn, not in a turn of its own.
                if !self.exiting && !self.unsettled() {
                    self.schedule(host, Instant::now(), true);
                }
            }
            Event::User(ShellEvent::AccessKit(event)) => {
                #[cfg(feature = "mcp")]
                self.note_wake(|w| w.accessibility += 1);
                self.accesskit_event(event);
            }
            Event::User(ShellEvent::Drag(step)) => self.drag_step(step),
            Event::Reopen {
                has_visible_windows,
            } => self.reopened(has_visible_windows),
            Event::AboutToWait => {
                #[cfg(feature = "mcp")]
                {
                    let dirty = self.needs_sync.get();
                    self.note_wake(|w| w.dirty = dirty);
                }
                if let Some(drags) = self.drags.borrow_mut().as_mut() {
                    drags.dispatch();
                }
                self.drag_out_settle();
                self.settle(host);
                #[cfg(feature = "mcp")]
                self.end_wake();
            }
            Event::Exiting => self.shut_down(),
            Event::MemoryPressure => self.trim(),
            // Each is followed by `AboutToWait`, which looks at everything.
            Event::Wake => {
                #[cfg(feature = "mcp")]
                self.note_wake(|w| w.deadline = true);
                if !self.exiting && !self.unsettled() {
                    self.schedule(host, Instant::now(), true);
                }
            }
            Event::User(ShellEvent::Wake) => {
                #[cfg(feature = "mcp")]
                self.note_wake(|w| w.posted += 1);
            }
            Event::OpenUrl(url) | Event::User(ShellEvent::OpenUrl(url)) => {
                // A link the system opened the application at goes to the
                // router that takes it; the rest are another application's.
                crate::open_url(self.app.engine(), &url);
                if !self.exiting {
                    self.schedule(host, Instant::now(), true);
                }
            }
            Event::SaveState => {}
        }
    }
}

/// The application before and after the loop's first turn. It is built in
/// that turn, once the platform has said which displays there are, so that
/// a window reads the display it will be shown on as it is made, as in Qt:
/// winit names the displays only to a running loop.
struct Launch<M> {
    build: Option<Build<M>>,
    desktop: Option<Desktop<M>>,
    failure: Rc<RefCell<Option<ShellError>>>,
}

type Build<M> = Box<dyn FnOnce(&Control<'_>) -> Result<Desktop<M>, ShellError>>;

impl<M: Send + 'static> HostApp<WinitHost<ShellEvent>> for Launch<M> {
    fn event(&mut self, host: &mut Control<'_>, event: Event<'_, RawEvent, ShellEvent>) {
        if let Some(build) = self.build.take() {
            match build(host) {
                Ok(desktop) => self.desktop = Some(desktop),
                Err(error) => {
                    *self.failure.borrow_mut() = Some(error);
                    host.exit();
                }
            }
        }
        if let Some(desktop) = &mut self.desktop {
            desktop.event(host, event);
        }
    }
}

/// [`crate::run`].
pub(crate) fn run<M: Send + 'static>(
    mut config: ShellConfig,
    setup: impl FnOnce(&mut Setup<'_, M>) -> Result<ObjectId, SetupError> + 'static,
) -> Result<Exit, ShellError> {
    #[cfg(feature = "mcp")]
    let began = Instant::now();
    // Only with the system's fonts: the bundled ones have none of the
    // desktop's families.
    let desktop_font = config
        .system_fonts
        .then(crate::desktop_font::Reading::start);
    // The application menu on macOS is the shell's (src/appkit_menu.rs).
    let prefers_x11 = crate::platform::prefers_x11(
        config.prefer_x11,
        std::env::var("LJOS_PREFER_X11").ok().as_deref(),
    );
    let host = WinitHost::<ShellEvent>::with_options(prefers_x11, true)?;
    let plain_frames = host.draws_plain_frames();
    let proxy: Proxy = Arc::new(Mutex::new(host.proxy()));
    // Before the drivers start: a process that hands its links over to
    // the application's instance has nothing more to do.
    let _instance = match &config.single_instance {
        Some(id) => {
            let deliver: crate::instance::Deliver = {
                let proxy = Arc::clone(&proxy);
                Box::new(move |url| {
                    // An error is a loop that has ended.
                    let _ = crate::lock(&proxy).send_event(ShellEvent::OpenUrl(url));
                })
            };
            match crate::instance::claim(id, &config.open_urls, deliver)
                .map_err(|e| ShellError::Instance(e.to_string()))?
            {
                crate::instance::Claimed::HandedOver => return Ok(Exit::default()),
                crate::instance::Claimed::First(served) => served,
            }
        }
        None => None,
    };
    // The drivers start while the application is built.
    // A window that can be seen through is not chosen for the
    // processor: its pixels have no alpha.
    let opaque = config.background.to_rgba8()[3] == 255;
    let chosen = surface::Chosen::from_env(
        std::env::var("LJOS_PAINTER").ok().as_deref(),
        config.drawn_on_processor,
        surface::Built::HERE,
        || opaque && only_software(&host.display_handle()),
    );
    let starting = Starting::start(host.display_handle(), chosen);
    use_fonts(&config, desktop_font);
    let ctx = new_context(0, &proxy);
    let display = if host.is_wayland() {
        crate::platform::Display::Wayland
    } else {
        crate::platform::Display::Other
    };
    let handle = host.display_handle();
    let failure = Rc::new(RefCell::new(None));
    let exit = Rc::new(Cell::new(Exit::default()));
    let build = {
        let failure = Rc::clone(&failure);
        let exit = Rc::clone(&exit);
        move |host: &Control<'_>| -> Result<Desktop<M>, ShellError> {
            // True from the start: the first turn of the loop opens the windows.
            let needs_sync = Rc::new(Cell::new(true));
            let screens = host.screens();
            let hosting = Hosting {
                display,
                tree: Some(tree_id(0)),
                wake: waker(0, &proxy),
                answers: Some({
                    let proxy = Arc::clone(&proxy);
                    // Fails only when the loop has ended.
                    Arc::new(move || drop(crate::lock(&proxy).send_event(ShellEvent::Wake)))
                }),
                changed: Some({
                    let needs_sync = Rc::clone(&needs_sync);
                    Box::new(move || needs_sync.set(true))
                }),
                screens: screens.iter().map(screen_spec).collect(),
            };
            #[cfg_attr(not(feature = "mcp"), allow(unused_mut))]
            let mut app =
                ShellApp::hosted(&ctx, &config, Arc::new(SystemClock::new()), setup, hosting)?;
            if chosen.automatic {
                app.engine().log(
                    LogLevel::Info,
                    CATEGORY,
                    "drawn on the processor: EGL would draw in software",
                );
            }
            if let Some(said) = chosen.not_built_said() {
                app.engine().log(LogLevel::Warning, CATEGORY, said);
            }
            if let Some(said) = crate::platform::x11_not_built_said(prefers_x11) {
                app.engine().log(LogLevel::Warning, CATEGORY, said);
            }
            crate::color_space::settle(
                &mut config,
                std::env::var(crate::color_space::VAR).ok().as_deref(),
                |unknown| app.engine().log(LogLevel::Warning, CATEGORY, unknown),
            );
            #[cfg(feature = "mcp")]
            app.record_startup(ljos_dev::mcp::StartupStep::Built, began.elapsed());
            for url in &config.open_urls {
                crate::open_url(app.engine(), url);
            }
            let mut desktop = Desktop::new(app, config, ctx, proxy, needs_sync, failure, starting);
            // The engine has these already; the first settle reads them again
            // only for which display each window lands on.
            desktop.screens = screens;
            desktop.exit = exit;
            desktop.plain_frames = plain_frames;
            #[cfg(feature = "mcp")]
            {
                desktop.began = began;
            }
            *desktop.drags.borrow_mut() = drags::Drags::start(&handle, {
                let proxy = Arc::clone(&desktop.proxy);
                Arc::new(move |step| {
                    let proxy = crate::lock(&proxy);
                    // An error is a loop that has ended, and the drag with it.
                    let _ = proxy.send_event(ShellEvent::Drag(step));
                })
            });
            // What follows drags in carries them out too.
            let follows = desktop.drags.borrow().is_some();
            if !follows && wayland_drag::is_wayland(&handle) {
                crate::platform::note_no_wayland_drops(desktop.app.engine());
            }
            if follows {
                let drag_out = Rc::new(drags::DragOut::new(Rc::clone(&desktop.drags)));
                ljos_platform::Platform::of(desktop.app.engine())
                    .set_drag_out(Some(
                        Rc::clone(&drag_out) as Rc<dyn ljos_platform::DragOutService>
                    ));
                desktop.drag_out = Some(drag_out);
            }
            Ok(desktop)
        }
    };
    host.run(Launch::<M> {
        build: Some(Box::new(build)),
        desktop: None,
        failure: Rc::clone(&failure),
    })?;
    match failure.borrow_mut().take() {
        Some(error) => Err(error),
        None => Ok(exit.get()),
    }
}

/// Before `setup`: bindings may measure text while the root is being
/// built. They wait for the fonts; making the engine and registering its
/// types do not. `desktop_font` was started as early as could be.
pub(crate) fn use_fonts(config: &ShellConfig, desktop_font: Option<crate::desktop_font::Reading>) {
    match config
        .system_fonts
        .then(crate::system_fonts::take)
        .flatten()
    {
        Some(reading) => ljos_quick::set_text_engine_later(reading),
        None if config.system_fonts => {
            ljos_quick::set_text_engine(ljos_quick::TextEngine::with_system_fonts());
        }
        None => crate::system_fonts::forget(),
    }
    // Before the engine is built: `font` defaults to it everywhere.
    if let Some(font) = desktop_font {
        font.apply();
    }
}

/// `edges` is one edge or a corner; `ResizeEdges::from_qt` refused the rest.
fn resize_edge(edges: ResizeEdges) -> ResizeEdge {
    match (edges.top, edges.bottom, edges.left, edges.right) {
        (true, _, true, _) => ResizeEdge::NorthWest,
        (true, _, _, true) => ResizeEdge::NorthEast,
        (true, ..) => ResizeEdge::North,
        (_, true, true, _) => ResizeEdge::SouthWest,
        (_, true, _, true) => ResizeEdge::SouthEast,
        (_, true, ..) => ResizeEdge::South,
        (_, _, true, _) => ResizeEdge::West,
        _ => ResizeEdge::East,
    }
}

/// Whether EGL would offer only a software rasteriser
/// ([`crate::software`]); never where there is no EGL.
fn only_software(display: &egui_winit::winit::event_loop::OwnedDisplayHandle) -> bool {
    #[cfg(gl_painter)]
    return crate::software::only_software(display);
    #[cfg(not(gl_painter))]
    {
        let _ = display;
        false
    }
}

/// What [`Desktop::add_slot`] does about a window no view could be made
/// for. Apart from the desktop, which takes an event loop to make.
fn not_added(
    engine: &Engine,
    refused: &mut Vec<ObjectId>,
    win: ObjectId,
    why: &dyn std::fmt::Display,
) {
    say_not_shown(engine, why);
    refused.push(win);
    RootSwaps::of(engine).refuses(engine, win);
}

/// What [`Desktop::fail`] does about a window other than the root's that
/// the platform refused. Apart from the desktop, as [`not_added`] is.
fn left_out(
    engine: &Engine,
    broken: &mut bool,
    win: Option<ObjectId>,
    why: &dyn std::fmt::Display,
) {
    *broken = true;
    say_not_shown(engine, why);
    if let Some(win) = win {
        RootSwaps::of(engine).refuses(engine, win);
    }
}

fn say_not_shown(engine: &Engine, why: &dyn std::fmt::Display) {
    engine.log(
        LogLevel::Warning,
        CATEGORY,
        format!("a window cannot be shown: {why}"),
    );
}

/// Says what draws a window GL was asked for, and why GL does not.
fn log_gl_refused(engine: &Engine, painter: &Painter, why: &str) {
    let draws = if painter.draws_scene() {
        "on the processor"
    } else {
        "with wgpu"
    };
    engine.log(
        LogLevel::Warning,
        CATEGORY,
        format!("drawing {draws}: GL could not be had ({why})"),
    );
}

/// Sends every texture a window's view draws with whole in the next pass,
/// for a painter that has none of them, as one that takes over from the
/// processor: the processor took every texture egui sent and dropped it.
/// Both egui's font atlas and the renderer's own textures, made in passes
/// before the window was drawn on the processor, are sent again.
fn resend_textures(ctx: &egui::Context, view: &mut LjosView) {
    resend_font_atlas(ctx);
    view.forget_uploads();
}

/// Makes egui's font atlas again, so that it is sent whole with the next
/// pass: a painter that was not given it, as one that drew on the
/// processor was not, has none. egui makes its fonts again when how a
/// missing glyph is drawn changes; it is changed and changed back.
fn resend_font_atlas(ctx: &egui::Context) {
    use egui::epaint::text::MissingGlyphPolicy;
    let policy = ctx.missing_glyph_policy();
    let other = match policy {
        MissingGlyphPolicy::Tofu => MissingGlyphPolicy::Panic,
        _ => MissingGlyphPolicy::Tofu,
    };
    ctx.set_missing_glyph_policy(other);
    ctx.set_missing_glyph_policy(policy);
}

/// What an assistive technology said to window `slot`; whether it wants
/// a pass.
fn hear_accessibility(slot: &mut Slot, event: accesskit_winit::WindowEvent) -> bool {
    match event {
        accesskit_winit::WindowEvent::InitialTreeRequested => {
            slot.ctx.enable_accesskit();
            slot.tree_told = false;
            slot.sent_root = None;
        }
        accesskit_winit::WindowEvent::ActionRequested(request) => {
            if let Some(surface) = slot.surface.as_mut() {
                // egui hands it to the widget it is for, or the scene to
                // its item, in the next pass.
                surface
                    .state
                    .egui_input_mut()
                    .events
                    .push(egui::Event::AccessKitActionRequest(request));
            }
        }
        accesskit_winit::WindowEvent::AccessibilityDeactivated => {
            slot.ctx.disable_accesskit();
            slot.tree_told = false;
            slot.sent_root = None;
            return false;
        }
    }
    // Input as a key is: with a field's cursor blinking, a value set
    // through the accessibility bus waited for the blink, and the tool
    // that set it read the old one back.
    slot.heard_input();
    true
}

#[cfg(test)]
mod tests {
    use ljos_host::{ButtonState, PointerKind};

    use super::*;

    /// After [`resend_textures`], the next pass sends whole every texture
    /// it draws from, and egui's font atlas, though the painter before took
    /// and dropped all the earlier ones (#1077).
    #[test]
    fn a_painter_taking_over_from_the_processor_is_sent_every_texture() {
        use std::collections::HashSet;

        let engine = Rc::new(Engine::new());
        ljos_quick::register(&engine);
        let root = engine
            .create_native(ljos_quick::Item::default(), None)
            .unwrap();
        engine.complete(root).unwrap();
        let text = engine
            .create_native(ljos_quick::Text::default(), Some(root))
            .unwrap();
        ljos_quick::add_data(&engine, root, text).unwrap();
        engine.complete(text).unwrap();
        engine
            .write_by_name(text, "text", ljos_engine::Value::string("Hello"))
            .unwrap();
        let mut view = LjosView::new(Rc::clone(&engine), root).unwrap();
        let ctx = egui::Context::default();
        let pass = |view: &mut LjosView| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 100.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                view.show(ui);
            });
            let sent: HashSet<egui::TextureId> = out
                .textures_delta
                .set
                .iter()
                .filter(|(_, deltas)| deltas.iter().any(|d| d.pos.is_none()))
                .map(|(id, _)| *id)
                .collect();
            out.textures_delta.clear();
            let drawn: HashSet<egui::TextureId> = out
                .shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Mesh(m) => Some(m.texture_id),
                    _ => None,
                })
                .collect();
            (sent, drawn)
        };
        // What the processor took.
        let (_, drawn) = pass(&mut view);
        assert!(
            drawn.iter().any(|id| *id != egui::TextureId::default()),
            "the text is drawn from the renderer's glyph atlas"
        );

        resend_textures(&ctx, &mut view);
        let (sent, drawn) = pass(&mut view);
        assert!(
            sent.contains(&egui::TextureId::default()),
            "egui's font atlas is sent again"
        );
        let missing: Vec<_> = drawn.difference(&sent).collect();
        assert!(
            missing.is_empty(),
            "drawn from textures the new painter was never sent: {missing:?}"
        );
    }

    fn press(key: ljos_host::Key, code: &str) -> ljos_host::KeyEvent {
        ljos_host::KeyEvent {
            key,
            code: Some(code.to_owned()),
            state: ButtonState::Pressed,
            repeat: false,
            text: None,
        }
    }

    fn v() -> ljos_host::KeyEvent {
        press(ljos_host::Key::Character("v".into()), "KeyV")
    }

    const CTRL: ljos_host::Modifiers = ljos_host::Modifiers {
        shift: false,
        control: true,
        alt: false,
        meta: false,
    };

    /// The safe area is given again when the zoom changes the scene's
    /// units, and not on a pass that leaves it (#731).
    #[test]
    fn a_change_of_zoom_gives_the_safe_area_again() {
        let bar = [0.0, 28.0, 0.0, 0.0];
        let mut given = None;
        assert_eq!(safe_area_in_units(bar, &mut given, 1.0), Some(bar));
        assert_eq!(safe_area_in_units(bar, &mut given, 1.0), None, "unchanged");
        let zoomed = safe_area_in_units(bar, &mut given, 1.5).unwrap();
        assert!((zoomed[1] - 28.0 / 1.5).abs() < 1e-6, "{zoomed:?}");
        assert_eq!(
            safe_area_in_units(bar, &mut given, 0.5),
            Some([0.0, 56.0, 0.0, 0.0]),
            "zoomed out"
        );
    }

    /// Issue #130: the chords that paste are known before egui-winit
    /// hears them, Shift or not, so the clipboard's text is there when
    /// the scene's press asks for it.
    #[test]
    fn the_paste_chords_are_known_with_their_modifiers() {
        let shift = ljos_host::Modifiers {
            shift: true,
            ..CTRL
        };
        let cmd = ljos_host::Modifiers {
            meta: true,
            ..Default::default()
        };
        let shift_only = ljos_host::Modifiers {
            shift: true,
            ..Default::default()
        };
        assert!(asks_paste(&v(), CTRL, false));
        assert!(asks_paste(&v(), shift, false));
        assert!(asks_paste(&v(), cmd, true));
        let big_v = press(ljos_host::Key::Character("V".into()), "KeyV");
        assert!(asks_paste(&big_v, shift, false));
        // A layout whose V key types no Latin letter still pastes there.
        let cyrillic = press(ljos_host::Key::Character("м".into()), "KeyV");
        assert!(asks_paste(&cyrillic, CTRL, false));
        let insert = press(ljos_host::Key::Named("Insert".into()), "Insert");
        assert!(asks_paste(&insert, shift_only, false));
        let paste = press(ljos_host::Key::Named("Paste".into()), "Paste");
        assert!(asks_paste(&paste, Default::default(), false));

        assert!(!asks_paste(&v(), Default::default(), false));
        assert!(!asks_paste(&v(), CTRL, true));
        assert!(!asks_paste(&v(), cmd, false));
        let alt = ljos_host::Modifiers { alt: true, ..CTRL };
        assert!(!asks_paste(&v(), alt, false));
        // A Latin layout's V elsewhere on the keyboard is the letter typed.
        let dvorak = press(ljos_host::Key::Character("k".into()), "KeyV");
        assert!(!asks_paste(&dvorak, CTRL, false));
        let released = ljos_host::KeyEvent {
            state: ButtonState::Released,
            ..v()
        };
        assert!(!asks_paste(&released, CTRL, false));
    }

    /// A window that lost the keyboard holds no modifier: the release
    /// went to another window.
    #[test]
    fn the_modifiers_held_follow_the_platform_and_drop_with_the_focus() {
        let mut held = ljos_host::Modifiers::default();
        follow_modifiers(&mut held, &WindowEvent::Modifiers(CTRL));
        assert_eq!(held, CTRL);
        follow_modifiers(&mut held, &WindowEvent::Key(v()));
        assert_eq!(held, CTRL);
        follow_modifiers(&mut held, &WindowEvent::Focus(false));
        assert_eq!(held, ljos_host::Modifiers::default());
    }

    #[test]
    fn every_window_has_an_accessibility_tree_of_its_own_and_none_has_eguis() {
        assert_ne!(tree_id(0), TreeId::ROOT);
        assert_ne!(tree_id(0), tree_id(1));
        assert_ne!(tree_id(1), tree_id(2));
    }

    /// The wheel settles the loop every notch, resting between: the
    /// scripts' heap is looked at once, a rest after the last notch.
    #[test]
    fn a_turning_wheel_looks_at_the_scripts_once_it_stops() {
        let rest = Duration::from_millis(100);
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut collect = AfterRest::default();
        let mut looked = 0;
        for notch in 0..20 {
            // The notch's scroll, and the rest after it.
            assert!(!collect.settled(true, true, at(notch * 40), rest));
            looked += u32::from(collect.settled(false, true, at(notch * 40 + 16), rest));
            assert!(collect.next().is_some());
        }
        assert_eq!(looked, 0, "not during the scroll");
        let due = collect.next().unwrap();
        assert_eq!(due, at(19 * 40 + 16) + rest);
        assert!(collect.settled(false, true, due, rest));
        assert_eq!(collect.next(), None, "and then the loop sleeps");
    }

    /// An agent asking every 50 ms, or a timer the system runs a little
    /// before it was due, wakes the loop with nothing to do: the rest
    /// goes on, and the scripts are looked at once, when it was due.
    #[test]
    fn wakes_that_are_not_work_leave_the_rest_as_it_was() {
        let rest = Duration::from_millis(100);
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut collect = AfterRest::default();
        assert!(!collect.settled(false, true, at(0), rest));
        assert!(!collect.settled(false, true, at(50), rest));
        assert!(!collect.settled(false, true, at(99), rest));
        assert_eq!(collect.next(), Some(at(100)));
        assert!(collect.settled(false, true, at(100), rest));
        assert_eq!(collect.next(), None);
    }

    /// Scripts that made nothing since the collector last ran leave
    /// nothing to wake for, however often the loop rests.
    #[test]
    fn a_rest_with_nothing_to_collect_wakes_for_nothing() {
        let rest = Duration::from_millis(100);
        let t = Instant::now();
        let mut collect = AfterRest::default();
        for ms in [0, 100, 250, 1000] {
            assert!(!collect.settled(false, false, t + Duration::from_millis(ms), rest));
            assert_eq!(collect.next(), None);
        }
        // Collected by other means while a rest was under way.
        assert!(!collect.settled(false, true, t, rest));
        assert!(!collect.settled(false, false, t + Duration::from_millis(10), rest));
        assert_eq!(collect.next(), None);
    }

    /// A page of objects replaced by another goes after the new one is
    /// made: the fall from the most there were is what counts, once.
    #[test]
    fn a_page_of_objects_gone_is_noticed_once() {
        let mut high = HighWater::default();
        assert!(!high.fell(100, 1024));
        assert!(!high.fell(14_000, 1024), "the first page");
        assert!(!high.fell(28_000, 1024), "the next, both alive");
        assert!(!high.fell(27_500, 1024), "a few delegates");
        assert!(high.fell(14_000, 1024), "the first page went");
        high.reset(14_000);
        assert!(!high.fell(14_000, 1024), "and is not noticed again");
        assert!(!high.fell(13_500, 1024));
    }

    #[test]
    fn the_loop_wakes_for_the_earlier_of_two_times() {
        let t = Instant::now();
        let later = t + Duration::from_millis(5);
        assert_eq!(earlier(None, None), None);
        assert_eq!(earlier(Some(t), None), Some(t));
        assert_eq!(earlier(None, Some(later)), Some(later));
        assert_eq!(earlier(Some(later), Some(t)), Some(t));
    }

    #[test]
    fn a_modal_window_keeps_presses_out_and_lets_releases_through() {
        use ljos_host::{PointerButton, PointerEvent};
        let pointer = |kind| WindowEvent::Pointer(PointerEvent { kind, pos: None });
        let button = |state| pointer(PointerKind::Button(PointerButton::Primary, state));
        assert!(starts_input(&button(ButtonState::Pressed)));
        assert!(starts_input(&pointer(PointerKind::Moved)));
        assert!(!starts_input(&button(ButtonState::Released)));
        assert!(!starts_input(&pointer(PointerKind::Left)));
        assert!(!starts_input(&WindowEvent::Focus(true)));
        assert!(!starts_input(&WindowEvent::CloseRequested));
    }

    #[test]
    fn a_display_is_told_in_logical_pixels() {
        let spec = screen_spec(&Screen {
            name: "DP-1".to_owned(),
            size: [3840, 2160],
            position: [1920, 0],
            scale: 2.0,
            refresh_hz: Some(60.0),
        });
        assert_eq!(spec.size, [1920.0, 1080.0]);
        assert_eq!(spec.position, [960.0, 0.0]);
        assert_eq!(spec.scale, 2.0);
    }

    #[test]
    fn a_window_out_of_sight_is_not_run_more_often_than_its_kind_allows() {
        let t = Instant::now();
        let mut root = Slot::new(0, None, egui::Context::default(), None);
        root.want_undrawn_pass(t);
        assert_eq!(root.undrawn_pass_due, Some(t), "nothing ran before: now");
        root.undrawn_pass_at = Some(t);
        root.undrawn_pass_due = None;
        root.want_undrawn_pass(t + Duration::from_millis(1));
        assert_eq!(root.undrawn_pass_due, Some(t + HEARTBEAT));
        // A later request does not push an earlier one back.
        root.want_undrawn_pass(t + Duration::from_millis(500));
        assert_eq!(root.undrawn_pass_due, Some(t + HEARTBEAT));
    }

    #[test]
    fn passes_that_are_not_drawn_wait_for_the_scene_or_a_frame_from_the_second_in_a_row() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        // egui's pass after the drawn one runs when it asks.
        slot.not_drawn(t, None);
        assert_eq!(slot.held, None);
        // The next waits a frame, and each after it.
        slot.not_drawn(t + ms(1), Some(Duration::ZERO));
        assert_eq!(slot.held, Some(t + ms(21)));
        slot.not_drawn(t + ms(21), None);
        assert_eq!(slot.held, Some(t + ms(41)));
        // A drawn pass holds the next a frame after it began, and the
        // pass after that, which drew nothing, runs at once again.
        slot.drawn(t + ms(41), t + ms(41));
        assert_eq!(slot.held, Some(t + ms(61)));
        slot.not_drawn(t + ms(50), None);
        assert_eq!(slot.held, None);
        // An animation's next frame is when the scene said, not the
        // frame earlier egui made of it.
        slot.drawn(t + ms(60), t + ms(60));
        slot.not_drawn(t + ms(60), Some(ms(15)));
        assert_eq!(slot.held, Some(t + ms(75)));
    }

    // A wheel turned while a frame was presented: its pass and egui's
    // next show nothing yet, and the glide's first frame is when the
    // scene asks, not a frame after them.
    #[test]
    fn passes_not_drawn_wait_for_the_scene_when_it_asks_before_a_frame() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t, t);
        slot.not_drawn(t + ms(1), Some(ms(8)));
        assert_eq!(slot.held, Some(t + ms(9)));
        slot.not_drawn(t + ms(2), Some(ms(7)));
        assert_eq!(slot.held, Some(t + ms(9)));
        slot.asked_at_once();
        assert_eq!(slot.held, Some(t + ms(9)), "not the frame, which is later");
        // A scene that asks for nothing still waits a frame.
        slot.not_drawn(t + ms(9), None);
        assert_eq!(slot.held, Some(t + ms(29)));
    }

    // An animation at 50 Hz drew its frame at t; a key is pressed 5 ms
    // later, while the platform holds the next frame until the display
    // has taken that one (#833).
    #[test]
    fn an_act_between_frames_is_drawn_ahead_once_and_keeps_the_beat() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t, t);
        assert!(!slot.waits_with_an_act(), "nothing was done");
        slot.heard_act();
        assert_eq!(slot.held, None, "what the user did is not paced");
        assert!(slot.waits_with_an_act());
        slot.drawn_ahead(t + ms(6), true, None);
        assert_eq!(slot.beat, Some(t + ms(20)), "the animation keeps its beat");
        assert_eq!(slot.held, Some(t + ms(20)), "and its frame waits for it");
        // A second key in the same frame waits for the frame.
        slot.heard_act();
        assert!(!slot.waits_with_an_act());
        slot.drawn(t + ms(20), t + ms(21));
        assert_eq!(slot.beat, Some(t + ms(40)));
        assert!(!slot.waits_with_an_act(), "the frame drew it");
        slot.heard_act();
        assert!(
            slot.waits_with_an_act(),
            "the next frame has its turn ahead"
        );
    }

    // A key that changes nothing the window shows (a modifier alone).
    #[test]
    fn an_act_that_draws_nothing_ahead_leaves_the_next_its_turn() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t, t);
        slot.heard_act();
        slot.drawn_ahead(t + ms(3), false, Some(ms(40)));
        assert_eq!(
            slot.held,
            Some(t + ms(20)),
            "a wish after the beat waits for the beat"
        );
        assert!(!slot.waits_with_an_act());
        slot.heard_act();
        assert!(slot.waits_with_an_act());
    }

    // The scene asked for a pass before the beat: an ahead pass that drew
    // nothing does not hold it until the beat, and one asked for at once
    // runs at once, the next undrawn one a frame on.
    #[test]
    fn an_act_that_draws_nothing_ahead_keeps_the_scenes_sooner_wish() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t, t);
        slot.heard_act();
        slot.drawn_ahead(t + ms(3), false, Some(ms(5)));
        assert_eq!(slot.held, Some(t + ms(8)), "the scene's wish is kept");

        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t, t);
        slot.heard_act();
        slot.drawn_ahead(t + ms(3), false, Some(Duration::ZERO));
        assert_eq!(slot.held, None, "a pass asked for at once is not held");
        slot.heard_act();
        slot.drawn_ahead(t + ms(4), false, Some(Duration::ZERO));
        assert_eq!(
            slot.held,
            Some(t + ms(20)),
            "a second undrawn pass is paced, and no later than the beat"
        );
    }

    // The platform let the window draw: the frame is drawn at once anyway.
    #[test]
    fn an_act_when_the_window_may_draw_is_not_drawn_ahead() {
        let t = Instant::now();
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.drawn(t, t);
        slot.redraw_granted = true;
        slot.heard_act();
        assert!(!slot.waits_with_an_act());
    }

    // A long Timer is pending and the pass drew nothing: a picture
    // decoded on another thread, or the inspector, asks for a pass at once.
    #[test]
    fn a_pass_asked_for_at_once_is_not_held_until_the_scenes_timer() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.not_drawn(t, Some(Duration::from_secs(60)));
        assert_eq!(slot.held, Some(t + Duration::from_secs(60)));
        slot.asked_at_once();
        assert_eq!(
            slot.held, None,
            "the first pass not drawn runs what is asked at once"
        );
        // From the second in a row, it still waits a frame, not the Timer.
        slot.not_drawn(t + ms(1), Some(Duration::from_secs(60)));
        slot.asked_at_once();
        assert_eq!(slot.held, Some(t + ms(21)));
        // A pass that took a frame to draw holds nothing back.
        slot.drawn(t + ms(2), t + ms(22));
        slot.asked_at_once();
        assert_eq!(slot.held, None);
    }

    // A focused field's cursor blinks, so the pass that drew nothing is
    // held until the blink. A value set through the accessibility bus
    // (`set_value` of a computer-use driver) was applied at the blink, a
    // third of a second on, and the driver had read the old value back.
    #[test]
    fn what_an_assistive_technology_asks_is_not_held_until_the_scenes_timer() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        let request = |action| {
            accesskit_winit::WindowEvent::ActionRequested(egui::accesskit::ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: egui::accesskit::NodeId(1),
                data: None,
            })
        };
        for event in [
            request(egui::accesskit::Action::SetValue),
            request(egui::accesskit::Action::Focus),
            accesskit_winit::WindowEvent::InitialTreeRequested,
        ] {
            slot.not_drawn(t, Some(ms(500)));
            slot.not_drawn(t + ms(1), Some(ms(499)));
            assert!(slot.held.is_some());
            assert!(hear_accessibility(&mut slot, event));
            assert_eq!(slot.held, None, "not the blink, nor a frame");
        }
        // Being left alone asks for nothing.
        slot.not_drawn(t, Some(ms(500)));
        let held = slot.held;
        assert!(!hear_accessibility(
            &mut slot,
            accesskit_winit::WindowEvent::AccessibilityDeactivated
        ));
        assert_eq!(slot.held, held);
    }

    #[test]
    fn drawn_passes_are_a_frame_apart_when_the_display_does_not_hold_them() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        // Presenting returned at once: the next waits for its frame, and
        // so does one asked for at once.
        slot.drawn(t, t + ms(3));
        assert_eq!(slot.held, Some(t + ms(20)));
        slot.asked_at_once();
        assert_eq!(slot.held, Some(t + ms(20)));
        slot.drawn(t + ms(20), t + ms(23));
        assert_eq!(slot.held, Some(t + ms(40)));
        // A display that holds each frame until it is shown is not
        // waited for again.
        slot.drawn(t + ms(40), t + ms(60));
        assert_eq!(slot.held, None);
        slot.drawn(t + ms(61), t + ms(81));
        assert_eq!(slot.held, None);
    }

    // The display's refresh was at 80 and 100 ms; a pass began late, at 91,
    // and was shown at 100. The next is not held past the refresh after.
    #[test]
    fn a_pass_that_began_late_holds_the_next_only_a_frame_after_it() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t + ms(61), t + ms(80));
        slot.drawn(t + ms(91), t + ms(100));
        assert_eq!(slot.held, Some(t + ms(111)));
        slot.drawn(t + ms(111), t + ms(120));
        assert_eq!(slot.held, Some(t + ms(131)));
    }

    // The sandbox's headless display says no refresh and draws at about
    // 62 Hz: a drawn pass does not hold the next past its next refresh.
    #[test]
    fn a_display_that_does_not_say_its_refresh_is_not_held_to_60_hz() {
        let t = Instant::now();
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.drawn(t, t + Duration::from_millis(3));
        assert_eq!(slot.held, Some(t + Duration::from_secs_f64(0.75 / 60.0)));
        assert!(slot.held < Some(t + Duration::from_secs_f64(1.0 / 62.0)));
    }

    // An animation on a 62 Hz display asks for its next frame 16.7 ms
    // after the pass: the loop wakes before the display's frame at 16.1,
    // and not before the hold. A timer's wake is at its time.
    #[test]
    fn the_next_frame_is_woken_for_before_the_display_draws_it() {
        let t = Instant::now();
        let frame = Duration::from_secs_f64(1.0 / 60.0);
        let animation = t + Duration::from_micros(16_667);
        let woken = slot::wake_for_display(t, animation, frame, None);
        assert_eq!(woken, animation - frame / 2);
        assert!(woken < t + Duration::from_micros(16_100));
        let held = t + Duration::from_millis(12);
        assert_eq!(
            slot::wake_for_display(t, animation, frame, Some(held)),
            held
        );
        let timer = t + Duration::from_millis(100);
        assert_eq!(slot::wake_for_display(t, timer, frame, None), timer);
        assert_eq!(slot::wake_for_display(t, t, frame, None), t);
    }

    // The loop let each pass go a millisecond after it was due: the passes
    // keep the display's rhythm, and do not slip a millisecond a frame
    // until one misses its refresh.
    #[test]
    fn passes_that_begin_a_little_late_keep_the_rhythm() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut slot = Slot::new(0, None, egui::Context::default(), None);
        slot.refresh = Some(50.0);
        slot.drawn(t, t + ms(5));
        assert_eq!(slot.held, Some(t + ms(20)));
        slot.drawn(t + ms(21), t + ms(26));
        assert_eq!(slot.held, Some(t + ms(40)));
        slot.drawn(t + ms(41), t + ms(46));
        assert_eq!(slot.held, Some(t + ms(60)));
        // One that ran early, asked for at once, starts a rhythm of its own.
        slot.drawn(t + ms(55), t + ms(57));
        assert_eq!(slot.held, Some(t + ms(75)));
    }

    /// A loader that holds its fallback for a `Window` with a host, until
    /// that window's first frame.
    fn holding() -> (Engine, ObjectId, ObjectId, ObjectId) {
        let e = Engine::new();
        ljos_quick::register(&e);
        ljos_controls::register(&e);
        WindowSystem::of(&e).set_host(|| {});
        let files = [
            (
                "Main",
                r#"
import QtQuick
import Ljos.Blocks
ShellLoader {
    id: root
    property bool ready: false
    source: "Shell"
    fallback: "Fallback"
}
"#,
            ),
            (
                "Shell",
                r#"
import QtQuick
Window {
    visible: true
    Component.onCompleted: if (!root.ready) throw new Error("not ready")
}
"#,
            ),
            ("Fallback", "import QtQuick\nItem {}\n"),
        ];
        let mut project = ljos_compiler::Project::new(ljos::dev::EngineOracle::from_engine(&e));
        for (name, source) in files {
            project.add(name, source);
        }
        let mut made = ljos_engine::MapSource::new();
        for (name, _) in files {
            let c = ljos_compiler::compile_file(&project, name)
                .unwrap_or_else(|d| panic!("{name}: {d:?}"));
            assert!(!c.has_errors(), "{name}: {:?}", c.diagnostics);
            made.insert(name, c.file);
        }
        e.set_component_source(made);
        let loader = e.create_from_url("Main", None, Vec::new()).unwrap();
        e.deliver_faults();
        let fallback = e.read_by_name(loader, "item").as_object().unwrap();
        e.write_by_name(loader, "ready", ljos_engine::Value::Bool(true))
            .unwrap();
        e.invoke_by_name(loader, "reload", &[]).unwrap();
        let shell = e.read_by_name(loader, "item").as_object().unwrap();
        assert!(!e.is_going(fallback), "the fallback is held");
        e.deliver_faults();
        assert!(!e.is_going(fallback), "until the window's first frame");
        (e, loader, shell, fallback)
    }

    fn assert_released(e: &Engine, loader: ObjectId, fallback: ObjectId) {
        e.deliver_faults();
        assert!(e.is_going(fallback), "the refusal releases the fallback");
        assert_eq!(e.read_by_name(loader, "error").to_js_string().as_str(), "");
    }

    #[test]
    fn a_window_no_view_could_be_made_for_releases_the_fallback_held_for_it() {
        let (e, loader, shell, fallback) = holding();
        let mut refused = Vec::new();
        not_added(&e, &mut refused, shell, &"no view");
        assert_eq!(refused, [shell]);
        assert_released(&e, loader, fallback);
    }

    #[test]
    fn a_window_the_platform_refused_releases_the_fallback_held_for_it() {
        let (e, loader, shell, fallback) = holding();
        let mut broken = false;
        left_out(&e, &mut broken, Some(shell), &"refused");
        assert!(broken);
        assert_released(&e, loader, fallback);
    }
}
