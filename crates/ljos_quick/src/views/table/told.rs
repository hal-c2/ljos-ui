//! When a table view says that its cells were laid out (`layoutChanged`).
//!
//! The cells are laid out as soon as a size, a spacing or the place
//! changes, and with the frame when the model does. The signal comes as
//! often as on qml6, which lays them all out later: at once where a scroll
//! brings a row or column in or takes one out and for `forceLayout()`, and
//! for all else once, when the scene is next polished, however many rows
//! were appended or sizes set until then. The first one comes when the
//! component the view is in is made, before its `Component.onCompleted`.
//!
//! What a handler of the signal changes itself is told at a later polish,
//! never while it runs.

use std::cell::{Cell, RefCell};

use ljos_engine::{Engine, ObjectId};

use super::state_of;
use crate::views::warn;

/// What a view told last, and what it has to tell.
#[derive(Default)]
pub(crate) struct Told {
    /// The component the view is in is made.
    made: Cell<bool>,
    last: Cell<Option<Laid>>,
    /// The next pass lays out other cells, or by other providers.
    other: Cell<bool>,
    forced: Cell<bool>,
    /// How often a layout was forced, for the views synced to this one.
    forces: Cell<u64>,
    /// It tells at the next polish.
    due: Cell<bool>,
    telling: Cell<bool>,
}

/// What a pass laid the cells out by and came to, besides the place of
/// each row and column.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Laid {
    pub at: (f64, f64),
    pub view: (f64, f64),
    pub content: (f64, f64),
    pub gaps: (f64, f64),
    pub cells: (usize, usize),
    /// Top and bottom row, left and right column.
    pub shown: [i32; 4],
    /// [`Told::forces`] of the view this one is synced to.
    pub sync_forces: u64,
}

impl Told {
    /// The rows, the columns or what gives their sizes are other ones.
    pub fn other_cells(&self) {
        self.other.set(true);
    }

    /// `forceLayout()`: whether the next pass is to tell. In a handler of
    /// the signal it is not to lay out at all.
    pub fn force(&self) -> bool {
        if self.telling.get() {
            return false;
        }
        self.forced.set(true);
        self.forces.set(self.forces.get() + 1);
        true
    }

    pub fn is_forced(&self) -> bool {
        self.forced.get()
    }

    pub fn forces(&self) -> u64 {
        self.forces.get()
    }
}

/// The views that tell at the next polish.
#[derive(Default)]
struct Due(RefCell<Vec<ObjectId>>);

/// The component `view` is in is made: its first layout is told.
pub(super) fn made(e: &Engine, view: ObjectId) {
    if let Some(st) = state_of(e, view) {
        st.told.made.set(true);
        tell(e, view, &st.told);
    }
}

/// A pass laid out `now`; `moved`: some row or column is elsewhere.
pub(super) fn laid(e: &Engine, view: ObjectId, told: &Told, now: Laid, moved: bool) {
    let last = told.last.replace(Some(now));
    let forced = told.forced.take() || last.is_some_and(|l| l.sync_forces != now.sync_forces);
    let other = told.other.take();
    if !told.made.get() {
        return;
    }
    // A scroll is something to tell where it brings a row or column in or
    // takes one out, and is that one thing with all the pass came to.
    let scrolled = last.is_some_and(|l| l.at != now.at);
    let same = |l: Laid| {
        let l = Laid { at: now.at, ..l };
        (
            l == now && !moved,
            l.view == now.view && l.gaps == now.gaps && l.cells == now.cells,
        )
    };
    let (nothing_new, only_scrolled) = last.map_or((false, false), same);
    if !forced && !other && nothing_new {
        return;
    }
    let only_scrolled = scrolled && only_scrolled && !other;
    // What is due anyway is told with the scroll, not twice.
    if (forced || (only_scrolled && !told.due.get())) && !told.telling.get() {
        tell(e, view, told);
    } else {
        later(e, view, told);
    }
}

fn later(e: &Engine, view: ObjectId, told: &Told) {
    if !told.due.replace(true) {
        e.extension::<Due>().0.borrow_mut().push(view);
        e.request_wake();
    }
}

fn tell(e: &Engine, view: ObjectId, told: &Told) {
    told.due.set(false);
    told.telling.set(true);
    let said = e.emit_by_name(view, "layoutChanged", &[]);
    told.telling.set(false);
    if !e.is_alive(view) {
        return;
    }
    warn(e, "layoutChanged", said);
    // A pass that tells is run again for what the handler wrote. What a
    // scroll by the handler brings in is told later, as all it changes: a
    // handler that scrolls each time would go on for ever.
    let at = super::layout::content_at(e, view);
    if let Some(last) = told.last.get() {
        told.last.set(Some(Laid { at, ..last }));
    }
}

/// The scene is polished: the views that have something to tell do.
pub(crate) fn polish_ends(e: &Engine) {
    let due = std::mem::take(&mut *e.extension::<Due>().0.borrow_mut());
    for view in due {
        // It may have told since, when a layout was forced.
        if let Some(st) = state_of(e, view).filter(|st| e.is_alive(view) && st.told.due.get()) {
            tell(e, view, &st.told);
        }
    }
}
