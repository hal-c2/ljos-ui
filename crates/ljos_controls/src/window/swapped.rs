//! `frameSwapped` for the windows no host shows.
//!
//! A host with a screen says when a window's picture reached it. Without
//! one a window is drawn in the scene it is an item of (a test, an
//! off-screen run), and its picture is made once the frame composed it:
//! the scene tells [`picture_made`], which tells each shown window whose
//! own items changed, in a turn of its own after the frame.
//!
//! A window is a picture of its own, as on a screen: what is above it in
//! the item tree does not hide it. A test's windows sit in its `TestCase`,
//! which shows nothing.
//!
//! Pictures are told of no faster than the display refreshes: a handler
//! that changes what it is told of (a counter shown in the window) draws
//! once a period, as on a screen, rather than asking for a frame at once
//! for ever. Nothing is asked of a window nobody listens to.

use std::cell::{Cell, RefCell};

use ljos_engine::{Engine, ObjectId};
use ljos_quick::Picture;
use ljos_runtime::Time;

use super::system::stands_free;
use super::{Window, WindowSystem, stand_in_made, stand_in_root};
use crate::util::{DEPTH, check, flag};

#[derive(Default)]
struct Swaps {
    /// What each window told of a picture was last told of.
    seen: RefCell<Vec<Seen>>,
    /// The windows the queued turn tells, each with the item that holds
    /// what it shows (the root, for a root's stand-in).
    due: RefCell<Vec<(ObjectId, ObjectId)>>,
    queued: Cell<bool>,
    /// When the last windows were told.
    last: Cell<Option<Time>>,
    /// The windows looked at for a picture, kept: an animation makes one
    /// a frame.
    windows: RefCell<Vec<ObjectId>>,
    /// The windows `update()` asked a picture of, told of by the next one
    /// that holds them though nothing in them changed.
    asked: RefCell<Vec<ObjectId>>,
}

struct Seen {
    window: ObjectId,
    /// The scene that drew it: an epoch is of one scene's changes.
    scene: u64,
    epoch: u64,
}

pub(super) fn register(engine: &Engine) {
    ljos_quick::register_picture_made(engine, picture_made);
}

/// `Window.update()` without a host: the scenes that show the window
/// make a picture though nothing in it changed, and the window is told of
/// it as of any other. One no scene shows is told nothing: no picture
/// holds it.
pub(super) fn asked(engine: &Engine, win: ObjectId) {
    let shows = stand_in_root(engine, win).unwrap_or(win);
    let swaps = engine.extension::<Swaps>();
    {
        let mut asked = swaps.asked.borrow_mut();
        if !asked.contains(&win) {
            asked.push(win);
        }
    }
    ljos_quick::request_picture(engine, shows);
}

fn picture_made(engine: &Engine, picture: &Picture<'_>) {
    let sys = WindowSystem::of(engine);
    // The host says it, of the pictures that reached its windows.
    if sys.is_hosted() {
        return;
    }
    let Some(root) = picture.root() else {
        return;
    };
    let swaps = engine.extension::<Swaps>();
    let (scene, epoch) = (picture.scene(), picture.epoch());
    let stand_in = stand_in_made(engine, root).map(|w| (w, root));
    // Taken while the windows are looked at: reading one's `visible` may
    // run a binding that makes another.
    let mut windows = std::mem::take(&mut *swaps.windows.borrow_mut());
    sys.windows_into(engine, &mut windows);
    let mut told = false;
    {
        let mut seen = swaps.seen.borrow_mut();
        seen.retain(|s| engine.is_alive(s.window));
        // Taken as the windows are: a binding read may ask again.
        let mut asked = std::mem::take(&mut *swaps.asked.borrow_mut());
        asked.retain(|w| engine.is_alive(*w));
        for (win, shows) in windows.iter().map(|w| (*w, *w)).chain(stand_in) {
            if !listens(engine, win) || !engine.untrack(|| flag(engine, win, Window::VISIBLE.index))
            {
                // Shown again, or heard again, it is given a picture. An
                // `update()` asked of it hidden is answered by that one.
                seen.retain(|s| s.window != win);
                asked.retain(|w| *w != win);
                continue;
            }
            if !picture.holds(shows) && top_of(engine, shows) != root {
                continue;
            }
            let was_asked = asked
                .iter()
                .position(|w| *w == win)
                .map(|i| asked.swap_remove(i))
                .is_some();
            // A window first drawn here, or drawn by another scene before,
            // is new to this one whatever its epochs say.
            let new = match seen.iter_mut().find(|s| s.window == win) {
                Some(s) if s.scene == scene => {
                    let changed = picture.changed_since(shows, s.epoch);
                    s.epoch = epoch;
                    changed
                }
                Some(s) => {
                    s.scene = scene;
                    s.epoch = epoch;
                    true
                }
                None => {
                    seen.push(Seen {
                        window: win,
                        scene,
                        epoch,
                    });
                    true
                }
            };
            if new || was_asked {
                swaps.due.borrow_mut().push((win, shows));
                told = true;
            }
        }
        let mut now_asked = swaps.asked.borrow_mut();
        for w in asked {
            if !now_asked.contains(&w) {
                now_asked.push(w);
            }
        }
    }
    *swaps.windows.borrow_mut() = windows;
    if told {
        queue(engine);
    }
}

/// The item at the top of the tree `item` is in: a scene's root holds
/// what it has not taken in yet, a hidden item's children say.
fn top_of(engine: &Engine, item: ObjectId) -> ObjectId {
    engine.untrack(|| {
        let mut at = item;
        for _ in 0..DEPTH {
            match engine.visual_parent(at) {
                Some(p) => at = p,
                None => break,
            }
        }
        at
    })
}

/// Whether anything hears `win`'s `frameSwapped`.
fn listens(engine: &Engine, win: ObjectId) -> bool {
    engine
        .signal_index(win, "frameSwapped")
        .is_ok_and(|s| engine.signal_connected(win, s))
}

/// A turn that tells the due windows: at once after a rest, else one
/// display period after the last.
fn queue(engine: &Engine) {
    let swaps = engine.extension::<Swaps>();
    if swaps.queued.replace(true) {
        return;
    }
    let now = engine.now();
    let period = ljos_quick::animation_frame_period(engine);
    let at = swaps
        .last
        .get()
        .map_or(now, |last| (last + period).max(now));
    engine.call_at(at, tell);
}

fn tell(engine: &Engine) {
    let swaps = engine.extension::<Swaps>();
    swaps.queued.set(false);
    let due = std::mem::take(&mut *swaps.due.borrow_mut());
    let mut told: Vec<ObjectId> = Vec::with_capacity(due.len());
    for (win, shows) in due {
        // Hidden, or gone, since the picture was made.
        if told.contains(&win) || !shown(engine, win, shows) {
            continue;
        }
        // Paced by the pictures told of, not by turns that told none (a
        // hidden window's `update()`). Set before the first handler runs:
        // one that asks for another picture is paced from this one.
        if told.is_empty() {
            swaps.last.set(Some(engine.now()));
        }
        told.push(win);
        check(
            engine,
            "Window",
            engine.emit_by_name(win, "frameSwapped", &[]),
        );
    }
}

/// Whether `win` is shown, and `shows`, what it draws, is there. Only
/// the window's own `visible` counts: the items above it do not hide it.
/// Asked again when told, a period after the picture: a window a
/// `WindowContainer` took in since, or one on its way out, is no window
/// of its own to tell (a root's stand-in is never taken in).
fn shown(engine: &Engine, win: ObjectId, shows: ObjectId) -> bool {
    engine.is_alive(win)
        && engine.is_alive(shows)
        && (shows != win || stands_free(engine, win))
        && engine.untrack(|| flag(engine, win, Window::VISIBLE.index))
}
