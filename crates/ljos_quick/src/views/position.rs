//! Bringing a view to a row, and asking which row is at a point.
//!
//! A row the view never laid out has no known place. The view then lays
//! rows out around where rows of the average length would put it, which
//! measures the row, and goes there: the row is where the method said,
//! and the estimate only shows in `contentY` and the length of the
//! content, as it does in Qt.

use ljos_engine::{Engine, ObjectId, Value};

use super::state::{
    Geo, Sent, Slot, ViewState, asked_snap, position_mode, position_target, snap_target,
};
use super::{GridView, ItemView, ListView, pass, put, state_of};
use crate::flickable::{self, Flickable, Y};
use crate::item::Item;

/// `highlightRangeMode: StrictlyEnforceRange`.
const STRICT_RANGE: i32 = 2;

pub(crate) fn at_index(e: &Engine, view: ObjectId, index: i32, mode: i32) {
    go(e, view, index, mode, None);
}

/// `positionViewAtEnd` and `positionViewAtBeginning`: past the last row
/// and before the first, so that a footer or a header shows.
pub(crate) fn at_end(e: &Engine, view: ObjectId, end: bool) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    let rows = st.delegates().map_or(0, |d| d.count());
    if rows > 0 {
        let (row, mode) = if end {
            (rows - 1, position_mode::END)
        } else {
            (0, position_mode::BEGINNING)
        };
        go(e, view, row as i32, mode, Some(end));
        return;
    }
    e.untrack(|| {
        let g = pass::read_geo(e, view, &st);
        let b = flickable::bounds(e, view, g.main);
        st.positioned.set(true);
        flickable::scroll_to(e, view, g.main, edge_of(&g, (b.min, b.max), end));
    });
    pass::refresh(e, view);
}

/// What the view does with a row it is asked for: with a highlight range,
/// `SnapPosition` puts it where the range begins, and a view that snaps
/// goes to the nearest place it can rest at (Qt 6.11.2, which does so with
/// `StrictlyEnforceRange` also without a `snapMode`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stand {
    /// Where the range begins; 0 without one.
    begin: f64,
    snaps: bool,
}

impl Stand {
    pub(crate) fn read(e: &Engine, view: ObjectId, grid: bool) -> Self {
        let range = pass::rd(e, view, ItemView::HIGHLIGHT_RANGE_MODE.index) as i32;
        let begin = if range == 0 {
            0.0
        } else {
            pass::rd(e, view, ItemView::PREFERRED_HIGHLIGHT_BEGIN.index)
        };
        Self {
            begin,
            snaps: range == STRICT_RANGE || snap_mode(e, view, grid) != 0,
        }
    }

    /// [`position_target`] in this view.
    pub(crate) fn target(self, mode: i32, pos: f64, size: f64, v0: f64, view: f64) -> Option<f64> {
        let to = position_target(mode, pos, size, v0, view)?;
        Some(if mode == position_mode::SNAP_POSITION {
            to - self.begin
        } else {
            to
        })
    }

    /// Where the view rests when it is asked to go `to`, of `lines` lines
    /// in all; `None` while the rows around there are not laid out.
    pub(crate) fn settled<'a>(
        self,
        slots: impl Iterator<Item = &'a Slot>,
        lines: usize,
        to: f64,
        ends: (f64, f64),
    ) -> Option<f64> {
        if self.snaps {
            asked_snap(slots, lines, self.begin, to, ends)
        } else {
            Some(to)
        }
    }
}

/// The first and the last place the view can be at, logically.
pub(crate) fn ends_of(g: &Geo, b: &flickable::AxisState) -> (f64, f64) {
    let (min, max) = (g.viewport(b.min), g.viewport(b.max));
    if g.reversed { (max, min) } else { (min, max) }
}

/// The end of the content, or its beginning: rows that run against the
/// coordinate begin at its far end.
fn edge_of(g: &Geo, (min, max): (f64, f64), end: bool) -> f64 {
    if end != g.reversed { max } else { min }
}

/// Brings row `index` where `mode` says, or with `edge` the end or the
/// beginning of the content. Where that is is worked out first: the rows
/// are laid out there, and the view is given its place and the length of
/// the content those rows make in one go, so that it moves once and makes
/// delegates only for the rows it shows and the one it measured.
fn go(e: &Engine, view: ObjectId, index: i32, mode: i32, edge: Option<bool>) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    let Some(d) = st.delegates() else {
        return;
    };
    let Some(row) = usize::try_from(index).ok().filter(|r| *r < d.count()) else {
        return;
    };
    // A change waiting for the next polish is laid out first, as a script
    // that asks for a row expects the rows the model has now.
    if st.due.get() {
        pass::refresh(e, view);
    }
    let mut moved = st.passes.get();
    // Whether the rows were laid out where the view already was, as the
    // layout effect last laid them out.
    let mut stayed = false;
    let mut skipped = false;
    e.untrack(|| {
        let g = pass::read_geo(e, view, &st);
        super::current::resume(e, view, &st, &g);
        let dir = flickable::dir(g.main);
        let line = g.line_of(row);
        let p0 = pass::rd(e, view, dir.position);
        let v0 = g.viewport(p0);
        let known = |measured: bool| {
            let slots = st.slots.borrow();
            let found = slots.iter().find(|s| s.line == line)?;
            // With the section heading before it, as qml6 does.
            let span = if found.lead > 0.0 {
                (found.top(), found.lead + found.size)
            } else {
                let at = pass::place_now(e, &st, &g, row);
                (at.unwrap_or(found.pos), found.size)
            };
            (found.measured || !measured).then_some(span)
        };
        let stand = Stand::read(e, view, g.grid);
        let lines = g.lines(d.count());
        let mut guessed = false;
        let mut unmeasured = false;
        // Qt 6.12: a grid that is to begin with its first row, and does not
        // show it, starts over at 0. The current row has a delegate anyway.
        let over = g.grid
            && row == 0
            && mode == position_mode::BEGINNING
            && st.start.get() != 0.0
            && st.slots.borrow().first().is_none_or(|s| s.line > 0);
        if over {
            st.start.set(0.0);
            st.slots.borrow_mut().clear();
            st.rows_changed.set(true);
        }
        st.asked.set(Some(row));
        st.sent.set(None);
        let span = if g.grid {
            let there = (!over).then(|| pass::place_now(e, &st, &g, row)).flatten();
            let at = there.unwrap_or_else(|| st.start.get() + line as f64 * g.cell_main);
            Some((at, g.cell_main))
        } else {
            known(true)
        };
        let span = span.or_else(|| {
            guessed = true;
            let first = st.avg.get() <= 0.0;
            // The first row starts the content, wherever the view was;
            // another is where rows of the average length put it.
            let guess = if line == 0 {
                0.0
            } else if !first {
                st.place_of(line, g.spacing)
            } else {
                // No row was ever measured, as in a view that had no length
                // to show one: this one says how long those before it are.
                st.anchor.set((line, 0.0));
                pass::pass(e, view, &st, Some(0.0));
                st.places.borrow_mut().clear();
                line as f64 * (st.avg.get() + g.spacing)
            };
            st.anchor.set((line, guess));
            let around = if g.sized() {
                stand.target(mode, guess, st.avg.get(), v0, g.view_main)
            } else {
                None
            };
            pass::pass(e, view, &st, Some(around.unwrap_or(guess)));
            unmeasured = first
                && !d
                    .key_at(row)
                    .is_some_and(|k| st.sizes.borrow().contains_key(&k));
            known(false)
        });
        let Some((pos, size)) = span else {
            return;
        };
        let to = stand.target(mode, pos, size, v0, g.view_main);
        let Some(to) = to.or(edge.map(|_| v0)) else {
            return;
        };
        // Where the view goes if the content keeps its length: the rows
        // are laid out for what it will show, not for a place past the
        // ends of the content it cannot go to. A view that snaps knows
        // where it rests by the rows laid out there.
        let place = |b: &flickable::AxisState| {
            if let Some(end) = edge {
                return edge_of(&g, (b.min, b.max), end);
            }
            let rests = stand.settled(st.slots.borrow().iter(), lines, to, ends_of(&g, b));
            g.content_position(rests.unwrap_or(to))
                .clamp(b.min.min(b.max), b.max)
        };
        let b0 = flickable::bounds(e, view, g.main);
        st.positioned.set(true);
        // Where it was told to go is where it stays.
        st.follow.set(false);
        // Already there, with the rows the layout effect laid out there
        // and nothing waiting: a pass would lay out the same rows again.
        // A display that shows the last row each time one is edited asks
        // this at every change.
        let current = !st.due.get()
            && !st.dirty.get()
            && st.pending.borrow().is_none()
            && !e.graph().batching();
        if current && !guessed && !over && place(&b0) == p0 {
            st.bound(&b0);
            st.at_edge.set(edge.map(|end| (end, p0)));
            skipped = true;
            return;
        }
        let lay_at = g.viewport(place(&b0));
        st.laid.set(None);
        pass::pass(e, view, &st, Some(lay_at));
        moved = st.passes.get();
        let laid = st.laid.take();
        e.batch(|| {
            if let Some((origin, length)) = laid {
                put(e, view, dir.origin, Value::Real(origin));
                put(e, view, dir.content, Value::Real(length));
            }
            let b = flickable::bounds(e, view, g.main);
            let at = place(&b);
            stayed = !guessed && at == p0 && g.viewport(at) == lay_at;
            st.bound(&b);
            st.leave(&g, at);
            flickable::scroll_to(e, view, g.main, at);
            st.at_edge.set(edge.map(|end| (end, at)));
            if unmeasured && edge.is_none() {
                st.sent.set(Some(Sent {
                    row,
                    mode,
                    from: v0,
                    length: g.view_main,
                    at,
                }));
            }
        });
    });
    st.asked.set(None);
    // What is shown now has its delegates when this returns. The layout
    // effect has laid them out again if the view moved. If it did not,
    // it is run for the delegates the pass made, unless the pass laid
    // out the same ones where the effect last did: it would do the same
    // again.
    if skipped {
        return;
    }
    let Some(st) = state_of(e, view) else {
        return;
    };
    if st.dirty.replace(false) {
        pass::refresh(e, view);
        return;
    }
    if st.passes.get() != moved {
        return;
    }
    let same = stayed
        && st.pending.borrow().is_none()
        && *st.sized.borrow() == pass::sized_items(&st, st.grid.get());
    if !same {
        pass::refresh(e, view);
    }
}

/// The row at a point of the content, if one is shown there: the first whose
/// delegate is there now, as large as itself in a list and as a cell in a
/// grid. A heading is no row, nor is the space between two (Qt 6.12).
pub(crate) fn index_at(e: &Engine, view: ObjectId, x: f64, y: f64) -> Option<usize> {
    let st = state_of(e, view)?;
    e.untrack(|| {
        let g = pass::read_geo(e, view, &st);
        let placed = st.placed.borrow().clone();
        placed.iter().find_map(|p| {
            let (row, o, ..) = *p;
            if !e.is_alive(o) {
                return None;
            }
            let n = |p| pass::rd(e, o, p);
            let mut at = [n(Item::X.index), n(Item::Y.index)];
            if pass::settling(e, &st, o) {
                // One that a transition moves is where it goes to.
                at[g.main] = g.in_content(p.2, p.3);
                if g.grid {
                    at[1 - g.main] = g.cross_of(row % g.per_line.max(1));
                }
            }
            let size = if !g.grid {
                [n(Item::WIDTH.index), n(Item::HEIGHT.index)]
            } else if g.main == Y {
                [g.cell_cross, g.cell_main]
            } else {
                [g.cell_main, g.cell_cross]
            };
            let inside = x >= at[0] && x < at[0] + size[0] && y >= at[1] && y < at[1] + size[1];
            (inside && !st.is_aside(o)).then_some(row)
        })
    })
}

/// `snapMode`: a view that came to rest starts where a row starts.
pub(crate) fn snap(e: &Engine, view: ObjectId) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    e.untrack(|| {
        if !snaps(e, view, st.grid.get()) {
            return;
        }
        let g = pass::read_geo(e, view, &st);
        let tops: Vec<f64> = st.slots.borrow().iter().map(Slot::top).collect();
        rest(e, view, &g, tops.into_iter(), None);
    });
}

/// `snapMode` after the rows were laid out anew: they are elsewhere under a
/// view that stayed where it was, and it goes to the start of one again. Not
/// while something moves it, which ends on a row by itself, nor away from a
/// current row, `current`, it shows whole.
pub(crate) fn snap_laid(
    e: &Engine,
    view: ObjectId,
    st: &ViewState,
    g: &Geo,
    tops: impl Iterator<Item = f64>,
    current: Option<(f64, f64)>,
) {
    let busy = st.follow.get()
        || st.sent.get().is_some()
        || flickable::flag(e, view, Flickable::MOVING.index);
    if !busy && snaps(e, view, g.grid) {
        rest(e, view, g, tops, current);
    }
}

fn snap_mode(e: &Engine, view: ObjectId, grid: bool) -> i32 {
    let mode = if grid {
        GridView::SNAP_MODE.index
    } else {
        ListView::SNAP_MODE.index
    };
    pass::rd(e, view, mode) as i32
}

fn snaps(e: &Engine, view: ObjectId, grid: bool) -> bool {
    // A view that keeps its current row in one place rests by that row.
    let strict = pass::rd(e, view, ItemView::HIGHLIGHT_RANGE_MODE.index) as i32 == STRICT_RANGE;
    snap_mode(e, view, grid) != 0 && !strict
}

/// Brings the view to the nearest place it can rest at. It stays where that
/// would cut `whole`, a row it shows whole.
fn rest(
    e: &Engine,
    view: ObjectId,
    g: &Geo,
    tops: impl Iterator<Item = f64>,
    whole: Option<(f64, f64)>,
) {
    let b = flickable::bounds(e, view, g.main);
    let v0 = g.viewport(b.position);
    let Some(to) = snap_target(tops, v0, ends_of(g, &b)) else {
        return;
    };
    let shows = |v: f64| whole.is_some_and(|(at, size)| at >= v && at + size <= v + g.view_main);
    let at = g.content_position(to);
    if at != b.position && (shows(to) || !shows(v0)) {
        flickable::scroll_to(e, view, g.main, at);
    }
}
