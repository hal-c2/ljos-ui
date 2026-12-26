//! `WindowContainer`: an item that shows a window in its place.
//!
//! The window becomes part of the window the container is in, as Qt makes
//! it a child window: it is an item of the container, with no platform
//! window of its own even under a host. It belongs to no other window and
//! is as large as the container, whose implicit size is the window's. It
//! is shown while the container is: what else shows or hides it has a say
//! for a turn, and `close()` has none. While the container's own window is
//! hidden it stays as it was. Documentation: doc.qt.io/qt-6/qml-qtquick-windowcontainer.html;
//! pinned by `features/window/window-container.feature`.
//!
//! A container that is destroyed takes the window it shows with it, as in
//! Qt; one given another window, or none, gives the first back.
//!
//! Differences from Qt: the window's `x` and `y` stay what they were (Qt
//! reports where it is in the container's window). Its pictures are the
//! container's window's, which hears `frameSwapped` for them; in Qt 6.11
//! the window hears its own. One taken in by a container that is shown is
//! shown at once, in Qt 6.11 a turn later. A window taken
//! out of its container is a window of its own again only once the scene
//! or the host takes it, as one made with no parent is. A window the
//! container is in is refused with a warning, where Qt 6.12 never comes
//! back from taking it. A container a hot
//! reload took out of the file gives its window back too, since the file
//! may still have the window.

use std::cell::Cell;
use std::rc::Rc;

use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, ObjectId, SignalIndex, Value, WriteKind, ljos_impl,
};
use ljos_quick::{Item, set_parent_item, window_contained_changed};

use super::{
    Asked, FULL_SCREEN, HIDDEN, WINDOWED, WinState, Window, WindowSystem, adopt_loose, put,
    show_waiting, shown_focus, state_of, window_above,
};
use crate::popup::is_inside;
use crate::util::{DEPTH, check, flag, is_a, num, object, set_computed};

/// `WindowContainer`.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "WindowContainer",
    extends = Item,
    readonly_inherited(implicit_width, implicit_height)
)]
pub struct WindowContainer {
    #[ljos(base)]
    pub item: Item,
    /// The window shown in the container.
    #[ljos(notify, object = "Window")]
    pub window: Option<ObjectId>,
    /// The window the container took, to give back when it is another.
    #[ljos(skip)]
    held: Rc<Cell<Option<ObjectId>>>,
}

#[ljos_impl]
impl WindowContainer {
    #[ljos(signal, name = "containedWindowChanged")]
    fn contained_window_changed(window: Option<ObjectId>);

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init(cx.engine, cx.this)
    }
}

/// The window `me` was given (tracked).
fn given(e: &Engine, me: ObjectId) -> Option<ObjectId> {
    object(e, me, WindowContainer::WINDOW.index).filter(|w| is_a::<Window>(e, *w))
}

/// The window `me` shows (tracked): the one it was given, unless it is in
/// that one itself.
fn contained(e: &Engine, me: ObjectId) -> Option<ObjectId> {
    given(e, me).filter(|w| !is_inside(e, me, *w))
}

/// Whether the container is shown in its window, `None` while that window
/// is hidden itself (tracked). The items above it are asked too: before a
/// scene has it, it does not read hidden with them.
fn shown(e: &Engine, me: ObjectId) -> Option<bool> {
    if window_above(e, me).is_some_and(|w| !flag(e, w, Window::VISIBLE.index)) {
        return None;
    }
    let mut at = Some(me);
    for _ in 0..DEPTH {
        let Some(o) = at.filter(|o| !is_a::<Window>(e, *o)) else {
            break;
        };
        if !flag(e, o, Item::VISIBLE.index) {
            return Some(false);
        }
        at = e.visual_parent(o);
    }
    Some(true)
}

fn init(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let held = e.with::<WindowContainer, _>(me, |c| c.held.clone())?;
    let last = held.clone();
    e.connect(me, SignalIndex::DESTROYED, move |e, _| {
        if let Some(win) = last.take() {
            gone(e, me, win);
        }
    })?;
    e.effect_in(me, move |e| {
        let win = contained(e, me);
        if win.is_none()
            && let Some(outer) = given(e, me)
        {
            let refused = e.warn_if_inside(outer, Err(EngineError::InsideItself));
            check(e, "WindowContainer", refused);
        }
        let before = held.replace(win);
        if before == win {
            return;
        }
        e.untrack(|| {
            if let Some(old) = before {
                release(e, me, old);
            }
            if let Some(new) = win {
                embed(e, me, new);
            }
            let v = win.map_or(Value::Null, Value::Object);
            check(
                e,
                "WindowContainer",
                e.emit_by_name(me, "containedWindowChanged", &[v]),
            );
        });
    })?;
    // Two effects, each writing what the other reads: they agree once
    // both sizes are the same, which the second write leaves them.
    e.effect_in(me, move |e| {
        let size = contained(e, me).map_or([0.0; 2], |win| {
            [
                num(e, win, Item::WIDTH.index),
                num(e, win, Item::HEIGHT.index),
            ]
        });
        e.untrack(|| {
            for (prop, v) in [Item::IMPLICIT_WIDTH.index, Item::IMPLICIT_HEIGHT.index]
                .into_iter()
                .zip(size)
            {
                check(
                    e,
                    "WindowContainer",
                    set_computed(e, me, prop, Value::Real(v)),
                );
            }
        });
    })?;
    e.effect_in(me, move |e| {
        let Some(win) = contained(e, me) else {
            return;
        };
        let size = [
            num(e, me, Item::WIDTH.index),
            num(e, me, Item::HEIGHT.index),
        ];
        e.untrack(|| {
            for (prop, v) in [Item::WIDTH.index, Item::HEIGHT.index]
                .into_iter()
                .zip(size)
            {
                if num(e, win, prop) != v {
                    check(
                        e,
                        "WindowContainer",
                        e.write(win, prop, Value::Real(v), WriteKind::Host),
                    );
                }
            }
        });
    })?;
    // The window goes by the container a turn after either changes.
    e.effect_in(me, move |e| {
        if let Some(win) = contained(e, me)
            && let Some(on) = shown(e, me)
            && flag(e, win, Window::VISIBLE.index) != on
        {
            e.call_at(e.now(), move |e| follow(e, me));
        }
    })?;
    Ok(())
}

/// Shows or hides the window in `me` as `me` is by now.
fn follow(e: &Engine, me: ObjectId) {
    if !e.is_alive(me) {
        return;
    }
    e.untrack(|| {
        if let Some(win) = contained(e, me)
            && let Some(st) = state_of(e, win).filter(|st| st.container.get() == Some(me))
            && let Some(on) = shown(e, me)
            && flag(e, win, Window::VISIBLE.index) != on
        {
            show_held(e, win, &st, on);
        }
    });
}

/// Shows or hides `win`, which a container has. Without a host it takes
/// the keyboard as it is shown, as any window does; hidden, it leaves the
/// keys where they are.
fn show_held(e: &Engine, win: ObjectId, st: &WinState, on: bool) {
    let was = st.showing.replace(on);
    if on {
        st.surfaced.set(true);
    }
    let visibility = if on { st.wanted.get() } else { HIDDEN };
    st.own(|| {
        e.batch(|| {
            put(e, win, Window::VISIBLE.index, Value::Bool(on));
            put(e, win, Window::VISIBILITY.index, Value::Int(visibility));
        });
    });
    let sys = WindowSystem::of(e);
    if on && !was && !sys.is_hosted() {
        shown_focus(e, win, st);
    }
    sys.notify();
    if on {
        show_waiting(e, win);
    }
}

/// Makes `win` part of the container's window, and shows it if the
/// container is shown. If not, it stays as it is for now.
fn embed(e: &Engine, me: ObjectId, win: ObjectId) {
    let Some(st) = state_of(e, win) else {
        return;
    };
    st.container.set(Some(me));
    st.root.set(false);
    // What it was told to be shown as, here or before.
    let told = [
        st.asked.replace(Asked::NOTHING).visibility,
        num(e, win, Window::VISIBILITY.index) as i32,
    ];
    if let Some(told) = told.into_iter().find(|v| *v >= WINDOWED) {
        st.wanted.set(told.min(FULL_SCREEN));
    }
    check(e, "WindowContainer", set_parent_item(e, win, Some(me)));
    let on = shown(e, me) == Some(true);
    e.batch(|| {
        st.own(|| put(e, win, Window::TRANSIENT_PARENT.index, Value::Null));
        if on {
            show_held(e, win, &st, true);
        }
    });
    window_contained_changed(e, win);
    WindowSystem::of(e).notify();
}

/// The container `me` is being destroyed while it shows `win`. Another
/// container may have taken the window since: it is that one's then.
fn gone(e: &Engine, me: ObjectId, win: ObjectId) {
    if e.reload_removing() {
        release(e, me, win);
    } else if state_of(e, win).is_some_and(|st| st.container.get() == Some(me)) {
        e.destroy(win);
    }
}

/// Gives `win` back: a window of its own again.
fn release(e: &Engine, me: ObjectId, win: ObjectId) {
    if !e.is_alive(win) {
        return;
    }
    let Some(st) = state_of(e, win) else {
        return;
    };
    if st.container.get() != Some(me) {
        return;
    }
    st.container.set(None);
    // Put in another item meanwhile, it stays there, unless a host shows
    // it: a window of its own is then in no item, and the window looks at
    // that only when its parent changes.
    let parent = e.visual_parent(win);
    if parent == Some(me) || (parent.is_some() && WindowSystem::of(e).is_hosted()) {
        check(e, "WindowContainer", set_parent_item(e, win, None));
    }
    adopt_loose(e, win, &st);
    window_contained_changed(e, win);
    WindowSystem::of(e).notify();
}
