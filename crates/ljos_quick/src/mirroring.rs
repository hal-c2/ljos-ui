//! `LayoutMirroring` (QtQuick): swaps left and right for anchors,
//! positioners and layouts, never for an `x` that was set directly.
//!
//! An item is mirrored when its own `LayoutMirroring.enabled` says so, or,
//! if it was never given one, when the nearest ancestor that passes
//! mirroring on (`childrenInherit`) is mirrored. [`mirrored`] answers by
//! walking up the tree; anchors, positioners and layouts ask it inside
//! their effects, so they follow every change.
//!
//! Most applications never mirror anything. Until the first
//! `LayoutMirroring` object exists the answer is `false` without a walk,
//! and one graph node (the epoch) tells every asker when that changes.
//!
//! Behaviour follows doc.qt.io/qt-6/qml-qtquick-layoutmirroring.html and
//! is pinned by `features/layouts/layout-mirroring.feature`.

use std::cell::Cell;

use ljos_engine::{
    Engine, LjosObject, LjosType, LogLevel, MetaRef, NodeId, ObjectId, PropIndex, QtObject, Reset,
    Value,
};

use crate::item::is_unset_tracked;
use crate::scene::SCENE_CATEGORY;

/// `LayoutMirroring` (QtQuick): only ever used attached.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "LayoutMirroring",
    attached = LayoutMirroringAttached,
    uncreatable
)]
pub struct LayoutMirroring {}

/// What `LayoutMirroring.` attaches to an item.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "LayoutMirroringAttached")]
pub struct LayoutMirroringAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, reset = Reset::Follow(passed_on))]
    pub enabled: bool,
    #[ljos(notify)]
    pub children_inherit: bool,
}

fn attacher() -> MetaRef {
    MetaRef::Static(LayoutMirroring::static_meta())
}

/// Counts the `LayoutMirroring` objects ever made. Per engine.
#[derive(Default)]
struct Epoch(Cell<Option<NodeId>>);

fn epoch(engine: &Engine) -> Option<NodeId> {
    let slot = engine.extension::<Epoch>();
    if slot.0.get().is_none() {
        let g = engine.graph();
        slot.0.set(g.property(g.root(), Value::Int(0)).ok());
    }
    slot.0.get()
}

/// Tells everything that asked [`mirrored`] to ask again when an item's
/// `LayoutMirroring` object starts to say something: its own `enabled`,
/// or `childrenInherit`. A walk that went past the item before it had one
/// did not read it, and the epoch tells it to look again.
///
/// Not when the object is only made: a binding that reads
/// `LayoutMirroring.enabled` makes one that says nothing, and telling
/// every anchor, positioner and layout of the application to ask again
/// for each such read made a view of N of them cost N² walks
/// (`features/layouts/layout-mirroring.feature`).
///
/// A new object's `enabled` follows what the item's ancestors pass on, as
/// a reset one does, so a child that inherits mirroring reads
/// `LayoutMirroring.enabled` as true, as on Qt; a value the item is given
/// replaces it. Only that value says something.
pub(crate) fn register(engine: &Engine) {
    engine.on_attached_created_of::<LayoutMirroringAttached>(|e, _, att| {
        let enabled = LayoutMirroringAttached::ENABLED.index;
        if let Err(err) = e.bind_following(att, enabled, move |e| passed_on(e, att, enabled)) {
            e.log(
                LogLevel::Warning,
                SCENE_CATEGORY,
                format!("LayoutMirroring: cannot follow what is passed on: {err}"),
            );
        }
        let told = Cell::new(false);
        let _ = e.effect_in(att, move |e| {
            if told.get() {
                return;
            }
            // Reading whether it is set reads the value too, so a value
            // given in place of the one it follows runs this again.
            let given = !is_unset_tracked(e, att, enabled) && !e.is_following(att, enabled);
            let says = given
                || e.read(att, LayoutMirroringAttached::CHILDREN_INHERIT.index)
                    .to_boolean();
            if says {
                told.set(true);
                if let Some(node) = epoch(e) {
                    e.untrack(|| crate::item::bump_node(e, node));
                }
            }
        });
        true
    });
}

/// What `LayoutMirroring.enabled` is once its own value is taken back
/// (`enabled = undefined`): what the item's ancestors pass on. The property
/// follows it, so a script reads the mirroring the item has, and
/// [`mirrored`] needs no state of its own for an item that was reset.
///
/// Qt leaves an item that does not pass mirroring on as it was until an
/// ancestor next passes something on; here it follows at once
/// (`features/bindings/property-reset-mirroring-at-once.feature`).
fn passed_on(engine: &Engine, att: ObjectId, _enabled: PropIndex) -> Value {
    // An ancestor that gets its first `LayoutMirroring` object later is
    // not seen by the walk; the epoch tells of it.
    if let Some(node) = epoch(engine) {
        engine.graph().get(node);
    }
    // What an item is attached to owns it.
    let mirrored = engine
        .owner(att)
        .and_then(|item| crate::layer::inherits_from(engine, item))
        .is_some_and(|parent| walk(engine, parent, false));
    Value::Bool(mirrored)
}

/// Whether left and right are swapped for `obj`. A tracked read: an effect
/// or binding that asks runs again when the answer may have changed.
pub(crate) fn mirrored(engine: &Engine, obj: ObjectId) -> bool {
    let Some(node) = epoch(engine) else {
        return false;
    };
    if engine.graph().get(node).to_number() == 0.0 {
        return false;
    }
    walk(engine, obj, true)
}

/// Whether `from` is mirrored (`own`), or what it and its ancestors pass
/// on to a child of `from` (not `own`). Tracked like [`mirrored`].
fn walk(engine: &Engine, from: ObjectId, own: bool) -> bool {
    let att = attacher();
    let mut cur = from;
    let mut own = own;
    // A tree deeper than this is a cycle someone built by hand.
    for _ in 0..4096 {
        if let Some(a) = engine.existing_attached_object(cur, &att) {
            let enabled = LayoutMirroringAttached::ENABLED.index;
            let inherit = LayoutMirroringAttached::CHILDREN_INHERIT.index;
            // Both are read even when one decides, so that a later change
            // of either is seen.
            let on = engine.read(a, enabled).to_boolean();
            let passes = engine.read(a, inherit).to_boolean();
            let explicit = !is_unset_tracked(engine, a, enabled);
            // An item's own setting wins. An ancestor counts only if it
            // passes mirroring on; one that does not, or that has no
            // setting of its own, lets what comes from further up through.
            if explicit && (own || passes) {
                return on;
            }
        }
        own = false;
        // An item of a layer (a popup's) inherits from what the layer's
        // maker says it is in.
        match crate::layer::inherits_from(engine, cur) {
            Some(p) if engine.is_alive(p) => cur = p,
            _ => return false,
        }
    }
    engine.log(
        LogLevel::Warning,
        SCENE_CATEGORY,
        "LayoutMirroring: the item tree does not end".to_string(),
    );
    false
}
