//! What a view remembers between layout passes, and the arithmetic that
//! needs no engine.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{Made, NodeId, ObjectId, PropIndex, RowKey, ViewDelegates};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::flickable::AxisState;

/// One line of what a view laid out: a row of a list, or the cells of a
/// grid that share a place along the direction it scrolls in. Positions
/// are logical: they grow in the direction the rows run, whichever way
/// that is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slot {
    pub line: usize,
    /// Where the row starts, after the section heading before it.
    pub pos: f64,
    pub size: f64,
    /// How long the section heading before the row is; 0 without one.
    pub lead: f64,
    /// False while the size is a guess: the delegate is still being made
    /// or has not been measured yet.
    pub measured: bool,
}

/// What the last pass laid out with, as long as a scroll that keeps the
/// same rows in its window would lay them out the same again: such a
/// scroll only changes what is drawn of them and where the view is along
/// them (`pass::scrolled`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Steady {
    pub g: Geo,
    pub rows: usize,
    /// The layout effect's trigger then: another value is a pass to come.
    pub trigger: i32,
    pub reuse: bool,
    /// What the pass gave `current::sync`.
    pub span: Option<(f64, f64)>,
}

impl Slot {
    pub fn top(&self) -> f64 {
        self.pos - self.lead
    }

    pub fn end(&self) -> f64 {
        self.pos + self.size
    }
}

/// The first line a grid laid out, followed through the changes of the
/// model until the next pass, which leaves it where it is.
///
/// Qt 6.12: rows that come or go before it move it on by the whole lines
/// they fill, counting those that came and those that went apart. The line
/// stays, and its cells are the next ones, where they fill less. Where its
/// first cell went, it is the line of the first cell left of those there
/// were; with none left it is the line of the same number.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FirstLine {
    per_line: usize,
    /// The row it started with when the last of this began.
    row: usize,
    /// The rows that were laid out, by the numbers they have now.
    there: (usize, usize),
    came: usize,
    went: usize,
    /// Another cell begins it now, or none that was there.
    other: bool,
}

impl FirstLine {
    pub fn new(per_line: usize, first: usize, last: usize) -> Self {
        let per_line = per_line.max(1);
        let row = first * per_line;
        Self {
            per_line,
            row,
            there: (row, (last + 1) * per_line),
            came: 0,
            went: 0,
            other: false,
        }
    }

    pub fn insert(&mut self, first: usize, count: usize) {
        let (from, to) = &mut self.there;
        if first < *from {
            *from += count;
            self.came += count;
        } else if first == *from {
            self.other = true;
        }
        if first < *to {
            *to += count;
        }
    }

    pub fn remove(&mut self, first: usize, count: usize) {
        let (from, to) = self.there;
        if from == to {
            return;
        }
        let end = first + count;
        let less = |row: usize| row - row.min(end).saturating_sub(first);
        self.there = (less(from), less(to));
        if end <= from {
            self.went += count;
        } else if first <= from {
            self.other = true;
            if self.there.0 < self.there.1 {
                self.row = first - first % self.per_line;
                (self.came, self.went) = (0, 0);
            }
        }
    }

    /// Whether the cell it started with still begins it.
    pub fn is_same(&self) -> bool {
        !self.other
    }

    /// The row it starts with now.
    pub fn row(&self) -> usize {
        let lines = |rows: usize| rows - rows % self.per_line;
        (self.row + lines(self.came)).saturating_sub(lines(self.went))
    }
}

/// How a view is laid out, read once a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geo {
    pub grid: bool,
    /// The direction it scrolls in: an index into the Flickable's two.
    pub main: usize,
    /// The rows run against the coordinate (bottom to top, right to left).
    pub reversed: bool,
    /// A grid whose cells run against the coordinate across the lines.
    pub cross_reversed: bool,
    pub spacing: f64,
    /// Cells in a line; 1 for a list.
    pub per_line: usize,
    pub cell_main: f64,
    pub cell_cross: f64,
    pub view_main: f64,
    pub view_cross: f64,
    /// How far outside what is shown delegates are kept.
    pub buffer: f64,
    pub margin_begin: f64,
    pub margin_end: f64,
    /// Whether rows are asked to run from right to left, and from bottom to
    /// top: a list is laid out anew for either, whichever way it runs.
    pub asked: [bool; 2],
}

impl Geo {
    /// Whether a view laid out by `was` has to put every row anew for this:
    /// how far outside what is shown rows are kept moves none.
    pub fn lays_anew(&self, was: &Geo) -> bool {
        let kept = Geo {
            buffer: was.buffer,
            margin_begin: was.margin_begin,
            margin_end: was.margin_end,
            ..*self
        };
        kept != *was
    }

    pub fn lines(&self, rows: usize) -> usize {
        rows.div_ceil(self.per_line.max(1))
    }

    pub fn line_of(&self, row: usize) -> usize {
        row / self.per_line.max(1)
    }

    /// The content coordinate of a logical span.
    pub fn in_content(&self, pos: f64, size: f64) -> f64 {
        if self.reversed { -(pos + size) } else { pos }
    }

    /// The logical start of a span given in content coordinates.
    pub fn in_logical(&self, at: f64, size: f64) -> f64 {
        if self.reversed { -(at + size) } else { at }
    }

    /// Where the view starts, logically, when the content is at `at`.
    pub fn viewport(&self, at: f64) -> f64 {
        self.in_logical(at, self.view_main)
    }

    /// The content position that puts the logical place `v0` at the
    /// start of the view.
    pub fn content_position(&self, v0: f64) -> f64 {
        self.in_content(v0, self.view_main)
    }

    /// Whether anything of the rows can be seen: a view without a length
    /// shows none, nor does a grid without the width its lines are made to
    /// fit.
    pub fn sized(&self) -> bool {
        self.view_main > 0.0 && (!self.grid || self.view_cross > 0.0)
    }

    /// Where a cell is across the lines, in content coordinates.
    pub fn cross_of(&self, column: usize) -> f64 {
        let column = if self.cross_reversed {
            self.per_line.saturating_sub(1).saturating_sub(column)
        } else {
            column
        };
        column as f64 * self.cell_cross
    }
}

/// `positionViewAtIndex` modes.
pub mod position_mode {
    pub const BEGINNING: i32 = 0;
    pub const CENTER: i32 = 1;
    pub const END: i32 = 2;
    pub const VISIBLE: i32 = 3;
    pub const CONTAIN: i32 = 4;
    pub const SNAP_POSITION: i32 = 5;
}

/// Where the view is to start so that the span `pos..pos + size` is where
/// `mode` wants it; `None` when the mode asks for nothing (the row is in
/// sight already). `v0` is where the view starts now.
pub(crate) fn position_target(mode: i32, pos: f64, size: f64, v0: f64, view: f64) -> Option<f64> {
    use position_mode as m;
    let end = pos + size;
    match mode {
        m::CENTER => Some(pos + size / 2.0 - view / 2.0),
        m::END => Some(end - view),
        m::VISIBLE => {
            if end <= v0 {
                Some(pos)
            } else if pos > v0 + view {
                // Qt 6.11: a row that starts right where the view ends is
                // in sight already; one that ends where it starts is not.
                Some(end - view)
            } else {
                None
            }
        }
        m::CONTAIN => {
            // A row longer than the view shows its start.
            if pos < v0 || size > view {
                Some(pos)
            } else if end > v0 + view {
                Some(end - view)
            } else {
                None
            }
        }
        _ => Some(pos),
    }
}

/// Where a view that follows its highlight has to start. The highlight is
/// on its way to the current row: the view goes with it, but never past
/// the row it is heading for.
///
/// `beyond` is what belongs in sight with the current row: before it its
/// section heading and, when it is the first one, a header and a margin;
/// after it, when it is the last, a footer and a margin.
///
/// A row longer than the view, as every row is in a view that has no
/// length yet, is shown from its start: the end of the view is no place to
/// put a row by when there is nothing between the two.
pub(crate) fn follow_target(
    highlight: (f64, f64),
    current: (f64, f64),
    beyond: (f64, f64),
    v0: f64,
    view: f64,
) -> f64 {
    let (before, after) = beyond;
    // Where the view would start for a span at `from`: at the least, and at
    // the most.
    let starts = |(from, size): (f64, f64)| {
        if size > view {
            // Qt 6.11: what is after a last row this long moves its start
            // out by as much.
            let at = if before > 0.0 {
                from - before
            } else {
                from + after
            };
            return (at, at);
        }
        let (first, last) = (from + size + after - view, from - before);
        // Not all of it fits: what is beyond the row is shown to its edge.
        if first <= last {
            (first, last)
        } else if before > 0.0 {
            (last, last)
        } else {
            (first, first)
        }
    };
    let (least, most) = starts(highlight);
    let (row_least, row_most) = starts(current);
    if most < v0 {
        if row_most > most {
            row_most.min(v0)
        } else {
            most
        }
    } else if least > v0 {
        if row_least < least {
            row_least.max(v0)
        } else {
            least
        }
    } else {
        v0
    }
}

/// Where `snapMode` brings a view at `v0` to rest: at the nearest of the
/// starts of its rows, `tops`, and of `ends`, the first and the last place
/// it can be at. Halfway between two rows it is the first of them. Without a
/// row there is no such place.
pub(crate) fn snap_target(
    tops: impl Iterator<Item = f64>,
    v0: f64,
    ends: (f64, f64),
) -> Option<f64> {
    let (first, last) = (ends.0.min(ends.1), ends.1);
    let nearer = |best: f64, to: f64| {
        if (to - v0).abs() < (best - v0).abs() {
            to
        } else {
            best
        }
    };
    let row = tops.map(|top| top.clamp(first, last)).reduce(nearer)?;
    // At an end the view shows the last row, or the header, whole.
    Some(nearer(nearer(row, first), last))
}

/// Where a view that snaps rests when a method asks it to go `to`: at the
/// last place it can be at when that is there or past it, or else at the
/// nearest of the starts of the rows, `begin` before each, and of the first
/// place, halfway between two at the first of them (Qt 6.11.2). `None`
/// where `slots`, some of `lines` lines, do not reach around `to`.
pub(crate) fn asked_snap<'a>(
    slots: impl Iterator<Item = &'a Slot>,
    lines: usize,
    begin: f64,
    to: f64,
    (first, last): (f64, f64),
) -> Option<f64> {
    if to >= last {
        return Some(last);
    }
    let (mut from, mut past) = (false, false);
    let mut best = first;
    for slot in slots {
        let top = slot.top() - begin;
        from |= top <= to || slot.line == 0;
        past |= top >= to || slot.line + 1 == lines;
        if (top - to).abs() < (best - to).abs() {
            best = top;
        }
    }
    (from && past).then(|| best.max(first))
}

/// The whole number rows are taken to be long where none was measured:
/// Qt estimates with a rounded average too (observed on qml6).
pub(crate) fn average(slots: &[Slot]) -> Option<f64> {
    let measured: Vec<f64> = slots
        .iter()
        .filter(|s| s.measured)
        .map(|s| s.size)
        .collect();
    if measured.is_empty() {
        return None;
    }
    Some((measured.iter().sum::<f64>() / measured.len() as f64).round())
}

/// An item a view made that is not a delegate, and the component it is
/// of (`None`: the view's own plain item).
pub(crate) type Extra = Option<(Option<ObjectId>, ObjectId)>;

/// What changed in the model since the last pass, for the transitions a
/// pass starts because of it: which rows the change is about, which the
/// rows pushed aside by it are not.
#[derive(Clone, Debug)]
pub(crate) struct PendingOp {
    pub kind: OpKind,
    /// The rows the change is about, by key: the ones that arrived or
    /// moved. Of a removal there are none left to key.
    pub target_keys: FxHashSet<RowKey>,
    /// Of a removal, the runs of rows gone (first, count), numbered as
    /// the model had its rows before the first of them went, in order and
    /// none next to another.
    pub gone_runs: Vec<(usize, usize)>,
    /// Of a removal, the delegates in view that left, by the row they had
    /// then.
    pub gone_items: Vec<(usize, ObjectId)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpKind {
    Add,
    Remove,
    Move,
}

/// The target rows of the change the transitions of one pass are run
/// for, in the form every one of them is told the same way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Targets {
    pub indexes: Vec<i32>,
    pub items: Vec<ObjectId>,
}

pub(crate) type SharedTargets = Rc<Targets>;

/// A delegate whose row left.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Departed {
    pub object: ObjectId,
    /// What its `remove` is told.
    pub index: i32,
    /// One out of view as it left goes without its `remove`.
    pub seen: bool,
}

/// A delegate that a transition of its view takes to its place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OnWay {
    /// The place the view has for it, on the axes the transition moves.
    pub to: [Option<f64>; 2],
    /// It is a row that arrives, by `add` or `populate`: the transition
    /// itself says where it ends.
    pub arriving: bool,
    /// The axes on which the view found it another place since, which it
    /// is put at when the transition is over.
    pub elsewhere: [bool; 2],
}

/// [`ViewState::key_moved`] while a key's step runs, before the row it
/// moves to is known: the step may reach the current item at once.
pub(crate) const KEY_STEPPING: i32 = i32::MIN;

pub(crate) struct ViewState {
    pub grid: Cell<bool>,
    pub delegates: RefCell<Option<ViewDelegates>>,
    /// Bumped to make the layout effect run again.
    pub trigger: Cell<Option<NodeId>>,
    /// The effect that takes a new model's rows: a layout asked for now
    /// runs it first when a model given in the same handler is still to
    /// come to it, and does not lay out the old rows.
    pub source: Cell<Option<NodeId>>,
    /// Bumped whenever the delegates are numbered anew (rows came, went
    /// or moved): what reads a row's place hears of it then, whatever
    /// lays the rows out next. Made on the first such read.
    pub order: Cell<Option<NodeId>>,
    pub in_pass: Cell<bool>,
    /// Something asked for a pass while one was running.
    pub dirty: Cell<bool>,
    pub read_on: super::fetch::End,
    /// How many times the rows were laid out.
    pub passes: Cell<u64>,
    /// The model changed since the last pass: the rows are laid out when
    /// the scene is next polished, once for every change until then.
    pub due: Cell<bool>,
    /// The pass now running is for a change of the rows that another one of
    /// the same turn follows: it leaves the view where it is, however short
    /// the content is meanwhile, and the pass after the last one says.
    pub between: Cell<bool>,
    /// A change waiting for that pass moved rows the last pass placed, so
    /// what it left in `slots` is not where those rows are now.
    pub slots_stale: Cell<bool>,
    /// The `count` last told, since the view was given the model's count
    /// without telling anyone: the pass that lays those rows out tells,
    /// unless there are as many again.
    pub count_told: Cell<Option<i32>>,
    /// Another model was given: the pass that lays its rows out tells
    /// `count` as part of the change of `model` ([`Fresh::remake`]).
    ///
    /// [`Fresh::remake`]: ljos_engine::Fresh::remake
    pub new_model: Cell<bool>,
    /// Where `currentIndex` goes when the rows are next laid out: rows
    /// came, went or moved, and qml6 tells its new number with the layout,
    /// not at the change.
    pub current_due: Cell<Option<i32>>,
    /// The row a key moved the current one to, or [`KEY_STEPPING`] while
    /// the key's step runs: that row's item, when it becomes current, is
    /// given focus by the keyboard ([`crate::focus::moving_by_key`]). A
    /// current row the key did not choose clears it.
    pub key_moved: Cell<Option<i32>>,
    /// The first row in sight after the last pass and where it starts:
    /// what stays put when rows come and go before it.
    pub anchor: Cell<(usize, f64)>,
    /// How long each row measured, by model key.
    pub sizes: RefCell<FxHashMap<RowKey, f64>>,
    /// Where each row was last laid out, until the model changes: a row
    /// the view comes back to is where it was.
    pub places: RefCell<FxHashMap<RowKey, f64>>,
    pub avg: Cell<f64>,
    /// The row a pass stopped at to wait for its length, and the polish
    /// count then (see `Fill::wait`).
    pub waited: Cell<Option<(RowKey, u64)>>,
    /// The delegates made or reused since the last polish, with the
    /// polish count then (see [`ViewState::settled`]).
    pub fresh: RefCell<FxHashMap<ObjectId, u64>>,
    pub heading: Cell<f64>,
    pub slots: RefCell<Vec<Slot>>,
    /// The delegates of the last pass with the logical span of each.
    pub placed: RefCell<Vec<(usize, ObjectId, f64, f64)>>,
    /// What the last pass laid out by.
    pub laid_by: Cell<Option<Geo>>,
    /// The sections it laid out: the property, the criteria, the delegate.
    pub laid_sections: RefCell<Option<(String, bool, Option<ObjectId>)>>,
    /// The rows of the model changed since: every row is put anew.
    pub rows_changed: Cell<bool>,
    /// What they did to the first line of a grid.
    pub first_line: Cell<Option<FirstLine>>,
    /// A pass has laid rows out that can be seen ([`Geo::sized`]).
    pub was_sized: Cell<bool>,
    /// Something else moved a row the view had put, and the view goes by
    /// where its rows are until it puts them all anew.
    pub loose: Cell<bool>,
    /// Where row 0 starts and the last row ends, measured or estimated.
    pub start: Cell<f64>,
    pub end: Cell<f64>,
    pub header: Cell<Extra>,
    pub footer: Cell<Extra>,
    pub highlight: Cell<Extra>,
    /// Section headings by the key of the row each is before.
    pub sections: RefCell<FxHashMap<RowKey, (String, ObjectId)>>,
    pub section_delegate: Cell<Option<ObjectId>>,
    pub section_props: Cell<Option<[PropIndex; 3]>>,
    pub current: Cell<Option<ObjectId>>,
    /// The `currentIndex` the view last wrote or saw: another value is
    /// somebody's assignment.
    pub seen_index: Cell<Option<i32>>,
    /// `currentIndex` was given as -1: rows that arrive select nothing.
    pub cleared: Cell<bool>,
    /// The current row is the view's own choice (the first row, when
    /// nothing was said): it is no row again when the rows are gone.
    pub auto_index: Cell<bool>,
    /// Where the current row is, logically: where the highlight goes.
    pub current_span: Cell<Option<(f64, f64)>>,
    /// The current row changed: the view goes where the highlight goes,
    /// until the highlight is there, the row's place is no guess and the
    /// view has a length to show it in.
    pub follow: Cell<bool>,
    /// The view follows for the last two of these only: the highlight is
    /// there, so whatever else moves the view has the last word.
    pub arrived: Cell<bool>,
    /// The highlight was made where the current row was guessed to be: it
    /// is put where the row is, and does not travel there from the guess.
    pub placing: Cell<bool>,
    pub left: Cell<Option<Left>>,
    /// The view has been put at its beginning.
    pub positioned: Cell<bool>,
    /// A method put the view at its end (`true`) or its beginning, at
    /// this position: it stays at that edge while the rows it made there
    /// take their length, unless something else moves it.
    pub at_edge: Cell<Option<(bool, f64)>>,
    /// Set by a pass whose rows a scroll can keep (see [`Steady`]).
    pub steady: Cell<Option<Steady>>,
    /// The items the layout effect read the lengths of when it last ran:
    /// a pass that leaves the same ones needs no run of it to watch them.
    pub sized: RefCell<Vec<ObjectId>>,
    /// What the view this one replaced at a reload knew about its current
    /// row, for the first pass to take instead of what the carried
    /// `currentIndex` would say.
    pub carried: Cell<Option<CarriedCurrent>>,
    /// Where the view this one replaced at a reload was along its rows.
    pub carried_anchor: Cell<Option<CarriedAnchor>>,
    pub last_main: Cell<Option<(usize, bool)>>,
    /// The bounds the content last had, and how much there is beside the
    /// rows: the header, the footer and the margins. A pass that changes them
    /// brings the content inside.
    pub bounds: Cell<(f64, f64, f64)>,
    /// Where the content starts and how long it is by the last pass that
    /// laid rows out at a place the view is not at: whoever moves the
    /// view there writes them with its place.
    pub laid: Cell<Option<(f64, f64)>>,
    /// The row a method is on its way to: the passes it runs make the
    /// delegate, shown or not, for the place of the row and its length.
    pub asked: Cell<Option<usize>>,
    /// Where a method sent the view before any row had a length.
    pub sent: Cell<Option<Sent>>,
    /// Rows that arrived since the last pass.
    pub added: RefCell<FxHashSet<RowKey>>,
    /// The first rows of a model are still to be shown.
    pub populate: Cell<bool>,
    /// Delegates of rows that left and are still shown.
    pub leaving: RefCell<Vec<ObjectId>>,
    /// Of those, the ones whose `remove` the next pass runs, each with the
    /// row it had as it left.
    pub removing: RefCell<Vec<Departed>>,
    /// The ones the pass took the removal of, with the index the change
    /// gives each and the change as it is told.
    pub removed: RefCell<Option<(SharedTargets, Vec<Departed>)>>,
    /// Pooled delegates, which are not shown ([`super::cull::pool`]).
    pub hidden: RefCell<FxHashSet<ObjectId>>,
    /// The change of rows the last word from the model was about, until
    /// the pass that follows it has run its transitions.
    pub pending: RefCell<Option<PendingOp>>,
    /// Where each row's delegate was put by the last pass, in content
    /// coordinates by the row's key: what a row pushed aside moves from.
    pub last_places: RefCell<FxHashMap<RowKey, (ObjectId, [f64; 2])>>,
    /// Whether the view has a transition that takes rows from their last
    /// places, without which they are not kept.
    pub moves_rows: Cell<bool>,
    /// The delegates a transition is taking to their place: a pass does
    /// not put them there before the transition does.
    pub vt_places: RefCell<FxHashMap<ObjectId, OnWay>>,
    /// The animations that move the highlight, and where each is going.
    pub movers: [Cell<Option<ObjectId>>; 2],
    pub mover_to: Cell<[Option<f64>; 2]>,
}

/// How a view was left by the last pass, or by what moved it since: what
/// a pass that finds it longer, shorter or elsewhere goes by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Left {
    /// The view's length along its rows.
    pub length: f64,
    pub position: f64,
    /// See [`Geo::sized`].
    pub sized: bool,
}

/// A view sent to a row while no row had a length: the row could be put
/// nowhere but at the beginning. Rows that take their length from what is
/// in them have one after the next polish, and the view goes there then,
/// unless something else moves it first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sent {
    pub row: usize,
    pub mode: i32,
    /// Where the view was, logically, and how long, when it was sent.
    pub from: f64,
    pub length: f64,
    /// Where it has been put for now.
    pub at: f64,
}

/// How a view stood towards its current row when a reload replaced it.
/// The reload carries `currentIndex` as a value; this is what that value
/// does not say. The view does not follow its highlight: the current row
/// did not change, and the view is where the old one was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarriedCurrent {
    pub(crate) auto_index: bool,
    pub(crate) cleared: bool,
}

/// What a view a reload replaced knew of its rows: its current row, and
/// which row started where along the way the rows ran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarriedView {
    pub(crate) current: CarriedCurrent,
    pub(crate) anchor: Option<CarriedAnchor>,
}

/// The anchor of a view a reload replaced, and the axis it is along: a
/// carried place is measured from rows the new view has not measured
/// yet, and the row that started there still does. With it, how long its
/// rows were: what the rows the new view has not made yet are taken to
/// be, so that the ones before the anchor take their room and the place
/// is inside the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarriedAnchor {
    pub(crate) main: usize,
    /// The first row in sight, or of the line in sight, and where it was.
    pub(crate) anchor: (usize, f64),
    pub(crate) avg: f64,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            grid: Cell::new(false),
            delegates: RefCell::new(None),
            trigger: Cell::new(None),
            source: Cell::new(None),
            order: Cell::new(None),
            in_pass: Cell::new(false),
            dirty: Cell::new(false),
            read_on: super::fetch::End::default(),
            passes: Cell::new(0),
            anchor: Cell::new((0, 0.0)),
            sizes: RefCell::default(),
            places: RefCell::default(),
            avg: Cell::new(0.0),
            waited: Cell::new(None),
            fresh: RefCell::default(),
            heading: Cell::new(0.0),
            slots: RefCell::default(),
            placed: RefCell::default(),
            laid_by: Cell::new(None),
            laid_sections: RefCell::default(),
            rows_changed: Cell::new(false),
            first_line: Cell::new(None),
            was_sized: Cell::new(false),
            loose: Cell::new(false),
            start: Cell::new(0.0),
            end: Cell::new(0.0),
            header: Cell::new(None),
            footer: Cell::new(None),
            highlight: Cell::new(None),
            sections: RefCell::default(),
            section_delegate: Cell::new(None),
            section_props: Cell::new(None),
            current: Cell::new(None),
            seen_index: Cell::new(None),
            cleared: Cell::new(false),
            auto_index: Cell::new(false),
            current_span: Cell::new(None),
            follow: Cell::new(false),
            arrived: Cell::new(false),
            placing: Cell::new(false),
            left: Cell::new(None),
            positioned: Cell::new(false),
            at_edge: Cell::new(None),
            steady: Cell::new(None),
            sized: RefCell::default(),
            carried: Cell::new(None),
            carried_anchor: Cell::new(None),
            last_main: Cell::new(None),
            bounds: Cell::new((0.0, 0.0, 0.0)),
            laid: Cell::new(None),
            asked: Cell::new(None),
            sent: Cell::new(None),
            added: RefCell::default(),
            populate: Cell::new(false),
            leaving: RefCell::default(),
            removing: RefCell::default(),
            removed: RefCell::default(),
            hidden: RefCell::default(),
            pending: RefCell::default(),
            due: Cell::new(false),
            between: Cell::new(false),
            slots_stale: Cell::new(false),
            count_told: Cell::new(None),
            new_model: Cell::new(false),
            current_due: Cell::new(None),
            key_moved: Cell::new(None),
            last_places: RefCell::default(),
            moves_rows: Cell::default(),
            vt_places: RefCell::default(),
            movers: [Cell::new(None), Cell::new(None)],
            mover_to: Cell::new([None; 2]),
        }
    }
}

impl std::fmt::Debug for ViewState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewState")
            .field("grid", &self.grid.get())
            .field("anchor", &self.anchor.get())
            .field("slots", &self.slots.borrow().len())
            .finish_non_exhaustive()
    }
}

impl ViewState {
    /// Whether delegate `o`, which a request gave as `made`, has had its
    /// length from what is in it since it was made or took another row:
    /// two polishes ran, as the first may have run before it joined the
    /// scene (see `Fill::wait_for`).
    pub fn settled(&self, o: ObjectId, made: Made) -> bool {
        let now = crate::scene::polishes();
        let mut fresh = self.fresh.borrow_mut();
        if made != Made::Existing {
            fresh.retain(|_, then| *then >= now);
            fresh.insert(o, now);
            return false;
        }
        fresh.get(&o).is_none_or(|then| *then < now)
    }

    /// Where row `row` was measured, if the last pass laid it out.
    pub fn slot_of(&self, g: &Geo, row: usize) -> Option<Slot> {
        let line = g.line_of(row);
        let slots = self.slots.borrow();
        slots.iter().find(|s| s.line == line && s.measured).copied()
    }

    /// Keeps the bounds the content has now.
    pub fn bound(&self, b: &AxisState) {
        let (.., beside) = self.bounds.get();
        self.bounds.set((b.min, b.max, beside));
    }

    /// Whether `item` is a delegate the last pass kept away from the rows it
    /// laid out: the current row's is there however far the view is from it.
    pub fn is_aside(&self, item: ObjectId) -> bool {
        let placed = self.placed.borrow();
        let Some(row) = placed.iter().find(|p| p.1 == item).map(|p| p.0) else {
            return false;
        };
        let line = self.laid_by.get().map_or(row, |g| g.line_of(row));
        let slots = self.slots.borrow();
        // A view with no length lays out no row, and has the current one.
        matches!(
            (slots.first(), slots.last()),
            (Some(first), Some(last)) if !(first.line..=last.line).contains(&line)
        )
    }

    /// The view is at `position`, and its own code put it there or has
    /// taken in that something else did.
    pub fn leave(&self, g: &Geo, position: f64) {
        self.left.set(Some(Left {
            length: g.view_main,
            position,
            sized: g.sized(),
        }));
    }

    pub fn delegates(&self) -> Option<ViewDelegates> {
        self.delegates.borrow().clone()
    }

    /// Forgets everything that was said about the rows of a model.
    pub fn forget_rows(&self) {
        self.steady.set(None);
        self.anchor.set((0, 0.0));
        self.sizes.borrow_mut().clear();
        self.places.borrow_mut().clear();
        self.slots.borrow_mut().clear();
        self.placed.borrow_mut().clear();
        self.added.borrow_mut().clear();
        self.last_places.borrow_mut().clear();
        *self.pending.borrow_mut() = None;
        self.sent.set(None);
        self.avg.set(0.0);
        self.loose.set(false);
        self.first_line.set(None);
        if self.grid.get() {
            self.start.set(0.0);
        }
    }

    /// Where the row of `line` starts as far as the last pass knows: where
    /// it is, or where rows of the average length put it.
    pub fn place_of(&self, line: usize, spacing: f64) -> f64 {
        let slots = self.slots.borrow();
        let per = self.avg.get() + spacing;
        let (Some(first), Some(last)) = (slots.first(), slots.last()) else {
            return self.start.get() + line as f64 * per;
        };
        if let Some(s) = slots.iter().find(|s| s.line == line) {
            s.pos
        } else if line < first.line {
            first.top() - (first.line - line) as f64 * per
        } else {
            last.end() + spacing + (line - last.line - 1) as f64 * per
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo(reversed: bool) -> Geo {
        Geo {
            grid: false,
            main: 1,
            reversed,
            cross_reversed: false,
            spacing: 0.0,
            per_line: 1,
            cell_main: 0.0,
            cell_cross: 0.0,
            view_main: 300.0,
            view_cross: 200.0,
            buffer: 320.0,
            margin_begin: 0.0,
            margin_end: 0.0,
            asked: [false, reversed],
        }
    }

    /// Every number is Qt 6.12's for a grid of three columns that shows
    /// the lines of rows 6 to 26.
    #[test]
    fn the_first_line_of_a_grid_goes_with_its_rows() {
        let after = |changes: &[(char, usize, usize)]| {
            let mut line = FirstLine::new(3, 2, 8);
            for &(what, first, count) in changes {
                match what {
                    '+' => line.insert(first, count),
                    _ => line.remove(first, count),
                }
            }
            line.row()
        };
        for (count, row) in [(1, 6), (3, 9), (4, 9), (7, 12), (30, 36)] {
            assert_eq!(after(&[('+', 0, count)]), row, "{count} came");
        }
        assert_eq!(after(&[('+', 6, 3)]), 6);
        assert_eq!(after(&[('+', 9, 3)]), 6);
        assert_eq!(after(&[('+', 0, 2), ('+', 0, 2)]), 9);
        for (count, row) in [(1, 6), (3, 3), (5, 3), (6, 0), (26, 0), (27, 6), (30, 6)] {
            assert_eq!(after(&[('-', 0, count)]), row, "{count} went");
        }
        for (first, count, row) in [
            (2, 20, 0),
            (4, 3, 3),
            (5, 2, 3),
            (3, 3, 3),
            (3, 6, 3),
            (3, 30, 6),
            (6, 3, 6),
            (7, 9, 6),
        ] {
            assert_eq!(after(&[('-', first, count)]), row, "{count} from {first}");
        }
        assert_eq!(after(&[('+', 0, 3), ('-', 0, 1)]), 9);
        assert_eq!(after(&[('-', 0, 27), ('+', 0, 6)]), 6);
        assert_eq!(after(&[('-', 6, 3), ('+', 3, 3)]), 9);
    }

    #[test]
    fn a_reversed_view_maps_rows_before_the_origin() {
        let g = geo(true);
        // Row 0 of 20 is right before 0, and a view of 300 that shows the
        // beginning sits at -300: what qml6 reports for BottomToTop.
        assert_eq!(g.in_content(0.0, 20.0), -20.0);
        assert_eq!(g.in_content(60.0, 20.0), -80.0);
        assert_eq!(g.content_position(0.0), -300.0);
        assert_eq!(g.viewport(-300.0), 0.0);
        let f = geo(false);
        assert_eq!(f.in_content(60.0, 20.0), 60.0);
        assert_eq!(f.viewport(40.0), 40.0);
    }

    #[test]
    fn only_what_moves_rows_lays_them_out_anew() {
        let g = geo(false);
        let kept = Geo {
            buffer: 0.0,
            margin_begin: 5.0,
            margin_end: 5.0,
            ..g
        };
        assert!(!kept.lays_anew(&g));
        assert!(Geo { spacing: 2.0, ..g }.lays_anew(&g));
        let wider = Geo {
            view_cross: 210.0,
            ..g
        };
        assert!(wider.lays_anew(&g));
        // Right to left moves no row of a vertical list, and still.
        let mirrored = Geo {
            asked: [true, false],
            ..g
        };
        assert!(mirrored.lays_anew(&g));
    }

    #[test]
    fn grid_lines_and_cells() {
        let g = Geo {
            grid: true,
            per_line: 3,
            cell_main: 60.0,
            cell_cross: 80.0,
            ..geo(false)
        };
        assert_eq!(g.lines(100), 34);
        assert_eq!(g.lines(0), 0);
        assert_eq!(g.line_of(5), 1);
        assert_eq!(g.cross_of(2), 160.0);
        let r = Geo {
            cross_reversed: true,
            ..g
        };
        assert_eq!(r.cross_of(0), 160.0);
        assert_eq!(r.cross_of(2), 0.0);
    }

    #[test]
    fn positioning_modes() {
        use position_mode as m;
        // 100 rows of 20 in a view of 300: the numbers qml6 gives.
        let at = |mode, index: f64, from| position_target(mode, index * 20.0, 20.0, from, 300.0);
        assert_eq!(at(m::BEGINNING, 50.0, 0.0), Some(1000.0));
        assert_eq!(at(m::CENTER, 50.0, 0.0), Some(860.0));
        assert_eq!(at(m::END, 50.0, 0.0), Some(720.0));
        assert_eq!(at(m::VISIBLE, 50.0, 0.0), Some(720.0));
        assert_eq!(at(m::VISIBLE, 10.0, 1500.0), Some(200.0));
        assert_eq!(at(m::VISIBLE, 25.0, 400.0), None);
        assert_eq!(at(m::CONTAIN, 30.0, 0.0), Some(320.0));
        assert_eq!(at(m::SNAP_POSITION, 40.0, 0.0), Some(800.0));
        // Rows that only touch the view: the one after it is in sight, the
        // one before it is not.
        assert_eq!(at(m::VISIBLE, 15.0, 0.0), None);
        assert_eq!(at(m::VISIBLE, 16.0, 0.0), Some(40.0));
        assert_eq!(at(m::VISIBLE, 4.0, 100.0), Some(80.0));
        assert_eq!(at(m::CONTAIN, 15.0, 0.0), Some(20.0));
    }

    #[test]
    fn the_view_goes_with_the_highlight_but_not_past_the_row() {
        let to = |highlight, current, v0| {
            follow_target((highlight, 20.0), (current, 20.0), (0.0, 0.0), v0, 300.0)
        };
        // The highlight is far above and heads for a row above the view:
        // the view is at the row at once.
        assert_eq!(to(3.7, 800.0, 1000.0), 800.0);
        // In sight: nothing moves.
        assert_eq!(to(64.0, 600.0, 0.0), 0.0);
        // Leaving at the end: the view keeps its end at the highlight's.
        assert_eq!(to(290.0, 600.0, 0.0), 10.0);
        // The highlight is far below and heads for a row below the view.
        assert_eq!(to(1600.0, 600.0, 0.0), 320.0);
        // Coming back up past the start of the view.
        assert_eq!(to(500.0, 100.0, 1000.0), 500.0);
    }

    #[test]
    fn a_row_longer_than_the_view_is_shown_from_its_start() {
        let to =
            |at: f64, size, v0, view| follow_target((at, size), (at, size), (0.0, 0.0), v0, view);
        // No view has a length before it is given one.
        assert_eq!(to(0.0, 40.0, 0.0, 0.0), 0.0);
        assert_eq!(to(200.0, 40.0, 0.0, 0.0), 200.0);
        assert_eq!(to(200.0, 40.0, 440.0, 0.0), 200.0);
        // And when it has one, the row is in sight from where that left it.
        assert_eq!(to(200.0, 40.0, 200.0, 100.0), 200.0);
        assert_eq!(to(200.0, 250.0, 0.0, 100.0), 200.0);
        assert_eq!(to(200.0, 250.0, 460.0, 100.0), 200.0);
        // As long as the view is not longer: either end of it does.
        assert_eq!(to(200.0, 100.0, 0.0, 100.0), 200.0);
        // On the way there, no further than the row.
        let on_the_way = |highlight, current, v0| {
            follow_target((highlight, 40.0), (current, 40.0), (0.0, 0.0), v0, 0.0)
        };
        assert_eq!(on_the_way(120.0, 280.0, 0.0), 120.0);
        assert_eq!(on_the_way(300.0, 280.0, 0.0), 280.0);
        assert_eq!(on_the_way(100.0, 40.0, 200.0), 100.0);
    }

    #[test]
    fn the_first_and_the_last_row_bring_what_is_beyond_them() {
        let to =
            |at: f64, size, beyond, v0| follow_target((at, size), (at, size), beyond, v0, 100.0);
        // 12 rows of 40: the numbers qml6 gives.
        assert_eq!(to(0.0, 40.0, (30.0, 0.0), 140.0), -30.0);
        assert_eq!(to(440.0, 40.0, (0.0, 30.0), 140.0), 410.0);
        // More than fits: up to its edge, and there it stays.
        assert_eq!(to(0.0, 40.0, (90.0, 0.0), 140.0), -90.0);
        assert_eq!(to(0.0, 40.0, (90.0, 0.0), -90.0), -90.0);
        assert_eq!(to(440.0, 40.0, (0.0, 90.0), 140.0), 470.0);
        assert_eq!(to(440.0, 40.0, (0.0, 90.0), 470.0), 470.0);
        // A last row that is longer than the view.
        assert_eq!(to(650.0, 250.0, (0.0, 30.0), 100.0), 680.0);
    }

    #[test]
    fn snapping_and_the_average() {
        let slot = |line: usize, pos: f64, size: f64, measured| Slot {
            line,
            pos,
            size,
            lead: 0.0,
            measured,
        };
        let slots = [
            slot(2, 80.0, 40.0, true),
            slot(3, 120.0, 40.0, true),
            slot(4, 160.0, 30.0, false),
        ];
        let snap = |v0, ends| snap_target(slots.iter().map(Slot::top), v0, ends);
        let far = (0.0, 1000.0);
        assert_eq!(snap(105.0, far), Some(120.0));
        assert_eq!(snap(95.0, far), Some(80.0));
        assert_eq!(snap(100.0, far), Some(80.0));
        // The end of the content is a place to rest at too, and no row
        // past it is.
        assert_eq!(snap(107.0, (0.0, 110.0)), Some(110.0));
        assert_eq!(snap(130.0, (0.0, 110.0)), Some(110.0));
        assert_eq!(snap(83.0, (0.0, 110.0)), Some(80.0));
        assert_eq!(snap(20.0, (-10.0, 1000.0)), Some(-10.0));
        assert_eq!(snap_target(std::iter::empty(), 95.0, far), None);
        // Asked to go somewhere, as qml6 does: the starts count where they
        // are, past the ends too, and the end only from there on.
        let ask = |to, ends| asked_snap(slots.iter(), 5, 0.0, to, ends);
        assert_eq!(ask(100.0, far), Some(80.0));
        assert_eq!(ask(101.0, far), Some(120.0));
        assert_eq!(ask(170.0, far), Some(160.0));
        assert_eq!(ask(105.0, (0.0, 107.0)), Some(120.0));
        assert_eq!(ask(107.0, (0.0, 107.0)), Some(107.0));
        assert_eq!(ask(300.0, (0.0, 107.0)), Some(107.0));
        assert_eq!(ask(85.0, (110.0, 200.0)), Some(110.0));
        // A highlight range begins 15 into the view.
        assert_eq!(asked_snap(slots.iter(), 5, 15.0, 120.0, far), Some(105.0));
        // Rows before the first one there, or after the last, may be nearer.
        assert_eq!(ask(60.0, far), None);
        assert_eq!(asked_snap(slots.iter(), 9, 0.0, 170.0, far), None);
        assert_eq!(asked_snap([].iter(), 5, 0.0, 85.0, far), None);
        assert_eq!(average(&slots), Some(40.0));
        assert_eq!(average(&slots[2..]), None);
    }
}
