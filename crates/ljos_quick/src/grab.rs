//! `Item.grabToImage` and `ItemGrabResult` (QtQuick).
//!
//! A grab is only asked for when it is called: the scene that shows the
//! item takes it at its next frame, which the ask wakes in that scene and
//! no other. The item is drawn there in its own coordinates and cut to its
//! bounds, as that frame left it, with its own opacity and visibility not
//! counted. The picture goes to the callback after the frame, between
//! turns, as an `ItemGrabResult` that scripts own: its `url` names the
//! picture for an image source for as long as the result lives. Nothing
//! is drawn while nothing is asked. An item that leaves every shown window
//! before the frame calls back with an empty result, as in Qt, and wakes
//! no scene while it waits. A window is there while a scene shows it: a
//! grab whose scene is dropped gets the same result, as no frame of that
//! scene comes. The scene only queues it as it goes; the callback runs
//! where every callback after a frame does, in the turn the engine wakes
//! its host for, not under a host that is dropping a scene.

use std::cell::{Cell, RefCell};

use ljos_engine::{
    Atom, Cx, Engine, EngineError, LjosObject, LogLevel, ObjectId, QtObject, Url, Value, ljos_impl,
};
use ljos_render::{ImageHandle, RgbaImage};
use rustc_hash::FxHashMap;

use crate::image::ImageStore;

const CATEGORY: &str = "qml";

/// `ItemGrabResult` (QtQuick): what `Item.grabToImage` calls back with.
///
/// `image` holds the same URL as `url`: Ljós has no image value for a
/// script to hold. Rust reads the pixels with [`grabbed_image`], from the
/// result or from the URL a script hands on.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ItemGrabResult",
    extends = QtObject,
    uncreatable
)]
pub struct ItemGrabResult {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly)]
    pub image: Value,
    #[ljos(readonly)]
    pub url: Url,
    #[ljos(skip)]
    picture: Option<ImageHandle>,
}

#[ljos_impl]
impl ItemGrabResult {
    /// The picture is there: the callback is called after it.
    #[ljos(signal)]
    fn ready();

    /// Writes the picture to `fileName`, a path or a `file:` URL, as the
    /// type its suffix names, at once. Only PNG is written; any other
    /// type, or a file that cannot be written, gives false.
    #[ljos(invokable, name = "saveToFile")]
    fn save_to_file(cx: &Cx, file_name: Value) -> bool {
        let Some(picture) = grabbed_image(cx.engine, &Value::Object(cx.this)) else {
            return false;
        };
        let name = file_name.to_js_string().to_string();
        // A sandboxed run's `/` is a directory of its own. A file laid over
        // the program's is only read, so the picture goes where the
        // program's own would.
        let Some(path) = ljos_platform::Platform::of(cx.engine).own_file_of(&name) else {
            return false;
        };
        let png = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("png"));
        if !png {
            return false;
        }
        let Ok(bytes) = straight(&picture).to_png() else {
            return false;
        };
        std::fs::write(&path, bytes).is_ok()
    }
}

/// The pixels of an `ItemGrabResult`, as many to a logical pixel as the
/// scene that drew them has. `result` is the result, or its `image` or
/// `url` as a script hands it on (a url or a string): Rust gets from a
/// script what C++ gets from Qt's `result.image`. The url names the
/// picture while the result lives; `None` once the scripts let it go,
/// for an empty result, and for any other value.
pub fn grabbed_image(engine: &Engine, result: &Value) -> Option<ImageHandle> {
    let obj = match result {
        Value::Object(obj) => *obj,
        Value::Url(url) | Value::String(url) => result_named(engine, url)?,
        _ => return None,
    };
    engine
        .with_mut(obj, |r: &mut ItemGrabResult| r.picture.clone())
        .ok()
        .flatten()
}

/// The live result whose picture `url` names. Results are few and short
/// lived, so they are searched rather than indexed a second time.
fn result_named(engine: &Engine, url: &str) -> Option<ObjectId> {
    if url.is_empty() {
        return None;
    }
    let grabs = engine.extension::<Grabs>();
    let urls = grabs.urls.borrow();
    urls.iter().find(|(_, u)| *u == url).map(|(obj, _)| *obj)
}

/// What Rust is called back with: the picture, or `None` when none came.
type HostDone = Box<dyn FnOnce(&Engine, Option<ImageHandle>)>;

/// Who a grab's picture goes to.
enum Done {
    /// A script's callback, with an `ItemGrabResult`.
    Script(Value),
    /// Rust's, with the picture itself: no result is made for scripts to
    /// own, as nothing in them holds it.
    Host(HostDone),
}

/// A grab asked for and not yet taken.
pub(crate) struct Grab {
    pub(crate) item: ObjectId,
    done: Done,
    /// The item's size when it was asked, rounded, in logical pixels.
    pub(crate) size: (f64, f64),
    /// The picture's size in logical pixels: `size` unless the caller gave
    /// another.
    pub(crate) target: (f64, f64),
}

#[derive(Default)]
struct Grabs {
    pending: RefCell<Vec<Grab>>,
    /// Numbers the results' URLs.
    made: Cell<u64>,
    /// The URL each live result registered its picture under.
    urls: RefCell<FxHashMap<ObjectId, String>>,
    listening: Cell<bool>,
}

/// `item.grabToImage(callback, targetSize)`: false, with Qt's warning,
/// for a grab the item cannot give; otherwise asks the item's scene for a
/// frame and returns true.
pub(crate) fn grab_to_image(
    engine: &Engine,
    item: ObjectId,
    callback: Value,
    target_size: Value,
) -> Result<bool, EngineError> {
    let refuse = |why: &str| {
        let at = engine.declared_at(item).unwrap_or_default();
        let ty = engine.warning_type_name(item, &native_name(engine, item));
        engine.log(
            LogLevel::Warning,
            CATEGORY,
            format!("{at}QML {ty}: grabToImage: {why}"),
        );
        Ok(false)
    };
    if !engine.is_callable(&callback) {
        return refuse("'callback' is not a function");
    }
    // Before the target is read: Qt refuses an item in no window whatever
    // size it is asked for.
    if let Err(why) = in_shown_window(engine, item) {
        return refuse(&why.to_string());
    }
    let target = match &target_size {
        Value::Undefined | Value::Null => None,
        Value::Size(s) => Some((s.width, s.height)),
        _ => {
            return Err(EngineError::Js(
                "TypeError: Passing incompatible arguments to C++ functions from JavaScript is not allowed."
                    .into(),
            ));
        }
    };
    match ask(engine, item, target, Done::Script(callback)) {
        Ok(()) => Ok(true),
        Err(why) => refuse(&why.to_string()),
    }
}

/// Why an item cannot give a grab, as Qt's warning says it. More reasons
/// may come as the grab learns what Qt refuses.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum GrabRefused {
    #[error("item is not attached to a window")]
    NotInWindow,
    #[error("item's window is not visible")]
    WindowHidden,
    #[error("item's width and/or height are less than 1: QSize({0}, {1})")]
    TooSmall(f64, f64),
}

/// Takes a picture of `item` for Rust, as `Item.grabToImage` takes one for
/// a script: the scene that shows the item draws it at its next frame,
/// and `done` is called after that frame, between turns, with its pixels,
/// as many to a logical pixel as the scene has. `done` gets `None` when
/// the item leaves every shown window first, is destroyed first, or
/// cannot be drawn: it is called once for every grab asked. A host that
/// checks or keeps what an item shows (a test, a thumbnail) needs no
/// script to ask.
pub fn grab(
    engine: &Engine,
    item: ObjectId,
    done: impl FnOnce(&Engine, Option<ImageHandle>) + 'static,
) -> Result<(), GrabRefused> {
    ask(engine, item, None, Done::Host(Box::new(done)))
}

/// Queues a grab of `item` at `target` (its own size when `None`) for
/// its scene's next frame, or says why the item cannot give one.
fn ask(
    engine: &Engine,
    item: ObjectId,
    target: Option<(f64, f64)>,
    done: Done,
) -> Result<(), GrabRefused> {
    in_shown_window(engine, item)?;
    let size = engine.untrack(|| {
        (
            engine
                .read(item, crate::Item::WIDTH.index)
                .to_number()
                .round(),
            engine
                .read(item, crate::Item::HEIGHT.index)
                .to_number()
                .round(),
        )
    });
    // A target of no size is no target: the item's own size is taken.
    let target = target
        .map(|(w, h)| (w.round(), h.round()))
        .filter(|(w, h)| *w > 0.0 && *h > 0.0)
        .unwrap_or(size);
    if !(target.0 >= 1.0 && target.1 >= 1.0) {
        return Err(GrabRefused::TooSmall(target.0, target.1));
    }
    let grabs = engine.extension::<Grabs>();
    if !grabs.listening.replace(true) {
        engine.on_destroyed(forget_results);
    }
    grabs.pending.borrow_mut().push(Grab {
        item,
        done,
        size,
        target,
    });
    crate::scene::grab_wanted(engine, item);
    Ok(())
}

/// Whether `item` is in a window that is shown, or why not.
fn in_shown_window(engine: &Engine, item: ObjectId) -> Result<(), GrabRefused> {
    // A window is there while a scene shows it: one a host dropped, its
    // root kept, is in no window, and no frame will draw what it held.
    let window = engine.untrack(|| crate::layer::window_item(engine, item));
    if !crate::scene::shows_window(engine, window) {
        return Err(GrabRefused::NotInWindow);
    }
    // The item's window is the nearest Window it is in, which need not be
    // the top of its tree: a Window declared inside an item hangs from
    // that item. One not shown has `visibility` Hidden (0). Only a Window
    // says so: any item may have a property of that name, a scene's plain
    // root item is no Window, and neither is a program's own component
    // that is called one.
    engine.untrack(|| {
        let mut at = Some(item);
        while let Some(obj) = at {
            if crate::item::is_window(engine, obj) {
                if engine.read_by_name(obj, "visibility").to_number() == 0.0 {
                    return Err(GrabRefused::WindowHidden);
                }
                break;
            }
            // A popup is in the window whose layer it is in.
            at = crate::layer::above(engine, obj);
        }
        Ok(())
    })
}

/// The type of `item` its warnings name when it was declared in no file:
/// its first native type.
pub(crate) fn native_name(engine: &Engine, item: ObjectId) -> String {
    let mut meta = engine.meta_of(item);
    while let Some(m) = meta {
        if m.declared.is_none() {
            return m.name.to_string();
        }
        meta = m.base.clone();
    }
    "Item".to_owned()
}

/// Hands a scene the grabs of the items `shows` says it shows. A grab of
/// an item that is gone is let go (see [`let_go`]). One whose item left
/// every shown window after it was asked can never be drawn: its
/// callback gets an empty result, as Qt's does.
pub(crate) fn take(engine: &Engine, shows: impl Fn(ObjectId) -> bool) -> Vec<Grab> {
    let grabs = engine.extension::<Grabs>();
    let mut pending = grabs.pending.borrow_mut();
    if pending.is_empty() {
        return Vec::new();
    }
    let mut taken = Vec::new();
    for grab in std::mem::take(&mut *pending) {
        if !engine.is_alive(grab.item) {
            let_go(engine, grab);
        } else if in_shown_window(engine, grab.item).is_err() {
            not_drawn(engine, grab);
        } else if shows(grab.item) {
            taken.push(grab);
        } else {
            pending.push(grab);
        }
    }
    taken
}

/// Whether a grab of an item `shows` says the scene shows waits for the
/// scene's next frame: one asked after this frame took its grabs. A grab
/// no scene shows wakes none.
pub(crate) fn waiting(engine: &Engine, shows: impl Fn(ObjectId) -> bool) -> bool {
    engine
        .extension::<Grabs>()
        .pending
        .borrow()
        .iter()
        .any(|g| shows(g.item))
}

/// A scene that showed the items `showed` holds is gone: each grab of one
/// that no scene shows now gets an empty result, as no frame of that
/// scene comes to settle it. Its callback is queued, not run: the scene
/// is going, and the host dropping it is in the middle of its own work.
/// A grab of an item that is gone is let go (see [`let_go`]).
pub(crate) fn settle_unshown(engine: &Engine, showed: impl Fn(ObjectId) -> bool) {
    let settled: Vec<Grab> = {
        let grabs = engine.extension::<Grabs>();
        let mut pending = grabs.pending.borrow_mut();
        if !pending.iter().any(|g| showed(g.item)) {
            return;
        }
        let (gone, kept) = std::mem::take(&mut *pending).into_iter().partition(|g| {
            showed(g.item) && (!engine.is_alive(g.item) || in_shown_window(engine, g.item).is_err())
        });
        *pending = kept;
        gone
    };
    for grab in settled {
        if engine.is_alive(grab.item) {
            not_drawn(engine, grab);
        } else {
            let_go(engine, grab);
        }
    }
}

/// The item of `grab` is gone. A script's grab is dropped: nothing in the
/// scripts holds its result, and the item it was asked of is gone with
/// its callback. Rust's still hears there is no picture, so a host that
/// waits on it is not left waiting.
fn let_go(engine: &Engine, grab: Grab) {
    if matches!(grab.done, Done::Host(_)) {
        not_drawn(engine, grab);
    }
}

/// A scene drew `grab` as `picture`: the result is made and the callback
/// called once the frame is over.
pub(crate) fn taken(engine: &Engine, grab: Grab, picture: ImageHandle) {
    engine.call_at(engine.now(), move |e| deliver(e, grab, Some(picture)));
}

/// `grab` has no picture: its callback gets an empty result once the
/// frame is over, as Qt calls back for an item that left its window.
pub(crate) fn not_drawn(engine: &Engine, grab: Grab) {
    engine.call_at(engine.now(), move |e| deliver(e, grab, None));
}

/// A grab of an item the scene shows could not be drawn: says so, as the
/// one who asked waits for a picture it is not given. The warning names
/// what asked: a script's `grabToImage` or Rust's [`grab`].
pub(crate) fn failed(engine: &Engine, grab: Grab) {
    let at = engine.declared_at(grab.item).unwrap_or_default();
    let ty = engine.warning_type_name(grab.item, &native_name(engine, grab.item));
    let asked = match grab.done {
        Done::Script(_) => "grabToImage",
        Done::Host(_) => "ljos::item::grab",
    };
    engine.log(
        LogLevel::Warning,
        CATEGORY,
        format!("{at}QML {ty}: {asked}: the item could not be drawn"),
    );
    not_drawn(engine, grab);
}

fn deliver(engine: &Engine, grab: Grab, picture: Option<ImageHandle>) {
    let callback = match grab.done {
        Done::Script(callback) => callback,
        Done::Host(done) => return done(engine, picture),
    };
    let grabs = engine.extension::<Grabs>();
    // An empty result names no picture.
    let mut url = String::new();
    if let Some(picture) = &picture {
        let n = grabs.made.get() + 1;
        grabs.made.set(n);
        url = format!("itemgrabber:#{n}");
        match straight(picture).to_png() {
            Ok(bytes) => ImageStore::of(engine).register_resource(url.clone(), bytes),
            Err(err) => {
                engine.log(
                    LogLevel::Warning,
                    CATEGORY,
                    format!("grabToImage: cannot encode the picture: {err}"),
                );
                return deliver(
                    engine,
                    Grab {
                        done: Done::Script(callback),
                        ..grab
                    },
                    None,
                );
            }
        }
    }
    let atom = Atom::new(&url);
    let native = ItemGrabResult {
        object: QtObject::default(),
        image: Value::Url(atom.clone()),
        url: Url(atom),
        picture,
    };
    let Ok(result) = engine.create_native_incomplete(native, None) else {
        if !url.is_empty() {
            ImageStore::of(engine).remove_resource(&url);
        }
        return;
    };
    // Before the result first crosses to a script: the scripts holding it
    // decide how long it lives, as they do in Qt.
    engine.give_to_script(result);
    if !url.is_empty() {
        grabs.urls.borrow_mut().insert(result, url);
    }
    if engine.complete(result).is_err() {
        return;
    }
    let _ = engine.emit_by_name(result, "ready", &[]);
    if engine.is_alive(result) {
        let _ = engine.call_js(&callback, &[Value::Object(result)]);
    }
}

/// A result that is gone takes its picture's URL with it.
fn forget_results(engine: &Engine, gone: &[ObjectId]) {
    let grabs = engine.extension::<Grabs>();
    let mut urls = grabs.urls.borrow_mut();
    if urls.is_empty() {
        return;
    }
    let store = ImageStore::of(engine);
    for obj in gone {
        if let Some(url) = urls.remove(obj) {
            store.remove_resource(&url);
        }
    }
}

/// The picture with straight alpha, as a file holds it.
fn straight(picture: &ImageHandle) -> RgbaImage {
    let mut data = picture.data().to_vec();
    for p in data.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    RgbaImage {
        width: picture.width(),
        height: picture.height(),
        data,
    }
}

pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [ItemGrabResult]));
}
