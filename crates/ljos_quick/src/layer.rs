//! The layer above a window's content: a second top-level item of a scene,
//! drawn over the root item and asked first by the pointer.
//!
//! Popups live there (doc.qt.io/qt-6/qml-qtquick-controls-overlay.html):
//! they are not children of the item that declared them, so nothing in
//! the content clips or covers them. The layer is not a child of the root
//! item either; an application's root may be a positioner or a layout,
//! and would lay the layer out.
//!
//! A window that no host shows is drawn in the tree it was put in, and is
//! a window of its own there: it has a layer of its own, over its content
//! and as large as it is ([`layer_top`]).
//!
//! This module only knows that a tree can have such a layer. What is in
//! it, and what a press beside it does, is the business of whoever made
//! it ([`LayerHooks`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ljos_engine::{Engine, NodeId, ObjectId, Value};
use ljos_render::kurbo;

use crate::input::PointerEvent;

/// A tree deeper than this is a cycle someone built by hand.
const DEPTH: usize = 4096;

/// What the scene asks the maker of the layers.
#[derive(Clone, Copy, Debug)]
pub struct LayerHooks {
    /// Takes out of the items under the pointer (topmost first) what the
    /// layer keeps the pointer from: everything beneath something modal.
    pub filter: fn(&Engine, ObjectId, &mut Vec<ObjectId>),
    /// The pointer is about to be pressed or released at a point of the
    /// scene, in the window of the layer or in another the scene draws.
    pub pointer: fn(&Engine, ObjectId, kurbo::Point),
    /// A press in the layer's window is about to be delivered. Scene
    /// coordinates.
    pub press: fn(&Engine, ObjectId, &PointerEvent),
    /// A release is about to be delivered.
    pub release: fn(&Engine, ObjectId, &PointerEvent),
}

/// A move with a button held, before the scene delivers it: the layer,
/// where the press was and the move, in scene coordinates. Returns an item
/// that takes the pointer from whatever holds it, which hears that its
/// press was cancelled. Something in the layer that is dragged in from
/// beside it (a drawer from the edge of the window) is not under the press,
/// so nothing else would give it the pointer.
pub type LayerTake = fn(&Engine, ObjectId, kurbo::Point, &PointerEvent) -> Option<ObjectId>;

/// An item of the tree under a layer was made with `focus: true` and was
/// refused its scope, because something in the layer holds it: the layer
/// and that item. Had the layer not taken the keyboard first, the item
/// would have it; it is what the layer can give the keyboard back to.
pub type LayerFocus = fn(&Engine, ObjectId, ObjectId);

/// The layer and the parts of its window F6 moves the keyboard between:
/// the window's content first, then the layer's shown direct children in
/// the order they are stacked. The layer's maker takes out of the list
/// what the keyboard may not go to (all that is beneath something modal).
pub type LayerRegions = fn(&Engine, ObjectId, &mut Vec<ObjectId>);

/// A direct child of a layer and the layer: what the child inherits from
/// in place of the layer, as the window's content would pass it on. A
/// layer lies above the tree of its window, but whatever made it may say
/// it stands inside some item of it (a popup inside its window's content).
/// Asked inside a tracked walk, so reads in it are followed.
pub type LayerInherit = fn(&Engine, ObjectId, ObjectId) -> Option<ObjectId>;

/// The layer and a `Shortcut` of its window: whether what the layer shows
/// leaves the shortcut its keys. A shown popup keeps the window's
/// shortcuts to itself, as Qt has it, so a sheet's Back is not ambiguous
/// with the Back of the window beneath it.
pub type LayerShortcut = fn(&Engine, ObjectId, ObjectId) -> bool;

#[derive(Default)]
struct Layers {
    /// The layer of each tree, by the tree's top item.
    by_top: RefCell<HashMap<ObjectId, ObjectId>>,
    by_layer: RefCell<HashMap<ObjectId, ObjectId>>,
    hooks: Cell<Option<LayerHooks>>,
    take: Cell<Option<LayerTake>>,
    focus: Cell<Option<LayerFocus>>,
    inherit: Cell<Option<LayerInherit>>,
    regions: Cell<Option<LayerRegions>>,
    shortcut: Cell<Option<LayerShortcut>>,
    /// Bumped when a layer comes or goes, for bindings that found none.
    epoch: Cell<Option<NodeId>>,
    /// Bumped when a container takes a window or lets it go, which decides
    /// whose layer its items see. Not `epoch`: every open popup would then
    /// look for its window again whenever any layer is made.
    contained: Cell<Option<NodeId>>,
}

fn epoch(engine: &Engine, layers: &Layers) -> Option<NodeId> {
    node(engine, &layers.epoch)
}

fn node(engine: &Engine, cell: &Cell<Option<NodeId>>) -> Option<NodeId> {
    if cell.get().is_none() {
        let g = engine.graph();
        cell.set(g.property(g.root(), Value::Int(0)).ok());
    }
    cell.get()
}

/// A container took a window or let it go.
pub(crate) fn containment_changed(engine: &Engine) {
    // With no node nobody has asked yet.
    if let Some(n) = engine.extension::<Layers>().contained.get() {
        crate::item::bump_node(engine, n);
    }
}

/// Says who answers for the layers of this engine.
pub fn set_layer_hooks(engine: &Engine, hooks: LayerHooks) {
    engine.extension::<Layers>().hooks.set(Some(hooks));
}

/// Says who may take the pointer for the layers of this engine while a
/// button is held ([`LayerTake`]).
pub fn set_layer_take(engine: &Engine, take: LayerTake) {
    engine.extension::<Layers>().take.set(Some(take));
}

/// Says who hears of an item of the content refused its scope while the
/// layer holds it ([`LayerFocus`]).
pub fn set_layer_focus(engine: &Engine, focus: LayerFocus) {
    engine.extension::<Layers>().focus.set(Some(focus));
}

/// Makes `layer` the layer above the tree that hangs from `top`. The
/// scene showing that tree picks it up at its next frame.
pub fn set_layer(engine: &Engine, top: ObjectId, layer: ObjectId) {
    let layers = engine.extension::<Layers>();
    if let Some(old) = layers.by_top.borrow_mut().insert(top, layer) {
        layers.by_layer.borrow_mut().remove(&old);
    }
    layers.by_layer.borrow_mut().insert(layer, top);
    if let Some(n) = epoch(engine, &layers) {
        crate::item::bump_node(engine, n);
    }
    engine.request_wake();
}

/// Says who takes out of a window's parts what F6 may not go to
/// ([`LayerRegions`]).
pub fn set_layer_regions(engine: &Engine, regions: LayerRegions) {
    engine.extension::<Layers>().regions.set(Some(regions));
}

/// Says who decides which of a window's shortcuts its layer leaves their
/// keys ([`LayerShortcut`]).
pub fn set_layer_shortcut(engine: &Engine, shortcut: LayerShortcut) {
    engine.extension::<Layers>().shortcut.set(Some(shortcut));
}

/// Whether the popups shown leave `shortcut`, declared in `item`, its keys
/// ([`LayerShortcut`]). Untracked: asked as a key is pressed.
pub(crate) fn shortcut_acts(engine: &Engine, item: ObjectId, shortcut: ObjectId) -> bool {
    let Some(hook) = engine.extension::<Layers>().shortcut.get() else {
        return true;
    };
    engine.untrack(|| {
        let root = window_item(engine, item);
        // Off-screen all of a scene are one window to the keyboard, so a
        // popup open in any that is shown keeps the keys of the shortcuts
        // beside it. Those of another scene of the engine are not beside it.
        let nested = (nested(engine).into_iter())
            .filter(|(window, _)| {
                crate::item::on_screen_now(engine, *window) && window_item(engine, *window) == root
            })
            .map(|n| n.1);
        (layer_of(engine, root).into_iter().chain(nested))
            .all(|layer| hook(engine, layer, shortcut))
    })
}

/// The parts of the window whose tree hangs from `top` that F6 moves the
/// keyboard between ([`LayerRegions`]); just `top` when it has no layer.
/// Untracked: asked as a key is pressed.
pub(crate) fn regions(engine: &Engine, top: ObjectId) -> Vec<ObjectId> {
    engine.untrack(|| {
        let mut out = vec![top];
        let Some(layer) = layer_of(engine, top) else {
            return out;
        };
        let mut children: Vec<_> = crate::tree::child_items(engine, layer)
            .into_iter()
            .filter(|c| {
                engine
                    .read(*c, crate::item::Item::VISIBLE.index)
                    .to_boolean()
            })
            .collect();
        // Stacked: by `z`, and in the order they were added where it ties.
        children.sort_by(|a, b| {
            let z = |o: &ObjectId| engine.read(*o, crate::item::Item::Z.index).to_number();
            z(a).total_cmp(&z(b))
        });
        out.extend(children);
        if let Some(f) = engine.extension::<Layers>().regions.get() {
            f(engine, layer, &mut out);
        }
        out
    })
}

/// Says who answers what an item of a layer inherits ([`LayerInherit`]).
pub fn set_layer_inherit(engine: &Engine, inherit: LayerInherit) {
    engine.extension::<Layers>().inherit.set(Some(inherit));
}

/// What `item` inherits from (`LayoutMirroring`): its visual parent, or,
/// for an item of a layer, what the layer's maker says it is in.
pub(crate) fn inherits_from(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let parent = engine.visual_parent(item)?;
    let layers = engine.extension::<Layers>();
    let Some(inherit) = layers.inherit.get() else {
        return Some(parent);
    };
    if !layers.by_layer.borrow().contains_key(&parent) {
        return Some(parent);
    }
    // The layer itself is out of every tree: what it holds inherits from
    // what its maker names, or from nothing.
    Some(inherit(engine, parent, item).unwrap_or(parent))
}

/// The layer above the tree that hangs from `top`. Inside a binding or an
/// effect this is read again when a layer is made.
pub fn layer_of(engine: &Engine, top: ObjectId) -> Option<ObjectId> {
    let layers = engine.extension::<Layers>();
    if let Some(n) = epoch(engine, &layers) {
        engine.graph().get(n);
    }
    let found = layers.by_top.borrow().get(&top).copied();
    match found {
        Some(l) if engine.is_alive(l) => Some(l),
        Some(l) => {
            layers.by_top.borrow_mut().remove(&top);
            layers.by_layer.borrow_mut().remove(&l);
            None
        }
        None => None,
    }
}

/// The top item of the tree `layer` lies above, if it is a layer.
pub fn layer_host(engine: &Engine, layer: ObjectId) -> Option<ObjectId> {
    let layers = engine.extension::<Layers>();
    let host = layers.by_layer.borrow().get(&layer).copied();
    host.filter(|h| engine.is_alive(*h))
}

/// What is above `item` on the way to the top of what a scene shows: its
/// visual parent, and for a layer the item it lies above.
pub(crate) fn above(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    engine
        .visual_parent(item)
        .or_else(|| layer_host(engine, item).filter(|h| *h != item))
}

/// The nested window `item` is the layer of. Its layer is drawn with it,
/// so it is where the window is, and in what the window is in.
pub(crate) fn nested_host(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    layer_host(engine, item).filter(|h| engine.visual_parent(*h).is_some())
}

/// The item `item` is drawn in: its visual parent, or the nested window it
/// is the layer of.
pub(crate) fn drawn_in(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    engine
        .visual_parent(item)
        .or_else(|| nested_host(engine, item))
}

/// Every nested window that has a layer, with its layer, in an order that
/// stays the same from frame to frame.
pub(crate) fn nested(engine: &Engine) -> Vec<(ObjectId, ObjectId)> {
    let layers = engine.extension::<Layers>();
    let mut out: Vec<_> = engine.untrack(|| {
        (layers.by_top.borrow().iter())
            .map(|(top, layer)| (*top, *layer))
            .filter(|(top, layer)| {
                engine.is_alive(*top) && engine.is_alive(*layer) && is_nested_window(engine, *top)
            })
            .collect()
    });
    out.sort_unstable();
    out
}

/// The item the window of `item` hangs from: the top of its tree, and for
/// an item in a layer the top of the tree under the layer. Tracks the
/// parents when asked inside a binding or an effect.
pub fn window_item(engine: &Engine, item: ObjectId) -> ObjectId {
    let mut top = item;
    for _ in 0..DEPTH {
        match above(engine, top) {
            Some(p) => top = p,
            None => break,
        }
    }
    top
}

/// The item whose layer what `item` pops up is in: the nearest window
/// above it that is drawn as a window of its own in the tree it was put
/// in, or else [`window_item`]. Tracks the parents, and the containers of
/// the windows on the way, when asked inside a binding or an effect.
pub fn layer_top(engine: &Engine, item: ObjectId) -> ObjectId {
    let mut cur = item;
    for _ in 0..DEPTH {
        if is_nested_window(engine, cur) {
            return cur;
        }
        match above(engine, cur) {
            Some(p) => cur = p,
            None => break,
        }
    }
    cur
}

/// Whether `item` is a window drawn as one of its own in the tree of
/// another: no host shows it, and no container does.
pub fn is_nested_window(engine: &Engine, item: ObjectId) -> bool {
    if engine.visual_parent(item).is_none() || !crate::item::is_window(engine, item) {
        return false;
    }
    if let Some(n) = node(engine, &engine.extension::<Layers>().contained) {
        engine.graph().get(n);
    }
    crate::item::stands_alone(engine, item)
}

/// [`layer_top`] when a scene shows the tree it is in, as [`window_of`].
pub fn layer_top_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    window_of(engine, item).map(|_| layer_top(engine, item))
}

/// The top item of the window `item` is shown in: [`window_item`] when a
/// scene shows that tree. Inside a binding or an effect this is asked
/// again when the item moves and when a scene takes a tree.
pub fn window_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let top = window_item(engine, item);
    crate::focus::tree::window_nodes(engine, top).map(|_| top)
}

/// The direct child of a layer that `item` is in or is: what Tab stays
/// inside (a popup keeps the keyboard while it has it).
pub fn tab_scope(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let layers = engine.extension::<Layers>();
    if layers.by_layer.borrow().is_empty() {
        return None;
    }
    engine.untrack(|| {
        let mut cur = item;
        for _ in 0..DEPTH {
            let p = engine.visual_parent(cur)?;
            if layers.by_layer.borrow().contains_key(&p) {
                return Some(cur);
            }
            cur = p;
        }
        None
    })
}

/// Drops from `hits` (topmost first) what the layer cuts off from the
/// pointer.
fn trim(engine: &Engine, layer: Option<ObjectId>, hits: &mut Vec<ObjectId>) {
    if let Some(layer) = layer.filter(|l| engine.is_alive(*l))
        && let Some(hooks) = engine.extension::<Layers>().hooks.get()
    {
        (hooks.filter)(engine, layer, hits);
    }
}

/// The same for the layer of the root, and for those of nested windows,
/// each a window and its layer. A layer cuts off only what is in its own
/// window, and one of a nested window also what lies behind that window
/// where it covers it.
pub(crate) fn trim_windows(
    engine: &Engine,
    root: Option<ObjectId>,
    nested: &[(ObjectId, ObjectId)],
    hits: &mut Vec<ObjectId>,
) {
    engine.untrack(|| {
        trim_nested(engine, nested, hits);
        if root.is_some() {
            let mut kept = hits.clone();
            trim(engine, root, &mut kept);
            if kept.len() < hits.len() {
                hits.retain(|h| kept.contains(h) || nested_window_of(engine, *h).is_some());
            }
        }
    });
}

/// The nested window `item` is in, if it is in one.
pub(crate) fn nested_window_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    engine.untrack(|| Some(layer_top(engine, item)).filter(|w| is_nested_window(engine, *w)))
}

fn trim_nested(engine: &Engine, nested: &[(ObjectId, ObjectId)], hits: &mut Vec<ObjectId>) {
    for (window, layer) in nested {
        let own: Vec<ObjectId> = hits
            .iter()
            .copied()
            .filter(|h| layer_top(engine, *h) == *window)
            .collect();
        let mut kept = own.clone();
        trim(engine, Some(*layer), &mut kept);
        let Some(cut) = own.iter().find(|h| !kept.contains(h)) else {
            continue;
        };
        let from = hits.iter().position(|h| h == cut).unwrap_or(hits.len());
        let mut at = 0;
        hits.retain(|h| {
            at += 1;
            at <= from || kept.contains(h)
        });
    }
}

/// The pointer is pressed or released at `at`: every layer hears where.
pub(crate) fn pointer(
    engine: &Engine,
    layers: impl IntoIterator<Item = ObjectId>,
    at: kurbo::Point,
) {
    let Some(hooks) = engine.extension::<Layers>().hooks.get() else {
        return;
    };
    for layer in layers.into_iter().filter(|l| engine.is_alive(*l)) {
        (hooks.pointer)(engine, layer, at);
    }
}

pub(crate) fn press(engine: &Engine, layer: Option<ObjectId>, ev: &PointerEvent) {
    if let Some(layer) = layer.filter(|l| engine.is_alive(*l))
        && let Some(hooks) = engine.extension::<Layers>().hooks.get()
    {
        (hooks.press)(engine, layer, ev);
    }
}

pub(crate) fn take(
    engine: &Engine,
    layer: Option<ObjectId>,
    press: kurbo::Point,
    ev: &PointerEvent,
) -> Option<ObjectId> {
    let layer = layer.filter(|l| engine.is_alive(*l))?;
    let take = engine.extension::<Layers>().take.get()?;
    take(engine, layer, press, ev).filter(|o| engine.is_alive(*o))
}

/// `item` was made with `focus: true` and its scope is held by `holder`:
/// tells the layer `holder` is in, if it is in one that `item` is not in.
pub(crate) fn focus_refused(engine: &Engine, holder: ObjectId, item: ObjectId) {
    let layers = engine.extension::<Layers>();
    let Some(focus) = layers.focus.get() else {
        return;
    };
    let Some(layer) = tab_scope(engine, holder).and_then(|s| engine.visual_parent(s)) else {
        return;
    };
    if !crate::focus::tree::is_under(engine, item, layer) {
        focus(engine, layer, item);
    }
}

pub(crate) fn release(engine: &Engine, layer: Option<ObjectId>, ev: &PointerEvent) {
    if let Some(layer) = layer.filter(|l| engine.is_alive(*l))
        && let Some(hooks) = engine.extension::<Layers>().hooks.get()
    {
        (hooks.release)(engine, layer, ev);
    }
}
