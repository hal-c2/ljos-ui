//! [`WinitHost`]: the host for the desktop, on winit.
//!
//! The loop waits ([`ControlFlow::Wait`] or `WaitUntil`); it is never set
//! to poll. A window redraws when the application asks for it
//! ([`HostControl::request_redraw`]) or the platform does.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{
    ElementState, Ime, MouseButton, MouseScrollDelta, StartCause, TouchPhase as WinitTouchPhase,
    WindowEvent as Raw,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, PhysicalKey};
use winit::monitor::MonitorHandle;
use winit::window::WindowButtons as Buttons;
use winit::window::{Fullscreen, ResizeDirection, Theme, UserAttentionType, Window};

use crate::event::{
    AppState, ButtonState, Event, Insets, Key, KeyEvent, Modifiers, PointerButton, PointerEvent,
    PointerKind, TextEvent, TouchEvent, TouchPhase, WheelDelta, WindowEvent,
};
use crate::schedule::{Schedule, Sleep};
use crate::window::{
    Backdrop, Capabilities, ClientArea, Icon, Screen, WindowAttributes, WindowButtons,
    WindowChange, WindowId, WindowLevel, WindowState,
};
use crate::{HostApp, HostControl, HostError, PlatformHost, Wake, Waker};

/// The desktop host. `U` is what other threads post into the loop; it is
/// made from [`Wake`] so that the host's waker can post one.
pub struct WinitHost<U: 'static> {
    event_loop: EventLoop<U>,
    /// What the system draws behind a window, heard from the start so that
    /// the first answer is already the compositor's.
    backdrops: platform::Backdrops,
}

impl<U: 'static> std::fmt::Debug for WinitHost<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WinitHost").finish_non_exhaustive()
    }
}

impl<U: From<Wake> + Send + 'static> WinitHost<U> {
    /// Connects to the display. Call it on the main thread: some platforms
    /// allow the loop nowhere else.
    ///
    /// # Errors
    /// There is no display, or the platform refused.
    pub fn new() -> Result<Self, HostError> {
        Self::with_x11_preferred(false)
    }

    /// As [`WinitHost::new`], on X11 rather than Wayland when `prefer_x11`
    /// and the session has both, which XWayland gives: winit 0.30 has no
    /// drag-and-drop on Wayland, and on X11 it has file drops. Without an
    /// X display, the feature `x11`, or on other platforms, the same as
    /// [`WinitHost::new`].
    ///
    /// # Errors
    /// There is no display, or the platform refused.
    pub fn with_x11_preferred(prefer_x11: bool) -> Result<Self, HostError> {
        Self::with_options(prefer_x11, false)
    }

    /// As [`WinitHost::with_x11_preferred`], and with `own_menu` the
    /// application's menu bar on macOS is the application's alone: winit
    /// puts its own in place when the loop starts, over one the
    /// application set while it was being built. Elsewhere `own_menu`
    /// changes nothing.
    ///
    /// # Errors
    /// There is no display, or the platform refused.
    pub fn with_options(prefer_x11: bool, own_menu: bool) -> Result<Self, HostError> {
        let mut builder = EventLoop::<U>::with_user_event();
        let display = std::env::var_os("DISPLAY");
        if chooses_x11(prefer_x11, display.as_deref()) {
            platform::use_x11(&mut builder);
        }
        #[cfg(target_os = "macos")]
        if own_menu {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_default_menu(false);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = own_menu;
        let event_loop = builder
            .build()
            .map_err(|e| HostError::Loop(platform::refused(e.to_string())))?;
        let proxy = event_loop.create_proxy();
        // A send fails only once the loop has ended, when there is nothing
        // left to tell.
        let backdrops = platform::Backdrops::watch(
            platform::loop_is_wayland(&event_loop),
            Box::new(move || drop(proxy.send_event(U::from(Wake)))),
        );
        Ok(Self {
            event_loop,
            backdrops,
        })
    }

    /// The loop speaks Wayland rather than X11 (always false off Linux and
    /// the BSDs).
    pub fn is_wayland(&self) -> bool {
        platform::loop_is_wayland(&self.event_loop)
    }

    /// A window with a frame has a plain one, without its title: the
    /// compositor draws no frames, and the program is built without the
    /// feature `title-bar`.
    pub fn draws_plain_frames(&self) -> bool {
        cfg!(not(feature = "title-bar")) && self.backdrops.leaves_frames()
    }

    /// Posts messages into the loop from any thread. A UI layer that has
    /// winit integration of its own (an accessibility adapter) takes this.
    pub fn proxy(&self) -> EventLoopProxy<U> {
        self.event_loop.create_proxy()
    }

    /// The display, for what is set up on it before the loop runs (a
    /// graphics instance, on another thread).
    pub fn display_handle(&self) -> winit::event_loop::OwnedDisplayHandle {
        self.event_loop.owned_display_handle()
    }
}

impl<U: From<Wake> + Send + 'static> PlatformHost for WinitHost<U> {
    type Raw = Raw;
    type User = U;
    type Control<'a> = WinitControl<'a, U>;

    fn capabilities(&self) -> Capabilities {
        capabilities(
            platform::loop_is_wayland(&self.event_loop),
            self.backdrops.support(),
        )
    }

    fn waker(&self) -> Waker {
        let proxy = self.event_loop.create_proxy();
        // A send fails only once the loop has ended, when there is nothing
        // left to wake.
        Waker::new(move || drop(proxy.send_event(U::from(Wake))))
    }

    fn run<A: HostApp<Self>>(self, app: A) -> Result<(), HostError> {
        let Self {
            event_loop,
            backdrops,
        } = self;
        let proxy = event_loop.create_proxy();
        #[cfg(target_os = "macos")]
        {
            let waker = event_loop.create_proxy();
            appkit_reopen::install(Box::new(move || drop(waker.send_event(U::from(Wake)))));
            // Before the loop runs: AppKit hands over the links the
            // application is launched at while it finishes launching.
            let waker = event_loop.create_proxy();
            appkit_open_urls::install(Box::new(move || drop(waker.send_event(U::from(Wake)))));
        }
        // Until the application asks for a time, the loop sleeps.
        event_loop.set_control_flow(ControlFlow::Wait);
        let mut runner = Runner {
            app,
            state: State {
                backdrops,
                ..State::default()
            },
            proxy,
        };
        event_loop
            .run_app(&mut runner)
            .map_err(|e| HostError::Loop(e.to_string()))
    }
}

/// Whether to ask winit for X11: when the application prefers it and there
/// is an X display to speak to. Without one winit's own choice stays, which
/// is Wayland when the session has it.
fn chooses_x11(prefer_x11: bool, display: Option<&std::ffi::OsStr>) -> bool {
    prefer_x11 && display.is_some_and(|d| !d.is_empty())
}

/// `backdrops` is what the system draws behind a window: a blur, glass.
fn capabilities(wayland: bool, backdrops: (bool, bool)) -> Capabilities {
    Capabilities {
        multi_window: true,
        window_position: !wayland,
        activation: true,
        window_levels: true,
        window_kinds: platform::HAS_WINDOW_KINDS && !wayland,
        modal_windows: false,
        ime: true,
        touch: true,
        // AppKit's title bar over an expanded client area (#731).
        insets: cfg!(target_os = "macos"),
        back: false,
        file_drops: !wayland,
        blur_backdrop: backdrops.0,
        glass_backdrop: backdrops.1,
    }
}

/// The windows of a running loop and what it wakes for.
#[derive(Default)]
struct State {
    windows: BTreeMap<WindowId, Arc<Window>>,
    ids: HashMap<winit::window::WindowId, WindowId>,
    next_id: u64,
    schedule: Schedule,
    exit: bool,
    /// Windows that have the keyboard: the application is active while
    /// there is one.
    focused: BTreeSet<WindowId>,
    app_state: Option<AppState>,
    /// Where the pointer was last seen in each window.
    pointer: HashMap<WindowId, [f64; 2]>,
    keyboardless: Keyboardless,
    /// The icons of windows that winit does not set.
    icons: platform::Icons,
    /// Each window's frame as last asked: decorated, its client area, and
    /// its title bar's buttons.
    frames: HashMap<WindowId, (bool, ClientArea, WindowButtons)>,
    /// Windows whose buttons changed while they filled the screen: they
    /// get them once they are out of it (#1355).
    buttons_after_full_screen: BTreeSet<WindowId>,
    /// The safe area each window was last said to have, and the windows
    /// whose title bar may have changed since: they are looked at once
    /// the loop is about to wait, and told only of a change.
    insets: HashMap<WindowId, [f64; 4]>,
    insets_stale: BTreeSet<WindowId>,
    backdrops: platform::Backdrops,
}

/// Which window is active on a seat that has no keyboard.
///
/// winit hears of focus only from the keyboard (on Wayland, `wl_keyboard`
/// enter and leave; the toplevel's `activated` state is not passed on), so
/// on a seat with only a pointer or a touch screen no window would ever be
/// active, and no field could take the focus. Until a keyboard is heard
/// of, a press on a window that is not active makes it the active one, as
/// the compositor would; after that, winit's word is the only one.
#[derive(Default)]
struct Keyboardless {
    keyboard_seen: bool,
}

/// What a platform event says of the seat's keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeatHint {
    /// The seat has a keyboard: it gave a window the focus, or a key.
    Keyboard,
    /// A pointer button or a finger went down.
    Press,
    Other,
}

fn seat_hint(raw: &Raw) -> SeatHint {
    match raw {
        Raw::Focused(_)
        | Raw::KeyboardInput { .. }
        | Raw::ModifiersChanged(_)
        | Raw::Ime(Ime::Preedit(..) | Ime::Commit(_)) => SeatHint::Keyboard,
        Raw::MouseInput {
            state: ElementState::Pressed,
            ..
        } => SeatHint::Press,
        Raw::Touch(t) if t.phase == WinitTouchPhase::Started => SeatHint::Press,
        _ => SeatHint::Other,
    }
}

impl Keyboardless {
    /// The windows to take the focus from, then the one to give it to,
    /// before `hint` on window `id` is handled.
    fn focus_handover(
        &mut self,
        hint: SeatHint,
        id: WindowId,
        focused: &BTreeSet<WindowId>,
    ) -> Option<(Vec<WindowId>, WindowId)> {
        match hint {
            SeatHint::Keyboard => {
                self.keyboard_seen = true;
                None
            }
            SeatHint::Press if !self.keyboard_seen && !focused.contains(&id) => {
                Some((focused.iter().copied().collect(), id))
            }
            _ => None,
        }
    }
}

/// What the application holds while it handles an event.
pub struct WinitControl<'a, U: 'static> {
    event_loop: &'a ActiveEventLoop,
    state: &'a mut State,
    proxy: &'a EventLoopProxy<U>,
}

impl<U: 'static> std::fmt::Debug for WinitControl<'_, U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WinitControl")
            .field("windows", &self.state.windows.len())
            .finish_non_exhaustive()
    }
}

impl<U: 'static> WinitControl<'_, U> {
    /// The winit window, for a UI layer that draws into it.
    pub fn window(&self, id: WindowId) -> Option<&Arc<Window>> {
        self.state.windows.get(&id)
    }

    /// The running loop, for what only winit offers.
    pub fn event_loop(&self) -> &ActiveEventLoop {
        self.event_loop
    }

    pub fn proxy(&self) -> &EventLoopProxy<U> {
        self.proxy
    }

    /// The windows open now, oldest first.
    pub fn window_ids(&self) -> Vec<WindowId> {
        self.state.windows.keys().copied().collect()
    }
}

fn logical(size: [f64; 2]) -> LogicalSize<f64> {
    LogicalSize::new(size[0], size[1])
}

fn fullscreen(state: WindowState) -> Option<Fullscreen> {
    (state == WindowState::FullScreen).then_some(Fullscreen::Borderless(None))
}

fn level(level: WindowLevel) -> winit::window::WindowLevel {
    match level {
        WindowLevel::Normal => winit::window::WindowLevel::Normal,
        WindowLevel::AlwaysOnTop => winit::window::WindowLevel::AlwaysOnTop,
        WindowLevel::AlwaysOnBottom => winit::window::WindowLevel::AlwaysOnBottom,
    }
}

fn screen(m: &MonitorHandle) -> Screen {
    let size = m.size();
    let pos = m.position();
    Screen {
        name: m.name().unwrap_or_default(),
        size: [size.width, size.height],
        position: [pos.x, pos.y],
        scale: m.scale_factor(),
        refresh_hz: m
            .refresh_rate_millihertz()
            .filter(|mhz| *mhz > 0)
            .map(|mhz| f64::from(mhz) / 1000.0),
    }
}

impl<U: 'static> HostControl for WinitControl<'_, U> {
    fn capabilities(&self) -> Capabilities {
        capabilities(
            platform::is_wayland(self.event_loop),
            self.state.backdrops.support(),
        )
    }

    fn create_window(&mut self, a: &WindowAttributes) -> Result<WindowId, HostError> {
        // On macOS a window made maximized goes back, when the user
        // un-maximizes it, to the frame it was made with, which winit puts
        // a title bar off (below). Such a window is made hidden and as
        // itself, put in its place, and maximized before it shows.
        let zoom_after =
            cfg!(target_os = "macos") && a.state == WindowState::Maximized && a.position.is_some();
        let mut attrs = Window::default_attributes()
            .with_title(a.title.clone())
            .with_visible(a.visible && !zoom_after)
            .with_resizable(a.resizable)
            .with_enabled_buttons(buttons(a.buttons))
            .with_transparent(a.transparent)
            .with_window_level(level(a.level))
            .with_active(a.active)
            .with_maximized(a.state == WindowState::Maximized && !zoom_after)
            .with_fullscreen(fullscreen(a.state));
        if let Some(size) = a.size {
            attrs = attrs.with_inner_size(logical(size));
        }
        if let Some(size) = a.min_size {
            attrs = attrs.with_min_inner_size(logical(size));
        }
        if let Some(size) = a.max_size {
            attrs = attrs.with_max_inner_size(logical(size));
        }
        if let Some([x, y]) = a.position {
            attrs = attrs.with_position(LogicalPosition::new(x, y));
        }
        attrs = platform::with_frame(attrs, a.decorations, a.client_area);
        attrs = platform::with_kind(attrs, a.kind);
        if let Some(id) = &a.app_id {
            attrs = platform::with_app_id(attrs, id);
        }
        if let Some(icon) = &a.icon {
            attrs = attrs.with_window_icon(winit_icon(icon));
            attrs = platform::with_taskbar_icon(attrs, icon);
        }
        let window = self
            .event_loop
            .create_window(attrs)
            .map_err(|e| HostError::Window(e.to_string()))?;
        platform::made(&window);
        platform::set_buttons(&window, a.decorations, a.buttons);
        // winit on macOS puts the content's corner, not the frame's, at a
        // new window's position, where it moves the frame and tells of the
        // frame's when the window moves: the frame goes where it was told,
        // so that a window put back where it said it was (a restored one,
        // #1289) is not a title bar higher.
        #[cfg(target_os = "macos")]
        if let Some([x, y]) = a.position {
            window.set_outer_position(LogicalPosition::new(x, y));
        }
        if zoom_after {
            window.set_maximized(true);
            if a.visible {
                window.set_visible(true);
            }
        }
        if a.state == WindowState::Minimized {
            window.set_minimized(true);
        }
        if a.backdrop != Backdrop::None {
            platform::set_backdrop(&window, a.backdrop, a.appearance);
        }
        let id = WindowId(self.state.next_id);
        self.state.next_id += 1;
        if a.icon.is_some() {
            self.state.icons.set(id, &window, a.icon.as_ref(), false);
        }
        self.state.ids.insert(window.id(), id);
        self.state.windows.insert(id, Arc::new(window));
        self.state
            .frames
            .insert(id, (a.decorations, a.client_area, a.buttons));
        self.state.insets_stale.insert(id);
        Ok(id)
    }

    fn destroy_window(&mut self, id: WindowId) {
        if let Some(window) = self.state.windows.remove(&id) {
            self.state.ids.remove(&window.id());
            self.state.focused.remove(&id);
            self.state.pointer.remove(&id);
            self.state.icons.forget(id);
            self.state.frames.remove(&id);
            self.state.insets.remove(&id);
            self.state.insets_stale.remove(&id);
            self.state.buttons_after_full_screen.remove(&id);
            platform::forget_title_bar(id);
        }
    }

    fn change_window(&mut self, id: WindowId, change: WindowChange) {
        let Some(w) = self.state.windows.get(&id) else {
            return;
        };
        match change {
            WindowChange::Title(t) => w.set_title(&t),
            WindowChange::Size(size) => {
                // The platform answers with a resize event when it agrees.
                let _ = w.request_inner_size(logical(size));
            }
            WindowChange::Position([x, y]) => w.set_outer_position(LogicalPosition::new(x, y)),
            WindowChange::MinSize(size) => w.set_min_inner_size(size.map(logical)),
            WindowChange::MaxSize(size) => w.set_max_inner_size(size.map(logical)),
            WindowChange::Visible(v) => w.set_visible(v),
            WindowChange::State(state) => {
                w.set_fullscreen(fullscreen(state));
                match state {
                    WindowState::Minimized => w.set_minimized(true),
                    WindowState::Maximized => {
                        w.set_minimized(false);
                        platform::app_zooms(|| w.set_maximized(true));
                    }
                    WindowState::Normal => {
                        w.set_minimized(false);
                        platform::app_zooms(|| w.set_maximized(false));
                    }
                    WindowState::FullScreen => w.set_minimized(false),
                }
            }
            WindowChange::Decorations(on) => {
                let frame = self.state.frames.entry(id).or_insert((
                    true,
                    ClientArea::default(),
                    WindowButtons::default(),
                ));
                frame.0 = on;
                platform::set_frame(w, frame.0, frame.1);
                platform::set_buttons(w, frame.0, frame.2);
                self.state.insets_stale.insert(id);
            }
            WindowChange::ClientArea(area) => {
                let frame = self.state.frames.entry(id).or_insert((
                    true,
                    ClientArea::default(),
                    WindowButtons::default(),
                ));
                frame.1 = area;
                platform::set_frame(w, frame.0, frame.1);
                platform::set_buttons(w, frame.0, frame.2);
                self.state.insets_stale.insert(id);
            }
            // A Mac's window that fills the screen keeps its buttons until
            // it is out of it: AppKit puts back the style it had before, and
            // a zoom button greyed while it fills the screen leaves it no
            // way out of it (#1355).
            WindowChange::Buttons(b) => {
                let frame = self.state.frames.entry(id).or_insert((
                    true,
                    ClientArea::default(),
                    WindowButtons::default(),
                ));
                frame.2 = b;
                if platform::fills_screen(w) {
                    self.state.buttons_after_full_screen.insert(id);
                } else {
                    give_buttons(w, frame.0, frame.2);
                }
            }
            WindowChange::Resizable(on) => w.set_resizable(on),
            WindowChange::Level(l) => w.set_window_level(level(l)),
            WindowChange::Backdrop(b, look) => platform::set_backdrop(w, b, look),
            WindowChange::Activate => w.focus_window(),
            WindowChange::Alert => w.request_user_attention(Some(UserAttentionType::Informational)),
            // A platform that cannot says so here; the application was
            // answered already, as Qt's methods answer before the move.
            WindowChange::StartMove => {
                let _ = w.drag_window();
            }
            WindowChange::StartResize(edge) => {
                let _ = w.drag_resize_window(resize_direction(edge));
            }
            WindowChange::TitleBarDoubleClick => platform::title_bar_double_click(id, w),
            WindowChange::Icon(icon) => {
                w.set_window_icon(icon.as_ref().and_then(winit_icon));
                platform::set_taskbar_icon(w, icon.as_ref());
                self.state.icons.set(id, w, icon.as_ref(), true);
            }
        }
    }

    fn set_application_icon(&mut self, icon: Option<&Icon>) {
        platform::set_application_icon(icon);
    }

    fn request_redraw(&mut self, id: WindowId) {
        if let Some(w) = self.state.windows.get(&id) {
            w.request_redraw();
        }
    }

    fn wake_at(&mut self, deadline: Option<Instant>) {
        self.state.schedule.set(deadline);
    }

    fn screens(&self) -> Vec<Screen> {
        let primary = self.event_loop.primary_monitor();
        let mut all: Vec<Screen> = primary.iter().map(screen).collect();
        all.extend(
            self.event_loop
                .available_monitors()
                .filter(|m| Some(m) != primary.as_ref())
                .map(|m| screen(&m)),
        );
        all
    }

    fn screen_of(&self, id: WindowId) -> Option<Screen> {
        let m = self.state.windows.get(&id)?.current_monitor()?;
        Some(screen(&m))
    }

    fn exit(&mut self) {
        self.state.exit = true;
    }
}

/// winit's handler around the application.
struct Runner<A, U: 'static> {
    app: A,
    state: State,
    proxy: EventLoopProxy<U>,
}

impl<A, U> Runner<A, U>
where
    U: From<Wake> + Send + 'static,
    A: HostApp<WinitHost<U>>,
{
    fn deliver(&mut self, event_loop: &ActiveEventLoop, event: Event<'_, Raw, U>) {
        let mut control = WinitControl {
            event_loop,
            state: &mut self.state,
            proxy: &self.proxy,
        };
        self.app.event(&mut control, event);
        self.apply_control_flow(event_loop);
    }

    /// Applies what the application asked for: the end, or how to wait.
    fn apply_control_flow(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.exit {
            event_loop.exit();
            return;
        }
        event_loop.set_control_flow(match self.state.schedule.sleep() {
            Sleep::Forever => ControlFlow::Wait,
            Sleep::Until(at) => ControlFlow::WaitUntil(at),
        });
    }

    /// Tells the application when it gained or lost its user.
    fn report_app_state(&mut self, event_loop: &ActiveEventLoop, state: AppState) {
        if self.state.app_state != Some(state) {
            self.state.app_state = Some(state);
            self.deliver(event_loop, Event::AppState(state));
        }
    }

    /// Gives the buttons asked for while a window filled the screen to
    /// each window that is out of it now.
    fn give_buttons_after_full_screen(&mut self) {
        let state = &mut self.state;
        let due = buttons_due(&mut state.buttons_after_full_screen, |id| {
            state.windows.get(id).map(|w| platform::fills_screen(w))
        });
        for id in due {
            if let (Some(w), Some(frame)) = (state.windows.get(&id), state.frames.get(&id)) {
                give_buttons(w, frame.0, frame.2);
            }
        }
    }

    /// Tells each window whose title bar may have changed how much of it
    /// the title bar holds, when that is not what it was last told. Only
    /// a window whose content reaches under its title bar has any.
    fn report_insets(&mut self, event_loop: &ActiveEventLoop) {
        let state = &mut self.state;
        let changed = insets_to_tell(&mut state.insets_stale, &mut state.insets, |id| {
            let window = state.windows.get(id)?;
            let (decorated, area, _) = state.frames.get(id).copied().unwrap_or((
                true,
                ClientArea::default(),
                WindowButtons::default(),
            ));
            Some(platform::title_bar_insets(window, decorated, area))
        });
        for (id, now) in changed {
            let insets = Insets {
                system_bars: now,
                ..Insets::default()
            };
            self.deliver(
                event_loop,
                Event::Window {
                    id,
                    event: WindowEvent::Insets(insets),
                    raw: None,
                },
            );
        }
    }

    /// Hands one platform event for window `id` to the application.
    fn handle(&mut self, event_loop: &ActiveEventLoop, id: WindowId, raw: Raw) {
        let Some(window) = self.state.windows.get(&id).cloned() else {
            return;
        };
        match &raw {
            Raw::Focused(true) => {
                self.state.focused.insert(id);
            }
            Raw::Focused(false) => {
                self.state.focused.remove(&id);
            }
            Raw::CursorMoved { position, .. } => {
                self.state.pointer.insert(id, [position.x, position.y]);
            }
            // Full screen and back change the title bar's height.
            Raw::Resized(_) | Raw::ScaleFactorChanged { .. } => {
                self.state.insets_stale.insert(id);
            }
            _ => {}
        }
        let pointer = self.state.pointer.get(&id).copied();
        let event = translate(&raw, &window, pointer);
        if matches!(raw, Raw::CursorLeft { .. }) {
            self.state.pointer.remove(&id);
        }
        self.deliver(
            event_loop,
            Event::Window {
                id,
                event,
                raw: Some(&raw),
            },
        );
    }
}

impl<A, U> ApplicationHandler<U> for Runner<A, U>
where
    U: From<Wake> + Send + 'static,
    A: HostApp<WinitHost<U>>,
{
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        // Asked of the clock, not of the cause: a platform event that
        // arrives just after the deadline wakes the loop with its own
        // cause, and the deadline has come all the same.
        let due = self.state.schedule.take_due(Instant::now());
        if due || matches!(cause, StartCause::ResumeTimeReached { .. }) {
            self.state.schedule.set(None);
            self.deliver(event_loop, Event::Wake);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.deliver(event_loop, Event::SurfaceCreated);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.deliver(event_loop, Event::SurfaceDestroyed);
        self.report_app_state(event_loop, AppState::Suspended);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: U) {
        self.deliver(event_loop, Event::User(event));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        raw: Raw,
    ) {
        let Some(&id) = self.state.ids.get(&window_id) else {
            return;
        };
        if !self.state.windows.contains_key(&id) {
            return;
        }
        let hint = seat_hint(&raw);
        if let Some((lose, gain)) =
            self.state
                .keyboardless
                .focus_handover(hint, id, &self.state.focused)
        {
            for other in lose {
                self.handle(event_loop, other, Raw::Focused(false));
            }
            self.handle(event_loop, gain, Raw::Focused(true));
        }
        self.handle(event_loop, id, raw);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        while let Some(has_visible_windows) = appkit_reopen::take() {
            self.deliver(
                event_loop,
                Event::Reopen {
                    has_visible_windows,
                },
            );
        }
        #[cfg(target_os = "macos")]
        for url in appkit_open_urls::take() {
            self.deliver(event_loop, Event::OpenUrl(url));
        }
        // Here and not at each focus event: when the keyboard goes from
        // one window of the application to another, the first loses it
        // before the second has it, and the application was never left.
        if self.state.app_state != Some(AppState::Suspended) && !self.state.windows.is_empty() {
            let state = if self.state.focused.is_empty() {
                AppState::Inactive
            } else {
                AppState::Active
            };
            self.report_app_state(event_loop, state);
        }
        self.give_buttons_after_full_screen();
        self.report_insets(event_loop);
        self.deliver(event_loop, Event::AboutToWait);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.deliver(event_loop, Event::MemoryPressure);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.deliver(event_loop, Event::Exiting);
        // The windows go with the loop they belong to.
        self.state.windows.clear();
        self.state.ids.clear();
    }
}

fn button_state(state: ElementState) -> ButtonState {
    match state {
        ElementState::Pressed => ButtonState::Pressed,
        ElementState::Released => ButtonState::Released,
    }
}

fn pointer_button(button: MouseButton) -> PointerButton {
    match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Back => PointerButton::Back,
        MouseButton::Forward => PointerButton::Forward,
        MouseButton::Other(n) => PointerButton::Other(n),
    }
}

fn key(key: &WinitKey) -> Key {
    match key {
        // winit names its keys as the UI Events specification does.
        WinitKey::Named(named) => Key::Named(format!("{named:?}")),
        WinitKey::Character(c) => Key::Character(c.to_string()),
        WinitKey::Unidentified(_) | WinitKey::Dead(_) => Key::Unidentified,
    }
}

/// The portable form of one of winit's window events.
fn translate(raw: &Raw, window: &Window, pointer: Option<[f64; 2]>) -> WindowEvent {
    let at = |kind| WindowEvent::Pointer(PointerEvent { kind, pos: pointer });
    match raw {
        Raw::Resized(size) => WindowEvent::Resized {
            px: [size.width, size.height],
            scale: window.scale_factor(),
        },
        Raw::ScaleFactorChanged { scale_factor, .. } => {
            let size = window.inner_size();
            WindowEvent::Resized {
                px: [size.width, size.height],
                scale: *scale_factor,
            }
        }
        Raw::Moved(pos) => WindowEvent::Moved { x: pos.x, y: pos.y },
        Raw::Focused(on) => WindowEvent::Focus(*on),
        Raw::CloseRequested => WindowEvent::CloseRequested,
        Raw::RedrawRequested => WindowEvent::RedrawRequested,
        Raw::Occluded(on) => WindowEvent::Occluded(*on),
        Raw::ThemeChanged(theme) => WindowEvent::Theme {
            dark: *theme == Theme::Dark,
        },
        Raw::Destroyed => WindowEvent::Destroyed,
        Raw::CursorMoved { .. } => at(PointerKind::Moved),
        Raw::CursorEntered { .. } => at(PointerKind::Entered),
        Raw::CursorLeft { .. } => at(PointerKind::Left),
        Raw::MouseInput { state, button, .. } => at(PointerKind::Button(
            pointer_button(*button),
            button_state(*state),
        )),
        Raw::MouseWheel { delta, .. } => at(PointerKind::Wheel(match delta {
            MouseScrollDelta::LineDelta(x, y) => WheelDelta::Lines([f64::from(*x), f64::from(*y)]),
            MouseScrollDelta::PixelDelta(p) => WheelDelta::Pixels([p.x, p.y]),
        })),
        Raw::Touch(touch) => WindowEvent::Touch(TouchEvent {
            id: touch.id,
            phase: match touch.phase {
                WinitTouchPhase::Started => TouchPhase::Started,
                WinitTouchPhase::Moved => TouchPhase::Moved,
                WinitTouchPhase::Ended => TouchPhase::Ended,
                WinitTouchPhase::Cancelled => TouchPhase::Cancelled,
            },
            pos: [touch.location.x, touch.location.y],
            force: touch.force.map(|f| f.normalized()),
        }),
        Raw::KeyboardInput { event, .. } => WindowEvent::Key(KeyEvent {
            key: key(&event.logical_key),
            code: match event.physical_key {
                PhysicalKey::Code(code) => Some(format!("{code:?}")),
                PhysicalKey::Unidentified(_) => None,
            },
            state: button_state(event.state),
            repeat: event.repeat,
            text: event.text.as_ref().map(ToString::to_string),
        }),
        Raw::ModifiersChanged(m) => {
            let m = m.state();
            WindowEvent::Modifiers(Modifiers {
                shift: m.shift_key(),
                control: m.control_key(),
                alt: m.alt_key(),
                meta: m.super_key(),
            })
        }
        Raw::Ime(ime) => WindowEvent::Text(match ime {
            Ime::Enabled => TextEvent::Enabled(true),
            Ime::Disabled => TextEvent::Enabled(false),
            Ime::Preedit(text, selection) => TextEvent::Composing {
                text: text.clone(),
                selection: *selection,
            },
            Ime::Commit(text) => TextEvent::Commit(text.clone()),
        }),
        _ => WindowEvent::Other,
    }
}

/// winit's icon of the same pixels; `None` for pixels winit refuses, which
/// [`Icon`]'s maker has refused already.
fn winit_icon(icon: &Icon) -> Option<winit::window::Icon> {
    winit::window::Icon::from_rgba(icon.rgba.to_vec(), icon.width, icon.height).ok()
}

/// What differs between window systems.
mod platform {
    use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopBuilder};
    #[cfg(not(target_os = "macos"))]
    use winit::window::Window;
    use winit::window::WindowAttributes;

    #[cfg(not(target_os = "macos"))]
    use crate::window::{Appearance, Backdrop};
    use crate::window::{Icon, WindowKind};

    #[cfg(all(
        unix,
        not(target_vendor = "apple"),
        not(target_os = "android"),
        not(target_os = "emscripten"),
        not(target_os = "redox")
    ))]
    mod imp {
        use winit::platform::wayland::{ActiveEventLoopExtWayland, EventLoopExtWayland};
        #[cfg(feature = "x11")]
        use winit::platform::x11::{WindowAttributesExtX11, WindowType};

        use super::*;

        pub(crate) use crate::wayland_icon::Icons;

        /// X11 knows kinds of window; Wayland has no word for them.
        pub(crate) const HAS_WINDOW_KINDS: bool = cfg!(feature = "x11");

        /// The blur is drawn while the compositor says it has one (#985):
        /// winit's `set_blur` does nothing without it, silently.
        pub(crate) use crate::compositor_blur::Backdrops;

        pub(crate) fn is_wayland(event_loop: &ActiveEventLoop) -> bool {
            event_loop.is_wayland()
        }

        pub(crate) fn loop_is_wayland<U: 'static>(event_loop: &EventLoop<U>) -> bool {
            event_loop.is_wayland()
        }

        #[cfg(feature = "x11")]
        pub(crate) fn use_x11<U: 'static>(builder: &mut EventLoopBuilder<U>) {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }

        #[cfg(not(feature = "x11"))]
        pub(crate) fn use_x11<U: 'static>(_: &mut EventLoopBuilder<U>) {}

        /// Why there is no loop: winit's words, but of a desktop with X11
        /// alone under a program without it, how to have it.
        pub(crate) fn refused(error: String) -> String {
            let set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
            let wayland = set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET");
            super::without_x11(cfg!(feature = "x11"), wayland, set("DISPLAY"))
                .map_or(error, str::to_owned)
        }

        #[cfg(not(feature = "x11"))]
        pub(crate) fn with_kind(attrs: WindowAttributes, _: WindowKind) -> WindowAttributes {
            attrs
        }

        #[cfg(feature = "x11")]
        pub(crate) fn with_kind(attrs: WindowAttributes, kind: WindowKind) -> WindowAttributes {
            let kind = match kind {
                // Left alone: the window manager's default is this.
                WindowKind::Normal => return attrs,
                WindowKind::Dialog => WindowType::Dialog,
                WindowKind::Tool => WindowType::Utility,
                WindowKind::Popup => WindowType::PopupMenu,
                WindowKind::ToolTip => WindowType::Tooltip,
                WindowKind::Splash => WindowType::Splash,
            };
            attrs.with_x11_window_type(vec![kind])
        }

        pub(crate) fn with_app_id(attrs: WindowAttributes, id: &str) -> WindowAttributes {
            // Wayland's app id and X11's class are one setting in winit;
            // both of its traits have this method, hence by name.
            winit::platform::wayland::WindowAttributesExtWayland::with_name(attrs, id, id)
        }

        /// Neither has a task bar's icon apart from the window's.
        pub(crate) fn with_taskbar_icon(attrs: WindowAttributes, _: &Icon) -> WindowAttributes {
            attrs
        }

        pub(crate) fn set_taskbar_icon(_: &Window, _: Option<&Icon>) {}

        /// The desktop shows windows' icons only.
        pub(crate) fn set_application_icon(_: Option<&Icon>) {}

        /// KDE's blur: its Wayland protocol through winit, its window
        /// property on X11, which winit does not set. Elsewhere nothing
        /// answers either. Neither has glass or a dark and a light blur.
        pub(crate) fn set_backdrop(window: &Window, backdrop: Backdrop, _: Appearance) {
            let on = backdrop != Backdrop::None;
            #[cfg(feature = "x11")]
            {
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                let id = match window.window_handle().map(|h| h.as_raw()) {
                    Ok(RawWindowHandle::Xlib(h)) => u32::try_from(h.window).ok(),
                    Ok(RawWindowHandle::Xcb(h)) => Some(h.window.get()),
                    _ => None,
                };
                if let Some(id) = id {
                    return kde_blur::set(id, on);
                }
            }
            window.set_blur(on);
        }

        /// `_KDE_NET_WM_BLUR_BEHIND_REGION`, empty for all of the window:
        /// set on a connection of its own, since window ids are the
        /// server's and winit lends out no connection to write on.
        #[cfg(feature = "x11")]
        mod kde_blur {
            use std::cell::OnceCell;

            use x11rb::connection::Connection;
            use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
            use x11rb::rust_connection::RustConnection;
            use x11rb::wrapper::ConnectionExt as _;

            thread_local! {
                static SERVER: OnceCell<Option<(RustConnection, u32)>> = const { OnceCell::new() };
            }

            fn open() -> Option<(RustConnection, u32)> {
                let (conn, _) = x11rb::connect(None).ok()?;
                let atom = conn
                    .intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION")
                    .ok()?
                    .reply()
                    .ok()?
                    .atom;
                Some((conn, atom))
            }

            pub(super) fn set(window: u32, on: bool) {
                SERVER.with(|server| {
                    let Some((conn, atom)) = server.get_or_init(open) else {
                        return;
                    };
                    let sent = if on {
                        conn.change_property32(
                            PropMode::REPLACE,
                            window,
                            *atom,
                            AtomEnum::CARDINAL,
                            &[],
                        )
                        .is_ok()
                    } else {
                        conn.delete_property(window, *atom).is_ok()
                    };
                    if sent {
                        let _ = conn.flush();
                    }
                });
            }
        }
    }

    #[cfg(not(all(
        unix,
        not(target_vendor = "apple"),
        not(target_os = "android"),
        not(target_os = "emscripten"),
        not(target_os = "redox")
    )))]
    mod imp {
        use super::*;

        pub(crate) const HAS_WINDOW_KINDS: bool = false;

        /// winit sets the icons of windows where there are any.
        #[derive(Default)]
        pub(crate) struct Icons;

        impl Icons {
            pub(crate) fn set(
                &mut self,
                _: crate::window::WindowId,
                _: &winit::window::Window,
                _: Option<&Icon>,
                _: bool,
            ) {
            }

            pub(crate) fn forget(&mut self, _: crate::window::WindowId) {}
        }

        /// Windows shows a window's icon in its title bar and a larger
        /// one in the task bar, scaled from the same pixels here.
        pub(crate) fn with_taskbar_icon(attrs: WindowAttributes, icon: &Icon) -> WindowAttributes {
            #[cfg(target_os = "windows")]
            {
                use winit::platform::windows::WindowAttributesExtWindows;
                attrs.with_taskbar_icon(crate::winit_host::winit_icon(icon))
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = icon;
                attrs
            }
        }

        pub(crate) fn set_taskbar_icon(window: &winit::window::Window, icon: Option<&Icon>) {
            #[cfg(target_os = "windows")]
            {
                use winit::platform::windows::WindowExtWindows;
                window.set_taskbar_icon(icon.and_then(crate::winit_host::winit_icon));
            }
            #[cfg(not(target_os = "windows"))]
            let _ = (window, icon);
        }

        #[cfg(not(target_os = "macos"))]
        pub(crate) fn set_application_icon(_: Option<&Icon>) {}

        #[cfg(target_os = "macos")]
        pub(crate) use crate::winit_host::appkit_icon::set as set_application_icon;

        pub(crate) fn is_wayland(_: &ActiveEventLoop) -> bool {
            false
        }

        pub(crate) fn loop_is_wayland<U: 'static>(_: &EventLoop<U>) -> bool {
            false
        }

        pub(crate) fn use_x11<U: 'static>(_: &mut EventLoopBuilder<U>) {}

        pub(crate) fn refused(error: String) -> String {
            error
        }

        pub(crate) fn with_kind(attrs: WindowAttributes, _: WindowKind) -> WindowAttributes {
            attrs
        }

        pub(crate) fn with_app_id(attrs: WindowAttributes, _: &str) -> WindowAttributes {
            attrs
        }

        /// Windows' system backdrop: the acrylic of transient windows is
        /// its blur and its glass, and `Auto` its default. The acrylic is
        /// dark in a window in dark mode, which winit's theme sets. Elsewhere
        /// winit's blur, which the others ignore.
        #[cfg(not(target_os = "macos"))]
        pub(crate) fn set_backdrop(window: &Window, backdrop: Backdrop, appearance: Appearance) {
            let on = backdrop != Backdrop::None;
            #[cfg(target_os = "windows")]
            {
                use winit::platform::windows::{BackdropType, WindowExtWindows};
                window.set_theme(match appearance {
                    Appearance::Light if on => Some(winit::window::Theme::Light),
                    Appearance::Dark if on => Some(winit::window::Theme::Dark),
                    _ => None,
                });
                window.set_system_backdrop(if on {
                    BackdropType::TransientWindow
                } else {
                    BackdropType::Auto
                });
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = appearance;
                window.set_blur(on);
            }
        }

        #[cfg(target_os = "macos")]
        pub(crate) use crate::winit_host::appkit_backdrop::set as set_backdrop;

        /// What the system draws behind a window. Neither changes while
        /// the application runs: Windows' switch of transparency effects,
        /// which does, is the shell's reduced transparency.
        #[derive(Debug, Default)]
        pub(crate) struct Backdrops {
            blur: bool,
            glass: bool,
        }

        impl Backdrops {
            pub(crate) fn watch(_wayland: bool, _wake: Box<dyn Fn() + Send + 'static>) -> Self {
                Self {
                    blur: draws_blur(),
                    glass: draws_glass(),
                }
            }

            pub(crate) fn support(&self) -> (bool, bool) {
                (self.blur, self.glass)
            }

            /// The system draws every window's frame.
            pub(crate) fn leaves_frames(&self) -> bool {
                false
            }
        }

        /// AppKit draws an effect view whatever is behind the window;
        /// Windows 11 draws a system backdrop from its 22H2 (build 22621,
        /// learn.microsoft.com, DWMWA_SYSTEMBACKDROP_TYPE), and before it
        /// ignores the request. DECISION: the build, read once through
        /// `RtlGetVersion`, which an application's manifest does not
        /// shim, rather than trying the attribute on a window that has
        /// none yet. Elsewhere nothing is said to be drawn: a promise the
        /// host cannot check would leave a window see-through over nothing.
        fn draws_blur() -> bool {
            #[cfg(target_os = "windows")]
            {
                windows_build() >= 22_621
            }
            #[cfg(not(target_os = "windows"))]
            {
                cfg!(target_os = "macos")
            }
        }

        #[cfg(target_os = "windows")]
        fn windows_build() -> u32 {
            use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
            use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
            // SAFETY: OSVERSIONINFOW is plain data, all zeroes valid.
            let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
            info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
            // SAFETY: `info` is a valid, writable OSVERSIONINFOW whose size
            // field is set, as the call asks.
            let status = unsafe { RtlGetVersion(&mut info) };
            if status == 0 { info.dwBuildNumber } else { 0 }
        }

        /// macOS 26's glass, where the class is there.
        fn draws_glass() -> bool {
            #[cfg(target_os = "macos")]
            {
                objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some()
            }
            #[cfg(not(target_os = "macos"))]
            {
                false
            }
        }
    }

    pub(crate) use imp::{
        Backdrops, HAS_WINDOW_KINDS, Icons, is_wayland, loop_is_wayland, refused,
        set_application_icon, set_backdrop, set_taskbar_icon, use_x11, with_app_id, with_kind,
        with_taskbar_icon,
    };

    /// What a program without X11 (`built`) says on a desktop with X11
    /// alone.
    #[cfg_attr(
        not(all(
            unix,
            not(target_vendor = "apple"),
            not(target_os = "android"),
            not(target_os = "emscripten"),
            not(target_os = "redox")
        )),
        allow(dead_code)
    )]
    pub(crate) fn without_x11(built: bool, wayland: bool, x11: bool) -> Option<&'static str> {
        (!built && !wayland && x11).then_some(
            "this desktop has X11 and no Wayland, and the program is built without X11: \
             the feature `x11` of the `ljos` crate adds it, or `mise run bundle` without \
             --no-x11",
        )
    }

    /// The system's frame, or none: winit's decorations, but on macOS a
    /// title bar that does not show (see `TitleBar`).
    /// The client area is AppKit's alone to expand here: elsewhere the
    /// content stays below the title bar, as Qt's does on Linux.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn with_frame(
        attrs: WindowAttributes,
        decorated: bool,
        _: crate::window::ClientArea,
    ) -> WindowAttributes {
        attrs.with_decorations(decorated)
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn set_frame(window: &Window, decorated: bool, _: crate::window::ClientArea) {
        window.set_decorations(decorated);
    }

    /// No title bar holds any of the content.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn title_bar_insets(_: &Window, _: bool, _: crate::window::ClientArea) -> [f64; 4] {
        [0.0; 4]
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn made(_: &Window) {}

    /// Windows leaves out the buttons winit's enabled buttons leave out.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn set_buttons(_: &Window, _: bool, _: crate::window::WindowButtons) {}

    /// Only a Mac's window keeps its old style through full screen.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn fills_screen(_: &Window) -> bool {
        false
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn app_zooms<R>(zoom: impl FnOnce() -> R) -> R {
        zoom()
    }

    /// What Windows' and the Linux desktops' title bars do by default.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn title_bar_double_click(_: crate::window::WindowId, window: &Window) {
        window.set_maximized(!window.is_maximized());
    }

    /// Nothing of a window's title bar outlives it.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn forget_title_bar(_: crate::window::WindowId) {}

    #[cfg(target_os = "macos")]
    pub(crate) use crate::winit_host::appkit_frame::{
        app_zooms, fills_screen, forget_title_bar, made, set_buttons, set_frame,
        title_bar_double_click, title_bar_insets, with_frame,
    };
}

/// AppKit asks the application's delegate what to do when the user opens
/// the application again (a click on its icon in the Dock); winit's
/// delegate does not answer, so the question is answered here. The answer
/// is yes, AppKit's own way, which with no window shown does nothing: the
/// application hears of it and shows one if it wants.
#[cfg(target_os = "macos")]
mod appkit_reopen {
    use std::cell::RefCell;
    use std::ffi::CString;

    use objc2::encode::Encode;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;

    thread_local! {
        static WAKE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
        static REOPENED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }

    /// The delegate's answer to
    /// `applicationShouldHandleReopen:hasVisibleWindows:`.
    unsafe extern "C-unwind" fn should_handle_reopen(
        _this: *mut AnyObject,
        _cmd: Sel,
        _sender: *mut AnyObject,
        has_visible_windows: Bool,
    ) -> Bool {
        REOPENED.with_borrow_mut(|r| r.push(has_visible_windows.as_bool()));
        WAKE.with_borrow(|w| {
            if let Some(wake) = w {
                wake();
            }
        });
        Bool::YES
    }

    /// Answers for winit's delegate from now on; `wake` brings the loop
    /// round to deliver what was heard.
    pub(crate) fn install(wake: Box<dyn Fn()>) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        WAKE.with_borrow_mut(|w| *w = Some(wake));
        let app = NSApplication::sharedApplication(mtm);
        let Some(delegate) = app.delegate() else {
            return;
        };
        let sel = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
        let object: &AnyObject = delegate.as_ref();
        let class: &AnyClass = object.class();
        if class.responds_to(sel) {
            return;
        }
        let Ok(types) = CString::new(format!(
            "{}{}{}{}{}",
            Bool::ENCODING,
            <*mut AnyObject>::ENCODING,
            Sel::ENCODING,
            <*mut AnyObject>::ENCODING,
            Bool::ENCODING,
        )) else {
            return;
        };
        // SAFETY: the function has the selector's signature, as `types`
        // says.
        let imp: Imp = unsafe {
            std::mem::transmute::<
                unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool,
                Imp,
            >(should_handle_reopen)
        };
        // SAFETY: `imp` has the signature `types` names.
        if unsafe { add_method(class, sel, imp, &types) } {
            // AppKit looks at what a delegate answers when it is set.
            app.setDelegate(Some(&delegate));
        }
    }

    /// Gives winit's delegate class, made at run time, a method it did
    /// not have; whether it was added.
    ///
    /// # Safety
    /// `imp` has the signature `types` encodes, which is the selector's.
    pub(super) unsafe fn add_method(class: &AnyClass, sel: Sel, imp: Imp, types: &CString) -> bool {
        // SAFETY: as the caller says; the class is a live one.
        unsafe {
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(class).cast_mut(),
                sel,
                imp,
                types.as_ptr(),
            )
        }
        .as_bool()
    }

    /// What was heard since the last call, oldest first.
    pub(crate) fn take() -> Option<bool> {
        REOPENED.with_borrow_mut(|r| (!r.is_empty()).then(|| r.remove(0)))
    }
}

/// The links the system opens the application at: a scheme the bundle
/// declares in `CFBundleURLTypes`, opened anywhere. macOS sends them as an
/// Apple event (GetURL), not in the arguments, whether the link launches
/// the application or finds it running, and AppKit hands them to the
/// delegate's `application:openURLs:`, which winit's delegate does not
/// answer: it is answered here, and each link becomes an
/// [`Event::OpenUrl`], as a link a second instance hands over is on
/// Linux. A second instance never starts: Launch Services gives the link
/// to the one that runs.
#[cfg(target_os = "macos")]
mod appkit_open_urls {
    use std::cell::RefCell;
    use std::ffi::CString;

    use objc2::encode::Encode;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSArray, NSURL};

    thread_local! {
        static WAKE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
        static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// The delegate's `application:openURLs:`.
    unsafe extern "C-unwind" fn open_urls(
        _this: *mut AnyObject,
        _cmd: Sel,
        _app: *mut AnyObject,
        urls: *mut AnyObject,
    ) {
        // SAFETY: AppKit passes an `NSArray<NSURL *> *`, alive for the
        // call; a null one has nothing in it.
        let Some(urls) = (unsafe { urls.cast::<NSArray<NSURL>>().as_ref() }) else {
            return;
        };
        let links: Vec<String> = urls
            .iter()
            .filter_map(|url| url.absoluteString())
            .map(|s| s.to_string())
            .collect();
        if links.is_empty() {
            return;
        }
        OPENED.with_borrow_mut(|o| o.extend(links));
        WAKE.with_borrow(|w| {
            if let Some(wake) = w {
                wake();
            }
        });
    }

    /// Answers for winit's delegate from now on; `wake` brings the loop
    /// round to deliver what was heard. Called before the loop runs, so
    /// that the links the application is launched at, which AppKit hands
    /// over while it finishes launching, are heard.
    pub(crate) fn install(wake: Box<dyn Fn()>) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        WAKE.with_borrow_mut(|w| *w = Some(wake));
        let app = NSApplication::sharedApplication(mtm);
        let Some(delegate) = app.delegate() else {
            return;
        };
        let sel = sel!(application:openURLs:);
        let object: &AnyObject = delegate.as_ref();
        let class: &AnyClass = object.class();
        if class.responds_to(sel) {
            return;
        }
        let Ok(types) = CString::new(format!(
            "{}{}{}{}{}",
            objc2::encode::Encoding::Void,
            <*mut AnyObject>::ENCODING,
            Sel::ENCODING,
            <*mut AnyObject>::ENCODING,
            <*mut AnyObject>::ENCODING,
        )) else {
            return;
        };
        // SAFETY: the function has the selector's signature, as `types`
        // says.
        let imp: Imp = unsafe {
            std::mem::transmute::<
                unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject),
                Imp,
            >(open_urls)
        };
        // SAFETY: `imp` has the signature `types` names.
        if unsafe { super::appkit_reopen::add_method(class, sel, imp, &types) } {
            // AppKit looks at what a delegate answers when it is set.
            app.setDelegate(Some(&delegate));
        }
    }

    /// The links heard since the last call, oldest first.
    pub(crate) fn take() -> Vec<String> {
        OPENED.with_borrow_mut(std::mem::take)
    }
}

/// The Dock's icon of the application: AppKit's `applicationIconImage`,
/// which winit does not set. A bundled application has its bundle's icon
/// there until one is given; one without a bundle has the system's
/// placeholder.
#[cfg(target_os = "macos")]
mod appkit_icon {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage};
    use objc2_foundation::NSSize;

    use crate::window::Icon;

    pub(crate) fn set(icon: Option<&Icon>) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let image = icon.and_then(image);
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: an image or none, on the main thread; none gives the
        // bundle's back.
        unsafe { app.setApplicationIconImage(image.as_deref()) };
    }

    /// An image of the pixels, premultiplied as AppKit keeps them.
    fn image(icon: &Icon) -> Option<objc2::rc::Retained<NSImage>> {
        let (w, h) = (icon.width as isize, icon.height as isize);
        // SAFETY: with no planes AppKit makes the memory itself, of the
        // size the arguments say; NSDeviceRGBColorSpace is AppKit's
        // constant.
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                w,
                h,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                w * 4,
                32,
            )
        }?;
        let data = rep.bitmapData();
        if data.is_null() {
            return None;
        }
        // SAFETY: AppKit's memory of `w * h * 4` bytes, written while the
        // representation is held and before anything reads it.
        let out = unsafe { std::slice::from_raw_parts_mut(data, icon.rgba.len()) };
        for (to, px) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(icon.rgba.as_chunks::<4>().0)
        {
            let a = u32::from(px[3]);
            let pre = |c: u8| ((u32::from(c) * a + 127) / 255) as u8;
            *to = [pre(px[0]), pre(px[1]), pre(px[2]), px[3]];
        }
        let image = NSImage::initWithSize(
            NSImage::alloc(),
            NSSize::new(f64::from(icon.width), f64::from(icon.height)),
        );
        image.addRepresentation(&rep);
        Some(image)
    }
}

/// The system's materials as views under winit's: an `NSVisualEffectView`
/// for the blur, an `NSGlassEffectView` for glass where the system has one
/// (macOS 26). The view goes in the window's frame view below the content
/// view, not into the content view, whose layer holds the painter's metal
/// layer: a subview's layer there could be put over it. In the frame view
/// it is sized with the window by AppKit, in and out of full screen.
#[cfg(target_os = "macos")]
mod appkit_backdrop {
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::AnyClass;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSAutoresizingMaskOptions, NSGlassEffectView, NSUserInterfaceItemIdentification, NSView,
        NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectView,
        NSWindowOrderingMode,
    };
    use objc2_foundation::ns_string;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use crate::{Appearance, Backdrop};

    pub(crate) fn set(window: &Window, backdrop: Backdrop, appearance: Appearance) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Ok(RawWindowHandle::AppKit(handle)) = window.window_handle().map(|h| h.as_raw()) else {
            return;
        };
        // SAFETY: the handle is winit's content view, which lives as long
        // as `window`, and this is the main thread.
        let content: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        // SAFETY: used only while `content`, which it holds, is.
        let Some(frame) = (unsafe { content.superview() }) else {
            return;
        };
        let blur_id = ns_string!("ljos.backdrop.blur");
        let glass_id = ns_string!("ljos.backdrop.glass");
        // Looked up first: an absent class would panic when sent `new`.
        let glass = backdrop == Backdrop::Glass && AnyClass::get(c"NSGlassEffectView").is_some();
        let wanted = match backdrop {
            Backdrop::None => None,
            _ if glass => Some(glass_id),
            _ => Some(blur_id),
        };
        // `None` inherits the window's, which follows the system's.
        // SAFETY: the names are AppKit's constants.
        let named = unsafe {
            match appearance {
                Appearance::System => None,
                Appearance::Light => NSAppearance::appearanceNamed(NSAppearanceNameAqua),
                Appearance::Dark => NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua),
            }
        };
        let mut kept = false;
        for view in frame.subviews().iter() {
            let Some(id) = view.identifier() else {
                continue;
            };
            if !id.isEqualToString(blur_id) && !id.isEqualToString(glass_id) {
                continue;
            }
            if !kept && wanted.is_some_and(|w| id.isEqualToString(w)) {
                // A change of look leaves the view where it is: taking a
                // view out of the frame view and putting it back has AppKit
                // lay the title bar out again with the title over the
                // window's buttons.
                view.setAppearance(named.as_deref());
                kept = true;
            } else {
                view.removeFromSuperview();
            }
        }
        let Some(ours) = wanted.filter(|_| !kept) else {
            return;
        };
        let view: Retained<NSView> = if glass {
            Retained::into_super(NSGlassEffectView::new(mtm))
        } else {
            let blur = NSVisualEffectView::new(mtm);
            blur.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
            blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
            Retained::into_super(blur)
        };
        view.setIdentifier(Some(ours));
        view.setFrame(content.frame());
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        view.setAppearance(named.as_deref());
        frame.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(content));
    }
}

/// What of AppKit's title bar a window has. A window without the
/// system's frame keeps a title bar on macOS and shows none of it: AppKit
/// gives a borderless window a resize area only inside its frame, and a
/// titled one an area that reaches onto its edge and a few points past it,
/// where users aim (#140). Its content covers the whole window, as a
/// borderless one's does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct TitleBar {
    transparent: bool,
    title_hidden: bool,
    buttons_hidden: bool,
    content_under_it: bool,
}

/// Of the windows whose title bar may have changed (`stale`, emptied), the
/// ones that still are and whose insets, as `measure` gives them, are not
/// what each was last `told`. A window's first insets are told even when
/// they are none: a window made anew after one that had some (a change of
/// transparency does that) must clear what its engine was told before.
fn insets_to_tell<K: Ord + std::hash::Hash + Clone>(
    stale: &mut BTreeSet<K>,
    told: &mut HashMap<K, [f64; 4]>,
    mut measure: impl FnMut(&K) -> Option<[f64; 4]>,
) -> Vec<(K, [f64; 4])> {
    std::mem::take(stale)
        .into_iter()
        .filter_map(|id| {
            let now = measure(&id)?;
            (told.insert(id.clone(), now) != Some(now)).then_some((id, now))
        })
        .collect()
}

/// The title bar's buttons on the window: winit's enabled buttons, and on a
/// Mac the buttons left out hidden.
fn give_buttons(w: &Window, decorated: bool, b: WindowButtons) {
    w.set_enabled_buttons(buttons(b));
    platform::set_buttons(w, decorated, b);
}

/// Which of the windows `waiting` for their buttons are out of full
/// screen and get them now; a window that has gone waits no more, and one
/// that still fills the screen (`fills`) waits on.
fn buttons_due<K: Ord + Clone>(
    waiting: &mut BTreeSet<K>,
    mut fills: impl FnMut(&K) -> Option<bool>,
) -> Vec<K> {
    let mut due = Vec::new();
    waiting.retain(|id| match fills(id) {
        Some(true) => true,
        Some(false) => {
            due.push(id.clone());
            false
        }
        None => false,
    });
    due
}

/// What winit leaves out where the window system lets it: on a Mac a
/// button left out is disabled (zoom) or gone with its style (minimize,
/// close); Windows greys or drops it; Wayland and X11 keep every button.
fn buttons(b: WindowButtons) -> Buttons {
    let mut out = Buttons::empty();
    out.set(Buttons::MINIMIZE, b.minimize);
    out.set(Buttons::MAXIMIZE, b.maximize);
    out.set(Buttons::CLOSE, b.close);
    out
}

/// A decorated window whose client area is expanded keeps its title bar
/// and buttons over the content, as Qt's does with
/// `NSWindowStyleMaskFullSizeContentView`; without its background the bar
/// is transparent (#731). Without its title it keeps its buttons (#1285).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn title_bar(decorated: bool, area: ClientArea) -> TitleBar {
    let hidden = !decorated;
    TitleBar {
        transparent: hidden || !area.title_bar_background,
        title_hidden: hidden || !area.title,
        buttons_hidden: hidden,
        content_under_it: hidden || area.expanded,
    }
}

/// [`TitleBar`] on AppKit's window. winit's own change of decorations
/// would make the window borderless again, so the window stays titled and
/// what shows of its title bar changes.
#[cfg(target_os = "macos")]
mod appkit_frame {
    use std::ffi::CString;
    use std::sync::Once;

    use objc2::MainThreadMarker;
    use objc2::encode::Encode;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::sel;
    use objc2_app_kit::{
        NSView, NSWindow, NSWindowButton, NSWindowStyleMask, NSWindowTitleVisibility,
    };
    use objc2_foundation::NSRect;
    use winit::platform::macos::WindowAttributesExtMacOS;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::{Window, WindowAttributes};

    use super::{TitleBar, title_bar};
    use crate::window::{ClientArea, WindowButtons};

    pub(crate) fn with_frame(
        attrs: WindowAttributes,
        decorated: bool,
        area: ClientArea,
    ) -> WindowAttributes {
        let t = title_bar(decorated, area);
        attrs
            .with_decorations(true)
            .with_titlebar_transparent(t.transparent)
            .with_title_hidden(t.title_hidden)
            .with_titlebar_buttons_hidden(t.buttons_hidden)
            .with_fullsize_content_view(t.content_under_it)
    }

    /// How much of the window, in its pixels, its title bar holds over
    /// content that reaches under it: what Qt gives as the top of the
    /// window's safe area. A window without the system's frame shows none
    /// of its title bar, and content that stays below it has none over it.
    pub(crate) fn title_bar_insets(window: &Window, decorated: bool, area: ClientArea) -> [f64; 4] {
        if !(decorated && area.expanded) {
            return [0.0; 4];
        }
        let Some(ns) = content(window).and_then(|c| c.window()) else {
            return [0.0; 4];
        };
        // Both in the window's points, from its bottom left corner.
        let frame = ns.frame();
        let layout = ns.contentLayoutRect();
        let top = frame.size.height - (layout.origin.y + layout.size.height);
        [0.0, top.max(0.0) * window.scale_factor(), 0.0, 0.0]
    }

    pub(crate) fn set_frame(window: &Window, decorated: bool, area: ClientArea) {
        let Some(content) = content(window) else {
            return;
        };
        let Some(ns) = content.window() else {
            return;
        };
        let t: TitleBar = title_bar(decorated, area);
        let mut mask = ns.styleMask() | NSWindowStyleMask::Titled;
        mask.set(NSWindowStyleMask::FullSizeContentView, t.content_under_it);
        ns.setStyleMask(mask);
        ns.setTitlebarAppearsTransparent(t.transparent);
        ns.setTitleVisibility(if t.title_hidden {
            NSWindowTitleVisibility::Hidden
        } else {
            NSWindowTitleVisibility::Visible
        });
        // The buttons are `set_buttons`'s, told after this.
        // A new style mask leaves the window without a first responder
        // until it is clicked; keys go to the content again.
        ns.makeFirstResponder(Some(content));
    }

    /// Shows the buttons the window asks for and hides the others: a
    /// title bar without its own (`buttons_hidden`) has none, and a
    /// customized one only those its hints ask for (#1354). Left out,
    /// AppKit's button would only be greyed.
    pub(crate) fn set_buttons(window: &Window, decorated: bool, asked: WindowButtons) {
        let Some(ns) = content(window).and_then(|c| c.window()) else {
            return;
        };
        let none = title_bar(decorated, ClientArea::default()).buttons_hidden;
        for (b, on) in [
            (NSWindowButton::CloseButton, asked.close),
            (NSWindowButton::MiniaturizeButton, asked.minimize),
            (NSWindowButton::ZoomButton, asked.maximize),
        ] {
            if let Some(button) = ns.standardWindowButton(b) {
                button.setHidden(none || !on);
            }
        }
    }

    /// Whether AppKit has the window in full screen, or on its way out of
    /// it: its style says so until the way out is over.
    pub(crate) fn fills_screen(window: &Window) -> bool {
        content(window)
            .and_then(|c| c.window())
            .is_some_and(|ns| ns.styleMask().contains(NSWindowStyleMask::FullScreen))
    }

    thread_local! {
        /// The application itself is maximizing or restoring a window, which
        /// it may do without a zoom button; the user may not (#1354).
        static APP_ZOOMS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Runs `zoom`, the application's own maximize or restore, which a
    /// window without its zoom button still does.
    pub(crate) fn app_zooms<R>(zoom: impl FnOnce() -> R) -> R {
        let was = APP_ZOOMS.replace(true);
        let out = zoom();
        APP_ZOOMS.set(was);
        out
    }

    /// AppKit's `windowShouldZoom:toFrame:` for winit's window delegate: a
    /// window whose zoom button is hidden or greyed does not zoom from a
    /// double click on its title bar or the Window menu's Zoom, as it has
    /// no button for it; the application's own maximize still does.
    unsafe extern "C-unwind" fn should_zoom(
        _this: *mut AnyObject,
        _cmd: Sel,
        window: *mut NSWindow,
        _to: NSRect,
    ) -> Bool {
        if APP_ZOOMS.get() {
            return Bool::YES;
        }
        // SAFETY: AppKit passes the window that asks, alive for the call.
        let Some(ns) = (unsafe { window.as_ref() }) else {
            return Bool::YES;
        };
        let zooms = ns
            .standardWindowButton(NSWindowButton::ZoomButton)
            .is_none_or(|b| !b.isHidden() && b.isEnabled());
        Bool::new(zooms)
    }

    thread_local! {
        /// Where each window was before a double click filled the screen
        /// with it, by the host's id: an id is never given twice, where an
        /// NSWindow's address is once the window is freed.
        static BEFORE_FILL: std::cell::RefCell<
            Vec<(crate::window::WindowId, objc2_foundation::NSRect)>,
        > = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Lets go of where a closed window was before it filled the screen.
    pub(crate) fn forget_title_bar(id: crate::window::WindowId) {
        BEFORE_FILL.with_borrow_mut(|kept| kept.retain(|(k, _)| *k != id));
    }

    /// The user's action for a double click on a title bar (see
    /// [`super::double_click_action`]). Fill puts the window back where it
    /// was when it is asked again while it still fills the screen, as the
    /// system's own title bar does.
    pub(crate) fn title_bar_double_click(id: crate::window::WindowId, window: &Window) {
        use objc2_foundation::{NSString, NSUserDefaults};
        let Some(ns) = content(window).and_then(|c| c.window()) else {
            return;
        };
        let defaults = NSUserDefaults::standardUserDefaults();
        let action = defaults
            .stringForKey(&NSString::from_str("AppleActionOnDoubleClick"))
            .map(|s| s.to_string());
        let miniaturize = defaults.boolForKey(&NSString::from_str("AppleMiniaturizeOnDoubleClick"));
        match super::double_click_action(action.as_deref(), miniaturize) {
            super::DoubleClickAction::Zoom => ns.zoom(None),
            super::DoubleClickAction::Minimize => ns.miniaturize(None),
            super::DoubleClickAction::Nothing => {}
            super::DoubleClickAction::Fill => {
                let Some(screen) = ns.screen() else {
                    return;
                };
                let fill = screen.visibleFrame();
                let now = ns.frame();
                let to =
                    BEFORE_FILL.with_borrow_mut(|kept| super::fill_or_back(kept, id, now, fill));
                ns.setFrame_display_animate(to, true, true);
            }
        }
    }

    /// Done for each window made: the content under a hidden title bar
    /// takes its presses, which would otherwise move the window. A view
    /// says so with `mouseDownCanMoveWindow`; winit's view does not, and
    /// NSView answers yes for a view that is not opaque. The application
    /// moves its window itself, with `startSystemMove`, AppKit's
    /// `performWindowDrag(with:)`, which a view that says no calls for the
    /// parts it lets move the window.
    pub(crate) fn made(window: &Window) {
        static ADDED: Once = Once::new();
        static ZOOM_ASKED: Once = Once::new();
        let Some(content) = content(window) else {
            return;
        };
        if let Some(ns) = content.window() {
            // SAFETY: `delegate` takes nothing and returns an object or nil.
            let delegate: *mut AnyObject = unsafe { objc2::msg_send![&*ns, delegate] };
            // SAFETY: the delegate is winit's, alive as long as its window.
            if let Some(delegate) = unsafe { delegate.as_ref() } {
                let class: &AnyClass = delegate.class();
                ZOOM_ASKED.call_once(|| add_should_zoom(class));
            }
        }
        let object: &AnyObject = content.as_ref();
        let class: &AnyClass = object.class();
        ADDED.call_once(|| {
            let Ok(types) = CString::new(format!(
                "{}{}{}",
                Bool::ENCODING,
                <*mut AnyObject>::ENCODING,
                Sel::ENCODING,
            )) else {
                return;
            };
            // SAFETY: the function has the selector's signature, as
            // `types` says; the class is winit's view, made at run time,
            // and gets one method its superclass has and it does not.
            unsafe {
                let imp: Imp = std::mem::transmute::<
                    unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool,
                    Imp,
                >(cannot_move_window);
                objc2::ffi::class_addMethod(
                    std::ptr::from_ref(class).cast_mut(),
                    sel!(mouseDownCanMoveWindow),
                    imp,
                    types.as_ptr(),
                );
            }
        });
    }

    /// Gives winit's window delegate `windowShouldZoom:toFrame:`, which it
    /// does not answer itself.
    fn add_should_zoom(class: &AnyClass) {
        let Ok(types) = CString::new(format!(
            "{}{}{}{}{}",
            Bool::ENCODING,
            <*mut AnyObject>::ENCODING,
            Sel::ENCODING,
            <*mut AnyObject>::ENCODING,
            NSRect::ENCODING,
        )) else {
            return;
        };
        // SAFETY: the function has the selector's signature, as `types`
        // says; the class is winit's delegate, made at run time, and gets
        // one method of NSWindowDelegate it does not have.
        unsafe {
            let imp: Imp = std::mem::transmute::<
                unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSWindow, NSRect) -> Bool,
                Imp,
            >(should_zoom);
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(class).cast_mut(),
                sel!(windowShouldZoom:toFrame:),
                imp,
                types.as_ptr(),
            );
        }
    }

    unsafe extern "C-unwind" fn cannot_move_window(_this: *mut AnyObject, _cmd: Sel) -> Bool {
        Bool::NO
    }

    fn content(window: &Window) -> Option<&NSView> {
        MainThreadMarker::new()?;
        let Ok(RawWindowHandle::AppKit(handle)) = window.window_handle().map(|h| h.as_raw()) else {
            return None;
        };
        // SAFETY: the handle is winit's content view, which lives as long
        // as `window`, and this is the main thread.
        Some(unsafe { handle.ns_view.cast().as_ref() })
    }
}

/// What a double click on a macOS title bar does, as System Settings
/// keeps it: `AppleActionOnDoubleClick`, or before that
/// `AppleMiniaturizeOnDoubleClick`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DoubleClickAction {
    Zoom,
    /// The window fills the screen but for the menu bar and the Dock.
    Fill,
    Minimize,
    Nothing,
}

/// Zoom when nothing is set, as a Mac does out of the box, and for a
/// setting a newer system may add.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn double_click_action(action: Option<&str>, miniaturize: bool) -> DoubleClickAction {
    match action {
        Some("Fill") => DoubleClickAction::Fill,
        Some("Minimize") => DoubleClickAction::Minimize,
        Some("None") => DoubleClickAction::Nothing,
        Some(_) => DoubleClickAction::Zoom,
        None if miniaturize => DoubleClickAction::Minimize,
        None => DoubleClickAction::Zoom,
    }
}

/// Where a Fill double click puts window `id`, now at `now`: back where it
/// was when it already fills the screen and was put there by one, else
/// over all of `fill`, remembering `now` in `kept` to come back to. A
/// window that fills the screen with nothing kept stays as it is.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn fill_or_back<R: Copy + PartialEq>(
    kept: &mut Vec<(crate::window::WindowId, R)>,
    id: crate::window::WindowId,
    now: R,
    fill: R,
) -> R {
    let was = kept
        .iter()
        .position(|(k, _)| *k == id)
        .map(|i| kept.swap_remove(i).1);
    if now == fill {
        was.unwrap_or(fill)
    } else {
        kept.push((id, now));
        fill
    }
}

fn resize_direction(edge: crate::ResizeEdge) -> ResizeDirection {
    use crate::ResizeEdge as E;
    match edge {
        E::North => ResizeDirection::North,
        E::NorthEast => ResizeDirection::NorthEast,
        E::East => ResizeDirection::East,
        E::SouthEast => ResizeDirection::SouthEast,
        E::South => ResizeDirection::South,
        E::SouthWest => ResizeDirection::SouthWest,
        E::West => ResizeDirection::West,
        E::NorthWest => ResizeDirection::NorthWest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frameless_window_keeps_a_title_bar_on_macos_and_shows_none_of_it() {
        let plain = ClientArea::default();
        assert_eq!(
            title_bar(false, plain),
            TitleBar {
                transparent: true,
                title_hidden: true,
                buttons_hidden: true,
                content_under_it: true,
            }
        );
        let framed = title_bar(true, plain);
        assert!(!framed.transparent && !framed.title_hidden);
        assert!(!framed.buttons_hidden && !framed.content_under_it);
    }

    /// `Qt.ExpandedClientAreaHint`: the content goes under the title bar,
    /// whose title and buttons stay; `Qt.NoTitleBarBackgroundHint` takes
    /// its background away (#731).
    #[test]
    fn an_expanded_client_area_keeps_the_title_bar_over_the_content() {
        let expanded = ClientArea {
            expanded: true,
            title_bar_background: true,
            title: true,
        };
        let t = title_bar(true, expanded);
        assert!(t.content_under_it && !t.transparent);
        assert!(!t.title_hidden && !t.buttons_hidden);
        let bare = title_bar(
            true,
            ClientArea {
                title_bar_background: false,
                ..expanded
            },
        );
        assert!(bare.content_under_it && bare.transparent);
        assert!(!bare.title_hidden && !bare.buttons_hidden);
    }

    /// A window that draws its own chrome under an expanded client area
    /// can hide its title alone: the buttons and the content under the
    /// bar stay (#1285).
    #[test]
    fn a_title_bar_without_its_title_keeps_its_buttons() {
        let untitled = ClientArea {
            expanded: true,
            title_bar_background: false,
            title: false,
        };
        let t = title_bar(true, untitled);
        assert!(t.title_hidden && !t.buttons_hidden);
        assert!(t.content_under_it && t.transparent);
        let plain = title_bar(
            true,
            ClientArea {
                title: false,
                ..ClientArea::default()
            },
        );
        assert!(plain.title_hidden && !plain.buttons_hidden && !plain.content_under_it);
    }

    /// The keys and values System Settings writes, newest first, and zoom
    /// for none or one unknown (#1288).
    #[test]
    fn a_title_bar_double_click_does_what_the_user_set() {
        use DoubleClickAction as A;
        assert_eq!(double_click_action(None, false), A::Zoom);
        assert_eq!(double_click_action(Some("Maximize"), false), A::Zoom);
        assert_eq!(double_click_action(Some("Fill"), false), A::Fill);
        assert_eq!(double_click_action(Some("Minimize"), false), A::Minimize);
        assert_eq!(double_click_action(Some("None"), false), A::Nothing);
        assert_eq!(double_click_action(Some("Tile"), false), A::Zoom);
        assert_eq!(double_click_action(None, true), A::Minimize);
        assert_eq!(double_click_action(Some("Maximize"), true), A::Zoom);
    }

    /// Fill and back, as the system's own title bar does, each window to
    /// where it was, and a window moved off the full screen filling it
    /// again rather than going back.
    #[test]
    fn fill_goes_back_where_the_window_was() {
        use crate::window::WindowId;
        let (one, two) = (WindowId(1), WindowId(2));
        let mut kept = Vec::new();
        assert_eq!(fill_or_back(&mut kept, one, 10, 99), 99);
        assert_eq!(fill_or_back(&mut kept, two, 20, 99), 99);
        assert_eq!(fill_or_back(&mut kept, one, 99, 99), 10);
        assert_eq!(fill_or_back(&mut kept, two, 99, 99), 20);
        assert!(kept.is_empty());
        // Filled with nothing kept: it stays filling the screen.
        assert_eq!(fill_or_back(&mut kept, one, 99, 99), 99);
        // Moved after filling: the next double click fills again.
        assert_eq!(fill_or_back(&mut kept, one, 10, 99), 99);
        assert_eq!(fill_or_back(&mut kept, one, 30, 99), 99);
        assert_eq!(fill_or_back(&mut kept, one, 99, 99), 30);
    }

    /// Only windows whose title bar may have changed are measured, a window
    /// is told its insets when they are not what it was told last, the
    /// first time included, and one that has gone is passed over (#731).
    #[test]
    fn a_window_is_told_its_title_bar_insets_when_they_change() {
        let bar = [0.0, 28.0, 0.0, 0.0];
        let mut stale = BTreeSet::from([1, 2]);
        let mut told = HashMap::new();
        let mut measured = Vec::new();
        let mut tell = |stale: &mut BTreeSet<i32>, told: &mut HashMap<_, _>, of: [f64; 4]| {
            insets_to_tell(stale, told, |id| {
                measured.push(*id);
                (*id != 3).then_some(of)
            })
        };
        assert_eq!(
            tell(&mut stale, &mut told, [0.0; 4]),
            vec![(1, [0.0; 4]), (2, [0.0; 4])],
            "a window's first insets are told, even none"
        );
        assert!(stale.is_empty());
        assert!(
            tell(&mut stale, &mut told, [0.0; 4]).is_empty(),
            "none stale"
        );
        stale.insert(1);
        assert!(
            tell(&mut stale, &mut told, [0.0; 4]).is_empty(),
            "unchanged"
        );
        stale.extend([1, 3]);
        assert_eq!(tell(&mut stale, &mut told, bar), vec![(1, bar)]);
        stale.insert(1);
        assert_eq!(
            tell(&mut stale, &mut told, [0.0; 4]),
            vec![(1, [0.0; 4])],
            "back to a plain window"
        );
        assert_eq!(measured, [1, 2, 1, 1, 3, 1]);
    }

    /// Buttons asked for while a window fills the screen are given once it
    /// is out of it, and not before; a window closed meanwhile is
    /// forgotten (#1355).
    #[test]
    fn buttons_asked_for_in_full_screen_are_given_after_it() {
        let mut waiting = BTreeSet::from([1, 2, 3]);
        let mut full = BTreeMap::from([(1, true), (2, true)]);
        assert!(
            buttons_due(&mut waiting, |id| full.get(id).copied()).is_empty(),
            "still in full screen"
        );
        assert_eq!(
            waiting,
            BTreeSet::from([1, 2]),
            "a closed window waits no more"
        );
        full.insert(1, false);
        assert_eq!(
            buttons_due(&mut waiting, |id| full.get(id).copied()),
            vec![1]
        );
        assert_eq!(waiting, BTreeSet::from([2]));
        assert!(
            buttons_due(&mut waiting, |id| full.get(id).copied()).is_empty(),
            "given once"
        );
    }

    /// Neither a blur nor glass drawn behind a window.
    const NONE: (bool, bool) = (false, false);

    #[test]
    fn the_backdrops_are_what_the_system_draws() {
        let c = capabilities(true, (true, false));
        assert!(c.blur_backdrop && !c.glass_backdrop);
        let c = capabilities(false, NONE);
        assert!(!c.blur_backdrop && !c.glass_backdrop);
    }

    #[test]
    fn wayland_has_no_window_positions_and_no_window_kinds() {
        let c = capabilities(true, NONE);
        assert!(!c.window_position);
        assert!(!c.window_kinds);
        assert!(c.multi_window && c.ime);
    }

    #[test]
    fn files_from_other_applications_come_on_x11_and_not_on_wayland() {
        assert!(!capabilities(true, NONE).file_drops);
        assert!(capabilities(false, NONE).file_drops);
    }

    #[test]
    fn x11_is_asked_for_only_when_preferred_and_there_is_a_display() {
        use std::ffi::OsStr;
        assert!(chooses_x11(true, Some(OsStr::new(":0"))));
        assert!(!chooses_x11(true, None));
        assert!(!chooses_x11(true, Some(OsStr::new(""))));
        assert!(!chooses_x11(false, Some(OsStr::new(":0"))));
    }

    #[test]
    fn a_program_without_x11_says_so_on_a_desktop_with_nothing_else() {
        let said = platform::without_x11(false, false, true).expect("said");
        assert!(said.contains("`x11` of the `ljos` crate"), "{said}");
        // Wayland is there and refused, or there is no display at all.
        assert_eq!(platform::without_x11(false, true, true), None);
        assert_eq!(platform::without_x11(false, false, false), None);
        assert_eq!(platform::without_x11(true, false, true), None);
    }

    #[test]
    fn a_press_activates_a_window_until_a_keyboard_is_heard_of() {
        let (a, b) = (WindowId(1), WindowId(2));
        let mut k = Keyboardless::default();
        let mut focused = BTreeSet::new();
        assert_eq!(
            k.focus_handover(SeatHint::Press, a, &focused),
            Some((vec![], a))
        );
        focused.insert(a);
        assert_eq!(k.focus_handover(SeatHint::Press, a, &focused), None);
        assert_eq!(
            k.focus_handover(SeatHint::Press, b, &focused),
            Some((vec![a], b))
        );
        assert_eq!(k.focus_handover(SeatHint::Other, b, &focused), None);
        assert_eq!(k.focus_handover(SeatHint::Keyboard, b, &focused), None);
        focused.clear();
        assert_eq!(k.focus_handover(SeatHint::Press, a, &focused), None);
    }

    #[test]
    fn focus_and_keys_say_the_seat_has_a_keyboard() {
        assert_eq!(seat_hint(&Raw::Focused(false)), SeatHint::Keyboard);
        assert_eq!(
            seat_hint(&Raw::ModifiersChanged(Default::default())),
            SeatHint::Keyboard
        );
        assert_eq!(seat_hint(&Raw::RedrawRequested), SeatHint::Other);
    }

    #[test]
    fn an_input_method_turned_on_or_off_says_nothing_of_a_keyboard() {
        // winit on Wayland hands the application's own `set_ime_allowed`
        // back as these, on a seat with no keyboard as on any other.
        assert_eq!(seat_hint(&Raw::Ime(Ime::Enabled)), SeatHint::Other);
        assert_eq!(seat_hint(&Raw::Ime(Ime::Disabled)), SeatHint::Other);
        assert_eq!(
            seat_hint(&Raw::Ime(Ime::Commit("a".into()))),
            SeatHint::Keyboard
        );
    }

    #[test]
    fn no_desktop_host_can_make_a_window_modal() {
        assert!(!capabilities(false, NONE).modal_windows);
        assert!(!capabilities(true, NONE).modal_windows);
    }

    #[test]
    fn only_a_full_screen_window_is_given_the_screen() {
        assert!(fullscreen(WindowState::FullScreen).is_some());
        for s in [
            WindowState::Normal,
            WindowState::Minimized,
            WindowState::Maximized,
        ] {
            assert!(fullscreen(s).is_none());
        }
    }

    #[test]
    fn keys_keep_the_names_of_the_ui_events_specification() {
        use winit::keyboard::NamedKey;
        assert_eq!(
            key(&WinitKey::Named(NamedKey::ArrowLeft)),
            Key::Named("ArrowLeft".to_owned())
        );
        assert_eq!(
            key(&WinitKey::Character("a".into())),
            Key::Character("a".to_owned())
        );
    }

    #[test]
    fn buttons_are_named_by_what_they_do() {
        assert_eq!(pointer_button(MouseButton::Left), PointerButton::Primary);
        assert_eq!(pointer_button(MouseButton::Right), PointerButton::Secondary);
        assert_eq!(
            pointer_button(MouseButton::Other(7)),
            PointerButton::Other(7)
        );
        assert_eq!(button_state(ElementState::Pressed), ButtonState::Pressed);
    }
}
