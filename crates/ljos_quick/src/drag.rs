//! The `Drag` attached type: an item that is dragged over `DropArea`s
//! (`crate::drop_area`) inside the window.
//!
//! What the areas and the item hear, and in which order, was read on qml6
//! (`features/input/drag-drop.feature`):
//!
//! - Turning `active` on tells the area under the hot spot at once
//!   (`entered`, `containsDrag`, then `Drag.target`, then `active`).
//! - `active` reads as it is now in all of these, though it says that it
//!   changed last: true for an area that is entered as a drag starts,
//!   false for one that is dropped on or left as it ends.
//! - Moving the item is told later and only once for many moves, as in
//!   Qt: a 0 ms timer carries it. `drop()` tells the last move first.
//! - `drop()` gives the area `dropped` and no `exited`; turning `active`
//!   off or `cancel()` gives it `exited`.
//! - `start()`, `drop()` and `cancel()` leave a binding on `active` in
//!   place, to start the next drag; a script's `active = …` ends it.
//!
//! `Drag.Automatic` and `startDrag()` hand the drag to the host's window
//! system when it carries drags out of the application
//! (`ljos_platform::DragOutService`): it offers what `mimeData` has, and
//! `dragFinished` says the action the application it was let go over
//! took, when the host tells it. In between the window system has the
//! pointer, so the item's moves are not followed; the drag reaches the
//! window's own areas only when the window system brings it back over the
//! window (`drop_area::platform_drag`). Qt waits in a loop of its own
//! until the drag ends; here `startDrag()` returns at once and the
//! application goes on. A binding that turns `active` off (the press that
//! started it was taken by the window system) does not end such a drag;
//! `cancel()`, `drop()` and a script's `active = false` give it up.
//!
//! A host that does not carry drags out keeps them in the window: they
//! say `dragStarted` and `dragFinished` all the same.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use ljos_engine::{
    Cx, Engine, Interception, LjosObject, LjosType, LogLevel, MetaRef, ObjectId, Point, QtObject,
    Reset, Size, Strings, Timer, Url, Value, WriteKind, ljos_impl,
};
use ljos_render::kurbo;

use crate::drop_area::{self, DragData, Offer, Tracker};
use crate::handlers::EnumTable;
use crate::item::{Item, scene_transform};
use crate::scene::SCENE_CATEGORY;

/// `Drag.DragType`.
pub mod drag_type {
    /// The item's `active` does nothing by itself.
    pub const NONE: i32 = 0;
    /// `active` starts a drag the platform carries (here: one inside the
    /// window that says `dragStarted` and `dragFinished`).
    pub const AUTOMATIC: i32 = 1;
    /// `active` starts a drag inside the window.
    pub const INTERNAL: i32 = 2;
}

fn drag_enums() -> EnumTable {
    vec![
        (
            "DragType",
            vec![
                ("None", i64::from(drag_type::NONE)),
                ("Automatic", i64::from(drag_type::AUTOMATIC)),
                ("Internal", i64::from(drag_type::INTERNAL)),
            ],
        ),
        // `XandYAxis` is the spelling Qt kept from before.
        (
            "Axis",
            vec![
                ("XAxis", 1),
                ("YAxis", 2),
                ("XAndYAxis", 3),
                ("XandYAxis", 3),
            ],
        ),
    ]
}

/// `Drag` (QtQuick): attached to an item, and the `drag` group of a
/// `MouseArea`, which moves its `target` as the pointer drags the area
/// (`crate::mouse_drag`).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Drag",
    attached = DragAttached,
    uncreatable,
    enums = drag_enums
)]
pub struct Drag {
    /// The item the area moves; none moves nothing and leaves a moving
    /// press a click.
    #[ljos(notify, reset, object = "Item")]
    pub target: Option<ObjectId>,
    /// A `Drag.Axis`: which coordinates of the target follow.
    #[ljos(notify, enumeration = "Axis")]
    pub axis: i32,
    #[ljos(notify)]
    pub minimum_x: f64,
    #[ljos(notify)]
    pub maximum_x: f64,
    #[ljos(notify)]
    pub minimum_y: f64,
    #[ljos(notify)]
    pub maximum_y: f64,
    /// The target follows the pointer.
    #[ljos(notify, readonly)]
    pub active: bool,
    /// The area drags from a press that an area or control inside it took.
    #[ljos(notify)]
    pub filter_children: bool,
    /// The target starts from where it is when the drag starts, instead of
    /// jumping by the distance the pointer went to start it.
    #[ljos(notify)]
    pub smoothed: bool,
    /// How far the pointer goes before a press is a drag; the system's
    /// `startDragDistance` unless set.
    #[ljos(notify, reset)]
    pub threshold: f64,
}

impl Default for Drag {
    fn default() -> Self {
        // Qt's limits are the largest single-precision float, as qml6 reads
        // them.
        let far = f64::from(f32::MAX);
        Self {
            target: None,
            axis: 3,
            minimum_x: -far,
            maximum_x: far,
            minimum_y: -far,
            maximum_y: far,
            active: false,
            filter_children: false,
            smoothed: true,
            threshold: crate::scene::DRAG_THRESHOLD,
        }
    }
}

/// What `Drag.` attaches to an item.
#[derive(Debug, LjosObject)]
#[ljos(name = "DragAttached", enums = drag_enums)]
pub struct DragAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// The item is being dragged.
    #[ljos(notify)]
    pub active: bool,
    /// What an area is told is dragged; the item itself unless set.
    #[ljos(notify, reset = Reset::Follow(attachee))]
    pub source: Option<ObjectId>,
    /// The area that took the drag.
    #[ljos(notify, readonly)]
    pub target: Option<ObjectId>,
    /// The point of the item that is over an area, in the item.
    #[ljos(notify)]
    pub hot_spot: Point,
    #[ljos(notify)]
    pub image_source: Url,
    /// The size the picture is read at; -1 by -1 for its own.
    #[ljos(notify, write = crate::painted_item::whole_size)]
    pub image_source_size: Size,
    /// An area with keys takes the drag only when one of them is here.
    #[ljos(notify)]
    pub keys: Strings,
    /// What the drag carries, by MIME type.
    #[ljos(notify)]
    pub mime_data: Value,
    #[ljos(notify, flags = "Qt.DropActions")]
    pub supported_actions: i32,
    #[ljos(notify, enumeration = "Qt.DropAction")]
    pub proposed_action: i32,
    #[ljos(notify, enumeration = "DragType")]
    pub drag_type: i32,
    #[ljos(skip)]
    state: Rc<DragState>,
}

impl Default for DragAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            active: false,
            source: None,
            target: None,
            hot_spot: Point::default(),
            image_source: Url::default(),
            image_source_size: Size {
                width: -1.0,
                height: -1.0,
            },
            keys: Strings::default(),
            mime_data: Value::Map(Arc::new(Vec::new())),
            supported_actions: drop_area::COPY_ACTION
                | drop_area::MOVE_ACTION
                | drop_area::LINK_ACTION,
            proposed_action: drop_area::MOVE_ACTION,
            drag_type: drag_type::INTERNAL,
            state: Rc::default(),
        }
    }
}

/// A drag in progress, per attached object.
#[derive(Debug, Default)]
struct DragState {
    tracker: Tracker,
    active: Cell<bool>,
    /// What `Drag.active` last said it is, while it reads otherwise.
    told: Cell<Option<bool>>,
    /// The item moved since the areas were last told.
    pending: Cell<bool>,
    /// Carries moves to the next turn of the event loop.
    timer: Cell<Option<ObjectId>>,
    /// The item's position is watched (from the first drag on).
    watching: Cell<bool>,
    /// Started as a platform drag: ends with `dragFinished`.
    automatic: Cell<bool>,
    /// The drag the window system carries out of the window, by the
    /// number it was started as; 0 for none.
    out: Cell<u64>,
}

/// The drag out of the window under way, if any: one pointer, one drag.
#[derive(Default)]
struct Outgoing {
    att: Cell<Option<ObjectId>>,
    started: Cell<u64>,
}

#[ljos_impl]
impl DragAttached {
    #[ljos(signal, name = "dragStarted")]
    fn drag_started();
    #[ljos(signal, name = "dragFinished")]
    fn drag_finished(drop_action: i32);

    /// Starts a drag inside the window, with `supportedActions` when
    /// given.
    #[ljos(invokable)]
    fn start(cx: &Cx, supported_actions: Value) {
        set_supported(cx.engine, cx.this, &supported_actions);
        begin(cx.engine, cx.this, false, WriteKind::Host);
    }

    /// Starts a drag that says `dragStarted` and, when it ends,
    /// `dragFinished`.
    #[ljos(invokable, name = "startDrag")]
    fn start_drag(cx: &Cx, supported_actions: Value) {
        set_supported(cx.engine, cx.this, &supported_actions);
        begin(cx.engine, cx.this, true, WriteKind::Host);
    }

    /// Ends the drag without a drop.
    #[ljos(invokable)]
    fn cancel(cx: &Cx) {
        end(cx.engine, cx.this, false, WriteKind::Host);
    }

    /// Drops on the area the drag is over. What that area did:
    /// `Qt.IgnoreAction` when it did not take the drop.
    #[ljos(invokable)]
    fn drop(cx: &Cx) -> i32 {
        end(cx.engine, cx.this, true, WriteKind::Host)
    }
}

fn attacher() -> MetaRef {
    MetaRef::Static(Drag::static_meta())
}

/// The item an attached object belongs to: its owner.
fn attachee(engine: &Engine, att: ObjectId, _p: ljos_engine::PropIndex) -> Value {
    engine.owner(att).map_or(Value::Null, Value::Object)
}

fn state(engine: &Engine, att: ObjectId) -> Option<Rc<DragState>> {
    engine.with(att, |a: &DragAttached| a.state.clone()).ok()
}

fn set_supported(engine: &Engine, att: ObjectId, v: &Value) {
    if matches!(v, Value::Undefined | Value::Null) {
        return;
    }
    let _ = engine.write_internal(
        att,
        DragAttached::SUPPORTED_ACTIONS.index,
        Value::Int(v.to_number() as i32),
        WriteKind::Imperative,
    );
}

fn read(engine: &Engine, att: ObjectId, p: ljos_engine::PropIndex) -> Value {
    engine.untrack(|| engine.read(att, p))
}

/// Where the drag is, from the item's position and hot spot, and what it
/// offers.
fn offer(engine: &Engine, att: ObjectId) -> Option<Offer> {
    let item = engine.owner(att).filter(|o| engine.is_alive(*o))?;
    let hot = match read(engine, att, DragAttached::HOT_SPOT.index) {
        Value::Point(p) => kurbo::Point::new(p.x, p.y),
        _ => kurbo::Point::ZERO,
    };
    let pos = engine.untrack(|| scene_transform(engine, item)) * hot;
    let keys = match read(engine, att, DragAttached::KEYS.index) {
        Value::List(l) => l
            .iter()
            .map(|v| v.to_js_string().as_str().to_string())
            .collect(),
        Value::Undefined | Value::Null => Vec::new(),
        other => vec![other.to_js_string().as_str().to_string()],
    };
    let mime = read(engine, att, DragAttached::MIME_DATA.index);
    Some(Offer {
        pos,
        // An item is dragged inside its own window.
        window: Some(engine.untrack(|| crate::focus::tree::top_of(engine, item))),
        source: read(engine, att, DragAttached::SOURCE.index).as_object(),
        keys,
        supported: read(engine, att, DragAttached::SUPPORTED_ACTIONS.index).to_number() as i32,
        proposed: read(engine, att, DragAttached::PROPOSED_ACTION.index).to_number() as i32,
        data: Rc::new(data_of(engine, &mime)),
    })
}

/// `Drag.mimeData` as what a drop can read.
fn data_of(engine: &Engine, mime: &Value) -> DragData {
    let mut data = DragData::default();
    if matches!(mime, Value::Undefined | Value::Null) {
        return data;
    }
    for (format, v) in engine.js_object_entries(mime) {
        let text = |v: &Value| v.to_js_string().as_str().to_string();
        match format.as_str() {
            "text/plain" => data.text = Some(text(&v)),
            "text/html" => data.html = Some(text(&v)),
            "text/uri-list" => {
                data.urls = match &v {
                    Value::List(l) => l.iter().map(text).collect(),
                    other => ljos_platform::uri_list(&text(other)),
                }
            }
            _ => data.other.push((format, text(&v))),
        }
    }
    data
}

fn show_target(engine: &Engine, att: ObjectId, st: &DragState) {
    let v = st.tracker.target().map_or(Value::Null, Value::Object);
    if !read(engine, att, DragAttached::TARGET.index).change_equals(&v) {
        let _ = engine.write_internal(att, DragAttached::TARGET.index, v, WriteKind::Imperative);
    }
}

/// `Drag.active` reads `on` from here. What reads it hears of that from
/// [`show_active`], once the areas were told.
fn turn(engine: &Engine, att: ObjectId, st: &DragState, on: bool) {
    let p = DragAttached::ACTIVE.index;
    if engine.peek(att, p).to_boolean() == on {
        return;
    }
    let quiet = engine.property_node(att, p).is_ok_and(|n| {
        let g = engine.graph();
        g.show_quietly(n, Value::Bool(on)).unwrap_or(false)
    });
    if quiet {
        let _ = engine.with_mut(att, |a: &mut DragAttached| a.active = on);
        if st.told.get().is_none() {
            st.told.set(Some(!on));
        }
    }
}

fn show_active(engine: &Engine, att: ObjectId, st: &DragState, on: bool, how: WriteKind) {
    let p = DragAttached::ACTIVE.index;
    let reads = engine.peek(att, p).to_boolean();
    let told = st.told.take();
    if reads == on && told.unwrap_or(reads) == on {
        return;
    }
    // Also where it reads so already: a script's write ends its binding.
    let _ = engine.write_internal(att, p, Value::Bool(on), how);
    if reads == on {
        let _ = engine.notify(att, p);
    }
}

/// The areas hear where the item is now.
fn flush(engine: &Engine, att: ObjectId, st: &DragState) {
    st.pending.set(false);
    // The window system has the pointer: where the item is says nothing.
    if !st.active.get() || st.out.get() != 0 {
        return;
    }
    if let Some(o) = offer(engine, att) {
        drop_area::track(engine, &st.tracker, &o);
    }
    show_target(engine, att, st);
}

fn begin(engine: &Engine, att: ObjectId, automatic: bool, how: WriteKind) {
    let Some(st) = state(engine, att) else { return };
    if st.active.get() {
        return;
    }
    if automatic && hand_out(engine, att, &st) {
        show_active(engine, att, &st, true, how);
        let _ = engine.emit_by_name(att, "dragStarted", &[]);
        return;
    }
    st.active.set(true);
    st.automatic.set(automatic);
    turn(engine, att, &st, true);
    watch_moves(engine, att, &st);
    flush(engine, att, &st);
    if st.active.get() {
        show_active(engine, att, &st, true, how);
        if automatic {
            let _ = engine.emit_by_name(att, "dragStarted", &[]);
        }
    }
}

/// Hands the drag to the window system, when the host's carries drags out
/// of the application and takes this one.
fn hand_out(engine: &Engine, att: ObjectId, st: &DragState) -> bool {
    let Some(service) = ljos_platform::Platform::of(engine).drag_out() else {
        return false;
    };
    let Some(item) = engine.owner(att).filter(|o| engine.is_alive(*o)) else {
        return false;
    };
    let number = |p: ljos_engine::PropIndex| read(engine, att, p).to_number() as i32;
    let drag = ljos_platform::OutgoingDrag {
        data: data_of(engine, &read(engine, att, DragAttached::MIME_DATA.index)),
        actions: ljos_platform::DragActions {
            allowed: ljos_platform::DropActions::from_qt(number(
                DragAttached::SUPPORTED_ACTIONS.index,
            )),
            proposed: ljos_platform::DropAction::from_qt(number(
                DragAttached::PROPOSED_ACTION.index,
            ))
            .unwrap_or(ljos_platform::DropAction::Move),
        },
        window: Some(engine.untrack(|| crate::focus::tree::top_of(engine, item))),
    };
    let out = engine.extension::<Outgoing>();
    let started = out.started.get() + 1;
    let done = Box::new(
        move |e: &Engine, action: Option<ljos_platform::DropAction>| {
            handed_back(e, att, started, action);
        },
    );
    if !service.start(engine, drag, done) {
        return false;
    }
    out.started.set(started);
    // A drag out the host gave up for this one is over.
    if let Some(old) = out.att.get().filter(|a| *a != att) {
        let number = state(engine, old).map_or(0, |s| s.out.get());
        handed_back(engine, old, number, None);
    }
    out.att.set(Some(att));
    st.active.set(true);
    st.automatic.set(true);
    st.out.set(started);
    true
}

/// The window system ended the drag it carried out of the window that
/// was started as `started`, with `action` taken.
fn handed_back(
    engine: &Engine,
    att: ObjectId,
    started: u64,
    action: Option<ljos_platform::DropAction>,
) {
    let Some(st) = state(engine, att).filter(|st| started != 0 && st.out.get() == started) else {
        return; // Given up or ended already.
    };
    st.out.set(0);
    let out = engine.extension::<Outgoing>();
    if out.att.get() == Some(att) {
        out.att.set(None);
    }
    let took = st.tracker.target();
    turn(engine, att, &st, false);
    drop_area::leave(engine, &st.tracker);
    st.active.set(false);
    st.pending.set(false);
    // An area of the window that took the drop stays the target, as an
    // item's drop leaves it.
    if action.is_none() || took.is_none() {
        show_target(engine, att, &st);
    }
    // The window system ended it, not a script: a binding on `active`
    // stays, to start the next drag.
    show_active(engine, att, &st, false, WriteKind::Host);
    if st.automatic.replace(false) {
        let action = action.map_or(drop_area::IGNORE_ACTION, ljos_platform::DropAction::qt);
        let _ = engine.emit_by_name(att, "dragFinished", &[Value::Int(action)]);
    }
}

/// Runs `f` with the drag the window system carries out of the window, as
/// the window's areas are told of it when it comes back over the window:
/// its tracker and what it offers. `None` when there is none.
pub(crate) fn own_drag<R>(engine: &Engine, f: impl FnOnce(&Tracker, &Offer) -> R) -> Option<R> {
    let att = engine.extension::<Outgoing>().att.get()?;
    let st = state(engine, att).filter(|st| st.out.get() != 0)?;
    let offer = offer(engine, att)?;
    let r = f(&st.tracker, &offer);
    show_target(engine, att, &st);
    Some(r)
}

/// Ends the drag: a drop when `dropping`. What the area did with a drop.
fn end(engine: &Engine, att: ObjectId, dropping: bool, how: WriteKind) -> i32 {
    let Some(st) = state(engine, att) else {
        return drop_area::IGNORE_ACTION;
    };
    if !st.active.get() {
        return drop_area::IGNORE_ACTION;
    }
    if st.out.get() != 0 {
        if let Some(service) = ljos_platform::Platform::of(engine).drag_out() {
            service.cancel(engine);
        }
        handed_back(engine, att, st.out.get(), None);
        return drop_area::IGNORE_ACTION;
    }
    let mut took = None;
    let action = if dropping {
        // Qt tells the last move before the drop.
        if st.pending.get() {
            flush(engine, att, &st);
        }
        took = st.tracker.target();
        turn(engine, att, &st, false);
        match offer(engine, att) {
            Some(o) => drop_area::drop(engine, &st.tracker, &o),
            None => {
                drop_area::leave(engine, &st.tracker);
                drop_area::IGNORE_ACTION
            }
        }
    } else {
        turn(engine, att, &st, false);
        drop_area::leave(engine, &st.tracker);
        drop_area::IGNORE_ACTION
    };
    st.active.set(false);
    st.pending.set(false);
    // An area that took the drop stays the target, as in Qt.
    if action == drop_area::IGNORE_ACTION || took.is_none() {
        show_target(engine, att, &st);
    }
    show_active(engine, att, &st, false, how);
    if st.automatic.replace(false) {
        let _ = engine.emit_by_name(att, "dragFinished", &[Value::Int(action)]);
    }
    action
}

/// Moves of the item are told on the next turn, all at once.
fn watch_moves(engine: &Engine, att: ObjectId, st: &Rc<DragState>) {
    if st.watching.replace(true) {
        return;
    }
    let Some(item) = engine.owner(att) else {
        return;
    };
    let moved = move |e: &Engine, _: &Value| {
        if let Some(st) = state(e, att)
            && st.active.get()
            && !st.pending.replace(true)
        {
            schedule(e, att, &st);
        }
    };
    for p in [Item::X.index, Item::Y.index] {
        let _ = engine.watch(item, p, moved);
    }
    let _ = engine.watch(att, DragAttached::HOT_SPOT.index, moved);
}

fn schedule(engine: &Engine, att: ObjectId, st: &DragState) {
    let timer = match st.timer.get().filter(|t| engine.is_alive(*t)) {
        Some(t) => t,
        None => {
            let made = engine
                .create_native_incomplete(Timer::default(), Some(att))
                .and_then(|t| {
                    engine.complete(t)?;
                    engine.set(t, Timer::INTERVAL, 0)?;
                    engine.connect_by_name(t, "triggered", move |e, _| {
                        if let Some(st) = state(e, att)
                            && st.pending.get()
                        {
                            flush(e, att, &st);
                        }
                    })?;
                    Ok(t)
                });
            match made {
                Ok(t) => {
                    st.timer.set(Some(t));
                    t
                }
                Err(err) => {
                    engine.log(
                        LogLevel::Warning,
                        SCENE_CATEGORY,
                        format!("Drag: timer: {err}"),
                    );
                    return;
                }
            }
        }
    };
    let _ = engine.invoke_by_name(timer, "start", &[]);
}

/// From the first `Drag.` on an item on, its `active` starts and ends
/// drags, whether a script or a binding sets it.
pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [Drag]));
    engine.on_attached_created_of::<DragAttached>(|e, owner, att| {
        let _ = e.write_internal(
            att,
            DragAttached::SOURCE.index,
            Value::Object(owner),
            WriteKind::Initial,
        );
        e.set_interceptor(
            att,
            DragAttached::ACTIVE.index,
            Some(Rc::new(move |e, v, how| {
                let on = v.to_boolean();
                match how {
                    Interception::Write => {
                        toggle(e, att, on, WriteKind::Imperative);
                    }
                    // The property shows the drag once the areas were told,
                    // and keeps its binding.
                    Interception::Binding => {
                        e.after_binding(move |e| toggle(e, att, on, WriteKind::Host));
                    }
                }
                true
            })),
        );
        // A binding runs when it is read, and nothing else reads `active`:
        // watched, a binding on `pressed` starts and ends the drag.
        let _ = e.watch(att, DragAttached::ACTIVE.index, |_, _| {});
        true
    });
}

fn toggle(engine: &Engine, att: ObjectId, on: bool, how: WriteKind) {
    let Some(st) = state(engine, att) else { return };
    let kind = read(engine, att, DragAttached::DRAG_TYPE.index).to_number() as i32;
    if on {
        if kind == drag_type::NONE {
            // Qt keeps the value and does nothing with it.
            show_active(engine, att, &st, true, how);
            return;
        }
        begin(engine, att, kind == drag_type::AUTOMATIC, how);
    } else if st.active.get() {
        // The window system took the press that a binding follows; the
        // drag it carries goes on.
        if st.out.get() != 0 && how == WriteKind::Host {
            return;
        }
        end(engine, att, false, how);
    } else {
        show_active(engine, att, &st, false, how);
    }
}

/// The item's `Drag` attached object, if it has one.
pub fn drag_attached(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    engine.existing_attached_object(item, &attacher())
}
