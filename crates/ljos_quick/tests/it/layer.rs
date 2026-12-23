//! The layer above a window's content: drawn over the root item, asked
//! first by the pointer, and part of the same window.

use crate::common;

use std::cell::Cell;
use std::rc::Rc;

use common::*;
use ljos_engine::{Engine, LjosType, MetaRef, ObjectId, Value};
use ljos_quick::focus::{FocusReason, force_active_focus};
use ljos_quick::{
    Item, LayerHooks, MouseArea, PointerEvent, Rectangle, add_data, layer_host, layer_of,
    on_screen, register_window_type, set_layer, set_layer_focus, set_layer_hooks, window_item,
    window_of,
};
use ljos_runtime::Time;

thread_local! {
    /// What the hooks of the test were asked.
    static PRESSES: Cell<u32> = const { Cell::new(0) };
    static RELEASES: Cell<u32> = const { Cell::new(0) };
    static POINTS: Cell<u32> = const { Cell::new(0) };
    /// The hook keeps the pointer from everything under the layer.
    static MODAL: Cell<bool> = const { Cell::new(false) };
    /// The layer and the item it last heard was refused focus.
    static REFUSED: Cell<Option<(ObjectId, ObjectId)>> = const { Cell::new(None) };
}

fn hooks() -> LayerHooks {
    LayerHooks {
        filter: |e, layer, hits| {
            if MODAL.get() {
                hits.retain(|h| window_item(e, *h) != *h && e.visual_parent(*h) == Some(layer));
            }
        },
        pointer: |_, _, _| POINTS.set(POINTS.get() + 1),
        press: |_, _, _| PRESSES.set(PRESSES.get() + 1),
        release: |_, _, _| RELEASES.set(RELEASES.get() + 1),
    }
}

/// A root with an area over all of it, and a layer with a smaller area.
fn world(e: &Engine) -> (ObjectId, ObjectId, ObjectId, ObjectId) {
    let root = make::<Item>(e, None);
    geom(e, root, 0.0, 0.0, 100.0, 100.0);
    let under = make::<MouseArea>(e, Some(root));
    geom(e, under, 0.0, 0.0, 100.0, 100.0);
    let layer = make::<Item>(e, None);
    geom(e, layer, 0.0, 0.0, 100.0, 100.0);
    let over = make::<MouseArea>(e, Some(layer));
    geom(e, over, 20.0, 20.0, 30.0, 30.0);
    set_layer(e, root, layer);
    (root, under, layer, over)
}

fn press(s: &mut ljos_quick::QuickScene, e: &Engine, x: f64, y: f64) {
    s.pointer_event(e, &PointerEvent::press(x, y, Time::ZERO));
}

fn pressed(e: &Engine, area: ObjectId) -> bool {
    get(e, area, "pressed").to_boolean()
}

#[test]
fn a_layer_belongs_to_the_window_of_its_tree() {
    let e = engine();
    let (root, under, layer, over) = world(&e);
    assert_eq!(layer_of(&e, root), Some(layer));
    assert_eq!(layer_host(&e, layer), Some(root));
    assert_eq!(layer_host(&e, root), None);
    assert_eq!(window_item(&e, over), root);
    assert_eq!(window_item(&e, under), root);
    // No scene shows the tree yet.
    assert_eq!(window_of(&e, over), None);
    let mut s = scene(&e, root, 100.0, 100.0);
    frame(&mut s, &e);
    assert_eq!(window_of(&e, over), Some(root));
}

#[test]
fn the_pointer_asks_the_layer_before_the_content() {
    let e = engine();
    set_layer_hooks(&e, hooks());
    let (root, under, _, over) = world(&e);
    let mut s = scene(&e, root, 100.0, 100.0);
    frame(&mut s, &e);

    press(&mut s, &e, 30.0, 30.0);
    assert!(pressed(&e, over));
    assert!(!pressed(&e, under));
    s.pointer_event(&e, &PointerEvent::release(30.0, 30.0, Time::ZERO));

    // Beside what is in the layer the content is reached as before.
    press(&mut s, &e, 80.0, 80.0);
    assert!(pressed(&e, under));
    s.pointer_event(&e, &PointerEvent::release(80.0, 80.0, Time::ZERO));
    assert_eq!((PRESSES.get(), RELEASES.get()), (2, 2));
    assert_eq!(POINTS.get(), 4);
}

#[test]
fn the_maker_of_a_layer_can_keep_the_pointer_from_the_content() {
    let e = engine();
    set_layer_hooks(&e, hooks());
    let (root, under, _, over) = world(&e);
    let mut s = scene(&e, root, 100.0, 100.0);
    frame(&mut s, &e);
    MODAL.set(true);
    press(&mut s, &e, 80.0, 80.0);
    assert!(!pressed(&e, under));
    s.pointer_event(&e, &PointerEvent::release(80.0, 80.0, Time::ZERO));
    press(&mut s, &e, 30.0, 30.0);
    assert!(pressed(&e, over));
    MODAL.set(false);
}

#[test]
fn a_layer_that_was_destroyed_is_no_layer() {
    let e = engine();
    let (root, _, layer, _) = world(&e);
    e.destroy_now(layer);
    assert_eq!(layer_of(&e, root), None);
    let mut s = scene(&e, root, 100.0, 100.0);
    let out = frame(&mut s, &e);
    assert_eq!(out.next_wake, None);
    assert!(!s.needs_frame());
}

/// The layer of a window drawn in another's tree is no child of it, and
/// what is in the layer goes off the screen with the window all the same.
#[test]
fn what_is_in_the_layer_of_a_hidden_window_is_not_on_the_screen() {
    let e = engine();
    register_window_type(&e, MetaRef::Static(Rectangle::static_meta()));
    let (root, _, _, over_all) = world(&e);
    let window = make::<Rectangle>(&e, Some(root));
    let layer = make::<Item>(&e, None);
    let over = make::<Item>(&e, Some(layer));
    set_layer(&e, window, layer);
    let told = Rc::new(Cell::new((false, 0)));
    let t = told.clone();
    e.effect_in(over, move |e| t.set((on_screen(e, over), t.get().1 + 1)))
        .unwrap();
    assert_eq!(told.get(), (true, 1));

    set(&e, window, "visible", Value::Bool(false));
    assert_eq!(told.get(), (false, 2), "the effect is asked again");
    assert!(get(&e, over, "visible").to_boolean(), "it reads as given");
    assert!(on_screen(&e, over_all), "the layer of the other window");
}

/// An item made under `parent` with `focus: true`.
fn made_with_focus(e: &Engine, parent: ObjectId) -> ObjectId {
    let o = e
        .create_native_incomplete(Item::default(), Some(parent))
        .unwrap();
    add_data(e, parent, o).unwrap();
    set(e, o, "focus", Value::Bool(true));
    e.complete(o).unwrap();
    o
}

#[test]
fn the_layer_hears_of_content_refused_focus_because_the_layer_has_it() {
    let e = engine();
    set_layer_focus(&e, |_, layer, item| REFUSED.set(Some((layer, item))));
    let (root, under, layer, over) = world(&e);
    force_active_focus(&e, over, FocusReason::Other);
    let first = made_with_focus(&e, root);
    assert_eq!(REFUSED.get(), Some((layer, first)));
    assert!(!get(&e, first, "focus").to_boolean());

    // Refused because the content has its own focus item: not the
    // layer's business.
    REFUSED.set(None);
    force_active_focus(&e, under, FocusReason::Other);
    let second = made_with_focus(&e, root);
    assert_eq!(REFUSED.get(), None);
    assert!(!get(&e, second, "focus").to_boolean());
}
