//! Where an item is drawn: in its scene, as the desktop's `ljos::item` says,
//! and on the page, with a watch that hears it move.
//!
//! The runtime's items map points themselves (`mapToItem`, `mapToGlobal`),
//! so this asks them rather than walk the tree again. What moves an item on
//! the page ends as a change the page can see: an element's attributes or
//! the tree of elements (its geometry, an item it is in), an image loading,
//! a scroll, or the window's size. A watch listens for those while it lives, and maps again
//! once in the frame after any of them: nothing is asked while nothing moves.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::{Array, Function, Object, Reflect};
use ljos_render::kurbo;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

use super::store::{self, ENGINE, Engine, ObjectId, face_of};
use crate::pure::{Frame, Seen, bounds};

/// Where `point`, in the coordinates of `item`, lies in its window's.
/// Exact under every transform, as `mapToItem(null, point)` in QML. An item
/// with no face (gone, or not an item) answers the point itself.
pub fn map_to_scene(_engine: &Engine, item: ObjectId, point: kurbo::Point) -> kurbo::Point {
    mapped(item, "mapToItem", point, true).unwrap_or(point)
}

/// The rectangle `item` covers in its window's coordinates: the bounds of
/// its four corners mapped by [`map_to_scene`], so a turned item gives the
/// box around it. As the desktop's `ljos::item::scene_rect`.
pub fn scene_rect(engine: &Engine, item: ObjectId) -> kurbo::Rect {
    let (w, h) = size(item);
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
        .map(|(x, y)| map_to_scene(engine, item, kurbo::Point::new(x, y)))
        .map(|p| (p.x, p.y));
    bounds(corners).map_or(kurbo::Rect::ZERO, rect)
}

/// Where `point`, in the coordinates of `item`, is on the page: in the CSS
/// pixels a pointer event's `clientX` and `clientY` measure, as
/// `mapToGlobal(point)` answers on the web. `None` while the item is not on
/// a page.
pub fn map_to_page(_engine: &Engine, item: ObjectId, point: kurbo::Point) -> Option<kurbo::Point> {
    mapped(item, "mapToGlobal", point, false)
}

/// The rectangle `item` covers on the page, in the coordinates of
/// [`map_to_page`]: its scene rectangle moved, and scaled by any zoom of the
/// page's, to where its scene is drawn. `None` while the item is not on a
/// page. A rectangle on the page moves when the page scrolls; to follow it,
/// [`watch_page_rect`].
pub fn page_rect(engine: &Engine, item: ObjectId) -> Option<kurbo::Rect> {
    page_bounds(engine, item).map(rect)
}

fn page_bounds(engine: &Engine, item: ObjectId) -> Option<[f64; 4]> {
    let (w, h) = size(item);
    let mut corners = Vec::with_capacity(4);
    for (x, y) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] {
        let p = map_to_page(engine, item, kurbo::Point::new(x, y))?;
        corners.push((p.x, p.y));
    }
    bounds(corners)
}

/// Tells `told` where `item` is on the page, as [`page_rect`] answers, and
/// again whenever that changes: when the item or an item it is in moves or
/// is resized, when the page or a box on it scrolls, and when the window is
/// resized. The first comes on the next frame, never inside this call; many
/// changes before a frame are told once, with where they ended, and a
/// change that leaves the rectangle where it was is not told. Once the
/// item is gone it is told `None`, even if its id is given to another. It
/// tells until the [`PageRectWatch`] is dropped.
pub fn watch_page_rect(
    _engine: &Engine,
    item: ObjectId,
    told: impl FnMut(&Engine, Option<kurbo::Rect>) + 'static,
) -> PageRectWatch {
    let id = HUB.with_borrow_mut(|hub| {
        hub.next += 1;
        let id = hub.next;
        hub.watches.insert(
            id,
            Watch {
                item,
                face: face_of(item),
                seen: Seen::default(),
                told: Rc::new(RefCell::new(told)),
            },
        );
        id
    });
    listen();
    moved();
    PageRectWatch { id }
}

/// A watch [`watch_page_rect`] made; dropping it ends it.
#[derive(Debug)]
#[must_use = "a watch ends when it is dropped"]
pub struct PageRectWatch {
    id: u64,
}

impl Drop for PageRectWatch {
    fn drop(&mut self) {
        // What the watcher holds goes after the hub is let go: it may hold
        // another watch, whose own drop asks the hub again.
        let gone = HUB.with_borrow_mut(|hub| hub.watches.remove(&self.id));
        drop(gone);
        if HUB.with_borrow(|hub| hub.watches.is_empty()) {
            unlisten();
        }
    }
}

type Told = Rc<RefCell<dyn FnMut(&Engine, Option<kurbo::Rect>)>>;

struct Watch {
    item: ObjectId,
    /// Who `item` was when watched: an id freed with its item may be given
    /// to another, which the watch must not follow.
    face: Option<JsValue>,
    seen: Seen<Option<[f64; 4]>>,
    told: Told,
}

/// What hears the page while any watch lives.
struct Listening {
    mutations: JsValue,
    resizes: Option<JsValue>,
    moved: Closure<dyn FnMut()>,
}

#[derive(Default)]
struct Hub {
    next: u64,
    /// By id, which is the order they were made in.
    watches: BTreeMap<u64, Watch>,
    frame: Frame,
    listening: Option<Listening>,
    came: Option<Closure<dyn FnMut()>>,
}

thread_local! {
    static HUB: RefCell<Hub> = RefCell::default();
}

fn rect([x0, y0, x1, y1]: [f64; 4]) -> kurbo::Rect {
    kurbo::Rect::new(x0, y0, x1, y1)
}

fn size(item: ObjectId) -> (f64, f64) {
    let Some(face) = face_of(item) else {
        return (0.0, 0.0);
    };
    let number = |name: &str| {
        Reflect::get(&face, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
    };
    (number("width"), number("height"))
}

/// `face.method(null, x, y)` with `to_item`, else `face.method(x, y)`; what
/// throws (an item not on a page has nowhere to map to) answers nothing.
fn mapped(item: ObjectId, method: &str, p: kurbo::Point, to_item: bool) -> Option<kurbo::Point> {
    let (face, f) = store::by_ref_face(item, method)?;
    let (x, y) = (JsValue::from_f64(p.x), JsValue::from_f64(p.y));
    let out = if to_item {
        f.call3(&face, &JsValue::NULL, &x, &y)
    } else {
        f.call2(&face, &x, &y)
    }
    .ok()?;
    let number = |name: &str| Reflect::get(&out, &JsValue::from_str(name)).ok()?.as_f64();
    Some(kurbo::Point::new(number("x")?, number("y")?))
}

fn global(name: &str) -> Option<JsValue> {
    Reflect::get(&js_sys::global(), &JsValue::from_str(name))
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
}

fn call(target: &JsValue, method: &str, args: &[&JsValue]) {
    let Ok(f) = Reflect::get(target, &JsValue::from_str(method)) else {
        return;
    };
    let Some(f) = f.dyn_ref::<Function>() else {
        return;
    };
    let args: Array = args.iter().copied().collect();
    let _ = f.apply(target, &args);
}

fn observer(name: &str, moved: &Closure<dyn FnMut()>) -> Option<JsValue> {
    let ctor = global(name)?.dyn_into::<Function>().ok()?;
    Reflect::construct(&ctor, &Array::of1(moved.as_ref())).ok()
}

/// `{ capture: true, passive: true }`: a scroll of any box on the page
/// reaches the document only in its capture, as a scroll does not bubble.
fn scroll_options() -> JsValue {
    let options = Object::new();
    let _ = Reflect::set(&options, &"capture".into(), &JsValue::TRUE);
    let _ = Reflect::set(&options, &"passive".into(), &JsValue::TRUE);
    options.into()
}

fn listen() {
    if HUB.with_borrow(|hub| hub.listening.is_some()) {
        return;
    }
    let (Some(window), Some(document)) = (global("window"), global("document")) else {
        store::console_warn("ljos: watch_page_rect outside a page hears no change");
        return;
    };
    let Ok(root) = Reflect::get(&document, &"documentElement".into()) else {
        return;
    };
    let moved = Closure::<dyn FnMut()>::new(self::moved);
    let Some(mutations) = observer("MutationObserver", &moved) else {
        return;
    };
    // Any attribute may move what is drawn after it (`style`, `class`,
    // `hidden`, an image's `src`), the tree of elements is what an item joins
    // or leaves, and text is what a box grows by. A change that moves nothing
    // is told nothing: the rectangle is compared before it is told.
    let what = Object::new();
    for key in ["subtree", "attributes", "childList", "characterData"] {
        let _ = Reflect::set(&what, &key.into(), &JsValue::TRUE);
    }
    call(&mutations, "observe", &[&root, &what]);
    // A box resized by layout alone, with no change of its own, resizes the
    // page when it is in the page's flow. One inside a box of a fixed size
    // that scrolls or clips does not, and is heard only when something
    // that moves it is (a change above, an image or font that loads).
    let resizes = observer("ResizeObserver", &moved);
    if let Some(resizes) = &resizes {
        call(resizes, "observe", &[&root]);
    }
    let handler: &JsValue = moved.as_ref();
    call(
        &document,
        "addEventListener",
        &[&"scroll".into(), handler, &scroll_options()],
    );
    // An image that loads takes its height and moves what is after it,
    // changing no element; `load` does not bubble, so it too is caught.
    call(
        &document,
        "addEventListener",
        &[&"load".into(), handler, &JsValue::TRUE],
    );
    // A web font that loads changes the width of the text set in it.
    if let Ok(fonts) = Reflect::get(&document, &"fonts".into()) {
        call(
            &fonts,
            "addEventListener",
            &[&"loadingdone".into(), handler],
        );
    }
    call(&window, "addEventListener", &[&"resize".into(), handler]);
    HUB.with_borrow_mut(|hub| {
        hub.listening = Some(Listening {
            mutations,
            resizes,
            moved,
        });
    });
}

fn unlisten() {
    let Some(listening) = HUB.with_borrow_mut(|hub| hub.listening.take()) else {
        return;
    };
    call(&listening.mutations, "disconnect", &[]);
    if let Some(resizes) = &listening.resizes {
        call(resizes, "disconnect", &[]);
    }
    let handler: &JsValue = listening.moved.as_ref();
    if let Some(document) = global("document") {
        call(
            &document,
            "removeEventListener",
            &[&"scroll".into(), handler, &scroll_options()],
        );
        call(
            &document,
            "removeEventListener",
            &[&"load".into(), handler, &JsValue::TRUE],
        );
        if let Ok(fonts) = Reflect::get(&document, &"fonts".into()) {
            call(
                &fonts,
                "removeEventListener",
                &[&"loadingdone".into(), handler],
            );
        }
    }
    if let Some(window) = global("window") {
        call(&window, "removeEventListener", &[&"resize".into(), handler]);
    }
}

/// Something may have moved: one frame is asked for, however many say so.
fn moved() {
    let ask = HUB.with_borrow_mut(|hub| !hub.watches.is_empty() && hub.frame.ask());
    if !ask {
        return;
    }
    let came = HUB.with_borrow_mut(|hub| {
        hub.came
            .get_or_insert_with(|| Closure::<dyn FnMut()>::new(frame))
            .as_ref()
            .clone()
    });
    // A page draws in frames; without them (a worker, which may have the
    // call and refuse it) the next task will do. If neither takes it, the
    // next change asks again rather than wait for a frame never coming.
    let asked = ["requestAnimationFrame", "setTimeout"]
        .into_iter()
        .any(|name| {
            global(name)
                .and_then(|f| f.dyn_into::<Function>().ok())
                .is_some_and(|f| f.call1(&JsValue::NULL, &came).is_ok())
        });
    if !asked {
        HUB.with_borrow_mut(|hub| hub.frame.came());
    }
}

/// Maps every watched item, then tells those that moved, outside the hub:
/// a watcher may make or drop a watch while it is told.
fn frame() {
    let _call = store::Call::enter();
    let items: Vec<(u64, ObjectId, Option<JsValue>)> = HUB.with_borrow_mut(|hub| {
        hub.frame.came();
        hub.watches
            .iter_mut()
            .map(|(&id, w)| {
                // An item watched before it had a face is who it is when it
                // first has one.
                if w.face.is_none() {
                    w.face = face_of(w.item);
                }
                (id, w.item, w.face.clone())
            })
            .collect()
    });
    let mut tell: Vec<(u64, Told, Option<[f64; 4]>)> = Vec::new();
    for (id, item, face) in items {
        let same =
            face.is_some_and(|face| face_of(item).is_some_and(|now| Object::is(&now, &face)));
        let now = if same {
            page_bounds(&ENGINE, item)
        } else {
            None
        };
        HUB.with_borrow_mut(|hub| {
            if let Some(w) = hub.watches.get_mut(&id)
                && w.seen.changed(now)
            {
                tell.push((id, w.told.clone(), now));
            }
        });
    }
    for (id, told, now) in tell {
        // One told before it may have dropped this watch.
        if HUB.with_borrow(|hub| hub.watches.contains_key(&id)) {
            (told.borrow_mut())(&ENGINE, now.map(rect));
        }
    }
}
