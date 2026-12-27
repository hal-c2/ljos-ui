//! The item that everything in a window is in.
//!
//! A window is an item here (`docs/ARCHITECTURE.md`), and what is declared
//! in it must still not be in the window itself: a file or a script gives
//! members to `Window.contentItem`, reads its children's `parent`, moves
//! focus to it, and none of that is the window's (#1940). So a window of a
//! type [`register_window_root`] was given has one item of its own, its
//! only visual child, and what is put in the window goes there. What asks
//! for the window's own `data`, `children` or `resources` finds that
//! item's.
//!
//! The item is as large as the window. What a script gives it (a size, a
//! place, an opacity) is its own until the window is resized, which sizes
//! it again.

use std::cell::{Cell, RefCell};

use ljos_engine::{
    Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, Value, WriteKind,
};

use crate::item::{Item, is_item};

/// The item a window's items are in.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "WindowContentItem", extends = Item)]
pub struct WindowContentItem {
    #[ljos(base)]
    pub item: Item,
    #[ljos(skip)]
    window: Cell<Option<ObjectId>>,
}

/// What the crate the window types live in says of them.
#[derive(Debug, Clone, Copy)]
pub struct WindowRootHooks {
    /// The window (first) got the item its items are in (second). Called
    /// again, with the same two, after it or a step before it failed.
    pub made: fn(&Engine, ObjectId, ObjectId) -> Result<(), EngineError>,
    /// The item that what is declared in the window acts on, as a gesture
    /// does: the one with the window's items, or one inside it.
    pub content: fn(&Engine, ObjectId) -> Result<ObjectId, EngineError>,
}

#[derive(Default)]
struct WindowRoots {
    types: RefCell<Vec<(MetaRef, WindowRootHooks)>>,
    /// Each window and its item. There are few windows, and this is asked
    /// for whatever goes in one.
    made: RefCell<Vec<(ObjectId, ObjectId)>>,
    /// The windows whose item is there and not set up: that failed, and
    /// whoever asks for the item next does it again.
    unfinished: RefCell<Vec<ObjectId>>,
}

/// Has `win` among the unfinished ones unless its setup gets to its end:
/// an error and a panic leave it alike.
struct SettingUp<'a> {
    roots: &'a WindowRoots,
    win: ObjectId,
    done: bool,
}

impl Drop for SettingUp<'_> {
    fn drop(&mut self) {
        if !self.done {
            self.roots.unfinished.borrow_mut().push(self.win);
        }
    }
}

/// Has the windows of type `meta`, and of the types built on it, keep what
/// is put in them in an item of their own. For a type
/// [`register_window_type`](crate::register_window_type) was given, too.
pub fn register_window_root(engine: &Engine, meta: MetaRef, hooks: WindowRootHooks) {
    let roots = engine.extension::<WindowRoots>();
    let first = roots.types.borrow().is_empty();
    roots.types.borrow_mut().push((meta, hooks));
    if first {
        engine.on_destroyed(|e, gone| {
            let roots = e.extension::<WindowRoots>();
            let mut made = roots.made.borrow_mut();
            made.retain(|(win, root)| !gone.contains(win) && !gone.contains(root));
            let mut unfinished = roots.unfinished.borrow_mut();
            unfinished.retain(|win| made.iter().any(|(w, _)| w == win));
        });
    }
}

fn hooks(engine: &Engine, obj: ObjectId) -> Option<WindowRootHooks> {
    let roots = engine.extension::<WindowRoots>();
    let types = roots.types.borrow();
    if types.is_empty() {
        return None;
    }
    let meta = engine.meta_of(obj)?;
    (types.iter().find(|(m, _)| meta.inherits(m))).map(|(_, hooks)| *hooks)
}

/// Whether what is put in `obj` goes in an item of its own.
pub(crate) fn has_root(engine: &Engine, obj: ObjectId) -> bool {
    hooks(engine, obj).is_some()
}

/// The item the window `win` keeps its items in, if it has one by now.
pub fn window_root(engine: &Engine, win: ObjectId) -> Option<ObjectId> {
    let roots = engine.extension::<WindowRoots>();
    let made = roots.made.borrow();
    made.iter().find(|(w, _)| *w == win).map(|(_, root)| *root)
}

/// The window whose items are in `obj`, when it is such an item.
pub fn window_of_root(engine: &Engine, obj: ObjectId) -> Option<ObjectId> {
    // Asked of each item that gets a parent, and nearly none is one.
    if !engine.is::<WindowContentItem>(obj) {
        return None;
    }
    let window = engine.with(obj, |r: &WindowContentItem| r.window.get());
    window.ok().flatten()
}

/// `obj`, or the item inside it that has its items when it is a window that
/// keeps them in one: made now if it is not there yet.
pub(crate) fn place_in(engine: &Engine, obj: ObjectId) -> Result<ObjectId, EngineError> {
    match hooks(engine, obj) {
        Some(_) => ensure_window_root(engine, obj),
        None => Ok(obj),
    }
}

/// `obj`, or the window it has the items of.
pub(crate) fn owner_for(engine: &Engine, obj: ObjectId) -> ObjectId {
    window_of_root(engine, obj).unwrap_or(obj)
}

/// `obj`, or the item inside it that what is declared in it acts on when it
/// is a window.
pub(crate) fn content_of(engine: &Engine, obj: ObjectId) -> ObjectId {
    let Some(hooks) = hooks(engine, obj) else {
        return obj;
    };
    // A window that cannot have one says so where its items are put in it.
    (hooks.content)(engine, obj).unwrap_or(obj)
}

/// What is complete once all that is declared next to `item` is: the
/// window when `item` is one it made for its content, or else `item`. Any
/// other item of a window completes by itself, before or after the window.
pub(crate) fn declared_with(engine: &Engine, item: ObjectId) -> ObjectId {
    if let Some(win) = window_of_root(engine, item) {
        return win;
    }
    engine
        .owner(item)
        .filter(|o| has_root(engine, *o) && content_of(engine, *o) == item)
        .unwrap_or(item)
}

/// The item the window `win` keeps its items in, made if there is none yet.
/// When its setup fails, what is in it by then stays there, and the next
/// call sets it up again.
pub fn ensure_window_root(engine: &Engine, win: ObjectId) -> Result<ObjectId, EngineError> {
    let roots = engine.extension::<WindowRoots>();
    if let Some(root) = window_root(engine, win) {
        let failed = {
            let mut unfinished = roots.unfinished.borrow_mut();
            let at = unfinished.iter().position(|w| *w == win);
            at.map(|at| unfinished.swap_remove(at)).is_some()
        };
        if failed {
            set_up(engine, &roots, win, root)?;
        }
        return Ok(root);
    }
    let item = WindowContentItem {
        window: Cell::new(Some(win)),
        ..WindowContentItem::default()
    };
    let root = engine.create_native_incomplete(item, Some(win))?;
    // Before anything hears of it: whoever puts something in the window on
    // the way finds this one.
    roots.made.borrow_mut().push((win, root));
    set_up(engine, &roots, win, root)?;
    Ok(root)
}

/// Puts `root` in its window and makes the window's lists its own. Each
/// step may be done again, after one behind it failed.
fn set_up(
    engine: &Engine,
    roots: &WindowRoots,
    win: ObjectId,
    root: ObjectId,
) -> Result<(), EngineError> {
    let mut setting_up = SettingUp {
        roots,
        win,
        done: false,
    };
    engine.batch(|| {
        engine.set_visual_parent(root, Some(win))?;
        engine.complete(root)?;
        for size in SIZES {
            follow_window(engine, win, root, size)?;
        }
        // The window's lists are the item's. Only `children` says when it
        // changes, so only that is bound; the others are read anew.
        engine.bind_on_read(win, Item::CHILDREN.index, |e, win, list| {
            e.bind_list_whole(win, list, move |e| of_root(e, win, list))
        })?;
        for list in [Item::DATA.index, Item::RESOURCES.index] {
            engine.make_on_read_by(win, list, read_from_root)?;
        }
        crate::item::follow_children(engine, win)?;
        match hooks(engine, win) {
            Some(hooks) => (hooks.made)(engine, win, root),
            None => Ok(()),
        }
    })?;
    setting_up.done = true;
    Ok(())
}

/// What `list` of the window `win` holds: what its item has there.
fn of_root(engine: &Engine, win: ObjectId, list: PropIndex) -> Value {
    window_root(engine, win).map_or_else(|| Value::list(Vec::new()), |root| engine.read(root, list))
}

/// [`of_root`] on every read, as this gives itself again.
fn read_from_root(engine: &Engine, win: ObjectId, list: PropIndex) -> Value {
    // It fails only for a window that is gone, which nothing reads.
    let _ = engine.make_on_read_by(win, list, read_from_root);
    of_root(engine, win, list)
}

const SIZES: [PropIndex; 2] = [Item::WIDTH.index, Item::HEIGHT.index];

/// What a window does as it completes: its item takes its size, and takes
/// it again each time the window is resized, whatever size it was given.
pub fn complete_window_root(engine: &Engine, win: ObjectId) -> Result<ObjectId, EngineError> {
    let root = ensure_window_root(engine, win)?;
    size_as_window(engine, win, root)?;
    for size in SIZES {
        engine.watch(win, size, move |e, _| {
            if e.is_alive(root)
                && let Err(err) = size_as_window(e, win, root)
            {
                e.log(
                    ljos_engine::LogLevel::Warning,
                    "qml",
                    format!("contentItem: {err}"),
                );
            }
        })?;
    }
    Ok(root)
}

/// Gives `root` both sizes of its window. A size it was given is gone, and
/// a binding on one stays: it says another size when what it reads changes,
/// as on Qt.
fn size_as_window(engine: &Engine, win: ObjectId, root: ObjectId) -> Result<(), EngineError> {
    for size in SIZES {
        if engine.is_following(root, size) {
            continue;
        }
        if engine.is_bound(root, size) {
            let now = engine.untrack(|| engine.read(win, size));
            engine.write_internal(root, size, now, WriteKind::Host)?;
        } else {
            follow_window(engine, win, root, size)?;
        }
    }
    Ok(())
}

fn follow_window(
    engine: &Engine,
    win: ObjectId,
    root: ObjectId,
    size: PropIndex,
) -> Result<(), EngineError> {
    engine.bind_following(root, size, move |e| e.read(win, size))
}

/// Whether `child` may have `parent` for its parent as far as this module
/// is concerned: the item of a window is in that window for good.
pub(crate) fn may_move(
    engine: &Engine,
    child: ObjectId,
    parent: Option<ObjectId>,
) -> Result<(), EngineError> {
    match window_of_root(engine, child) {
        Some(win) if parent != Some(win) => Err(EngineError::Invoke(
            "the contentItem of a window stays in the window".into(),
        )),
        _ => Ok(()),
    }
}

pub(crate) fn register(engine: &Engine) {
    // As in Qt: one of its items has focus in it, and it has the window's.
    crate::focus::register_focus_scope(engine, MetaRef::Static(WindowContentItem::static_meta()));
}

/// The item that has focus in `win` when nothing in it does.
pub(crate) fn focus_target(engine: &Engine, item: ObjectId) -> ObjectId {
    window_root(engine, item)
        .filter(|root| is_item(engine, *root))
        .unwrap_or(item)
}
