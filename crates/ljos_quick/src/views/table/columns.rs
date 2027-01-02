//! How wide each column of a table view is, and which are in sight.
//!
//! A column is as wide as the `columnWidthProvider` says, else as
//! `setColumnWidth` does, else as its widest delegate in sight. The
//! provider is a function of the program's, so what it said is kept: a
//! pass asks it only for the columns up to the end of the sight that it
//! has not asked yet, those before the sight too, as the columns after
//! them stand where they do because of them. Once a column's delegates are
//! there, and whenever they are of another width, it is asked again: it may
//! go by `implicitColumnWidth()`. It is asked for all of them anew
//! ([`ask_anew`]) after `forceLayout()`, `setColumnWidth()`,
//! `clearColumnWidths()` and when rows or columns come, go or move, as on
//! qml6, and when it is another function.
//!
//! The columns after the sight that were never in it count as wide as the
//! average of those known, so `contentWidth` of a wide table is a guess
//! that gets better as it moves. A column 0 wide is hidden: it is never in
//! sight, takes no spacing and does not count in the average.
//!
//! A view synced across has the other view's widths. Those of columns in
//! its sight and not in the other's are asked of the other's provider.

use std::rc::Rc;

use ljos_engine::{Engine, ObjectId, Value};

use super::delegates::CellDelegates;
use super::{TableState, TableView, layout, resize, state_of};
use crate::item::Item;

/// Columns out of sight, or hidden, that are asked for their width in one
/// pass at most. Those after them are asked in the next pass, which comes
/// in the engine's next turn.
pub(crate) const MAX_ASKED: usize = 1024;

/// What the provider said of a column.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Answer {
    /// `None` when it leaves the width to the others.
    size: Option<f64>,
    /// How wide the column's delegates were then; `NaN` for none.
    by: f64,
    /// To be asked again. Until it is, the column counts as wide as this.
    stale: bool,
}

/// Has the next pass ask the provider again for each column in sight or
/// before it, and the views synced to this one for those in theirs.
pub(crate) fn ask_anew(st: &TableState) {
    for a in st.answers.borrow_mut().iter_mut().flatten() {
        a.stale = true;
        st.asks_anew.set(true);
    }
}

/// Forgets what the provider said: it is another one, or the columns are.
pub(crate) fn forget(st: &TableState) {
    ask_anew(st);
    st.answers.borrow_mut().clear();
}

/// Column `c` is given another explicit width, which the provider may go
/// by for it and for the others.
pub(crate) fn given(st: &TableState, c: usize) {
    ask_anew(st);
    if let Some(a) = st.answers.borrow_mut().get_mut(c) {
        *a = None;
    }
}

fn answer(st: &TableState, c: usize) -> Option<Answer> {
    st.answers.borrow().get(c).copied().flatten()
}

/// Whether the view had a cell to measure since it has these columns. One
/// that had none has no sizes to guess the rest by, whatever its providers
/// say of the first ones.
pub(super) fn is_measured(st: &TableState) -> bool {
    st.widths.borrow().iter().any(|w| !w.is_nan())
}

/// The widths the view `other` laid its columns out with, for one synced
/// to it: `NaN` where it knows of none, which are all that nothing gave a
/// width while it had no cell. The view synced to it measures those by its
/// own (qml6).
pub(super) fn widths_of(e: &Engine, view: ObjectId, other: &TableState) -> Vec<f64> {
    let from = state_of(e, resize::owner(e, view, resize::COLUMNS));
    let measured = is_measured(other) || from.as_ref().is_some_and(|st| is_measured(st));
    let given = |c: usize| {
        let st = from.as_ref()?;
        let said = answer(st, c).and_then(|a| a.size);
        said.or_else(|| resize::own(st, resize::COLUMNS, c))
    };
    let known = |c: usize, w: f64| match given(c) {
        Some(given) => w > 0.0 || given == 0.0,
        None => w > 0.0 && measured,
    };
    let columns = other.column_x.borrow();
    let wide = columns.iter().enumerate();
    wide.map(|(c, &(_, w))| if known(c, w) { w } else { f64::NAN })
        .collect()
}

/// A view whose provider is asked.
struct Asked {
    view: ObjectId,
    st: Rc<TableState>,
    provider: Value,
}

impl Asked {
    fn of(e: &Engine, view: ObjectId) -> Option<Self> {
        Some(Self {
            view,
            st: state_of(e, view)?,
            provider: e.read(view, TableView::COLUMN_WIDTH_PROVIDER.index),
        })
    }
}

/// The columns of a view while a pass lays them out.
pub(super) struct Columns<'a> {
    e: &'a Engine,
    st: &'a TableState,
    d: &'a CellDelegates,
    mine: Option<Asked>,
    /// The widths of the view this one is synced to across, and the view
    /// at the end of such a chain, whose widths they are.
    synced: Option<(&'a [f64], Option<Asked>)>,
    /// How wide each column's delegates are; `NaN` for one never measured.
    measured: Vec<f64>,
    /// The sum of the widths known that are not 0, and how many they are.
    known: (f64, usize),
    gap: f64,
    /// Where the sight begins and ends.
    sight: (f64, f64),
    /// The provider said another width of a column in sight now that its
    /// delegates are there: others may be in sight than were found.
    changed: bool,
}

/// The columns a pass found in sight.
#[derive(Debug, Default)]
pub(super) struct Found {
    pub shown: Vec<usize>,
    /// The first column whose place is not known yet, as those before it
    /// were as many as a pass asks.
    pub unasked: Option<usize>,
}

impl<'a> Columns<'a> {
    pub(super) fn new(
        e: &'a Engine,
        view: ObjectId,
        st: &'a TableState,
        d: &'a CellDelegates,
        synced: Option<&'a [f64]>,
        gap: f64,
        sight: (f64, f64),
    ) -> Self {
        let cols = st.cells.columns();
        let mut measured = std::mem::take(&mut *st.widths.borrow_mut());
        measured.resize(cols, f64::NAN);
        let synced = synced.map(|widths| {
            let from = resize::owner(e, view, resize::COLUMNS);
            (widths, Asked::of(e, from).filter(|_| from != view))
        });
        let mut found = Self {
            e,
            st,
            d,
            mine: Asked::of(e, view),
            synced,
            measured,
            known: (0.0, 0),
            gap,
            sight,
            changed: false,
        };
        found.count();
        found
    }

    fn len(&self) -> usize {
        self.measured.len()
    }

    /// The width of column `c` in the view this one is synced to.
    fn theirs(&self, c: usize) -> Option<f64> {
        self.synced.as_ref()?.0.get(c).copied()
    }

    /// The view whose provider gives column `c` its width.
    fn asked(&self, c: usize) -> Option<&Asked> {
        match &self.synced {
            Some((widths, from)) if c < widths.len() => from.as_ref(),
            _ => self.mine.as_ref(),
        }
    }

    fn said(&self, c: usize) -> Option<Answer> {
        answer(&self.asked(c)?.st, c)
    }

    /// Whether the provider has yet to say how wide column `c` is.
    fn to_ask(&self, c: usize) -> bool {
        self.asked(c).is_some_and(|a| {
            !a.provider.is_nullish()
                && c < a.st.cells.columns()
                && answer(&a.st, c).is_none_or(|a| a.stale)
        })
    }

    /// Asks the provider for the width of column `c`, whose delegates are
    /// `by` wide.
    fn ask(&mut self, c: usize, by: f64) {
        let Some(asked) = self.asked(c) else {
            return;
        };
        let (view, st) = (asked.view, asked.st.clone());
        let counted = self.counted(c);
        let size = layout::provided(self.e, view, &asked.provider, c);
        let before = answer(&st, c).and_then(|a| a.size);
        {
            let mut answers = st.answers.borrow_mut();
            let cols = st.cells.columns();
            if answers.len() != cols {
                answers.resize(cols, None);
            }
            if let Some(a) = answers.get_mut(c) {
                *a = Some(Answer {
                    size,
                    by,
                    stale: false,
                });
            }
        }
        self.recount(c, counted);
        // The view whose columns these are did not need this one, and
        // counted it as wide as the others.
        if !std::ptr::eq(&*st, self.st) && size != before {
            layout::bump(self.e, &st);
        }
    }

    /// How wide column `c` is, when that is known.
    fn width(&self, c: usize) -> Option<f64> {
        let said = self.said(c).and_then(|a| a.size);
        let measured = || Some(self.measured[c]).filter(|w| !w.is_nan());
        said.or_else(|| self.given(c)).or_else(measured)
    }

    /// How wide the view this one is synced to, or `setColumnWidth`, says
    /// column `c` is.
    fn given(&self, c: usize) -> Option<f64> {
        match self.theirs(c) {
            Some(theirs) => Some(theirs).filter(|w| !w.is_nan()),
            None => resize::own(self.st, resize::COLUMNS, c),
        }
    }

    /// What column `c` adds to the average the others are guessed by: not
    /// a width the program or the user gave it, which says nothing of them.
    fn counted(&self, c: usize) -> Option<f64> {
        let said = self.said(c).and_then(|a| a.size);
        said.or(Some(self.measured[c])).filter(|w| *w > 0.0)
    }

    fn count(&mut self) {
        let widths = (0..self.len()).filter_map(|c| self.counted(c));
        self.known = widths.fold((0.0, 0), |(sum, n), w| (sum + w, n + 1));
    }

    /// Column `c` counted `before`; what it counts now may differ.
    fn recount(&mut self, c: usize, before: Option<f64>) {
        let now = self.counted(c);
        if now == before {
            return;
        }
        let (mut sum, mut n) = self.known;
        if let Some(w) = before {
            (sum, n) = (sum - w, n - 1);
        }
        if let Some(w) = now {
            (sum, n) = (sum + w, n + 1);
        }
        self.known = (sum, n);
    }

    fn average(&self) -> Option<f64> {
        let (sum, n) = self.known;
        (n > 0).then(|| sum / n as f64)
    }

    fn measure(&mut self, c: usize, wide: f64) {
        let before = self.counted(c);
        self.measured[c] = wide;
        self.recount(c, before);
    }

    /// Whether any column's delegates were ever measured.
    pub(super) fn is_measured(&self) -> bool {
        self.measured.iter().any(|w| !w.is_nan())
    }

    /// The columns in sight. One whose width no one gave is measured on
    /// the delegate of its cell in `row` when it may be in sight, and taken
    /// as wide as the average of the others when it is before them; without
    /// a row the provider is asked and nothing is measured.
    pub(super) fn in_sight(&mut self, row: Option<usize>) -> Found {
        let cols = self.len();
        let mut found = Found::default();
        let mut told = 0;
        let mut x = 0.0;
        // A view that had cells and has no width any more keeps the first
        // column in sight (qml6).
        let keeps_one = self.sight.1 <= self.sight.0 && self.is_measured();
        for c in 0..cols {
            if x >= self.sight.1 && !(keeps_one && found.shown.is_empty()) {
                break;
            }
            let asks = self.to_ask(c);
            if asks {
                if told >= MAX_ASKED {
                    found.unasked = Some(c);
                    return found;
                }
                self.ask(c, self.measured[c]);
            }
            let wide = match (self.width(c), self.average(), row) {
                (Some(w), ..) => w,
                (None, Some(guess), _) if x + guess <= self.sight.0 => guess,
                (None, guess, None) => guess.unwrap_or(0.0),
                (None, _, Some(row)) => {
                    let cell = layout::load(self.e, self.st, self.d, row * cols + c);
                    let wide = cell.map_or(layout::UNSIZED, |o| {
                        layout::implicit(self.e, o, Item::IMPLICIT_WIDTH.index)
                    });
                    self.measure(c, wide);
                    wide
                }
            };
            if wide <= 0.0 {
                told += usize::from(asks);
                continue;
            }
            if x + wide > self.sight.0 {
                found.shown.push(c);
            } else {
                told += usize::from(asks);
            }
            x += wide + self.gap;
        }
        // Where every column is hidden the first one stays, 0 wide, in a
        // view that had cells and in one synced to another (qml6).
        let keeps = self.synced.is_some() || self.is_measured();
        if keeps && cols > 0 && (0..cols).all(|c| self.width(c) == Some(0.0)) {
            found.shown.push(0);
        }
        found
    }

    /// The first column after `last` that is not hidden. What the provider
    /// says of it is not kept: `contentWidth` goes by the columns that were
    /// in sight (qml6).
    pub(super) fn next_after(&self, last: usize) -> Option<usize> {
        let end = self.len().min(last + 1 + MAX_ASKED);
        (last + 1..end).find(|&c| {
            let wide = match self.asked(c).filter(|_| self.to_ask(c)) {
                Some(a) => {
                    layout::provided(self.e, a.view, &a.provider, c).or_else(|| self.given(c))
                }
                None => self.width(c),
            };
            wide != Some(0.0)
        })
    }

    /// Column `c`, in sight, has delegates `widest` wide.
    pub(super) fn has_delegates(&mut self, c: usize, widest: f64) {
        self.measure(c, widest);
        let mine = self.asked(c).is_some_and(|a| std::ptr::eq(&*a.st, self.st));
        let by_others = |a: Answer| a.by.to_bits() != widest.to_bits();
        if mine && self.said(c).is_some_and(by_others) {
            let before = self.width(c);
            self.ask(c, widest);
            self.changed |= self.width(c) != before;
        }
    }

    /// Whether other columns may be in sight than were found.
    pub(super) fn is_changed(&self) -> bool {
        self.changed
    }

    /// Where each column starts and how wide it is, and where the last one
    /// ends. What the delegates measure is kept for the next pass.
    pub(super) fn place(mut self) -> (Vec<(f64, f64)>, f64) {
        // Added up anew: what a pass adds and takes away leaves the last
        // digits off.
        self.count();
        let average = self.average().unwrap_or(0.0);
        let mut places = Vec::with_capacity(self.len());
        let mut x = 0.0;
        for c in 0..self.len() {
            let wide = self.width(c).unwrap_or(average);
            places.push((x, wide));
            if wide > 0.0 {
                x += wide + self.gap;
            }
        }
        *self.st.widths.borrow_mut() = self.measured;
        (places, (x - self.gap).max(0.0))
    }
}
