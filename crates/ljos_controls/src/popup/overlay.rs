//! The overlay of a window: the item above its content that the popups
//! are in, and `Overlay`, the attached type that names it.
//!
//! There is one per window, made when the first popup or the first
//! `Overlay.overlay` needs it: for a `Window`, that can be while its tree
//! is still made, before a scene shows it. It is the layer of the window
//! (`ljos_quick::set_layer`): drawn over the root item, asked first by the
//! pointer, and not among the root's children, as the root may be a
//! positioner; its `parent` reads the root, as in Qt, or for a `Window`
//! the item its content is in. A `Window` that no host shows, drawn in the
//! tree it was put in, is such a root too: its overlay is over it and
//! under the windows drawn after it. Its children are the items of the
//! popups in the order they were opened, each shade right before the popup
//! it is for.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-overlay.html and
//! the `closePolicy` of doc.qt.io/qt-6/qml-qtquick-controls-popup.html;
//! pinned by `features/controls/overlay.feature`, `overlay-window.feature`,
//! `popup-close-policy.feature` and `popup-pointer.feature`.

use ljos_engine::{
    Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, QtObject, Value, WriteKind,
};
use ljos_quick::{
    Item, LayerHooks, PointerEvent, child_items, contains_point, is_item, scene_transform,
    set_parent_item,
};
use ljos_render::kurbo;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::item::is_inside;
use super::keyboard::{Give, Ledger};
use super::{Popup, PopupState, close_policy, dismiss, item_of, popup_of, state_of};
use crate::util::{author_set, check, flag, is_a, num, object, set_computed, warn};

/// The overlay is above everything a window's content can be (the number
/// is the one Qt's reads).
const OVERLAY_Z: f64 = 1_000_001.0;

/// `Overlay` (QtQuick.Controls): only ever used attached, as
/// `Overlay.overlay` on an item and `Overlay.modal` on a popup.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "Overlay",
    attached = OverlayAttached,
    uncreatable
)]
pub struct Overlay {}

/// What `Overlay.` attaches to an item or a popup.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "OverlayAttached")]
pub struct OverlayAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// The overlay of the window the item is in, an item.
    #[ljos(notify, readonly, holds = "Item")]
    pub overlay: Option<ObjectId>,
    /// The component of the shade behind the popup while it is modal.
    #[ljos(notify, object = "Component")]
    pub modal: Option<ObjectId>,
    /// The same for a popup that dims without being modal.
    #[ljos(notify, object = "Component")]
    pub modeless: Option<ObjectId>,
}

/// The overlay itself. QML reaches it as `Overlay.overlay`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "OverlayItem", extends = Item)]
pub struct OverlayItem {
    #[ljos(base)]
    pub item: Item,
    /// Where the pointer was last pressed or released, in the scene.
    #[ljos(skip)]
    pointer: Cell<Option<(f64, f64)>>,
    /// Who gets the keyboard when a popup that has it goes.
    #[ljos(skip)]
    keyboard: RefCell<Ledger<ObjectId>>,
    /// The shown popups, the lowest first, kept as they are shown and
    /// hidden: a press, a release and the pointer filter read it, and
    /// rebuilding it from the children each time made them cost as much
    /// as the overlay is full.
    #[ljos(skip)]
    shown: RefCell<Rc<Vec<Shown>>>,
    /// The order of the next popup shown, which breaks a tie in `z`.
    #[ljos(skip)]
    next: Cell<u64>,
}

/// A shown popup in the stack of its overlay.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shown {
    pub(super) item: ObjectId,
    pub(super) popup: ObjectId,
    /// When it was shown, among the others.
    order: u64,
}

fn remember_pointer(engine: &Engine, overlay: ObjectId, at: kurbo::Point) {
    let _ = engine.with::<OverlayItem, _>(overlay, |o| o.pointer.set(Some((at.x, at.y))));
}

/// Where the pointer was last pressed or released in the scene `popup` is
/// in: what a menu that is asked to open "here" goes by.
pub(crate) fn last_pointer(engine: &Engine, popup: ObjectId) -> Option<kurbo::Point> {
    let overlay = engine.visual_parent(super::item_of(engine, popup)?)?;
    engine
        .with::<OverlayItem, _>(overlay, |o| o.pointer.get())
        .ok()
        .flatten()
        .map(|(x, y)| kurbo::Point::new(x, y))
}

/// The item of the window's content that has the keyboard, or had it
/// before the popups that hold it now took it: what an edit chosen in
/// `popup` (a menu's Cut, say) acts on.
pub(crate) fn content_keyboard(engine: &Engine, popup: ObjectId) -> Option<ObjectId> {
    let overlay = engine.visual_parent(super::item_of(engine, popup)?)?;
    engine
        .with::<OverlayItem, _>(overlay, |o| o.keyboard.borrow().content())
        .ok()
        .flatten()
        .filter(|c| engine.is_alive(*c) && !is_inside(engine, *c, overlay))
}

/// The overlay of the window whose top item is `top`, made if there is
/// none.
pub(super) fn ensure(engine: &Engine, top: ObjectId) -> Result<ObjectId, EngineError> {
    engine.untrack(|| {
        if let Some(layer) = ljos_quick::layer_of(engine, top) {
            return Ok(layer);
        }
        let o = engine.create_native_incomplete(OverlayItem::default(), Some(top))?;
        // Before anything is written: a write runs the effects of other
        // popups, and one that looked for the overlay now would make a
        // second, which nothing would ever show.
        ljos_quick::set_layer(engine, top, o);
        for (prop, v) in [
            (Item::Z.index, Value::Real(OVERLAY_Z)),
            (Item::VISIBLE.index, Value::Bool(false)),
            // The scene keeps it as large as the window; until its first
            // frame the window's own size is the best guess.
            (
                Item::WIDTH.index,
                Value::Real(num(engine, top, Item::WIDTH.index)),
            ),
            (
                Item::HEIGHT.index,
                Value::Real(num(engine, top, Item::HEIGHT.index)),
            ),
        ] {
            engine.write(o, prop, v, WriteKind::Imperative)?;
        }
        engine.complete(o)?;
        // QML reads the window's item as its parent, as in Qt, where it
        // is that item's last child; here it stays out of the item's
        // `children`, which a positioner or a layout would place it by.
        // After completion, which would make the declared parent the
        // item's parent in the tree too.
        engine.write_internal(
            o,
            Item::PARENT.index,
            Value::Object(crate::window::root_of(engine, top)),
            WriteKind::Imperative,
        )?;
        // A popup that is destroyed while open leaves without a word.
        engine.effect_in(o, move |e| {
            let _ = e.read(o, Item::CHILDREN.index);
            e.untrack(|| changed(e, o));
        })?;
        // What has the keyboard in the content is what a popup gives it
        // back to. It is followed rather than saved by the popup that
        // takes it: the keyboard also enters a popup that did not ask
        // for it, when an item in it is given focus.
        engine.effect_in(o, move |e| {
            let window = ljos_quick::window_item(e, top);
            let now = ljos_quick::focus::watch_active_focus_item(e, window);
            e.untrack(|| {
                let now = now.filter(|n| !is_inside(e, *n, o));
                if let Some(now) = now.filter(|_| hidden_window(e, o).is_none()) {
                    let _ =
                        e.with::<OverlayItem, _>(o, |ov| ov.keyboard.borrow_mut().content_has(now));
                }
            });
        })?;
        Ok(o)
    })
}

/// The shown popups of an overlay, the lowest first: by `z`, and in the
/// order they were shown among equals. Sorted again only when a `z` has
/// changed since, and a popup destroyed or moved away while shown is
/// dropped as it is met; otherwise this is the list the overlay keeps.
pub(super) fn stack(engine: &Engine, overlay: ObjectId) -> Rc<Vec<Shown>> {
    engine.untrack(|| {
        let Ok(cached) = engine.with::<OverlayItem, _>(overlay, |o| o.shown.borrow().clone())
        else {
            return Rc::default();
        };
        let current = |s: &Shown| {
            engine.is_alive(s.popup)
                && engine.visual_parent(s.item) == Some(overlay)
                && super::is_shown(engine, s.popup)
        };
        let z = |s: &Shown| num(engine, s.item, Item::Z.index);
        let in_order = |a: &Shown, b: &Shown| z(a).total_cmp(&z(b)).then(a.order.cmp(&b.order));
        if cached.iter().all(current) && cached.windows(2).all(|w| in_order(&w[0], &w[1]).is_le()) {
            return cached;
        }
        let mut fresh: Vec<Shown> = cached.iter().copied().filter(|s| current(s)).collect();
        fresh.sort_by(in_order);
        let fresh = Rc::new(fresh);
        let _ = engine.with::<OverlayItem, _>(overlay, |o| *o.shown.borrow_mut() = fresh.clone());
        fresh
    })
}

/// `popup`, drawn by `item`, is shown in `overlay` now, above the others
/// of its `z`.
fn add_shown(engine: &Engine, overlay: ObjectId, item: ObjectId, popup: ObjectId) {
    let _ = engine.with::<OverlayItem, _>(overlay, |o| {
        let order = o.next.get();
        o.next.set(order + 1);
        let mut shown = o.shown.borrow_mut();
        let list = Rc::make_mut(&mut shown);
        list.retain(|s| s.popup != popup);
        list.push(Shown { item, popup, order });
    });
}

/// `popup` is no longer shown in `overlay`.
pub(super) fn remove_shown(engine: &Engine, overlay: ObjectId, popup: ObjectId) {
    let _ = engine.with::<OverlayItem, _>(overlay, |o| {
        let mut shown = o.shown.borrow_mut();
        if shown.iter().any(|s| s.popup == popup) {
            Rc::make_mut(&mut shown).retain(|s| s.popup != popup);
        }
    });
}

// --------------------------------------------------------------- keyboard

/// The window drawn in another's tree that `overlay` is over, while it is
/// not shown: the keyboard is in another one, and stays there.
pub(super) fn hidden_window(engine: &Engine, overlay: ObjectId) -> Option<ObjectId> {
    engine.untrack(|| {
        ljos_quick::layer_host(engine, overlay).filter(|w| {
            ljos_quick::is_nested_window(engine, *w) && crate::window::is_unshown(engine, *w)
        })
    })
}

/// Whether `item` is in `window` itself, or in one of its popups.
pub(super) fn is_in_window(engine: &Engine, item: ObjectId, window: ObjectId) -> bool {
    engine.is_alive(item) && engine.untrack(|| ljos_quick::layer_top(engine, item)) == window
}

/// `popup` takes the keyboard of `overlay` as it opens. False when it has
/// already taken it.
pub(super) fn take_keyboard(engine: &Engine, overlay: ObjectId, popup: ObjectId) -> bool {
    // What has the keyboard in the content, read now: the effect in
    // `ensure` hears of it only when the flush ends, after a popup that
    // opens in the same one has taken it, and never for a popup shown
    // before its window, whose content has not had the keyboard yet.
    let hidden = hidden_window(engine, overlay);
    let content = ljos_quick::layer_host(engine, overlay)
        .filter(|_| hidden.is_none())
        .map(|top| engine.untrack(|| ljos_quick::window_item(engine, top)))
        .and_then(|window| ljos_quick::focus::tree_focus_item(engine, window))
        .filter(|c| !is_inside(engine, *c, overlay));
    // What had the keyboard while the window is not shown may be in another
    // one, and does not get it when the popup goes (measured on Qt 6.12.1).
    let foreign = hidden.is_some_and(|window| {
        let last = engine.with::<OverlayItem, _>(overlay, |o| o.keyboard.borrow().content());
        last.is_ok_and(|c| c.is_some_and(|c| !is_in_window(engine, c, window)))
    });
    engine
        .with::<OverlayItem, _>(overlay, |o| {
            let mut k = o.keyboard.borrow_mut();
            let took = k.take(popup);
            if took && foreign {
                k.forget_content();
            }
            if let Some(c) = content.filter(|_| took) {
                k.content_has(c);
            }
            took
        })
        .unwrap_or(false)
}

/// Whether `popup` took the keyboard of `overlay` and has not gone since.
pub(super) fn holds_keyboard(engine: &Engine, overlay: ObjectId, popup: ObjectId) -> bool {
    engine
        .with::<OverlayItem, _>(overlay, |o| o.keyboard.borrow().holds(popup))
        .unwrap_or(false)
}

/// `popup` goes from `overlay`; `had` says whether it has the keyboard.
/// Where the keyboard goes: a popup it is given to is one still shown.
pub(super) fn give_keyboard(
    engine: &Engine,
    overlay: ObjectId,
    popup: ObjectId,
    had: bool,
) -> Give<ObjectId> {
    let alive =
        |id: ObjectId| engine.is_alive(id) && state_of(engine, id).is_none_or(|s| s.shown.get());
    engine
        .with::<OverlayItem, _>(overlay, |o| {
            o.keyboard.borrow_mut().leave(popup, had, alive)
        })
        .unwrap_or(Give::Keep)
}

/// A popup was shown or hidden: the overlay is there while one is shown,
/// while the window has a drawer, which can be dragged in at any time
/// (measured on qml6: so it is with one that is not interactive too), and
/// while it holds an item of the application's, shown or not (measured
/// too).
pub(super) fn changed(engine: &Engine, overlay: ObjectId) {
    if !engine.is_alive(overlay) {
        return;
    }
    let any = !stack(engine, overlay).is_empty()
        || has_drawer(engine, overlay)
        || has_own_item(engine, overlay);
    check(
        engine,
        "overlay",
        set_computed(engine, overlay, Item::VISIBLE.index, Value::Bool(any)),
    );
}

fn has_drawer(engine: &Engine, overlay: ObjectId) -> bool {
    engine.untrack(|| {
        child_items(engine, overlay)
            .into_iter()
            .filter_map(|item| popup_of(engine, item))
            .any(|popup| super::kind_of(engine, popup).is_drawer())
    })
}

/// An item put in the overlay by the application (`parent:
/// Overlay.overlay`): neither a popup's, which is there while the popup
/// is closed too, nor its shade.
fn has_own_item(engine: &Engine, overlay: ObjectId) -> bool {
    engine.untrack(|| {
        child_items(engine, overlay)
            .into_iter()
            .any(|item| !engine.owner(item).is_some_and(|o| is_a::<Popup>(engine, o)))
    })
}

/// Makes the shade of `popup`, if it has one, as a child of `overlay`.
///
/// What it looks like is the style's: the component its `Overlay.modal`
/// or `Overlay.modeless` holds, which each style's popups set. A popup
/// with neither has a plain item behind it when it is modal, which only
/// keeps the pointer from what is under it, and nothing when it only
/// dims (measured on Qt 6.11.2 and 6.12.0, `overlay-shade.feature`).
///
/// The overlay owns the shade's opacity, as Qt's does. A shade is shown at
/// the opacity its component gave it, or at 1, and `state` keeps that for
/// the popup that is opened again as it goes.
fn make_shade(
    engine: &Engine,
    popup: ObjectId,
    state: &PopupState,
    overlay: ObjectId,
) -> Result<Option<ObjectId>, EngineError> {
    if !flag(engine, popup, Popup::DIM.index) {
        return Ok(None);
    }
    let modal = flag(engine, popup, Popup::MODAL.index);
    let component = engine
        .existing_attached_object(popup, &MetaRef::Static(Overlay::static_meta()))
        .and_then(|att| {
            let prop = if modal {
                OverlayAttached::MODAL.index
            } else {
                OverlayAttached::MODELESS.index
            };
            object(engine, att, prop)
        });
    let drawer = super::kind_of(engine, popup).is_drawer();
    let shade = match component {
        // The popup owns its shade, but the shade is not the popup's
        // content: a popup with one item in it takes that item's size.
        // It starts clear and is then shown, so that a style that
        // animates its opacity fades it in; a drawer's follows the drawer.
        // The toolkit makes it clear, so that an opacity the component
        // gives is still the author's once it has been made.
        Some(c) => engine.component_create_owned(c, popup, |e, shade| {
            if !drawer && is_item(e, shade) {
                check(e, "shade", write_opacity(e, shade, 0.0, WriteKind::Host));
            }
        })?,
        None if modal => {
            let item = engine.create_native_incomplete(Item::default(), Some(popup))?;
            engine.complete(item)?;
            item
        }
        None => return Ok(None),
    };
    if !is_item(engine, shade) {
        engine.destroy(shade);
        return Ok(None);
    }
    for size in [Item::WIDTH.index, Item::HEIGHT.index] {
        engine.bind(shade, size, move |e| e.read(overlay, size))?;
    }
    engine.bind(shade, Item::Z.index, move |e| e.read(popup, Popup::Z.index))?;
    if drawer {
        // The shade fades in as the drawer comes in.
        engine.bind(shade, Item::OPACITY.index, move |e| {
            super::drawer::shade_opacity(e, popup)
        })?;
    }
    set_parent_item(engine, shade, Some(overlay))?;
    if !drawer {
        // Qt 6.11: a bound opacity is taken once, as the shade is shown;
        // the write that shows it ends the binding (6.12.0 too).
        let to = if author_set(engine, shade, Item::OPACITY.index) {
            engine.untrack(|| num(engine, shade, Item::OPACITY.index))
        } else {
            1.0
        };
        state.shade_opacity.set(to);
        set_opacity(engine, shade, to)?;
    }
    Ok(Some(shade))
}

fn set_opacity(engine: &Engine, shade: ObjectId, to: f64) -> Result<(), EngineError> {
    write_opacity(engine, shade, to, WriteKind::Imperative)
}

fn write_opacity(
    engine: &Engine,
    shade: ObjectId,
    to: f64,
    kind: WriteKind,
) -> Result<(), EngineError> {
    engine.write(shade, Item::OPACITY.index, Value::Real(to), kind)
}

/// `popup` starts to go: its shade goes clear at once, or as its style
/// animates it, while the popup's exit runs. A drawer's follows the
/// drawer out.
pub(super) fn clear_shade(
    engine: &Engine,
    popup: ObjectId,
    state: &PopupState,
) -> Result<(), EngineError> {
    if super::kind_of(engine, popup).is_drawer() {
        return Ok(());
    }
    match state.dimmer.get().filter(|d| engine.is_alive(*d)) {
        Some(shade) => set_opacity(engine, shade, 0.0),
        None => Ok(()),
    }
}

/// `popup` is opened again as it goes: its shade, which went clear as it
/// started to, is shown again at once (measured on Qt 6.11.2 and 6.12.0,
/// `overlay-shade.feature`). A drawer's follows the drawer.
pub(super) fn show_shade_again(
    engine: &Engine,
    popup: ObjectId,
    state: &PopupState,
) -> Result<(), EngineError> {
    if super::kind_of(engine, popup).is_drawer() {
        return Ok(());
    }
    match state.dimmer.get().filter(|d| engine.is_alive(*d)) {
        Some(shade) => set_opacity(engine, shade, state.shade_opacity.get()),
        None => Ok(()),
    }
}

fn drop_shade(engine: &Engine, state: &PopupState) -> Result<(), EngineError> {
    if let Some(old) = state.dimmer.take().filter(|d| engine.is_alive(*d)) {
        // Out of the overlay now; the object goes at the next pass.
        set_parent_item(engine, old, None)?;
        engine.destroy(old);
    }
    Ok(())
}

/// Puts a popup that is being shown above the others, behind a new shade
/// if it has one.
pub(super) fn raise(
    engine: &Engine,
    popup: ObjectId,
    state: &PopupState,
    item: ObjectId,
    overlay: ObjectId,
) -> Result<(), EngineError> {
    drop_shade(engine, state)?;
    let shade = make_shade(engine, popup, state, overlay)?;
    state.dimmer.set(shade);
    let last = child_items(engine, overlay).last().copied();
    if last != Some(item) {
        // To the end of the overlay's children: there is no other way to
        // move an item among its siblings.
        engine.batch(|| {
            set_parent_item(engine, item, None)?;
            set_parent_item(engine, item, Some(overlay))
        })?;
    }
    add_shown(engine, overlay, item, popup);
    Ok(())
}

/// `modal` or `dim` changed: a shown popup gets the shade that goes with
/// what it is now.
pub(super) fn reshade(engine: &Engine, popup: ObjectId) -> Result<(), EngineError> {
    let Some(state) = state_of(engine, popup) else {
        return Ok(());
    };
    let Some(item) = item_of(engine, popup) else {
        return Ok(());
    };
    if !state.shown.get() {
        return Ok(());
    }
    engine.untrack(|| {
        let Some(overlay) = engine.visual_parent(item) else {
            return Ok(());
        };
        drop_shade(engine, &state)?;
        if let Some(shade) = make_shade(engine, popup, &state, overlay)? {
            state.dimmer.set(Some(shade));
            // The shade goes right before the popup it is for.
            let children = child_items(engine, overlay);
            let after: Vec<ObjectId> = children
                .iter()
                .copied()
                .skip_while(|c| *c != item)
                .filter(|c| *c != shade)
                .collect();
            if after.first() == Some(&item) && after.len() == 1 {
                // The popup is the top one, where a shade made later is
                // above it: the popup goes over it again. Its focus goes
                // along (`ljos_quick` moves a focus item with its scope).
                engine.batch(|| {
                    set_parent_item(engine, item, None)?;
                    set_parent_item(engine, item, Some(overlay))
                })?;
            } else {
                for c in after {
                    engine.batch(|| {
                        set_parent_item(engine, c, None)?;
                        set_parent_item(engine, c, Some(overlay))
                    })?;
                }
            }
        }
        super::item::set_modal(engine, popup, item)
    })
}

// ---------------------------------------------------------------- pointer

pub(super) fn point_in(engine: &Engine, item: ObjectId, scene: kurbo::Point) -> bool {
    let local = engine.untrack(|| scene_transform(engine, item)).inverse() * scene;
    contains_point(engine, item, local)
}

fn policy(engine: &Engine, popup: ObjectId) -> i32 {
    engine
        .untrack(|| engine.read(popup, Popup::CLOSE_POLICY.index))
        .to_number() as i32
}

pub(super) fn is_modal(engine: &Engine, popup: ObjectId) -> bool {
    engine.untrack(|| flag(engine, popup, Popup::MODAL.index))
}

fn outside_parent(engine: &Engine, popup: ObjectId, at: kurbo::Point) -> bool {
    let parent = engine.untrack(|| object(engine, popup, Popup::PARENT.index));
    parent
        .filter(|p| is_item(engine, *p))
        .is_none_or(|p| !point_in(engine, p, at))
}

/// What is beneath the topmost modal popup does not get the pointer.
fn filter(engine: &Engine, overlay: ObjectId, hits: &mut Vec<ObjectId>) {
    let stack = stack(engine, overlay);
    let Some(first) = stack.iter().rposition(|s| is_modal(engine, s.popup)) else {
        return;
    };
    let reachable = &stack[first..];
    hits.retain(|h| reachable.iter().any(|s| is_inside(engine, *h, s.item)));
}

/// The parts of the window F6 moves the keyboard between: its content
/// and the shown popups, stacked; with a modal one shown, only it and what
/// is above it.
fn regions(engine: &Engine, overlay: ObjectId, out: &mut Vec<ObjectId>) {
    let stack = stack(engine, overlay);
    let content = out.first().copied();
    out.clear();
    match stack.iter().rposition(|s| is_modal(engine, s.popup)) {
        Some(first) => out.extend(stack[first..].iter().map(|s| s.item)),
        None => {
            out.extend(content);
            out.extend(stack.iter().map(|s| s.item));
        }
    }
}

/// Whether a shortcut of the window keeps its keys. Only a shown popup that
/// is modal or closes on Escape takes them away, from every shortcut not
/// declared in it or in a popup above it; one held in a window's property
/// always keeps them. Beneath a sheet, the window's Back is not
/// the sheet's.
fn shortcut(engine: &Engine, overlay: ObjectId, shortcut: ObjectId) -> bool {
    let stack = stack(engine, overlay);
    // Qt 6.12: from the top down, a tooltip is passed over, and the first
    // popup that is modal or closes on Escape keeps the window's shortcuts
    // from the ones outside it and the popups it covers; one that is
    // neither keeps none.
    let blocks = |p| is_modal(engine, p) || policy(engine, p) & close_policy::ON_ESCAPE != 0;
    let mut over = Vec::new();
    for s in stack.iter().rev() {
        if is_a::<crate::ToolTip>(engine, s.popup) {
            continue;
        }
        over.push(s);
        if blocks(s.popup) {
            break;
        }
    }
    if !over.last().is_some_and(|s| blocks(s.popup)) {
        return true;
    }
    let mut prev = shortcut;
    let mut cur = engine.owner(shortcut);
    for _ in 0..crate::util::DEPTH {
        let Some(o) = cur else { break };
        if over.iter().any(|s| is_inside(engine, o, s.item)) {
            return true;
        }
        if is_a::<Popup>(engine, o) {
            // Qt 6.12: a popup that is not shown does not take its
            // shortcuts away while another one is.
            return over.iter().any(|s| s.popup == o) || !stack.iter().any(|s| s.popup == o);
        }
        if is_a::<crate::Window>(engine, o) {
            // Qt 6.12: a shortcut a window holds in a property is in no
            // item, and no popup keeps it; one declared in the window is
            // in its content.
            return !is_item(engine, prev) && !declared_in(engine, o, prev);
        }
        prev = o;
        cur = engine.owner(o);
    }
    false
}

/// Whether `obj` was declared in the body of `window`.
fn declared_in(engine: &Engine, window: ObjectId, obj: ObjectId) -> bool {
    let mut lists = vec![Item::DATA.index, Item::RESOURCES.index];
    if is_a::<crate::ApplicationWindow>(engine, window) {
        lists.push(crate::ApplicationWindow::CONTENT_DATA.index);
    }
    engine.untrack(|| {
        lists.into_iter().any(|p| {
            (0..engine.list_count(window, p)).any(|i| engine.list_at(window, p, i) == Some(obj))
        })
    })
}

/// The policies that close a popup on one half of a click: anywhere beside
/// the popup, and only outside its parent too.
struct Closing {
    outside: i32,
    outside_parent: i32,
}

const ON_PRESS: Closing = Closing {
    outside: close_policy::ON_PRESS_OUTSIDE,
    outside_parent: close_policy::ON_PRESS_OUTSIDE_PARENT,
};

const ON_RELEASE: Closing = Closing {
    outside: close_policy::ON_RELEASE_OUTSIDE,
    outside_parent: close_policy::ON_RELEASE_OUTSIDE_PARENT,
};

/// Whether `popup` closes on a press or a release at `at`, a point beside
/// it.
fn closes(engine: &Engine, popup: ObjectId, at: kurbo::Point, on: &Closing) -> bool {
    let policy = policy(engine, popup);
    policy & on.outside != 0
        || (policy & on.outside_parent != 0 && outside_parent(engine, popup, at))
}

/// Whether a click at `at`, a point of the window, closes `popup` where no
/// other popup is above it, for a tool that reads the scene (the design
/// audit): the overlay's own answer to a press and a release there, without
/// either.
pub fn popup_closes_at(engine: &Engine, popup: ObjectId, at: kurbo::Point) -> bool {
    item_of(engine, popup).is_some_and(|item| !point_in(engine, item, at))
        && (closes(engine, popup, at, &ON_PRESS) || closes(engine, popup, at, &ON_RELEASE))
}

/// Walks the shown popups from the top one down to the first the point
/// is in, or the first modal one: those are the ones a press or release
/// beside them can close.
fn beside(engine: &Engine, overlay: ObjectId, at: kurbo::Point, mut f: impl FnMut(ObjectId)) {
    for &Shown { item, popup, .. } in stack(engine, overlay).iter().rev() {
        if !engine.is_alive(popup) || !super::is_shown(engine, popup) {
            // Closed by a handler of the one above.
            continue;
        }
        let inside = point_in(engine, item, at);
        let modal = is_modal(engine, popup);
        if !inside {
            f(popup);
        } else if let Some(s) = state_of(engine, popup) {
            s.pressed_outside.set(false);
        }
        if inside || modal {
            break;
        }
    }
}

fn press(engine: &Engine, overlay: ObjectId, ev: &PointerEvent) {
    let at = ev.pos;
    beside(engine, overlay, at, |popup| {
        if let Some(s) = state_of(engine, popup) {
            s.pressed_outside.set(true);
        }
        if closes(engine, popup, at, &ON_PRESS) {
            check(engine, "close", dismiss(engine, popup));
        }
    });
    super::drawer_drag::pressed(engine, overlay, ev);
}

fn release(engine: &Engine, overlay: ObjectId, ev: &PointerEvent) {
    let at = ev.pos;
    super::drawer_drag::let_go(engine);
    beside(engine, overlay, at, |popup| {
        // Only what was pressed beside is released beside: a drag that
        // began on the popup and ends off it closes nothing.
        let began_outside =
            state_of(engine, popup).is_some_and(|s| s.pressed_outside.replace(false));
        if !began_outside {
            return;
        }
        if closes(engine, popup, at, &ON_RELEASE) {
            check(engine, "close", dismiss(engine, popup));
        }
    });
}

/// The top item of the window whose overlay `item` sees: the tree a scene
/// shows it in, or else, while none does yet, the top of its tree when a
/// `Window` is on the way there. Qt makes a window's items in the window,
/// so its overlay is there before their bindings first run; here a scene
/// or a host takes the window only once its tree is made. Where nothing
/// hosts the windows, a `Window` is an item of the tree it was put in (a
/// `ShellLoader`'s shell, say) and drawn there as a window of its own, so
/// it is the top item itself; one in a `WindowContainer` is part of the
/// window that has the container. An item tree with no `Window` above it
/// has no window until a scene shows it, as in Qt.
///
/// An item in a popup, open or not, is in the window of the popup's
/// parent. The walk goes there rather than up from the popup's item: that
/// item is moved into the overlay by the popup's own effect once the
/// parent has a window, and following it would run this again in the same
/// update. Tracks the parents, so a window moved later (one made loose and
/// put in a shown tree) is followed.
fn window_top(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let mut cur = item;
    let mut in_window = false;
    for _ in 0..1024 {
        if ljos_quick::is_nested_window(engine, cur) {
            return Some(cur);
        }
        in_window |= is_a::<crate::Window>(engine, cur);
        if let Some(popup) = popup_of(engine, cur) {
            cur = object(engine, popup, Popup::PARENT.index)
                .or_else(|| super::default_parent(engine, popup))
                .filter(|p| is_item(engine, *p))?;
            continue;
        }
        match engine.visual_parent(cur) {
            Some(p) => cur = p,
            // The overlay is out of its window item's `children`; its
            // `parent` says which item that is. An overlay is made only
            // for a window's top, so an item in one is in that window
            // even where the walk up from it no longer passes the
            // `Window` that gave the tree its overlay: without that, an
            // item moved into it would be moved out again, and back.
            None if is_a::<OverlayItem>(engine, cur)
                && let Some(p) = object(engine, cur, Item::PARENT.index) =>
            {
                in_window = true;
                cur = p;
            }
            None => {
                return ljos_quick::window_of(engine, cur).or(in_window.then_some(cur));
            }
        }
    }
    None
}

/// What a popup's item inherits from (`LayoutMirroring`): the `Window` the
/// popup's parent is in. In Qt the overlay is a child of that window's
/// content item, so the window passes its mirroring on to every popup in
/// it, and nothing between the window and the popup's parent does. A
/// popup of an item tree with no `Window` inherits nothing: there the
/// overlay is the root item's sibling. The popups of a window in a
/// `WindowContainer` are in the overlay of the window around it, but they
/// are still its own.
fn inherit(engine: &Engine, _overlay: ObjectId, item: ObjectId) -> Option<ObjectId> {
    let popup = popup_of(engine, item)?;
    let mut cur = popup_parent(engine, popup)?;
    for _ in 0..1024 {
        if is_a::<crate::Window>(engine, cur) {
            return Some(cur);
        }
        if let Some(inner) = popup_of(engine, cur) {
            cur = popup_parent(engine, inner)?;
            continue;
        }
        cur = engine.visual_parent(cur)?;
    }
    None
}

/// The item a popup is placed from: its parent, or, for one that hangs
/// from the overlay (a drawer), where it was declared.
fn popup_parent(engine: &Engine, popup: ObjectId) -> Option<ObjectId> {
    object(engine, popup, Popup::PARENT.index)
        .filter(|p| !is_a::<OverlayItem>(engine, *p))
        .or_else(|| super::default_parent(engine, popup))
}

pub(super) fn register(engine: &Engine) {
    ljos_quick::set_layer_hooks(
        engine,
        LayerHooks {
            filter,
            // Of every window: a menu opened "here" may be in another one
            // than what was clicked.
            pointer: remember_pointer,
            press,
            release,
        },
    );
    ljos_quick::set_layer_take(engine, super::drawer_drag::take);
    ljos_quick::set_layer_inherit(engine, inherit);
    ljos_quick::set_layer_regions(engine, regions);
    ljos_quick::set_layer_shortcut(engine, shortcut);
    ljos_quick::set_layer_focus(engine, |e, overlay, item| {
        // A popup that was open before its window was shown gives the
        // keyboard to nobody as it goes (measured on Qt 6.12.1).
        if hidden_window(e, overlay).is_some() {
            return;
        }
        let _ = e.with::<OverlayItem, _>(overlay, |o| o.keyboard.borrow_mut().content_wants(item));
    });
    engine.on_attached_created_of::<OverlayAttached>(|e, owner, att| {
        let bound = e.bind_initial(att, OverlayAttached::OVERLAY.index, move |e| {
            // On a popup it is the overlay the popup is shown in. Its
            // parent is peeked, not read: `parent: Overlay.overlay` is
            // this binding's reader. A popup with no parent yet (before
            // there is a window) goes by where it is declared, so the
            // window that appears there is what gives it one. So does one
            // whose parent is the overlay this gave it: that says nothing
            // of where it is now, and a window taken out of the tree it
            // was declared in (by a host) has an overlay of its own.
            let from = if is_a::<Popup>(e, owner) {
                let given = e.peek(att, OverlayAttached::OVERLAY.index).as_object();
                e.peek(owner, Popup::PARENT.index)
                    .as_object()
                    .filter(|p| e.is_alive(*p) && Some(*p) != given)
                    .or_else(|| super::default_parent(e, owner))
            } else if e.visual_parent(owner).is_none() {
                // An item being made (`parent: Overlay.overlay` is this
                // binding's reader) is in no tree yet: as in Qt, it goes
                // by the window it is declared in.
                super::default_parent(e, owner).or(Some(owner))
            } else {
                Some(owner)
            };
            from.filter(|f| is_item(e, *f))
                .and_then(|f| window_top(e, f))
                .and_then(|top| ensure(e, top).ok())
                .map_or(Value::Null, Value::Object)
        });
        if let Err(err) = bound {
            warn(
                e,
                format!("Overlay: cannot bind the attached properties: {err}"),
            );
        }
        true
    });
}
