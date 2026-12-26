//! `Ljos.Layout`'s `Row`, `Column` and `Grid` on a device, with the
//! attached `Layout`: the desktop's one arrangement
//! (`ljos_quick/src/layouts/`, `arrangement.rs`) for a box that runs one
//! way and for one that lays its children out in cells, with the same
//! rules and the same numbers. `Flow` is the desktop's positioner as it is
//! ([`crate::flow`]).
//!
//! - An axis a child says nothing about through `Layout.` (no fill, no
//!   preferred, smallest or largest size) is the child's own: the box reads
//!   its width or height and never writes it, as a positioner does.
//! - An axis it does say something about asks for `Layout.preferredX`, else
//!   the size its file gives it, else its implicit size, and then fills and
//!   is bounded as in Qt's layouts.
//! - A box none of whose shown children has a `Layout` is a positioner
//!   ([`line`]): each child at the size it has, fractions kept. One any of
//!   whose children has a `Layout` is a layout: an implicit size is rounded
//!   up to a whole pixel, and a child centred or pushed to the far side
//!   lands on one.
//! - A `Grid` puts each child in the next free cell along its `flow`, or
//!   the one its `Layout.row` and `Layout.column` name, across the cells
//!   its spans say; each axis is then shared out as a box's line is, and
//!   a child sits in its cells by its own `Layout.alignment`, else the
//!   grid's `horizontalItemAlignment` and `verticalItemAlignment`.
//!
//! The desktop measures and arranges in its scene's polish pass. The
//! device's scene has none, so each box follows its inputs with an effect
//! of its own ([`Layout::completed`]) that reads what the desktop's polish
//! effect reads and lays the box out untracked: the same inputs, the same
//! work, run when one of them changes.
//!
//! - `populate`, `add` and `move` run for the children as a positioner's
//!   do ([`crate::positioner`]).
//!
//! Left out, as no program a device runs asks for them yet: `Box`
//! (`direction`), `Pages`, Qt's `RowLayout` and the rest of
//! `QtQuick.Layouts`, `LayoutItemProxy` and `LayoutMirroring` (a row runs
//! right to left by its `layoutDirection` only). A file that names one
//! fails to load.

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::hash::{Hash, Hasher};

use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, NodeId, ObjectId, PropIndex,
    Provenance, Value, WriteKind, ljos_impl,
};

use crate::item::{Item, is_unset, num, size_follows_implicit};
use crate::layout_distribute::{
    Span, Total, Track, distribute, edges, round_half_up, total, tracks,
};
use crate::layout_place::{Slot, Want, place};
use crate::{EnumTable, FxHashMap};

/// Qt's alignment flags a child's `Layout.alignment` holds.
mod align {
    pub const LEFT: i32 = 0x1;
    pub const RIGHT: i32 = 0x2;
    pub const H_CENTER: i32 = 0x4;
    pub const JUSTIFY: i32 = 0x8;
    pub const TOP: i32 = 0x20;
    pub const BOTTOM: i32 = 0x40;
    pub const V_CENTER: i32 = 0x80;
}

/// `Grid.flow`.
pub mod flow {
    pub const LEFT_TO_RIGHT: i32 = 0;
    pub const TOP_TO_BOTTOM: i32 = 1;
}

/// The most rows or columns a child names or spans, as on the desktop.
const MAX_CELLS: f64 = 1024.0;

/// `Qt.RightToLeft`.
const RIGHT_TO_LEFT: i32 = 1;

/// `Layout`: the base of every arrangement, and the type whose attached
/// properties say how a child wants to be laid out.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Layouts",
    name = "Layout",
    extends = Item,
    attached = LayoutAttached,
    uncreatable
)]
pub struct Layout {
    #[ljos(base)]
    pub item: Item,
    #[ljos(skip)]
    state: State,
}

#[ljos_impl]
impl Layout {
    /// Laid out now, and again whenever an input changes: the effect reads
    /// the inputs and lays the box out without following what that reads.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        state(cx.engine, obj, |s| s.dirty = true)?;
        let effect = cx.engine.effect_in(obj, move |e| {
            read_inputs(e, obj);
            if let Err(err) = polish(e, obj) {
                e.log(
                    ljos_engine::LogLevel::Warning,
                    "qml",
                    alloc::format!("a layout is not laid out: {err}"),
                );
            }
        })?;
        state(cx.engine, obj, |s| s.effect = Some(effect))
    }
}

/// What a side margin of a cell is while it has no value of its own.
fn all_margins(engine: &Engine, attached: ObjectId, _side: PropIndex) -> Value {
    engine.read(attached, LayoutAttached::MARGINS.index)
}

/// `Layout.margins` written: a side never given a value reads it, and is
/// still never given one.
fn margins_written(cx: &Cx, m: f64) -> Option<f64> {
    let (e, att) = (cx.engine, cx.this);
    for side in [
        LayoutAttached::LEFT_MARGIN.index,
        LayoutAttached::TOP_MARGIN.index,
        LayoutAttached::RIGHT_MARGIN.index,
        LayoutAttached::BOTTOM_MARGIN.index,
    ] {
        if is_unset(e, att, side) {
            let _ = e.reset_to(att, side, Value::Real(m));
        }
    }
    Some(m)
}

/// What `Layout.` attaches to a child of a layout, with the desktop's
/// names and defaults. A property counts only once it was given a value:
/// until then the box uses the child's own sizes.
///
/// `row`, `column` and the spans place a child of a grid; a row or a
/// column reads none of them.
#[derive(Debug, LjosObject)]
#[ljos(name = "LayoutAttached")]
pub struct LayoutAttached {
    #[ljos(notify)]
    pub fill_width: bool,
    #[ljos(notify)]
    pub fill_height: bool,
    /// Below 0: the implicit width.
    #[ljos(notify)]
    pub preferred_width: f64,
    #[ljos(notify)]
    pub preferred_height: f64,
    #[ljos(notify)]
    pub minimum_width: f64,
    #[ljos(notify)]
    pub minimum_height: f64,
    #[ljos(notify)]
    pub maximum_width: f64,
    #[ljos(notify)]
    pub maximum_height: f64,
    #[ljos(notify, flags = "Qt.Alignment")]
    pub alignment: i32,
    #[ljos(notify)]
    pub row: i32,
    #[ljos(notify)]
    pub column: i32,
    #[ljos(notify)]
    pub row_span: i32,
    #[ljos(notify)]
    pub column_span: i32,
    #[ljos(notify, write = margins_written)]
    pub margins: f64,
    /// The side margins follow `margins` until they get a value.
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_margins))]
    pub left_margin: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_margins))]
    pub top_margin: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_margins))]
    pub right_margin: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_margins))]
    pub bottom_margin: f64,
    /// Below 1: the child takes extra room by its preferred size.
    #[ljos(notify)]
    pub horizontal_stretch_factor: i32,
    #[ljos(notify)]
    pub vertical_stretch_factor: i32,
}

impl Default for LayoutAttached {
    fn default() -> Self {
        Self {
            fill_width: false,
            fill_height: false,
            preferred_width: -1.0,
            preferred_height: -1.0,
            minimum_width: 0.0,
            minimum_height: 0.0,
            maximum_width: f64::INFINITY,
            maximum_height: f64::INFINITY,
            alignment: 0,
            row: 0,
            column: 0,
            row_span: 1,
            column_span: 1,
            margins: 0.0,
            left_margin: 0.0,
            top_margin: 0.0,
            right_margin: 0.0,
            bottom_margin: 0.0,
            horizontal_stretch_factor: -1,
            vertical_stretch_factor: -1,
        }
    }
}

/// What `Row` and `Column` have alike; not made by itself.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Layout", name = "Arrangement", extends = Layout, uncreatable)]
pub struct Arrangement {
    #[ljos(base)]
    pub layout: Layout,
    /// Between two children. 0, as a positioner's.
    #[ljos(notify)]
    pub spacing: f64,
    #[ljos(notify, reset)]
    pub padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub left_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub right_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub top_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub bottom_padding: f64,
    /// `Qt.RightToLeft` runs a row from its right edge.
    #[ljos(notify, enumeration = "Qt.LayoutDirection")]
    pub layout_direction: i32,
    /// Shares room no child can take over its children, each by the size
    /// it asks for, instead of leaving it at the end.
    #[ljos(notify)]
    pub spread: bool,
    /// The transitions it runs for its children, as a positioner's:
    /// `populate` for those it has when it is first laid out, `add` for one
    /// that joins later (made, or made visible), `move` for one it places
    /// somewhere else.
    #[ljos(notify)]
    pub populate: Option<ObjectId>,
    #[ljos(notify)]
    pub add: Option<ObjectId>,
    #[ljos(notify, rename = "move")]
    pub move_transition: Option<ObjectId>,
}

/// `[populate, add, move]` of an arrangement, or `None` when it has none.
fn transitions(e: &Engine, obj: ObjectId) -> Option<crate::positioner::Transitions> {
    crate::positioner::transitions(
        e,
        obj,
        [
            Arrangement::POPULATE.index,
            Arrangement::ADD.index,
            Arrangement::MOVE_TRANSITION.index,
        ],
    )
}

#[ljos_impl]
impl Arrangement {
    /// `forceLayout()`: the children are placed now, so the script that
    /// asked reads the new places on its next line.
    #[ljos(invokable, name = "forceLayout")]
    fn force_layout(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        up_to_date_within(e, obj);
        state(e, obj, |s| {
            s.dirty = true;
            s.lined = None;
        })?;
        polish(e, obj)
    }
}

/// `Row` (Ljos.Layout): children side by side.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Layout", name = "Row", extends = Arrangement)]
pub struct Row {
    #[ljos(base)]
    pub arrangement: Arrangement,
}

/// `Column` (Ljos.Layout): children one under another.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Layout", name = "Column", extends = Arrangement)]
pub struct Column {
    #[ljos(base)]
    pub arrangement: Arrangement,
}

/// `Grid` (Ljos.Layout): children in cells, across a row first unless its
/// `flow` says down a column. A child names the cell it takes, and how
/// many, through `Layout.row`, `Layout.column` and the spans.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Layout", name = "Grid", extends = Arrangement, enums = grid_enums)]
pub struct Grid {
    #[ljos(base)]
    pub arrangement: Arrangement,
    /// How many cells a row has. Unset (0) with `rows` unset too: as many
    /// as there are children, one row; with `rows` set: as many as the
    /// children need in that many rows.
    #[ljos(notify)]
    pub columns: i32,
    /// How many cells a column has, as `columns` says of a row.
    #[ljos(notify)]
    pub rows: i32,
    /// Between two columns; `spacing` until it is given.
    #[ljos(notify, reset = ljos_engine::Reset::Follow(grid_gap))]
    pub column_spacing: f64,
    /// Between two rows; `spacing` until it is given.
    #[ljos(notify, reset = ljos_engine::Reset::Follow(grid_gap))]
    pub row_spacing: f64,
    /// [`flow`]: across a row first, or down a column.
    #[ljos(notify, enumeration = "Flow")]
    pub flow: i32,
    /// Where a child narrower than its column sits in it, `Align.Left` (as
    /// 0 does), `Align.HCenter` or `Align.Right`, unless its
    /// `Layout.alignment` says so itself.
    #[ljos(notify, flags = "Qt.Alignment")]
    pub horizontal_item_alignment: i32,
    /// Where a child shorter than its row sits in it, as
    /// `horizontalItemAlignment` says across.
    #[ljos(notify, flags = "Qt.Alignment")]
    pub vertical_item_alignment: i32,
}

fn grid_enums() -> EnumTable {
    vec![(
        "Flow",
        vec![
            ("LeftToRight", i64::from(flow::LEFT_TO_RIGHT)),
            ("TopToBottom", i64::from(flow::TOP_TO_BOTTOM)),
        ],
    )]
}

fn grid_gap(engine: &Engine, obj: ObjectId, _gap: PropIndex) -> Value {
    engine.read(obj, Arrangement::SPACING.index)
}

/// What a grid reads of itself, besides what every arrangement does.
const GRID_PROPS: [PropIndex; 7] = [
    Grid::COLUMNS.index,
    Grid::ROWS.index,
    Grid::COLUMN_SPACING.index,
    Grid::ROW_SPACING.index,
    Grid::FLOW.index,
    Grid::HORIZONTAL_ITEM_ALIGNMENT.index,
    Grid::VERTICAL_ITEM_ALIGNMENT.index,
];

/// The alignment flags of one axis.
const ACROSS: i32 = align::LEFT | align::RIGHT | align::H_CENTER | align::JUSTIFY;
const DOWN: i32 = align::TOP | align::BOTTOM | align::V_CENTER;

/// What a grid's `horizontalItemAlignment` and `verticalItemAlignment`
/// say, as one set of flags.
fn item_alignment(e: &Engine, obj: ObjectId) -> i32 {
    (num(e, obj, Grid::HORIZONTAL_ITEM_ALIGNMENT.index) as i32 & ACROSS)
        | (num(e, obj, Grid::VERTICAL_ITEM_ALIGNMENT.index) as i32 & DOWN)
}

/// A child's own alignment, with the grid's `item` alignment along each
/// axis the child's says nothing of.
fn aligned_in_cell(own: i32, item: i32) -> i32 {
    let mut flags = own;
    for axis in [ACROSS, DOWN] {
        if own & axis == 0 {
            flags |= item & axis;
        }
    }
    flags
}

/// A grid's spacing between columns, then between rows.
fn grid_spacing(e: &Engine, obj: ObjectId) -> [f64; 2] {
    let all = num(e, obj, Arrangement::SPACING.index);
    let gap = |p: PropIndex| {
        if is_unset(e, obj, p) {
            all
        } else {
            num(e, obj, p)
        }
    };
    [
        gap(Grid::COLUMN_SPACING.index),
        gap(Grid::ROW_SPACING.index),
    ]
}

/// How many rows and columns a grid of `count` children has, as far as it
/// limits them, and whether it fills columns first. A count it is given
/// bounds its line; given the other one only, it is what the children
/// need in that many lines.
fn grid_limits(e: &Engine, obj: ObjectId, count: usize) -> (Option<usize>, Option<usize>, bool) {
    let given = |p: PropIndex| {
        usize::try_from(num(e, obj, p) as i64)
            .ok()
            .filter(|n| *n > 0)
    };
    let top_to_bottom = num(e, obj, Grid::FLOW.index) as i32 == flow::TOP_TO_BOTTOM;
    let (rows, columns) = match (given(Grid::ROWS.index), given(Grid::COLUMNS.index)) {
        (Some(r), None) if !top_to_bottom => (Some(r), Some(count.div_ceil(r).max(1))),
        (None, Some(c)) if top_to_bottom => (Some(count.div_ceil(c).max(1)), Some(c)),
        other => other,
    };
    (rows, columns, top_to_bottom)
}

fn all_padding(engine: &Engine, obj: ObjectId, _side: PropIndex) -> Value {
    engine.read(obj, Arrangement::PADDING.index)
}

/// Registers `Ljos.Layout`, and makes a box measure again when one of its
/// children gets its `Layout` object after it was measured.
///
/// A file finds a type in the module the compiler names, which is the one
/// that has it on the desktop: `QtQuick`'s `Row` for a file that imports
/// that, and `QtQuick.Layouts`' `Layout` for either.
pub fn register_layout(engine: &Engine) {
    engine.register_module(
        ljos_engine::module!("Ljos.Layout" 1.0 => [Row, Column, Grid, crate::flow::Flow, Layout]),
    );
    engine.register_module(
        ljos_engine::module!("QtQuick" 2.0 => [Row, Column, Grid, crate::flow::Flow]),
    );
    engine.register_module(ljos_engine::module!("QtQuick.Layouts" 1.0 => [Layout]));
    crate::positioner::register(engine, crate::flow::is_flow);
    engine.on_attached_created_of::<LayoutAttached>(|e, item, _att| {
        if is_layout(e, item)
            && let Ok(hints) = state(e, item, |s| s.hints)
        {
            let _ = show_own_minimum(e, item, &hints);
        }
        if let Some(parent) = e.untrack(|| e.visual_parent(item))
            && is_layout(e, parent)
        {
            let _ = e.notify(parent, Item::CHILDREN.index);
        }
        true
    });
}

fn attacher() -> MetaRef {
    MetaRef::Static(Layout::static_meta())
}

fn is_layout(e: &Engine, obj: ObjectId) -> bool {
    e.inherits(obj, Arrangement::static_meta())
}

fn vertical(e: &Engine, obj: ObjectId) -> bool {
    e.inherits(obj, Column::static_meta())
}

fn is_grid(e: &Engine, obj: ObjectId) -> bool {
    e.inherits(obj, Grid::static_meta())
}

fn children(e: &Engine, obj: ObjectId) -> Vec<ObjectId> {
    match e.read(obj, Item::CHILDREN.index) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    }
}

/// Runs, deepest first, the effects under `obj` that a change reached and
/// the flush has not run yet, before a box or `Flow` asked to lay out now
/// measures its children: what a change made just before reaches them only
/// once the handler that made it returns ([`Engine::run_due_effects`]). So
/// a `Repeater` makes its new delegates first, and a box in a child, which
/// lays itself out in its effect, has its new size when it is measured
/// (#1628).
pub(crate) fn up_to_date_within(e: &Engine, obj: ObjectId) {
    for child in e.untrack(|| children(e, obj)) {
        e.run_due_effects(child);
        up_to_date_within(e, child);
        // What the ones inside it did may reach it in turn: a box in it
        // laid out to a new size.
        e.run_due_effects(child);
    }
}

/// The two axes: every per-axis pair below is `[horizontal, vertical]`.
const H: usize = 0;
const V: usize = 1;

/// What a child said through `Layout.`; `None` where it said nothing.
#[derive(Clone, Copy, Debug)]
struct Attached {
    fill: [Option<bool>; 2],
    pref: [Option<f64>; 2],
    min: [Option<f64>; 2],
    max: [Option<f64>; 2],
    stretch: [i32; 2],
    align: i32,
    row: Option<usize>,
    column: Option<usize>,
    row_span: usize,
    column_span: usize,
    /// Left, top, right, bottom.
    margins: [f64; 4],
}

impl Default for Attached {
    fn default() -> Self {
        Self {
            fill: [None; 2],
            pref: [None; 2],
            min: [None; 2],
            max: [None; 2],
            stretch: [-1; 2],
            align: 0,
            row: None,
            column: None,
            row_span: 1,
            column_span: 1,
            margins: [0.0; 4],
        }
    }
}

fn is_unset_tracked(e: &Engine, obj: ObjectId, p: PropIndex) -> bool {
    matches!(
        e.provenance_tracked(obj, p),
        Some(Provenance::Default) | None
    )
}

/// Reads everything a child said. Inside an effect this is also what makes
/// the box follow each of the properties.
fn read_attached(e: &Engine, child: ObjectId) -> Attached {
    let Some(a) = e.existing_attached_object(child, &attacher()) else {
        return Attached::default();
    };
    // Whether it is set is read as the value is: a value given later that
    // equals the default changes what the box does, not what is read.
    let set = |p: PropIndex| {
        let v = e.read(a, p);
        (!is_unset_tracked(e, a, p)).then_some(v)
    };
    let size = |p: PropIndex| set(p).map(|v| v.to_number()).filter(|v| *v >= 0.0);
    let least = |p: PropIndex| {
        let v = e.read(a, p);
        given_tracked(e, a, p)
            .then(|| v.to_number())
            .filter(|v| *v >= 0.0)
    };
    let flag = |p: PropIndex| set(p).map(|v| v.to_boolean());
    let cell = |p: PropIndex| size(p).map(|v| v.min(MAX_CELLS) as usize);
    let span = |p: PropIndex| num(e, a, p).clamp(1.0, MAX_CELLS) as usize;
    let all = num(e, a, LayoutAttached::MARGINS.index);
    let side = |p: PropIndex| set(p).map_or(all, |v| v.to_number());
    Attached {
        fill: [
            flag(LayoutAttached::FILL_WIDTH.index),
            flag(LayoutAttached::FILL_HEIGHT.index),
        ],
        pref: [
            size(LayoutAttached::PREFERRED_WIDTH.index),
            size(LayoutAttached::PREFERRED_HEIGHT.index),
        ],
        min: [
            least(LayoutAttached::MINIMUM_WIDTH.index),
            least(LayoutAttached::MINIMUM_HEIGHT.index),
        ],
        max: [
            size(LayoutAttached::MAXIMUM_WIDTH.index),
            size(LayoutAttached::MAXIMUM_HEIGHT.index),
        ],
        stretch: [
            num(e, a, LayoutAttached::HORIZONTAL_STRETCH_FACTOR.index) as i32,
            num(e, a, LayoutAttached::VERTICAL_STRETCH_FACTOR.index) as i32,
        ],
        align: num(e, a, LayoutAttached::ALIGNMENT.index) as i32,
        row: cell(LayoutAttached::ROW.index),
        column: cell(LayoutAttached::COLUMN.index),
        row_span: span(LayoutAttached::ROW_SPAN.index),
        column_span: span(LayoutAttached::COLUMN_SPAN.index),
        margins: [
            side(LayoutAttached::LEFT_MARGIN.index),
            side(LayoutAttached::TOP_MARGIN.index),
            side(LayoutAttached::RIGHT_MARGIN.index),
            side(LayoutAttached::BOTTOM_MARGIN.index),
        ],
    }
}

/// Whether the author gave `p` of the attached object `a` a value. A box's
/// `minimumWidth` and `minimumHeight` hold what its children need until
/// then ([`show_own_minimum`]): the toolkit's, not given.
fn given_tracked(e: &Engine, a: ObjectId, p: PropIndex) -> bool {
    matches!(
        e.provenance_tracked(a, p),
        Some(Provenance::Assigned | Provenance::Bound | Provenance::Animated)
    )
}

/// A box that was given no `Layout.minimumWidth` or `minimumHeight` reads
/// the least its children take, as in Qt.
fn show_own_minimum(e: &Engine, obj: ObjectId, hints: &[Total; 2]) -> Result<(), EngineError> {
    let Some(a) = e.existing_attached_object(obj, &attacher()) else {
        return Ok(());
    };
    for (p, axis) in [
        (LayoutAttached::MINIMUM_WIDTH.index, H),
        (LayoutAttached::MINIMUM_HEIGHT.index, V),
    ] {
        let v = Value::Real(hints[axis].min);
        let shown = e.untrack(|| given_tracked(e, a, p) || e.read(a, p).change_equals(&v));
        if !shown {
            e.write_derived(a, p, v)?;
        }
    }
    Ok(())
}

/// The sizes a child can take along one axis, as the box sees it: a child
/// that does not fill has all three alike.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hint {
    min: f64,
    pref: f64,
    max: f64,
    stretch: i32,
}

/// One child with a place in the box.
#[derive(Clone, Debug, PartialEq)]
struct Cell_ {
    item: ObjectId,
    /// Its cells: along a row or a column, the one at its place.
    slot: Slot,
    hint: [Hint; 2],
    /// Left, top, right, bottom.
    margins: [f64; 4],
    align: i32,
    /// A box itself: arranged right after it got its size.
    layout: bool,
    /// Along each axis, whether the size is the child's own: the box reads
    /// it and never writes it. What it read may be gone by the time it
    /// arranges: a sibling grew since, and a binding on this child's size
    /// followed it.
    keeps: [bool; 2],
}

/// Everything arranging needs, worked out by measuring. Two equal plans
/// arrange alike in the same size.
#[derive(Debug, PartialEq)]
struct Plan {
    cells: Vec<Cell_>,
    /// Columns, then rows.
    tracks: [Vec<Track>; 2],
    spacing: [f64; 2],
    rtl: bool,
    vertical: bool,
    /// A grid: each child across its cells, both axes shared out.
    grid: bool,
    /// Left, top, right, bottom.
    pad: [f64; 4],
    spread: bool,
    /// A child centred or at the far end of its room sits at a whole pixel.
    whole: bool,
}

/// X, y, width and height of a child.
type Geometry = [f64; 4];

/// What a box remembers between layouts.
#[derive(Debug, Default)]
struct State {
    /// An input changed since the last measure.
    dirty: bool,
    /// The effect that lays the box out.
    effect: Option<NodeId>,
    /// The width and height every child had when the box first saw it.
    seen: FxHashMap<ObjectId, [f64; 2]>,
    plan: Option<Rc<Plan>>,
    /// What a box that last placed its children as a positioner placed
    /// them from ([`line`]): the same again is nothing to do.
    lined: Option<u64>,
    /// The box's own smallest, preferred and largest size.
    hints: [Total; 2],
    /// The implicit width and height the box last gave itself.
    shown: Option<[f64; 2]>,
    /// The plan changed since it was last arranged.
    stale: bool,
    /// Measured again since the children were last looked at.
    check: bool,
    /// The size the plan was last arranged in.
    arranged: Option<(f64, f64)>,
    placed: Vec<(ObjectId, Geometry)>,
    runs: u64,
}

fn state<R>(
    engine: &Engine,
    obj: ObjectId,
    f: impl FnOnce(&mut State) -> R,
) -> Result<R, EngineError> {
    engine.with_mut(obj, |l: &mut Layout| f(&mut l.state))
}

/// How many times the box placed its children. For tests and tools: an
/// idle scene never adds to it.
pub fn layout_runs(engine: &Engine, obj: ObjectId) -> u64 {
    state(engine, obj, |s| s.runs).unwrap_or(0)
}

/// The size a box last gave a child along each axis the child said nothing
/// about, while it followed its implicit size (`NaN` where it gave none).
/// Kept with the child, not the box, as on the desktop.
#[derive(Clone, Copy)]
struct Given {
    by: ObjectId,
    at: [f64; 2],
}

#[derive(Default)]
struct GivenSizes {
    sizes: RefCell<FxHashMap<ObjectId, Given>>,
    watched: Cell<bool>,
}

fn given_sizes(e: &Engine) -> Rc<GivenSizes> {
    let given = e.extension::<GivenSizes>();
    if !given.watched.replace(true) {
        e.on_destroyed(|e, gone| {
            let given = e.extension::<GivenSizes>();
            let mut sizes = given.sizes.borrow_mut();
            if !sizes.is_empty() {
                for o in gone {
                    sizes.remove(o);
                }
            }
        });
    }
    given
}

fn given_to(e: &Engine, c: ObjectId) -> Option<Given> {
    given_sizes(e).sizes.borrow().get(&c).copied()
}

fn give(e: &Engine, by: ObjectId, c: ObjectId, at: [f64; 2]) {
    let given = given_sizes(e);
    let mut sizes = given.sizes.borrow_mut();
    if at.iter().any(|v| !v.is_nan()) {
        sizes.insert(c, Given { by, at });
    } else {
        sizes.remove(&c);
    }
}

fn given_by(e: &Engine, by: ObjectId, c: ObjectId, own: bool) -> Option<Given> {
    given_to(e, c).filter(|g| !own || g.by == by)
}

fn given_at(e: &Engine, c: ObjectId) -> [f64; 2] {
    given_to(e, c).map_or([f64::NAN; 2], |g| g.at)
}

/// What a box reads of itself, besides its size.
const OWN_PROPS: [PropIndex; 8] = [
    Arrangement::SPACING.index,
    Arrangement::PADDING.index,
    Arrangement::LEFT_PADDING.index,
    Arrangement::RIGHT_PADDING.index,
    Arrangement::TOP_PADDING.index,
    Arrangement::BOTTOM_PADDING.index,
    Arrangement::LAYOUT_DIRECTION.index,
    Arrangement::SPREAD.index,
];

/// Reads every input of a box, as the desktop's polish effect does: inside
/// the box's effect this is the list of what lays it out again.
fn read_inputs(e: &Engine, obj: ObjectId) {
    let _ = state(e, obj, |s| s.dirty = true);
    for p in OWN_PROPS {
        e.read(obj, p);
    }
    let grid = is_grid(e, obj);
    if grid {
        for p in GRID_PROPS {
            e.read(obj, p);
        }
    }
    e.read(obj, Item::VISIBLE.index);
    // A box none of whose children has a `Layout` places them wherever its
    // edges are, but from its right edge when it runs right to left.
    // Reading its size otherwise would lay it out again for the implicit
    // size it just gave itself.
    let mut sized =
        grid || num(e, obj, Arrangement::LAYOUT_DIRECTION.index) as i32 == RIGHT_TO_LEFT;
    for c in children(e, obj) {
        e.read(c, Item::VISIBLE.index);
        // Not the child's width and height: the box sets them, and only
        // along an axis the child asks it to.
        e.read(c, Item::IMPLICIT_WIDTH.index);
        e.read(c, Item::IMPLICIT_HEIGHT.index);
        let a = read_attached(e, c);
        sized |= e.existing_attached_object(c, &attacher()).is_some();
        for (axis, p) in [(H, Item::WIDTH.index), (V, Item::HEIGHT.index)] {
            if !managed(&a, axis) {
                e.read(c, p);
            }
        }
    }
    if sized {
        e.read(obj, Item::WIDTH.index);
        e.read(obj, Item::HEIGHT.index);
    }
}

/// Lays a box out: measures it, tells a box it sits in when what it can
/// take changed, and places its children.
fn polish(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    e.untrack(|| polish_layout(e, obj))
}

fn polish_layout(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let changed = measure(e, obj)?;
    if changed
        && let Some(parent) = e.visual_parent(obj)
        && is_layout(e, parent)
    {
        let effect = state(e, parent, |s| {
            s.dirty = true;
            s.effect
        })?;
        if !e.is_frozen(parent) {
            polish_layout(e, parent)?;
        } else if let Some(n) = effect {
            // A frozen one (this box being another owner's) waits for the
            // thaw. Its effect is made due, as it reads no smallest or
            // largest size of a box in it.
            let _ = e.graph().refresh(n);
        }
    }
    arrange(e, obj)
}

/// Gives the box `obj` the implicit size along each axis whose preferred
/// size changed since it last gave one, leaving a binding the program put on
/// it, as the desktop's layouts do: measuring again because the binding
/// changed leaves its value (features/layouts/implicit-size-binding.feature).
///
/// Both are given before anyone hears of either: a handler of the width that
/// lays the box out again gives its newer height after this one, never
/// before it.
fn show_implicit_size(e: &Engine, obj: ObjectId, hints: &[Total; 2]) -> Result<(), EngineError> {
    let pref = [hints[H].pref, hints[V].pref];
    let before = state(e, obj, |s| s.shown.replace(pref))?;
    e.batch(|| {
        for (axis, p) in [
            (H, Item::IMPLICIT_WIDTH.index),
            (V, Item::IMPLICIT_HEIGHT.index),
        ] {
            let v = Value::Real(pref[axis]);
            let same = before.is_some_and(|b| b[axis].to_bits() == pref[axis].to_bits());
            if same || e.untrack(|| e.read(obj, p)).change_equals(&v) {
                continue;
            }
            e.write_internal(obj, p, v, WriteKind::Layout)?;
        }
        Ok(())
    })
}

/// Writes what a box chose for a child, its place or its size. As in Qt
/// this is not an assignment: a binding the user put on the property stays,
/// and no `Behavior` animates it.
fn write_placed(e: &Engine, obj: ObjectId, p: PropIndex, v: Value) -> Result<(), EngineError> {
    // Reading first also runs a binding that was due, so that it does not
    // run after the write and take the place back.
    if e.untrack(|| e.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    // The binding that makes a size follow the implicit size is ours, and
    // it goes: a size a box gave is a given size from then on.
    let axis = [Item::WIDTH.index, Item::HEIGHT.index]
        .iter()
        .position(|size| *size == p);
    let ours = axis.is_some_and(|axis| {
        e.with(obj, |i: &Item| i.follows_implicit[axis].strong_count() > 0)
            .unwrap_or(false)
    });
    let how = if ours {
        WriteKind::Imperative
    } else {
        WriteKind::Layout
    };
    e.write_internal(obj, p, v, how)
}

/// Writes a size a box gives a child that follows its implicit size: it
/// reads as given by the host, so the box knows it as its own.
fn write_given_size(e: &Engine, obj: ObjectId, p: PropIndex, v: Value) -> Result<(), EngineError> {
    if e.untrack(|| e.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    write_placed(e, obj, p, v.clone())?;
    e.write_internal(obj, p, v, WriteKind::Host)
}

/// Left, top, right and bottom padding: a side's own once it is given
/// one, else `padding`.
fn paddings(e: &Engine, obj: ObjectId) -> [f64; 4] {
    let all = num(e, obj, Arrangement::PADDING.index);
    let side = |p: PropIndex| {
        let own = num(e, obj, p);
        if is_unset(e, obj, p) { all } else { own }
    };
    [
        side(Arrangement::LEFT_PADDING.index),
        side(Arrangement::TOP_PADDING.index),
        side(Arrangement::RIGHT_PADDING.index),
        side(Arrangement::BOTTOM_PADDING.index),
    ]
}

/// Whether a child says anything through `Layout.` about one axis.
fn managed(a: &Attached, axis: usize) -> bool {
    a.fill[axis] == Some(true)
        || a.pref[axis].is_some()
        || a.min[axis].is_some()
        || a.max[axis].is_some()
}

/// An implicit size as a box that is a layout takes it: up to a whole
/// pixel.
// Qt 6.11: RowLayout and ColumnLayout round a child's implicit size up;
// Row and Column, the positioners, place it at the fraction.
fn whole(implicit: f64) -> f64 {
    libm::ceil(implicit)
}

/// Whether a child's width (`H`) or height is its implicit size: it
/// follows it, or holds the size the box `gave` it for following it.
fn follows(e: &Engine, c: ObjectId, axis: usize, gave: f64) -> bool {
    let size = if axis == H {
        Item::WIDTH.index
    } else {
        Item::HEIGHT.index
    };
    size_follows_implicit(e, c, axis == H)
        || (!gave.is_nan()
            && num(e, c, size) == gave
            && e.provenance(c, size) == Some(Provenance::Host))
}

/// What one child asks for along one axis: the one size rule.
fn hint(
    a: &Attached,
    axis: usize,
    current: f64,
    told: f64,
    implicit: f64,
    least: Option<f64>,
) -> Hint {
    if !managed(a, axis) {
        return Hint {
            min: current,
            pref: current,
            max: current,
            stretch: -1,
        };
    }
    let asked = a.pref[axis].unwrap_or(if told.is_nan() { implicit } else { told });
    let max = a.max[axis].unwrap_or(f64::INFINITY);
    let min = a.min[axis].or(least).unwrap_or(0.0).min(max);
    let pref = asked.clamp(min, max);
    if a.fill[axis] == Some(true) {
        Hint {
            min,
            pref,
            max,
            stretch: a.stretch[axis],
        }
    } else {
        Hint {
            min: pref,
            pref,
            max: pref,
            stretch: -1,
        }
    }
}

fn with_padding(mut hints: [Total; 2], pad: [f64; 4]) -> [Total; 2] {
    for (axis, extra) in [(H, pad[0] + pad[2]), (V, pad[1] + pad[3])] {
        hints[axis].min += extra;
        hints[axis].pref += extra;
        hints[axis].max += extra;
    }
    hints
}

/// Whether a child is left out: one with no width or height, as a
/// positioner leaves it, unless it asks the box for a size.
fn skipped(e: &Engine, c: ObjectId, gave: [f64; 2]) -> bool {
    let empty = [(H, Item::WIDTH.index), (V, Item::HEIGHT.index)]
        .into_iter()
        .zip([Item::IMPLICIT_WIDTH.index, Item::IMPLICIT_HEIGHT.index])
        .any(|((axis, size), implicit)| {
            let p = if follows(e, c, axis, gave[axis]) {
                implicit
            } else {
                size
            };
            num(e, c, p) == 0.0
        });
    empty && e.existing_attached_object(c, &attacher()).is_none()
}

/// Works out the plan and the box's own hints, if an input changed. Says
/// whether the hints did: then a box it sits in has to know.
fn measure(e: &Engine, obj: ObjectId) -> Result<bool, EngineError> {
    let (dirty, planned) = state(e, obj, |s| {
        (
            core::mem::take(&mut s.dirty),
            s.plan.is_some() || s.lined.is_some(),
        )
    })?;
    if !dirty && planned {
        return Ok(false);
    }
    let children: Vec<ObjectId> = children(e, obj)
        .into_iter()
        .filter(|c| e.is_alive(*c) && !e.inherits(*c, crate::repeater::Repeater::static_meta()))
        .collect();
    let visible: Vec<ObjectId> = children
        .iter()
        .copied()
        .filter(|c| e.read(*c, Item::VISIBLE.index).to_boolean())
        .collect();
    // A child left out has no `Layout`, so whether the box is a positioner
    // is known first. A grid always plans its cells.
    let grid = is_grid(e, obj);
    let lined = !grid
        && visible
            .iter()
            .all(|c| e.existing_attached_object(*c, &attacher()).is_none());
    let mut left = Vec::new();
    let shown: Vec<ObjectId> = visible
        .into_iter()
        .filter(|c| {
            let had = given_by(e, obj, *c, lined).map_or([f64::NAN; 2], |g| g.at);
            let skip = skipped(e, *c, had);
            if skip {
                left.push(*c);
            }
            !skip
        })
        .collect();
    let gives = left_out_sizes(e, obj, &left, lined);
    e.batch(|| -> Result<(), EngineError> {
        for (c, p, v) in gives {
            write_given_size(e, c, p, Value::Real(v))?;
        }
        Ok(())
    })?;
    // A box that measures is a layout, and rounds an implicit size up as
    // Qt's layouts do; a grid none of whose children has a `Layout` places
    // them at their sizes.
    let round = shown
        .iter()
        .any(|c| e.existing_attached_object(*c, &attacher()).is_some());
    if !grid && !round {
        return line(e, obj, &children, &shown);
    }
    let mut seen = state(e, obj, |s| core::mem::take(&mut s.seen))?;
    seen.retain(|c, _| children.contains(c));
    let vertical = !grid && vertical(e, obj);
    let spacing = if grid {
        grid_spacing(e, obj)
    } else {
        let spacing = num(e, obj, Arrangement::SPACING.index);
        if vertical {
            [0.0, spacing]
        } else {
            [spacing, 0.0]
        }
    };
    let item_alignment = if grid { item_alignment(e, obj) } else { 0 };
    let mut cells = Vec::with_capacity(shown.len());
    let mut wants = Vec::with_capacity(shown.len());
    for (index, c) in shown.iter().enumerate() {
        let had = given_at(e, *c);
        let follows = [H, V].map(|axis| follows(e, *c, axis, had[axis]));
        let first = *seen.entry(*c).or_insert_with(|| {
            // A box remembers only a size the child's file gave it.
            let size = |p: PropIndex, axis: usize| {
                if follows[axis] {
                    f64::NAN
                } else {
                    num(e, *c, p)
                }
            };
            [size(Item::WIDTH.index, H), size(Item::HEIGHT.index, V)]
        });
        let nested = is_layout(e, *c);
        let own = if nested {
            // A frozen one stays as it was planned, until the thaw.
            let planned = state(e, *c, |s| s.plan.is_some() || s.lined.is_some())?;
            if !planned || !e.is_frozen(*c) {
                measure(e, *c)?;
            }
            Some(state(e, *c, |s| s.hints)?)
        } else {
            None
        };
        let a = read_attached(e, *c);
        let implicit = [
            num(e, *c, Item::IMPLICIT_WIDTH.index),
            num(e, *c, Item::IMPLICIT_HEIGHT.index),
        ];
        let implicit = if round { implicit.map(whole) } else { implicit };
        let current = [(H, Item::WIDTH.index), (V, Item::HEIGHT.index)].map(|(axis, p)| {
            if follows[axis] {
                implicit[axis]
            } else {
                num(e, *c, p)
            }
        });
        let gives = [H, V].map(|axis| {
            if follows[axis] && !managed(&a, axis) {
                current[axis]
            } else {
                f64::NAN
            }
        });
        give(e, obj, *c, gives);
        cells.push(Cell_ {
            item: *c,
            slot: Slot::along(index, vertical),
            hint: [H, V].map(|axis| {
                hint(
                    &a,
                    axis,
                    current[axis],
                    first[axis],
                    implicit[axis],
                    own.map(|t| t[axis].min),
                )
            }),
            margins: a.margins,
            align: aligned_in_cell(a.align, item_alignment),
            layout: nested,
            keeps: [H, V].map(|axis| !follows[axis] && !managed(&a, axis)),
        });
        wants.push(Want {
            row: a.row,
            column: a.column,
            row_span: a.row_span,
            column_span: a.column_span,
        });
    }
    state(e, obj, |s| s.seen = seen)?;
    if grid {
        let (rows, columns, top_to_bottom) = grid_limits(e, obj, wants.len());
        for (c, slot) in cells
            .iter_mut()
            .zip(place(&wants, rows, columns, top_to_bottom))
        {
            c.slot = slot;
        }
    }

    // A box keeps the sizes its author gives: no whole-pixel cells.
    let axis = |axis: usize| {
        let spans: Vec<Span> = cells
            .iter()
            .map(|c| {
                let m = c.margins[axis] + c.margins[axis + 2];
                let h = c.hint[axis];
                let (start, len) = if axis == H {
                    (c.slot.column, c.slot.column_span)
                } else {
                    (c.slot.row, c.slot.row_span)
                };
                Span {
                    start,
                    len,
                    min: h.min + m,
                    pref: h.pref + m,
                    max: h.max + m,
                    stretch: h.stretch,
                }
            })
            .collect();
        let count = spans.iter().map(|s| s.start + s.len).max().unwrap_or(0);
        tracks(count, &spans, spacing[axis], false)
    };
    let plan_tracks = [axis(H), axis(V)];
    let hints = [
        total(&plan_tracks[H], spacing[H]),
        total(&plan_tracks[V], spacing[V]),
    ];
    let pad = paddings(e, obj);
    let hints = with_padding(hints, pad);
    let rtl = !vertical && num(e, obj, Arrangement::LAYOUT_DIRECTION.index) as i32 == RIGHT_TO_LEFT;
    let plan = Rc::new(Plan {
        cells,
        tracks: plan_tracks,
        spacing,
        rtl,
        vertical,
        grid,
        pad,
        spread: e.read(obj, Arrangement::SPREAD.index).to_boolean(),
        whole: round,
    });
    let changed = state(e, obj, |s| {
        if s.plan.as_deref() != Some(&*plan) {
            s.stale = true;
            s.plan = Some(plan);
        }
        s.lined = None;
        s.check = true;
        let changed = s.hints != hints;
        s.hints = hints;
        changed
    })?;
    show_implicit_size(e, obj, &hints)?;
    // A handler of that size may have laid the box out again: its least is
    // of what that pass measured.
    let least = state(e, obj, |s| s.hints)?;
    show_own_minimum(e, obj, &least)?;
    Ok(changed)
}

/// The implicit sizes the box gives children it leaves out, along each
/// axis they follow it with a size a box gave them.
fn left_out_sizes(
    e: &Engine,
    obj: ObjectId,
    left: &[ObjectId],
    lined: bool,
) -> Vec<(ObjectId, PropIndex, f64)> {
    let mut gives = Vec::new();
    for c in left {
        let Some(Given { at: mut had, .. }) = given_by(e, obj, *c, lined) else {
            continue;
        };
        for (axis, size, implicit) in [
            (H, Item::WIDTH.index, Item::IMPLICIT_WIDTH.index),
            (V, Item::HEIGHT.index, Item::IMPLICIT_HEIGHT.index),
        ] {
            if !had[axis].is_nan() && follows(e, *c, axis, had[axis]) {
                let v = num(e, *c, implicit);
                had[axis] = v;
                gives.push((*c, size, v));
            }
        }
        give(e, obj, *c, had);
    }
    gives
}

/// Shares the box's size out and writes the children's geometry, if the
/// plan or the size changed; then does the same for the boxes among them.
fn arrange(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let size = (
        num(e, obj, Item::WIDTH.index),
        num(e, obj, Item::HEIGHT.index),
    );
    let work = state(e, obj, |s| {
        let plan = s.plan.clone()?;
        let fresh = s.stale || s.arranged != Some(size);
        let check = core::mem::take(&mut s.check);
        if fresh {
            s.placed = if plan.grid {
                compute_cells(&plan, size.0, size.1)
            } else {
                compute(&plan, size.0, size.1)
            };
            s.runs += 1;
            s.arranged = Some(size);
            s.stale = false;
        }
        (fresh || check).then(|| (plan, s.placed.clone()))
    })?;
    let Some((plan, placed)) = work else {
        return Ok(());
    };
    let mut pass = crate::positioner::begin_pass(e, obj, transitions(e, obj));
    let done = e.batch(|| -> Result<(), EngineError> {
        // A child that is gone takes no place in the index a transition
        // reads, as it takes none in a positioner's.
        let live = (placed.iter().enumerate()).filter(|(_, (c, _))| e.is_alive(*c));
        for (i, (cell, (c, g))) in live.enumerate() {
            let gives = given_to(e, *c)
                .filter(|g| g.by == obj)
                .map_or([false; 2], |g| g.at.map(|v| !v.is_nan()));
            let keeps = (plan.cells.get(cell))
                .filter(|cell| cell.item == *c)
                .map_or([false; 2], |cell| cell.keeps);
            let sides = [Item::WIDTH.index, Item::HEIGHT.index];
            for (((p, v), given), keeps) in sides.into_iter().zip(&g[2..]).zip(gives).zip(keeps) {
                if keeps {
                    // Its own size, as it was measured: written back, it
                    // would hide what its binding gave it since.
                    continue;
                }
                if given {
                    write_given_size(e, *c, p, Value::Real(*v))?;
                } else {
                    write_placed(e, *c, p, Value::Real(*v))?;
                }
            }
            crate::positioner::place_at(e, pass.as_mut(), *c, i, [g[0], g[1]], &|p, v| {
                write_placed(e, *c, p, Value::Real(v))
            })?;
        }
        Ok(())
    });
    crate::positioner::end_pass(e, obj, pass, |id| placed.iter().any(|(c, _)| *c == id));
    done?;
    // A frozen one is only given its size: its effect follows that, and
    // shares it out at the thaw.
    for c in plan.cells.iter().filter(|c| c.layout) {
        if e.is_alive(c.item) && !e.is_frozen(c.item) {
            arrange(e, c.item)?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Align {
    Near,
    Center,
    Far,
}

/// At the start unless the child says otherwise, as in a positioner; a row
/// right to left starts at the right.
fn align_of(flags: i32, axis: usize, rtl: bool) -> Align {
    let (far, center) = if axis == H {
        (align::RIGHT, align::H_CENTER)
    } else {
        (align::BOTTOM, align::V_CENTER)
    };
    let a = if flags & far != 0 {
        Align::Far
    } else if flags & center != 0 {
        Align::Center
    } else {
        Align::Near
    };
    match (a, rtl && axis == H) {
        (Align::Near, true) => Align::Far,
        (Align::Far, true) => Align::Near,
        (a, _) => a,
    }
}

/// A child in `start..end` with margins: its position and size, at a
/// `whole` pixel where it is not at the start.
fn fit(
    start: f64,
    end: f64,
    (before, after): (f64, f64),
    hint: &Hint,
    align: Align,
    whole: bool,
) -> (f64, f64) {
    let room = (end - start - before - after).max(0.0);
    let size = room.min(hint.max).max(hint.min);
    let free = room - size;
    let round = |at: f64| if whole { round_half_up(at) } else { at };
    let at = match align {
        _ if free <= 0.0 => start + before,
        Align::Near => start + before,
        Align::Center => round(start + before + free / 2.0),
        Align::Far => round(end - after - size),
    };
    (at, size)
}

/// Where each of `tracks` starts and ends in `content` along an axis.
/// Room nobody can take is left at the end, unless the box `spread`s it.
fn lines(tracks: &[Track], spacing: f64, content: f64, spread: bool) -> Vec<(f64, f64)> {
    let used = tracks.iter().filter(|t| t.used).count();
    let most: f64 = tracks.iter().filter(|t| t.used).map(|t| t.max).sum::<f64>()
        + spacing * used.saturating_sub(1) as f64;
    let room = if spread { content } else { content.min(most) };
    let sizes = distribute(tracks, spacing, room);
    // Room shared out is shared in whole pixels, as Qt's layouts share it;
    // a line of children that keep their sizes is placed as they ask.
    let shared = tracks
        .iter()
        .zip(&sizes)
        .any(|(t, s)| t.used && (*s != t.pref || t.spanned));
    if shared {
        edges(tracks, &sizes, spacing)
    } else {
        let mut at = 0.0;
        tracks
            .iter()
            .zip(&sizes)
            .map(|(t, s)| {
                let line = (at, at + s);
                if t.used {
                    at += s + spacing;
                }
                line
            })
            .collect()
    }
}

/// The geometry of every child of a grid `width` by `height`: each axis
/// as a box's line, a child across the cells it spans.
fn compute_cells(plan: &Plan, width: f64, height: f64) -> Vec<(ObjectId, Geometry)> {
    let size = [width, height];
    let pad = plan.pad;
    let (lead, trail) = ([pad[0], pad[1]], [pad[2], pad[3]]);
    let content = |axis: usize| (size[axis] - lead[axis] - trail[axis]).max(0.0);
    let edges = [H, V].map(|axis| {
        lines(
            &plan.tracks[axis],
            plan.spacing[axis],
            content(axis),
            plan.spread,
        )
    });
    // From the first to the last track the child covers that has a size:
    // the others under a span take no room.
    let cover = |axis: usize, start: usize, len: usize| {
        let mut used = (start..start + len)
            .filter(|i| plan.tracks[axis].get(*i).is_some_and(|t| t.used))
            .filter_map(|i| edges[axis].get(i));
        let first = used.next().copied().unwrap_or((0.0, 0.0));
        let last = used.next_back().copied().unwrap_or(first);
        (first.0, last.1)
    };
    plan.cells
        .iter()
        .map(|c| {
            let mut g = [0.0; 4];
            for axis in [H, V] {
                let (start, len) = if axis == H {
                    (c.slot.column, c.slot.column_span)
                } else {
                    (c.slot.row, c.slot.row_span)
                };
                let (mut s0, mut s1) = cover(axis, start, len);
                let rtl = plan.rtl && axis == H;
                if rtl {
                    (s0, s1) = (content(H) - s1, content(H) - s0);
                }
                let margins = (c.margins[axis], c.margins[axis + 2]);
                let align = align_of(c.align, axis, rtl);
                let (at, length) = fit(s0, s1, margins, &c.hint[axis], align, plan.whole);
                g[axis] = lead[axis] + at;
                g[2 + axis] = length;
            }
            (c.item, g)
        })
        .collect()
}

/// The geometry of every child of a box `width` by `height`.
fn compute(plan: &Plan, width: f64, height: f64) -> Vec<(ObjectId, Geometry)> {
    let main = usize::from(plan.vertical);
    let cross = 1 - main;
    let size = [width, height];
    let pad = plan.pad;
    let (lead, trail) = ([pad[0], pad[1]], [pad[2], pad[3]]);
    let content = |axis: usize| (size[axis] - lead[axis] - trail[axis]).max(0.0);
    let lines = lines(
        &plan.tracks[main],
        plan.spacing[main],
        content(main),
        plan.spread,
    );
    let rtl = plan.rtl && main == H;
    plan.cells
        .iter()
        .map(|c| {
            let i = if main == H { c.slot.column } else { c.slot.row };
            let (mut s0, mut s1) = lines[i];
            if rtl {
                (s0, s1) = (content(H) - s1, content(H) - s0);
            }
            let m = |axis: usize| (c.margins[axis], c.margins[axis + 2]);
            let align = |axis: usize| align_of(c.align, axis, rtl);
            let (p_main, l_main) = fit(s0, s1, m(main), &c.hint[main], align(main), plan.whole);
            let (p_cross, l_cross) = fit(
                0.0,
                content(cross),
                m(cross),
                &c.hint[cross],
                align(cross),
                plan.whole,
            );
            let mut g = [0.0; 4];
            g[main] = lead[main] + p_main;
            g[cross] = lead[cross] + p_cross;
            g[2 + main] = l_main;
            g[2 + cross] = l_cross;
            (c.item, g)
        })
        .collect()
}

/// A box none of whose `shown` children has a `Layout`: each keeps its
/// size, so the box is a positioner, and places them as one does, in one
/// pass and keeping nothing of them. Gives whether its own size hints
/// changed, as measuring does.
fn line(
    e: &Engine,
    obj: ObjectId,
    children: &[ObjectId],
    shown: &[ObjectId],
) -> Result<bool, EngineError> {
    let vertical = vertical(e, obj);
    let main = usize::from(vertical);
    let cross = 1 - main;
    let pad = paddings(e, obj);
    let (lead, trail) = ([pad[0], pad[1]], [pad[2], pad[3]]);
    let spacing = num(e, obj, Arrangement::SPACING.index);
    let rtl = !vertical && num(e, obj, Arrangement::LAYOUT_DIRECTION.index) as i32 == RIGHT_TO_LEFT;
    // A child this box gave a size while it was a layout holds it: while it
    // still follows its implicit size, it is given that again, unrounded.
    let (sizes, given): (Vec<[f64; 2]>, Vec<[bool; 2]>) = shown
        .iter()
        .map(|c| {
            let record = given_to(e, *c);
            let mine = record.is_none_or(|g| g.by == obj);
            let had = record.filter(|_| mine).map_or([f64::NAN; 2], |g| g.at);
            let mut own = [
                num(e, *c, Item::WIDTH.index),
                num(e, *c, Item::HEIGHT.index),
            ];
            let mut gives = [f64::NAN; 2];
            for (axis, p) in [
                (H, Item::IMPLICIT_WIDTH.index),
                (V, Item::IMPLICIT_HEIGHT.index),
            ] {
                if !had[axis].is_nan() && follows(e, *c, axis, had[axis]) {
                    own[axis] = num(e, *c, p);
                    gives[axis] = own[axis];
                }
            }
            if mine {
                give(e, obj, *c, gives);
            }
            (own, gives.map(|v| !v.is_nan()))
        })
        .unzip();
    let room = (num(e, obj, Item::WIDTH.index) - pad[0] - pad[2]).max(0.0);
    // Everything the children's places follow from. The box's own width
    // only counts from the right.
    let mut inputs = rustc_hash::FxHasher::default();
    (vertical, rtl, shown.len()).hash(&mut inputs);
    for v in pad
        .into_iter()
        .chain([spacing, if rtl { room } else { 0.0 }])
    {
        v.to_bits().hash(&mut inputs);
    }
    let mut along = 0.0;
    let mut widest: f64 = 0.0;
    for (i, (c, s)) in shown.iter().zip(&sizes).enumerate() {
        if i > 0 {
            along += spacing;
        }
        (c, s[0].to_bits(), s[1].to_bits()).hash(&mut inputs);
        along += s[main];
        widest = widest.max(s[cross]);
    }
    let inputs = inputs.finish();
    if state(e, obj, |s| s.lined == Some(inputs))? {
        return Ok(false);
    }
    let mut extent = [0.0; 2];
    extent[main] = along;
    extent[cross] = widest;
    let fixed = |axis: usize| {
        let v = extent[axis] + lead[axis] + trail[axis];
        Total {
            min: v,
            pref: v,
            max: v,
        }
    };
    let hints = [fixed(H), fixed(V)];
    let (changed, runs) = state(e, obj, |s| {
        let changed = s.hints != hints;
        s.hints = hints;
        s.plan = None;
        s.lined = Some(inputs);
        s.seen.retain(|c, _| children.contains(c));
        if !s.placed.is_empty() {
            s.placed = Vec::new();
        }
        s.stale = false;
        s.check = false;
        s.arranged = None;
        s.runs += 1;
        (changed, s.runs)
    })?;
    show_implicit_size(e, obj, &hints)?;
    // A handler of that size may have laid the box out again: its least is
    // of what that pass measured.
    let least = state(e, obj, |s| s.hints)?;
    show_own_minimum(e, obj, &least)?;
    // A handler of the size just given may have laid the box out again,
    // from what its children are now: that pass placed them, and placing
    // them here from the sizes read before would undo it.
    if state(e, obj, |s| s.runs)? != runs {
        return Ok(changed);
    }
    let sides = [Item::WIDTH.index, Item::HEIGHT.index];
    let mut pass = crate::positioner::begin_pass(e, obj, transitions(e, obj));
    let done = e.batch(|| -> Result<(), EngineError> {
        let mut at = 0.0;
        for (i, ((c, s), given)) in shown.iter().zip(&sizes).zip(&given).enumerate() {
            let mut p = [0.0; 2];
            p[main] = if rtl { room - at - s[main] } else { at } + lead[main];
            p[cross] = lead[cross];
            at += s[main] + spacing;
            // Only a size the box gives is written: one it read is the
            // child's own, and may have moved on since through a binding
            // that followed what this pass wrote before it.
            for ((prop, v), given) in sides.iter().zip([s[0], s[1]]).zip(*given) {
                if given {
                    write_given_size(e, *c, *prop, Value::Real(v))?;
                }
            }
            crate::positioner::place_at(e, pass.as_mut(), *c, i, p, &|prop, v| {
                write_placed(e, *c, prop, Value::Real(v))
            })?;
        }
        Ok(())
    });
    crate::positioner::end_pass(e, obj, pass, |id| shown.contains(&id));
    done?;
    Ok(changed)
}
