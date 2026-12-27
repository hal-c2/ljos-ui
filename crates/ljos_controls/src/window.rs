//! `Window` (QtQuick) and `ApplicationWindow` (QtQuick.Templates).
//!
//! A window says what it wants to be: shown or hidden, windowed or over
//! the screen, a title, a size and its limits. Who shows it decides what
//! that means. A host that owns platform windows ([`WindowSystem::set_host`],
//! the shell) gives every window one of its own and reports back what the
//! platform made of it. Without a host a window is an item of the scene it
//! was put in (one made with no parent, of the first scene there is), and
//! everything a script can see of showing, closing and
//! activating happens here, so that an application behaves the same
//! without a display.
//!
//! What is in a window is in an item of its own that fills it
//! ([`ljos_quick::ensure_window_root`]): the `contentItem` of a `Window`,
//! and around the bars and the `contentItem` of an `ApplicationWindow`.
//!
//! Differences from Qt: a window is an item underneath (it has `anchors`
//! and the rest, and is a focus scope: what has focus inside it has
//! active focus while the window is the active one). Its content item has
//! the window's size from the start, not first when the window is shown.
//! Documentation:
//! doc.qt.io/qt-6/qml-qtquick-window.html and
//! doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html; pinned by
//! `features/window/` and `features/controls/application-window.feature`.

mod app;
mod container;
mod restore;
mod screen;
mod swapped;
mod system;

use std::cell::Cell;
use std::rc::Rc;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, Font, LjosList, LjosObject, LjosType, MetaRef, ObjectFlags,
    ObjectId, QtObject, Value, WriteKind, ljos_impl,
};
use ljos_quick::focus::{
    FocusReason, WindowAttached, active_focus_item, focus_within, force_active_focus,
    is_focus_scope, tree_focus_item, window_roots,
};
use ljos_quick::{Item, Rectangle, is_item, set_parent_item, window_of};

pub(crate) use app::application_font_changed;
pub use app::{
    Application, ApplicationState, ScreenInfo, ScreenSpec, application_reopened,
    quit_on_last_window_closed, set_application_arguments, set_quit_on_last_window_closed,
};
pub use container::WindowContainer;
pub use screen::{Screen, ScreenAttached, device_pixel_ratio};
use system::NO_MAXIMUM;
pub use system::{
    BackdropSupport, CLOSE_BUTTON, CUSTOMIZE, FRAMELESS, KIND_MASK, MAXIMIZE_BUTTON,
    MINIMIZE_BUTTON, Modality, ResizeEdges, STAYS_ON_BOTTOM, STAYS_ON_TOP, TitleBarButtons,
    WindowBackdrop, WindowRequest, WindowShow, WindowSpec, WindowSystem,
};

use crate::containers::{
    Host, bar_height, host_append, host_children_append, host_complete, host_insert, host_remove,
    make_content_item,
};
use crate::control::Control;
use crate::inherit::{self, InheritState, Kind};
use crate::parts::{PartKind, manage_part, settle_parts};
use crate::text_area::TextArea;
use crate::text_field::TextField;
use crate::util::{DEPTH, check, flag, is_a, is_unset, num, object, set_computed};

/// `Window.Windowed`: what `visibility` holds (numbers read off qml6
/// 6.11.2), and `Window.BlurBackdrop`, `Window.GlassBackdrop`: what `backdrop`
/// holds, Ljós's own.
fn window_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "Visibility",
            vec![
                ("Hidden", 0),
                ("AutomaticVisibility", 1),
                ("Windowed", 2),
                ("Minimized", 3),
                ("Maximized", 4),
                ("FullScreen", 5),
            ],
        ),
        (
            "Backdrop",
            vec![("NoBackdrop", 0), ("BlurBackdrop", 1), ("GlassBackdrop", 2)],
        ),
    ]
}

const HIDDEN: i32 = 0;
const AUTOMATIC: i32 = 1;
const WINDOWED: i32 = 2;
const MAXIMIZED: i32 = 4;
const FULL_SCREEN: i32 = 5;

/// What a window that is not shown was asked to be, by writing its
/// `visible` and its `visibility`. Qt keeps the two apart (6.11.2): a
/// `visible: false` leaves a `visibility` asked for as it was, and
/// `Window.AutomaticVisibility` leaves it to `visible` again.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Asked {
    visible: bool,
    /// The `Window.Visibility` asked for: `HIDDEN` keeps the window
    /// hidden whatever its `visible` says.
    visibility: i32,
}

impl Asked {
    const NOTHING: Asked = Asked {
        visible: false,
        visibility: AUTOMATIC,
    };
}

/// What a window remembers that is no property.
#[derive(Debug)]
pub(crate) struct WinState {
    /// The `Window.Visibility` the window has while it is shown.
    pub(crate) wanted: Cell<i32>,
    /// Size and place before the window went over the screen (without a
    /// host, where nothing else remembers them).
    normal: Cell<Option<[f64; 4]>>,
    /// Whether the window was ever shown: only then does closing it ask.
    surfaced: Cell<bool>,
    /// Whether the window is shown. Its `visible` says so too, but before
    /// the window is complete only what it was declared to be.
    showing: Cell<bool>,
    /// What it was asked to be and is not: while the window it belongs to
    /// is hidden it waits for that one. Showing it settles it.
    asked: Cell<Asked>,
    /// The `WindowContainer` that shows it as part of its own window:
    /// then it is an item there, with or without a host.
    container: Cell<Option<ObjectId>>,
    /// Counts the writes of this module under way, which its own
    /// watchers let pass.
    busy: Cell<u32>,
    /// The root of what was loaded, which a scene with no host draws
    /// shown or not.
    root: Cell<bool>,
    /// Whether the root, or a window in a root that is none, was put under
    /// something since.
    adopted: Cell<bool>,
    /// Whether the application gave the window a place.
    pub(crate) placed: Cell<bool>,
    /// A window that names itself moved or changed size while shown as
    /// itself, and its frame is not kept yet.
    pub(crate) frame_moved: Cell<bool>,
    /// When the moved frame is kept, if nothing moves it again first.
    pub(crate) frame_settle: Cell<Option<ljos_runtime::TimerId>>,
    /// What had the keyboard before the window was shown (without a
    /// host): it gets it back when the window hides.
    prev_focus: Cell<Option<ObjectId>>,
    /// Whether the keys go to this very window.
    self_active: Cell<bool>,
    /// The object behind `Window.activeFocusItem` as an item of the
    /// window would ask: what the keys of the window's tree go to.
    attached: Cell<Option<ObjectId>>,
}

impl Default for WinState {
    fn default() -> Self {
        WinState {
            wanted: Cell::new(WINDOWED),
            normal: Cell::new(None),
            surfaced: Cell::new(false),
            showing: Cell::new(false),
            asked: Cell::new(Asked::NOTHING),
            container: Cell::new(None),
            busy: Cell::new(0),
            root: Cell::new(false),
            adopted: Cell::new(false),
            placed: Cell::new(false),
            frame_moved: Cell::new(false),
            frame_settle: Cell::new(None),
            prev_focus: Cell::new(None),
            self_active: Cell::new(false),
            attached: Cell::new(None),
        }
    }
}

impl WinState {
    /// Runs `f`, whose writes are this module's own.
    pub(crate) fn own<R>(&self, f: impl FnOnce() -> R) -> R {
        self.busy.set(self.busy.get() + 1);
        let r = f();
        self.busy.set(self.busy.get() - 1);
        r
    }

    fn is_own(&self) -> bool {
        self.busy.get() > 0
    }

    /// Whether what is written to it is the application's say, and not
    /// this module's or for its container to have the last word on.
    fn goes_by_its_own_say(&self) -> bool {
        !self.is_own() && self.container.get().is_none()
    }

    /// The `Window.Visibility` it is to be shown with, by what it was
    /// asked to be. `None`: it is not to be shown.
    fn told(&self) -> Option<i32> {
        let asked = self.asked.get();
        match asked.visibility {
            HIDDEN => None,
            AUTOMATIC => asked.visible.then(|| self.wanted.get()),
            v => Some(v),
        }
    }
}

/// `Window`.
///
/// It is a `Rectangle` underneath so that its `color` paints. `visible`,
/// `x` and `y` are the window's own: the item's stay where the scene
/// needs them.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Window",
    extends = Rectangle,
    attached = WindowAttached,
    enums = window_enums,
    unseal_base
)]
pub struct Window {
    #[ljos(base)]
    pub rect: Rectangle,
    #[ljos(notify)]
    pub title: Atom,
    /// Whether the window is shown. One told to be while the window it
    /// belongs to is hidden stays hidden until that one is shown.
    #[ljos(notify, write = visible_written)]
    pub visible: bool,
    /// Where the window is on the desktop.
    #[ljos(notify)]
    pub x: i32,
    #[ljos(notify)]
    pub y: i32,
    #[ljos(notify)]
    pub minimum_width: i32,
    #[ljos(notify)]
    pub minimum_height: i32,
    #[ljos(notify)]
    pub maximum_width: i32,
    #[ljos(notify)]
    pub maximum_height: i32,
    /// What kind of window it is and how it is framed; the host honours
    /// what its platform can.
    #[ljos(notify, flags = "Qt.WindowFlags")]
    pub flags: i32,
    #[ljos(notify, enumeration = "Qt.WindowModality")]
    pub modality: i32,
    #[ljos(notify, enumeration = "Visibility", write = visibility_written)]
    pub visibility: i32,
    /// What the window system draws behind the window (Ljós's own; Qt
    /// has no such property). Reads what was asked for, whether or not
    /// the window system has it.
    #[ljos(notify, enumeration = "Backdrop")]
    pub backdrop: i32,
    /// What the window system draws behind the window (Ljós's own): what
    /// `backdrop` asked for where the window system has it, the blur for
    /// glass where it has only that, and `NoBackdrop` where it has
    /// neither, where its host cannot tell, or under Reduce Transparency,
    /// which makes what it draws opaque. Anything but `NoBackdrop` shows
    /// through what the window's `color` leaves see-through.
    #[ljos(notify, readonly, enumeration = "Backdrop")]
    pub effective_backdrop: i32,
    #[ljos(notify, readonly)]
    pub active: bool,
    /// The name the window is kept under between runs: a window that has
    /// one comes back where it was, as it was shown, and is given back
    /// what its `saveState()` said (see `restore`).
    #[ljos(notify)]
    pub restoration_id: Atom,
    /// The window this one belongs to: the window it was declared in,
    /// unless it is given another or none.
    #[ljos(notify, object = "Window")]
    pub transient_parent: Option<ObjectId>,
    /// The display the window is on.
    #[ljos(notify, readonly, object = "ScreenInfo")]
    pub screen: Option<ObjectId>,
    /// The item the keys go to, while they go to this window.
    #[ljos(notify, readonly, object = "Item")]
    pub active_focus_item: Option<ObjectId>,
    /// The item the window's children are in: it fills the window, or for
    /// an `ApplicationWindow` lies between its header and its footer.
    #[ljos(notify, readonly, holds = "Item")]
    pub content_item: Option<ObjectId>,
    #[ljos(skip)]
    pub(crate) inherit: Rc<InheritState>,
    #[ljos(skip)]
    pub(crate) state: Rc<WinState>,
}

impl Default for Window {
    fn default() -> Self {
        Window {
            rect: Rectangle::default(),
            title: Atom::default(),
            visible: false,
            x: 0,
            y: 0,
            minimum_width: 0,
            minimum_height: 0,
            maximum_width: NO_MAXIMUM,
            maximum_height: NO_MAXIMUM,
            // `Qt.Window`.
            flags: 1,
            modality: 0,
            visibility: HIDDEN,
            backdrop: 0,
            effective_backdrop: 0,
            active: false,
            restoration_id: Atom::default(),
            transient_parent: None,
            screen: None,
            active_focus_item: None,
            content_item: None,
            inherit: Rc::default(),
            state: Rc::default(),
        }
    }
}

/// What a `closing` handler is given: `close.accepted = false` keeps the
/// window open.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "CloseEvent",
    extends = QtObject,
    uncreatable
)]
pub struct CloseEvent {
    #[ljos(base)]
    pub object: QtObject,
    pub accepted: bool,
}

#[ljos_impl]
impl Window {
    /// The window is asked to close, by `close()` or by its user.
    #[ljos(signal, object = "CloseEvent")]
    fn closing(close: Option<ObjectId>);

    /// A picture of the window reached the window system. None comes
    /// while the window system does not let the window draw (it is out
    /// of sight), nor while nothing in the window changes. Without a host
    /// the picture is the scene's, once a frame composed what changed in
    /// the window (`swapped`).
    #[ljos(signal, name = "frameSwapped")]
    fn frame_swapped();

    /// Asks for one more picture of the window, though nothing in it
    /// changed: `frameSwapped` follows once it is shown.
    #[ljos(invokable)]
    fn update(cx: &Cx) -> Result<(), EngineError> {
        let sys = WindowSystem::of(cx.engine);
        if sys.is_hosted() {
            sys.request(cx.this, WindowRequest::Update);
        } else {
            swapped::asked(cx.engine, cx.this);
        }
        Ok(())
    }

    #[ljos(invokable)]
    fn show(cx: &Cx) -> Result<(), EngineError> {
        let wanted = state_of(cx.engine, cx.this).map_or(WINDOWED, |s| s.wanted.get());
        present(cx.engine, cx.this, Some(wanted));
        Ok(())
    }

    #[ljos(invokable)]
    fn hide(cx: &Cx) -> Result<(), EngineError> {
        present(cx.engine, cx.this, None);
        Ok(())
    }

    #[ljos(invokable, name = "showNormal")]
    fn show_normal(cx: &Cx) -> Result<(), EngineError> {
        present(cx.engine, cx.this, Some(WINDOWED));
        Ok(())
    }

    #[ljos(invokable, name = "showMinimized")]
    fn show_minimized(cx: &Cx) -> Result<(), EngineError> {
        present(cx.engine, cx.this, Some(3));
        Ok(())
    }

    #[ljos(invokable, name = "showMaximized")]
    fn show_maximized(cx: &Cx) -> Result<(), EngineError> {
        present(cx.engine, cx.this, Some(MAXIMIZED));
        Ok(())
    }

    #[ljos(invokable, name = "showFullScreen")]
    fn show_full_screen(cx: &Cx) -> Result<(), EngineError> {
        present(cx.engine, cx.this, Some(FULL_SCREEN));
        Ok(())
    }

    /// Asks the window to close: `closing` is emitted, and the window is
    /// hidden unless a handler refuses.
    #[ljos(invokable)]
    fn close(cx: &Cx) -> Result<bool, EngineError> {
        Ok(close(cx.engine, cx.this))
    }

    #[ljos(invokable)]
    fn raise(cx: &Cx) -> Result<(), EngineError> {
        WindowSystem::of(cx.engine).request(cx.this, WindowRequest::Raise);
        Ok(())
    }

    #[ljos(invokable)]
    fn lower(cx: &Cx) -> Result<(), EngineError> {
        WindowSystem::of(cx.engine).request(cx.this, WindowRequest::Lower);
        Ok(())
    }

    /// Asks for the keyboard.
    #[ljos(invokable, name = "requestActivate")]
    fn request_activate(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        let sys = WindowSystem::of(e);
        if sys.is_hosted() {
            sys.request(obj, WindowRequest::Activate);
        } else if e.untrack(|| flag(e, obj, Window::VISIBLE.index)) {
            force_active_focus(e, obj, FocusReason::ActiveWindow);
        }
        Ok(())
    }

    /// Asks for the user's attention without taking the keyboard.
    #[ljos(invokable)]
    fn alert(cx: &Cx, _msec: Value) -> Result<(), EngineError> {
        WindowSystem::of(cx.engine).request(cx.this, WindowRequest::Alert);
        Ok(())
    }

    /// Asks the window system to let the user move the window with the
    /// pointer that is pressed (a title bar of the application's own).
    /// Whether there was one to ask: without a host nothing moves.
    #[ljos(invokable, name = "startSystemMove")]
    fn start_system_move(cx: &Cx) -> Result<bool, EngineError> {
        let sys = WindowSystem::of(cx.engine);
        if !sys.is_hosted() {
            return Ok(false);
        }
        sys.request(cx.this, WindowRequest::StartMove);
        Ok(true)
    }

    /// Tells the window system that a title bar of the application's own
    /// was double-clicked, so that the window does what a double click on
    /// the system's title bar does there: on macOS what its user set
    /// (zoom, fill, minimize or nothing), elsewhere maximize or restore.
    /// Whether there was a window system to tell.
    #[ljos(invokable, name = "titleBarDoubleClicked")]
    fn title_bar_double_clicked(cx: &Cx) -> Result<bool, EngineError> {
        let sys = WindowSystem::of(cx.engine);
        if !sys.is_hosted() {
            return Ok(false);
        }
        sys.request(cx.this, WindowRequest::TitleBarDoubleClick);
        Ok(true)
    }

    /// The same for resizing the window by `edges`, a `Qt.Edges` of one
    /// edge or two that meet; anything else is refused.
    #[ljos(invokable, name = "startSystemResize")]
    fn start_system_resize(cx: &Cx, edges: Value) -> Result<bool, EngineError> {
        let sys = WindowSystem::of(cx.engine);
        let edges = edges.to_number();
        let Some(edges) = (edges >= 0.0 && edges.fract() == 0.0)
            .then(|| ResizeEdges::from_qt(edges as u32))
            .flatten()
        else {
            return Ok(false);
        };
        if !sys.is_hosted() {
            return Ok(false);
        }
        sys.request(cx.this, WindowRequest::StartResize(edges));
        Ok(true)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        // First: a window that is shown gives its content focus.
        ljos_quick::complete_window_root(e, obj)?;
        init_window(e, obj)?;
        if is_a::<ApplicationWindow>(e, obj) {
            // Its own hook does the rest, with its own font.
            return Ok(());
        }
        inherit::attach(e, obj, Kind::Window, true)
    }
}

/// Makes the content item of a window that is asked for before the window
/// completes. It is no more than a window needs, so that a program with no
/// control does not carry theirs for it
/// ([`crate::containers::content_item_reached`] is for those).
pub(crate) fn content_item_reached(engine: &Engine, win: ObjectId) -> Result<(), EngineError> {
    if is_complete(engine, win) {
        Ok(())
    } else if is_a::<ApplicationWindow>(engine, win) {
        make_content_item(engine, win, HOST)
    } else {
        ljos_quick::ensure_window_root(engine, win).map(drop)
    }
}

pub(crate) fn state_of(engine: &Engine, win: ObjectId) -> Option<Rc<WinState>> {
    engine.with::<Window, _>(win, |w| w.state.clone()).ok()
}

/// The window `obj` is declared in: the nearest one above it among the
/// items, or else among its owners.
pub(crate) fn enclosing_window(engine: &Engine, obj: ObjectId) -> Option<ObjectId> {
    engine.untrack(|| {
        let walk = |next: &dyn Fn(ObjectId) -> Option<ObjectId>| {
            let mut cur = next(obj);
            for _ in 0..DEPTH {
                match cur {
                    Some(p) if is_a::<Window>(engine, p) => return Some(p),
                    Some(p) => cur = next(p),
                    None => break,
                }
            }
            None
        };
        walk(&|o| engine.visual_parent(o)).or_else(|| walk(&|o| engine.owner(o)))
    })
}

/// Whether `win` is the root of what was loaded, or what nobody has.
/// Whether an item is above it says nothing: who loads a file may put its
/// root under an item of its own before the root is complete.
fn is_loaded_root(engine: &Engine, win: ObjectId, st: &WinState) -> bool {
    let loaded = engine
        .flags(win)
        .is_some_and(|f| f.contains(ObjectFlags::LOADED));
    let nobodys =
        || engine.untrack(|| engine.visual_parent(win)).is_none() && engine.owner(win).is_none();
    st.container.get().is_none() && enclosing_window(engine, win).is_none() && (loaded || nobodys())
}

/// Whether `win`, drawn in the tree it is in, is not shown. That is known
/// from the start: what is in a window is complete before the window is,
/// and until then its `visible` says only what it was declared to be. The
/// root of what was loaded is drawn shown or not, and counts as shown.
pub(crate) fn is_unshown(engine: &Engine, win: ObjectId) -> bool {
    let Some(st) = state_of(engine, win) else {
        return false;
    };
    // `root` is written as the window completes.
    let root = if is_complete(engine, win) {
        st.root.get()
    } else {
        is_loaded_root(engine, win, &st)
    };
    !st.showing.get() && !root
}

fn is_complete(engine: &Engine, win: ObjectId) -> bool {
    engine
        .flags(win)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED))
}

/// Whether `win` belongs to a window that is not shown: then it is not
/// shown either, until that one is. Before it is complete it belongs to
/// the one it is declared in.
fn belongs_to_hidden(engine: &Engine, win: ObjectId) -> bool {
    let of = if is_complete(engine, win) {
        engine.untrack(|| object(engine, win, Window::TRANSIENT_PARENT.index))
    } else {
        enclosing_window(engine, win)
    };
    of.filter(|p| *p != win)
        .and_then(|p| state_of(engine, p))
        .is_some_and(|p| !p.showing.get())
}

/// What `visible` holds of `v`, told to a window by anyone but this
/// module: a window that belongs to a hidden one waits for it, and reads
/// hidden meanwhile.
fn visible_written(cx: &Cx, v: bool) -> Option<bool> {
    let (e, win) = (cx.engine, cx.this);
    let Some(st) = state_of(e, win).filter(|st| st.goes_by_its_own_say()) else {
        return Some(v);
    };
    let showing = st.showing.get();
    st.asked.set(Asked {
        visible: v && !showing,
        ..st.asked.get()
    });
    Some(v && (showing || (st.told().is_some() && !belongs_to_hidden(e, win))))
}

/// The same of `visibility`.
fn visibility_written(cx: &Cx, v: i32) -> Option<i32> {
    let (e, win) = (cx.engine, cx.this);
    let Some(st) = state_of(e, win).filter(|st| st.goes_by_its_own_say()) else {
        return Some(v);
    };
    if st.showing.get() {
        return Some(v);
    }
    let asked = st.asked.get();
    let ask = |visibility| {
        st.asked.set(Asked {
            visibility,
            ..asked
        })
    };
    match v {
        HIDDEN => {
            ask(HIDDEN);
            return Some(HIDDEN);
        }
        AUTOMATIC => {
            ask(AUTOMATIC);
            st.wanted.set(WINDOWED);
        }
        v => ask(v.clamp(WINDOWED, FULL_SCREEN)),
    }
    let shown = st.told().is_some() && !belongs_to_hidden(e, win);
    Some(if shown { v } else { HIDDEN })
}

/// `of` is shown: the windows that wait for it are, a turn later, unless
/// it is hidden again by then.
fn show_waiting(engine: &Engine, of: ObjectId) {
    let waits = move |e: &Engine, win: ObjectId| {
        win != of
            && state_of(e, win).is_some_and(|s| s.told().is_some())
            && e.untrack(|| object(e, win, Window::TRANSIENT_PARENT.index)) == Some(of)
    };
    let waiting = move |e: &Engine| -> Vec<ObjectId> {
        let mut all = WindowSystem::of(e).windows(e);
        all.retain(|w| waits(e, *w));
        all
    };
    if waiting(engine).is_empty() {
        return;
    }
    engine.call_at(engine.now(), move |e| {
        for win in waiting(e) {
            // What the ones before it ran may have changed any of it.
            let shown = state_of(e, of).is_some_and(|s| s.showing.get());
            if shown
                && waits(e, win)
                && let Some(st) = state_of(e, win)
            {
                present(e, win, st.told());
            }
        }
    });
}

/// The windows `win` belongs to, the nearest first.
pub(crate) fn transient_chain(engine: &Engine, win: ObjectId) -> Vec<ObjectId> {
    engine.untrack(|| {
        let mut out = Vec::new();
        let mut cur = object(engine, win, Window::TRANSIENT_PARENT.index);
        while let Some(p) = cur {
            if p == win || out.contains(&p) || out.len() >= DEPTH || !is_a::<Window>(engine, p) {
                break;
            }
            out.push(p);
            cur = object(engine, p, Window::TRANSIENT_PARENT.index);
        }
        out
    })
}

pub(crate) fn write_screen(engine: &Engine, win: ObjectId, screen: Option<ObjectId>) {
    let v = screen.map_or(Value::Null, Value::Object);
    check(
        engine,
        "Window.screen",
        set_computed(engine, win, Window::SCREEN.index, v),
    );
}

/// Whether `item` is `ancestor` or below it. What is in a popup is below
/// the window it is over, if that one is drawn in another's tree.
fn is_under(engine: &Engine, item: ObjectId, ancestor: ObjectId) -> bool {
    let window_of_layer =
        |o| ljos_quick::layer_host(engine, o).filter(|w| ljos_quick::is_nested_window(engine, *w));
    engine.untrack(|| {
        let mut cur = Some(item);
        for _ in 0..DEPTH {
            match cur {
                Some(o) if o == ancestor => return true,
                Some(o) => cur = engine.visual_parent(o).or_else(|| window_of_layer(o)),
                None => return false,
            }
        }
        false
    })
}

/// Writes a property of the window itself; a binding the application has
/// on it stays, as with Qt's setters.
fn put(engine: &Engine, win: ObjectId, prop: ljos_engine::PropIndex, v: Value) {
    if engine.untrack(|| engine.read(win, prop)).change_equals(&v) {
        return;
    }
    check(
        engine,
        "Window",
        engine.write_internal(win, prop, v, WriteKind::Host),
    );
}

/// Shows the window as `show` (a `Window.Visibility` from 2 on), or
/// hides it. Doing what is already so does nothing.
fn present(engine: &Engine, win: ObjectId, show: Option<i32>) {
    let Some(st) = state_of(engine, win) else {
        return;
    };
    let sys = WindowSystem::of(engine);
    let hosted = sys.is_hosted();
    // Not by `visible`: written by the application, it says already what the
    // window is to be.
    let was = st.showing.get();
    st.own(|| {
        engine.batch(|| match show {
            Some(v) => {
                st.wanted.set(v);
                st.surfaced.set(true);
                st.showing.set(true);
                st.asked.set(Asked::NOTHING);
                put(engine, win, Window::VISIBLE.index, Value::Bool(true));
                put(engine, win, Window::VISIBILITY.index, Value::Int(v));
                if !hosted {
                    place(engine, win, &st, v);
                }
            }
            // One that waits to be shown waits on: hiding is for what is
            // shown.
            None => {
                st.showing.set(false);
                put(engine, win, Window::VISIBLE.index, Value::Bool(false));
                put(engine, win, Window::VISIBILITY.index, Value::Int(HIDDEN));
            }
        });
    });
    if !hosted {
        match (was, show.is_some()) {
            (false, true) => shown_focus(engine, win, &st),
            // Hidden in a container it keeps the keys, as in Qt.
            (true, false) if st.container.get().is_none() => hidden_focus(engine, win, &st),
            _ => {}
        }
    }
    sys.notify();
    if show.is_some() {
        show_waiting(engine, win);
    }
}

/// Without a host: a window over the screen has the screen's size, and
/// gets its own back afterwards.
fn place(engine: &Engine, win: ObjectId, st: &WinState, show: i32) {
    let size = |w: f64, h: f64| {
        for (prop, v) in [(Item::WIDTH.index, w), (Item::HEIGHT.index, h)] {
            if engine.untrack(|| num(engine, win, prop)) != v {
                check(
                    engine,
                    "Window",
                    engine.write(win, prop, Value::Real(v), WriteKind::Host),
                );
            }
        }
    };
    match show {
        MAXIMIZED | FULL_SCREEN => {
            if st.normal.get().is_none() {
                st.normal.set(Some(engine.untrack(|| {
                    [
                        num(engine, win, Item::WIDTH.index),
                        num(engine, win, Item::HEIGHT.index),
                        num(engine, win, Window::X.index),
                        num(engine, win, Window::Y.index),
                    ]
                })));
            }
            let [w, h] = WindowSystem::of(engine).screen_size(engine, win);
            size(w, h);
            put(engine, win, Window::X.index, Value::Int(0));
            put(engine, win, Window::Y.index, Value::Int(0));
        }
        WINDOWED => {
            if let Some([w, h, x, y]) = st.normal.take() {
                size(w, h);
                put(engine, win, Window::X.index, Value::Int(x as i32));
                put(engine, win, Window::Y.index, Value::Int(y as i32));
            }
        }
        _ => {}
    }
}

/// Without a host: a window that is shown takes the keyboard.
fn shown_focus(engine: &Engine, win: ObjectId, st: &WinState) {
    let before = engine
        .untrack(|| window_of(engine, win))
        .and_then(|top| active_focus_item(engine, top))
        .filter(|p| !is_under(engine, *p, win));
    st.prev_focus.set(before);
    force_active_focus(engine, win, FocusReason::ActiveWindow);
}

/// Without a host: a window that hides gives the keyboard back.
fn hidden_focus(engine: &Engine, win: ObjectId, st: &WinState) {
    let before = st
        .prev_focus
        .take()
        .filter(|p| engine.is_alive(*p) && !is_under(engine, *p, win));
    // The root of what was loaded keeps its place: what is in it is where
    // the keys of an unshown tree go, as before it was shown.
    let root = st.root.get();
    if !root {
        pass_on(engine, win, before);
    }
    if !engine.untrack(|| flag(engine, win, Item::FOCUS.index)) {
        return;
    }
    if !has_lost_keyboard(engine, win) {
        match before {
            Some(p) => force_active_focus(engine, p, FocusReason::ActiveWindow),
            None if root => {}
            None => put(engine, win, Item::FOCUS.index, Value::Bool(false)),
        }
        return;
    }
    // It has only the focus of the scope it is in, and that is all it
    // gives back.
    let scope = engine.untrack(|| {
        let around = std::iter::successors(engine.visual_parent(win), |o| engine.visual_parent(*o));
        around.take(DEPTH).find(|o| is_focus_scope(engine, *o))
    });
    match before.zip(scope) {
        Some((p, scope)) if p != scope && is_under(engine, p, scope) => {
            focus_within(engine, p, scope, FocusReason::ActiveWindow);
        }
        _ => put(engine, win, Item::FOCUS.index, Value::Bool(false)),
    }
}

/// `win` hides: a window that took the keyboard from it gives it to
/// `before` in its place, which `win` itself would have given it to.
fn pass_on(engine: &Engine, win: ObjectId, before: Option<ObjectId>) {
    for other in WindowSystem::of(engine).windows(engine) {
        if let Some(st) = state_of(engine, other)
            && let Some(p) = st.prev_focus.get()
            && engine.untrack(|| ljos_quick::layer_top(engine, p)) == win
        {
            st.prev_focus.set(before);
        }
    }
}

/// Whether `win`, which has the focus of its scope, does not have the
/// keyboard because an item outside of that scope has it. A popup of the
/// window all of them are drawn in is not such an item.
fn has_lost_keyboard(engine: &Engine, win: ObjectId) -> bool {
    engine.untrack(|| {
        let top = ljos_quick::window_item(engine, win);
        let Some(has) = tree_focus_item(engine, top) else {
            return false;
        };
        let in_popup = ljos_quick::layer_top(engine, has) == top
            && ljos_quick::layer_of(engine, top).is_some_and(|l| is_under(engine, has, l));
        !in_popup && !is_under(engine, has, win) && !is_under(engine, win, has)
    })
}

/// A minimum above the size makes the window larger, a maximum below it
/// smaller; the maximum wins where the two disagree.
fn apply_limits(engine: &Engine, win: ObjectId) {
    engine.untrack(|| {
        for (size, min, max) in [
            (
                Item::WIDTH.index,
                Window::MINIMUM_WIDTH.index,
                Window::MAXIMUM_WIDTH.index,
            ),
            (
                Item::HEIGHT.index,
                Window::MINIMUM_HEIGHT.index,
                Window::MAXIMUM_HEIGHT.index,
            ),
        ] {
            let now = num(engine, win, size);
            let max = num(engine, win, max).max(0.0);
            let min = num(engine, win, min).max(0.0).min(max);
            let fit = now.max(min).min(max);
            if fit != now {
                check(
                    engine,
                    "Window",
                    engine.write(win, size, Value::Real(fit), WriteKind::Host),
                );
            }
        }
    });
}

/// `close()`, and what the user's close button does. Whether the window
/// closed. A window that was never shown is not asked, nor is one in a
/// container, which has no close button and which `close()` leaves alone.
pub(crate) fn close(engine: &Engine, win: ObjectId) -> bool {
    let Some(st) = state_of(engine, win) else {
        return false;
    };
    if !st.surfaced.get() || st.container.get().is_some() {
        return false;
    }
    let event = CloseEvent {
        accepted: true,
        ..CloseEvent::default()
    };
    let accepted = match engine.create_native_incomplete(event, Some(win)) {
        Ok(ev) => {
            check(
                engine,
                "Window.closing",
                engine.emit_by_name(win, "closing", &[Value::Object(ev)]),
            );
            // A handler may have destroyed the window and the event with it.
            if !engine.is_alive(ev) {
                return false;
            }
            let accepted = engine
                .untrack(|| engine.read(ev, CloseEvent::ACCEPTED.index))
                .to_boolean();
            engine.destroy_now(ev);
            accepted
        }
        Err(_) => true,
    };
    if !accepted || !engine.is_alive(win) {
        return false;
    }
    let sys = WindowSystem::of(engine);
    sys.count_close();
    present(engine, win, None);
    sys.notify();
    true
}

/// `visible` and `visibility` say the same thing two ways.
fn watch_showing(e: &Engine, win: ObjectId, st: &Rc<WinState>) -> Result<(), EngineError> {
    {
        let st = st.clone();
        e.watch(win, Window::VISIBLE.index, move |e, v| {
            if !st.is_own() {
                let show = || st.told().unwrap_or(st.wanted.get());
                present(e, win, v.to_boolean().then(show));
            }
        })?;
    }
    let st = st.clone();
    e.watch(win, Window::VISIBILITY.index, move |e, v| {
        if !st.is_own() {
            present(
                e,
                win,
                match v.to_number() as i32 {
                    HIDDEN => None,
                    AUTOMATIC => Some(WINDOWED),
                    v => Some(v.clamp(WINDOWED, FULL_SCREEN)),
                },
            );
        }
    })?;
    Ok(())
}

/// The windows made for roots that are no `Window`, by root.
#[derive(Default)]
struct StandIns {
    made: std::cell::RefCell<Vec<(ObjectId, ObjectId)>>,
    /// Counts them, for those who said what a root's window would.
    count: Cell<Option<ljos_engine::NodeId>>,
}

fn stand_ins_count(e: &Engine) -> Option<ljos_engine::NodeId> {
    let made = e.extension::<StandIns>();
    if made.count.get().is_none() {
        let g = e.graph();
        made.count.set(g.property(g.root(), Value::Int(0)).ok());
    }
    made.count.get()
}

fn read_stand_ins_made(e: &Engine) {
    if let Some(n) = stand_ins_count(e) {
        e.graph().get(n);
    }
}

/// The `Window` made for the plain `root`, if `Window.window` was read.
pub(crate) fn stand_in_made(engine: &Engine, root: ObjectId) -> Option<ObjectId> {
    let made = engine.extension::<StandIns>();
    let mut made = made.made.borrow_mut();
    made.retain(|(r, w)| engine.is_alive(*r) && engine.is_alive(*w));
    made.iter().find(|(r, _)| *r == root).map(|(_, w)| *w)
}

/// The plain root `win` was made for, when it is a stand-in.
pub(crate) fn stand_in_root(engine: &Engine, win: ObjectId) -> Option<ObjectId> {
    let made = engine.extension::<StandIns>();
    let made = made.made.borrow();
    made.iter().find(|(_, w)| *w == win).map(|(r, _)| *r)
}

/// What `Window.window` is for a tree whose top is no `Window`: a real one
/// to QML, whose host is the shell's window for the root. It is in no tree
/// and no list of windows, so nothing shows it and no host opens a second
/// window for it. Its contents are the root.
fn stand_in(engine: &Engine, root: ObjectId) -> Option<ObjectId> {
    if let Some(found) = stand_in_made(engine, root) {
        return Some(found);
    }
    let e = engine;
    let win = e
        .create_native_incomplete(Window::default(), Some(root))
        .ok()?;
    let count = {
        let made = e.extension::<StandIns>();
        let mut made = made.made.borrow_mut();
        made.push((root, win));
        made.len()
    };
    let st = state_of(e, win)?;
    st.wanted.set(WINDOWED);
    st.surfaced.set(true);
    st.showing.set(true);
    st.root.set(true);
    st.own(|| {
        put(e, win, Window::VISIBLE.index, Value::Bool(true));
        put(e, win, Window::VISIBILITY.index, Value::Int(WINDOWED));
    });
    put(e, win, Window::CONTENT_ITEM.index, Value::Object(root));
    write_screen(e, win, WindowSystem::of(e).screen(e, 0));
    let bound = watch_showing(e, win, &st)
        .and_then(|()| {
            // The window is as large as the root until asked to be
            // otherwise, and again when the root changes: an effect, as
            // going full screen writes the size and a binding would end.
            e.effect_in(win, move |e| {
                let (w, h) = (
                    num(e, root, Item::WIDTH.index),
                    num(e, root, Item::HEIGHT.index),
                );
                e.untrack(|| {
                    put(e, win, Item::WIDTH.index, Value::Real(w));
                    put(e, win, Item::HEIGHT.index, Value::Real(h));
                });
            })
        })
        .and_then(|_| {
            let att = e.attached_object(root, &MetaRef::Static(Window::static_meta()))?;
            e.bind_initial(win, Window::ACTIVE.index, move |e| {
                e.read(att, WindowAttached::ACTIVE.index)
            })?;
            e.bind_initial(win, Window::ACTIVE_FOCUS_ITEM.index, move |e| {
                e.read(att, WindowAttached::ACTIVE_FOCUS_ITEM.index)
            })
        })
        .and_then(|()| {
            e.effect_in(win, move |e| {
                let sys = WindowSystem::of(e);
                let _ = sys.spec_tracked(e, win);
                sys.notify();
            })
            .map(|_| ())
        });
    check(e, "Window", bound);
    if let Some(n) = stand_ins_count(e) {
        e.graph().set(n, Value::Int(count as i32));
    }
    Some(win)
}

fn init_window(engine: &Engine, win: ObjectId) -> Result<(), EngineError> {
    let e = engine;
    let Some(st) = state_of(e, win) else {
        return Ok(());
    };
    let sys = WindowSystem::of(e);
    let hosted = sys.is_hosted();
    let parent = e.untrack(|| e.visual_parent(win));
    let alone = st.container.get().is_none() && enclosing_window(e, win).is_none();
    st.root.set(is_loaded_root(e, win, &st));
    let in_plain = alone && !st.root.get();
    sys.add(win);

    if is_unset(e, win, Window::TRANSIENT_PARENT.index) && st.container.get().is_none() {
        let inside = enclosing_window(e, win).map_or(Value::Null, Value::Object);
        e.write_internal(
            win,
            Window::TRANSIENT_PARENT.index,
            inside,
            WriteKind::Initial,
        )?;
    }
    write_screen(e, win, sys.screen(e, 0));

    st.placed
        .set(!is_unset(e, win, Window::X.index) || !is_unset(e, win, Window::Y.index));
    for prop in [Window::X.index, Window::Y.index] {
        let st = st.clone();
        e.watch(win, prop, move |e, _| {
            if !st.is_own() {
                st.placed.set(true);
                WindowSystem::of(e).notify();
            }
        })?;
    }

    // With a host a window is a tree of its own, wherever it was declared.
    if hosted && parent.is_some() && st.container.get().is_none() {
        set_parent_item(e, win, None)?;
    }
    if !hosted && parent.is_none() {
        let st = st.clone();
        e.call_at(e.now(), move |e| adopt_loose(e, win, &st));
    }

    restore::restore(e, win, &st)?;
    watch_showing(e, win, &st)?;
    {
        let st = st.clone();
        e.watch(win, Window::TRANSIENT_PARENT.index, move |e, _| {
            if let Some(told) = st.told()
                && st.goes_by_its_own_say()
                && !belongs_to_hidden(e, win)
            {
                present(e, win, Some(told));
            }
        })?;
    }
    let (visible, visibility) = e.untrack(|| {
        (
            flag(e, win, Window::VISIBLE.index),
            num(e, win, Window::VISIBILITY.index) as i32,
        )
    });
    if st.container.get().is_some() {
        // Its container shows it, or not.
        if visibility >= WINDOWED {
            st.wanted.set(visibility.min(FULL_SCREEN));
        }
        let shown = if visible { st.wanted.get() } else { HIDDEN };
        st.own(|| put(e, win, Window::VISIBILITY.index, Value::Int(shown)));
    } else {
        let showing = st.showing.get();
        if !showing && st.asked.get() == Asked::NOTHING {
            // Made by native code, whose values no setter saw.
            st.asked.set(Asked {
                visible,
                visibility: visibility.clamp(AUTOMATIC, FULL_SCREEN),
            });
        }
        let show = if showing {
            Some(visibility.max(WINDOWED))
        } else {
            st.told().filter(|_| !belongs_to_hidden(e, win))
        };
        match show {
            Some(show) => {
                // Declared visible and in no other window it is shown from
                // the start: it takes the keyboard below, from nobody.
                if alone && visible {
                    st.showing.set(true);
                }
                present(e, win, Some(show));
            }
            // `AutomaticVisibility` on a window nothing shows reads as
            // hidden.
            None => st.own(|| {
                put(e, win, Window::VISIBLE.index, Value::Bool(false));
                put(e, win, Window::VISIBILITY.index, Value::Int(HIDDEN));
            }),
        }
    }

    for prop in [
        Window::MINIMUM_WIDTH.index,
        Window::MINIMUM_HEIGHT.index,
        Window::MAXIMUM_WIDTH.index,
        Window::MAXIMUM_HEIGHT.index,
    ] {
        e.watch(win, prop, move |e, _| apply_limits(e, win))?;
    }
    apply_limits(e, win);

    // The keys of a tree go to its top's focus item: a window that is a
    // tree of its own, or the root of what was loaded, is that item, and
    // so is a window that starts shown.
    let shown = e.untrack(|| flag(e, win, Window::VISIBLE.index));
    if hosted || st.root.get() || shown {
        force_active_focus(e, win, FocusReason::Other);
    }

    let attached = e
        .attached_object(win, &MetaRef::Static(Window::static_meta()))
        .ok();
    st.attached.set(attached);
    {
        let st = st.clone();
        e.effect_in(win, move |e| {
            let sys = WindowSystem::of(e);
            let parent = e.visual_parent(win);
            let contained = st.container.get().is_some();
            if parent.is_some() {
                if sys.is_hosted() && !contained {
                    // Runs again without the parent.
                    check(e, "Window", e.untrack(|| set_parent_item(e, win, None)));
                    // Among another window's items the keys were somebody
                    // else's, and it may have lost its claim to them
                    // there: in its own tree they are its own.
                    e.untrack(|| force_active_focus(e, win, FocusReason::Other));
                    return;
                }
                if !contained
                    && (st.root.get() || in_plain)
                    && !st.adopted.replace(true)
                    && (st.root.get() || e.untrack(|| flag(e, win, Window::VISIBLE.index)))
                {
                    // Loaded into a scene that shows other things too:
                    // the newest window is the active one.
                    e.untrack(|| force_active_focus(e, win, FocusReason::ActiveWindow));
                }
            }
            let visible = flag(e, win, Window::VISIBLE.index);
            // Without a host the root of what was loaded is what its scene
            // shows, shown or not; any other window is seen while shown.
            let seen = (sys.is_hosted() && !contained) || st.root.get() || visible;
            check(
                e,
                "Window",
                e.untrack(|| set_computed(e, win, Item::VISIBLE.index, Value::Bool(seen))),
            );
            let keys = flag(e, win, Item::ACTIVE_FOCUS.index);
            st.self_active.set(visible && keys);
            // What follows reads these.
            let _ = e.read(win, Window::TRANSIENT_PARENT.index);
            if let Some(att) = attached {
                let _ = e.read(att, WindowAttached::ACTIVE_FOCUS_ITEM.index);
            }
            e.untrack(|| activity(e));
        })?;
    }

    // Follows `backdrop` and Reduce Transparency; the host's say comes
    // through `WindowSystem::set_backdrop_support`.
    e.effect_in(win, move |e| show_effective_backdrop(e, win))?;

    if hosted {
        e.effect_in(win, move |e| {
            let sys = WindowSystem::of(e);
            let _ = sys.spec_tracked(e, win);
            sys.notify();
        })?;
    }
    sys.notify();
    Ok(())
}

/// Writes what the window system draws behind `win`
/// (`Window.effectiveBackdrop`), reading the request and the setting.
fn show_effective_backdrop(e: &Engine, win: ObjectId) {
    let asked = WindowBackdrop::from_qt(num(e, win, Window::BACKDROP.index) as i32);
    let drawn = if ljos_quick::reduced_transparency(e) {
        WindowBackdrop::None
    } else {
        WindowSystem::of(e).backdrop_support().drawn(asked)
    };
    let v = Value::Int(drawn.qt_value());
    check(
        e,
        "Window",
        e.untrack(|| set_computed(e, win, Window::EFFECTIVE_BACKDROP.index, v)),
    );
}

/// Without a host, a window made with no parent (`createObject(null)`)
/// that no scene shows is an item of the first tree a scene does show,
/// as a window declared there would be: only in a scene are its items
/// laid out. It is asked once the work that made the window is over,
/// since whoever loads a file shows its root only after the root is
/// complete; Qt too lays such a window out only after `createObject`
/// returned.
fn adopt_loose(engine: &Engine, win: ObjectId, st: &WinState) {
    if !engine.is_alive(win) || WindowSystem::of(engine).is_hosted() {
        return;
    }
    engine.untrack(|| {
        if engine.visual_parent(win).is_some() || window_of(engine, win).is_some() {
            return;
        }
        let Some(top) = window_roots(engine).into_iter().find(|r| *r != win) else {
            return;
        };
        // It is not the root of what was loaded, which a scene shows
        // whether it is shown or not.
        st.root.set(false);
        check(engine, "Window", set_parent_item(engine, win, Some(top)));
    });
}

/// The window an item is in: the nearest one above it. What a popup shows
/// is in the window of the popup's parent, as in Qt, where the popup's
/// item is in that window's overlay. A window in a `WindowContainer` has
/// no overlay of its own, so there the layer would lead elsewhere.
fn window_above(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let mut cur = item;
    for _ in 0..DEPTH {
        if is_a::<Window>(engine, cur) {
            return Some(cur);
        }
        if let Some(parent) = crate::popup::popup_of(engine, cur)
            .and_then(|p| object(engine, p, crate::popup::Popup::PARENT.index))
        {
            cur = parent;
            continue;
        }
        match engine.visual_parent(cur) {
            Some(p) => cur = p,
            None => {
                let host = ljos_quick::layer_host(engine, cur)?;
                if host == cur {
                    return None;
                }
                cur = host;
            }
        }
    }
    None
}

/// Says of every window whether it is the active one, and which item its
/// keys go to. A window is active while the keys go to it, to a window it
/// belongs to or to one that belongs to it
/// (doc.qt.io/qt-6/qwindow.html#isActive).
fn activity(engine: &Engine) {
    let sys = WindowSystem::of(engine);
    let wins = sys.windows(engine);
    let keyed: Vec<ObjectId> = wins
        .iter()
        .copied()
        .filter(|w| state_of(engine, *w).is_some_and(|s| s.self_active.get()))
        .collect();
    let chains: Vec<(ObjectId, Vec<ObjectId>)> = keyed
        .iter()
        .map(|w| (*w, transient_chain(engine, *w)))
        .collect();
    for win in wins {
        let visible = flag(engine, win, Window::VISIBLE.index);
        let own = transient_chain(engine, win);
        let active = visible
            && chains
                .iter()
                .any(|(k, above)| *k == win || above.contains(&win) || own.contains(k));
        // The tree says where the keys go before the items hear of it,
        // so this is right whichever of them is told first.
        let focus = keyed
            .contains(&win)
            .then(|| state_of(engine, win)?.attached.get())
            .flatten()
            .and_then(|att| object(engine, att, WindowAttached::ACTIVE_FOCUS_ITEM.index))
            .filter(|f| window_above(engine, *f) == Some(win));
        check(
            engine,
            "Window.active",
            set_computed(engine, win, Window::ACTIVE.index, Value::Bool(active)),
        );
        check(
            engine,
            "Window.activeFocusItem",
            set_computed(
                engine,
                win,
                Window::ACTIVE_FOCUS_ITEM.index,
                focus.map_or(Value::Null, Value::Object),
            ),
        );
    }
}

/// The window `item` is in: the nearest `Window` above it, or else the top
/// of the tree a scene shows it in, which is the window then (tracked).
fn window_for(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    window_above(engine, item).or_else(|| window_of(engine, item))
}

/// The item all of the window with the top item `top` is in: `top` itself
/// where a scene shows a plain item.
pub(crate) fn root_of(engine: &Engine, top: ObjectId) -> ObjectId {
    if !is_a::<Window>(engine, top) {
        return top;
    }
    // One is refused only while its window goes away.
    ljos_quick::ensure_window_root(engine, top).unwrap_or(top)
}

/// Binds what `Window.` tells an item of its window beyond focus, which
/// `ljos_quick` binds.
///
/// The content item is the item every other item of the window hangs
/// from, which the overlay names as its parent ([`root_of`]). For an
/// `ApplicationWindow` that is not its `contentItem`, which lies between
/// the header and the footer (Qt 6.11.2 reads the same); what
/// `ApplicationWindow.` attaches names that one.
///
/// `item` says which item's window is meant: the item itself, or for a
/// popup the item it is placed in at the time (tracked).
pub(crate) fn bind_attached(
    engine: &Engine,
    item: impl Fn(&Engine) -> Option<ObjectId> + Copy + 'static,
    att: ObjectId,
) -> Result<(), EngineError> {
    let e = engine;
    let window_for = move |e: &Engine| item(e).and_then(|i| window_for(e, i));
    e.bind_initial(att, WindowAttached::WINDOW.index, move |e| {
        // A top that is no `Window` is what the items hang from, but what
        // shows it is the window made for it, when something asks.
        window_for(e)
            .and_then(|w| {
                if is_a::<Window>(e, w) {
                    Some(w)
                } else {
                    e.untrack(|| stand_in(e, w))
                }
            })
            .map_or(Value::Null, Value::Object)
    })?;
    e.bind_initial(att, WindowAttached::CONTENT_ITEM.index, move |e| {
        // Of an `ApplicationWindow` too it is the item all of it is in, bars
        // and all, and not the window's `contentItem`.
        window_for(e).map_or(Value::Null, |w| {
            let root = e.untrack(|| root_of(e, w));
            Value::Object(root)
        })
    })?;
    // These say the same of a plain root as its window would, so that an
    // item asking only them makes none. Once there is one, it says.
    let told = move |e: &Engine| {
        let w = window_for(e)?;
        Some(if is_a::<Window>(e, w) {
            (w, true)
        } else {
            read_stand_ins_made(e);
            stand_in_made(e, w).map_or((w, false), |s| (s, true))
        })
    };
    for (prop, size) in [
        (WindowAttached::WIDTH.index, Item::WIDTH.index),
        (WindowAttached::HEIGHT.index, Item::HEIGHT.index),
    ] {
        e.bind_initial(att, prop, move |e| {
            Value::Int(told(e).map_or(0, |(w, _)| num(e, w, size) as i32))
        })?;
    }
    e.bind_initial(att, WindowAttached::VISIBILITY.index, move |e| {
        Value::Int(match told(e) {
            Some((w, true)) => num(e, w, Window::VISIBILITY.index) as i32,
            Some((_, false)) => WINDOWED,
            None => HIDDEN,
        })
    })?;
    Ok(())
}

/// Binds what `ApplicationWindow.` tells of the application window an item
/// is in: nothing where the nearest window is another kind of one.
fn bind_app_attached(
    engine: &Engine,
    item: impl Fn(&Engine) -> Option<ObjectId> + Copy + 'static,
    att: ObjectId,
) -> Result<(), EngineError> {
    let window = move |e: &Engine| {
        item(e)
            .and_then(|i| window_above(e, i))
            .filter(|w| is_a::<ApplicationWindow>(e, *w))
    };
    engine.bind_initial(att, ApplicationWindowAttached::WINDOW.index, move |e| {
        window(e).map_or(Value::Null, Value::Object)
    })?;
    engine.bind_initial(
        att,
        ApplicationWindowAttached::CONTENT_ITEM.index,
        move |e| {
            window(e).map_or(Value::Null, |w| {
                // Asked for before the window completes, it is made now.
                let reached = e.untrack(|| content_item_reached(e, w));
                check(e, "ApplicationWindow", reached);
                e.read(w, Window::CONTENT_ITEM.index)
            })
        },
    )?;
    for (prop, of) in [
        (
            ApplicationWindowAttached::ACTIVE_FOCUS_CONTROL.index,
            ApplicationWindow::ACTIVE_FOCUS_CONTROL.index,
        ),
        (
            ApplicationWindowAttached::HEADER.index,
            ApplicationWindow::HEADER.index,
        ),
        (
            ApplicationWindowAttached::FOOTER.index,
            ApplicationWindow::FOOTER.index,
        ),
        (
            ApplicationWindowAttached::MENU_BAR.index,
            ApplicationWindow::MENU_BAR.index,
        ),
    ] {
        engine.bind_initial(att, prop, move |e| {
            window(e)
                .and_then(|w| object(e, w, of))
                .map_or(Value::Null, Value::Object)
        })?;
    }
    Ok(())
}

/// The control the keys of `win` go to: the nearest one the item with
/// active focus is in, which may be the item that draws a popup
/// (tracked).
fn active_focus_control(engine: &Engine, win: ObjectId) -> Option<ObjectId> {
    let mut cur = object(engine, win, Window::ACTIVE_FOCUS_ITEM.index)?;
    for _ in 0..DEPTH {
        if is_a::<Control>(engine, cur)
            || is_a::<TextField>(engine, cur)
            || is_a::<TextArea>(engine, cur)
            || crate::popup::popup_of(engine, cur).is_some()
        {
            return Some(cur);
        }
        if is_a::<Window>(engine, cur) {
            return None;
        }
        cur = engine.visual_parent(cur)?;
    }
    None
}

/// What `ApplicationWindow.` attaches. It reads popups, so it is the
/// controls' to register and no part of the window's own types.
pub(crate) fn register_app_attached(engine: &Engine) {
    engine.on_attached_created_of::<ApplicationWindowAttached>(|e, obj, att| {
        // A window is in none itself (Qt 6.11.2 reads null of one).
        if is_a::<Window>(e, obj) {
            return true;
        }
        let bound = if is_item(e, obj) {
            bind_app_attached(e, move |_| Some(obj), att)
        } else if is_a::<crate::popup::Popup>(e, obj) {
            let parent = move |e: &Engine| object(e, obj, crate::popup::Popup::PARENT.index);
            bind_app_attached(e, parent, att)
        } else {
            Ok(())
        };
        check(e, "ApplicationWindow", bound);
        true
    });
}

/// [`crate::registration::WINDOW`].
pub(crate) fn register_part(engine: &Engine) {
    // Replaces the attached-only `Window` of `ljos_quick` with one that can
    // also be a root; the attached properties are the same type. Ljós's API
    // has it as it is (docs/DIALECT.md §4.14).
    for (uri, version) in [
        ("QtQuick", ljos_engine::Version::new(2, 15)),
        ("QtQuick.Window", ljos_engine::Version::new(2, 15)),
        (ljos_quick::ljos_ui::MODULE, ljos_engine::Version::new(1, 0)),
    ] {
        engine.register_type(uri, version, MetaRef::Static(Window::static_meta()));
    }
    // A file that imports `QtQuick.Window` has what `QtQuick` has.
    engine.register_import("QtQuick.Window", "QtQuick");
    inherit::register(engine);
    engine.register_made_when_reached(Window::static_meta(), |e, window, name| {
        if name == "contentItem" {
            check(e, name, content_item_reached(e, window));
        }
    });
    engine.on_attached_created_of::<WindowAttached>(|e, item, att| {
        if is_item(e, item) {
            check(e, "Window", bind_attached(e, move |_| Some(item), att));
        }
        true
    });
    // Ljós's API shows another window in its layout as Qt Quick does, and
    // names what `closing` gives for a handler's parameter
    // (docs/DIALECT.md §4.14).
    for (uri, version) in [
        ("QtQuick", ljos_engine::Version::new(2, 15)),
        (ljos_quick::ljos_ui::MODULE, ljos_engine::Version::new(1, 0)),
    ] {
        for meta in [WindowContainer::static_meta(), CloseEvent::static_meta()] {
            engine.register_type(uri, version, MetaRef::Static(meta));
        }
    }
    ljos_quick::register_window_position(engine, |e, item| {
        let w = window_above(e, item)?;
        e.with(w, |w: &Window| ljos_engine::Point {
            x: f64::from(w.x),
            y: f64::from(w.y),
        })
        .ok()
    });
    ljos_quick::register_backdrop(engine, MetaRef::Static(Window::static_meta()));
    ljos_quick::register_window_type(engine, MetaRef::Static(Window::static_meta()));
    ljos_quick::register_window_root(
        engine,
        MetaRef::Static(Window::static_meta()),
        ljos_quick::WindowRootHooks {
            made: |e, win, root| {
                let has = object(e, win, Window::CONTENT_ITEM.index).is_some();
                if has || is_a::<ApplicationWindow>(e, win) {
                    return Ok(());
                }
                e.write_internal(
                    win,
                    Window::CONTENT_ITEM.index,
                    Value::Object(root),
                    WriteKind::Initial,
                )
            },
            content: |e, win| {
                e.untrack(|| {
                    content_item_reached(e, win)?;
                    match object(e, win, Window::CONTENT_ITEM.index) {
                        Some(content) => Ok(content),
                        None => ljos_quick::ensure_window_root(e, win),
                    }
                })
            },
        },
    );
    ljos_quick::register_window_contained(engine, |e, w| {
        state_of(e, w).is_some_and(|st| st.container.get().is_some())
    });
    ljos_quick::focus::register_focus_scope(engine, MetaRef::Static(Window::static_meta()));
    swapped::register(engine);
    app::register(engine);
}

/// What `ApplicationWindow.` attaches to an item or a popup: the
/// application window it is in and that window's parts, or null outside
/// one. Unlike `Window.contentItem`, `contentItem` is the window's own,
/// between the bars.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "ApplicationWindowAttached")]
pub struct ApplicationWindowAttached {
    #[ljos(base)]
    pub base: QtObject,
    #[ljos(notify, readonly, object = "ApplicationWindow")]
    pub window: Option<ObjectId>,
    #[ljos(notify, readonly, object = "Item")]
    pub content_item: Option<ObjectId>,
    #[ljos(notify, readonly, object = "Item")]
    pub active_focus_control: Option<ObjectId>,
    #[ljos(notify, readonly, object = "Item")]
    pub header: Option<ObjectId>,
    #[ljos(notify, readonly, object = "Item")]
    pub footer: Option<ObjectId>,
    #[ljos(notify, readonly, object = "Item")]
    pub menu_bar: Option<ObjectId>,
}

/// `ApplicationWindow`: a window with a header, a footer and a
/// background, whose children go between the two bars.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "ApplicationWindow",
    extends = Window,
    attached = ApplicationWindowAttached,
    default = "contentData"
)]
pub struct ApplicationWindow {
    #[ljos(base)]
    pub window: Window,
    #[ljos(notify, reset = inherit::FONT_RESET)]
    pub font: Font,
    /// What the controls in the window have until they are given one.
    #[ljos(notify, reset = inherit::LOCALE_RESET)]
    pub locale: Value,
    #[ljos(notify, holds = "Item")]
    pub background: Option<ObjectId>,
    #[ljos(notify, holds = "Item")]
    pub header: Option<ObjectId>,
    #[ljos(notify, holds = "Item")]
    pub footer: Option<ObjectId>,
    /// Lies across the top of the window, above the header.
    #[ljos(notify, holds = "Item")]
    pub menu_bar: Option<ObjectId>,
    /// The control the item with active focus is in, or the item that
    /// draws the popup it is in.
    #[ljos(notify, readonly, object = "Item")]
    pub active_focus_control: Option<ObjectId>,
    #[ljos(
        notify,
        list,
        append = window_append,
        insert = window_insert,
        remove = window_remove,
        replaces,
        holds = "QtObject"
    )]
    pub content_data: LjosList,
    #[ljos(
        notify,
        list,
        append = window_children_append,
        insert = window_insert,
        remove = window_remove,
        replaces,
        holds = "QtQuick.Item"
    )]
    pub content_children: LjosList,
}

pub(crate) const HOST: Host = Host {
    content_item: Window::CONTENT_ITEM.index,
    content_data: ApplicationWindow::CONTENT_DATA.index,
    content_children: ApplicationWindow::CONTENT_CHILDREN.index,
    follows: false,
    owns: true,
};

fn window_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    host_append(cx, child, HOST)
}

fn window_children_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    host_children_append(cx, child, HOST)
}

fn window_insert(cx: &Cx, child: ObjectId, anchor: ObjectId) -> Result<(), EngineError> {
    host_insert(cx, child, anchor, HOST)
}

fn window_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    host_remove(cx, child, HOST)
}

/// How far down the header of an application window begins: below the
/// menu bar (tracked).
fn header_top(engine: &Engine, win: ObjectId) -> f64 {
    bar_height(engine, win, ApplicationWindow::MENU_BAR.index)
}

/// Where the content of an application window is: all of it but the
/// bars (tracked).
fn content_rect(engine: &Engine, win: ObjectId) -> [f64; 4] {
    let top = header_top(engine, win) + bar_height(engine, win, ApplicationWindow::HEADER.index);
    let bottom = bar_height(engine, win, ApplicationWindow::FOOTER.index);
    [
        0.0,
        top,
        num(engine, win, Item::WIDTH.index),
        (num(engine, win, Item::HEIGHT.index) - top - bottom).max(0.0),
    ]
}

#[ljos_impl]
impl ApplicationWindow {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        settle_parts(e, obj);
        host_complete(e, obj, HOST)?;
        e.bind_initial(
            obj,
            ApplicationWindow::ACTIVE_FOCUS_CONTROL.index,
            move |e| active_focus_control(e, obj).map_or(Value::Null, Value::Object),
        )?;
        manage_part(
            e,
            obj,
            ApplicationWindow::BACKGROUND.index,
            PartKind::Background(None),
        )?;
        manage_part(
            e,
            obj,
            Window::CONTENT_ITEM.index,
            PartKind::Content(content_rect),
        )?;
        // The menu bar over the header (`z` 2 and 1 on Qt 6.11.2).
        manage_part(
            e,
            obj,
            ApplicationWindow::MENU_BAR.index,
            PartKind::Across(2.0, |_, _| 0.0),
        )?;
        manage_part(
            e,
            obj,
            ApplicationWindow::HEADER.index,
            PartKind::Across(1.0, header_top),
        )?;
        manage_part(e, obj, ApplicationWindow::FOOTER.index, PartKind::Footer)?;
        inherit::attach(e, obj, Kind::ApplicationWindow, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree is walked as deep as anywhere else in the controls: an item
    /// 300 levels into a window is in it.
    #[test]
    fn an_item_deep_in_a_window_is_under_it() {
        let e = Engine::new();
        ljos_quick::register(&e);
        let top = e.create_native(Item::default(), None).unwrap();
        let mut leaf = top;
        for _ in 0..300 {
            let child = e.create_native(Item::default(), None).unwrap();
            e.set_visual_parent(child, Some(leaf)).unwrap();
            leaf = child;
        }
        assert!(is_under(&e, leaf, top));
    }

    /// A file of Ljós's API and one of Qt Quick make the same container.
    #[test]
    fn ljos_ui_s_window_container_is_qt_quick_s() {
        let e = Engine::new();
        ljos_quick::register(&e);
        crate::register(&e);
        let ours = e
            .lookup_type(ljos_quick::ljos_ui::MODULE, "WindowContainer")
            .expect("registered");
        let qt = e
            .lookup_type("QtQuick", "WindowContainer")
            .expect("registered");
        assert!(MetaRef::ptr_eq(&ours, &qt));
        assert!(MetaRef::ptr_eq(
            &ours,
            &MetaRef::Static(WindowContainer::static_meta())
        ));
    }
}
