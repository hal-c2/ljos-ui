//! `Repeater`: one item of `delegate` per row of `model`.
//!
//! The items are owned by the Repeater but are children of the
//! Repeater's parent, where they sit in model order right before the
//! Repeater itself (that is where Qt 6 puts them, so a positioner lays
//! them out in the Repeater's place). The Repeater has no size and draws
//! nothing.
//!
//! Which rows have a delegate, and what a delegate sees of its row, is
//! the engine's [`Delegates`]; this file only says where the items go. A
//! Repeater is not virtualised (ARCHITECTURE §8.4): every row has an
//! item, made on the spot, and a model change makes, destroys or moves
//! only the items of the rows it names.
//!
//! `key`, `enter` and `exit` are Ljós's own (docs/DIALECT.md §4.15): a
//! Repeater given a `key` matches the rows of a new list to the rows it
//! shows by that field, so that a row that stays keeps its item, and plays
//! `enter` on the item of a new row and `exit` on that of a row gone.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use ljos_engine::{
    DelegateHost, Delegates, Engine, EngineError, Fresh, Keyed, KeyedSource, LjosObject, LogLevel,
    ObjectId, PropIndex, RemovalOrder, Value, WriteKind, ljos_impl,
};

use crate::animation::{Passage, Transition, run_passage_beside};

use crate::item::{Item, is_item};
use crate::tree;

/// `Repeater` (QtQuick).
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
    /// The field of a row of a list that names it: a new list keeps the
    /// items of the rows it names again.
    #[ljos(notify)]
    pub key: String,
    /// Played on the item of a row the list gained once the Repeater has
    /// its items, when it is keyed: a model it does not key has no row
    /// that is new.
    #[ljos(notify, object = "Transition")]
    pub enter: Option<ObjectId>,
    /// Played on the item of a row the list lost, when it is keyed; the
    /// item goes when it ends.
    #[ljos(notify, object = "Transition")]
    pub exit: Option<ObjectId>,
    #[ljos(skip)]
    delegates: Option<Delegates>,
    #[ljos(skip)]
    keyed: Rc<KeyedSource>,
    /// The next parent change hands the items over instead of making
    /// them again.
    #[ljos(skip)]
    carried: bool,
}

impl Repeater {
    /// The delegates, for tests and tools that count what was made.
    pub fn delegates(&self) -> Option<&Delegates> {
        self.delegates.as_ref()
    }

    /// Moves `repeater` to `parent` with the items it has made, which a
    /// parent change otherwise makes again: for a container that takes a
    /// declared Repeater into its content item as it is completed, where
    /// Qt makes the items once.
    pub fn carry_to(e: &Engine, repeater: ObjectId, parent: ObjectId) -> Result<(), EngineError> {
        if e.untrack(|| e.visual_parent(repeater)) == Some(parent) {
            return Ok(());
        }
        let items = e
            .with_mut::<Repeater, _>(repeater, |r| {
                r.carried = r.delegates.is_some();
                r.delegates.as_ref().map(Delegates::objects)
            })?
            .unwrap_or_default();
        e.batch(|| {
            tree::set_parent_item(e, repeater, Some(parent))?;
            for item in &items {
                if is_item(e, *item) {
                    tree::set_parent_item_before(e, *item, parent, repeater)?;
                }
            }
            place_before(e, parent, &items, repeater)
        })
    }
}

struct Host {
    me: ObjectId,
    /// The Repeater is making every item, as for a new model: none of them
    /// enters.
    populating: Cell<bool>,
}

impl Host {
    /// The Repeater's `enter` or `exit`, when it is a `Transition` and the
    /// Repeater is keyed: only a row of a key is the same row from one
    /// list to the next, so only then is an item new or gone.
    fn transition(&self, e: &Engine, p: PropIndex) -> Option<ObjectId> {
        let keyed = e
            .with::<Repeater, _>(self.me, |r| r.keyed.is_keyed())
            .unwrap_or(false);
        if !keyed {
            return None;
        }
        e.untrack(|| e.read(self.me, p))
            .as_object()
            .filter(|t| e.with::<Transition, _>(*t, |_| ()).is_ok())
    }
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
        // them. Into the lists first: the reparent then finds the item in
        // its place and has nothing to append and move.
        let r = e.batch(|| {
            let anchor = before.unwrap_or(me);
            if !tree::set_parent_item_before(e, object, parent, anchor)? {
                // A child of the parent already: only its place changes.
                place_before(e, parent, &[object], anchor)?;
            }
            Ok::<_, EngineError>(())
        });
        if let Err(err) = r {
            e.log(
                LogLevel::Warning,
                "qml",
                format!("QML Repeater: cannot place a delegate: {err}"),
            );
        }
    }

    fn added(&self, e: &Engine, index: usize, object: ObjectId) {
        let shown = is_item(e, object).then_some(object);
        let item = shown.map_or(Value::Null, Value::Object);
        let _ = e.emit_by_name(self.me, "itemAdded", &[Value::Int(index as i32), item]);
        if self.populating.get() || !is_item(e, object) {
            return;
        }
        if let Some(t) = self.transition(e, Repeater::ENTER.index) {
            run_passage_beside(e, t, object, Passage::Enter, |_| {});
        }
    }

    fn exits(&self, e: &Engine, object: ObjectId, done: Box<dyn FnOnce(&Engine)>) -> bool {
        let Some(t) = self.transition(e, Repeater::EXIT.index) else {
            return false;
        };
        if !is_item(e, object) {
            return false;
        }
        let done = Cell::new(Some(done));
        run_passage_beside(e, t, object, Passage::Exit, move |e| {
            if let Some(done) = done.take() {
                done(e);
            }
        });
        true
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
        if is_item(e, object) {
            let _ = tree::set_parent_item(e, object, None);
        }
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

/// Moves `items`, which are children of `parent`, so that they sit in
/// this order right before `anchor` in `parent`'s `children` and `data`.
pub(crate) fn place_before(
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
    // Sets: a move hands over every item of the Repeater.
    let moved: HashSet<ObjectId> = items.iter().copied().collect();
    let here: HashSet<ObjectId> = old.iter().filter_map(Value::as_object).collect();
    let stays = |v: &&Value| !v.as_object().is_some_and(|o| moved.contains(&o));
    let Some(at) = old
        .iter()
        .filter(stays)
        .position(|v| v.as_object() == Some(anchor))
    else {
        return Ok(());
    };
    let mut new = Vec::with_capacity(old.len());
    new.extend(old.iter().filter(stays).take(at).cloned());
    new.extend(
        items
            .iter()
            .filter(|i| here.contains(i))
            .map(|i| Value::Object(*i)),
    );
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
    fn item_at(cx: &ljos_engine::Cx, index: Value) -> Value {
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
    /// `model`, `delegate` or the Repeater's parent changes, except that a
    /// keyed Repeater given a new list keeps the items of the rows it
    /// names again.
    #[ljos(on_complete)]
    fn completed(cx: &ljos_engine::Cx) -> Result<(), EngineError> {
        let me = cx.this;
        let host = Rc::new(Host {
            me,
            populating: Cell::new(false),
        });
        let delegates = Delegates::new(me, host.clone(), RemovalOrder::LastToFirst);
        let keyed = cx.with_mut::<Repeater, _>(|r| {
            r.delegates = Some(delegates.clone());
            r.keyed.clone()
        })?;
        cx.engine
            .warn_if_read_back(me, Repeater::MODEL.index, Repeater::COUNT.index);
        let seen = ljos_engine::ModelSeen::default();
        let parent = std::cell::Cell::new(None);
        cx.engine.effect_in(me, move |e| {
            let model = e.get(me, Repeater::MODEL).unwrap_or_default();
            let delegate = e.get(me, Repeater::DELEGATE).ok().flatten();
            let key = e.get(me, Repeater::KEY).unwrap_or_default();
            // Tracked: the items live in the parent.
            let moved = parent.replace(e.visual_parent(me)) != parent.get();
            let generation = e.track_model(&model);
            let carried = e
                .with_mut::<Repeater, _>(me, |r| std::mem::take(&mut r.carried))
                .unwrap_or(false);
            let rest = vec![
                delegate.map_or(Value::Null, Value::Object),
                Value::Real(generation as f64),
                Value::from(key.as_str()),
            ];
            let fresh = e.untrack(|| seen.fresh(e, &model, rest));
            let remake = moved && !carried;
            if fresh == Fresh::Same && !remake {
                return;
            }
            let make = || {
                let model = match keyed.model(e, &key, &model, delegate, Some(me), remake) {
                    Keyed::Updated => return,
                    Keyed::New(rows) => rows,
                    Keyed::No => e.model_from_value(&model, Some(me)),
                };
                host.populating.set(true);
                delegates.set_source(e, Some(model), delegate);
                host.populating.set(false);
            };
            e.untrack(|| fresh.remake(e, me, Repeater::MODEL.index, make));
        })?;
        Ok(())
    }
}
