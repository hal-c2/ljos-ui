//! `QtQuick.Layouts`: `RowLayout`, `ColumnLayout`, `GridLayout`,
//! `StackLayout` and the attached `Layout`.
//!
//! A layout sizes and places its children. Each child says what it can
//! take (a minimum, a preferred and a maximum size per axis, from the
//! `Layout.` attached properties and its implicit size); the layout hands
//! out its own size between them and takes its implicit size from them.
//!
//! Two steps, run as the layout completes and then in the polish pass (pipeline step 6):
//!
//! - **measure** turns the children into a [`Plan`] and the layout's own
//!   hints. It runs when an input changed, and climbs to the parent layout
//!   when the hints did.
//! - **arrange** shares the layout's size among the plan's rows and
//!   columns and writes the children's geometry. It runs when the plan or
//!   the layout's size changed, and goes down into child layouts.
//!
//! The rules were worked out by experiment with `qml6` (Qt 6.11) and are
//! pinned by `features/layouts/*.feature`.

mod arrangement;
mod distribute;
mod place;
mod proxy;

pub use arrangement::{Arrangement, BoxColumn, BoxRow, LjosBox, LjosGrid};
pub use proxy::LayoutItemProxy;

use std::collections::HashMap;
use std::rc::Rc;

use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, NodeId, ObjectId, PropIndex,
    Provenance, QtObject, Value, ljos_impl,
};

use crate::enums::{EnumTable, align, layout_direction};
use crate::item::{
    Item, is_a, is_unset, is_unset_tracked, num, write_computed, write_given_size,
    write_layout_implicit, write_placed,
};
use crate::mirroring::mirrored;
use crate::positioners::{self, flow};
use crate::repeater::Repeater;
use crate::tree::child_items;

use distribute::{Span, Total, Track, distribute, edges, round_half_up, total, tracks};
use place::{Slot, Want, place};

/// A span or a named cell beyond this is a mistake, not a layout.
const MAX_CELLS: f64 = 1024.0;

/// `Layout` (QtQuick.Layouts): the base of every layout, and the type
/// whose attached properties say how a child wants to be laid out.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Layouts",
    name = "Layout",
    extends = Item,
    attached = LayoutAttached,
    enums = layout_enums,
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
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        state(e, obj, |s| s.dirty = true)?;
        polish(e, obj)?;
        if in_one_being_made(e, obj) {
            return Ok(());
        }
        e.untrack(|| arrange_the_waiting(e, obj))
    }
}

/// `RowLayout` (QtQuick.Layouts).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Layouts", name = "RowLayout", extends = Layout)]
pub struct RowLayout {
    #[ljos(base)]
    pub layout: Layout,
    #[ljos(notify)]
    pub spacing: f64,
    /// [`crate::enums::layout_direction`].
    #[ljos(notify, enumeration = "Qt.LayoutDirection")]
    pub layout_direction: i32,
    #[ljos(notify)]
    pub uniform_cell_sizes: bool,
}

/// `ColumnLayout` (QtQuick.Layouts).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Layouts", name = "ColumnLayout", extends = Layout)]
pub struct ColumnLayout {
    #[ljos(base)]
    pub layout: Layout,
    #[ljos(notify)]
    pub spacing: f64,
    /// [`crate::enums::layout_direction`].
    #[ljos(notify, enumeration = "Qt.LayoutDirection")]
    pub layout_direction: i32,
    #[ljos(notify)]
    pub uniform_cell_sizes: bool,
}

/// `GridLayout` (QtQuick.Layouts).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Layouts",
    name = "GridLayout",
    extends = Layout,
    enums = grid_enums
)]
pub struct GridLayout {
    #[ljos(base)]
    pub layout: Layout,
    #[ljos(notify)]
    pub row_spacing: f64,
    #[ljos(notify)]
    pub column_spacing: f64,
    /// Below 1: no limit.
    #[ljos(notify)]
    pub rows: i32,
    /// Below 1: no limit.
    #[ljos(notify)]
    pub columns: i32,
    /// [`crate::positioners::flow`].
    #[ljos(notify, enumeration = "Flow")]
    pub flow: i32,
    /// [`crate::enums::layout_direction`].
    #[ljos(notify, enumeration = "Qt.LayoutDirection")]
    pub layout_direction: i32,
    #[ljos(notify)]
    pub uniform_cell_widths: bool,
    #[ljos(notify)]
    pub uniform_cell_heights: bool,
}

/// `StackLayout` (QtQuick.Layouts).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Layouts",
    name = "StackLayout",
    extends = Layout,
    attached = StackLayoutAttached
)]
pub struct StackLayout {
    #[ljos(base)]
    pub layout: Layout,
    /// The child that is shown; -1 while there is none.
    #[ljos(notify)]
    pub current_index: i32,
    #[ljos(notify, readonly)]
    pub count: i32,
}

/// What `StackLayout.` attaches to an item: its place among the pages of
/// the stack it is a child of.
#[derive(Debug, LjosObject)]
#[ljos(name = "StackLayoutAttached")]
pub struct StackLayoutAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// -1 for what is no page of a stack.
    #[ljos(notify, readonly)]
    pub index: i32,
    #[ljos(notify, readonly)]
    pub is_current_item: bool,
    /// The stack the item is a child of.
    #[ljos(notify, readonly, object = "StackLayout")]
    pub layout: Option<ObjectId>,
}

impl Default for StackLayoutAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            index: -1,
            is_current_item: false,
            layout: None,
        }
    }
}

/// Qt's default spacing between the cells of a layout.
const DEFAULT_SPACING: f64 = 5.0;

impl Default for RowLayout {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            spacing: DEFAULT_SPACING,
            layout_direction: layout_direction::LEFT_TO_RIGHT,
            uniform_cell_sizes: false,
        }
    }
}

impl Default for ColumnLayout {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            spacing: DEFAULT_SPACING,
            layout_direction: layout_direction::LEFT_TO_RIGHT,
            uniform_cell_sizes: false,
        }
    }
}

impl Default for GridLayout {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            row_spacing: DEFAULT_SPACING,
            column_spacing: DEFAULT_SPACING,
            rows: -1,
            columns: -1,
            flow: flow::LEFT_TO_RIGHT,
            layout_direction: layout_direction::LEFT_TO_RIGHT,
            uniform_cell_widths: false,
            uniform_cell_heights: false,
        }
    }
}

impl Default for StackLayout {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            current_index: -1,
            count: 0,
        }
    }
}

/// `Layout.SizePolicy`.
mod size_policy {
    pub const IMPLICIT: i32 = 1;
    pub const EXPLICIT: i32 = 2;
}

fn layout_enums() -> EnumTable {
    vec![(
        "SizePolicy",
        vec![
            ("SizePolicyImplicit", i64::from(size_policy::IMPLICIT)),
            ("SizePolicyExplicit", i64::from(size_policy::EXPLICIT)),
        ],
    )]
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

/// What a side margin of a cell is while it has no value of its own.
fn all_margins(engine: &Engine, attached: ObjectId, _side: PropIndex) -> Value {
    engine.read(attached, LayoutAttached::MARGINS.index)
}

/// `Layout.margins` written: a side never given a value reads it, and is
/// still never given one. A binding would make the side count as set, and
/// a Behavior's start is what gives the side a value of its own.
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

/// What `Layout.` attaches to a child of a layout.
///
/// A property counts only once it was given a value: until then the
/// layout uses the child's own sizes, and a layout inside a layout fills.
#[derive(Debug, LjosObject)]
#[ljos(name = "LayoutAttached", enums = layout_enums)]
pub struct LayoutAttached {
    #[ljos(base)]
    pub object: QtObject,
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
    /// [`crate::enums::align`] flags.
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
    /// Kept and read back, with no effect: Qt's layouts let a control that
    /// asks for `SizePolicyImplicit` fill by the policy of its type, which
    /// Ljós's types do not have.
    #[ljos(notify, enumeration = "SizePolicy")]
    pub use_default_size_policy: i32,
    #[ljos(skip)]
    proxy: proxy::ProxyAttachedState,
}

impl Default for LayoutAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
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
            use_default_size_policy: size_policy::EXPLICIT,
            proxy: proxy::ProxyAttachedState::default(),
        }
    }
}

fn attacher() -> MetaRef {
    MetaRef::Static(Layout::static_meta())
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

/// Reads everything a child said. Inside an effect this is also what makes
/// the layout follow each of the properties.
fn read_attached(e: &Engine, child: ObjectId) -> Attached {
    if is_a::<LayoutItemProxy>(e, child) {
        return proxy::read_proxy_attached(e, child);
    }
    let Some(a) = e.existing_attached_object(child, &attacher()) else {
        return Attached::default();
    };
    // Whether it is set is read as the value is: a value given later that
    // equals the default changes what the layout does, not what is read.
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

/// Whether the author gave `p` of the attached object `a` a value. A
/// layout's `minimumWidth` and `minimumHeight` hold what its children
/// need until then ([`show_own_minimum`]): the toolkit's, not given.
fn given_tracked(e: &Engine, a: ObjectId, p: PropIndex) -> bool {
    matches!(
        e.provenance_tracked(a, p),
        Some(Provenance::Assigned | Provenance::Bound | Provenance::Animated)
    )
}

/// A layout that was given no `Layout.minimumWidth` or `minimumHeight`
/// reads the least its children take, as in Qt: a sibling sized from it
/// fits.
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

/// The four layouts, and `Ljos.Layout`'s one arrangement: a line, or a
/// grid of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Row,
    Column,
    Grid,
    Stack,
    Box,
    Cells,
}

impl Kind {
    /// Whether children are sized by the one rule: a child keeps its own
    /// size along an axis it says nothing about through `Layout`.
    fn one_rule(self) -> bool {
        matches!(self, Kind::Box | Kind::Cells)
    }
}

fn kind(engine: &Engine, obj: ObjectId) -> Option<Kind> {
    if !is_a::<Layout>(engine, obj) {
        None
    } else if is_a::<RowLayout>(engine, obj) {
        Some(Kind::Row)
    } else if is_a::<ColumnLayout>(engine, obj) {
        Some(Kind::Column)
    } else if is_a::<GridLayout>(engine, obj) {
        Some(Kind::Grid)
    } else if is_a::<StackLayout>(engine, obj) {
        Some(Kind::Stack)
    } else if is_a::<LjosGrid>(engine, obj) {
        Some(Kind::Cells)
    } else if is_a::<Arrangement>(engine, obj) {
        Some(Kind::Box)
    } else {
        None
    }
}

/// The sizes a child can take along one axis, as the layout sees them: a
/// child that does not fill has all three alike.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hint {
    min: f64,
    pref: f64,
    max: f64,
    stretch: i32,
}

/// One child with a place in the layout.
#[derive(Clone, Debug, PartialEq)]
struct Cell {
    item: ObjectId,
    slot: Slot,
    hint: [Hint; 2],
    /// Left, top, right, bottom.
    margins: [f64; 4],
    align: i32,
    /// A layout itself: arranged right after it got its size.
    layout: bool,
    /// Along each axis, whether the size is the child's own: a box reads
    /// it and never writes it ([`arrangement`]'s rule). What it read may be
    /// gone by the time it arranges: a sibling it measured after this child
    /// grew, and a binding on this child's size followed it.
    keeps: [bool; 2],
}

/// Everything arranging needs, worked out by measuring. Two equal plans
/// arrange alike in the same size.
#[derive(Debug, PartialEq)]
struct Plan {
    kind: Kind,
    cells: Vec<Cell>,
    /// Columns, then rows.
    tracks: [Vec<Track>; 2],
    spacing: [f64; 2],
    /// Right to left: `layoutDirection`, the other way round when mirrored.
    rtl: bool,
    /// A stack's `currentIndex`.
    current: i64,
    /// A box's: one under another.
    vertical: bool,
    /// A box's padding: left, top, right, bottom.
    pad: [f64; 4],
    /// A box's `spread`: room no child takes is shared out, not left over.
    spread: bool,
    /// A child centred or at the far end of its room sits at a whole pixel,
    /// as in Qt's layouts; in a grid none of whose children has a `Layout`
    /// it sits at the fraction, as in Qt's `Grid` positioner.
    whole: bool,
}

/// X, y, width and height of a child.
type Geometry = [f64; 4];

/// What a layout remembers between polishes.
#[derive(Debug, Default)]
struct State {
    /// An input changed since the last measure.
    dirty: bool,
    /// The effect of the scene that shows it, which reads the inputs
    /// ([`read_inputs`]). None, or one that is gone, when no scene does:
    /// then nothing sets `dirty`.
    follower: Option<NodeId>,
    /// The width and height every child had when the layout first saw it:
    /// its preferred size while it has no implicit one. Qt reads the size
    /// once too, as the layout then owns it.
    seen: HashMap<ObjectId, [f64; 2]>,
    plan: Option<Rc<Plan>>,
    /// What a box that last placed its children as a positioner, with no
    /// plan, placed them from ([`arrangement::line`]): the same again is
    /// nothing to do.
    lined: Option<u64>,
    /// The layout's own smallest, preferred and largest size.
    hints: [Total; 2],
    /// The implicit width and height the layout last gave itself.
    shown: Option<[f64; 2]>,
    /// The plan changed since it was last arranged.
    stale: bool,
    /// Measured again since the children were last looked at: one of them
    /// may have left the place it was given.
    check: bool,
    /// The size the plan was last arranged in.
    arranged: Option<(f64, f64)>,
    placed: Vec<(ObjectId, Geometry)>,
    runs: u64,
    /// Where an arrangement with transitions last put its children.
    moves: crate::positioners::Moves,
}

impl State {
    /// Whether it last placed its children as a positioner does: it is one
    /// of Ljós's arrangements, and none of them has a `Layout`.
    fn positions(&self) -> bool {
        self.lined.is_some()
            || self
                .plan
                .as_deref()
                .is_some_and(|p| p.kind.one_rule() && !p.whole)
    }
}

/// The size a box last gave a child along each axis the child said nothing
/// about, while it followed its implicit size (`NaN` where it gave none):
/// giving it ends the following, and the size stays the child's implicit
/// one while it holds ([`arrangement::follows`]). It is kept with the
/// child, not the box: moved to another box that is a layout, the child
/// still follows its implicit size, as in Qt's layouts, even after a while
/// in an item that arranges nothing.
#[derive(Clone, Copy)]
pub(super) struct Given {
    /// The box that gave it.
    pub(super) by: ObjectId,
    pub(super) at: [f64; 2],
}

#[derive(Default)]
struct GivenSizes {
    sizes: std::cell::RefCell<HashMap<ObjectId, Given>>,
    watched: std::cell::Cell<bool>,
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

/// What a box last gave `c` for following its implicit size.
pub(super) fn given_to(e: &Engine, c: ObjectId) -> Option<Given> {
    given_sizes(e).sizes.borrow().get(&c).copied()
}

/// Records that the box `by` gave `c` the sizes `at` (`NaN` where it gave
/// none): none at all forgets the child.
pub(super) fn give(e: &Engine, by: ObjectId, c: ObjectId, at: [f64; 2]) {
    let given = given_sizes(e);
    let mut sizes = given.sizes.borrow_mut();
    if at.iter().any(|v| !v.is_nan()) {
        sizes.insert(c, Given { by, at });
    } else {
        sizes.remove(&c);
    }
}

/// What a box gave `c`: only if it was `by`, when `own`.
fn given_by(e: &Engine, by: ObjectId, c: ObjectId, own: bool) -> Option<Given> {
    given_to(e, c).filter(|g| !own || g.by == by)
}

fn given_at(e: &Engine, c: ObjectId) -> [f64; 2] {
    given_to(e, c).map_or([f64::NAN; 2], |g| g.at)
}

fn state<R>(
    engine: &Engine,
    obj: ObjectId,
    f: impl FnOnce(&mut State) -> R,
) -> Result<R, EngineError> {
    engine.with_mut(obj, |l: &mut Layout| f(&mut l.state))
}

/// How many times the layout shared out its size among its children. For
/// tests and tools: an idle scene never adds to it.
pub fn layout_runs(engine: &Engine, obj: ObjectId) -> u64 {
    state(engine, obj, |s| s.runs).unwrap_or(0)
}

/// Whether the scene polishes a type through this module: a layout, or
/// one of the positioners the scene has no kind of its own for. Asked of
/// the type, once (the scene's item class), not of each item.
pub(crate) fn managed_type(m: &ljos_engine::MetaObject) -> bool {
    let layout = m.is::<Layout>()
        && (m.is::<RowLayout>()
            || m.is::<ColumnLayout>()
            || m.is::<GridLayout>()
            || m.is::<StackLayout>()
            || m.is::<Arrangement>());
    layout || m.is::<positioners::Grid>() || m.is::<positioners::Flow>()
}

/// Whether `c`, a child of a stack, is one of its pages: a Repeater is
/// not, and a window goes by its own say.
fn is_page(e: &Engine, c: ObjectId) -> bool {
    e.is_alive(c) && !is_a::<Repeater>(e, c) && !crate::item::is_window(e, c)
}

/// The stack `item` is a child of (tracked).
fn stack_of(e: &Engine, item: ObjectId) -> Option<ObjectId> {
    e.visual_parent(item)
        .filter(|parent| is_a::<StackLayout>(e, *parent))
}

/// Binds what `StackLayout.` tells of `item`.
fn bind_page(e: &Engine, item: ObjectId, att: ObjectId) -> Result<(), EngineError> {
    e.bind_initial(att, StackLayoutAttached::LAYOUT.index, move |e| {
        stack_of(e, item).map_or(Value::Null, Value::Object)
    })?;
    e.bind_initial(att, StackLayoutAttached::INDEX.index, move |e| {
        let at = stack_of(e, item).and_then(|stack| {
            child_items(e, stack)
                .into_iter()
                .filter(|c| is_page(e, *c))
                .position(|c| c == item)
        });
        Value::Int(at.map_or(-1, |at| at as i32))
    })?;
    e.bind_initial(att, StackLayoutAttached::IS_CURRENT_ITEM.index, move |e| {
        let at = num(e, att, StackLayoutAttached::INDEX.index);
        let current = stack_of(e, item).map(|s| num(e, s, StackLayout::CURRENT_INDEX.index));
        Value::Bool(at >= 0.0 && current == Some(at))
    })
}

/// A child that gets its `Layout` object after its layout was measured
/// makes the layout measure again.
pub(crate) fn register(engine: &Engine) {
    engine.on_attached_created_of::<StackLayoutAttached>(|e, item, att| {
        if crate::item::is_item(e, item)
            && let Err(err) = bind_page(e, item, att)
        {
            e.log(
                ljos_engine::LogLevel::Warning,
                "qml.layouts",
                format!("cannot follow the stack of a page: {err}"),
            );
        }
        true
    });
    engine.on_attached_created_of::<LayoutAttached>(|e, item, att| {
        proxy::setup_proxy_attached(e, item, att);
        if kind(e, item).is_some()
            && let Ok(hints) = state(e, item, |s| s.hints)
        {
            let _ = show_own_minimum(e, item, &hints);
        }
        if let Some(parent) = e.untrack(|| e.visual_parent(item))
            && kind(e, parent).is_some()
        {
            // Not worth a warning: the layout then sees the object the
            // next time anything else changes.
            let _ = e.notify(parent, Item::CHILDREN.index);
        }
        true
    });
}

/// Reads every input of a layout. The scene calls it inside an effect, so
/// this is also the dependency list that schedules polish.
pub(crate) fn read_inputs(e: &Engine, obj: ObjectId) {
    if let Some(which) = positioners::which(e, obj) {
        positioners::track(e, obj, which);
        return;
    }
    let Some(kind) = kind(e, obj) else {
        return;
    };
    // The effect runs when an input changed, and only then.
    let _ = state(e, obj, |s| s.dirty = true);
    for p in own_props(kind) {
        e.read(obj, *p);
    }
    if kind == Kind::Box {
        arrangement::vertical(e, obj);
    }
    e.read(obj, Item::VISIBLE.index);
    let rtl = mirrored(e, obj);
    // A box none of whose children has a `Layout` places them as a
    // positioner does, wherever its edges are; but from its right edge
    // when it runs right to left. Reading its size otherwise would polish
    // it again for the implicit size it just gave itself.
    let mut sized = kind != Kind::Box
        || (rtl
            != (num(e, obj, Arrangement::LAYOUT_DIRECTION.index) as i32
                == layout_direction::RIGHT_TO_LEFT));
    for c in child_items(e, obj) {
        // A stack shows and hides its children itself.
        if kind != Kind::Stack {
            e.read(c, Item::VISIBLE.index);
        }
        // Not the child's width and height: the layout sets them. A box
        // sets them only along an axis the child asks it to.
        e.read(c, Item::IMPLICIT_WIDTH.index);
        e.read(c, Item::IMPLICIT_HEIGHT.index);
        let a = read_attached(e, c);
        if kind.one_rule() {
            sized |= e.existing_attached_object(c, &attacher()).is_some();
            for (axis, p) in [(H, Item::WIDTH.index), (V, Item::HEIGHT.index)] {
                if !arrangement::managed(&a, axis) {
                    e.read(c, p);
                }
            }
        }
    }
    if sized {
        e.read(obj, Item::WIDTH.index);
        e.read(obj, Item::HEIGHT.index);
    }
}

fn own_props(kind: Kind) -> &'static [PropIndex] {
    use std::sync::OnceLock;
    static PROPS: OnceLock<[Vec<PropIndex>; 6]> = OnceLock::new();
    let all = PROPS.get_or_init(|| {
        [
            vec![
                RowLayout::SPACING.index,
                RowLayout::LAYOUT_DIRECTION.index,
                RowLayout::UNIFORM_CELL_SIZES.index,
            ],
            vec![
                ColumnLayout::SPACING.index,
                ColumnLayout::LAYOUT_DIRECTION.index,
                ColumnLayout::UNIFORM_CELL_SIZES.index,
            ],
            vec![
                GridLayout::ROW_SPACING.index,
                GridLayout::COLUMN_SPACING.index,
                GridLayout::ROWS.index,
                GridLayout::COLUMNS.index,
                GridLayout::FLOW.index,
                GridLayout::LAYOUT_DIRECTION.index,
                GridLayout::UNIFORM_CELL_WIDTHS.index,
                GridLayout::UNIFORM_CELL_HEIGHTS.index,
            ],
            vec![StackLayout::CURRENT_INDEX.index],
            arrangement::own_props().to_vec(),
            arrangement::own_props()
                .into_iter()
                .chain(arrangement::grid_props())
                .collect(),
        ]
    });
    match kind {
        Kind::Row => &all[0],
        Kind::Column => &all[1],
        Kind::Grid => &all[2],
        Kind::Stack => &all[3],
        Kind::Box => &all[4],
        Kind::Cells => &all[5],
    }
}

/// Notes the effect by which a scene follows what the positioner or layout
/// `obj` lays out by. Nothing for what is neither.
pub(crate) fn followed_by(e: &Engine, obj: ObjectId, effect: NodeId) {
    if let Some(which) = positioners::which(e, obj) {
        positioners::followed_by(e, obj, which, effect);
    } else if kind(e, obj).is_some() {
        let _ = state(e, obj, |s| s.follower = Some(effect));
    }
}

/// Lays out now a positioner or layout nested in one asked to lay out
/// (`forceLayout()`) if a change reached it since it last did, or may have
/// while no scene follows it, so that the one asked measures it at its new
/// size, not the one it had ([`crate::tree::children_up_to_date`]). A
/// frozen one waits for the thaw, as its effects do.
pub(crate) fn lay_out_if_due(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    if let Some(which) = positioners::which(e, obj) {
        if positioners::due(e, obj, which) && !e.is_frozen(obj) {
            return positioners::lay_out_now(e, obj, which);
        }
        return Ok(());
    }
    if kind(e, obj).is_none() || e.is_frozen(obj) {
        return Ok(());
    }
    let follower = state(e, obj, |s| s.follower)?;
    let followed = follower.is_some_and(|n| e.graph().is_alive(n));
    let due = state(e, obj, |s| {
        s.dirty |= !followed;
        s.dirty
    })?;
    if due { polish(e, obj) } else { Ok(()) }
}

/// Lays out a layout, or positions the children of a `Grid` or `Flow`.
pub(crate) fn polish(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    if let Some(which) = positioners::which(engine, obj) {
        return positioners::polish(engine, obj, which);
    }
    let Some(kind) = kind(engine, obj) else {
        return Ok(());
    };
    engine.untrack(|| polish_layout(engine, obj, kind))
}

/// Whether it is in a layout still being made. That one measures its
/// children once they and it have completed: before that, a child after
/// this one has no size to read yet, and the layout would keep the 0 it saw.
fn in_one_being_made(e: &Engine, obj: ObjectId) -> bool {
    e.visual_parent(obj).is_some_and(|parent| {
        kind(e, parent).is_some()
            && e.flags(parent)
                .is_some_and(|f| !f.contains(ljos_engine::ObjectFlags::COMPLETED))
    })
}

/// Arranges the layouts in a layout just made that waited for it and that
/// it gave no cell (a hidden one): they still place their children.
fn arrange_the_waiting(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    for c in child_items(e, obj) {
        if !e.is_alive(c) || kind(e, c).is_none() {
            continue;
        }
        if state(e, c, |s| s.plan.is_some() && s.arranged.is_none())? {
            arrange(e, c)?;
        }
        arrange_the_waiting(e, c)?;
    }
    Ok(())
}

fn polish_layout(e: &Engine, obj: ObjectId, kind: Kind) -> Result<(), EngineError> {
    let changed = measure(e, obj, kind)?;
    if in_one_being_made(e, obj) {
        // It gives this one its size, and arranges it then.
        return Ok(());
    }
    if changed
        && let Some(parent) = e.visual_parent(obj)
        && let Some(parent_kind) = self::kind(e, parent)
    {
        // What this layout can take changed, so the parent has to share
        // its size out again; it arranges this layout when it has.
        let follower = state(e, parent, |s| {
            s.dirty = true;
            s.follower
        })?;
        if !e.is_frozen(parent) {
            polish_layout(e, parent, parent_kind)?;
        } else if let Some(n) = follower {
            // A frozen one (a covered page's, while this layout is another
            // owner's) waits for the thaw. Its effect is made due, as it
            // reads no smallest or largest size of a layout in it. One that
            // is gone was told of nothing: the next scene lays it out.
            let _ = e.graph().refresh(n);
        }
    }
    // Still to do when there is no parent layout, when the parent saw no
    // reason to arrange, and when this layout is hidden and so has no
    // cell in the parent: a hidden layout still places its children.
    arrange(e, obj)
}

/// The own settings a plan is made from.
struct Settings {
    spacing: [f64; 2],
    uniform: [bool; 2],
    direction: Option<PropIndex>,
}

fn settings(e: &Engine, obj: ObjectId, kind: Kind) -> Settings {
    let flag = |p: PropIndex| e.read(obj, p).to_boolean();
    match kind {
        Kind::Row => Settings {
            spacing: [num(e, obj, RowLayout::SPACING.index), 0.0],
            uniform: [flag(RowLayout::UNIFORM_CELL_SIZES.index), false],
            direction: Some(RowLayout::LAYOUT_DIRECTION.index),
        },
        Kind::Column => Settings {
            spacing: [0.0, num(e, obj, ColumnLayout::SPACING.index)],
            uniform: [false, flag(ColumnLayout::UNIFORM_CELL_SIZES.index)],
            direction: Some(ColumnLayout::LAYOUT_DIRECTION.index),
        },
        Kind::Grid => Settings {
            spacing: [
                num(e, obj, GridLayout::COLUMN_SPACING.index),
                num(e, obj, GridLayout::ROW_SPACING.index),
            ],
            uniform: [
                flag(GridLayout::UNIFORM_CELL_WIDTHS.index),
                flag(GridLayout::UNIFORM_CELL_HEIGHTS.index),
            ],
            direction: Some(GridLayout::LAYOUT_DIRECTION.index),
        },
        Kind::Stack => Settings {
            spacing: [0.0; 2],
            uniform: [false; 2],
            direction: None,
        },
        Kind::Cells => Settings {
            spacing: arrangement::grid_spacing(e, obj),
            uniform: [false; 2],
            direction: Some(Arrangement::LAYOUT_DIRECTION.index),
        },
        Kind::Box => {
            let spacing = num(e, obj, Arrangement::SPACING.index);
            if arrangement::vertical(e, obj) {
                Settings {
                    spacing: [0.0, spacing],
                    uniform: [false; 2],
                    direction: None,
                }
            } else {
                Settings {
                    spacing: [spacing, 0.0],
                    uniform: [false; 2],
                    direction: Some(Arrangement::LAYOUT_DIRECTION.index),
                }
            }
        }
    }
}

/// What one child can take along one axis.
///
/// Preferred: `Layout.preferredWidth`, else the implicit width rounded up,
/// else the width the child had when the layout first saw it. The maximum
/// wins over the minimum, and both bound the preferred size. A nested
/// layout's maximum is its children's unless told; a told minimum or
/// preferred size raises it. A child that does not fill is as large as
/// it prefers, no more and no less.
fn hint(a: &Attached, axis: usize, implicit: f64, seen: f64, own: Option<Total>) -> Hint {
    let from_implicit = || {
        let v = implicit.ceil();
        if v > 0.0 { v } else { seen }
    };
    let pref = a.pref[axis].unwrap_or_else(from_implicit);
    // A layout is as small and as large as its own children let it be,
    // and fills unless told not to. A size it is told to take, smallest
    // or preferred, raises the largest its children allow; only a
    // maximum it is told caps it.
    let max = a.max[axis].unwrap_or_else(|| {
        let told = a.min[axis].unwrap_or(0.0).max(a.pref[axis].unwrap_or(0.0));
        own.map_or(f64::INFINITY, |t| t.max.max(told))
    });
    let min = a.min[axis].unwrap_or(own.map_or(0.0, |t| t.min)).min(max);
    let pref = pref.clamp(min, max);
    if a.fill[axis].unwrap_or(own.is_some()) {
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

/// Works out the plan and the layout's own hints, if an input changed.
/// Says whether the hints did: then the parent layout has to know.
fn measure(e: &Engine, obj: ObjectId, kind: Kind) -> Result<bool, EngineError> {
    let (dirty, planned) = state(e, obj, |s| {
        (
            std::mem::take(&mut s.dirty),
            s.plan.is_some() || s.lined.is_some(),
        )
    })?;
    if !dirty && planned {
        return Ok(false);
    }
    let children: Vec<ObjectId> = child_items(e, obj)
        .into_iter()
        .filter(|c| e.is_alive(*c) && !is_a::<Repeater>(e, *c))
        // A window goes by its own say, and is no page to show.
        .filter(|c| kind != Kind::Stack || !crate::item::is_window(e, *c))
        .collect();
    let shown: Vec<ObjectId> = if kind == Kind::Stack {
        children.clone()
    } else {
        let visible = positioners::takes_room(e, &children);
        let visible: Vec<ObjectId> = children
            .iter()
            .zip(visible)
            .filter_map(|(c, v)| v.then_some(*c))
            .collect();
        // A child left out has no `Layout`, so whether the box is a
        // positioner is known first. A positioner keeps the size another box
        // gave a child, and reads only what it gave itself.
        let lined = kind == Kind::Box
            && visible
                .iter()
                .all(|c| e.existing_attached_object(*c, &attacher()).is_none());
        let mut left = Vec::new();
        let shown = visible
            .into_iter()
            .filter(|c| {
                let had = given_by(e, obj, *c, lined).map_or([f64::NAN; 2], |g| g.at);
                let skipped = kind.one_rule() && arrangement::skipped(e, *c, had);
                if skipped {
                    left.push(*c);
                }
                !skipped
            })
            .collect();
        // One left out holds no size the box gave it for following its
        // implicit size: it is given that size, which is 0 along one axis,
        // so that it is not drawn at the size it had where the others now
        // are, and still follows it to come back.
        let gives = left_out_sizes(e, obj, &left, lined);
        e.batch(|| -> Result<(), EngineError> {
            for (c, p, v) in gives {
                write_given_size(e, c, p, Value::Real(v))?;
            }
            Ok(())
        })?;
        shown
    };
    if kind == Kind::Box
        && shown
            .iter()
            .all(|c| e.existing_attached_object(*c, &attacher()).is_none())
    {
        return arrangement::line(e, obj, &children, &shown);
    }
    let mut seen = state(e, obj, |s| std::mem::take(&mut s.seen))?;
    seen.retain(|c, _| children.contains(c));
    // A box that measures is a layout: it rounds an implicit size up as
    // Qt's layouts do. One whose children have no `Layout` was a positioner,
    // and placed them at their sizes ([`arrangement::line`]).
    let round = kind.one_rule()
        && shown
            .iter()
            .any(|c| e.existing_attached_object(*c, &attacher()).is_some());

    let set = settings(e, obj, kind);
    let item_alignment = if kind == Kind::Cells {
        arrangement::item_alignment(e, obj)
    } else {
        0
    };
    let mut cells = Vec::with_capacity(shown.len());
    let mut wants = Vec::with_capacity(shown.len());
    for c in &shown {
        let had = given_at(e, *c);
        let follows =
            [H, V].map(|axis| kind.one_rule() && arrangement::follows(e, *c, axis, had[axis]));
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
        let child_kind = self::kind(e, *c);
        let own = match child_kind {
            Some(k) => {
                // A frozen one (a covered page's) stays as it was planned:
                // its own effect or its own polish brings what reached it,
                // and tells this one if its size changed.
                let planned = state(e, *c, |s| s.plan.is_some() || s.lined.is_some())?;
                if !planned || !e.is_frozen(*c) {
                    measure(e, *c, k)?;
                }
                // One of Ljós's that only places its children is an item
                // like any other to Qt's layouts and to a stack, as Qt's
                // positioners are: it is given the size it is told to fill.
                state(e, *c, |s| {
                    (kind.one_rule() || !s.positions()).then_some(s.hints)
                })?
            }
            None => None,
        };
        let a = read_attached(e, *c);
        // A stack's pages fill it unless told not to.
        let a = if kind == Kind::Stack {
            Attached {
                fill: [a.fill[H].or(Some(true)), a.fill[V].or(Some(true))],
                ..a
            }
        } else {
            a
        };
        let implicit = [
            num(e, *c, Item::IMPLICIT_WIDTH.index),
            num(e, *c, Item::IMPLICIT_HEIGHT.index),
        ];
        cells.push(Cell {
            item: *c,
            slot: Slot {
                row: 0,
                column: 0,
                row_span: 1,
                column_span: 1,
            },
            hint: if kind.one_rule() {
                let implicit = if round {
                    implicit.map(arrangement::whole)
                } else {
                    implicit
                };
                let current = [(H, Item::WIDTH.index), (V, Item::HEIGHT.index)].map(|(axis, p)| {
                    if follows[axis] {
                        implicit[axis]
                    } else {
                        num(e, *c, p)
                    }
                });
                let gives = [H, V].map(|axis| {
                    if follows[axis] && !arrangement::managed(&a, axis) {
                        current[axis]
                    } else {
                        f64::NAN
                    }
                });
                give(e, obj, *c, gives);
                [H, V].map(|axis| {
                    arrangement::hint(
                        &a,
                        axis,
                        current[axis],
                        first[axis],
                        implicit[axis],
                        own.map(|t| t[axis].min),
                    )
                })
            } else {
                [
                    hint(&a, H, implicit[H], first[H], own.map(|t| t[H])),
                    hint(&a, V, implicit[V], first[V], own.map(|t| t[V])),
                ]
            },
            margins: a.margins,
            align: arrangement::aligned_in_cell(a.align, item_alignment),
            layout: child_kind.is_some(),
            keeps: [H, V]
                .map(|axis| kind.one_rule() && !follows[axis] && !arrangement::managed(&a, axis)),
        });
        wants.push(Want {
            row: a.row,
            column: a.column,
            row_span: a.row_span,
            column_span: a.column_span,
        });
    }
    state(e, obj, |s| s.seen = seen)?;

    match kind {
        Kind::Row => {
            for (i, c) in cells.iter_mut().enumerate() {
                c.slot.column = i;
            }
        }
        Kind::Column => {
            for (i, c) in cells.iter_mut().enumerate() {
                c.slot.row = i;
            }
        }
        Kind::Grid => {
            let limit = |p: PropIndex| usize::try_from(num(e, obj, p) as i64).ok();
            let top_to_bottom = num(e, obj, GridLayout::FLOW.index) as i32 == flow::TOP_TO_BOTTOM;
            let slots = place(
                &wants,
                limit(GridLayout::ROWS.index),
                limit(GridLayout::COLUMNS.index),
                top_to_bottom,
            );
            for (c, slot) in cells.iter_mut().zip(slots) {
                c.slot = slot;
            }
        }
        Kind::Cells => {
            let (rows, columns, top_to_bottom) = arrangement::grid_limits(e, obj, wants.len());
            for (c, slot) in cells
                .iter_mut()
                .zip(place(&wants, rows, columns, top_to_bottom))
            {
                c.slot = slot;
            }
        }
        Kind::Stack => {}
        Kind::Box => {
            let vertical = arrangement::vertical(e, obj);
            for (i, c) in cells.iter_mut().enumerate() {
                if vertical {
                    c.slot.row = i;
                } else {
                    c.slot.column = i;
                }
            }
        }
    }

    // Qt 6.11: a GridLayout's row is as tall as its children's hints rounded
    // up to a whole pixel (a child 20.4 tall keeps 20.4, the next row starts
    // at 21), so a row after shares that meet at whole pixels never overlaps
    // the one above. Ljós's own boxes and grids never round a size the
    // author gives.
    let whole_hints = kind == Kind::Grid;
    let boxed = |c: &Cell, axis: usize| {
        let m = c.margins[axis] + c.margins[axis + 2];
        let h = c.hint[axis];
        let (min, pref, max) = (h.min + m, h.pref + m, h.max + m);
        if whole_hints {
            (min.ceil(), pref.ceil(), max.ceil())
        } else {
            (min, pref, max)
        }
    };
    let (plan_tracks, hints) = if kind == Kind::Stack {
        // As large as its largest page wants, and as large as it gets.
        let of = |axis: usize| {
            let mut t = Total {
                min: 0.0,
                pref: 0.0,
                max: f64::INFINITY,
            };
            for c in &cells {
                let (min, pref, _) = boxed(c, axis);
                t.min = t.min.max(min);
                t.pref = t.pref.max(pref);
            }
            t
        };
        ([Vec::new(), Vec::new()], [of(H), of(V)])
    } else {
        // Qt's layouts keep a child's fraction of a pixel but give it a
        // cell of whole pixels, so what comes after starts on a whole pixel
        // (#1318). A box keeps the sizes its author gives.
        let whole = matches!(kind, Kind::Row | Kind::Column | Kind::Grid);
        let axis = |axis: usize| {
            let spans: Vec<Span> = cells
                .iter()
                .map(|c| {
                    let (min, pref, max) = boxed(c, axis);
                    let (min, pref, max) = if whole {
                        whole_cell(min, pref, max)
                    } else {
                        (min, pref, max)
                    };
                    let (start, len) = if axis == H {
                        (c.slot.column, c.slot.column_span)
                    } else {
                        (c.slot.row, c.slot.row_span)
                    };
                    Span {
                        start,
                        len,
                        min,
                        pref,
                        max,
                        stretch: c.hint[axis].stretch,
                    }
                })
                .collect();
            let count = spans.iter().map(|s| s.start + s.len).max().unwrap_or(0);
            tracks(count, &spans, set.spacing[axis], set.uniform[axis])
        };
        let t = [axis(H), axis(V)];
        let hints = [total(&t[H], set.spacing[H]), total(&t[V], set.spacing[V])];
        (t, hints)
    };
    let (vertical, pad) = match kind {
        Kind::Box => (arrangement::vertical(e, obj), arrangement::paddings(e, obj)),
        Kind::Cells => (false, arrangement::paddings(e, obj)),
        _ => (false, [0.0; 4]),
    };
    let spread = matches!(kind, Kind::Box | Kind::Cells)
        && e.read(obj, Arrangement::SPREAD.index).to_boolean();
    let hints = if kind.one_rule() {
        arrangement::with_padding(hints, pad)
    } else {
        hints
    };

    let mut current = -1;
    if kind == Kind::Stack {
        let count = i32::try_from(cells.len()).unwrap_or(i32::MAX);
        write_computed(e, obj, StackLayout::COUNT.index, Value::Int(count))?;
        // The first page shows by itself; after that the index is the
        // user's.
        if count > 0 && is_unset(e, obj, StackLayout::CURRENT_INDEX.index) {
            write_computed(e, obj, StackLayout::CURRENT_INDEX.index, Value::Int(0))?;
        }
        current = num(e, obj, StackLayout::CURRENT_INDEX.index) as i64;
    }
    let rtl = set.direction.is_some_and(|p| {
        (num(e, obj, p) as i32 == layout_direction::RIGHT_TO_LEFT) != mirrored(e, obj)
    });
    let plan = Rc::new(Plan {
        kind,
        cells,
        tracks: plan_tracks,
        spacing: set.spacing,
        rtl,
        current,
        vertical,
        pad,
        spread,
        whole: round,
    });
    let changed = state(e, obj, |s| {
        let positioned = s.positions();
        if s.plan.as_deref() != Some(&*plan) {
            s.stale = true;
            s.plan = Some(plan);
        }
        s.lined = None;
        s.check = true;
        let changed = s.hints != hints || s.positions() != positioned;
        s.hints = hints;
        changed
    })?;
    show_implicit_size(e, obj, &hints)?;
    // A handler of that size may have laid the layout out again: its least is
    // of what that pass measured.
    let least = state(e, obj, |s| s.hints)?;
    show_own_minimum(e, obj, &least)?;
    Ok(changed)
}

/// Gives the layout `obj` the implicit size along each axis whose preferred
/// size changed since it last gave one. As in Qt, a binding the program put
/// on the implicit size gives the value until the content asks for another:
/// measuring again because the binding changed leaves its value
/// (features/layouts/implicit-size-binding.feature).
///
/// Both are given before anyone hears of either, as Qt gives an item its
/// implicit size: a handler of the width that lays the layout out again
/// gives its newer height after this one, never before it, and what is
/// recorded as given stays what the layout shows.
pub(super) fn show_implicit_size(
    e: &Engine,
    obj: ObjectId,
    hints: &[Total; 2],
) -> Result<(), EngineError> {
    let pref = [hints[H].pref, hints[V].pref];
    let before = state(e, obj, |s| s.shown.replace(pref))?;
    e.batch(|| {
        for (axis, p) in [
            (H, Item::IMPLICIT_WIDTH.index),
            (V, Item::IMPLICIT_HEIGHT.index),
        ] {
            if before.is_none_or(|b| b[axis].to_bits() != pref[axis].to_bits()) {
                write_layout_implicit(e, obj, p, Value::Real(pref[axis]))?;
            }
        }
        Ok(())
    })
}

/// The implicit sizes the box `obj` gives children it leaves out, along
/// each axis they follow it with a size a box gave them (only `obj`, when
/// it is a positioner, `lined`), with what is recorded of them set to those
/// sizes.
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
            if !had[axis].is_nan() && arrangement::follows(e, *c, axis, had[axis]) {
                let v = num(e, *c, implicit);
                had[axis] = v;
                gives.push((*c, size, v));
            }
        }
        give(e, obj, *c, had);
    }
    gives
}

/// Shares the layout's size out and writes the children's geometry, if the
/// plan or the size changed; then does the same for the layouts among the
/// children. A frozen one of those is only given its size: its effect
/// follows that, and shares it out at the thaw.
fn arrange(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    // Read after measuring: a layout nothing sized follows the implicit
    // size it was just given.
    let size = (
        num(e, obj, Item::WIDTH.index),
        num(e, obj, Item::HEIGHT.index),
    );
    let visible = e.read(obj, Item::VISIBLE.index).to_boolean();
    let work = state(e, obj, |s| {
        let plan = s.plan.clone()?;
        let fresh = s.stale || s.arranged != Some(size);
        let check = std::mem::take(&mut s.check);
        if fresh {
            s.placed = compute(&plan, size.0, size.1);
            s.runs += 1;
            s.arranged = Some(size);
            // A hidden stack cannot show its page yet: every child reads
            // invisible while it is. It arranges again once it shows.
            s.stale = plan.kind == Kind::Stack && !visible;
        }
        (fresh || check).then(|| (plan, s.placed.clone()))
    })?;
    let Some((plan, placed)) = work else {
        return Ok(());
    };
    // Taken out while the transitions run, and put back after.
    let mut moves = match arrangement::transitions(e, obj) {
        Some(ts) => Some((state(e, obj, |s| std::mem::take(&mut s.moves))?, ts)),
        None => None,
    };
    let done = e.batch(|| -> Result<(), EngineError> {
        // A child that is gone takes no place in the index a transition
        // reads, as it takes none in a positioner's.
        let live = (placed.iter().enumerate()).filter(|(_, (c, _))| e.is_alive(*c));
        for (i, (cell, (c, g))) in live.enumerate() {
            // A size given a child that follows its implicit size.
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
            let at = moves.as_mut().map(|(m, ts)| (m, &*ts));
            arrangement::place_at(e, obj, at, *c, i, [g[0], g[1]], |p, v| {
                write_placed(e, *c, p, Value::Real(v))
            })?;
            proxy::sync_placed_proxy(e, *c, g[2], g[3])?;
        }
        if plan.kind == Kind::Stack && visible {
            for (i, c) in plan.cells.iter().enumerate() {
                let on = i64::try_from(i).is_ok_and(|i| i == plan.current);
                if e.is_alive(c.item) {
                    write_placed(e, c.item, Item::VISIBLE.index, Value::Bool(on))?;
                }
            }
        }
        Ok(())
    });
    if let Some((mut mem, _)) = moves {
        mem.placed(e, obj, |id| placed.iter().any(|(c, _)| *c == id));
        state(e, obj, |s| s.moves = mem)?;
    }
    done?;
    for c in plan.cells.iter().filter(|c| c.layout) {
        if e.is_alive(c.item) && !e.is_frozen(c.item) {
            arrange(e, c.item)?;
        }
    }
    Ok(())
}

/// Where a child smaller than its cell goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align {
    Near,
    Center,
    Far,
}

/// Left unless the child says otherwise; the other way round right to
/// left.
fn h_align(flags: i32, rtl: bool) -> Align {
    let a = if flags & align::RIGHT != 0 {
        Align::Far
    } else if flags & align::H_CENTER != 0 {
        Align::Center
    } else {
        Align::Near
    };
    match (a, rtl) {
        (Align::Near, true) => Align::Far,
        (Align::Far, true) => Align::Near,
        (a, _) => a,
    }
}

/// Vertically centred unless the child says otherwise.
fn v_align(flags: i32) -> Align {
    if flags & align::TOP != 0 {
        Align::Near
    } else if flags & align::BOTTOM != 0 {
        Align::Far
    } else {
        Align::Center
    }
}

/// A cell of whole pixels for a child that asks for `min`, `pref` and
/// `max`, margins in. Its smallest and largest sizes round up; its
/// preferred size keeps its fraction unless that bound moves past it: a
/// child that fills keeps what it prefers, as Qt measures it, and one that
/// does not, whose three are one, takes the whole pixel.
fn whole_cell(min: f64, pref: f64, max: f64) -> (f64, f64, f64) {
    let (min, max) = (min.ceil(), max.ceil());
    (min, pref.max(min).min(max), max)
}

/// A child in its cell `start..end`, margins `before` and `after`: its
/// position and size. It takes the room there is, between its minimum and
/// maximum. What is left over moves it by a whole number of pixels, all
/// of it for the far edge and half for the centre; it still starts where
/// its margin ends, fraction and all, which is where qml6 puts it.
fn fit(start: f64, end: f64, before: f64, after: f64, hint: &Hint, align: Align) -> (f64, f64) {
    let room = (end - start - before - after).max(0.0);
    let size = room.min(hint.max).max(hint.min);
    let free = room - size;
    let offset = if free <= 0.0 {
        0.0
    } else {
        match align {
            Align::Near => 0.0,
            Align::Center => round_half_up(free / 2.0),
            Align::Far => round_half_up(free),
        }
    };
    (start + before + offset, size)
}

/// The geometry of every child of `plan` in a layout `width` by `height`.
fn compute(plan: &Plan, width: f64, height: f64) -> Vec<(ObjectId, Geometry)> {
    if plan.kind == Kind::Box {
        return arrangement::compute(plan, width, height);
    }
    if plan.kind == Kind::Cells {
        return arrangement::compute_cells(plan, width, height);
    }
    if plan.kind == Kind::Stack {
        // Only the page that shows is sized; the others keep what they
        // had.
        return usize::try_from(plan.current)
            .ok()
            .and_then(|i| plan.cells.get(i))
            .map(|c| {
                // Qt 6.11: a stack's page takes its margins into its own
                // size, stays at 0, 0 and ignores its Layout.alignment.
                let size = |axis: usize, room: f64| {
                    let m = c.margins[axis] + c.margins[axis + 2];
                    room.min(c.hint[axis].max + m).max(c.hint[axis].min + m)
                };
                (c.item, [0.0, 0.0, size(H, width), size(V, height)])
            })
            .into_iter()
            .collect();
    }
    let lines = |axis: usize, size: f64| {
        let t = &plan.tracks[axis];
        let sizes = distribute(t, plan.spacing[axis], size);
        edges(t, &sizes, plan.spacing[axis])
    };
    let (columns, rows) = (lines(H, width), lines(V, height));
    // From the first to the last row or column the child covers that has
    // a size: the others under a span take no room.
    let cover = |axis: usize, edges: &[(f64, f64)], start: usize, len: usize| {
        let mut used = (start..start + len)
            .filter(|i| plan.tracks[axis].get(*i).is_some_and(|t| t.used))
            .filter_map(|i| edges.get(i));
        let first = used.next().copied().unwrap_or((0.0, 0.0));
        let last = used.next_back().copied().unwrap_or(first);
        (first.0, last.1)
    };
    plan.cells
        .iter()
        .map(|c| {
            let (mut x0, mut x1) = cover(H, &columns, c.slot.column, c.slot.column_span);
            if plan.rtl {
                (x0, x1) = (width - x1, width - x0);
            }
            let (y0, y1) = cover(V, &rows, c.slot.row, c.slot.row_span);
            // Margins stay on their side right to left.
            let (x, w) = fit(
                x0,
                x1,
                c.margins[0],
                c.margins[2],
                &c.hint[H],
                h_align(c.align, plan.rtl),
            );
            let (y, h) = fit(
                y0,
                y1,
                c.margins[1],
                c.margins[3],
                &c.hint[V],
                v_align(c.align),
            );
            (c.item, [x, y, w, h])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILL: Hint = Hint {
        min: 0.0,
        pref: 0.0,
        max: f64::INFINITY,
        stretch: -1,
    };

    fn fixed(size: f64) -> Hint {
        Hint {
            min: size,
            pref: size,
            max: size,
            stretch: -1,
        }
    }

    #[test]
    fn a_child_fills_its_cell_between_its_bounds() {
        assert_eq!(
            fit(10.0, 110.0, 0.0, 0.0, &FILL, Align::Near),
            (10.0, 100.0)
        );
        let capped = Hint { max: 30.0, ..FILL };
        assert_eq!(fit(0.0, 61.0, 0.0, 0.0, &capped, Align::Far), (31.0, 30.0));
    }

    #[test]
    fn a_smaller_child_is_aligned_on_a_whole_pixel() {
        let h = fixed(25.0);
        assert_eq!(fit(0.0, 40.0, 0.0, 0.0, &h, Align::Center), (8.0, 25.0));
        assert_eq!(fit(0.0, 40.0, 0.0, 0.0, &h, Align::Far), (15.0, 25.0));
        assert_eq!(fit(0.0, 40.0, 3.0, 4.0, &h, Align::Near), (3.0, 25.0));
        assert_eq!(fit(0.0, 40.0, 3.0, 4.0, &h, Align::Far), (11.0, 25.0));
    }

    // qml6 (RowLayout 50 high, 10 high children): topMargin 0.3 centred
    // is 20.3, 0.7 is 20.7; at the bottom 0.3 is 40.3, with bottomMargin
    // 0.4 too it is 39.3.
    #[test]
    fn a_fractional_margin_keeps_its_fraction_and_the_offset_is_whole() {
        assert_eq!(fit(0.0, 59.0, 0.3, 0.0, &FILL, Align::Near), (0.3, 58.7));
        let h = fixed(10.0);
        assert_eq!(fit(0.0, 50.0, 0.3, 0.0, &h, Align::Near), (0.3, 10.0));
        assert_eq!(fit(0.0, 50.0, 0.3, 0.0, &h, Align::Center), (20.3, 10.0));
        assert_eq!(fit(0.0, 50.0, 0.7, 0.0, &h, Align::Center), (20.7, 10.0));
        assert_eq!(fit(0.0, 50.0, 0.3, 0.0, &h, Align::Far), (40.3, 10.0));
        let (y, _) = fit(0.0, 50.0, 0.3, 0.4, &h, Align::Far);
        assert!((y - 39.3).abs() < 1e-9, "{y}");
    }

    #[test]
    fn a_child_larger_than_its_cell_starts_at_the_cell() {
        assert_eq!(
            fit(5.0, 15.0, 2.0, 0.0, &fixed(50.0), Align::Far),
            (7.0, 50.0)
        );
    }

    #[test]
    fn a_child_that_does_not_fill_is_as_large_as_it_prefers() {
        let a = Attached {
            min: [Some(10.0); 2],
            max: [Some(90.0); 2],
            ..Attached::default()
        };
        assert_eq!(hint(&a, H, 50.2, 70.0, None), fixed(51.0));
        // No implicit size: the size it had.
        assert_eq!(hint(&a, H, 0.0, 70.0, None), fixed(70.0));
        // The bounds still hold.
        assert_eq!(hint(&a, H, 0.0, 170.0, None), fixed(90.0));
    }

    #[test]
    fn the_maximum_wins_over_the_minimum() {
        let a = Attached {
            fill: [Some(true); 2],
            pref: [Some(30.0); 2],
            min: [Some(40.0); 2],
            max: [Some(35.0); 2],
            ..Attached::default()
        };
        let h = hint(&a, H, 0.0, 0.0, None);
        assert_eq!((h.min, h.pref, h.max), (35.0, 35.0, 35.0));
    }

    #[test]
    fn a_layout_fills_between_what_its_children_take() {
        let own = Total {
            min: 75.0,
            pref: 75.0,
            max: f64::INFINITY,
        };
        let h = hint(&Attached::default(), H, 75.0, 0.0, Some(own));
        assert_eq!((h.min, h.pref, h.max), (75.0, 75.0, f64::INFINITY));
        let told = Attached {
            fill: [Some(false); 2],
            ..Attached::default()
        };
        assert_eq!(hint(&told, H, 75.0, 0.0, Some(own)), fixed(75.0));
    }

    #[test]
    fn a_layout_told_a_size_may_outgrow_its_children() {
        let own = Total {
            min: 16.0,
            pref: 16.0,
            max: 16.0,
        };
        let at = |a: Attached| {
            let h = hint(&a, H, 16.0, 0.0, Some(own));
            (h.min, h.pref, h.max)
        };
        let pref = |p| Attached {
            pref: [Some(p); 2],
            ..Attached::default()
        };
        assert_eq!(at(pref(22.0)), (16.0, 22.0, 22.0));
        // The children's minimum raises a smaller preferred size.
        assert_eq!(at(pref(10.0)), (16.0, 16.0, 16.0));
        let capped = Attached {
            max: [Some(16.0); 2],
            ..pref(22.0)
        };
        assert_eq!(at(capped), (16.0, 16.0, 16.0));
        let least = Attached {
            min: [Some(20.0); 2],
            ..Attached::default()
        };
        assert_eq!(at(least), (20.0, 20.0, 20.0));
    }
}
