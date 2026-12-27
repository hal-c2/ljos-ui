//! `ObjectModel` and `DelegateModel` (QtQml.Models): the two models that
//! say themselves what shows their rows.
//!
//! The rows of an [`ObjectModel`] are items that exist already; a view
//! puts each where its row is and makes nothing. A [`DelegateModel`] is a
//! model together with the delegate of its rows; a view makes that
//! delegate for the rows it shows. Both are what a control hands the view
//! inside it: a menu its items, a combo box the rows of its popup.
//!
//! They live here and not with the engine's other models because a view is
//! what they are for; the engine's part is [`ObjectRows`] and
//! [`DelegateRows`], which any other reader of a model sees as rows too.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use ljos_engine::{
    Atom, Cx, DelegateRows, Difference, Engine, EngineError, Fresh, ItemModel, LjosList,
    LjosObject, LjosType, MetaRef, ModelChange, ObjectId, ObjectRows, QtObject, RowsEdit, Value,
    ljos_impl,
};

use super::delegate_groups::{self, GroupState, count_of, index_of, strings_of};
use super::group_item;
use crate::item::{is_a, write_computed};

/// `ObjectModel` (QtQml.Models): a list of items that a view shows as
/// they are.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQml.Models",
    name = "ObjectModel",
    extends = QtObject,
    attached = ObjectModelAttached,
    default = "children"
)]
pub struct ObjectModel {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub count: i32,
    #[ljos(
        notify,
        list,
        append = child_append,
        insert = child_insert,
        remove = child_remove,
        holds = "QtObject"
    )]
    pub children: LjosList,
    #[ljos(skip)]
    pub(crate) rows: Rc<ObjectRows>,
}

/// `ObjectModel.index`: the row an item occupies, or -1 outside the model.
#[derive(Debug, LjosObject)]
#[ljos(name = "ObjectModelAttached")]
pub struct ObjectModelAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub index: i32,
}

impl Default for ObjectModelAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            index: -1,
        }
    }
}

fn child_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let rows = cx.with(|m: &ObjectModel| m.rows.clone())?;
    put(cx.engine, cx.this, &rows, rows.len(), child)
}

/// [`child_append`], with `child` right before `anchor`.
fn child_insert(cx: &Cx, child: ObjectId, anchor: ObjectId) -> Result<(), EngineError> {
    let rows = cx.with(|m: &ObjectModel| m.rows.clone())?;
    let at = rows.index_of(anchor).unwrap_or(rows.len());
    put(cx.engine, cx.this, &rows, at, child)
}

/// Takes the last row of `child` out: a script shortens the list from its
/// end.
fn child_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let rows = cx.with(|m: &ObjectModel| m.rows.clone())?;
    match rows.objects().iter().rposition(|o| *o == child) {
        Some(at) => take(cx.engine, cx.this, &rows, at, 1),
        None => Ok(()),
    }
}

/// Takes `n` rows from `first` out, and tells of it.
fn take(
    e: &Engine,
    model: ObjectId,
    rows: &ObjectRows,
    first: usize,
    n: usize,
) -> Result<(), EngineError> {
    let edits = rows.edits() + 1;
    let gone = rows.remove(e, first, n);
    if gone.is_empty() {
        return Ok(());
    }
    let edit = RowsEdit {
        gone,
        places: first..rows.len(),
        edits,
    };
    sync(e, model, rows, &edit)
}

/// Makes `object` row `at`, and tells of it.
fn put(
    e: &Engine,
    model: ObjectId,
    rows: &ObjectRows,
    at: usize,
    object: ObjectId,
) -> Result<(), EngineError> {
    rows.insert(e, at, object);
    sync(e, model, rows, &placed(rows, at..rows.len()))
}

/// What is left to tell of the rows' last change, which took none out: the
/// `places` that may show another object.
fn placed(rows: &ObjectRows, places: Range<usize>) -> RowsEdit {
    RowsEdit {
        gone: Vec::new(),
        places,
        edits: rows.edits(),
    }
}

/// Brings the items' `index`, `count` and `children` in step with the
/// rows after `edit`, and tells of them in that order. Only the indexes
/// `edit` names are written: the rows before it are as they were.
///
/// As in qml6, an item that is gone is told while the model still has its
/// old number of rows, and one whose place is another reads the new number.
///
/// Qt 6.12: an object in several rows that leaves one has no index then,
/// though the others show it, until a change gives one of those its place.
fn sync(
    e: &Engine,
    model: ObjectId,
    rows: &ObjectRows,
    edit: &RowsEdit,
) -> Result<(), EngineError> {
    let attached = MetaRef::Static(ObjectModel::static_meta());
    for item in &edit.gone {
        // Who was told of the change, or of an item here, may have put it
        // back.
        if rows.edits() != edit.edits && rows.index_of(*item).is_some() {
            continue;
        }
        if let Some(att) = e.existing_attached_object(*item, &attached) {
            write_computed(e, att, ObjectModelAttached::INDEX.index, Value::Int(-1))?;
        }
    }
    // After the handlers above: one may have changed the model again. Rows
    // of one object that trade places leave the list as it was, and it is
    // told of all the same (qml6).
    let children = rows
        .with_objects(|now| e.list_difference(model, ObjectModel::CHILDREN.index, now))
        .unwrap_or(Difference {
            at: 0,
            gone: 0,
            put: Vec::new(),
        });
    let before = e.changes_so_far();
    let batching = e.graph().batching();
    e.batch(|| {
        e.set_internal(model, ObjectModel::COUNT, rows.len() as i32)?;
        e.list_splice(model, ObjectModel::CHILDREN.index, &children)?;
        // One batch runs its handlers in the order they were made in, the
        // model's own before those of its items: the items are told ahead
        // of it, each as its index is written.
        let own = (!batching).then(|| e.own_queue(before));
        let _lift = own.as_ref().map(|own| e.lift_batches(own));
        for index in edit.places.clone() {
            let Some(item) = rows.get(index) else { break };
            let att = e.attached_object(item, &attached)?;
            write_computed(
                e,
                att,
                ObjectModelAttached::INDEX.index,
                Value::Int(index as i32),
            )?;
        }
        Ok(())
    })
}

/// A row number or a count a method was given: a whole number that is
/// not negative.
fn whole(v: &Value) -> Option<usize> {
    let n = v.as_number()?;
    (n >= 0.0 && n.fract() == 0.0).then_some(n as usize)
}

/// A count a method may leave out: one when it does.
fn count_or_one(v: &Value) -> Option<usize> {
    match v {
        Value::Undefined => Some(1),
        v => whole(v),
    }
}

/// The rows of the `ObjectModel` `model`: what a native control that
/// owns one changes it through ([`object_model_changed`] after).
pub fn object_model_rows(e: &Engine, model: ObjectId) -> Option<Rc<ObjectRows>> {
    e.with(model, |m: &ObjectModel| m.rows.clone()).ok()
}

/// The model `obj` is to a view that names it, when it is one: an
/// `ObjectModel`'s or a `DelegateModel`'s rows, or what the engine knows
/// ([`Engine::object_model`]). For an inspector that lists the models.
pub fn model_of_object(e: &Engine, obj: ObjectId) -> Option<Rc<dyn ItemModel>> {
    model_of(e, &Value::Object(obj)).or_else(|| e.object_model(obj))
}

/// Brings what QML reads of the `ObjectModel` `model` (`count`,
/// `children`) in step after its rows followed a native list
/// ([`ObjectRows::follow`]).
pub fn object_model_changed(e: &Engine, model: ObjectId, edit: &RowsEdit) {
    if let Some(rows) = object_model_rows(e, model) {
        let _ = sync(e, model, &rows, edit);
    }
}

#[ljos_impl]
impl ObjectModel {
    /// For every reader of a model that is not a view (a `Repeater`).
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let rows = cx.with(|m: &ObjectModel| m.rows.clone())?;
        cx.engine.set_object_model(cx.this, Some(rows))
    }

    /// `get(index)`: the item of a row; `null` when there is no such row.
    #[ljos(invokable, reads_only)]
    fn get(cx: &Cx, index: Value) -> Value {
        let rows = object_model_rows(cx.engine, cx.this);
        whole(&index)
            .and_then(|i| rows?.get(i))
            .map_or(Value::Null, Value::Object)
    }

    /// `append(object)`: the item is the last row.
    #[ljos(invokable)]
    fn append(cx: &Cx, object: Value) {
        let (Some(rows), Some(o)) = (object_model_rows(cx.engine, cx.this), object.as_object())
        else {
            return;
        };
        let _ = put(cx.engine, cx.this, &rows, rows.len(), o);
    }

    /// `insert(index, object)`: the item is row `index`.
    #[ljos(invokable)]
    fn insert(cx: &Cx, index: Value, object: Value) {
        let (Some(rows), Some(o)) = (object_model_rows(cx.engine, cx.this), object.as_object())
        else {
            return;
        };
        let Some(at) = whole(&index).filter(|i| *i <= rows.len()) else {
            return;
        };
        let _ = put(cx.engine, cx.this, &rows, at, o);
    }

    /// `move(from, to, n = 1)`: `n` rows from `from` start at `to`.
    #[ljos(invokable, name = "move")]
    fn move_rows(cx: &Cx, from: Value, to: Value, count: Value) {
        let Some(rows) = object_model_rows(cx.engine, cx.this) else {
            return;
        };
        let (Some(from), Some(to), Some(n)) = (whole(&from), whole(&to), count_or_one(&count))
        else {
            return;
        };
        if rows.move_rows(cx.engine, from, to, n) && from != to {
            let places = from.min(to)..from.max(to) + n;
            let _ = sync(cx.engine, cx.this, &rows, &placed(&rows, places));
        }
    }

    /// `remove(index, n = 1)`: `n` rows from `index` go. The items stay
    /// alive.
    #[ljos(invokable)]
    fn remove(cx: &Cx, index: Value, count: Value) {
        let Some(rows) = object_model_rows(cx.engine, cx.this) else {
            return;
        };
        let (Some(first), Some(n)) = (whole(&index), count_or_one(&count)) else {
            return;
        };
        if first.checked_add(n).is_some_and(|end| end <= rows.len()) {
            let _ = take(cx.engine, cx.this, &rows, first, n);
        }
    }

    /// `clear()`: no rows. The items stay alive.
    #[ljos(invokable)]
    fn clear(cx: &Cx) {
        if let Some(rows) = object_model_rows(cx.engine, cx.this) {
            let edits = rows.edits() + 1;
            let gone = rows.objects();
            rows.clear(cx.engine);
            if !gone.is_empty() {
                let edit = RowsEdit {
                    gone,
                    places: 0..0,
                    edits,
                };
                let _ = sync(cx.engine, cx.this, &rows, &edit);
            }
        }
    }
}

/// The DelegateModel a group belongs to, and the entries it holds its
/// members among.
type GroupLink = Rc<RefCell<Option<(ObjectId, Rc<GroupState>)>>>;

/// `DelegateModelGroup` (QtQml.Models): a named set of a
/// `DelegateModel`'s items, which items are put in and taken out of and
/// moved about in independently of the model under it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQml.Models",
    name = "DelegateModelGroup",
    extends = QtObject
)]
pub struct DelegateModelGroup {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub count: i32,
    #[ljos(notify)]
    pub name: Atom,
    #[ljos(notify)]
    pub include_by_default: bool,
    /// The DelegateModel this group is a group of, and the entries it
    /// holds its members among: set when that model takes the group.
    #[ljos(skip)]
    pub(crate) link: GroupLink,
}

fn linked_group(cx: &Cx) -> Option<(Rc<GroupState>, String)> {
    linked_model(cx).map(|(_, state, name)| (state, name))
}

/// The DelegateModel a group is of, its groups, and this one's name.
fn linked_model(cx: &Cx) -> Option<(ObjectId, Rc<GroupState>, String)> {
    let link = cx.with(|g: &DelegateModelGroup| g.link.clone()).ok()?;
    let (dm, state) = link.borrow().clone()?;
    let name = state.name_of(cx.this).unwrap_or_else(|| {
        cx.engine
            .read(cx.this, DelegateModelGroup::NAME.index)
            .to_js_string()
            .to_string()
    });
    Some((dm, state, name))
}

#[ljos_impl]
impl DelegateModelGroup {
    #[ljos(signal)]
    fn changed(removed: Value, inserted: Value);

    #[ljos(signal, name = "defaultIncludeChanged")]
    fn default_include_changed();

    /// `get(index)`: the item there, to read and to change its groups
    /// (see [`super::group_item`]). `undefined` for no place of the group.
    #[ljos(invokable)]
    fn get(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        let Some((dm, state, name)) = linked_model(cx) else {
            return Ok(Value::Undefined);
        };
        group_item::get(cx.engine, dm, &state, (cx.this, &name), &index)
    }

    /// `addGroups(index, count, groups)`: the items also belong to
    /// `groups`.
    #[ljos(invokable, name = "addGroups")]
    fn add_groups(cx: &Cx, index: Value, count: Value, groups: Value) {
        if let (Some((state, name)), Some(i), Some(n)) =
            (linked_group(cx), index_of(&index), count_of(&count))
        {
            state.add_groups(cx.engine, &name, i, n, strings_of(cx.engine, &groups));
        }
    }

    /// `removeGroups(index, count, groups)`: the items no longer belong
    /// to `groups`.
    #[ljos(invokable, name = "removeGroups")]
    fn remove_groups(cx: &Cx, index: Value, count: Value, groups: Value) {
        if let (Some((state, name)), Some(i), Some(n)) =
            (linked_group(cx), index_of(&index), count_of(&count))
        {
            state.remove_groups(cx.engine, &name, i, n, strings_of(cx.engine, &groups));
        }
    }

    /// `setGroups(index, count, groups)`: the items belong to `groups`
    /// and to no other group.
    #[ljos(invokable, name = "setGroups")]
    fn set_groups(cx: &Cx, index: Value, count: Value, groups: Value) {
        if let (Some((state, name)), Some(i), Some(n)) =
            (linked_group(cx), index_of(&index), count_of(&count))
        {
            state.set_groups(cx.engine, &name, i, n, strings_of(cx.engine, &groups));
        }
    }

    /// `remove(index, count)`: the items leave this group.
    #[ljos(invokable)]
    fn remove(cx: &Cx, index: Value, count: Value) {
        if let (Some((state, name)), Some(i), Some(n)) =
            (linked_group(cx), index_of(&index), count_of(&count))
        {
            state.remove_from_group(cx.engine, &name, i, n);
        }
    }

    /// `move(from, to, count)`: items of this group move to a new place
    /// in it, which is a new place among the DelegateModel's items as a
    /// whole. The model under it is not told.
    #[ljos(invokable, name = "move")]
    fn move_rows(cx: &Cx, from: Value, to: Value, count: Value) {
        if let (Some((state, name)), Some(f), Some(t), Some(n)) = (
            linked_group(cx),
            index_of(&from),
            index_of(&to),
            count_of(&count),
        ) {
            state.move_in_group(cx.engine, &name, f, t, n);
        }
    }

    /// `insert(index)` puts that item of `items` in this group too.
    /// `insert(data, groups?)` and `insert(index, data, groups?)`: a new
    /// item of the data, at the index in this group when one is given and
    /// after its last member when there is none, in the groups named or
    /// in this one.
    #[ljos(invokable)]
    fn insert(cx: &Cx, a: Value, b: Value, c: Value) {
        let Some((state, name)) = linked_group(cx) else {
            return;
        };
        let (index, data, groups) = match index_of(&a) {
            Some(i) => (Some(i), &b, &c),
            None => (None, &a, &b),
        };
        if let (Some(index), Value::Undefined, Value::Undefined) = (index, data, groups) {
            state.add_groups(cx.engine, "items", index, 1, vec![name]);
            return;
        }
        let data = cx
            .engine
            .js_object_entries(data)
            .into_iter()
            .collect::<Vec<_>>();
        if data.is_empty() {
            return;
        }
        let groups = match groups {
            Value::Undefined => None,
            g => Some(strings_of(cx.engine, g)),
        };
        state.insert_entry(cx.engine, &name, index, data, groups);
    }
}

/// What `DelegateModel.` attaches to each delegate it makes: the
/// DelegateModel, the groups its item is in, and its place in the two
/// groups every DelegateModel has.
///
/// Not there: an `in<Group>` and a `<group>Index` for every other group,
/// which Qt names after the groups of the one DelegateModel (see
/// `delegate_groups`).
#[derive(Debug, LjosObject)]
#[ljos(name = "DelegateModelAttached")]
pub struct DelegateModelAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly, object = "DelegateModel")]
    pub model: Option<ObjectId>,
    #[ljos(notify)]
    pub groups: Value,
    #[ljos(notify, readonly)]
    pub is_unresolved: bool,
    #[ljos(notify)]
    pub in_items: bool,
    #[ljos(notify)]
    pub in_persisted_items: bool,
    #[ljos(notify, readonly)]
    pub items_index: i32,
    #[ljos(notify, readonly)]
    pub persisted_items_index: i32,
}

/// What an object no DelegateModel made reads: it is in no group.
impl Default for DelegateModelAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            model: None,
            groups: Value::list(Vec::new()),
            is_unresolved: false,
            in_items: false,
            in_persisted_items: false,
            items_index: -1,
            persisted_items_index: -1,
        }
    }
}

/// `DelegateModel` (QtQml.Models): a model and the delegate of its rows,
/// with the groups of its items.
///
/// Kept and read back, with no effect: `rootIndex` (there is no model
/// whose rows have children), and `parts`, which is nothing until there is
/// a `Package` for a delegate to be.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQml.Models",
    name = "DelegateModel",
    extends = QtObject,
    attached = DelegateModelAttached,
    default = "delegate"
)]
pub struct DelegateModel {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub model: Value,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub count: i32,
    #[ljos(notify, readonly, object = "DelegateModelGroup")]
    pub items: Option<ObjectId>,
    #[ljos(notify, readonly, object = "DelegateModelGroup")]
    pub persisted_items: Option<ObjectId>,
    #[ljos(list, append = group_append, holds = "DelegateModelGroup")]
    pub groups: LjosList,
    #[ljos(notify, reset)]
    pub filter_on_group: Atom,
    #[ljos(notify, readonly)]
    pub parts: Option<ObjectId>,
    #[ljos(notify)]
    pub root_index: Value,
    #[ljos(skip)]
    pub(crate) rows: Rc<DelegateRows>,
    #[ljos(skip)]
    pub(crate) groups_state: Rc<GroupState>,
    /// A native control gives the rows their model and delegate itself;
    /// the two properties are then only what QML reads back.
    #[ljos(skip)]
    pub(crate) driven: bool,
}

impl Default for DelegateModel {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            model: Value::Undefined,
            delegate: None,
            count: 0,
            items: None,
            persisted_items: None,
            groups: LjosList::new(),
            filter_on_group: Atom::from("items"),
            parts: None,
            root_index: Value::Undefined,
            rows: Rc::default(),
            groups_state: Rc::new(GroupState::default()),
            driven: false,
        }
    }
}

/// The rows of the `DelegateModel` `model`, for the native control that
/// owns it: from this call on the control says what the model and the
/// delegate are ([`DelegateRows::set_model`] and
/// [`DelegateRows::set_component`]), and the object's two properties are
/// no longer read.
pub fn drive_delegate_model(e: &Engine, model: ObjectId) -> Option<Rc<DelegateRows>> {
    e.with_mut(model, |m: &mut DelegateModel| {
        m.driven = true;
        m.rows.clone()
    })
    .ok()
}

/// The two groups every DelegateModel has, made unless it has them: when
/// it completes, or before, when its file gives one of them a member
/// (`items.includeByDefault: false`).
fn ensure_builtin_groups(e: &Engine, dm: ObjectId) -> [Option<ObjectId>; 2] {
    let Ok(state) = e.with(dm, |m: &DelegateModel| m.groups_state.clone()) else {
        return [None, None];
    };
    [
        (DelegateModel::ITEMS, "items", true),
        (DelegateModel::PERSISTED_ITEMS, "persistedItems", false),
    ]
    .map(|(prop, name, include)| {
        let held = e.untrack(|| e.get(dm, prop)).ok().flatten();
        held.or_else(|| {
            let made = builtin_group(e, dm, &state, name, include);
            let _ = e.set_internal(dm, prop, made);
            made
        })
    })
}

/// One of the two groups every DelegateModel has, made for it.
fn builtin_group(
    e: &Engine,
    dm: ObjectId,
    state: &Rc<GroupState>,
    name: &str,
    include_by_default: bool,
) -> Option<ObjectId> {
    let o = e
        .create_native_incomplete(
            DelegateModelGroup {
                object: QtObject::default(),
                count: 0,
                name: Atom::from(name),
                include_by_default,
                link: Rc::new(RefCell::new(Some((dm, state.clone())))),
            },
            Some(dm),
        )
        .ok()?;
    let _ = e.complete(o);
    Some(o)
}

fn list_objects(v: &Value) -> Vec<ObjectId> {
    match v {
        Value::List(items) => items.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    }
}

/// Only appends: with a hook of its own the list lets no script put another
/// group in the place of one, as Qt's does not.
fn group_append(cx: &Cx, group: ObjectId) -> Result<(), EngineError> {
    cx.engine
        .list_push(cx.this, DelegateModel::GROUPS.index, group)
}

#[ljos_impl]
impl DelegateModel {
    /// The signal `filterOnGroup` is told with, under the name Qt gives
    /// it; `filterOnGroupChanged` is there from the property besides.
    #[ljos(signal, name = "filterGroupChanged")]
    fn filter_group_changed();

    #[ljos(signal, name = "defaultGroupsChanged")]
    fn default_groups_changed();

    /// `modelIndex(index)`: kept with `rootIndex`; there is no index of
    /// a tree model to give.
    #[ljos(invokable, name = "modelIndex")]
    fn model_index(_cx: &Cx, _index: Value) -> Value {
        Value::Undefined
    }

    #[ljos(invokable, name = "parentModelIndex")]
    fn parent_model_index(cx: &Cx) -> Value {
        let _ = cx;
        Value::Undefined
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let rows = cx.with(|m: &DelegateModel| m.rows.clone())?;
        let state = cx.with(|m: &DelegateModel| m.groups_state.clone())?;
        state.bind_dm(me);
        // The two groups every DelegateModel has: all its items, and the
        // ones a view lets go of that are kept. Their counts follow the
        // entries from here on.
        let builtins = ensure_builtin_groups(e, me);
        // Delegates are told their entry, so that `DelegateModel.` of a
        // delegate can be answered whenever it is asked for. The rows a
        // native control drives (ComboBox does) are not read through the
        // groups, so its delegates have no entry.
        if !cx.with(|m: &DelegateModel| m.driven)? {
            let watched = state.clone();
            rows.on_allocated(Some(Rc::new(move |e: &Engine, row, object| {
                if let Some(key) = watched.entry_key_at_filtered(row) {
                    delegate_groups::register_delegate(e, me, &watched, object, key);
                }
            })));
            let watched = state.clone();
            rows.on_delegates(
                Some(Rc::new(move |e: &Engine, row, object| {
                    if let Some(key) = watched.entry_key_at_filtered(row) {
                        delegate_groups::register_delegate(e, me, &watched, object, key);
                    }
                })),
                Some(Rc::new(move |e: &Engine, object| {
                    delegate_groups::delegate_released(e, object);
                })),
            );
        }
        e.set_object_model(me, Some(rows.clone()))?;
        // The rows read the model through the groups from now on.
        rows.set_model(e, Some(state.clone() as Rc<dyn ItemModel>));
        let counted = Rc::downgrade(&rows);
        // The model outlives no one: the object holds it, and it holds
        // this listener.
        rows.subscribe(Rc::new(move |e: &Engine, c: &ModelChange| {
            let about = matches!(
                c,
                ModelChange::RowsAboutToBeInserted { .. }
                    | ModelChange::RowsAboutToBeRemoved { .. }
            );
            if let (false, Some(rows)) = (about, counted.upgrade())
                && e.is_alive(me)
            {
                tell_count(e, me, &rows);
            }
        }));
        tell_count(e, me, &rows);
        // What the rows were last read from: a new delegate alone is no
        // new model.
        let mut shown: Option<(Value, u64)> = None;
        let mut shown_filter = String::new();
        e.effect_in(me, move |e| {
            let model = e.get(me, DelegateModel::MODEL).unwrap_or_default();
            let delegate = e.get(me, DelegateModel::DELEGATE).ok().flatten();
            let given = list_objects(&e.read(me, DelegateModel::GROUPS.index));
            let mut customs: Vec<(ObjectId, String, bool)> = Vec::new();
            for g in given {
                if builtins.contains(&Some(g)) || !is_a::<DelegateModelGroup>(e, g) {
                    continue;
                }
                let name = e
                    .read(g, DelegateModelGroup::NAME.index)
                    .to_js_string()
                    .to_string();
                let include = e
                    .read(g, DelegateModelGroup::INCLUDE_BY_DEFAULT.index)
                    .to_boolean();
                customs.push((g, name, include));
            }
            // Its own two groups may be told as well whether they take the
            // new items.
            let own = builtins.map(|g| {
                g.is_some_and(|g| {
                    e.read(g, DelegateModelGroup::INCLUDE_BY_DEFAULT.index)
                        .to_boolean()
                })
            });
            let filter = e
                .read(me, DelegateModel::FILTER_ON_GROUP.index)
                .to_js_string()
                .to_string();
            if e.with(me, |m: &DelegateModel| m.driven).unwrap_or(true) {
                return;
            }
            // One that is given a DelegateModel, itself or another, or an
            // ObjectModel has one row, which is that object, as in Qt
            // 6.11.2: not its rows. What makes items is no list of data.
            let read = match model.as_object().filter(|o| e.is_alive(*o)) {
                Some(o) if is_a::<DelegateModel>(e, o) || is_a::<ObjectModel>(e, o) => {
                    Value::list(vec![model.clone()])
                }
                _ => model.clone(),
            };
            let generation = e.track_model(&read);
            // A model in place of another; with a new generation it is the
            // same one, made meanwhile.
            let fresh = match &shown {
                Some((s, _)) if !s.change_equals(&model) => Fresh::Model,
                Some((_, g)) if *g == generation => Fresh::Same,
                _ => Fresh::Remade,
            };
            shown = Some((model.clone(), generation));
            if shown_filter != filter {
                shown_filter.clone_from(&filter);
                let _ = e.emit_by_name(me, "filterGroupChanged", &[]);
            }
            e.untrack(|| {
                // Every group the model holds is one of its entries'
                // groups, two of its own first, and `groups` reads all
                // of them back in that order.
                let mut defs: Vec<(Option<ObjectId>, String, bool)> = vec![
                    (builtins[0], "items".to_owned(), own[0]),
                    (builtins[1], "persistedItems".to_owned(), own[1]),
                ];
                for (g, _, _) in &customs {
                    let link = Rc::new(RefCell::new(Some((me, state.clone()))));
                    let _ = e.with_mut(*g, |m: &mut DelegateModelGroup| {
                        m.link = link;
                    });
                }
                for (g, name, include) in &customs {
                    // A group the author says takes new items by default
                    // is taken at its word when its name is read back.
                    let include = *include
                        || e.read(*g, DelegateModelGroup::INCLUDE_BY_DEFAULT.index)
                            .to_boolean();
                    defs.push((Some(*g), name.clone(), include));
                }
                state.apply_defs_and_filter(e, defs, filter);
                let all: Vec<Value> = builtins
                    .iter()
                    .flatten()
                    .chain(customs.iter().map(|(g, _, _)| g))
                    .map(|g| Value::Object(*g))
                    .collect();
                let now = list_objects(&e.read(me, DelegateModel::GROUPS.index));
                let want: Vec<ObjectId> = all.iter().filter_map(Value::as_object).collect();
                if now != want {
                    let _ = e.write_internal(
                        me,
                        DelegateModel::GROUPS.index,
                        Value::list(all),
                        ljos_engine::WriteKind::Initial,
                    );
                }
                rows.set_component(e, delegate);
                if fresh != Fresh::Same {
                    fresh.remake(e, me, DelegateModel::MODEL.index, || {
                        state.set_underlying(e, Some(e.model_from_value(&read, Some(me))));
                    });
                }
            });
        })?;
        Ok(())
    }
}

/// `count` is how many delegates the model has to give: none without a
/// `delegate` (Qt 6.11.2). A native control that drives the model makes
/// them itself.
fn tell_count(e: &Engine, dm: ObjectId, rows: &DelegateRows) {
    let gives =
        rows.component().is_some() || e.with(dm, |m: &DelegateModel| m.driven).unwrap_or(false);
    let n = if gives { rows.row_count() as i32 } else { 0 };
    let _ = e.set_internal(dm, DelegateModel::COUNT, n);
}

/// What remakes a view's delegates besides its model, for
/// [`ljos_engine::ModelSeen::fresh`].
pub(crate) fn rest<const N: usize>(
    delegate: Option<ObjectId>,
    generation: u64,
    more: [Value; N],
) -> Vec<Value> {
    let mut rest = vec![
        delegate.map_or(Value::Null, Value::Object),
        Value::Real(generation as f64),
    ];
    rest.extend(more);
    rest
}

/// The model a view shows when `model:` holds one of the two types here.
/// A view asks before it asks the engine: the answer does not depend on
/// which of the two objects was completed first.
pub(crate) fn model_of(e: &Engine, v: &Value) -> Option<Rc<dyn ItemModel>> {
    let o = v.as_object().filter(|o| e.is_alive(*o))?;
    if is_a::<ObjectModel>(e, o) {
        let rows = e.with(o, |m: &ObjectModel| m.rows.clone()).ok()?;
        return Some(rows);
    }
    if is_a::<DelegateModel>(e, o) {
        let rows = e.with(o, |m: &DelegateModel| m.rows.clone()).ok()?;
        return Some(rows);
    }
    None
}

pub(crate) fn register(engine: &Engine) {
    use ljos_engine::{LjosType, MetaRef, Version};
    for meta in [
        ObjectModel::static_meta(),
        DelegateModel::static_meta(),
        DelegateModelGroup::static_meta(),
    ] {
        engine.register_type("QtQml.Models", Version::new(2, 0), MetaRef::Static(meta));
    }
    engine.register_made_when_reached(DelegateModel::static_meta(), |e, model, name| {
        if matches!(name, "items" | "persistedItems") {
            ensure_builtin_groups(e, model);
        }
    });
    engine.on_attached_created_of::<DelegateModelAttached>(|e, item, att| {
        delegate_groups::attached_created(e, item, att);
        true
    });
}
