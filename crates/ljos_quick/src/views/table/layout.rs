//! The layout pass of a table view: which rows have delegates, how tall
//! each row and how wide each column is, and where each cell goes.
//!
//! The rows are walked from the top. A row in sight gets a delegate for
//! each of its cells in sight and is as tall as its tallest (or as the
//! `rowHeightProvider` says); a row out of sight that was never measured
//! counts as tall as the average of those that were, so `contentHeight`
//! of a long table is a guess that gets better as it moves. A row given a
//! height of 0 is hidden: it has no delegates, takes no spacing and does
//! not count in the average. Across, only the columns in sight get
//! delegates ([`super::columns`]). Delegates of cells that leave go to the
//! pool with `reuseItems`, hidden there, and so do those of rows that left
//! the model. A view that begins with no cells makes those of the next
//! column and the next row too and pools them, so that the first line that
//! scrolls in finds its delegates made.
//!
//! A view with a `syncView` lays out by it in the directions
//! `syncDirection` gives: the other's columns, rows, spacing and content
//! size stand for its own, and the two share a content position.

use std::collections::HashSet;
use std::rc::Rc;

use ljos_engine::{
    Engine, ItemModel, ItemSelectionModel, Made, ObjectId, PropIndex, PropertyFlags, Value,
    WriteKind,
};

use super::columns::{self, Columns, Found};
use super::delegates::CellDelegates;
use super::told::{self, Laid};
use super::{TableState, TableView, state_of};
use crate::flickable::Flickable;
use crate::item::{Item, is_item, write_computed, write_placed};
use crate::views::pass::of_new_model;
use crate::views::{fetch, put, warn};

/// Rows that get delegates in one pass at most: rows of next to no height
/// would hardly fill the view.
const MAX_LOADED_ROWS: usize = 1024;

/// Rows that say in one pass at most that they are hidden: no such row
/// brings the end of the sight nearer. Those after them are asked in the
/// next pass, which comes in the engine's next turn.
const MAX_HIDDEN_ROWS: usize = 1024;

impl fetch::Reads for TableState {
    fn of(e: &Engine, view: ObjectId) -> Option<Rc<Self>> {
        state_of(e, view)
    }

    fn read_on(&self) -> &fetch::End {
        &self.read_on
    }

    fn reads(&self) -> Option<Rc<dyn ItemModel>> {
        let list = self.cells.tree().and_then(|t| t.list());
        Some(list.unwrap_or_else(|| self.cells.clone()))
    }

    fn look_again(&self, e: &Engine, _: ObjectId) {
        bump(e, self);
    }
}

/// Has the layout effect lay the cells out, by what the model has now.
pub(crate) fn bump(e: &Engine, st: &TableState) {
    st.due.set(false);
    if let Some(n) = st.trigger.get() {
        crate::item::bump_node(e, n);
    }
}

/// The model changed: the cells are laid out when the scene is next
/// polished, once for all that changes until then, and the delegates of
/// rows that left stay as long (qml6).
pub(crate) fn later(e: &Engine, view: ObjectId, st: &TableState) {
    crate::views::when_polished(e, view, &st.due, |e, view| {
        let due = state_of(e, view).is_some_and(|st| st.due.get());
        if due {
            refresh(e, view);
        }
        due
    });
}

/// Whether the cells wait for the scene still: the model changed, and no
/// other was given since. A new size, spacing or place to scroll to waits
/// with it (qml6).
pub(crate) fn waits(st: &TableState) -> bool {
    st.due.get() && !st.new_model.get()
}

/// While the cells wait: which is current and which are selected is told
/// at once (qml6).
pub(crate) fn tell_selection(e: &Engine, view: ObjectId, st: &TableState) {
    let Some(d) = st.delegates() else {
        return;
    };
    let mut live = d.live(e);
    live.sort_unstable();
    for (i, obj) in live {
        decorate(e, view, st, i, obj, false);
    }
    put_current(e, view, st);
}

/// Lays the cells out now if a change of the model waits for that, for
/// what asks where a row is.
pub(crate) fn catch_up(e: &Engine, view: ObjectId, st: &TableState) {
    if st.due.get() {
        refresh(e, view);
    }
}

/// Has the next pass ask the hidden rows for their height again: what gives
/// it may say something else now.
pub(crate) fn ask_hidden_rows(st: &TableState) {
    st.said_hidden.borrow_mut().clear();
}

/// Lays the cells out once more in the engine's next turn, for the rows
/// and columns this pass did not ask.
fn ask_on(e: &Engine, view: ObjectId, st: &TableState) {
    if st.asks_on.replace(true) {
        return;
    }
    e.call_at(e.now(), move |e| {
        if let Some(st) = state_of(e, view).filter(|_| e.is_alive(view)) {
            st.asks_on.set(false);
            bump(e, &st);
        }
    });
}

/// Lays the cells out now, or in a batch when the batch ends.
pub(crate) fn refresh(e: &Engine, view: ObjectId) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    let before = st.passes.get();
    // A model given in the handler that asks is taken before the cells
    // are laid out: they are its cells, not the old model's.
    if let Some(n) = st.source.get() {
        e.graph().run_if_due(n);
    }
    // Taking it asks the layout effect for a pass; if it did not, this
    // asks. The effect lays the cells out and reads the delegates' sizes.
    if st.passes.get() == before {
        e.batch(|| bump(e, &st));
    }
    // Where the effect cannot run at once (behind the effect that is
    // running) the cells are laid out here. In a batch it runs when the
    // batch ends, before the caller that began it goes on: laying the
    // cells out here too would do it twice.
    if st.passes.get() == before && !e.graph().batching() {
        e.untrack(|| pass(e, view, &st));
    }
}

fn rd(e: &Engine, obj: ObjectId, p: PropIndex) -> f64 {
    e.read_number(obj, p)
}

/// How far the content of `view` is scrolled.
pub(super) fn content_at(e: &Engine, view: ObjectId) -> (f64, f64) {
    e.untrack(|| {
        let at = |p| rd(e, view, p);
        (
            at(Flickable::CONTENT_X.index),
            at(Flickable::CONTENT_Y.index),
        )
    })
}

/// Reads, tracked, what a layout depends on besides the delegates.
pub(crate) fn read_inputs(e: &Engine, view: ObjectId, st: &TableState) {
    for p in [
        Item::WIDTH.index,
        Item::HEIGHT.index,
        Flickable::CONTENT_X.index,
        Flickable::CONTENT_Y.index,
        TableView::ROW_SPACING.index,
        TableView::COLUMN_SPACING.index,
        TableView::ROW_HEIGHT_PROVIDER.index,
        TableView::COLUMN_WIDTH_PROVIDER.index,
        TableView::REUSE_ITEMS.index,
    ] {
        let _ = e.read(view, p);
    }
    // Which cell is current is told to the view, and with which are
    // selected, to the delegates.
    if let Some(sm) = e.read(view, TableView::SELECTION_MODEL.index).as_object() {
        let _ = e.read(sm, ItemSelectionModel::CURRENT_INDEX.index);
        let _ = e.read(sm, ItemSelectionModel::SELECTED_INDEXES.index);
    }
    if let Some(n) = st.trigger.get() {
        let _ = e.graph().get(n);
    }
    let _ = e.read(view, TableView::SYNC_DIRECTION.index);
    if let Some((sync, other)) = synced_to(e, view) {
        for p in [
            Flickable::CONTENT_X.index,
            Flickable::CONTENT_Y.index,
            TableView::ROW_SPACING.index,
            TableView::COLUMN_SPACING.index,
            // Its first pass may come after this view's: it has no lines
            // to tell of until then.
            Flickable::CONTENT_WIDTH.index,
            Flickable::CONTENT_HEIGHT.index,
        ] {
            let _ = e.read(sync, p);
        }
        if let Some(n) = other.laid.get() {
            let _ = e.graph().get(n);
        }
    }
}

/// `Qt.Horizontal` and `Qt.Vertical`, as `syncDirection` has them.
const ACROSS: i32 = 1;
const DOWN: i32 = 2;

/// The view `view` is synced to, and its state.
fn synced_to(e: &Engine, view: ObjectId) -> Option<(ObjectId, std::rc::Rc<TableState>)> {
    let sync = e.read(view, TableView::SYNC_VIEW.index).as_object()?;
    if sync == view || !e.is_alive(sync) {
        return None;
    }
    Some((sync, state_of(e, sync)?))
}

/// Warns of a view whose new `syncView` leads back to it, once for each
/// view. The views of a ring stay synced, whichever of them is scrolled
/// (observed on qml6).
pub(crate) fn tell_ring(e: &Engine, view: ObjectId, st: &TableState) {
    let sync = e.untrack(|| e.read(view, TableView::SYNC_VIEW.index).as_object());
    st.synced_with.set(sync);
    if st.told_ring.get() {
        return;
    }
    // By what each of them took: one that is still to take its own view
    // closes the ring itself.
    let mut met = Vec::new();
    let mut at = sync;
    while let Some(next) = at.filter(|v| !met.contains(v)) {
        if next == view {
            st.told_ring.set(true);
            super::warn_of(
                e,
                view,
                "TableView: recursive syncView connection detected!",
            );
            return;
        }
        met.push(next);
        at = state_of(e, next).and_then(|other| other.synced_with.get());
    }
}

/// What a view takes from the view it is synced to. A width it knows
/// nothing of is `NaN` ([`columns::widths_of`]).
struct Sync {
    across: Option<(Vec<f64>, f64, f64)>,
    down: Option<(Vec<f64>, f64, f64)>,
}

/// The other view's column widths, column spacing and content width
/// across, and row heights, row spacing and content height down, as it
/// last laid them out.
fn sync_of(e: &Engine, view: ObjectId) -> Option<Sync> {
    let (sync, other) = synced_to(e, view)?;
    let dir = rd(e, view, TableView::SYNC_DIRECTION.index) as i32;
    let n = |p: PropIndex| rd(e, sync, p);
    let across = (dir & ACROSS != 0).then(|| {
        (
            columns::widths_of(e, sync, &other),
            n(TableView::COLUMN_SPACING.index).max(0.0),
            n(Flickable::CONTENT_WIDTH.index),
        )
    });
    let down = (dir & DOWN != 0).then(|| {
        let gap = n(TableView::ROW_SPACING.index).max(0.0);
        let content = n(Flickable::CONTENT_HEIGHT.index);
        let ys = other.row_y.borrow();
        let own = other.heights.borrow();
        let measured = columns::is_measured(&other);
        let heights = ys
            .iter()
            .enumerate()
            .map(|(r, y)| {
                // One that is hidden there takes no spacing, and is hidden
                // here. Of one never measured, the place of the next tells
                // how tall it counts: nothing where that view never had a
                // cell, as it has no delegate or no room.
                match own.get(r) {
                    Some(tall) if !tall.is_nan() => *tall,
                    _ if !measured => f64::NAN,
                    _ => {
                        let tall = ys.get(r + 1).map_or(content, |next| next - gap) - y;
                        if tall > 0.0 { tall } else { f64::NAN }
                    }
                }
            })
            .collect();
        (heights, gap, content)
    });
    Some(Sync { across, down })
}

/// Shares the content position with the view `view` is synced to, in
/// the synced directions: whichever of the two moved since they last
/// shared it moves the other, and the spacing is the other's.
pub(crate) fn follow(e: &Engine, view: ObjectId, st: &TableState) {
    let Some((sync, _)) = synced_to(e, view) else {
        st.synced_at.set((f64::NAN, f64::NAN));
        return;
    };
    let dir = rd(e, view, TableView::SYNC_DIRECTION.index) as i32;
    let mut at = st.synced_at.get();
    for (bit, content, spacing, last) in [
        (
            ACROSS,
            Flickable::CONTENT_X.index,
            TableView::COLUMN_SPACING.index,
            &mut at.0,
        ),
        (
            DOWN,
            Flickable::CONTENT_Y.index,
            TableView::ROW_SPACING.index,
            &mut at.1,
        ),
    ] {
        if dir & bit == 0 {
            *last = f64::NAN;
            continue;
        }
        let gap = rd(e, sync, spacing);
        if rd(e, view, spacing) != gap {
            warn(
                e,
                "spacing",
                write_computed(e, view, spacing, Value::Real(gap)),
            );
        }
        let (mine, theirs) = (rd(e, view, content), rd(e, sync, content));
        if mine != theirs {
            // Followed until this one moves on its own.
            let (to, moved) = if theirs != *last || last.is_nan() {
                (view, theirs)
            } else {
                (sync, mine)
            };
            put(e, to, content, Value::Real(moved));
            *last = moved;
        } else {
            *last = mine;
        }
    }
    st.synced_at.set(at);
}

/// Reads, tracked, the implicit sizes the last pass laid the cells out
/// by: a cell that grows moves the cells after it.
pub(crate) fn read_sizes(e: &Engine, st: &TableState) {
    let Some(d) = st.delegates() else {
        return;
    };
    let read = |o: ObjectId| {
        if e.is_alive(o) && is_item(e, o) && !st.hidden.borrow().contains(&o) {
            let _ = e.read(o, Item::IMPLICIT_WIDTH.index);
            let _ = e.read(o, Item::IMPLICIT_HEIGHT.index);
        }
    };
    d.live(e).into_iter().for_each(|(_, o)| read(o));
    // And of the rows another view shows.
    let elsewhere: Vec<ObjectId> = st.elsewhere.borrow().iter().copied().collect();
    elsewhere.into_iter().for_each(read);
}

/// What a size provider gives for `i`; `None` for no provider, or for a
/// size it leaves to the delegates (a negative one, or none).
pub(super) fn provided(e: &Engine, view: ObjectId, provider: &Value, i: usize) -> Option<f64> {
    if provider.is_nullish() {
        return None;
    }
    let v = e.call_value(view, provider, &[Value::Int(i as i32)])?;
    let n = v.as_number()?;
    (n.is_finite() && n >= 0.0).then_some(n)
}

/// How wide and tall qml6 takes a cell whose delegate has no implicit
/// size, or could not be made, to be, and a view that laid out no cell.
pub(super) const UNSIZED: f64 = 50.0;

/// A delegate's implicit width or height, as a column or row takes it. One
/// that is no item has none.
pub(crate) fn implicit(e: &Engine, o: ObjectId, p: PropIndex) -> f64 {
    let x = if is_item(e, o) { rd(e, o, p) } else { 0.0 };
    if x > 0.0 { x } else { UNSIZED }
}

/// The cells' places: where each row starts and each column, and how
/// tall and wide.
pub(crate) fn pass(e: &Engine, view: ObjectId, st: &TableState) {
    let Some(d) = st.delegates() else {
        return;
    };
    st.passes.set(st.passes.get() + 1);
    st.due.set(false);
    st.elsewhere.borrow_mut().clear();
    let rows = st.cells.line_count();
    let cols = st.cells.columns();
    let n = |p: PropIndex| rd(e, view, p);
    let (w, h) = (n(Item::WIDTH.index), n(Item::HEIGHT.index));
    let (cx, cy) = (n(Flickable::CONTENT_X.index), n(Flickable::CONTENT_Y.index));
    let sync = sync_of(e, view);
    let across = sync.as_ref().and_then(|s| s.across.as_ref());
    let down = sync.as_ref().and_then(|s| s.down.as_ref());
    let (row_gap, col_gap) = (
        down.map_or_else(|| n(TableView::ROW_SPACING.index).max(0.0), |d| d.1),
        across.map_or_else(|| n(TableView::COLUMN_SPACING.index).max(0.0), |a| a.1),
    );
    let synced_height = |row: usize| {
        let theirs = down.and_then(|d| d.0.get(row).copied());
        theirs.filter(|h| !h.is_nan())
    };
    let sized_by = super::resize::owner(e, view, super::resize::ROWS);
    let row_provider = e.read(sized_by, TableView::ROW_HEIGHT_PROVIDER.index);
    let reuse = e.read(view, TableView::REUSE_ITEMS.index).to_boolean();

    if !reuse {
        d.all.trim_pool(e, 0);
    }
    let leaving = st.leaving.take();
    let begins = leaving.is_empty() && !d.all.has_any();
    // Nothing makes delegates: there are rows and columns and no cells.
    let no_delegate = rows > 0 && d.all.count() == 0;

    // The delegates whose row left go first, to show the rows that came.
    for o in leaving {
        let left = |d: &CellDelegates| d.all.is_left(o);
        if !left(&d) {
            continue;
        }
        if st.editing.get().is_some_and(|ed| ed.delegate == o) {
            super::edit::close(e, view, st, false);
        }
        if left(&d) {
            release(e, st, &d, o, reuse);
        }
    }

    let mut heights = std::mem::take(&mut *st.heights.borrow_mut());
    if st.heights_old.take() {
        heights.clear();
    }
    heights.resize(rows, f64::NAN);
    for (row, h) in heights.iter_mut().enumerate() {
        if let Some(synced) = synced_height(row) {
            *h = synced;
        }
    }
    let mut average = typical_height(&heights);

    let sight = (cx, cx + w.max(0.0));
    let theirs = across.map(|a| &a.0[..]);
    if st.widths_old.take() {
        st.widths.borrow_mut().clear();
        columns::forget(st);
    }
    let mut columns = Columns::new(e, view, st, &d, theirs, col_gap, sight);
    let bottom = cy + h.max(0.0);
    // A view that had cells and has no height any more keeps its first row
    // in sight (qml6), and the columns do the same for its width.
    let keeps_one = h <= 0.0 && columns.is_measured();

    // Rows the last pass placed wholly out of sight go before any row is
    // loaded, so a row that scrolls in takes the delegate of the one that
    // scrolled out (qml6) rather than a new one. A row whose height
    // changed and is in sight after all takes one back from the pool.
    if reuse && cols > 0 {
        let last_y = st.row_y.borrow();
        let gone: Vec<ObjectId> = d
            .held()
            .into_iter()
            .filter(|&(i, o)| {
                let row = i / cols;
                let (Some(&top), Some(&tall)) = (last_y.get(row), heights.get(row)) else {
                    return false;
                };
                // One 0 high that has delegates keeps them.
                tall > 0.0
                    && (top + tall <= cy || (top >= bottom && !keeps_one))
                    && !st.editing.get().is_some_and(|ed| ed.delegate == o)
            })
            .map(|(_, o)| o)
            .collect();
        drop(last_y);
        for o in gone {
            release(e, st, &d, o, reuse);
        }
    }

    // The height a row is given, and not measured on its delegates: here or
    // by the view this one is synced to down, also where that shows no row.
    let gives = state_of(e, sized_by);
    let fixed = |row: usize| {
        synced_height(row)
            .or_else(|| provided(e, sized_by, &row_provider, row))
            .or_else(|| super::resize::own(gives.as_ref()?, super::resize::ROWS, row))
    };

    // Rows in sight, top down, each with its cells in sight; which
    // columns those are is found on the first of them.
    let mut found: Option<Found> = None;
    let mut wanted: HashSet<usize> = HashSet::new();
    let mut loaded_rows: Vec<usize> = Vec::new();
    // How many rows delegates were asked for, and the last row that was
    // reached, a hidden one too.
    let mut asked = 0;
    let mut last = None;
    // How many rows said that they are hidden, and the first one that was
    // not asked any more: where it and those after it go is not known yet.
    let mut told = 0;
    let mut unasked: Option<usize> = None;
    let mut row_y = Vec::with_capacity(rows);
    let mut y = 0.0;
    for row in 0..rows {
        row_y.push(y);
        let mut tall = heights[row];
        let guess = if tall.is_nan() {
            average.unwrap_or(0.0)
        } else {
            tall
        };
        // A row that ends where the content in sight begins is not in
        // sight (qml6); one of no known height may be.
        let reaches = if guess > 0.0 { y + guess > cy } else { y >= cy };
        // Until a row that is not hidden is measured there is nothing to
        // guess the others by, and a view that starts further down
        // (`contentY: 400`) would have no row there. The first ones are
        // measured for that, as in qml6.
        let gauge = !reaches && average.is_none() && tall.is_nan();
        let is_kept = keeps_one && reaches && loaded_rows.is_empty();
        let in_sight = !no_delegate
            && (reaches || gauge)
            && (y <= bottom || is_kept)
            && asked < MAX_LOADED_ROWS;
        // Nor is one that begins where the sight ends, though it is asked
        // whether it is hidden (qml6).
        let is_below = y >= bottom && !is_kept;
        // A hidden row stays so while it is in sight, until its height is
        // asked for anew ([`ask_hidden_rows`]): a view may have thousands
        // of them where it is, and lays its cells out as it scrolls.
        let synced = synced_height(row);
        let may_hide = tall.is_nan() || tall == 0.0;
        let said = tall == 0.0 && st.said_hidden.borrow().contains(&row);
        if said && !in_sight {
            st.said_hidden.borrow_mut().remove(&row);
        }
        let asks = in_sight && may_hide && !said && synced.is_none();
        if asks && told >= MAX_HIDDEN_ROWS {
            unasked = unasked.or(Some(row));
        } else if in_sight {
            let before = tall;
            // A row not known to have a height is asked for one before it
            // has delegates, so that a hidden one gets none, and again when
            // it has them, as a provider may go by those (qml6).
            let mut hidden = said || (may_hide && fixed(row) == Some(0.0));
            let loads = !hidden && !is_below;
            if hidden {
                tall = 0.0;
            } else if is_below {
                tall = if tall == 0.0 { f64::NAN } else { tall };
            } else {
                asked += 1;
                let found = found.get_or_insert_with(|| columns.in_sight(Some(row)));
                let mut tallest: Option<f64> = None;
                for &c in &found.shown {
                    let i = row * cols + c;
                    wanted.insert(i);
                    let t = load(e, st, &d, i)
                        .map_or(UNSIZED, |o| implicit(e, o, Item::IMPLICIT_HEIGHT.index));
                    tallest = Some(tallest.map_or(t, |m: f64| m.max(t)));
                }
                // A row with no column in sight is not measured; one that
                // was hidden has no height known to go by.
                tall = match fixed(row).or(tallest) {
                    Some(t) => t,
                    None if tall == 0.0 => f64::NAN,
                    None => tall,
                };
                hidden = tall == 0.0;
            }
            if hidden && !said && synced.is_none() {
                told += 1;
                st.said_hidden.borrow_mut().insert(row);
            }
            heights[row] = tall;
            let above = gauge && (tall.is_nan() || y + tall <= cy);
            if hidden || above {
                if loads {
                    wanted.retain(|i| i / cols != row);
                }
            } else if loads {
                loaded_rows.push(row);
            }
            if !above && (hidden || loads) {
                last = Some(row);
            }
            // A row that was hidden before too changes no average.
            if !hidden || before > 0.0 {
                average = typical_height(&heights);
            }
        }
        y += match tall {
            0.0 => 0.0,
            tall if tall.is_nan() => average.unwrap_or(0.0) + row_gap,
            tall => tall + row_gap,
        };
    }
    let content_h = match down {
        Some(d) => d.2,
        None if no_delegate => 0.0,
        None => (y - row_gap).max(0.0),
    };

    // Where every row is hidden the first one stays, 0 high, in a view
    // that had cells and in one synced to another (qml6).
    let had_cells = columns.is_measured() || average.is_some();
    let all_hidden =
        rows > 0 && !no_delegate && unasked.is_none() && heights.iter().all(|h| *h == 0.0);
    if all_hidden && loaded_rows.is_empty() && (had_cells || down.is_some()) {
        let found = found.get_or_insert_with(|| columns.in_sight(Some(0)));
        for &c in &found.shown {
            wanted.insert(c);
            load(e, st, &d, c);
        }
        loaded_rows.push(0);
    }
    // Without a row to show the columns are still as wide as the provider
    // says, for a header synced to this view.
    let found = found.unwrap_or_else(|| match no_delegate {
        true => Found::default(),
        false => Found {
            shown: Vec::new(),
            ..columns.in_sight(None)
        },
    });
    let shown = found.shown;

    // Cells that left: their delegates go, but for the edited cell's,
    // which is kept out of the way, and those of rows and columns that may
    // not have left, which stay as they are until the next pass knows.
    let may_stay = |i: usize| {
        let (row, column) = (i / cols.max(1), i % cols.max(1));
        unasked.is_some_and(|r| row >= r) || found.unasked.is_some_and(|c| column >= c)
    };
    for (i, o) in d.held() {
        if wanted.contains(&i) || may_stay(i) {
            continue;
        }
        if st.editing.get().is_some_and(|ed| ed.delegate == o) {
            let wide = rd(e, o, Item::WIDTH.index);
            warn(
                e,
                "away",
                write_placed(e, o, Item::X.index, Value::Real(-(AWAY + wide))),
            );
        } else {
            release(e, st, &d, o, reuse);
        }
    }
    let edited_in_sight = st
        .editing
        .get()
        .and_then(|ed| d.index_of(e, ed.delegate))
        .is_some_and(|i| wanted.contains(&i));
    super::edit::set_away(st, st.editing.get().is_some() && !edited_in_sight);

    for &c in &shown {
        let widest = loaded_rows
            .iter()
            .filter_map(|row| d.sized_at(e, row * cols + c))
            .map(|o| implicit(e, o, Item::IMPLICIT_WIDTH.index))
            .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        if let Some(widest) = widest {
            columns.has_delegates(c, widest);
        }
    }
    if begins && reuse && !all_hidden && unasked.is_none() && found.unasked.is_none() {
        // The rows up to the last one reached were asked already.
        let next_row = || {
            let after = loaded_rows.last()? + 1;
            (after..rows.min(after + MAX_HIDDEN_ROWS)).find(|&row| {
                let hidden = match last {
                    Some(last) if row <= last => heights[row] == 0.0,
                    _ => fixed(row) == Some(0.0),
                };
                !hidden
            })
        };
        make_ahead(e, st, &d, &columns, (&loaded_rows, &shown), next_row);
    }
    // A view with cells of which none was ever in sight (it has no room, or
    // all its rows or columns are hidden) is as large as qml6 says one is
    // then, whatever its providers say: what lets a view sized by its
    // content, a vertical header, find room for its first cells.
    let unlaid = rows > 0 && !no_delegate && shown.is_empty() && !columns.is_measured();
    let asks_on = unasked.is_some() || found.unasked.is_some() || columns.is_changed();
    let (column_x, columns_end) = columns.place();
    let content_w = match across {
        Some(a) => a.2,
        None if no_delegate => 0.0,
        None if unlaid => UNSIZED,
        None => columns_end,
    };
    let content_h = if unlaid && down.is_none() {
        UNSIZED
    } else {
        content_h
    };
    // How much room the rows and columns not asked yet take is not known: a
    // view scrolled to them is not brought back meanwhile.
    let content_h = if unasked.is_some() {
        content_h
            .max(n(Flickable::CONTENT_HEIGHT.index))
            .max(cy + h.max(0.0))
    } else {
        content_h
    };
    let content_w = if found.unasked.is_some() {
        content_w
            .max(n(Flickable::CONTENT_WIDTH.index))
            .max(sight.1)
    } else {
        content_w
    };

    for &row in &loaded_rows {
        for &c in &shown {
            let (x, wide) = column_x[c];
            let i = row * cols + c;
            // One that is no item has no place.
            let Some(o) = d.object_at(e, i).filter(|o| is_item(e, *o)) else {
                continue;
            };
            for (p, v) in [
                (Item::X.index, x),
                (Item::Y.index, row_y[row]),
                (Item::WIDTH.index, wide),
                (Item::HEIGHT.index, heights[row]),
            ] {
                warn(e, "place", write_placed(e, o, p, Value::Real(v)));
            }
            decorate(e, view, st, i, o, false);
        }
    }

    *st.heights.borrow_mut() = heights;
    // The views synced to this one lay out again when its lines moved, its
    // provider is to be asked again or its layout was forced: they tell of
    // that too.
    let moved = *st.row_y.borrow() != row_y || *st.column_x.borrow() != column_x;
    let tells_synced = st.asks_anew.take() || st.told.is_forced() || moved;
    *st.row_y.borrow_mut() = row_y;

    put(
        e,
        view,
        Flickable::CONTENT_WIDTH.index,
        Value::Real(content_w),
    );
    put(
        e,
        view,
        Flickable::CONTENT_HEIGHT.index,
        Value::Real(content_h),
    );
    of_new_model(e, view, TableView::MODEL.index, &st.new_model, || {
        put(e, view, TableView::ROWS.index, Value::Int(rows as i32));
        put(e, view, TableView::COLUMNS.index, Value::Int(cols as i32));
    });
    let first = |v: Option<&usize>| v.map_or(-1, |r| *r as i32);
    let left = shown.first();
    let right = shown.last();
    // The rows loaded are the rows in sight, when a column is.
    let (top, bottom) = if shown.is_empty() {
        (-1, -1)
    } else {
        (first(loaded_rows.first()), first(loaded_rows.last()))
    };
    let at_end = rows == 0 || (last == Some(rows - 1) && unasked.is_none());
    fetch::laid_out(e, view, st, at_end);
    if asks_on {
        ask_on(e, view, st);
    }
    put(e, view, TableView::TOP_ROW.index, Value::Int(top));
    put(e, view, TableView::BOTTOM_ROW.index, Value::Int(bottom));
    put(
        e,
        view,
        TableView::LEFT_COLUMN.index,
        Value::Int(first(left)),
    );
    put(
        e,
        view,
        TableView::RIGHT_COLUMN.index,
        Value::Int(first(right)),
    );
    *st.column_x.borrow_mut() = column_x;
    if tells_synced && let Some(n) = st.laid.get() {
        crate::item::bump_node(e, n);
    }

    put_current(e, view, st);

    let now = Laid {
        at: (cx, cy),
        view: (w, h),
        content: (content_w, content_h),
        gaps: (col_gap, row_gap),
        cells: (rows, cols),
        shown: [top, bottom, first(left), first(right)],
        sync_forces: synced_to(e, view).map_or(0, |(_, other)| other.told.forces()),
    };
    told::laid(e, view, &st.told, now, moved);
}

/// Says which row and column the current cell is in.
fn put_current(e: &Engine, view: ObjectId, st: &TableState) {
    let (row, column) = current_cell(e, view, st).map_or((-1, -1), |(r, c)| (r as i32, c as i32));
    put(e, view, TableView::CURRENT_ROW.index, Value::Int(row));
    put(e, view, TableView::CURRENT_COLUMN.index, Value::Int(column));
}

/// Makes the cells of the column after those in sight, then of the row
/// after those, and pools them, as qml6 does for a view that begins:
/// `in_sight` are the rows and the columns that have cells. Where the
/// pool cannot keep them they are made when they come in sight.
fn make_ahead(
    e: &Engine,
    st: &TableState,
    d: &CellDelegates,
    columns: &Columns,
    in_sight: (&[usize], &[usize]),
    next_row: impl FnOnce() -> Option<usize>,
) {
    let (rows, shown) = in_sight;
    let (Some(row), Some(&left), Some(&right)) = (rows.first(), shown.first(), shown.last()) else {
        return;
    };
    let cols = st.cells.columns();
    let first = d.object_at(e, row * cols + left);
    if !first.is_some_and(|o| d.all.is_reusable(e, o)) {
        return;
    }
    let next_column = columns.next_after(right);
    let beside = next_column
        .into_iter()
        .flat_map(|c| rows.iter().map(move |row| row * cols + c));
    let mut cells: Vec<usize> = beside.collect();
    if let Some(row) = next_row() {
        let below = shown.iter().copied().chain(next_column);
        cells.extend(below.map(|c| row * cols + c));
    }
    let made: Vec<ObjectId> = cells
        .into_iter()
        .filter_map(|i| load(e, st, d, i))
        .collect();
    for o in made {
        release(e, st, d, o, true);
    }
}

/// The delegate of cell `i`, made or taken from the pool; what another
/// view shows the cell's row with, to measure it by, when one does.
pub(super) fn load(e: &Engine, st: &TableState, d: &CellDelegates, i: usize) -> Option<ObjectId> {
    let Some((o, made)) = d.request(e, i) else {
        let o = d.sized_at(e, i)?;
        st.elsewhere.borrow_mut().insert(o);
        return Some(o);
    };
    if made == Made::Reused {
        revive(e, st, o);
    }
    Some(o)
}

/// The average height of the rows that were measured and are not hidden;
/// `None` while there is no such row.
fn typical_height(heights: &[f64]) -> Option<f64> {
    let known: Vec<f64> = heights.iter().copied().filter(|x| *x > 0.0).collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

/// The place of the model index of cell `index` of the view, as the
/// engine compares places.
fn place_of_cell(st: &TableState, index: usize) -> Option<Vec<(i32, i32)>> {
    let cols = st.cells.columns();
    let line = st.cells.line(index / cols.max(1))?;
    let mut place: Vec<(i32, i32)> = line.path.iter().map(|r| (*r as i32, 0)).collect();
    place.last_mut()?.1 = st.cells.logical_column(index % cols.max(1)) as i32;
    Some(place)
}

/// The view's cell the selection model has as current.
pub(crate) fn current_cell(e: &Engine, view: ObjectId, st: &TableState) -> Option<(usize, usize)> {
    let sm = e.read(view, TableView::SELECTION_MODEL.index).as_object()?;
    let index = e.read(sm, ItemSelectionModel::CURRENT_INDEX.index);
    super::cell_of_index(e, st, &index)
}

/// Whether the cell's model index is among `indexes`.
fn among(e: &Engine, st: &TableState, place: &[(i32, i32)], indexes: &Value) -> bool {
    let Value::List(list) = e.plain(indexes) else {
        return false;
    };
    list.iter()
        .any(|i| e.model_index_place(i, st.model.get()).as_deref() == Some(place))
}

/// Tells the delegate of a cell whether it is current, selected and
/// edited, and a tree's delegate where its row is in the tree. A table's
/// delegate is told only what it declares `required`, as on qml6.
/// `first`: the delegate was just made, and its bindings did not run
/// yet; a required property is given here or not at all.
pub(crate) fn decorate(
    e: &Engine,
    view: ObjectId,
    st: &TableState,
    index: usize,
    obj: ObjectId,
    first: bool,
) {
    if !e.is_alive(obj) {
        return;
    }
    let tree = st.tree.get();
    let cols = st.cells.columns().max(1);
    let Some(line) = st.cells.line(index / cols) else {
        return;
    };
    let place = place_of_cell(st, index).unwrap_or_default();
    let sm = e.read(view, TableView::SELECTION_MODEL.index).as_object();
    let (current, selected) = match sm {
        Some(sm) => {
            let cur = e.read(sm, ItemSelectionModel::CURRENT_INDEX.index);
            let cur = e.model_index_place(&cur, st.model.get()).as_deref() == Some(&place[..]);
            let sel = e.read(sm, ItemSelectionModel::SELECTED_INDEXES.index);
            (cur, among(e, st, &place, &sel))
        }
        None => (false, false),
    };
    // By its delegate: once the edited row has left, another is at its cell
    // before the frame closes the editor.
    let editing = st.editing.get().is_some_and(|ed| ed.delegate == obj);
    let in_tree = [
        ("treeView", Value::Object(view)),
        ("isTreeNode", Value::Bool(index.is_multiple_of(cols))),
        ("expanded", Value::Bool(st.cells.is_expanded(&line.path))),
        ("hasChildren", Value::Bool(line.has_children)),
        ("depth", Value::Int(line.depth as i32)),
    ];
    let in_any = [
        ("current", Value::Bool(current)),
        ("selected", Value::Bool(selected)),
        ("editing", Value::Bool(editing)),
    ];
    // A `TableViewDelegate`'s and a header's: given only where required.
    let views = [
        ("tableView", Value::Object(view)),
        ("headerView", Value::Object(view)),
    ];
    // What the rows of other models have as roles, the view gives those
    // that bring their delegate: `required property int row`.
    let row = line.path.last().map_or(-1, |r| *r as i32);
    let in_table = [("row", Value::Int(row)), ("column", Value::Int(0))];
    let lacks = |name: &str| !st.brought_roles.borrow().iter().any(|r| &**r == name);
    let in_table = if st.brought.get() { &in_table[..] } else { &[] };
    let tree_part = if tree { &in_tree[..] } else { &[] };
    let always = tree_part.iter().chain(&in_any).map(|g| (g, tree));
    let where_required = in_table
        .iter()
        .filter(|(name, _)| lacks(name))
        .chain(&views);
    for ((name, v), always) in always.chain(where_required.map(|g| (g, false))) {
        tell(e, obj, name, v.clone(), always, first);
    }
}

/// Tells the delegates of a tree whether their row is expanded.
pub(crate) fn tell_expanded(e: &Engine, st: &TableState) {
    let Some(d) = st.delegates() else {
        return;
    };
    let cols = st.cells.columns().max(1);
    let mut live = d.live(e);
    live.sort_unstable();
    for (i, obj) in live {
        if e.is_alive(obj)
            && let Some(line) = st.cells.line(i / cols)
        {
            let on = Value::Bool(st.cells.is_expanded(&line.path));
            tell(e, obj, "expanded", on, true, false);
        }
    }
}

/// Gives the delegate `obj` the property `name` if it has it and, unless
/// told `always`, declares it `required`.
fn tell(e: &Engine, obj: ObjectId, name: &str, v: Value, always: bool, first: bool) {
    let Ok(p) = e.property_index(obj, name) else {
        return;
    };
    let required = || {
        e.meta_of(obj).is_some_and(|meta| {
            meta.properties
                .get(p.0 as usize)
                .is_some_and(|d| d.flags.contains(PropertyFlags::REQUIRED))
        })
    };
    if !always && !required() {
        return;
    }
    let r = if first {
        e.write_internal(obj, p, v, WriteKind::Imperative)
    } else {
        write_computed(e, obj, p, v)
    };
    warn(e, name, r);
}

/// Tells a delegate whose row is gone that its editor is.
pub(crate) fn not_editing(e: &Engine, st: &TableState, obj: ObjectId) {
    tell(e, obj, "editing", Value::Bool(false), st.tree.get(), false);
}

/// A delegate was tapped: its cell is the current one.
pub(crate) fn tapped(e: &Engine, view: ObjectId, obj: ObjectId, double: bool) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    let Some(i) = st.delegates().and_then(|d| d.index_of(e, obj)) else {
        return;
    };
    let cols = st.cells.columns().max(1);
    super::nav::tapped_cell(e, view, &st, (i / cols, i % cols), double);
}

/// The cell at a point of the content, as last laid out.
pub(crate) fn cell_at(st: &TableState, x: f64, y: f64) -> Option<(usize, usize)> {
    let heights = st.heights.borrow();
    let row = st
        .row_y
        .borrow()
        .iter()
        .enumerate()
        .position(|(r, top)| y >= *top && y < top + heights.get(r).copied().unwrap_or(0.0))?;
    let column = st
        .column_x
        .borrow()
        .iter()
        .position(|(left, wide)| x >= *left && x < left + wide)?;
    Some((row, column))
}

/// Moves the content so row `row` is in sight.
pub(crate) fn show_row(e: &Engine, view: ObjectId, row: i32) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    catch_up(e, view, &st);
    let Some(top) = usize::try_from(row)
        .ok()
        .and_then(|r| st.row_y.borrow().get(r).copied())
    else {
        return;
    };
    show_y(e, view, top);
}

/// Moves the content to `y`, as far as there is content.
pub(crate) fn show_y(e: &Engine, view: ObjectId, y: f64) {
    let h = rd(e, view, Item::HEIGHT.index);
    let content = rd(e, view, Flickable::CONTENT_HEIGHT.index);
    let y = y.min((content - h).max(0.0)).max(0.0);
    put(e, view, Flickable::CONTENT_Y.index, Value::Real(y));
}

/// How far left of the content the delegate of an edited cell out of
/// sight is kept.
const AWAY: f64 = 10_000.0;

/// Destroys the delegate `obj`, which is not pooled.
pub(crate) fn let_go(e: &Engine, st: &TableState, obj: ObjectId) {
    if let Some(d) = st.delegates() {
        release(e, st, &d, obj, false);
    }
}

/// Gives a delegate back: to the pool with `reuse`, not shown there.
fn release(e: &Engine, st: &TableState, d: &CellDelegates, obj: ObjectId, reuse: bool) {
    if !d.release(e, obj, reuse) {
        return;
    }
    if let Some(att) = super::attached_of(e, obj) {
        warn(e, "pooled", e.emit_by_name(att, "pooled", &[]));
    }
    if e.is_alive(obj) && st.hidden.borrow_mut().insert(obj) {
        crate::views::cull::pool(e, obj, true);
    }
}

/// A delegate came out of the pool: it is shown again and told.
fn revive(e: &Engine, st: &TableState, obj: ObjectId) {
    if st.hidden.borrow_mut().remove(&obj) {
        crate::views::cull::pool(e, obj, false);
    }
    if let Some(att) = super::attached_of(e, obj) {
        warn(e, "reused", e.emit_by_name(att, "reused", &[]));
    }
}
