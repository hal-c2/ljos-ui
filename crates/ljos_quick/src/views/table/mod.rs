//! `TableView` and `TreeView`: a Flickable whose content is cells in
//! rows and columns, with a delegate only for the rows in sight
//! (ARCHITECTURE.md §8.4).
//!
//! The view's rows are the rows of a tree model that are in sight
//! ([`cells`]); a list model is a tree of one level. The engine's
//! [`ViewDelegates`] keeps the delegates of cells, cell `(row, column)`
//! being row `row * columns + column` of the model [`cells::Cells`] is.
//! The layout pass ([`layout`]) says which rows have delegates and where
//! each cell goes; a `TreeView` also tells each delegate where its row is
//! in the tree (`depth`, `expanded`, `hasChildren`, `isTreeNode`).

mod cells;
mod columns;
mod delegates;
mod edit;
mod layout;
mod nav;
mod resize;
mod select;
pub(crate) mod told;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ljos_engine::{
    Atom, ConnectionId, Cx, DelegateSource, Engine, EngineError, Fresh, ItemModel,
    ItemSelectionModel, LjosObject, LjosType, LogLevel, MetaRef, ModelChange, NodeId, ObjectId,
    PropIndex, QtObject, SortFilterProxyModel, Value, Version, ViewDelegates, ViewHost, WriteKind,
    ljos_impl,
};

use ljos_reactive::NodeKind;

use super::{models, stack, warn};
use crate::enums::EnumTable;
use crate::flickable::{self, Flickable};
use crate::item::{Item, is_a, is_item, write_computed};
use crate::tree;

pub(crate) use cells::Cells;
use delegates::CellDelegates;
pub(crate) use resize::{catch as catch_resize, cursor as resize_cursor};
pub use select::{CellBlock, CellSelector, cell_block_rect, select_by, set_cell_selector};

/// `TableView.EditTrigger`.
pub mod edit_trigger {
    pub const NO_EDIT_TRIGGERS: i32 = 0;
    pub const SINGLE_TAPPED: i32 = 1;
    pub const DOUBLE_TAPPED: i32 = 2;
    pub const SELECTED_TAPPED: i32 = 4;
    pub const EDIT_KEY_PRESSED: i32 = 8;
    pub const ANY_KEY_PRESSED: i32 = 16;
}

/// `TableView.SelectionBehavior`.
pub mod selection_behavior {
    pub const SELECTION_DISABLED: i32 = 0;
    pub const SELECT_CELLS: i32 = 1;
    pub const SELECT_ROWS: i32 = 2;
    pub const SELECT_COLUMNS: i32 = 3;
}

/// `TableView.SelectionMode`.
pub mod selection_mode {
    pub const SINGLE: i32 = 0;
    pub const CONTIGUOUS: i32 = 1;
    pub const EXTENDED: i32 = 2;
}

fn table_view_enums() -> EnumTable {
    use edit_trigger as t;
    use selection_behavior as b;
    use selection_mode as m;
    let triggers = super::keys(&[
        ("NoEditTriggers", t::NO_EDIT_TRIGGERS),
        ("SingleTapped", t::SINGLE_TAPPED),
        ("DoubleTapped", t::DOUBLE_TAPPED),
        ("SelectedTapped", t::SELECTED_TAPPED),
        ("EditKeyPressed", t::EDIT_KEY_PRESSED),
        ("AnyKeyPressed", t::ANY_KEY_PRESSED),
    ]);
    vec![
        (
            "SelectionBehavior",
            super::keys(&[
                ("SelectionDisabled", b::SELECTION_DISABLED),
                ("SelectCells", b::SELECT_CELLS),
                ("SelectRows", b::SELECT_ROWS),
                ("SelectColumns", b::SELECT_COLUMNS),
            ]),
        ),
        (
            "SelectionMode",
            super::keys(&[
                ("SingleSelection", m::SINGLE),
                ("ContiguousSelection", m::CONTIGUOUS),
                ("ExtendedSelection", m::EXTENDED),
            ]),
        ),
        ("EditTrigger", triggers.clone()),
        ("EditTriggers", triggers),
    ]
}

/// What a table view keeps besides its properties.
#[derive(Default)]
pub(crate) struct TableState {
    pub cells: Rc<Cells>,
    pub read_on: super::fetch::End,
    pub delegates: RefCell<Option<ViewDelegates>>,
    /// The model brings what shows its rows ([`delegates`]), and its
    /// roles.
    pub brought: Cell<bool>,
    /// Another model was given: the next pass tells `rows` and `columns`
    /// as part of the change of `model`.
    pub new_model: Cell<bool>,
    pub brought_roles: RefCell<Vec<Atom>>,
    /// The model those two were read of: one that stands for another,
    /// as a `SortFilterProxyModel` does, may be given one that brings
    /// what shows its rows, or one that does not.
    pub read_of: RefCell<Option<Rc<dyn ItemModel>>>,
    /// The delegates whose row left the model, which the next pass gives
    /// back.
    pub leaving: RefCell<Vec<ObjectId>>,
    /// What other views show rows of this one with, as the last pass
    /// measured them.
    pub elsewhere: RefCell<HashSet<ObjectId>>,
    /// The delegates whose taps are heard. An object a model brings may
    /// come to the view more than once.
    pub heard: RefCell<HashMap<ObjectId, Vec<ConnectionId>>>,
    /// Bumped to make the layout effect run again.
    pub trigger: Cell<Option<NodeId>>,
    /// The effect that takes a new model's rows: a layout asked for now
    /// runs it first when a model given in the same handler is still to
    /// come to it, and does not lay out the old rows.
    pub source: Cell<Option<NodeId>>,
    /// How many times the cells were laid out.
    pub passes: Cell<u64>,
    /// The model changed and the cells are still to be laid out by it,
    /// which the scene has them do ([`layout::later`]).
    pub due: Cell<bool>,
    /// The next pass measures the rows, or the columns, anew. Until then
    /// they are as tall and wide as they are shown.
    pub heights_old: Cell<bool>,
    pub widths_old: Cell<bool>,
    /// The model object, whose model indexes the view's are.
    pub model: Cell<Option<ObjectId>>,
    /// Whether the view is a `TreeView`, which tells delegates their row.
    pub tree: Cell<bool>,
    /// Delegates in the pool, which are not shown
    /// ([`crate::views::cull::pool`]).
    pub hidden: RefCell<HashSet<ObjectId>>,
    /// How tall each row is, as far as it was measured; `NaN` not yet.
    pub heights: RefCell<Vec<f64>>,
    /// The rows in sight that said they are hidden, which the passes ask
    /// no more ([`layout::ask_hidden_rows`]).
    pub said_hidden: RefCell<HashSet<usize>>,
    /// Whether a pass is on the way for the rows and columns the last one
    /// had not asked.
    pub asks_on: Cell<bool>,
    /// How wide each column's delegates are, as far as they were
    /// measured; `NaN` not yet.
    pub widths: RefCell<Vec<f64>>,
    /// What the `columnWidthProvider` said of each column it was asked for
    /// ([`columns`]).
    pub answers: RefCell<Vec<Option<columns::Answer>>>,
    /// Whether the next pass tells the views synced to this one that some
    /// of those answers are to be asked for again.
    pub asks_anew: Cell<bool>,
    /// Where each row starts and how wide each column is, as laid out.
    pub row_y: RefCell<Vec<f64>>,
    pub column_x: RefCell<Vec<(f64, f64)>>,
    /// The cell the Shift moves of the keys began on.
    pub anchor: Cell<Option<(usize, usize)>>,
    /// Where the pointer was pressed, and where the content was then.
    pub press: Cell<Option<(ljos_render::kurbo::Point, (f64, f64))>>,
    /// The last tap, which a tap on its cell soon after makes double.
    pub last_tap: Cell<Option<(ljos_runtime::Time, (usize, usize))>>,
    /// The cell an editor is open on.
    pub editing: Cell<Option<edit::Editing>>,
    /// Bumped when a pass moved a column or a row, for the views synced
    /// to this one.
    pub laid: Cell<Option<NodeId>>,
    /// The content position this view and its `syncView` last shared,
    /// across and down; tells which of the two moved since.
    pub synced_at: Cell<(f64, f64)>,
    /// The `syncView` it was given last, and whether the view told of a
    /// ring it closed: it does so once.
    pub synced_with: Cell<Option<ObjectId>>,
    pub told_ring: Cell<bool>,
    /// What selects its cells with the pointer, and how far it got.
    pub select: select::SelectState,
    /// The sizes given its columns and rows, and the press resizing one.
    pub resize: resize::ResizeState,
    /// When it says that it was laid out.
    pub told: told::Told,
}

impl std::fmt::Debug for TableState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableState")
            .field("rows", &self.cells.line_count())
            .field("columns", &self.cells.columns())
            .finish()
    }
}

impl TableState {
    /// The model starts over: whether it brings what shows its rows now and
    /// did not before, or the other way round. Its roles are read again.
    fn read_again(&self) -> bool {
        let Some(model) = self.read_of.borrow().clone() else {
            return false;
        };
        let brings = model.delegate_source() != DelegateSource::View;
        if brings && self.brought.get() {
            let roles = model.role_names();
            if !roles.is_empty() {
                *self.brought_roles.borrow_mut() = roles;
            }
        }
        brings != self.brought.get()
    }

    /// The rows are other ones after `change`: what was measured of them
    /// is measured again, by the pass that comes with the frame.
    fn rows_changed(&self, e: &Engine, view: ObjectId, change: &ModelChange) {
        if matches!(
            change,
            ModelChange::RowsInserted { .. }
                | ModelChange::RowsRemoved { .. }
                | ModelChange::RowsMoved { .. }
                | ModelChange::ModelReset
        ) {
            self.heights_old.set(true);
            columns::ask_anew(self);
            self.told.other_cells();
        }
        // What gives the heights may go by what the model has.
        layout::ask_hidden_rows(self);
        if matches!(change, ModelChange::ModelReset) {
            self.widths_old.set(true);
        }
        layout::later(e, view, self);
    }

    pub(crate) fn delegates(&self) -> Option<CellDelegates> {
        Some(CellDelegates {
            all: self.delegates.borrow().clone()?,
            cells: self.cells.clone(),
            brought: self.brought.get(),
        })
    }
}

/// `TableView` (QtQuick): cells in rows and columns. A model of one
/// column (a list, a number, a `ListModel`) shows as one column.
///
/// With a `syncView`, the view takes its column widths and spacing, and
/// shares its `contentX`, across, and its row heights, row spacing and
/// `contentY` down, as `syncDirection` says ([`layout`]).
///
/// Columns and rows take explicit sizes, and with `resizableColumns` and
/// `resizableRows` the user drags their ends ([`resize`]).
///
/// Kept and read back, with no effect yet: `animate` and `alternatingRows`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "TableView",
    extends = Flickable,
    enums = table_view_enums,
    attached = TableViewAttached
)]
pub struct TableView {
    #[ljos(base)]
    pub flickable: Flickable,
    #[ljos(notify, readonly)]
    pub rows: i32,
    #[ljos(notify, readonly)]
    pub columns: i32,
    #[ljos(notify)]
    pub row_spacing: f64,
    #[ljos(notify)]
    pub column_spacing: f64,
    /// A function of the row that gives its height; a negative height or
    /// none: as tall as its tallest delegate.
    #[ljos(notify, change = row_heights_changed)]
    pub row_height_provider: Value,
    /// A function of the column that gives its width; a negative width or
    /// none: as wide as was set, or as its widest delegate. What it gives
    /// is kept until `forceLayout()`.
    #[ljos(notify, change = column_widths_changed)]
    pub column_width_provider: Value,
    #[ljos(notify)]
    pub model: Value,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    /// Delegates of rows that leave the view are kept to show the rows
    /// that enter it.
    #[ljos(notify)]
    pub reuse_items: bool,
    #[ljos(notify, object = "TableView", change = sync_view_changed)]
    pub sync_view: Option<ObjectId>,
    #[ljos(notify, flags = "Qt.Orientations")]
    pub sync_direction: i32,
    #[ljos(notify, readonly)]
    pub left_column: i32,
    #[ljos(notify, readonly)]
    pub right_column: i32,
    #[ljos(notify, readonly)]
    pub top_row: i32,
    #[ljos(notify, readonly)]
    pub bottom_row: i32,
    #[ljos(notify, object = "ItemSelectionModel")]
    pub selection_model: Option<ObjectId>,
    #[ljos(notify)]
    pub animate: bool,
    #[ljos(notify)]
    pub key_navigation_enabled: bool,
    #[ljos(notify)]
    pub pointer_navigation_enabled: bool,
    #[ljos(notify, readonly)]
    pub current_row: i32,
    #[ljos(notify, readonly)]
    pub current_column: i32,
    #[ljos(notify)]
    pub alternating_rows: bool,
    #[ljos(notify, enumeration = "SelectionBehavior")]
    pub selection_behavior: i32,
    #[ljos(notify)]
    pub resizable_columns: bool,
    #[ljos(notify)]
    pub resizable_rows: bool,
    #[ljos(notify, flags = "EditTriggers")]
    pub edit_triggers: i32,
    #[ljos(notify, enumeration = "SelectionMode")]
    pub selection_mode: i32,
    #[ljos(skip)]
    pub(crate) state: Rc<TableState>,
}

impl Default for TableView {
    fn default() -> Self {
        Self {
            flickable: Flickable::default(),
            rows: 0,
            columns: 0,
            row_spacing: 0.0,
            column_spacing: 0.0,
            row_height_provider: Value::Undefined,
            column_width_provider: Value::Undefined,
            model: Value::Undefined,
            delegate: None,
            reuse_items: true,
            sync_view: None,
            sync_direction: 3,
            left_column: -1,
            right_column: -1,
            top_row: -1,
            bottom_row: -1,
            selection_model: None,
            animate: true,
            key_navigation_enabled: true,
            pointer_navigation_enabled: true,
            current_row: -1,
            current_column: -1,
            alternating_rows: true,
            selection_behavior: selection_behavior::SELECT_CELLS,
            resizable_columns: false,
            resizable_rows: false,
            edit_triggers: edit_trigger::DOUBLE_TAPPED | edit_trigger::EDIT_KEY_PRESSED,
            selection_mode: selection_mode::EXTENDED,
            state: Rc::default(),
        }
    }
}

/// What `TableView.` attaches to a delegate of a table or tree view.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "TableViewAttached")]
pub struct TableViewAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly, object = "TableView")]
    pub view: Option<ObjectId>,
    /// What edits the cell: `edit()` makes one over its delegate.
    #[ljos(notify, object = "Component")]
    pub edit_delegate: Option<ObjectId>,
}

#[ljos_impl]
impl TableViewAttached {
    /// The delegate went to the pool (`reuseItems`).
    #[ljos(signal, name = "pooled")]
    fn pooled();

    /// The delegate came out of the pool to show another cell.
    #[ljos(signal, name = "reused")]
    fn reused();

    /// Sent to the editor of a cell when what it edited is to be kept,
    /// before it closes.
    #[ljos(signal, name = "commit")]
    fn commit();
}

/// The attached object `item` has from `TableView.`, if it ever asked
/// for one.
pub(crate) fn attached_of(e: &Engine, item: ObjectId) -> Option<ObjectId> {
    e.existing_attached_object(item, &MetaRef::Static(TableView::static_meta()))
}

/// The view whose delegate `item` is: its parent is the view's content.
fn view_of(e: &Engine, item: ObjectId) -> Option<ObjectId> {
    let parent = |o: ObjectId| e.untrack(|| e.read(o, Item::PARENT.index).as_object());
    let content = parent(item)?;
    let view = parent(content)?;
    (is_a::<TableView>(e, view) && flickable::content_item(e, view) == Some(content))
        .then_some(view)
}

/// Tells a delegate's attached object its view.
fn tell_attached(e: &Engine, view: ObjectId, att: ObjectId) {
    let v = Value::Object(view);
    warn(
        e,
        "attach",
        e.untrack(|| write_computed(e, att, TableViewAttached::VIEW.index, v)),
    );
}

/// `TreeView` (QtQuick): a table of the rows of a tree model that are in
/// sight, the rows under a row shown while it is expanded.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "TreeView", extends = TableView)]
pub struct TreeView {
    #[ljos(base)]
    pub table: TableView,
    /// The row whose rows are the view's top level; the invalid index for
    /// the model's own top level.
    #[ljos(notify, reset)]
    pub root_index: Value,
}

impl Default for TreeView {
    fn default() -> Self {
        Self {
            table: TableView {
                selection_behavior: selection_behavior::SELECT_ROWS,
                edit_triggers: edit_trigger::EDIT_KEY_PRESSED,
                ..TableView::default()
            },
            root_index: Value::Undefined,
        }
    }
}

pub(crate) fn state_of(e: &Engine, view: ObjectId) -> Option<Rc<TableState>> {
    e.with(view, |v: &TableView| v.state.clone()).ok()
}

/// Warns as the view `view`, with its place and the name its type has in
/// the document.
fn warn_of(e: &Engine, view: ObjectId, what: &str) {
    let at = e.declared_at(view).unwrap_or_default();
    let ty = e.warning_type_name(view, &crate::grab::native_name(e, view));
    e.log(LogLevel::Warning, "qml", format!("{at}QML {ty}: {what}"));
}

/// What the engine's delegates call on a table view.
struct Host(ObjectId);

impl ViewHost for Host {
    fn refuses(&self, e: &Engine, object: ObjectId) -> Option<&'static str> {
        (!is_item(e, object)).then_some("Item")
    }

    fn allocated(&self, e: &Engine, index: usize, object: ObjectId) {
        let view = self.0;
        let Some(content) = flickable::content_item(e, view) else {
            return;
        };
        let st = state_of(e, view);
        // Before the delegate's bindings run, so `parent` and what the
        // tree says of the row read right in them, and a required
        // property the view gives counts as given.
        e.batch(|| {
            warn(e, "parent", tree::set_parent_item(e, object, Some(content)));
            stack(e, object, 1.0);
            if let Some(st) = &st {
                let cell = st.delegates().map_or(index, |d| d.cell_at(index));
                layout::decorate(e, view, st, cell, object, true);
            }
            // One its handlers asked for while it was made.
            if let Some(att) = attached_of(e, object) {
                tell_attached(e, view, att);
            }
        });
        // A delegate that takes the press (a TreeViewDelegate) is tapped
        // through its own signals.
        let Some(st) = st.filter(|st| !st.heard.borrow().contains_key(&object)) else {
            return;
        };
        let mut heard = Vec::new();
        for signal in ["clicked", "doubleClicked"] {
            if e.signal_index(object, signal).is_ok() {
                let r = e.connect_by_name(object, signal, move |e, _| {
                    layout::tapped(e, view, object, signal == "doubleClicked");
                });
                warn(e, signal, r.map(|id| heard.push(id)));
            }
        }
        if !heard.is_empty() {
            st.heard.borrow_mut().insert(object, heard);
        }
    }

    fn ready(&self, e: &Engine, _: usize, _: ObjectId) {
        layout::refresh(e, self.0);
    }

    fn again(&self, e: &Engine, _: usize) {
        layout::refresh(e, self.0);
    }

    fn changing(&self, e: &Engine, _: &ModelChange) {
        if let Some(st) = state_of(e, self.0) {
            layout::later(e, self.0, &st);
        }
    }

    fn changed(&self, e: &Engine, change: &ModelChange, gone: &[(usize, ObjectId)]) {
        let Some(st) = state_of(e, self.0) else {
            return;
        };
        for (_, obj) in gone {
            if st.hidden.borrow_mut().remove(obj) {
                crate::views::cull::pool(e, *obj, false);
            }
        }
        st.leaving.borrow_mut().extend(gone.iter().map(|(_, o)| *o));
        edit::follow(e, &st);
        st.rows_changed(e, self.0, change);
    }

    fn destroying(&self, e: &Engine, object: ObjectId) {
        if e.is_alive(object) && is_item(e, object) {
            let _ = tree::set_parent_item(e, object, None);
        }
        if let Some(st) = state_of(e, self.0) {
            if st.hidden.borrow_mut().remove(&object) {
                crate::views::cull::pool(e, object, false);
            }
            // One a model brings lives on, for another view.
            let heard = st.heard.borrow_mut().remove(&object);
            for id in heard.into_iter().flatten() {
                e.disconnect(id);
            }
            edit::forget(e, &st, object);
        }
    }

    fn roles_in_context(&self) -> bool {
        // A delegate with required properties still reads `row`, `model`
        // and the roles by name (observed on qml6).
        true
    }
}

/// Makes the view of `cx` lay out its cells from now on.
fn start(cx: &Cx, is_tree: bool) -> Result<(), EngineError> {
    let (e, me) = (cx.engine, cx.this);
    let st = state_of(e, me).ok_or(EngineError::DeadObject(me))?;
    st.tree.set(is_tree);
    let scope = e.object_scope(me).ok_or(EngineError::DeadObject(me))?;
    st.trigger
        .set(Some(e.graph().property(scope, Value::Int(0))?));
    st.laid.set(Some(e.graph().property(scope, Value::Int(0))?));
    st.synced_at.set((f64::NAN, f64::NAN));
    let delegates = ViewDelegates::new(me, Rc::new(Host(me)));
    *st.delegates.borrow_mut() = Some(delegates.clone());

    // The root a tree starts with is no change of it (qml6): the invalid
    // index is what it reads as, not what it is set to. A binding that read
    // it while the view was made read nothing, though, and is told.
    if is_tree && crate::item::is_unset(e, me, TreeView::ROOT_INDEX.index) {
        let p = TreeView::ROOT_INDEX.index;
        let g = e.graph();
        let read = e
            .observers_of(me, p)
            .iter()
            .any(|o| g.kind(*o) != Some(NodeKind::Effect));
        let none = e.invalid_model_index();
        let made = if read {
            e.write_internal(me, p, none, WriteKind::Initial)
        } else {
            e.make_on_read(me, p, move |_| none)
        };
        warn(e, "rootIndex", made);
    }

    // A new model, delegate or root: every cell is made again. A model
    // equal to the one shown is not new (qml6).
    let source = st.clone();
    let seen = ljos_engine::ModelSeen::default();
    let others = e.graph().property(scope, Value::Int(0))?;
    let told = Rc::downgrade(&st);
    st.cells.subscribe(Rc::new(move |e: &Engine, change| {
        let Some(st) = told.upgrade() else {
            return;
        };
        if matches!(change, ModelChange::ModelReset) && st.read_again() {
            crate::item::bump_node(e, others);
        }
        // With nothing to make delegates there is no source that tells the
        // host, and the view still says how many rows there are.
        let bare = st.delegates().is_none_or(|d| d.all.model().is_none());
        if bare && !matches!(change, ModelChange::DataChanged { .. }) {
            st.rows_changed(e, me, change);
        }
    }));
    let taking = e.effect_in(me, move |e| {
        let model = e.get(me, TableView::MODEL).unwrap_or_default();
        let delegate = e.get(me, TableView::DELEGATE).ok().flatten();
        let root = if is_tree {
            e.read(me, TreeView::ROOT_INDEX.index)
        } else {
            Value::Undefined
        };
        // A model made in completion, after the view, is read when made.
        let generation = e.track_model(&model);
        let other = e.graph().get(others);
        e.untrack(|| {
            let rest = models::rest(delegate, generation, [root.clone(), other]);
            match seen.fresh(e, &model, rest) {
                Fresh::Same => return,
                Fresh::Remade => {}
                Fresh::Model => source.new_model.set(true),
            }
            let object = e.plain(&model).as_object();
            let list =
                models::model_of(e, &model).unwrap_or_else(|| e.model_from_value(&model, Some(me)));
            // An editor does not outlive its model, nor commit to the new.
            edit::close(e, me, &source, false);
            source.read_of.take();
            source.model.set(object);
            // The rows of a model that brings what shows them are a list
            // to a table, and nothing to a tree (observed on qml6). What a
            // proxy has is data to a tree, whatever is behind it.
            let proxy = object.is_some_and(|o| is_a::<SortFilterProxyModel>(e, o));
            let brings = list.delegate_source() != DelegateSource::View && !(is_tree && proxy);
            if brings && is_tree {
                warn_of(
                    e,
                    me,
                    "TreeView only accepts a model of type QAbstractItemModel",
                );
            }
            let brought = (brings && !is_tree).then(|| list.clone());
            let read_of = (!is_tree).then(|| list.clone());
            // No model: no rows, and no columns in a tree; a table has
            // one column still (observed on qml6).
            let tree = if brings {
                brought.clone().map(cells::list_of)
            } else {
                (!model.is_nullish() || !is_tree).then(|| cells::tree_of(list))
            };
            let root = e
                .model_index_place(&root, object)
                .map(|p| p.iter().map(|(r, _)| *r as usize).collect())
                .unwrap_or_default();
            source.heights.borrow_mut().clear();
            source.widths.borrow_mut().clear();
            columns::forget(&source);
            source.cells.set_tree(tree, root);
            // The delegates go with the old source, hidden or not.
            for obj in source.hidden.take() {
                crate::views::cull::pool(e, obj, false);
            }
            for id in source.heard.take().into_values().flatten() {
                e.disconnect(id);
            }
            source.leaving.borrow_mut().clear();
            source.brought.set(brought.is_some());
            delegates.set_yields_shown_rows(brought.is_some());
            *source.brought_roles.borrow_mut() =
                brought.as_ref().map(|m| m.role_names()).unwrap_or_default();
            match brought {
                // Its delegate is the model's own, whatever the table's.
                // The cells heard of the model first, and are in step
                // when the delegates are told.
                Some(rows) => delegates.set_source(e, Some(rows), None),
                None => {
                    let cells: Rc<dyn ItemModel> = source.cells.clone();
                    delegates.set_source(e, Some(cells), delegate);
                }
            }
            *source.read_of.borrow_mut() = read_of;
            source.told.other_cells();
            layout::bump(e, &source);
        });
    })?;
    st.source.set(Some(taking));

    // A selection model without a model is of the view's.
    e.effect_in(me, move |e| {
        let Some(sm) = e.get(me, TableView::SELECTION_MODEL).ok().flatten() else {
            return;
        };
        let model = e.read(me, TableView::MODEL.index);
        let theirs = e.read(sm, ItemSelectionModel::MODEL.index);
        if theirs.is_nullish() && !model.is_nullish() {
            e.untrack(|| {
                warn(
                    e,
                    "selectionModel",
                    e.write_internal(
                        sm,
                        ItemSelectionModel::MODEL.index,
                        model,
                        WriteKind::Imperative,
                    ),
                );
            });
        }
    })?;

    let lay = st.clone();
    e.effect_in(me, move |e| {
        layout::read_inputs(e, me, &lay);
        e.untrack(|| {
            layout::follow(e, me, &lay);
            if layout::waits(&lay) {
                layout::tell_selection(e, me, &lay);
            } else {
                layout::pass(e, me, &lay);
            }
        });
        layout::read_sizes(e, &lay);
    })?;
    e.once_completed(move |e| told::made(e, me));
    Ok(())
}

/// A cell as QML names it: `Qt.point(column, row)`.
fn cell_of(e: &Engine, v: &Value) -> Option<(i64, i64)> {
    match e.plain(v) {
        Value::Point(p) => Some((p.x as i64, p.y as i64)),
        Value::IntPoint(p) => Some((i64::from(p.x), i64::from(p.y))),
        Value::Size(s) => Some((s.width as i64, s.height as i64)),
        other => Some((
            other.get("x")?.to_number() as i64,
            other.get("y")?.to_number() as i64,
        )),
    }
}

/// The view's row and column, when there is such a cell.
fn in_range(st: &TableState, row: i64, column: i64) -> Option<(usize, usize)> {
    let (row, column) = (usize::try_from(row).ok()?, usize::try_from(column).ok()?);
    (row < st.cells.line_count() && column < st.cells.columns()).then_some((row, column))
}

/// The change hook of `rowHeightProvider`.
fn row_heights_changed(cx: &Cx<'_>, _: PropIndex) {
    if let Some(st) = state_of(cx.engine, cx.this) {
        layout::ask_hidden_rows(&st);
        st.told.other_cells();
    }
}

/// The change hook of `syncView`: the view that closes a ring is the one
/// that was given its view last.
fn sync_view_changed(cx: &Cx<'_>, _: PropIndex) {
    if let Some(st) = state_of(cx.engine, cx.this) {
        layout::tell_ring(cx.engine, cx.this, &st);
    }
}

/// The change hook of `columnWidthProvider`.
fn column_widths_changed(cx: &Cx<'_>, _: PropIndex) {
    if let Some(st) = state_of(cx.engine, cx.this) {
        columns::forget(&st);
        st.told.other_cells();
    }
}

/// The cells are in another order: the delegates of a model that brings
/// them are not told, as their rows are where they were in it.
fn relay(e: &Engine, st: &TableState) {
    columns::ask_anew(st);
    st.told.other_cells();
    layout::bump(e, st);
    if st.brought.get() {
        st.heights.borrow_mut().clear();
        st.widths.borrow_mut().clear();
        edit::follow(e, st);
    }
}

/// Whether a cell of row or column `line` has a delegate; `line_of` says
/// which one a cell is in, by its index and how many columns there are.
fn is_line_loaded(cx: &Cx, line: i32, line_of: impl Fn(usize, usize) -> usize) -> bool {
    let Some(st) = state_of(cx.engine, cx.this) else {
        return false;
    };
    let (Some(d), Ok(line)) = (st.delegates(), usize::try_from(line)) else {
        return false;
    };
    let cols = st.cells.columns();
    let live = d.live(cx.engine);
    cols > 0 && live.iter().any(|(i, _)| line_of(*i, cols) == line)
}

/// Moves the view's row or column `source` to `destination`; a move out
/// of range is ignored, as on qml6.
fn reorder(cx: &Cx, columns: bool, source: i32, destination: i32) {
    let (e, me) = (cx.engine, cx.this);
    let (Some(st), Ok(from), Ok(to)) = (
        state_of(e, me),
        usize::try_from(source),
        usize::try_from(destination),
    ) else {
        return;
    };
    let moved = st.cells.move_line(e, columns, from, to);
    if moved.is_empty() {
        return;
    }
    relay(e, &st);
    let signal = if columns { "columnMoved" } else { "rowMoved" };
    for (logical, old, new) in moved {
        let args = [logical, old, new].map(|i| Value::Int(i as i32));
        warn(e, signal, e.emit_by_name(me, signal, &args).map(drop));
    }
}

/// The model index of cell `(row, column)`.
fn index_of_cell(e: &Engine, st: &TableState, row: usize, column: usize) -> Value {
    let Some(line) = st.cells.line(row) else {
        return e.invalid_model_index();
    };
    let mut place: Vec<(i32, i32)> = line.path.iter().map(|r| (*r as i32, 0)).collect();
    if let Some(last) = place.last_mut() {
        last.1 = st.cells.logical_column(column) as i32;
    }
    e.model_index(st.model.get(), &place)
}

/// The view's row and column of a model index, when it is in sight.
fn cell_of_index(e: &Engine, st: &TableState, index: &Value) -> Option<(usize, usize)> {
    let place = e.model_index_place(index, st.model.get())?;
    let path: Vec<usize> = place.iter().map(|(r, _)| *r as usize).collect();
    let column = st.cells.visual_column(place.last()?.1 as usize);
    Some((st.cells.row_of(&path)?, column))
}

fn delegate_at(e: &Engine, me: ObjectId, row: i64, column: i64) -> Value {
    let Some(st) = state_of(e, me) else {
        return Value::Null;
    };
    in_range(&st, row, column)
        .and_then(|(r, c)| st.delegates()?.object_at(e, r * st.cells.columns() + c))
        .filter(|o| is_item(e, *o) && !edit::is_away(&st, *o))
        .map_or(Value::Null, Value::Object)
}

#[ljos_impl]
impl TableView {
    /// A `TreeView` starts as a tree, from its own completion.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let tree = cx
            .engine
            .untrack(|| cx.engine.with::<TreeView, _>(cx.this, |_| ()))
            .is_ok();
        start(cx, tree)
    }

    /// `forceLayout()`: lays the cells out once more. A handler of
    /// `layoutChanged` cannot.
    #[ljos(invokable, name = "forceLayout")]
    fn force_layout(cx: &Cx) {
        if let Some(st) = state_of(cx.engine, cx.this) {
            if !st.told.force() {
                warn_of(
                    cx.engine,
                    cx.this,
                    "Cannot do an immediate re-layout during an ongoing layout!",
                );
                return;
            }
            layout::ask_hidden_rows(&st);
            columns::ask_anew(&st);
        }
        layout::refresh(cx.engine, cx.this);
    }

    /// `itemAtCell(cell)` or `itemAtCell(column, row)`: the delegate of a
    /// cell in sight, `null` for any other.
    #[ljos(invokable, reads_only, name = "itemAtCell", object = "Item")]
    fn item_at_cell(cx: &Cx, cell: Value, row: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let (column, row) = if row.is_nullish() {
            match cell_of(e, &cell) {
                Some(c) => c,
                None => return Value::Null,
            }
        } else {
            (cell.to_number() as i64, row.to_number() as i64)
        };
        delegate_at(e, me, row, column)
    }

    /// `itemAtIndex(index)`: the delegate of the cell of a model index.
    #[ljos(invokable, name = "itemAtIndex", object = "Item")]
    fn item_at_index(cx: &Cx, index: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let Some(st) = state_of(e, me) else {
            return Value::Null;
        };
        match cell_of_index(e, &st, &index) {
            Some((r, c)) => delegate_at(e, me, r as i64, c as i64),
            None => Value::Null,
        }
    }

    /// `cellAtPosition(point)` or `cellAtPosition(x, y)`: the cell under
    /// a point of the view; `(-1, -1)` for none.
    #[ljos(invokable, reads_only, name = "cellAtPosition")]
    fn cell_at_position(cx: &Cx, at: Value, y: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let (x, y) = match (e.plain(&at), y.is_nullish()) {
            (Value::Point(p), true) => (p.x, p.y),
            (_, false) => (at.to_number(), y.to_number()),
            _ => return Value::int_point(-1, -1),
        };
        let x = x + e.read(me, Flickable::CONTENT_X.index).to_number();
        let y = y + e.read(me, Flickable::CONTENT_Y.index).to_number();
        let Some(st) = state_of(e, me) else {
            return Value::int_point(-1, -1);
        };
        layout::cell_at(&st, x, y).map_or(Value::int_point(-1, -1), |(r, c)| {
            Value::int_point(c as i32, r as i32)
        })
    }

    /// `index(row, column)`: the model index of a cell in sight; the
    /// invalid index for any other.
    #[ljos(invokable)]
    fn index(cx: &Cx, row: i32, column: i32) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let Some(st) = state_of(e, me) else {
            return Value::Undefined;
        };
        match in_range(&st, i64::from(row), i64::from(column)) {
            Some((r, c)) => index_of_cell(e, &st, r, c),
            None => e.invalid_model_index(),
        }
    }

    /// `modelIndex(cell)` or `modelIndex(row, column)`.
    #[ljos(invokable, name = "modelIndex")]
    fn model_index(cx: &Cx, cell: Value, column: Value) -> Value {
        let e = cx.engine;
        let (column, row) = if column.is_nullish() {
            match cell_of(e, &cell) {
                Some(c) => c,
                None => return e.invalid_model_index(),
            }
        } else {
            (column.to_number() as i64, cell.to_number() as i64)
        };
        let (Ok(row), Ok(column)) = (i32::try_from(row), i32::try_from(column)) else {
            return e.invalid_model_index();
        };
        Self::index(cx, row, column)
    }

    /// `cellAtIndex(index)`: the cell of a model index, as
    /// `Qt.point(column, row)`; `(-1, -1)` when it is not in sight.
    #[ljos(invokable, name = "cellAtIndex")]
    fn cell_at_index(cx: &Cx, index: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        state_of(e, me)
            .and_then(|st| cell_of_index(e, &st, &index))
            .map_or(Value::int_point(-1, -1), |(r, c)| {
                Value::int_point(c as i32, r as i32)
            })
    }

    #[ljos(invokable, name = "rowAtIndex")]
    fn row_at_index(cx: &Cx, index: Value) -> i32 {
        let (e, me) = (cx.engine, cx.this);
        state_of(e, me)
            .and_then(|st| cell_of_index(e, &st, &index))
            .map_or(-1, |(r, _)| r as i32)
    }

    #[ljos(invokable, name = "columnAtIndex")]
    fn column_at_index(cx: &Cx, index: Value) -> i32 {
        let (e, me) = (cx.engine, cx.this);
        state_of(e, me)
            .and_then(|st| cell_of_index(e, &st, &index))
            .map_or(-1, |(_, c)| c as i32)
    }

    /// `isRowLoaded(row)`: whether the row has its delegates now.
    #[ljos(invokable, reads_only, name = "isRowLoaded")]
    fn is_row_loaded(cx: &Cx, row: i32) -> bool {
        is_line_loaded(cx, row, |i, cols| i / cols)
    }

    #[ljos(invokable, reads_only, name = "isColumnLoaded")]
    fn is_column_loaded(cx: &Cx, column: i32) -> bool {
        is_line_loaded(cx, column, |i, cols| i % cols)
    }

    /// `columnWidth(column)`: as laid out; -1 for a column that is not
    /// loaded.
    #[ljos(invokable, reads_only, name = "columnWidth")]
    fn column_width(cx: &Cx, column: i32) -> f64 {
        if !Self::is_column_loaded(cx, column) {
            return -1.0;
        }
        state_of(cx.engine, cx.this)
            .and_then(|st| {
                let widths = st.column_x.borrow();
                widths.get(usize::try_from(column).ok()?).map(|c| c.1)
            })
            .unwrap_or(-1.0)
    }

    /// `rowHeight(row)`: as laid out; -1 for a row that is not loaded.
    #[ljos(invokable, reads_only, name = "rowHeight")]
    fn row_height(cx: &Cx, row: i32) -> f64 {
        let (e, me) = (cx.engine, cx.this);
        if !Self::is_row_loaded(cx, row) {
            return -1.0;
        }
        state_of(e, me)
            .and_then(|st| st.heights.borrow().get(row as usize).copied())
            .filter(|h| !h.is_nan())
            .unwrap_or(-1.0)
    }

    /// `setColumnWidth(column, width)`: the width the next layout gives
    /// the column; a negative one takes it away.
    #[ljos(invokable, name = "setColumnWidth")]
    fn set_column_width(cx: &Cx, column: i32, width: f64) {
        if let Ok(column) = usize::try_from(column) {
            resize::set(cx.engine, cx.this, resize::COLUMNS, column, width);
        }
    }

    /// `setRowHeight(row, height)`: as `setColumnWidth`, for a row.
    #[ljos(invokable, name = "setRowHeight")]
    fn set_row_height(cx: &Cx, row: i32, height: f64) {
        if let Ok(row) = usize::try_from(row) {
            resize::set(cx.engine, cx.this, resize::ROWS, row, height);
        }
    }

    /// `explicitColumnWidth(column)`: as set; -1 for none.
    #[ljos(invokable, reads_only, name = "explicitColumnWidth")]
    fn explicit_column_width(cx: &Cx, column: i32) -> f64 {
        usize::try_from(column).map_or(-1.0, |c| {
            resize::explicit(cx.engine, cx.this, resize::COLUMNS, c)
        })
    }

    /// `explicitRowHeight(row)`: as set; -1 for none.
    #[ljos(invokable, reads_only, name = "explicitRowHeight")]
    fn explicit_row_height(cx: &Cx, row: i32) -> f64 {
        usize::try_from(row).map_or(-1.0, |r| {
            resize::explicit(cx.engine, cx.this, resize::ROWS, r)
        })
    }

    /// `clearColumnWidths()`: takes the explicit widths away.
    #[ljos(invokable, name = "clearColumnWidths")]
    fn clear_column_widths(cx: &Cx) {
        resize::clear(cx.engine, cx.this, resize::COLUMNS);
    }

    /// `clearRowHeights()`: takes the explicit heights away.
    #[ljos(invokable, name = "clearRowHeights")]
    fn clear_row_heights(cx: &Cx) {
        resize::clear(cx.engine, cx.this, resize::ROWS);
    }

    /// `implicitColumnWidth(column)`: the widest of its delegates; -1 for
    /// a column that is not loaded.
    #[ljos(invokable, reads_only, name = "implicitColumnWidth")]
    fn implicit_column_width(cx: &Cx, column: i32) -> f64 {
        usize::try_from(column).map_or(-1.0, |c| {
            resize::implicit(cx.engine, cx.this, resize::COLUMNS, c)
        })
    }

    /// `implicitRowHeight(row)`: the tallest of its delegates; -1 for a
    /// row that is not loaded.
    #[ljos(invokable, reads_only, name = "implicitRowHeight")]
    fn implicit_row_height(cx: &Cx, row: i32) -> f64 {
        usize::try_from(row).map_or(-1.0, |r| {
            resize::implicit(cx.engine, cx.this, resize::ROWS, r)
        })
    }

    /// `positionViewAtRow(row, mode)`: brings the row into sight.
    #[ljos(invokable, name = "positionViewAtRow")]
    fn position_view_at_row(cx: &Cx, row: i32, _mode: Value) {
        layout::show_row(cx.engine, cx.this, row);
    }

    /// `positionViewAtCell(cell, mode)`: brings the cell's row into
    /// sight.
    #[ljos(invokable, name = "positionViewAtCell")]
    fn position_view_at_cell(cx: &Cx, cell: Value, _mode: Value) {
        if let Some((_, row)) = cell_of(cx.engine, &cell) {
            layout::show_row(cx.engine, cx.this, row as i32);
        }
    }

    /// `positionViewAtIndex(index, mode)`.
    #[ljos(invokable, name = "positionViewAtIndex")]
    fn position_view_at_index(cx: &Cx, index: Value, _mode: Value) {
        let row = Self::row_at_index(cx, index);
        layout::show_row(cx.engine, cx.this, row);
    }

    /// `edit(index)`: opens an editor on the cell of a model index,
    /// whatever `editTriggers` say, committing the one open.
    #[ljos(invokable, name = "edit")]
    fn edit(cx: &Cx, index: Value) {
        edit::edit_index(cx.engine, cx.this, &index);
    }

    /// `closeEditor()`: closes the open editor without a commit.
    #[ljos(invokable, name = "closeEditor")]
    fn close_editor(cx: &Cx) {
        if let Some(st) = state_of(cx.engine, cx.this) {
            edit::close(cx.engine, cx.this, &st, false);
        }
    }

    /// The layout changed.
    /// `moveColumn(source, destination)`: shows the view's column `source`
    /// at `destination`, the columns between shifting over. The model is
    /// not changed: `index()` and `cellAtIndex()` map between the two.
    #[ljos(invokable, name = "moveColumn")]
    fn move_column(cx: &Cx, source: i32, destination: i32) {
        reorder(cx, true, source, destination);
    }

    #[ljos(invokable, name = "moveRow")]
    fn move_row(cx: &Cx, source: i32, destination: i32) {
        reorder(cx, false, source, destination);
    }

    /// The columns in the model's order again; nothing is told.
    #[ljos(invokable, name = "clearColumnReordering")]
    fn clear_column_reordering(cx: &Cx) {
        if let Some(st) = state_of(cx.engine, cx.this) {
            st.cells.clear_order(cx.engine, true);
            relay(cx.engine, &st);
        }
    }

    #[ljos(invokable, name = "clearRowReordering")]
    fn clear_row_reordering(cx: &Cx) {
        if let Some(st) = state_of(cx.engine, cx.this) {
            st.cells.clear_order(cx.engine, false);
            relay(cx.engine, &st);
        }
    }

    /// Told for each column a `moveColumn` put somewhere else, in the
    /// model's order.
    #[ljos(signal, name = "columnMoved")]
    fn column_moved(logical_index: i32, old_visual_index: i32, new_visual_index: i32);

    #[ljos(signal, name = "rowMoved")]
    fn row_moved(logical_index: i32, old_visual_index: i32, new_visual_index: i32);

    /// The cells were laid out otherwise: told at once for `forceLayout()`
    /// and where a scroll brings a row or column in or takes one out, else
    /// once for all that changed until the next frame.
    #[ljos(signal, name = "layoutChanged")]
    fn layout_changed();
}

/// The tree path of the view's row `row`, when there is such a row.
fn path_at(e: &Engine, view: ObjectId, row: i32) -> Option<(Rc<TableState>, Vec<usize>, bool)> {
    let st = state_of(e, view)?;
    let line = st.cells.line(usize::try_from(row).ok()?)?;
    Some((st, line.path, line.has_children))
}

/// Takes the rows newly in sight, which the scene has laid out. The
/// delegates there are say at once whether their row is expanded (qml6).
fn settle(e: &Engine, view: ObjectId, st: &TableState) {
    st.cells.update(e);
    layout::tell_expanded(e, st);
    layout::later(e, view, st);
}

#[ljos_impl]
impl TreeView {
    /// `depth(row)`: how far below the root the row is; -1 for a row the
    /// view does not have.
    #[ljos(invokable, reads_only)]
    fn depth(cx: &Cx, row: i32) -> i32 {
        let st = state_of(cx.engine, cx.this);
        st.and_then(|st| st.cells.line(usize::try_from(row).ok()?))
            .map_or(-1, |l| l.depth as i32)
    }

    #[ljos(invokable, reads_only, name = "isExpanded")]
    fn is_expanded(cx: &Cx, row: i32) -> bool {
        path_at(cx.engine, cx.this, row).is_some_and(|(st, path, _)| st.cells.is_expanded(&path))
    }

    /// `expand(row)`: shows the rows under the row. A row without rows
    /// under it is expanded too, and heard as such, though no rows come
    /// (both observed on qml6).
    #[ljos(invokable)]
    fn expand(cx: &Cx, row: i32) {
        let (e, me) = (cx.engine, cx.this);
        let Some((st, path, _)) = path_at(e, me, row) else {
            return;
        };
        if !st.cells.set_expanded(&path, true) {
            return;
        }
        st.cells.fetch_more(e, &path);
        settle(e, me, &st);
        let r = e.emit_by_name(me, "expanded", &[Value::Int(row), Value::Int(1)]);
        warn(e, "expanded", r);
    }

    /// `collapse(row)`: hides the rows under the row.
    #[ljos(invokable)]
    fn collapse(cx: &Cx, row: i32) {
        let (e, me) = (cx.engine, cx.this);
        let Some((st, path, _)) = path_at(e, me, row) else {
            return;
        };
        if !st.cells.set_expanded(&path, false) {
            return;
        }
        settle(e, me, &st);
        let r = e.emit_by_name(me, "collapsed", &[Value::Int(row), Value::Bool(false)]);
        warn(e, "collapsed", r);
    }

    #[ljos(invokable, name = "toggleExpanded")]
    fn toggle_expanded(cx: &Cx, row: i32) {
        if Self::is_expanded(cx, row) {
            Self::collapse(cx, row);
        } else {
            Self::expand(cx, row);
        }
    }

    /// `expandRecursively(row, depth)`: expands the row and the rows
    /// under it `depth` levels down; every row of the tree for row -1,
    /// every level for depth -1.
    #[ljos(invokable, name = "expandRecursively")]
    fn expand_recursively(cx: &Cx, row: Value, depth: Value) {
        let (e, me) = (cx.engine, cx.this);
        let Some(st) = state_of(e, me) else {
            return;
        };
        let Some(tree) = st.cells.tree() else {
            return;
        };
        let row = if row.is_nullish() {
            -1
        } else {
            row.to_number() as i32
        };
        let depth = if depth.is_nullish() {
            -1
        } else {
            depth.to_number() as i32
        };
        let start = if row < 0 {
            st.cells.root()
        } else {
            match st.cells.line(row as usize) {
                Some(l) => {
                    st.cells.set_expanded(&l.path, true);
                    st.cells.fetch_more(e, &l.path);
                    l.path
                }
                None => return,
            }
        };
        // Levels below the start: the start itself is one when a row.
        let levels = if depth < 0 {
            usize::MAX
        } else {
            (depth as usize).saturating_sub(usize::from(row >= 0))
        };
        // A row whose rows are not read yet is expanded and asked for
        // them; they come later, and the levels under them stay as the
        // model gives them.
        fn go(
            e: &Engine,
            tree: &dyn ljos_engine::ItemTree,
            cells: &Cells,
            path: &mut Vec<usize>,
            left: usize,
        ) {
            if left == 0 {
                return;
            }
            for r in 0..tree.row_count(path) {
                path.push(r);
                if tree.has_children(path) {
                    cells.set_expanded(path, true);
                    cells.fetch_more(e, path);
                    go(e, tree, cells, path, left - 1);
                }
                path.pop();
            }
        }
        go(e, &*tree, &st.cells, &mut start.clone(), levels);
        settle(e, me, &st);
        let r = e.emit_by_name(me, "expanded", &[Value::Int(row), Value::Int(depth)]);
        warn(e, "expanded", r);
    }

    /// `collapseRecursively(row)`: collapses the row and every row under
    /// it; every row of the tree for row -1.
    #[ljos(invokable, name = "collapseRecursively")]
    fn collapse_recursively(cx: &Cx, row: Value) {
        let (e, me) = (cx.engine, cx.this);
        let Some(st) = state_of(e, me) else {
            return;
        };
        let row = if row.is_nullish() {
            -1
        } else {
            row.to_number() as i32
        };
        if row < 0 {
            st.cells.collapse_under(&st.cells.root());
        } else {
            let Some(l) = st.cells.line(row as usize) else {
                return;
            };
            st.cells.set_expanded(&l.path, false);
            st.cells.collapse_under(&l.path);
        }
        settle(e, me, &st);
        let r = e.emit_by_name(me, "collapsed", &[Value::Int(row), Value::Bool(true)]);
        warn(e, "collapsed", r);
    }

    /// `expandToIndex(index)`: expands every row above the item of a
    /// model index, so it is in sight. Heard once, for the row at the
    /// view's top level, with how many levels were opened (observed on
    /// qml6).
    #[ljos(invokable, name = "expandToIndex")]
    fn expand_to_index(cx: &Cx, index: Value) {
        let (e, me) = (cx.engine, cx.this);
        let Some(st) = state_of(e, me) else {
            return;
        };
        let Some(place) = e.model_index_place(&index, st.model.get()) else {
            return;
        };
        let path: Vec<usize> = place.iter().map(|(r, _)| *r as usize).collect();
        let root = st.cells.root();
        if path.len() <= root.len() + 1 || !path.starts_with(&root) {
            return;
        }
        let above = &path[..path.len() - 1];
        for n in root.len() + 1..=above.len() {
            st.cells.set_expanded(&above[..n], true);
            st.cells.fetch_more(e, &above[..n]);
        }
        let top = st
            .cells
            .row_of(&path[..root.len() + 1])
            .map_or(-1, |r| r as i32);
        settle(e, me, &st);
        let levels = (above.len() - root.len()) as i32;
        let r = e.emit_by_name(me, "expanded", &[Value::Int(top), Value::Int(levels)]);
        warn(e, "expanded", r);
    }

    /// A row was expanded: `depth` levels of it, -1 for all.
    #[ljos(signal, name = "expanded")]
    fn expanded(row: i32, depth: i32);

    #[ljos(signal, name = "collapsed")]
    fn collapsed(row: i32, recursively: bool);
}

/// Registers the views.
pub(crate) fn register(engine: &Engine) {
    for meta in [TableView::static_meta(), TreeView::static_meta()] {
        engine.register_type("QtQuick", Version::new(2, 15), MetaRef::Static(meta));
    }
    let meta = MetaRef::Static(TableView::static_meta());
    // A focus scope, as on qml6: an editor or a delegate's item keeps
    // its focus when the view gets it back.
    crate::focus::register_focus_scope(engine, meta.clone());
    crate::keys::register_key_item(engine, meta.clone(), nav::key_hooks());
    crate::pointer_item::register_pointer_item(engine, meta, nav::pointer_hooks());
    engine.on_attached_created_of::<TableViewAttached>(|e, item, att| {
        if let Some(view) = view_of(e, item) {
            tell_attached(e, view, att);
        }
        true
    });
}
