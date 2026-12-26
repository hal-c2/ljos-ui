//! Building item trees: `parent`, `children`, `resources` and `data`.
//!
//! The engine's visual parent ([`Engine::set_visual_parent`]) is the truth.
//! [`sync_parent`] brings `Item.parent` and the `children`/`data` lists of
//! the old and new parent in step with it; [`crate::register`] runs it
//! from the engine's visual-parent listener, so a reparent from anywhere
//! (a QML `parent:` assignment, the object creator, native code) keeps the
//! lists right. `Item.data` appends go through [`item_data_append`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ljos_engine::{Cx, Engine, EngineError, ObjectId, PropIndex, Value, WriteKind};

use crate::item::{Item, is_item};
use crate::window_root::{owner_for, place_in};

/// The `Item.data` append hook: an `Item` becomes a visual child, anything
/// else a resource that is this item's own from now on. One put in
/// `resources` stays with the owner it has.
pub(crate) fn item_data_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if is_item(e, child) {
        crate::loader::note_child::<crate::loader::Loader>(e, cx.this, child);
        set_parent_item(e, child, Some(cx.this))
    } else {
        own_resource(e, cx.this, child)?;
        keep_resource(e, cx.this, child)?;
        crate::controller::adopt(e, child, place_in(e, cx.this)?)
    }
}

/// The `Item.data` insert hook: [`item_data_append`], with `child` right
/// before `anchor` in the lists it goes to, or at their end when `anchor`
/// is not in them.
pub(crate) fn item_data_insert(
    cx: &Cx,
    child: ObjectId,
    anchor: ObjectId,
) -> Result<(), EngineError> {
    let e = cx.engine;
    if is_item(e, child) {
        crate::loader::note_child::<crate::loader::Loader>(e, cx.this, child);
        set_parent_item_before(e, child, cx.this, anchor).map(drop)
    } else {
        own_resource(e, cx.this, child)?;
        item_resources_insert(cx, child, anchor)?;
        crate::controller::adopt(e, child, place_in(e, cx.this)?)
    }
}

/// The `Item.data` remove hook: a child a script takes out has no parent,
/// anything else is no longer a resource.
pub(crate) fn item_data_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    take_from_data(cx.engine, cx.this, child)
}

/// Takes `child` out of `item`'s `data` as a script that removes it
/// does: a child no longer has a parent, anything else (an item that is
/// only among the resources too) is no longer a resource. One that is both
/// is in `data` twice, and is no child first, as children are the last of
/// Qt's `data`. For a host whose own list is its content item's.
pub fn take_from_data(engine: &Engine, item: ObjectId, child: ObjectId) -> Result<(), EngineError> {
    let item = place_in(engine, item)?;
    if is_child_of(engine, child, item)
        || (is_item(engine, child) && !is_resource(engine, item, child))
    {
        set_parent_item(engine, child, None)
    } else {
        forget_resource(engine, item, child)
    }
}

/// Whether a `parent` of its own places the object given second in the
/// item given first, as an item's does.
type Placed = fn(&Engine, ObjectId, ObjectId) -> bool;

/// What is no item and yet keeps its owner when it is put in the `data` of
/// some items: see [`placed_by_parent`].
#[derive(Default)]
struct PlacedByParent(RefCell<Vec<Placed>>);

/// Has an object keep the owner it has when a script puts it in the `data`
/// of an item, for each item and object `placed` says yes to. A 3D node in
/// a 3D view is one: like an item, and unlike a timer, it is placed there
/// by its `parent`, and outlives the view it was given to.
// Qt 6.11: any other item or control owns a node as it does a timer.
pub fn placed_by_parent(engine: &Engine, placed: Placed) {
    engine
        .extension::<PlacedByParent>()
        .0
        .borrow_mut()
        .push(placed);
}

/// Makes `child`, which is no item, `item`'s own as its `data` takes it.
/// The one place that says so: a host that keeps what it is given in an
/// item of its own (a pane, a window) asks here too.
pub fn own_resource(engine: &Engine, item: ObjectId, child: ObjectId) -> Result<(), EngineError> {
    // A window has what is put in the item of its content.
    let item = owner_for(engine, item);
    // What is declared in the item is its own already.
    if engine.owner(child) == Some(item) {
        return Ok(());
    }
    let placed = engine.extension::<PlacedByParent>();
    if placed.0.borrow().iter().any(|is| is(engine, item, child)) {
        return Ok(());
    }
    engine.adopt(child, item)
}

/// Who is told that an item's `data` changed, by item: `data` has no
/// change signal (Qt's has none), so what shows it as a list of its own
/// (a popup's `contentData`) is told here.
#[derive(Default)]
struct DataFollowers(RefCell<HashMap<ObjectId, Vec<(ObjectId, Told)>>>);

/// What a follower of an item's `data` is told with.
type Told = Rc<dyn Fn(&Engine)>;

/// Tells `f` each time `item`'s `data` changes, on behalf of `follower`,
/// until [`unfollow_data`] or one of the two is gone. A follower follows
/// an item once: following it again replaces what it is told.
pub fn follow_data(engine: &Engine, item: ObjectId, follower: ObjectId, f: Told) {
    let all = engine.extension::<DataFollowers>();
    let mut all = all.0.borrow_mut();
    all.retain(|i, fs| {
        fs.retain(|(o, _)| engine.is_alive(*o));
        engine.is_alive(*i) && !fs.is_empty()
    });
    let fs = all.entry(item).or_default();
    fs.retain(|(o, _)| *o != follower);
    fs.push((follower, f));
}

/// Stops what [`follow_data`] started for `follower` on `item`.
pub fn unfollow_data(engine: &Engine, item: ObjectId, follower: ObjectId) {
    let all = engine.extension::<DataFollowers>();
    let mut all = all.0.borrow_mut();
    if let Some(fs) = all.get_mut(&item) {
        fs.retain(|(o, _)| *o != follower);
        if fs.is_empty() {
            all.remove(&item);
        }
    }
}

/// The `Item.data` change hook: tells the item's followers.
pub(crate) fn data_changed(cx: &Cx, _: PropIndex) {
    let e = cx.engine;
    let all = e.extension::<DataFollowers>();
    let told: Vec<Told> = match all.0.borrow().get(&cx.this) {
        Some(fs) => fs
            .iter()
            .filter(|(o, _)| e.is_alive(*o))
            .map(|(_, f)| f.clone())
            .collect(),
        None => return,
    };
    for f in told {
        f(e);
    }
}

/// The `Item.children` append hook: what a script pushes becomes a child,
/// leaving the parent it had. What is not an item cannot be one.
pub(crate) fn item_children_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    if is_item(cx.engine, child) {
        append_child(cx.engine, child, cx.this)
    } else {
        Ok(())
    }
}

/// Makes `child` the last child of `parent`, one it has already too.
// Qt 6.11: such a child is without a parent on the way, which
// `onParentChanged` hears; one given to `data` stays where it is.
pub(crate) fn append_child(
    engine: &Engine,
    child: ObjectId,
    parent: ObjectId,
) -> Result<(), EngineError> {
    let parent = place_in(engine, parent)?;
    if is_child_of(engine, child, parent) {
        set_parent_item(engine, child, None)?;
        if !engine.is_alive(child) || !engine.is_alive(parent) {
            return Ok(());
        }
    }
    set_parent_item(engine, child, Some(parent))
}

/// The `Item.children` insert hook: [`item_children_append`], right
/// before `anchor`.
pub(crate) fn item_children_insert(
    cx: &Cx,
    child: ObjectId,
    anchor: ObjectId,
) -> Result<(), EngineError> {
    if is_item(cx.engine, child) {
        set_parent_item_before(cx.engine, child, cx.this, anchor).map(drop)
    } else {
        Ok(())
    }
}

/// The `Item.children` remove hook: the item has no parent.
pub(crate) fn item_children_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    set_parent_item(cx.engine, child, None)
}

/// The `Item.resources` append hook: `data` has the resources too. An item
/// stays with the parent it has.
pub(crate) fn item_resources_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    keep_resource(cx.engine, cx.this, child)
}

/// The `Item.resources` insert hook: [`item_resources_append`], right
/// before `anchor`.
pub(crate) fn item_resources_insert(
    cx: &Cx,
    child: ObjectId,
    anchor: ObjectId,
) -> Result<(), EngineError> {
    let e = cx.engine;
    let item = place_in(e, cx.this)?;
    if is_resource(e, item, child) {
        return Ok(());
    }
    e.note_listed(child, item);
    e.batch(|| {
        list_put_before(e, item, Item::RESOURCES.index, child, anchor)?;
        list_put_before(e, item, Item::DATA.index, child, anchor)
    })
}

/// The `Item.resources` remove hook: out of `data` too, and an item keeps
/// its parent.
pub(crate) fn item_resources_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    forget_resource(cx.engine, cx.this, child)
}

/// Puts `item` right before `anchor` in the list `prop` of `obj` as it
/// is, without its hooks, or at its end when `anchor` is not in it: what
/// an insert hook calls for each list it keeps in step.
pub fn list_put_before(
    engine: &Engine,
    obj: ObjectId,
    prop: PropIndex,
    item: ObjectId,
    anchor: ObjectId,
) -> Result<(), EngineError> {
    if !engine.list_insert_before(obj, prop, item, anchor)? {
        engine.list_push(obj, prop, item)?;
    }
    Ok(())
}

/// What QML's default property does with a declared child: appends it to
/// `parent`'s `data`.
pub fn add_data(engine: &Engine, parent: ObjectId, child: ObjectId) -> Result<(), EngineError> {
    engine.list_append(parent, Item::DATA.index, child)
}

/// Sets the visual parent (`Item.parent`): `child` moves to the end of
/// `parent`'s children, or of those of a window's content item when it is a
/// window. Ownership does not change.
pub fn set_parent_item(
    engine: &Engine,
    child: ObjectId,
    parent: Option<ObjectId>,
) -> Result<(), EngineError> {
    crate::window_root::may_move(engine, child, parent)?;
    let parent = parent.map(|p| place_in(engine, p)).transpose()?;
    engine.batch(|| {
        // Refuses a parent inside the item's own subtree, as Qt does.
        engine.set_visual_parent(child, parent)?;
        // A no-op when the listener `register` installs already ran.
        sync_parent(engine, child, parent)
    })
}

/// [`set_parent_item`] for an item that goes right before `anchor` in
/// `parent`'s `children` and `data` instead of at their end (a Repeater's
/// delegate, which sits before the Repeater). At the end when `anchor` is
/// not a child of `parent`.
///
/// `false`, and nothing done, when `child` is a child of `parent` already:
/// moving it among its siblings is the caller's.
pub fn set_parent_item_before(
    engine: &Engine,
    child: ObjectId,
    parent: ObjectId,
    anchor: ObjectId,
) -> Result<bool, EngineError> {
    crate::window_root::may_move(engine, child, Some(parent))?;
    let parent = place_in(engine, parent)?;
    let old = engine.with(child, |i: &Item| i.synced_parent)?;
    if old == Some(parent) {
        return Ok(false);
    }
    if !is_item(engine, parent) {
        // No lists to have a place in.
        set_parent_item(engine, child, Some(parent))?;
        return Ok(true);
    }
    // `children` has the children only: before a resource, an item goes
    // before the first child after it in `data`. Looked for from the end and
    // where the list is: this runs for each delegate a Repeater makes, and
    // a copy would make each cost more the more there are.
    let item_anchor = match engine.untrack(|| engine.read(parent, Item::DATA.index)) {
        Value::List(l) => l
            .iter()
            .rposition(|v| v.as_object() == Some(anchor))
            .and_then(|at| {
                l[at..]
                    .iter()
                    .filter_map(Value::as_object)
                    .find(|o| is_child_of(engine, *o, parent))
            }),
        _ => None,
    };
    // Refused before a list changes. It is out of its old parent's lists
    // before anybody hears that it has a new one.
    let lists = |engine: &Engine| {
        if let Some(o) = old.filter(|o| engine.is_alive(*o) && is_item(engine, *o)) {
            engine.list_remove(o, Item::CHILDREN.index, child)?;
            engine.list_remove(o, Item::DATA.index, child)?;
        }
        // Recorded as in step, so the listener has nothing to append.
        engine.with_mut(child, |i: &mut Item| i.synced_parent = Some(parent))
    };
    engine.batch(|| {
        // Held, so that a change of it is another list.
        let had = engine.peek(parent, Item::CHILDREN.index);
        engine.set_visual_parent_listed(child, parent, item_anchor.unwrap_or(anchor), lists)?;
        // Who heard of it may have moved it on, or on and back, and then it
        // is in the lists of the parent it has.
        let moved = engine.untrack(|| engine.visual_parent(child)) != Some(parent)
            || (engine.peek(parent, Item::CHILDREN.index) != had
                && engine
                    .untrack(|| child_items(engine, parent))
                    .contains(&child));
        drop(had);
        if moved {
            return Ok(());
        }
        // Only now, as what hears of the reparent hides the item with its
        // new parent, before that counts it among its visible children.
        crate::item::follow_children(engine, parent)?;
        for (p, a) in [
            (Item::CHILDREN.index, item_anchor),
            (Item::DATA.index, Some(anchor)),
        ] {
            let placed = match a {
                Some(a) => engine.list_insert_before(parent, p, child, a)?,
                None => false,
            };
            if !placed {
                engine.list_push(parent, p, child)?;
            }
        }
        sync_parent(engine, child, Some(parent))
    })?;
    Ok(true)
}

/// Brings `Item.parent` and the lists of `child`'s previous and new visual
/// parents in step with `parent`, its visual parent. Idempotent. Nothing to
/// do when it has another by now: whatever moved it on has done this.
pub fn sync_parent(
    engine: &Engine,
    child: ObjectId,
    parent: Option<ObjectId>,
) -> Result<(), EngineError> {
    if !engine.is_alive(child)
        || !is_item(engine, child)
        || engine.untrack(|| engine.visual_parent(child)) != parent
    {
        return Ok(());
    }
    if let Some(win) = parent.filter(|p| crate::window_root::has_root(engine, *p)) {
        // The item with a window's items is in none of its lists, and reads
        // no `parent`. Any other that was put in the window goes in there.
        return match crate::window_root::window_of_root(engine, child) {
            Some(_) => read_as_parent(engine, child, None),
            None => set_parent_item(engine, child, Some(win)),
        };
    }
    let old = engine.with_mut(child, |i: &mut Item| {
        std::mem::replace(&mut i.synced_parent, parent)
    })?;
    engine.batch(|| {
        if old != parent {
            if let Some(o) = old.filter(|o| engine.is_alive(*o) && is_item(engine, *o)) {
                engine.list_remove(o, Item::CHILDREN.index, child)?;
                engine.list_remove(o, Item::DATA.index, child)?;
            }
            // `synced_parent` says whose lists the item is in, so it is
            // not in these: no look through them, which would make adding
            // a child cost more the more children there are.
            if let Some(p) = parent.filter(|p| is_item(engine, *p)) {
                crate::item::follow_children(engine, p)?;
                engine.list_push(p, Item::CHILDREN.index, child)?;
                engine.list_push(p, Item::DATA.index, child)?;
            }
        }
        read_as_parent(engine, child, parent)
    })
}

/// Has `child.parent` read `parent`.
fn read_as_parent(
    engine: &Engine,
    child: ObjectId,
    parent: Option<ObjectId>,
) -> Result<(), EngineError> {
    let cur = engine.untrack(|| engine.read(child, Item::PARENT.index));
    if cur.as_object() == parent {
        return Ok(());
    }
    let now = parent.map_or(Value::Null, Value::Object);
    if !engine.is_bound(child, Item::PARENT.index) {
        let how = WriteKind::Imperative;
        return engine.write_internal(child, Item::PARENT.index, now, how);
    }
    // Moved some other way than by its `parent:` binding, it reads the
    // parent it has, and the next one the binding gives moves it again,
    // as in Qt. What a binding gives before completion is taken then
    // (`init_item`), and a layer's `parent` is not the item it is in.
    if crate::item::initialised(engine, child) && crate::layer::layer_host(engine, child).is_none()
    {
        engine.write_derived(child, Item::PARENT.index, now)?;
    }
    Ok(())
}

/// Whether `obj` is an item listed in the `children` of `parent`. Read from
/// the item, so it costs the same however many children there are, and
/// nothing is tracked.
fn is_child_of(engine: &Engine, obj: ObjectId, parent: ObjectId) -> bool {
    engine.is_alive(obj)
        && is_item(engine, obj)
        && engine
            .with(obj, |i: &Item| i.synced_parent)
            .is_ok_and(|p| p == Some(parent))
}

/// Puts `child` in `parent`'s `resources` and `data`, once: `data` is the
/// resources and the children together, so whatever reads either list
/// finds it. An item that is a child as well is in `data` as both.
pub(crate) fn keep_resource(
    engine: &Engine,
    parent: ObjectId,
    child: ObjectId,
) -> Result<(), EngineError> {
    let parent = place_in(engine, parent)?;
    if is_resource(engine, parent, child) {
        return Ok(());
    }
    engine.note_listed(child, parent);
    engine.batch(|| {
        engine.list_push(parent, Item::RESOURCES.index, child)?;
        engine.list_push(parent, Item::DATA.index, child)
    })
}

/// Takes `child` out of `parent`'s `resources`, and as one of those out of
/// its `data`.
pub(crate) fn forget_resource(
    engine: &Engine,
    parent: ObjectId,
    child: ObjectId,
) -> Result<(), EngineError> {
    let parent = place_in(engine, parent)?;
    engine.batch(|| {
        if engine.list_remove(parent, Item::RESOURCES.index, child)? {
            engine.list_remove(parent, Item::DATA.index, child)?;
        }
        Ok(())
    })
}

/// The visual children, in order.
pub fn child_items(engine: &Engine, obj: ObjectId) -> Vec<ObjectId> {
    list(engine, obj, Item::CHILDREN.index)
}

/// Brings everything under `obj` up to date, deepest first, before a
/// layout asked for now measures its children: what a change made just
/// before reaches them only once the handler that made it returns
/// ([`Engine::run_due_effects`]), and a positioner or layout among them
/// only at the next frame. So a child (a `Repeater`) whose model changed
/// makes its new delegates first (#1372), a `Text` in a child takes its
/// new size, and a positioner or layout in one lays out (#1628).
///
/// Qt 6.12: `forceLayout()` lays out only the positioner asked, and one
/// nested in it is measured at the size it had (a Column in a Row whose
/// child grew); here it is measured at the size the next frame gives it.
pub(crate) fn children_up_to_date(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    for child in engine.untrack(|| child_items(engine, obj)) {
        engine.run_due_effects(child);
        children_up_to_date(engine, child)?;
        // What the ones inside it made may reach it in turn: a positioner
        // in it laid out to a new size.
        engine.run_due_effects(child);
        crate::layouts::lay_out_if_due(engine, child)?;
    }
    Ok(())
}

/// The non-visual children (`TapHandler`, `Timer` …).
pub fn resources(engine: &Engine, obj: ObjectId) -> Vec<ObjectId> {
    list(engine, obj, Item::RESOURCES.index)
}

/// The `resources` that are in `obj` itself, for whoever goes from item to
/// item: a window reads those of the item its content is in, which is an
/// item on the way too, and a handler there would be met twice.
pub(crate) fn resources_in(engine: &Engine, obj: ObjectId) -> Vec<ObjectId> {
    if crate::window_root::window_root(engine, obj).is_some() {
        return Vec::new();
    }
    resources(engine, obj)
}

/// Reads an object list property; tracked inside bindings and effects.
/// Destroyed objects are left out.
pub(crate) fn list(engine: &Engine, obj: ObjectId, p: PropIndex) -> Vec<ObjectId> {
    match engine.read(obj, p) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| engine.is_alive(*o))
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether `obj` is in the `resources` of `parent`. A resource has nothing
/// like an item's `synced_parent` to say so, so the list is looked through
/// (it is not copied): an item's resources are few next to its children.
fn is_resource(engine: &Engine, parent: ObjectId, obj: ObjectId) -> bool {
    match engine.untrack(|| engine.read(parent, Item::RESOURCES.index)) {
        Value::List(l) => l.iter().any(|v| v.as_object() == Some(obj)),
        _ => false,
    }
}
