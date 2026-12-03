//! A window's slot: what the loop keeps of one window of the
//! application, open or hidden, and how its passes are paced.

use std::time::{Duration, Instant};

use ljos_controls::WindowSpec;
use ljos_egui::LjosView;
use ljos_engine::ObjectId;
use ljos_host::WindowState;

use super::{BACKGROUND, HEARTBEAT, earlier};
use crate::present::LastPicture;
use crate::surface::{Painter, Surface};

/// One window of the application: what stays while it is hidden (the
/// context, the view, the painter with its pictures) and what it has
/// while it is open (the surface).
pub(super) struct Slot {
    /// The `Window` QML sees for a plain root shown here, once it asked.
    pub(super) plain_root_window: Option<ObjectId>,
    pub(super) key: u64,
    /// The QML `Window` shown. `None` for a root that is a plain item,
    /// which the shell gives a window of its own.
    pub(super) window: Option<ObjectId>,
    pub(super) ctx: egui::Context,
    /// `None` for the root's window: its view is the application's.
    pub(super) view: Option<LjosView>,
    pub(super) surface: Option<Surface>,
    pub(super) painter: Option<Painter>,
    /// What the platform's window was last made to be.
    pub(super) applied: Option<WindowSpec>,
    /// The accessibility adapter was sent the scene's tree.
    pub(super) tree_told: bool,
    /// The modifiers the window's keyboard holds, as the platform last
    /// said; egui-winit keeps its own to itself.
    pub(super) modifiers: ljos_host::Modifiers,
    /// egui's tree as the adapter was last sent it. The same again
    /// changes nothing a reader hears, and still woke the adapter's
    /// thread on every pass.
    pub(super) sent_root: Option<egui::accesskit::TreeUpdate>,
    /// Pictures the painter has not been given yet.
    pub(super) pending: egui::TexturesDelta,
    /// What the window asked for through egui (cut, copy, paste).
    pub(super) actions: Vec<egui_winit::ActionRequested>,
    /// When the platform was asked to let the window draw, and has not.
    pub(super) redraw_asked: Option<Instant>,
    /// The platform let the window draw after the last frame it showed:
    /// the display has taken that frame, and the next can be drawn at
    /// once. Asking again would cost a turn of the loop to hear yes.
    pub(super) redraw_granted: bool,
    /// The platform did not let it draw in time: it is out of sight.
    pub(super) stalled: bool,
    /// The last pass's picture reached the window: its QML window hears
    /// `frameSwapped`.
    pub(super) swapped: bool,
    /// The platform said that nothing of the window can be seen.
    pub(super) occluded: bool,
    /// The title bar's insets in the window's points, at the scale they
    /// were measured with, and the zoom they were last given to the scene's
    /// safe area at (`None` before they are): a pass at another zoom gives
    /// them again.
    pub(super) safe_area: Option<([f64; 4], Option<f32>)>,
    /// When a pass that is not drawn last ran, and when the next is due.
    pub(super) undrawn_pass_at: Option<Instant>,
    pub(super) undrawn_pass_due: Option<Instant>,
    /// When to see whether the platform gave the size that was asked for.
    pub(super) size_check: Option<Instant>,
    /// What the QML window was last told of its platform window.
    pub(super) told_size: Option<[f64; 2]>,
    /// Another QML window was put in the platform's window, and it has
    /// not been told the size that window has.
    pub(super) size_untold: bool,
    pub(super) told_pos: Option<[f64; 2]>,
    pub(super) told_state: Option<WindowState>,
    /// The platform's count of icon changes when the window was given
    /// its icon.
    pub(super) told_icons: u64,
    /// A modal window keeps the user out of this one.
    pub(super) blocked: bool,
    /// The platform refused the window; it is not asked again.
    pub(super) broken: bool,
    /// `requestActivate()` came before the window was on the screen.
    pub(super) activate: bool,
    /// Which display it is on, and how often that one draws.
    pub(super) screen: Option<usize>,
    pub(super) refresh: Option<f64>,
    /// egui's time for this window counts from here.
    pub(super) started: Instant,
    pub(super) clear: egui::Color32,
    /// What the window shows, so that a pass that changes none of it is
    /// not drawn.
    pub(super) shown: LastPicture,
    /// Passes in a row since the window was last drawn.
    pub(super) undrawn: u32,
    /// Passes that were not drawn asked for the next at once: it waits
    /// until here, a frame later, as a drawn one waits for the display;
    /// or until the scene's next timer.
    pub(super) held: Option<Instant>,
    /// The frame part of `held`: what a pass asked for at once waits for.
    pub(super) paced: Option<Instant>,
    /// When the last drawn pass held the next until: the display's
    /// rhythm, which the next keeps if it began on time.
    pub(super) beat: Option<Instant>,
    /// The user did something the window shows (a key, a click, a save
    /// of its QML), and no pass has drawn it yet.
    pub(super) heard: bool,
    /// A pass was drawn ahead of the display's frame since the last one
    /// drawn at it.
    pub(super) ahead: bool,
    /// The pass about to run is drawn ahead of the display's frame.
    pub(super) drawing_ahead: bool,
    /// When the earliest repaint the next pass answers was due, for the
    /// inspector.
    #[cfg(feature = "mcp")]
    pub(super) asked: Option<Instant>,
}

impl std::fmt::Debug for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slot")
            .field("key", &self.key)
            .field("window", &self.window)
            .field("surface", &self.surface)
            .finish_non_exhaustive()
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        // egui takes a delta that is dropped with pictures in it for a
        // mistake. Here it is none: the window they were for is gone.
        self.pending.clear();
    }
}

impl Slot {
    pub(super) fn new(
        key: u64,
        window: Option<ObjectId>,
        ctx: egui::Context,
        view: Option<LjosView>,
    ) -> Self {
        Self {
            key,
            window,
            ctx,
            view,
            surface: None,
            painter: None,
            applied: None,
            tree_told: false,
            modifiers: ljos_host::Modifiers::default(),
            sent_root: None,
            pending: egui::TexturesDelta::default(),
            actions: Vec::new(),
            redraw_asked: None,
            redraw_granted: false,
            stalled: false,
            swapped: false,
            occluded: false,
            safe_area: None,
            undrawn_pass_at: None,
            undrawn_pass_due: None,
            size_check: None,
            told_size: None,
            size_untold: false,
            told_pos: None,
            told_state: None,
            plain_root_window: None,
            told_icons: 0,
            blocked: false,
            broken: false,
            activate: false,
            screen: None,
            refresh: None,
            started: Instant::now(),
            clear: egui::Color32::WHITE,
            shown: LastPicture::default(),
            undrawn: 0,
            held: None,
            paced: None,
            beat: None,
            heard: false,
            ahead: false,
            drawing_ahead: false,
            #[cfg(feature = "mcp")]
            asked: None,
        }
    }

    pub(super) fn is_root(&self) -> bool {
        self.view.is_none()
    }

    /// Open, but nothing of it is on the screen: drawing it would be for
    /// nobody, and on some platforms would not wait for the display.
    pub(super) fn out_of_sight(&self) -> bool {
        self.occluded
            || self.stalled
            || self
                .surface
                .as_ref()
                .is_some_and(|s| s.window.is_minimized() == Some(true))
    }

    /// A pass that is not drawn is due at `now`, or as soon after it as
    /// such passes may follow each other.
    pub(super) fn want_undrawn_pass(&mut self, now: Instant) {
        let gap = if self.is_root() {
            HEARTBEAT
        } else {
            BACKGROUND
        };
        let at = self
            .undrawn_pass_at
            .map_or(now, |last| (last + gap).max(now));
        self.undrawn_pass_due = earlier(self.undrawn_pass_due, Some(at));
    }

    /// The platform's window is gone, or another one: nothing that was
    /// known of it holds.
    pub(super) fn forget_platform(&mut self) {
        self.tree_told = false;
        self.sent_root = None;
        self.redraw_asked = None;
        self.redraw_granted = false;
        self.stalled = false;
        self.occluded = false;
        self.undrawn_pass_due = None;
        self.size_check = None;
        self.told_size = None;
        self.told_pos = None;
        self.told_state = None;
        self.activate = false;
        self.screen = None;
        self.shown.forget();
        self.undrawn = 0;
        self.held = None;
        self.paced = None;
        self.beat = None;
        self.heard = false;
        self.ahead = false;
    }

    /// What the window showed may be gone, whichever painter drew it: the
    /// next pass draws it all. A painter that keeps its own last picture
    /// would otherwise find nothing changed, and leave the window as the
    /// platform left it.
    pub(super) fn forget_shown(&mut self) {
        self.shown.forget();
        if let Some(Painter::Cpu(painter)) = self.painter.as_mut() {
            painter.forget();
        }
    }

    /// A pass changed nothing to draw; the scene wants the next in
    /// `wake`. Drawn passes are paced by the display, which this one did
    /// not wait for: the next waits for the scene
    /// (`LjosView::wakes_in`). One that comes at once is let through (what
    /// the pass changed is laid out and shown by the next), and from the
    /// second in a row they wait a frame, so that a scene
    /// whose animations show nothing does not spin. A scene that asks for
    /// a later pass is not held past it: it asks for its next frame a
    /// frame after its last, so it does not spin, and a wheel turned while
    /// a frame was presented runs two passes that show nothing yet (the
    /// glide starts where the content is), after which a whole frame's
    /// wait missed the display's next, and the glide was shown at half
    /// its rate.
    pub(super) fn not_drawn(&mut self, now: Instant, wake: Option<Duration>) {
        self.undrawn += 1;
        let least = if self.undrawn > 1 {
            self.frame_interval()
        } else {
            Duration::ZERO
        };
        let wait = match wake {
            Some(w) if w > Duration::ZERO => w,
            _ => least,
        };
        self.held = (wait > Duration::ZERO).then(|| now + wait);
        self.paced = (least > Duration::ZERO).then(|| now + least);
    }

    /// Something asked for a pass at once: another thread's result, the
    /// inspector, a change. It waits for the frame, or for the scene if
    /// that comes sooner, and not for the scene's timer, which is what it
    /// would wait for until it fires.
    pub(super) fn asked_at_once(&mut self) {
        self.held = match (self.held, self.paced) {
            (Some(held), Some(paced)) => Some(held.min(paced)),
            (_, paced) => paced,
        };
    }

    /// An assistive technology asked something (to type, to focus, for
    /// the tree), which is the user's input as a key is. Its pass is not
    /// paced: the hold waits for the scene's next wish, which may be a
    /// long way off (a focused field's cursor blink), and what the user
    /// did is heard now. A window event clears the hold the same way.
    pub(super) fn heard_input(&mut self) {
        self.held = None;
    }

    /// The user did something the window shows: a key, a click, a turn
    /// of the wheel, a save of its QML. Its pass is not paced, and is
    /// drawn ahead of the display's frame where the window waits for one
    /// ([`draws_ahead`](Self::draws_ahead)).
    pub(super) fn heard_act(&mut self) {
        self.heard_input();
        self.heard = true;
    }

    /// Whether the pass for what the user did is drawn now rather than at
    /// the display's next frame. A window that animates always waits for
    /// one: its last frame asked for the next, and the platform lets it
    /// draw only once the display has taken that frame, so a key pressed
    /// between two frames was shown at the one after the next, a frame
    /// late (#833). Drawn now, the display shows it at its next frame,
    /// with the animation's step at that time; the animation's own frame
    /// follows when the platform lets the window draw, on its beat. Once
    /// a frame: a second key in the same frame waits for it. Only for the
    /// processor's painter, whose picture is handed over without waiting:
    /// a GL swap waits for the display's frame itself (`gl.rs`), and would
    /// hold the loop there.
    pub(super) fn draws_ahead(&self) -> bool {
        self.waits_with_an_act()
            && !self.out_of_sight()
            && matches!(self.painter, Some(Painter::Cpu(_)))
            && self.surface.as_ref().is_some_and(|s| s.shown)
    }

    /// What the user did waits for the display's frame, and none was
    /// drawn ahead of it since the last.
    pub(super) fn waits_with_an_act(&self) -> bool {
        self.heard && !self.ahead && !self.redraw_granted
    }

    /// A pass ahead of the display's frame ([`draws_ahead`]) ran, and
    /// `drew` a picture or found nothing changed. The display's rhythm
    /// stays as the last frame drawn at it set it, so that the
    /// animation's next frame is on time: `beat`, and the hold until it.
    /// One that drew nothing leaves the next act its turn ahead, and
    /// waits for the scene's wish in `wake` as [`not_drawn`] would, but
    /// never past the beat: a pass the scene asks for at once runs at
    /// once, and repeated passes that draw nothing are still paced.
    ///
    /// [`draws_ahead`]: Self::draws_ahead
    /// [`not_drawn`]: Self::not_drawn
    pub(super) fn drawn_ahead(&mut self, now: Instant, drew: bool, wake: Option<Duration>) {
        let beat = self.beat.filter(|beat| *beat > now);
        self.heard = false;
        if drew {
            self.undrawn = 0;
            self.ahead = true;
            self.held = beat;
            self.paced = beat;
            return;
        }
        self.not_drawn(now, wake);
        let by_the_beat = |t: Option<Instant>| match (t, beat) {
            (Some(t), Some(beat)) => Some(t.min(beat)),
            (t, _) => t,
        };
        self.held = by_the_beat(self.held);
        self.paced = by_the_beat(self.paced);
    }

    /// A pass that began at `began` was drawn. The display holds a drawn
    /// frame until it is shown, which paces the passes, except where
    /// presenting returns at once: a software rasteriser on an X server
    /// without DRI3 does, and an animation there was drawn three times a
    /// frame. The next pass waits until a frame after this one began. A
    /// display that holds the frame has waited for most of that already,
    /// and the passes keep its phase: counted from a frame that began
    /// before, each pass started as long after the display's refresh as
    /// that one had, and those that then missed the next refresh were
    /// shown two apart. A pass that began a little after it was let go
    /// (the loop wakes late, the platform hands the redraw over late) does
    /// not push the next back by as much: counted from each one's start,
    /// the passes came a frame and a millisecond apart on a display that
    /// draws every frame, and one in fifty missed its refresh.
    pub(super) fn drawn(&mut self, began: Instant, now: Instant) {
        self.undrawn = 0;
        self.redraw_granted = false;
        self.heard = false;
        self.ahead = false;
        let interval = self.frame_hold();
        let from = match self.beat {
            Some(beat) if began >= beat && began < beat + interval / 2 => beat,
            _ => began,
        };
        let due = from + interval;
        self.beat = Some(due);
        self.held = (due > now).then_some(due);
        self.paced = self.held;
    }

    /// How long a drawn pass holds the next. A display that does not say
    /// how often it draws may draw more often than the 60 Hz assumed for
    /// it: the sandbox's headless one says 0 and draws at about 62, and a
    /// pass held a 60 Hz frame missed one refresh in thirty. Held three
    /// quarters of that, the platform's own pacing (the frame callback, a
    /// swap that waits) decides, and a presenter that returns at once
    /// still does not draw a frame more than four times in three.
    pub(super) fn frame_hold(&self) -> Duration {
        match self.refresh.filter(|hz| *hz > 0.0) {
            Some(hz) => Duration::from_secs_f64(1.0 / hz),
            None => Duration::from_secs_f64(0.75 / 60.0),
        }
    }

    /// When a pass asked for at `when` wakes the loop. A window on the
    /// screen draws at the display's frame, after the wake, so it is woken
    /// for the display's frame before an animation's next one (see
    /// [`wake_for_display`]). A window that is not drawn runs its pass at
    /// the wake, which is at its time.
    pub(super) fn wake_for(&self, now: Instant, when: Instant) -> Instant {
        if self.surface.is_none() || self.out_of_sight() {
            return when;
        }
        wake_for_display(now, when, self.frame_interval(), self.held)
    }

    /// How long a frame is shown on the window's display.
    pub(super) fn frame_interval(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.refresh.filter(|hz| *hz > 0.0).unwrap_or(60.0))
    }
}

/// When the loop wakes for a pass asked for at `when`, of a window that
/// draws at the display's frame (`frame` apart) and is held until `held`.
/// The next frame of an animation or a fling, nearer than the frame after
/// the next, is woken for half a frame early, the tolerance the view takes
/// a pass early by (`LjosView::wakes_in`), so that the display's frame
/// before its time runs it. Woken at its time, a pass that began late put
/// the next one a frame and that much after it: the passes came 17.1 ms
/// apart where the display drew every 16.2, and one frame in eighteen
/// showed nothing new. The view asks for its time, not this early, since
/// a host that runs the pass at the wake itself would run an animation at
/// twice its rate. A later wake, a timer's, is at its time. Nothing is
/// woken for before the hold ends: the loop would wake only to hear so.
pub(super) fn wake_for_display(
    now: Instant,
    when: Instant,
    frame: Duration,
    held: Option<Instant>,
) -> Instant {
    let early = frame / 2;
    let when = if when.saturating_duration_since(now) < frame + early {
        when.checked_sub(early).map_or(now, |w| w.max(now))
    } else {
        when
    };
    held.map_or(when, |held| when.max(held))
}
