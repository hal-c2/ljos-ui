//! `ListView` and `GridView`: a Flickable whose content is the rows of a
//! model, with a delegate only for the rows that are shown or near
//! (ARCHITECTURE.md §8.4).
//!
//! A view is a [`Flickable`]: the pointer, the wheel and an assistive
//! technology scroll it as they scroll any other. What it adds is the
//! content. The engine's [`ViewDelegates`] keeps one delegate per row the
//! view asks for and keeps each in step with the model; this module says
//! which rows those are and where each goes ([`pass`]), which row is the
//! current one and where its highlight is ([`current`]), how the view is
//! brought to a row ([`position`]) and what happens when rows come and go
//! ([`changes`]).
//!
//! Everything is measured along the direction the rows run in, whichever
//! way that is on screen ([`state::Geo`]): the layout is written once and
//! mapped to content coordinates at the end.

mod changes;
pub(crate) mod cull;
pub(crate) mod current;
pub(crate) mod delegate_groups;
pub(crate) mod fetch;
mod group_item;
mod models;
mod pass;
pub mod path_view;
mod position;
pub(crate) mod state;
pub mod table;
pub(crate) mod view_transition;

use std::cell::RefCell;
use std::rc::Rc;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, Fresh, LjosObject, LjosType, LogLevel, MetaRef, Migrate, NodeId,
    ObjectId, PropIndex, QtObject, Value, Version, ViewDelegates, WriteKind, ljos_impl,
};
use rustc_hash::FxHashMap;

use crate::enums::{EnumTable, keys, layout_direction};
use crate::flickable::{self, Flickable};
use crate::item::{is_a, write_computed};

pub use changes::view_delegate_leaving;
pub(crate) use changes::{incubation_begins, incubation_ends, polish_ends};
pub use delegate_groups::tell_driven_place;
pub use models::{
    DelegateModel, DelegateModelAttached, DelegateModelGroup, ObjectModel, drive_delegate_model,
    model_of_object, object_model_changed, object_model_rows,
};
pub use path_view::{PathView, PathViewAttached};
pub(crate) use state::ViewState;
pub use state::position_mode;
pub use table::{TableView, TableViewAttached, TreeView};
pub use view_transition::{ViewTransition, ViewTransitionAttached};

/// The log category of what a view could not do.
pub const CATEGORY: &str = "qt.quick.itemview";

/// `ListView.orientation`.
pub mod orientation {
    pub const HORIZONTAL: i32 = 1;
    pub const VERTICAL: i32 = 2;
}

/// `verticalLayoutDirection` of both views.
pub mod vertical_layout_direction {
    pub const TOP_TO_BOTTOM: i32 = 2;
    pub const BOTTOM_TO_TOP: i32 = 3;
}

/// `GridView.flow`.
pub mod grid_flow {
    pub const LEFT_TO_RIGHT: i32 = 0;
    pub const TOP_TO_BOTTOM: i32 = 1;
}

/// `ViewSection.criteria`.
pub mod section_criteria {
    pub const FULL_STRING: i32 = 0;
    pub const FIRST_CHARACTER: i32 = 1;
}

fn item_view_enums() -> EnumTable {
    use position_mode as p;
    use vertical_layout_direction as v;
    vec![
        (
            "PositionMode",
            keys(&[
                ("Beginning", p::BEGINNING),
                ("Center", p::CENTER),
                ("End", p::END),
                ("Visible", p::VISIBLE),
                ("Contain", p::CONTAIN),
                ("SnapPosition", p::SNAP_POSITION),
            ]),
        ),
        (
            "VerticalLayoutDirection",
            keys(&[
                ("TopToBottom", v::TOP_TO_BOTTOM),
                ("BottomToTop", v::BOTTOM_TO_TOP),
            ]),
        ),
        (
            "HighlightRangeMode",
            keys(&[
                ("NoHighlightRange", 0),
                ("ApplyRange", 1),
                ("StrictlyEnforceRange", 2),
            ]),
        ),
    ]
}

fn list_view_enums() -> EnumTable {
    vec![
        (
            "Orientation",
            keys(&[
                ("Horizontal", orientation::HORIZONTAL),
                ("Vertical", orientation::VERTICAL),
            ]),
        ),
        (
            "SnapMode",
            keys(&[("NoSnap", 0), ("SnapToItem", 1), ("SnapOneItem", 2)]),
        ),
        (
            "HeaderPositioning",
            keys(&[
                ("InlineHeader", 0),
                ("OverlayHeader", 1),
                ("PullBackHeader", 2),
            ]),
        ),
        (
            "FooterPositioning",
            keys(&[
                ("InlineFooter", 0),
                ("OverlayFooter", 1),
                ("PullBackFooter", 2),
            ]),
        ),
    ]
}

fn grid_view_enums() -> EnumTable {
    vec![
        (
            "Flow",
            keys(&[
                ("FlowLeftToRight", grid_flow::LEFT_TO_RIGHT),
                ("FlowTopToBottom", grid_flow::TOP_TO_BOTTOM),
            ]),
        ),
        (
            "SnapMode",
            keys(&[("NoSnap", 0), ("SnapToRow", 1), ("SnapOneRow", 2)]),
        ),
    ]
}

fn section_enums() -> EnumTable {
    vec![
        (
            "SectionCriteria",
            keys(&[
                ("FullString", section_criteria::FULL_STRING),
                ("FirstCharacter", section_criteria::FIRST_CHARACTER),
            ]),
        ),
        (
            "LabelPositioning",
            keys(&[
                ("InlineLabels", 1),
                ("CurrentLabelAtStart", 2),
                ("NextLabelAtEnd", 4),
            ]),
        ),
    ]
}

/// What `ListView` and `GridView` share. Not a QML type of its own.
///
/// Kept and read back, with no effect yet: `highlightRangeMode` and the
/// preferred highlight range.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ItemView",
    extends = Flickable,
    default = "data",
    enums = item_view_enums,
    uncreatable
)]
pub struct ItemView {
    #[ljos(base)]
    pub flickable: Flickable,
    /// A `ListModel`, a number, an array, a list of objects or a native
    /// model ([`ljos_engine::LjosListModel`]).
    #[ljos(notify, change = model_changed)]
    pub model: Value,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    /// The field of a row of a list that names it: a new list keeps the
    /// delegates of the rows it names again (docs/DIALECT.md §4.15).
    #[ljos(notify)]
    pub key: String,
    #[ljos(notify, readonly)]
    pub count: i32,
    #[ljos(notify, given = index_given)]
    pub current_index: i32,
    #[ljos(notify, readonly, holds = "Item")]
    pub current_item: Option<ObjectId>,
    #[ljos(notify)]
    pub key_navigation_wraps: bool,
    #[ljos(notify)]
    pub key_navigation_enabled: bool,
    /// How far outside what is shown delegates are kept, in pixels.
    #[ljos(notify)]
    pub cache_buffer: i32,
    #[ljos(notify)]
    pub display_margin_beginning: i32,
    #[ljos(notify)]
    pub display_margin_end: i32,
    #[ljos(notify, enumeration = "Qt.LayoutDirection")]
    pub layout_direction: i32,
    #[ljos(notify, readonly, enumeration = "Qt.LayoutDirection")]
    pub effective_layout_direction: i32,
    /// One of [`vertical_layout_direction`].
    #[ljos(notify, enumeration = "VerticalLayoutDirection")]
    pub vertical_layout_direction: i32,
    #[ljos(notify, object = "Component")]
    pub header: Option<ObjectId>,
    #[ljos(notify, readonly, holds = "Item")]
    pub header_item: Option<ObjectId>,
    #[ljos(notify, object = "Component")]
    pub footer: Option<ObjectId>,
    #[ljos(notify, readonly, holds = "Item")]
    pub footer_item: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub populate: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub add: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub add_displaced: Option<ObjectId>,
    #[ljos(notify, rename = "move", object = "Transition")]
    pub move_transition: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub move_displaced: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub remove: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub remove_displaced: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub displaced: Option<ObjectId>,
    #[ljos(notify, object = "Component")]
    pub highlight: Option<ObjectId>,
    #[ljos(notify, readonly, holds = "Item")]
    pub highlight_item: Option<ObjectId>,
    #[ljos(notify)]
    pub highlight_follows_current_item: bool,
    #[ljos(notify, enumeration = "HighlightRangeMode")]
    pub highlight_range_mode: i32,
    #[ljos(notify, reset)]
    pub preferred_highlight_begin: f64,
    #[ljos(notify, reset)]
    pub preferred_highlight_end: f64,
    /// Milliseconds; -1 for none (the velocity decides).
    #[ljos(notify)]
    pub highlight_move_duration: i32,
    /// Delegates of rows that leave the view are kept to show the rows
    /// that enter it.
    #[ljos(notify)]
    pub reuse_items: bool,
    #[ljos(skip)]
    pub(crate) state: Rc<ViewState>,
}

impl Default for ItemView {
    fn default() -> Self {
        Self {
            flickable: Flickable::default(),
            model: Value::Undefined,
            delegate: None,
            key: String::new(),
            count: 0,
            current_index: -1,
            current_item: None,
            key_navigation_wraps: false,
            key_navigation_enabled: true,
            cache_buffer: 320,
            display_margin_beginning: 0,
            display_margin_end: 0,
            layout_direction: layout_direction::LEFT_TO_RIGHT,
            effective_layout_direction: layout_direction::LEFT_TO_RIGHT,
            vertical_layout_direction: vertical_layout_direction::TOP_TO_BOTTOM,
            header: None,
            header_item: None,
            footer: None,
            footer_item: None,
            populate: None,
            add: None,
            add_displaced: None,
            move_transition: None,
            move_displaced: None,
            remove: None,
            remove_displaced: None,
            displaced: None,
            highlight: None,
            highlight_item: None,
            highlight_follows_current_item: true,
            highlight_range_mode: 0,
            preferred_highlight_begin: 0.0,
            preferred_highlight_end: 0.0,
            highlight_move_duration: -1,
            reuse_items: false,
            state: Rc::default(),
        }
    }
}

/// The `section` group of [`ListView`]: rows whose `property` reads the
/// same form a section, and `delegate` makes the heading of each.
/// `labelPositioning` is kept: headings are in line with the rows.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ViewSection",
    enums = section_enums,
    uncreatable
)]
pub struct ViewSection {
    #[ljos(notify)]
    pub property: Atom,
    /// One of [`section_criteria`].
    #[ljos(notify, enumeration = "SectionCriteria")]
    pub criteria: i32,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    #[ljos(notify)]
    pub label_positioning: i32,
}

impl Default for ViewSection {
    fn default() -> Self {
        Self {
            property: Atom::EMPTY,
            criteria: section_criteria::FULL_STRING,
            delegate: None,
            label_positioning: 1,
        }
    }
}

/// `ListView` (QtQuick): the rows of a model one after another.
///
/// Kept and read back, with no effect yet: `headerPositioning` and
/// `footerPositioning` (both are in line with the rows) and the highlight
/// resize velocity and duration (the highlight takes its size at once).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ListView",
    extends = ItemView,
    attached = ListViewAttached,
    enums = list_view_enums
)]
pub struct ListView {
    #[ljos(base)]
    pub view: ItemView,
    /// One of [`orientation`].
    #[ljos(notify, enumeration = "Orientation")]
    pub orientation: i32,
    #[ljos(notify)]
    pub spacing: f64,
    #[ljos(group)]
    pub section: ViewSection,
    /// The section of the first row in sight.
    #[ljos(notify, readonly)]
    pub current_section: Atom,
    /// Pixels a second.
    #[ljos(notify)]
    pub highlight_move_velocity: f64,
    #[ljos(notify)]
    pub highlight_resize_velocity: f64,
    #[ljos(notify)]
    pub highlight_resize_duration: i32,
    #[ljos(notify, enumeration = "SnapMode")]
    pub snap_mode: i32,
    #[ljos(notify, enumeration = "HeaderPositioning")]
    pub header_positioning: i32,
    #[ljos(notify, enumeration = "FooterPositioning")]
    pub footer_positioning: i32,
}

impl Default for ListView {
    fn default() -> Self {
        Self {
            view: ItemView::default(),
            orientation: orientation::VERTICAL,
            spacing: 0.0,
            section: ViewSection::default(),
            current_section: Atom::EMPTY,
            highlight_move_velocity: 400.0,
            highlight_resize_velocity: 400.0,
            highlight_resize_duration: -1,
            snap_mode: 0,
            header_positioning: 0,
            footer_positioning: 0,
        }
    }
}

/// `GridView` (QtQuick): the rows of a model in cells of one size.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "GridView",
    extends = ItemView,
    attached = GridViewAttached,
    enums = grid_view_enums
)]
pub struct GridView {
    #[ljos(base)]
    pub view: ItemView,
    /// One of [`grid_flow`].
    #[ljos(notify, enumeration = "Flow")]
    pub flow: i32,
    #[ljos(notify, write = cell_size)]
    pub cell_width: f64,
    #[ljos(notify, write = cell_size)]
    pub cell_height: f64,
    #[ljos(notify, enumeration = "SnapMode")]
    pub snap_mode: i32,
}

impl Default for GridView {
    fn default() -> Self {
        Self {
            view: ItemView {
                // A grid's highlight takes a time, a list's has a speed.
                highlight_move_duration: 150,
                ..ItemView::default()
            },
            flow: grid_flow::LEFT_TO_RIGHT,
            cell_width: 100.0,
            cell_height: 100.0,
            snap_mode: 0,
        }
    }
}

/// A cell has a size: what gives it none is not taken, and the cells stay as
/// they are. The least is a pixel (Qt 6.11).
fn cell_size(_: &Cx, size: f64) -> Option<f64> {
    (size > 0.0).then(|| size.max(1.0))
}

/// What `ListView.` ([`ListViewAttached`]) and `GridView.`
/// ([`GridViewAttached`]) attach to the root item of a delegate (and `view`
/// to a header, a footer, a section heading and a highlight).
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "ItemViewAttached")]
pub struct ViewAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// The view; null for an item that another kind of view made. What
    /// each view attaches says which kind it is: this only says the nearest
    /// type of both that has a name, as `ItemView` has none.
    #[ljos(notify, readonly, object = "Flickable")]
    pub view: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub is_current_item: bool,
    #[ljos(notify, readonly)]
    pub section: Atom,
    #[ljos(notify, readonly)]
    pub previous_section: Atom,
    #[ljos(notify, readonly)]
    pub next_section: Atom,
    /// While true the delegate of a row that left the model stays.
    #[ljos(notify)]
    pub delay_remove: bool,
    /// What the view last told: `isCurrentItem` and the three section
    /// names. Only the view writes those, so a pass that would tell the
    /// same again writes nothing. It starts as the properties do, so a
    /// row told nothing new on its first pass is not written either.
    #[ljos(skip)]
    pub(crate) told: (bool, [String; 3]),
}

#[ljos_impl]
impl ViewAttached {
    /// The row arrived in the model after the view was filled.
    #[ljos(signal, name = "add")]
    fn add();

    /// The row left the model; the delegate goes after this.
    #[ljos(signal, name = "remove")]
    fn remove();

    /// The delegate went to the pool (`reuseItems`).
    #[ljos(signal, name = "pooled")]
    fn pooled();

    /// The delegate came out of the pool to show another row.
    #[ljos(signal, name = "reused")]
    fn reused();
}

/// What `ListView.` attaches: the view is a list, so that a typed file reads
/// a list's members off it (`ListView.view.spacing`).
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "ListViewAttached", object_inherited(view = "ListView"))]
pub struct ListViewAttached {
    #[ljos(base)]
    pub attached: ViewAttached,
}

/// What `GridView.` attaches: the view is a grid (`GridView.view.cellWidth`).
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "GridViewAttached", object_inherited(view = "GridView"))]
pub struct GridViewAttached {
    #[ljos(base)]
    pub attached: ViewAttached,
}

/// What an item a view made is to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// The delegate of a row.
    Row,
    /// A header, a footer, a section heading or the highlight.
    Extra,
}

/// Which view made which item: an item finds its view here when it asks
/// for `ListView.view`, and the accessibility pass its place in the set.
#[derive(Default)]
struct Registry {
    items: RefCell<FxHashMap<ObjectId, (ObjectId, Part)>>,
}

pub(crate) fn enrol(e: &Engine, item: ObjectId, view: ObjectId, part: Part) {
    e.extension::<Registry>()
        .items
        .borrow_mut()
        .insert(item, (view, part));
}

pub(crate) fn strike(e: &Engine, item: ObjectId) {
    e.extension::<Registry>().items.borrow_mut().remove(&item);
}

pub(crate) fn view_of(e: &Engine, item: ObjectId) -> Option<(ObjectId, Part)> {
    e.extension::<Registry>().items.borrow().get(&item).copied()
}

/// The delegate a view has for row `index`, if it has one now: a view
/// has delegates only for the rows near what it shows.
pub fn view_item_at(e: &Engine, view: ObjectId, index: usize) -> Option<ObjectId> {
    state_of(e, view)?.delegates()?.object_at(index)
}

/// How many times `view` laid its rows out, or a table view its cells.
/// For tests and tools: an idle view never adds to it.
pub fn view_layout_passes(e: &Engine, view: ObjectId) -> u64 {
    match state_of(e, view) {
        Some(st) => st.passes.get(),
        None => table::state_of(e, view).map_or(0, |st| st.passes.get()),
    }
}

/// Another model is taken at once: what hears of `model` finds the rows it
/// has, the first of them current. What else waits for the change waits on.
fn model_changed(cx: &Cx<'_>, _: PropIndex) {
    let (e, me) = (cx.engine, cx.this);
    if let Some(n) = state_of(e, me).and_then(|st| st.source.get()) {
        let _own = e.own_queue(e.changes_so_far());
        e.graph().run_if_due(n);
    }
}

/// The author names the current row, by a number the rows have now. Where
/// rows came, went or moved since `currentIndex` was last told, that can be
/// the number it was told with, which is then the number of another row.
fn index_given(cx: &Cx<'_>, prop: PropIndex) {
    let Some(st) = state_of(cx.engine, cx.this) else {
        return;
    };
    if st.current_due.take().is_some() {
        st.cleared.set(pass::rd(cx.engine, cx.this, prop) < 0.0);
        st.auto_index.set(false);
        st.follow.set(true);
        st.sent.set(None);
    }
}

/// Rows that came or went since the last layout move no current row:
/// what fills the view says which row is current. A container keeps its
/// current index when it gains an item (qml6), so the view it shows its
/// items in must not count that item as pushing its current row on.
pub fn view_keep_current(e: &Engine, view: ObjectId) {
    if let Some(st) = state_of(e, view) {
        st.current_due.set(None);
    }
}

/// The row `item` is the delegate of in `view`.
pub fn view_index_of(e: &Engine, view: ObjectId, item: ObjectId) -> Option<usize> {
    state_of(e, view)?.delegates()?.index_of(item)
}

/// The row `item` is the delegate of in `view`, read so that a binding or
/// an effect runs again when the rows are numbered anew or a pooled
/// delegate is taken for another row: what an assistive technology is
/// told of a row's place follows the row the delegate shows now.
pub fn view_row_of(e: &Engine, view: ObjectId, item: ObjectId) -> Option<usize> {
    let st = state_of(e, view)?;
    if let Some(n) = order_of(e, view, &st) {
        let _ = e.graph().get(n);
    }
    st.delegates()?.index_of(item)
}

pub(crate) fn state_of(e: &Engine, view: ObjectId) -> Option<Rc<ViewState>> {
    e.with(view, |v: &ItemView| v.state.clone()).ok()
}

pub(crate) fn is_grid(e: &Engine, view: ObjectId) -> bool {
    is_a::<GridView>(e, view)
}

/// The attached object `item` has from its view, if it ever asked for
/// one: neither the views nor this module make one for it.
pub(crate) fn attached_of(e: &Engine, view: ObjectId, item: ObjectId) -> Option<ObjectId> {
    let meta = if is_grid(e, view) {
        GridView::static_meta()
    } else {
        ListView::static_meta()
    };
    e.existing_attached_object(item, &MetaRef::Static(meta))
}

pub(crate) fn warn(e: &Engine, what: &str, r: Result<(), EngineError>) {
    if let Err(err) = r {
        e.log(
            LogLevel::Warning,
            CATEGORY,
            format!("ItemView: {what}: {err}"),
        );
    }
}

/// The name of the view's type, for what it tells the author.
pub(crate) fn type_name(e: &Engine, view: ObjectId) -> &'static str {
    if is_grid(e, view) {
        "GridView"
    } else {
        "ListView"
    }
}

/// The place of the delegate `obj` among the rows of its view and how
/// many rows there are, for an assistive technology: most rows have no
/// delegate, so the tree cannot be counted. A tracked read.
pub(crate) fn place_in_view(e: &Engine, obj: ObjectId) -> Option<(usize, usize)> {
    let (view, part) = view_of(e, obj)?;
    if part != Part::Row {
        return None;
    }
    let st = state_of(e, view)?;
    // Bumped whenever rows come, go or move; `view_row_of` follows their
    // numbering and the delegates the pool gives other rows.
    if let Some(n) = st.trigger.get() {
        let _ = e.graph().get(n);
    }
    let row = view_row_of(e, view, obj)?;
    let of = e.read(view, ItemView::COUNT.index).to_number() as usize;
    Some((row + 1, of.max(row + 1)))
}

/// Puts the rows of a view among `kids`, the visual children of an item,
/// in the order of the rows they show, each into a place a row held: a
/// view makes delegates from where it is scrolled to, often from its end
/// backwards, so the order they were made in is not the order they are
/// read in. A section heading is read just before the row it heads, so a
/// row moved to another section is read under that section's heading.
/// What is neither keeps its place. Untracked.
pub(crate) fn in_row_order(e: &Engine, kids: &mut [ObjectId]) {
    let mut slots = Vec::new();
    let mut parts = Vec::new();
    {
        let registry = e.extension::<Registry>();
        let items = registry.items.borrow();
        for (slot, kid) in kids.iter().enumerate() {
            if let Some(&(view, part)) = items.get(kid) {
                slots.push(slot);
                parts.push((view, part, *kid));
            }
        }
    }
    if parts.len() < 2 {
        return;
    }
    // Each view's headings, by the row each is before: (the row, 0) sorts
    // a heading ahead of its row's (the row, 1).
    let mut heads: FxHashMap<ObjectId, FxHashMap<ObjectId, usize>> = FxHashMap::default();
    let mut placed: Vec<(Option<(usize, u8)>, ObjectId)> = Vec::with_capacity(parts.len());
    let mut keep = Vec::with_capacity(slots.len());
    for (slot, (view, part, kid)) in slots.into_iter().zip(parts) {
        let at = match part {
            Part::Row => view_index_of(e, view, kid).map(|i| (i, 1)),
            Part::Extra => {
                let of_view = heads.entry(view).or_insert_with(|| headings_of(e, view));
                match of_view.get(&kid) {
                    Some(&row) => Some((row, 0)),
                    // A header, footer or highlight: not moved.
                    None => continue,
                }
            }
        };
        keep.push(slot);
        placed.push((at, kid));
    }
    if placed.len() < 2 || placed.is_sorted_by_key(|(at, _)| *at) {
        return;
    }
    // A row the view no longer counts (one it is letting go) is read
    // first; the sort is stable, so those keep their order among
    // themselves.
    placed.sort_by_key(|(at, _)| *at);
    for (slot, (_, kid)) in keep.into_iter().zip(placed) {
        kids[slot] = kid;
    }
}

/// The section headings of `view` that head a row with a delegate, and
/// that row.
fn headings_of(e: &Engine, view: ObjectId) -> FxHashMap<ObjectId, usize> {
    let Some(st) = state_of(e, view) else {
        return FxHashMap::default();
    };
    let sections = st.sections.borrow();
    if sections.is_empty() {
        return FxHashMap::default();
    }
    let Some(delegates) = st.delegates() else {
        return FxHashMap::default();
    };
    delegates
        .live()
        .into_iter()
        .filter_map(|(row, _)| {
            let key = delegates.key_at(row)?;
            Some((sections.get(&key)?.1, row))
        })
        .collect()
}

/// The node bumped when the view's rows are numbered anew or a pooled
/// delegate is taken for another row, made when a
/// row's place is first read: a view nothing reads the places of (a
/// closed popup's, say) pays nothing for it.
fn order_of(e: &Engine, view: ObjectId, st: &ViewState) -> Option<NodeId> {
    if let Some(n) = st.order.get() {
        return Some(n);
    }
    let scope = e.object_scope(view)?;
    let n = e.graph().property(scope, Value::Int(0)).ok()?;
    st.order.set(Some(n));
    Some(n)
}

/// Makes the view of `cx` lay out its rows from now on.
fn start(cx: &Cx, grid: bool) -> Result<(), EngineError> {
    let (e, me) = (cx.engine, cx.this);
    let st = e.with(me, |v: &ItemView| v.state.clone())?;
    st.grid.set(grid);
    let scope = e.object_scope(me).ok_or_else(|| EngineError::dead(me))?;
    st.trigger
        .set(Some(e.graph().property(scope, Value::Int(0))?));
    let delegates = ViewDelegates::new(me, Rc::new(changes::Host(me)));
    *st.delegates.borrow_mut() = Some(delegates.clone());

    e.warn_if_read_back(me, ItemView::MODEL.index, ItemView::COUNT.index);
    // A new model or delegate: every row is made again. A model equal
    // to the one shown is not new (qml6), and a keyed view brings the rows
    // it shows to a new list in place.
    let source = st.clone();
    let seen = ljos_engine::ModelSeen::default();
    let keyed = ljos_engine::KeyedSource::default();
    let taking = e.effect_in(me, move |e| {
        let model = e.get(me, ItemView::MODEL).unwrap_or_default();
        let delegate = e.get(me, ItemView::DELEGATE).ok().flatten();
        let key = e.get(me, ItemView::KEY).unwrap_or_default();
        let generation = e.track_model(&model);
        e.untrack(|| {
            let rest = models::rest(delegate, generation, [Value::from(key.as_str())]);
            let fresh = seen.fresh(e, &model, rest);
            match fresh {
                Fresh::Same => return,
                Fresh::Remade => {}
                Fresh::Model => source.new_model.set(true),
            }
            let model = match keyed.model(e, &key, &model, delegate, Some(me), false) {
                ljos_engine::Keyed::Updated => return,
                ljos_engine::Keyed::New(rows) => rows,
                ljos_engine::Keyed::No => models::model_of(e, &model)
                    .unwrap_or_else(|| e.model_from_value(&model, Some(me))),
            };
            changes::forget(e, me, &source);
            delegates.set_source(e, Some(model), delegate);
            if fresh == Fresh::Model {
                changes::of_another_model(e, me, &source);
            } else {
                pass::bump(e, &source);
            }
        });
    })?;
    st.source.set(Some(taking));

    let layout = st.clone();
    let mut asked = None;
    e.effect_in(me, move |e| {
        pass::read_inputs(e, me, &layout);
        // While the scene steps its animations and lays its items out, the
        // view's size and its rows' lengths change one item at a time (a
        // width, a text wrapped again, then the column it is in): the rows
        // are laid out once, when that ends, not once a change. A pass
        // asked for (`pass::bump`: rows that came into sight as the view
        // moved, a new model) is laid out at once, as before, and so is a
        // view a method put at an edge while its rows there take their
        // length: it moves with them, and what reads the rows at its
        // place reads them laid out there.
        let trigger = layout.trigger.get().map(|n| e.graph().get_untracked(n));
        let bumped = std::mem::replace(&mut asked, trigger.clone()) != trigger;
        if crate::scene::views_wait() && !bumped && layout.at_edge.get().is_none() {
            changes::polished_later(e, me);
        } else {
            e.untrack(|| pass::pass(e, me, &layout, None));
        }
        pass::read_sizes(e, me, &layout);
    })?;

    // Where the view is along its rows, apart from the rest: a scroll
    // that keeps the same rows needs no pass.
    let scroll = st.clone();
    let mut first = true;
    e.effect_in(me, move |e| {
        for axis in [flickable::X, flickable::Y] {
            let _ = e.read(me, flickable::dir(axis).position);
        }
        if !std::mem::take(&mut first) {
            e.untrack(|| pass::scrolled(e, me, &scroll));
        }
    })?;

    // `snapMode`: the content comes to rest on a row.
    e.connect_by_name(me, "movementEnded", move |e, _| position::snap(e, me))?;
    // A view the user moves stops following its highlight.
    e.connect_by_name(me, "movementStarted", move |e, _| {
        if let Some(st) = state_of(e, me) {
            st.follow.set(false);
        }
    })?;
    Ok(())
}

#[ljos_impl]
impl ItemView {
    /// `positionViewAtIndex(index, mode)`: brings row `index` where
    /// `mode` (one of [`position_mode`]) says. Nothing for a row there is
    /// not.
    #[ljos(invokable, name = "positionViewAtIndex")]
    fn position_view_at_index(cx: &Cx, index: i32, mode: i32) {
        position::at_index(cx.engine, cx.this, index, mode);
    }

    #[ljos(invokable, name = "positionViewAtBeginning")]
    fn position_view_at_beginning(cx: &Cx) {
        position::at_end(cx.engine, cx.this, false);
    }

    #[ljos(invokable, name = "positionViewAtEnd")]
    fn position_view_at_end(cx: &Cx) {
        position::at_end(cx.engine, cx.this, true);
    }

    /// `indexAt(x, y)`: the row shown at a point of the content; -1 when
    /// there is none.
    #[ljos(invokable, reads_only, name = "indexAt")]
    fn index_at(cx: &Cx, x: f64, y: f64) -> i32 {
        position::index_at(cx.engine, cx.this, x, y).map_or(-1, |i| i as i32)
    }

    /// `itemAt(x, y)`: the delegate shown at a point of the content.
    #[ljos(invokable, reads_only, name = "itemAt", object = "Item")]
    fn item_at(cx: &Cx, x: f64, y: f64) -> Value {
        let (e, me) = (cx.engine, cx.this);
        position::index_at(e, me, x, y)
            .and_then(|i| state_of(e, me)?.delegates()?.object_at(i))
            .map_or(Value::Null, Value::Object)
    }

    /// `itemAtIndex(index)`: the delegate of a row, `null` for a row that
    /// is not laid out now. That can be the current row, whose delegate is
    /// `currentItem` wherever the view is.
    #[ljos(invokable, reads_only, name = "itemAtIndex", object = "Item")]
    fn item_at_index(cx: &Cx, index: i32) -> Value {
        let (e, me) = (cx.engine, cx.this);
        usize::try_from(index)
            .ok()
            .and_then(|i| {
                let st = state_of(e, me)?;
                let item = st.delegates()?.object_at(i)?;
                (!st.is_aside(item)).then_some(item)
            })
            .map_or(Value::Null, Value::Object)
    }

    /// `forceLayout()`: the rows a change of the model gave are laid out
    /// now rather than when the scene is next polished.
    #[ljos(invokable, name = "forceLayout")]
    fn force_layout(cx: &Cx) {
        pass::refresh(cx.engine, cx.this);
    }
}

#[ljos_impl]
impl ListView {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        start(cx, false)
    }

    /// `incrementCurrentIndex()`: the next row is the current one; from
    /// the last row to the first only with `keyNavigationWraps`.
    #[ljos(invokable, name = "incrementCurrentIndex")]
    fn increment_current_index(cx: &Cx) {
        current::step(cx.engine, cx.this, current::Step::Next);
    }

    #[ljos(invokable, name = "decrementCurrentIndex")]
    fn decrement_current_index(cx: &Cx) {
        current::step(cx.engine, cx.this, current::Step::Previous);
    }
}

#[ljos_impl]
impl GridView {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        start(cx, true)
    }

    #[ljos(invokable, name = "moveCurrentIndexUp")]
    fn move_current_index_up(cx: &Cx) {
        current::step(cx.engine, cx.this, current::Step::Up);
    }

    #[ljos(invokable, name = "moveCurrentIndexDown")]
    fn move_current_index_down(cx: &Cx) {
        current::step(cx.engine, cx.this, current::Step::Down);
    }

    #[ljos(invokable, name = "moveCurrentIndexLeft")]
    fn move_current_index_left(cx: &Cx) {
        current::step(cx.engine, cx.this, current::Step::Left);
    }

    #[ljos(invokable, name = "moveCurrentIndexRight")]
    fn move_current_index_right(cx: &Cx) {
        current::step(cx.engine, cx.this, current::Step::Right);
    }
}

/// An item that asks for `ListView.view` (or any of the others) after its
/// view placed it is told in the statement that asked. One that asks a list
/// for `GridView.view` is told nothing, as on Qt.
fn tell_attached(e: &Engine, item: ObjectId, att: ObjectId) {
    let Some((view, part)) = view_of(e, item) else {
        return;
    };
    if attached_of(e, view, item) != Some(att) {
        return;
    }
    e.untrack(|| {
        warn(
            e,
            "attach",
            write_computed(e, att, ViewAttached::VIEW.index, Value::Object(view)),
        );
        if part == Part::Row
            && let Some(st) = state_of(e, view)
        {
            pass::tell_row(e, view, &st, item, att);
        }
    });
}

impl Migrate for ItemView {
    const VERSION: u32 = 1;
    type State = state::CarriedView;

    fn snapshot(engine: &Engine, obj: ObjectId) -> Option<state::CarriedView> {
        let st = state_of(engine, obj)?;
        // A view that never laid out has nothing the file does not say.
        st.seen_index.get()?;
        let (line, at) = st.anchor.get();
        // By its row, in a grid too: the new one may have more to a line.
        let per_line = st.laid_by.get().map_or(1, |g| g.per_line);
        Some(state::CarriedView {
            current: state::CarriedCurrent {
                auto_index: st.auto_index.get(),
                cleared: st.cleared.get(),
            },
            anchor: st.last_main.get().map(|(main, _)| state::CarriedAnchor {
                main,
                anchor: (line * per_line, at),
                avg: st.avg.get(),
            }),
        })
    }

    fn migrate(
        engine: &Engine,
        obj: ObjectId,
        _from: u32,
        carried: state::CarriedView,
    ) -> Result<(), String> {
        let st = state_of(engine, obj).ok_or("not a view")?;
        st.carried.set(Some(carried.current));
        st.carried_anchor.set(carried.anchor);
        Ok(())
    }
}

/// Registers the views and what makes them take keys.
pub(crate) fn register(engine: &Engine) {
    engine.register_migrate::<ItemView>();
    models::register(engine);
    path_view::register(engine);
    table::register(engine);
    for meta in [
        ListView::static_meta(),
        GridView::static_meta(),
        ViewSection::static_meta(),
        view_transition::ViewTransition::static_meta(),
    ] {
        engine.register_type("QtQuick", Version::new(2, 15), MetaRef::Static(meta));
    }
    // A focus scope, as on qml6: the current item has the focus in it.
    crate::focus::register_focus_scope(engine, MetaRef::Static(ItemView::static_meta()));
    crate::keys::register_key_item(
        engine,
        MetaRef::Static(ItemView::static_meta()),
        current::key_hooks(),
    );
    engine.on_attached_created_of::<ViewAttached>(|e, item, att| {
        tell_attached(e, item, att);
        true
    });
}

/// Writes a property of a view the view itself computes.
pub(crate) fn put(e: &Engine, view: ObjectId, p: ljos_engine::PropIndex, v: Value) {
    flickable::put(e, view, p, v);
}

/// Gives an item a view made its place above or below the others, unless
/// its author gave it one.
pub(crate) fn stack(e: &Engine, item: ObjectId, z: f64) {
    if crate::item::is_unset(e, item, crate::item::Item::Z.index) {
        warn(
            e,
            "z",
            e.write_internal(
                item,
                crate::item::Item::Z.index,
                Value::Real(z),
                WriteKind::Initial,
            ),
        );
    }
}
