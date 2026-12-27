//! The controls that hold other items: `Pane`, `Frame`, `GroupBox`,
//! `ToolBar` and `Page` (QtQuick.Templates).
//!
//! What is declared inside one goes into its `contentItem`, not into the
//! control itself, and the control is as big as that content wants.
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-pane.html and the
//! pages of the other four; pinned by `features/controls/pane.feature`
//! and its neighbours.

use ljos_engine::{
    Atom, Cx, Engine, EngineError, LjosList, LjosObject, ObjectFlags, ObjectId, PropIndex, Value,
    WriteKind, ljos_impl,
};
use ljos_quick::{
    Item, Repeater, defer_states, is_item, list_put_before, set_parent_item,
    set_parent_item_before, start_states,
};

use crate::control::Control;
use crate::dialog::DialogButtonBox;
use crate::parts::{PartKind, manage_part};
use crate::popup::{POPUP, Popup};
use crate::split_view::SplitView;
use crate::util::{bind_default, check, flag, is_a, num, object};
use crate::window::Window;

/// Where a type that holds content keeps it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Host {
    pub content_item: PropIndex,
    pub content_data: PropIndex,
    pub content_children: PropIndex,
    /// Whether `contentData` and `contentChildren` are what the content
    /// item holds now (`data` and `children`), as in Qt's popups and
    /// panes, rather than what was declared in the host: see
    /// [`mirror_content`].
    pub follows: bool,
    /// Whether what is no item and is put in `contentData` is the host's
    /// own from then on, as what is put in an item's `data` is. On Qt it is
    /// everywhere but in a `Container`, which only lists it.
    pub owns: bool,
}

/// The append hook of a host's `contentData`, its default property, and of
/// its `contentChildren`: an item goes into the content item, anything else
/// is only kept.
pub(crate) fn host_append(cx: &Cx, child: ObjectId, host: Host) -> Result<(), EngineError> {
    host_put(cx, child, None, host)
}

/// The append hook of a host's `contentChildren`: [`host_append`], but an
/// item that is in the content already goes to its end, as one given to
/// `children` does.
// Qt 6.11: one given to `contentData` again stays where it is.
pub(crate) fn host_children_append(
    cx: &Cx,
    child: ObjectId,
    host: Host,
) -> Result<(), EngineError> {
    let (e, obj) = (cx.engine, cx.this);
    let Some(into) = placed_in(e, obj, child, host) else {
        return host_append(cx, child, host);
    };
    e.list_append(into, Item::CHILDREN.index, child)?;
    if follows(e, obj, host) {
        return mirror_content(e, obj, host);
    }
    // What heard of it on the way may have given it another parent.
    if placed_in(e, obj, child, host).is_some() {
        for list in [host.content_children, host.content_data] {
            e.list_remove(obj, list, child)?;
            e.list_push(obj, list, child)?;
        }
    }
    Ok(())
}

/// The item the content of a complete host is on, when `child` is one of
/// the items there.
fn placed_in(engine: &Engine, obj: ObjectId, child: ObjectId, host: Host) -> Option<ObjectId> {
    let complete = engine
        .flags(obj)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if !complete || !is_item(engine, child) {
        return None;
    }
    engine.untrack(|| {
        let content = object(engine, obj, host.content_item).filter(|c| is_item(engine, *c))?;
        let into = holder(engine, obj, content);
        (object(engine, child, Item::PARENT.index) == Some(into)).then_some(into)
    })
}

/// The insert hook of the same lists: [`host_append`], with `child` right
/// before `anchor`.
pub(crate) fn host_insert(
    cx: &Cx,
    child: ObjectId,
    anchor: ObjectId,
    host: Host,
) -> Result<(), EngineError> {
    host_put(cx, child, Some(anchor), host)
}

/// The content item of a host, untracked. None too where something that is
/// no item is in its place, which can hold no child.
fn content_item_of(e: &Engine, obj: ObjectId, host: Host) -> Option<ObjectId> {
    e.untrack(|| object(e, obj, host.content_item))
        .filter(|c| is_item(e, *c))
}

fn host_put(
    cx: &Cx,
    child: ObjectId,
    anchor: Option<ObjectId>,
    host: Host,
) -> Result<(), EngineError> {
    let e = cx.engine;
    let complete = e
        .flags(cx.this)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if complete
        && follows(e, cx.this, host)
        && let Some(ci) = content_item_of(e, cx.this, host)
    {
        // The content item keeps it, and the lists are read off that.
        if is_item(e, child) {
            match anchor {
                Some(a) => drop(set_parent_item_before(e, child, ci, a)?),
                None => set_parent_item(e, child, Some(ci))?,
            }
        } else {
            match anchor {
                Some(a) => drop(e.list_insert(ci, Item::DATA.index, child, a)?),
                None => e.list_append(ci, Item::DATA.index, child)?,
            }
        }
        // Now, for a script that reads the lists right after it pushed.
        return mirror_content(e, cx.this, host);
    }
    // One that is there already is not listed again.
    if anchor.is_none()
        && placed_in(e, cx.this, child, host).is_some()
        && e.untrack(|| content_list(e, cx.this, host.content_data))
            .contains(&child)
    {
        return Ok(());
    }
    let put = |prop| match anchor {
        Some(a) => list_put_before(e, cx.this, prop, child, a),
        None => e.list_push(cx.this, prop, child),
    };
    if !is_item(e, child) {
        if host.owns {
            ljos_quick::own_resource(e, cx.this, child)?;
            // One that is there already is not listed again.
            let listed = e.untrack(|| e.read(cx.this, host.content_data));
            if matches!(&listed, Value::List(l) if l.iter().any(|v| v.as_object() == Some(child))) {
                return Ok(());
            }
        }
        put(host.content_data)?;
        if complete && let Some(ci) = content_item_of(e, cx.this, host) {
            ljos_quick::controller::adopt(e, child, holder(e, cx.this, ci))?;
        }
        return Ok(());
    }
    // Until the host is complete its content item may still be replaced
    // (the style's, then the application's); `host_complete` moves what
    // was declared in.
    if complete && let Some(ci) = content_item_of(e, cx.this, host) {
        let to = holder(e, cx.this, ci);
        match anchor {
            Some(a) => drop(set_parent_item_before(e, child, to, a)?),
            None => set_parent_item(e, child, Some(to))?,
        }
    } else if !complete {
        // The child has no parent yet, so a state that anchors it to
        // `parent` waits until `host_complete` has given it one.
        defer_states(e, cx.this);
        // Until then it is the host's, so that what reads `parent` finds
        // an item; the content item takes it over when the host is
        // complete.
        if is_item(e, cx.this) {
            set_parent_item(e, child, Some(cx.this))?;
        }
    }
    // Listed once it is in: one the host is inside is refused above.
    put(host.content_data)?;
    put(host.content_children)
}

/// The remove hook of the same lists, as a script that takes entries out
/// runs it (`contentData.length = 0`): a following host's list is its
/// content item's `data`, so the entry leaves that (checked on qml6: the
/// content item is emptied, children too); an item leaves the content item
/// of another too, unless it was moved out of it before.
pub(crate) fn host_remove(cx: &Cx, child: ObjectId, host: Host) -> Result<(), EngineError> {
    let e = cx.engine;
    let complete = e
        .flags(cx.this)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if complete
        && follows(e, cx.this, host)
        && let Some(ci) = e
            .untrack(|| object(e, cx.this, host.content_item))
            .filter(|c| is_item(e, *c))
    {
        ljos_quick::take_from_data(e, ci, child)?;
        return mirror_content(e, cx.this, host);
    }
    e.list_remove(cx.this, host.content_children, child)?;
    e.list_remove(cx.this, host.content_data, child)?;
    if host.follows || !is_item(e, child) {
        return Ok(());
    }
    let (parent, content) = e.untrack(|| {
        (
            object(e, child, Item::PARENT.index),
            object(e, cx.this, host.content_item),
        )
    });
    // The host itself holds it until the host is complete, a window in the
    // item its items are in.
    let holds = |p| p == cx.this || ljos_quick::window_root(e, cx.this) == Some(p);
    if parent.is_some_and(|p| parent == content || holds(p)) {
        set_parent_item(e, child, None)?;
    }
    Ok(())
}

/// Whether `obj`'s content lists follow its content item. A `ScrollView`
/// keeps what was declared in it (Qt lists nothing there and warns), and
/// a menu keeps its own items.
fn follows(engine: &Engine, obj: ObjectId, host: Host) -> bool {
    host.follows
        && !crate::scroll_view::is_scroll_view(engine, obj)
        && !is_a::<crate::menu::Menu>(engine, obj)
}

/// Makes a following host's `contentData` its content item's `data` and
/// its `contentChildren` that item's `children` (checked on qml6): a
/// Repeater's delegates and what is put straight into the content item
/// are there, and a content item given later brings its own content,
/// while what was declared stays with the item it was declared into.
/// Written only when they differ, so what binds to them is not woken for
/// nothing. Tracks the content item and its children; `data` tells no
/// change, so the host follows it ([`ljos_quick::follow_data`]) to hear
/// of a resource put straight into the content item.
fn mirror_content(engine: &Engine, obj: ObjectId, host: Host) -> Result<(), EngineError> {
    // What a list has to change by, and not the list: the content item may
    // have thousands of children, and one of them comes. Worked out right
    // before the list is changed by it, and from the content item there is
    // then: whoever is told of a change may make another.
    let change = |from: PropIndex, to: PropIndex| {
        let content = object(engine, obj, host.content_item)
            .filter(|c| is_item(engine, *c))
            .map(|ci| engine.read(ci, from));
        let entries = match &content {
            Some(Value::List(l)) => l.as_slice(),
            _ => &[],
        };
        let alive = entries
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| engine.is_alive(*o));
        engine.list_difference(obj, to, alive)
    };
    let children = change(Item::CHILDREN.index, host.content_children);
    engine.untrack(|| {
        // Whoever is told of the one list finds the other changed (qml6).
        engine.batch(|| -> Result<(), EngineError> {
            if let Some(change) = children {
                engine.list_splice(obj, host.content_children, &change)?;
            }
            if let Some(change) = change(Item::DATA.index, host.content_data) {
                engine.list_splice(obj, host.content_data, &change)?;
            }
            Ok(())
        })
    })
}

/// The item that what is declared in a host becomes a child of: its
/// content item, or in a `ScrollView` and in a menu what that content
/// item scrolls.
fn holder(engine: &Engine, host: ObjectId, content_item: ObjectId) -> ObjectId {
    if !crate::scroll_view::is_scroll_view(engine, host) && !is_a::<crate::menu::Menu>(engine, host)
    {
        return content_item;
    }
    ljos_quick::flickable::content_item(engine, content_item).unwrap_or(content_item)
}

/// Gives the Controllers declared in a host that is not an item (a
/// popup) the item its content goes into as their host, as a gesture
/// declared in an item acts on that item. One declared in a host that is
/// one has that item already, and is left as it is, unlike one that was
/// complete before it was given to the host.
pub(crate) fn adopt_controllers(
    engine: &Engine,
    obj: ObjectId,
    host: Host,
    into: ObjectId,
) -> Result<(), EngineError> {
    for child in engine.untrack(|| declared_others(engine, obj, host)) {
        ljos_quick::controller::adopt(engine, child, into)?;
    }
    Ok(())
}

/// Gives the Controllers acting on `old` the content item `ci` that
/// replaced it.
fn move_controllers(engine: &Engine, old: ObjectId, ci: ObjectId) -> Result<(), EngineError> {
    let moving: Vec<ObjectId> = match engine.read(old, Item::DATA.index) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|c| {
                engine.is_alive(*c) && ljos_quick::controller::host(engine, *c) == Some(old)
            })
            .collect(),
        _ => Vec::new(),
    };
    for c in moving {
        ljos_quick::controller::adopt(engine, c, ci)?;
    }
    Ok(())
}

/// What was declared in a host that is not an item, alive.
fn declared_others(engine: &Engine, obj: ObjectId, host: Host) -> Vec<ObjectId> {
    match engine.read(obj, host.content_data) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| engine.is_alive(*o) && !is_item(engine, *o))
            .collect(),
        _ => Vec::new(),
    }
}

fn content_children(engine: &Engine, obj: ObjectId, host: Host) -> Vec<ObjectId> {
    content_list(engine, obj, host.content_children)
}

/// What is alive of one of the two lists.
fn content_list(engine: &Engine, obj: ObjectId, list: PropIndex) -> Vec<ObjectId> {
    match engine.read(obj, list) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| engine.is_alive(*o))
            .collect(),
        _ => Vec::new(),
    }
}

/// Gives the host a content item if it has none.
pub(crate) fn make_content_item(
    engine: &Engine,
    obj: ObjectId,
    host: Host,
) -> Result<(), EngineError> {
    if engine
        .untrack(|| object(engine, obj, host.content_item))
        .is_some()
    {
        return Ok(());
    }
    let ci = engine.create_native_incomplete(Item::default(), Some(obj))?;
    engine.complete(ci)?;
    engine.write_internal(
        obj,
        host.content_item,
        Value::Object(ci),
        WriteKind::Initial,
    )
}

/// The content item a control has when nobody gave it one, made when
/// something is given through it (`contentItem.z: 1`, or children through
/// an alias of `contentItem.data`) rather than when the control completes:
/// on Qt these have theirs from when it is first asked for. The rest of
/// the controls have none, on Qt too.
pub(crate) fn content_item_reached(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    // One that was taken away later (`contentItem = null`) stays away.
    if engine
        .flags(obj)
        .is_none_or(|f| f.contains(ObjectFlags::COMPLETED))
    {
        return Ok(());
    }
    if is_a::<Pane>(engine, obj) {
        crate::scroll_view::prepare(engine, obj)?;
        make_content_item(engine, obj, PANE)
    } else if is_a::<Popup>(engine, obj) {
        make_content_item(engine, obj, POPUP)
    } else if is_a::<DialogButtonBox>(engine, obj) {
        make_content_item(engine, obj, crate::container::HOST)
    } else if is_a::<SplitView>(engine, obj) {
        crate::split_view::make_content_item(engine, obj)
    } else if is_a::<Window>(engine, obj) {
        crate::window::content_item_reached(engine, obj)
    } else {
        Ok(())
    }
}

/// Gives the host a content item if it has none and moves the declared
/// children into it. A following host's lists then follow its content
/// item ([`mirror_content`]); another's children move again when the
/// content item is replaced.
pub(crate) fn host_complete(engine: &Engine, obj: ObjectId, host: Host) -> Result<(), EngineError> {
    make_content_item(engine, obj, host)?;
    let adopt = move |e: &Engine, ci: Option<ObjectId>| -> Result<(), EngineError> {
        let Some(ci) = ci.filter(|c| is_item(e, *c)) else {
            return Ok(());
        };
        let into = holder(e, obj, ci);
        // All at once: a child anchored to a sibling reads both parents, and
        // moved one by one they are for a moment not the same.
        e.batch(|| {
            for child in e.untrack(|| content_children(e, obj, host)) {
                if child == ci {
                    continue;
                }
                let moved = if is_a::<Repeater>(e, child) {
                    // With what it made, which is made once.
                    Repeater::carry_to(e, child, into)
                } else {
                    set_parent_item(e, child, Some(into))
                };
                e.warn_if_inside(child, moved)?;
            }
            Ok::<(), EngineError>(())
        })?;
        adopt_controllers(e, obj, host, into)
    };
    let first = engine.untrack(|| object(engine, obj, host.content_item));
    adopt(engine, first)?;
    if follows(engine, obj, host) {
        if let Some(ci) = first.filter(|c| is_item(engine, *c)) {
            // What is not an item is the content item's too, as Qt's
            // resources are. It stays the host's own, which it was
            // declared in: another content item leaves it alone.
            for child in engine.untrack(|| declared_others(engine, obj, host)) {
                engine.list_append(ci, Item::RESOURCES.index, child)?;
            }
        }
        // Declared content stays where it was put, as in Qt: a content
        // item given later lists its own. A Controller (a gesture too)
        // acts on the host's content, so it goes to the item that
        // replaces the one it was acting on; Qt has no Controllers to say
        // otherwise. One effect for both: every closed popup pays for it.
        // `was` is the last content item there was: one taken away
        // (`contentItem = null`) keeps its Controllers until the next.
        let was = std::cell::Cell::new(None);
        engine.effect_in(obj, move |e| {
            let ci = object(e, obj, host.content_item).filter(|c| e.is_alive(*c) && is_item(e, *c));
            if let Some(ci) = ci
                && was.get() != Some(ci)
            {
                if let Some(old) = was.replace(Some(ci)) {
                    ljos_quick::unfollow_data(e, old, obj);
                    if e.is_alive(old) {
                        check(e, "contentItem", e.untrack(|| move_controllers(e, old, ci)));
                    }
                }
                ljos_quick::follow_data(
                    e,
                    ci,
                    obj,
                    std::rc::Rc::new(move |e| {
                        check(e, "contentData", mirror_content(e, obj, host))
                    }),
                );
            }
            check(e, "contentData", mirror_content(e, obj, host));
        })?;
        start_states(engine, obj);
        return Ok(());
    }
    engine.watch(obj, host.content_item, move |e, v| {
        let ci = v.as_object().filter(|c| e.is_alive(*c));
        check(e, "contentItem", adopt(e, ci));
    })?;
    start_states(engine, obj);
    Ok(())
}

/// What the content item itself asks for along one axis, whatever is
/// inside it: nothing where there is none (tracked).
pub(crate) fn own_size(
    engine: &Engine,
    obj: ObjectId,
    content_item: PropIndex,
    size: PropIndex,
) -> f64 {
    object(engine, obj, content_item)
        .filter(|c| is_item(engine, *c))
        .map_or(0.0, |c| num(engine, c, size))
}

/// How big the content of a host wants to be along one axis: what its
/// content item asks for, or else what the one item inside it asks for.
/// Several items say nothing; the author positions them and gives the
/// size (checked on qml6).
pub(crate) fn content_size(engine: &Engine, obj: ObjectId, host: Host, size: PropIndex) -> f64 {
    let own = own_size(engine, obj, host.content_item, size);
    if own > 0.0 || object(engine, obj, host.content_item).is_none() {
        return own;
    }
    let Value::List(children) = engine.read(obj, host.content_children) else {
        return 0.0;
    };
    let mut alive = children
        .iter()
        .filter_map(Value::as_object)
        .filter(|o| engine.is_alive(*o));
    match (alive.next(), alive.next()) {
        (Some(one), None) if is_item(engine, one) => num(engine, one, size),
        _ => 0.0,
    }
}

// ----------------------------------------------------------------- Pane

/// `Pane`.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "Pane",
    extends = Control,
    default = "contentData"
)]
pub struct Pane {
    #[ljos(base)]
    pub control: Control,
    #[ljos(
        notify,
        list,
        append = pane_append,
        insert = pane_insert,
        remove = pane_remove,
        replaces,
        holds = "QtObject"
    )]
    pub content_data: LjosList,
    #[ljos(
        notify,
        list,
        append = pane_children_append,
        insert = pane_insert,
        remove = pane_remove,
        replaces,
        holds = "QtQuick.Item"
    )]
    pub content_children: LjosList,
    #[ljos(notify, reset = CONTENT_ASKED)]
    pub content_width: f64,
    #[ljos(notify, reset = CONTENT_ASKED)]
    pub content_height: f64,
}

const PANE: Host = Host {
    content_item: Control::CONTENT_ITEM.index,
    content_data: Pane::CONTENT_DATA.index,
    content_children: Pane::CONTENT_CHILDREN.index,
    follows: true,
    owns: true,
};

/// `contentWidth = undefined`: a pane that is given no content size has
/// what its content asks for again, and follows it
/// (`features/bindings/property-reset-content-size.feature`).
const CONTENT_ASKED: ljos_engine::Reset = ljos_engine::Reset::Follow(content_asked);

fn content_asked(engine: &Engine, obj: ObjectId, size: PropIndex) -> Value {
    let asked = if size == Pane::CONTENT_WIDTH.index {
        Item::IMPLICIT_WIDTH
    } else {
        Item::IMPLICIT_HEIGHT
    };
    Value::Real(content_size(engine, obj, PANE, asked.index))
}

fn pane_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    host_append(cx, child, PANE)
}

fn pane_children_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    host_children_append(cx, child, PANE)
}

fn pane_insert(cx: &Cx, child: ObjectId, anchor: ObjectId) -> Result<(), EngineError> {
    host_insert(cx, child, anchor, PANE)
}

fn pane_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    host_remove(cx, child, PANE)
}

#[ljos_impl]
impl Pane {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        crate::scroll_view::prepare(e, obj)?;
        host_complete(e, obj, PANE)?;
        bind_default(e, obj, Pane::CONTENT_WIDTH.index, move |e| {
            Value::Real(content_size(e, obj, PANE, Item::IMPLICIT_WIDTH.index))
        })?;
        bind_default(e, obj, Pane::CONTENT_HEIGHT.index, move |e| {
            Value::Real(content_size(e, obj, PANE, Item::IMPLICIT_HEIGHT.index))
        })?;
        // A pane's content is what is inside its content item, which
        // itself asks for nothing.
        e.bind_initial(obj, Control::IMPLICIT_CONTENT_WIDTH.index, move |e| {
            Value::Real(num(e, obj, Pane::CONTENT_WIDTH.index))
        })?;
        e.bind_initial(obj, Control::IMPLICIT_CONTENT_HEIGHT.index, move |e| {
            Value::Real(num(e, obj, Pane::CONTENT_HEIGHT.index))
        })
    }
}

/// `Frame`: a pane with a border.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "Frame", extends = Pane)]
pub struct Frame {
    #[ljos(base)]
    pub pane: Pane,
}

// ------------------------------------------------------------- GroupBox

/// `GroupBox`: a frame with a title.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "GroupBox", extends = Frame)]
pub struct GroupBox {
    #[ljos(base)]
    pub frame: Frame,
    #[ljos(notify)]
    pub title: Atom,
    #[ljos(notify, holds = "Item")]
    pub label: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub implicit_label_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_label_height: f64,
}

/// Binds a read-only size of `obj` to the implicit size of the item in
/// `part`, 0 without one or while it is hidden.
fn follow_part_size(
    engine: &Engine,
    obj: ObjectId,
    prop: PropIndex,
    part: PropIndex,
    size: PropIndex,
) -> Result<(), EngineError> {
    engine.bind_initial(obj, prop, move |e| match object(e, obj, part) {
        Some(p) if is_item(e, p) && part_shows(e, p) => Value::Real(num(e, p, size)),
        _ => Value::Real(0.0),
    })
}

/// Whether the part was left visible by its author. In a scene `visible`
/// also reads false while the control itself is hidden, and a hidden
/// page still has its header.
fn part_shows(engine: &Engine, part: ObjectId) -> bool {
    flag(engine, part, Item::VISIBLE.index)
}

#[ljos_impl]
impl GroupBox {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        let label = GroupBox::LABEL.index;
        follow_part_size(
            e,
            obj,
            GroupBox::IMPLICIT_LABEL_WIDTH.index,
            label,
            Item::IMPLICIT_WIDTH.index,
        )?;
        follow_part_size(
            e,
            obj,
            GroupBox::IMPLICIT_LABEL_HEIGHT.index,
            label,
            Item::IMPLICIT_HEIGHT.index,
        )?;
        manage_part(e, obj, label, PartKind::Free)
    }
}

// -------------------------------------------------------------- ToolBar

fn tool_bar_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![("Position", vec![("Header", 0), ("Footer", 1)])]
}

/// `ToolBar`.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "ToolBar",
    extends = Pane,
    enums = tool_bar_enums
)]
pub struct ToolBar {
    #[ljos(base)]
    pub pane: Pane,
    /// `ToolBar.Header` or `ToolBar.Footer`: where the bar is, for a
    /// style that draws the two differently.
    #[ljos(notify, enumeration = "Position")]
    pub position: i32,
}

#[ljos_impl]
impl ToolBar {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        crate::system_toolbar::adopt(cx.engine, cx.this)
    }
}

// ----------------------------------------------------------------- Page

/// `Page`: a pane with a header above its content and a footer below.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "Page", extends = Pane)]
pub struct Page {
    #[ljos(base)]
    pub pane: Pane,
    #[ljos(notify)]
    pub title: Atom,
    #[ljos(notify, holds = "Item")]
    pub header: Option<ObjectId>,
    #[ljos(notify, holds = "Item")]
    pub footer: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub implicit_header_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_header_height: f64,
    #[ljos(notify, readonly)]
    pub implicit_footer_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_footer_height: f64,
}

#[ljos_impl]
impl Page {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        for (prop, part, size) in [
            (
                Page::IMPLICIT_HEADER_WIDTH,
                Page::HEADER,
                Item::IMPLICIT_WIDTH,
            ),
            (
                Page::IMPLICIT_HEADER_HEIGHT,
                Page::HEADER,
                Item::IMPLICIT_HEIGHT,
            ),
            (
                Page::IMPLICIT_FOOTER_WIDTH,
                Page::FOOTER,
                Item::IMPLICIT_WIDTH,
            ),
            (
                Page::IMPLICIT_FOOTER_HEIGHT,
                Page::FOOTER,
                Item::IMPLICIT_HEIGHT,
            ),
        ] {
            follow_part_size(e, obj, prop.index, part.index, size.index)?;
        }
        manage_part(e, obj, Page::HEADER.index, PartKind::Header)?;
        manage_part(e, obj, Page::FOOTER.index, PartKind::Footer)
    }
}

/// How much of `obj`'s height the bar in `part` takes: its height, 0
/// without one or while it is hidden (tracked).
pub(crate) fn bar_height(engine: &Engine, obj: ObjectId, part: PropIndex) -> f64 {
    match object(engine, obj, part) {
        Some(p) if is_item(engine, p) && part_shows(engine, p) => {
            num(engine, p, Item::HEIGHT.index)
        }
        _ => 0.0,
    }
}

/// What a page's header and footer take from its content, with the
/// spacing that separates each from it (tracked).
pub(crate) fn page_bars(engine: &Engine, page: ObjectId) -> (f64, f64) {
    let spacing = num(engine, page, Control::SPACING.index);
    let with_gap = |h: f64| if h > 0.0 { h + spacing } else { 0.0 };
    (
        with_gap(bar_height(engine, page, Page::HEADER.index)),
        with_gap(bar_height(engine, page, Page::FOOTER.index)),
    )
}
