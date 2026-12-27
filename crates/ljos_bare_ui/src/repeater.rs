//! `Repeater` on a device: one item of `delegate` per row of `model`, as
//! the desktop's (`ljos_quick/src/repeater.rs`) makes them.
//!
//! The items are owned by the Repeater but are children of its parent,
//! where they sit in model order right before the Repeater (where Qt 6
//! puts them, so a `Row` or `Column` lays them out in its place). The
//! Repeater has no size and draws nothing. Which rows have an item, and
//! what an item sees of its row (`index`, `modelData`), is the engine's
//! [`Delegates`]; this file only says where the items go.
//!
//! Left out: Ljós's keyed rows and their `enter` and `exit` transitions
//! (docs/DIALECT.md §4.15), which no program a device runs uses yet; a
//! file that sets `key`, `enter` or `exit` fails to load.

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;

use ljos_engine::{
    Cx, DelegateHost, Delegates, Engine, EngineError, Fresh, LjosObject, LogLevel, ModelSeen,
    ObjectId, PropIndex, RemovalOrder, Value, WriteKind, ljos_impl,
};

use crate::item::{Item, is_item, sync_parent};

/// `Repeater` (QtQuick, and Ljos.Ui).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Repeater", extends = Item, default = "delegate")]
pub struct Repeater {
    #[ljos(base)]
    pub item_base: Item,
    #[ljos(notify)]
    pub model: Value,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub count: i32,
    #[ljos(skip)]
    delegates: Option<Delegates>,
}

impl Repeater {
    /// The delegates, for tests and tools that count what was made.
    pub fn delegates(&self) -> Option<&Delegates> {
        self.delegates.as_ref()
    }
}

struct Host {
    me: ObjectId,
}

impl DelegateHost for Host {
    fn refuses(&self, e: &Engine, object: ObjectId) -> Option<&'static str> {
        (!is_item(e, object)).then_some("Item")
    }

    fn allocated(&self, e: &Engine, _: usize, object: ObjectId, before: Option<ObjectId>) {
        let me = self.me;
        let Some(parent) = e.untrack(|| e.visual_parent(me)) else {
            return;
        };
        // Before the delegate's bindings run, so `parent` reads right in
        // them.
        let anchor = before.unwrap_or(me);
        if let Err(err) = e.batch(|| place(e, object, parent, anchor)) {
            e.log(
                LogLevel::Warning,
                "qml",
                alloc::format!("QML Repeater: cannot place a delegate: {err}"),
            );
        }
    }

    fn added(&self, e: &Engine, index: usize, object: ObjectId) {
        let shown = is_item(e, object).then_some(object);
        let item = shown.map_or(Value::Null, Value::Object);
        let _ = e.emit_by_name(self.me, "itemAdded", &[Value::Int(index as i32), item]);
    }

    fn removed(&self, e: &Engine, index: usize, object: ObjectId) {
        if !is_item(e, object) {
            return;
        }
        let _ = e.emit_by_name(
            self.me,
            "itemRemoved",
            &[Value::Int(index as i32), Value::Object(object)],
        );
    }

    fn released(&self, e: &Engine, object: ObjectId) {
        // Out of the tree now; the object itself goes at the next frame.
        if !is_item(e, object) {
            return;
        }
        // Leaving the lists it is in is `sync_parent`'s.
        let _ = e.batch(|| -> Result<(), EngineError> {
            if e.untrack(|| e.visual_parent(object)).is_some() {
                e.set_visual_parent(object, None)?;
            }
            sync_parent(e, object, None)
        });
    }

    fn moved(&self, e: &Engine) {
        let me = self.me;
        let items = e
            .with::<Repeater, _>(me, |r| r.delegates.clone())
            .ok()
            .flatten()
            .map(|d| d.objects())
            .unwrap_or_default();
        if let Some(parent) = e.untrack(|| e.visual_parent(me)) {
            let _ = e.batch(|| place_before(e, parent, &items, me));
        }
    }

    fn count_changed(&self, e: &Engine, count: usize) {
        let _ = e.set_internal(self.me, Repeater::COUNT, count as i32);
    }
}

/// Makes `object` a child of `parent` right before `anchor`, in the lists
/// a scene and a layout read and among the visual children. A reparent
/// appends to the lists (`item.rs`'s `sync_parent`), so a place among them
/// is made here, before anybody hears of it. An item `parent` is inside
/// stays where it was.
fn place(
    e: &Engine,
    object: ObjectId,
    parent: ObjectId,
    anchor: ObjectId,
) -> Result<(), EngineError> {
    let old = e.with(object, |i: &Item| i.synced_parent)?;
    if old == Some(parent) && e.untrack(|| e.visual_parent(object)) == Some(parent) {
        return place_before(e, parent, &[object], anchor);
    }
    let lists = |e: &Engine| {
        if let Some(old) = old.filter(|o| e.is_alive(*o) && is_item(e, *o)) {
            for p in [Item::CHILDREN.index, Item::DATA.index] {
                e.list_remove(old, p, object)?;
            }
        }
        // Out of the old lists: a failed insert below must not leave the
        // cache naming them, or the next sync would not put the item
        // anywhere.
        e.with_mut(object, |i: &mut Item| i.synced_parent = None)?;
        for p in [Item::CHILDREN.index, Item::DATA.index] {
            if !e.list_insert_before(parent, p, object, anchor)? {
                e.list_push(parent, p, object)?;
            }
        }
        // The lists are in step already, which is what this records: the
        // listener then has nothing to add.
        e.with_mut(object, |i: &mut Item| i.synced_parent = Some(parent))
    };
    e.batch(|| {
        e.set_visual_parent_listed(object, parent, anchor, lists)?;
        sync_parent(e, object, Some(parent))
    })
}

/// Moves `items`, which are children of `parent`, so that they sit in
/// this order right before `anchor` in `parent`'s `children` and `data`.
fn place_before(
    e: &Engine,
    parent: ObjectId,
    items: &[ObjectId],
    anchor: ObjectId,
) -> Result<(), EngineError> {
    for p in [Item::CHILDREN.index, Item::DATA.index] {
        reorder(e, parent, p, items, anchor)?;
    }
    for &item in items {
        e.set_visual_parent_before(item, parent, anchor)?;
    }
    Ok(())
}

fn reorder(
    e: &Engine,
    parent: ObjectId,
    p: PropIndex,
    items: &[ObjectId],
    anchor: ObjectId,
) -> Result<(), EngineError> {
    let Value::List(old) = e.untrack(|| e.read(parent, p)) else {
        return Ok(());
    };
    // A repeater's items are few on a device: a scan beats a set.
    let moved = |o: ObjectId| items.contains(&o);
    let stays = |v: &&Value| !v.as_object().is_some_and(moved);
    let Some(at) = old
        .iter()
        .filter(stays)
        .position(|v| v.as_object() == Some(anchor))
    else {
        return Ok(());
    };
    let here = |i: &&ObjectId| old.iter().any(|v| v.as_object() == Some(**i));
    let mut new = Vec::with_capacity(old.len());
    new.extend(old.iter().filter(stays).take(at).cloned());
    new.extend(items.iter().filter(here).map(|i| Value::Object(*i)));
    new.extend(old.iter().filter(stays).skip(at).cloned());
    // Nothing to tell the parent's watchers when the order already holds.
    if new.as_slice() == old.as_slice() {
        return Ok(());
    }
    e.write_internal(parent, p, Value::list(new), WriteKind::Initial)
}

#[ljos_impl]
impl Repeater {
    #[ljos(signal, name = "itemAdded", object = "Item")]
    fn item_added(index: i32, item: Option<ObjectId>);

    #[ljos(signal, name = "itemRemoved", object = "Item")]
    fn item_removed(index: i32, item: Option<ObjectId>);

    /// The item for row `index`; `null` when there is none. A binding
    /// that calls it runs again when the Repeater's items change.
    #[ljos(invokable, reads_only, name = "itemAt", object = "Item")]
    fn item_at(cx: &Cx, index: Value) -> Value {
        let Ok(Some(delegates)) = cx.with::<Repeater, _>(|r| r.delegates.clone()) else {
            return Value::Null;
        };
        delegates.track(cx.engine);
        index
            .as_number()
            .filter(|n| *n >= 0.0)
            .and_then(|n| delegates.object_at(n as usize))
            .filter(|o| is_item(cx.engine, *o))
            .map_or(Value::Null, Value::Object)
    }

    /// Items are made from completion on, and all of them again whenever
    /// `model`, `delegate` or the Repeater's parent changes.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let me = cx.this;
        let delegates = Delegates::new(me, Rc::new(Host { me }), RemovalOrder::LastToFirst);
        cx.with_mut::<Repeater, _>(|r| r.delegates = Some(delegates.clone()))?;
        cx.engine
            .warn_if_read_back(me, Repeater::MODEL.index, Repeater::COUNT.index);
        let seen = ModelSeen::default();
        let parent = Cell::new(None);
        cx.engine.effect_in(me, move |e| {
            let model = e.get(me, Repeater::MODEL).unwrap_or_default();
            let delegate = e.get(me, Repeater::DELEGATE).ok().flatten();
            // Tracked: the items live in the parent.
            let moved = parent.replace(e.visual_parent(me)) != parent.get();
            let generation = e.track_model(&model);
            let rest = alloc::vec![
                delegate.map_or(Value::Null, Value::Object),
                Value::Real(generation as f64),
            ];
            e.untrack(|| {
                let fresh = seen.fresh(e, &model, rest);
                if fresh == Fresh::Same && !moved {
                    return;
                }
                fresh.remake(e, me, Repeater::MODEL.index, || {
                    let model = e.model_from_value(&model, Some(me));
                    delegates.set_source(e, Some(model), delegate);
                });
            });
        })?;
        Ok(())
    }
}

/// Registers `Repeater` under `QtQuick` and `Ljos.Ui`.
pub fn register_repeater(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [Repeater]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Repeater]));
}
