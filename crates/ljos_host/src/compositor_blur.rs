//! Whether the compositor draws the blur a window asks for (#985), on
//! Wayland and (with the feature `x11`) X11, and when that changes. On
//! Wayland also whether it draws windows' frames.
//!
//! The blur is KDE's, as `set_backdrop` asks for it: on Wayland the
//! `org_kde_kwin_blur_manager` global (wayland.app/protocols/kde-blur),
//! which winit's `set_blur` binds, and on X11 the window property
//! `_KDE_NET_WM_BLUR_BEHIND_REGION`. A compositor without it ignores both,
//! silently, so the host says the blur is drawn only where the compositor
//! says it has one:
//!
//! - Wayland: while the registry has the global. KDE's compositor adds it
//!   while its blur effect is on and takes it away when the user turns
//!   the effect off.
//! - X11: while a compositing manager owns `_NET_WM_CM_S<screen>` (EWMH,
//!   specifications.freedesktop.org/wm-spec) and the blur is announced:
//!   KDE's compositor puts a property of that name on the root window
//!   while its effect is on, and an X server's `_NET_SUPPORTED` that names
//!   it says the same.
//!
//! What is read once at start is read on the caller's thread, so the
//! first answer is the compositor's. After that a thread of the watch's
//! own sleeps on a connection of its own until the compositor says
//! something changed (the registry's events; the root's property changes
//! and XFixes' word of a new owner of the selection), reads again, and
//! wakes the loop only when the answer changed. Nothing polls.
//!
//! DECISION: a connection of the watch's own, not winit's. On winit's, a
//! thread waiting for the registry's events would wake for every event of
//! every window the application has, a pointer's motion and each frame's
//! callback among them; on its own it hears only what it asked for.
//! DECISION: `ext-background-effect-v1` is not counted: winit 0.30 does not
//! speak it, so a window would ask for a blur the compositor never hears of.

use std::collections::BTreeSet;
use std::os::fd::{AsRawFd, RawFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

/// The Wayland global of KDE's blur, which winit's `set_blur` binds.
const BLUR_GLOBAL: &str = "org_kde_kwin_blur_manager";

/// The Wayland global of a compositor that draws windows' frames, which
/// winit asks for them (wayland.app/protocols/xdg-decoration-unstable-v1).
const FRAMES_GLOBAL: &str = "zxdg_decoration_manager_v1";

/// The X11 window property of KDE's blur, which `kde_blur::set` sets.
#[cfg(feature = "x11")]
const BLUR_ATOM: &[u8] = b"_KDE_NET_WM_BLUR_BEHIND_REGION";

/// Wakes the loop: the answer changed.
pub(crate) type Wake = Box<dyn Fn() + Send + 'static>;

/// What the compositor draws behind a window, and the thread that hears
/// it change. Without a compositor to ask, nothing is drawn.
#[derive(Default)]
pub(crate) struct Backdrops {
    drawn: Arc<AtomicBool>,
    /// The compositor was asked and draws no frames.
    no_frames: bool,
    /// Held for its drop, which ends the thread.
    _watch: Option<Watch>,
}

impl std::fmt::Debug for Backdrops {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Backdrops")
            .field("blur", &self.drawn.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

/// The thread, and the socket that ends it when shut.
struct Watch {
    socket: RawFd,
    thread: Option<JoinHandle<()>>,
    /// Keeps the socket open until the thread has ended.
    _keep: Box<dyn Send>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        // The thread sleeps in a read of the socket; shut, the read fails
        // and the thread ends.
        // SAFETY: `_keep` holds the connection that owns the descriptor
        // open until after the join; shutdown neither closes it nor
        // touches memory.
        unsafe {
            libc::shutdown(self.socket, libc::SHUT_RDWR);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Backdrops {
    /// Asks the compositor of the loop's protocol now, and starts hearing
    /// its changes, each of which `wake` is called for.
    pub(crate) fn watch(wayland: bool, wake: Wake) -> Self {
        let drawn = Arc::new(AtomicBool::new(false));
        let (watch, frames) = if wayland {
            wayland::watch(&drawn, wake).unzip()
        } else {
            #[cfg(feature = "x11")]
            {
                (x11::watch(&drawn, wake), None)
            }
            #[cfg(not(feature = "x11"))]
            (None, None)
        };
        Self {
            drawn,
            no_frames: frames == Some(false),
            _watch: watch,
        }
    }

    /// The compositor leaves windows' frames to the application. False
    /// where it was not to be asked, and on X11, whose window managers
    /// draw them.
    pub(crate) fn leaves_frames(&self) -> bool {
        self.no_frames
    }

    /// The blur is drawn; nothing here draws glass.
    pub(crate) fn support(&self) -> (bool, bool) {
        (self.drawn.load(Ordering::Acquire), false)
    }
}

/// Records what the compositor said, and wakes the loop when it is not
/// what it said before.
fn tell(drawn: &AtomicBool, now: bool, wake: &Wake) {
    if drawn.swap(now, Ordering::AcqRel) != now {
        wake();
    }
}

fn spawn(work: impl FnOnce() + Send + 'static) -> Option<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("ljos-compositor".into())
        // It reads a few small replies and nothing else.
        .stack_size(64 * 1024)
        .spawn(work)
        .ok()
}

mod wayland {
    use wayland_client::protocol::wl_registry::{self, WlRegistry};
    use wayland_client::{Connection, Dispatch, QueueHandle};

    use super::*;

    /// The names of the blur globals the registry has now, and whether
    /// one of the frames' was ever there.
    #[derive(Default)]
    pub(super) struct Globals {
        blur: BTreeSet<u32>,
        frames: bool,
    }

    impl Globals {
        /// The registry announced a global.
        pub(super) fn added(&mut self, name: u32, interface: &str) {
            if interface == BLUR_GLOBAL {
                self.blur.insert(name);
            }
            self.frames |= interface == FRAMES_GLOBAL;
        }

        /// The registry took a global away, which it names only by number.
        pub(super) fn removed(&mut self, name: u32) {
            self.blur.remove(&name);
        }

        pub(super) fn has_blur(&self) -> bool {
            !self.blur.is_empty()
        }

        pub(super) fn has_frames(&self) -> bool {
            self.frames
        }
    }

    impl Dispatch<WlRegistry, ()> for Globals {
        fn event(
            state: &mut Self,
            _: &WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_registry::Event::Global {
                    name, interface, ..
                } => state.added(name, &interface),
                wl_registry::Event::GlobalRemove { name } => state.removed(name),
                _ => {}
            }
        }
    }

    /// The watch, and whether the compositor offers to draw windows' frames
    /// (for which window it does, winit hears once there is one).
    pub(super) fn watch(drawn: &Arc<AtomicBool>, wake: Wake) -> Option<(Watch, bool)> {
        let conn = Connection::connect_to_env().ok()?;
        let mut queue = conn.new_event_queue();
        let _registry = conn.display().get_registry(&queue.handle(), ());
        let mut globals = Globals::default();
        queue.roundtrip(&mut globals).ok()?;
        drawn.store(globals.has_blur(), Ordering::Release);
        let frames = globals.has_frames();
        let socket = conn.backend().poll_fd().as_raw_fd();
        let shared = Arc::clone(drawn);
        let thread = spawn(move || {
            let _registry = _registry;
            while queue.blocking_dispatch(&mut globals).is_ok() {
                tell(&shared, globals.has_blur(), &wake);
            }
        })?;
        let watch = Watch {
            socket,
            thread: Some(thread),
            _keep: Box::new(conn),
        };
        Some((watch, frames))
    }
}

#[cfg(feature = "x11")]
mod x11 {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::Event;
    use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
    use x11rb::protocol::xproto::{
        Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, Window,
    };
    use x11rb::rust_connection::RustConnection;

    use super::*;

    struct Server {
        conn: RustConnection,
        root: Window,
        /// `_NET_SUPPORTED`.
        supported: Atom,
        blur: Atom,
        /// `_NET_WM_CM_S<screen>`.
        manager: Atom,
    }

    fn atom(conn: &RustConnection, name: &[u8]) -> Option<Atom> {
        Some(conn.intern_atom(false, name).ok()?.reply().ok()?.atom)
    }

    impl Server {
        fn open() -> Option<Self> {
            let (conn, screen) = x11rb::connect(None).ok()?;
            let root = conn.setup().roots.get(screen)?.root;
            let supported = atom(&conn, b"_NET_SUPPORTED")?;
            let blur = atom(&conn, BLUR_ATOM)?;
            let manager = atom(&conn, format!("_NET_WM_CM_S{screen}").as_bytes())?;
            Some(Self {
                conn,
                root,
                supported,
                blur,
                manager,
            })
        }

        /// Asks to hear the root's properties change and the selection
        /// change hands. Without XFixes a compositing manager that comes
        /// or goes is not heard of until a property changes.
        fn listen(&self) {
            let props = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
            let _ = self.conn.change_window_attributes(self.root, &props);
            let has_xfixes = self
                .conn
                .xfixes_query_version(5, 0)
                .ok()
                .and_then(|v| v.reply().ok())
                .is_some();
            if has_xfixes {
                let _ = self.conn.xfixes_select_selection_input(
                    self.root,
                    self.manager,
                    SelectionEventMask::SET_SELECTION_OWNER
                        | SelectionEventMask::SELECTION_WINDOW_DESTROY
                        | SelectionEventMask::SELECTION_CLIENT_CLOSE,
                );
            }
            let _ = self.conn.flush();
        }

        fn drawn(&self) -> bool {
            let conn = &self.conn;
            let composited = conn
                .get_selection_owner(self.manager)
                .ok()
                .and_then(|c| c.reply().ok())
                .is_some_and(|r| r.owner != x11rb::NONE);
            if !composited {
                return false;
            }
            let root_props = conn
                .list_properties(self.root)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atoms)
                .unwrap_or_default();
            let supported = conn
                .get_property(false, self.root, self.supported, AtomEnum::ATOM, 0, 4096)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.value32().map(Iterator::collect::<Vec<_>>))
                .unwrap_or_default();
            announced(self.blur, &root_props, &supported)
        }

        /// The event may change the answer.
        fn concerns(&self, event: &Event) -> bool {
            match event {
                Event::PropertyNotify(e) => {
                    e.window == self.root && (e.atom == self.supported || e.atom == self.blur)
                }
                Event::XfixesSelectionNotify(e) => e.selection == self.manager,
                _ => false,
            }
        }
    }

    pub(super) fn watch(drawn: &Arc<AtomicBool>, wake: Wake) -> Option<Watch> {
        let server = Arc::new(Server::open()?);
        // Listening first: a change between the read and the listening
        // would go unheard.
        server.listen();
        drawn.store(server.drawn(), Ordering::Release);
        let socket = server.conn.stream().as_raw_fd();
        let shared = Arc::clone(drawn);
        let heard = Arc::clone(&server);
        let thread = spawn(move || {
            while let Ok(event) = heard.conn.wait_for_event() {
                if heard.concerns(&event) {
                    tell(&shared, heard.drawn(), &wake);
                }
            }
        })?;
        Some(Watch {
            socket,
            thread: Some(thread),
            _keep: Box::new(server),
        })
    }
}

/// The X server's compositing manager announces KDE's blur: the root
/// window has a property of its name, or `_NET_SUPPORTED` names it.
#[cfg(feature = "x11")]
fn announced(blur: u32, root_props: &[u32], supported: &[u32]) -> bool {
    root_props.contains(&blur) || supported.contains(&blur)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "x11")]
    #[test]
    fn the_blur_is_announced_by_a_root_property_or_net_supported() {
        assert!(announced(7, &[1, 7], &[]));
        assert!(announced(7, &[1], &[3, 7]));
        assert!(!announced(7, &[1, 2], &[3]));
    }

    #[test]
    fn on_wayland_the_blur_is_drawn_while_the_registry_has_its_global() {
        let mut globals = wayland::Globals::default();
        globals.added(1, "wl_compositor");
        assert!(!globals.has_blur());
        globals.added(7, BLUR_GLOBAL);
        assert!(globals.has_blur());
        // Another global going leaves the blur's.
        globals.removed(1);
        assert!(globals.has_blur());
        globals.removed(7);
        assert!(!globals.has_blur());
    }

    #[test]
    fn a_compositor_draws_frames_when_its_registry_says_so() {
        let mut globals = wayland::Globals::default();
        globals.added(1, "xdg_wm_base");
        assert!(!globals.has_frames());
        globals.added(2, FRAMES_GLOBAL);
        assert!(globals.has_frames());
    }

    #[test]
    fn the_loop_is_woken_only_when_the_answer_changes() {
        let wakes = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counted = Arc::clone(&wakes);
        let wake: Wake = Box::new(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        });
        let drawn = AtomicBool::new(false);
        tell(&drawn, false, &wake);
        tell(&drawn, true, &wake);
        tell(&drawn, true, &wake);
        tell(&drawn, false, &wake);
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn without_a_compositor_nothing_is_drawn() {
        assert_eq!(Backdrops::default().support(), (false, false));
        assert!(!Backdrops::default().leaves_frames());
    }
}
