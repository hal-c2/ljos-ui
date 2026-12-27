//! `Container` (QtQuick.Templates): a control that keeps a list of items
//! and has a current one. `TabBar`, `SwipeView`, `DialogButtonBox` and
//! `MenuBar` are containers.
//!
//! The items are the rows of `contentModel`, an `ObjectModel` the
//! container keeps in step with them. A content item that is a view (the
//! Basic style's `ListView` on that model) places each item where its row
//! is; any other content item (a `Row`) gets the items as its children,
//! in order. A view's current row and the container's current index are
//! kept the same both ways.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-container.html.
//! How the current index moves when items come, go and move was read off
//! a running Qt 6.11.2; `features/controls/container.feature` pins it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{
    ConnectionId, Cx, Engine, EngineError, LjosList, LjosObject, ObjectId, PropIndex, Value,
    ljos_impl,
};
use ljos_quick::{
    Item, ItemView, ObjectModel, Repeater, is_item, list_put_before, object_model_changed,
    object_model_rows, set_parent_item,
};

use crate::button::AbstractButton;
use crate::containers::{Host, adopt_controllers, make_content_item, own_size};
use crate::control::Control;
use crate::popup::is_inside;
use crate::rows;
use crate::taking::{self, Watched};
use crate::util::{bind_default, check, is_a, num, object, set_computed};

/// What a container remembers that QML does not see.
#[derive(Debug, Default)]
pub(crate) struct ContainerState {
    /// What was declared in the container is taken in, or is being: from
    /// here on what comes is taken in as it comes.
    begun: Cell<bool>,
    /// All that was declared in the container is taken in.
    settled: Cell<bool>,
    items: RefCell<Vec<ObjectId>>,
    /// The `ObjectModel` that `contentModel` reads.
    model: Cell<Option<ObjectId>>,
    /// The repeaters whose items are items of the container.
    repeaters: RefCell<Vec<ObjectId>>,
    /// The view in the content item whose current row is followed, and
    /// the connection that follows it.
    view: Cell<Option<(ObjectId, ConnectionId)>>,
    /// There was no item before the last change.
    was_empty: Cell<bool>,
    /// The rows of the model are being brought in step: what the view
    /// does to its current row meanwhile is not a swipe to follow.
    syncing: Cell<bool>,
    watched: Rc<Watched>,
}

/// `Container`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "Container",
    extends = Control,
    default = "contentData"
)]
pub struct Container {
    #[ljos(base)]
    pub control: Control,
    #[ljos(notify, list, append = container_append, insert = container_insert, holds = "QtObject")]
    pub content_data: LjosList,
    #[ljos(
        notify,
        list,
        append = container_append,
        insert = container_insert,
        remove = container_child_remove,
        holds = "QtQuick.Item"
    )]
    pub content_children: LjosList,
    /// The items as a model: an `ObjectModel`, for a view to show.
    #[ljos(notify, readonly)]
    pub content_model: Value,
    #[ljos(notify, readonly)]
    pub count: i32,
    #[ljos(notify)]
    pub current_index: i32,
    #[ljos(notify, readonly, holds = "Item")]
    pub current_item: Option<ObjectId>,
    #[ljos(notify, reset = CONTENT_ASKED)]
    pub content_width: f64,
    #[ljos(notify, reset = CONTENT_ASKED)]
    pub content_height: f64,
    #[ljos(skip)]
    pub(crate) state: Rc<ContainerState>,
}

impl Default for Container {
    fn default() -> Self {
        Self {
            control: Control::default(),
            content_data: LjosList::default(),
            content_children: LjosList::default(),
            content_model: Value::Null,
            count: 0,
            current_index: -1,
            current_item: None,
            content_width: 0.0,
            content_height: 0.0,
            state: Rc::default(),
        }
    }
}

/// Where a container has its content.
pub(crate) const HOST: Host = Host {
    content_item: Control::CONTENT_ITEM.index,
    content_data: Container::CONTENT_DATA.index,
    content_children: Container::CONTENT_CHILDREN.index,
    follows: false,
    owns: false,
};

/// `contentWidth = undefined`: back to what the content asks for. Qt's box
/// keeps the size it was given until its buttons next change; here it
/// follows at once
/// (`features/bindings/property-reset-content-size-at-once.feature`).
const CONTENT_ASKED: ljos_engine::Reset = ljos_engine::Reset::Follow(content_asked);

fn content_asked(engine: &Engine, obj: ObjectId, size: PropIndex) -> Value {
    Value::Real(content_size(
        engine,
        obj,
        size == Container::CONTENT_WIDTH.index,
    ))
}

/// How big the content wants to be along one axis (tracked): what a tab
/// bar's, a menu bar's or a box's buttons ask for together, what the
/// current page of a swipe view asks for, or else what the content item
/// asks.
fn content_size(engine: &Engine, obj: ObjectId, horizontal: bool) -> f64 {
    if let Some(size) = crate::dialog::asked_size(engine, obj, horizontal)
        .or_else(|| crate::menu_bar::content_size(engine, obj, horizontal))
    {
        return size;
    }
    if let Some(size) = crate::tab_bar::content_size(engine, obj, horizontal) {
        return size;
    }
    let size = if horizontal {
        Item::IMPLICIT_WIDTH
    } else {
        Item::IMPLICIT_HEIGHT
    };
    if let Some(size) = crate::swipe_view::page_size(engine, obj, size.index) {
        return size;
    }
    own_size(engine, obj, Control::CONTENT_ITEM.index, size.index)
}

/// What `implicitContentWidth` and `implicitContentHeight` read (tracked):
/// the content size, but for a swipe view, whose page says it whatever
/// `contentWidth` was given, and a button box, whose buttons do.
fn implicit_content(engine: &Engine, obj: ObjectId, horizontal: bool) -> Value {
    let (size, implicit) = if horizontal {
        (Container::CONTENT_WIDTH, Item::IMPLICIT_WIDTH)
    } else {
        (Container::CONTENT_HEIGHT, Item::IMPLICIT_HEIGHT)
    };
    Value::Real(
        crate::swipe_view::page_size(engine, obj, implicit.index)
            .or_else(|| crate::dialog::asked_size(engine, obj, horizontal))
            .unwrap_or_else(|| num(engine, obj, size.index)),
    )
}

fn container_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let (e, me) = (cx.engine, cx.this);
    if is_making(e, me) {
        return Ok(());
    }
    if !is_begun(e, me) {
        // Taken in with what is declared in the container.
        return keep(e, me, child);
    }
    take_in(e, me, child, None)?;
    changed(e, me, Change::Added)
}

/// [`container_append`], with `child` right before `anchor`.
fn container_insert(cx: &Cx, child: ObjectId, anchor: ObjectId) -> Result<(), EngineError> {
    let (e, me) = (cx.engine, cx.this);
    list_put_before(e, me, Container::CONTENT_DATA.index, child, anchor)?;
    if !is_begun(e, me) {
        return Ok(());
    }
    let at = each(e, me).position(|i| i == anchor);
    take_in(e, me, child, at)?;
    changed(e, me, Change::Added)
}

/// The remove hook of `contentChildren`, which lists the items: one taken
/// out of it is no item of the container any more.
fn container_child_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let (e, me) = (cx.engine, cx.this);
    let at = each(e, me).position(|i| i == child);
    match at {
        Some(at) => take(e, me, at).map(drop),
        None => Ok(()),
    }
}

fn index_arg(v: &Value) -> Option<i64> {
    match v {
        Value::Int(_) | Value::Real(_) => Some(v.to_number() as i64),
        _ => None,
    }
}

#[ljos_impl]
impl Container {
    #[ljos(invokable, reads_only, name = "itemAt", object = "Item")]
    fn item_at(cx: &Cx, index: Value) -> Value {
        index_arg(&index)
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| each(cx.engine, cx.this).nth(i))
            .map_or(Value::Null, Value::Object)
    }

    #[ljos(invokable, name = "addItem")]
    fn add_item(cx: &Cx, item: Option<ObjectId>) -> Result<(), EngineError> {
        insert(cx.engine, cx.this, item, None)
    }

    #[ljos(invokable, name = "insertItem")]
    fn insert_item(cx: &Cx, index: Value, item: Option<ObjectId>) -> Result<(), EngineError> {
        // Before the first is after the last (qml6).
        let at = index_arg(&index).and_then(|i| usize::try_from(i).ok());
        insert(cx.engine, cx.this, item, at)
    }

    #[ljos(invokable, name = "moveItem")]
    fn move_item(cx: &Cx, from: Value, to: Value) -> Result<(), EngineError> {
        let (Some(from), Some(to)) = (index_arg(&from), index_arg(&to)) else {
            return Ok(());
        };
        begin(cx.engine, cx.this)?;
        move_rows(cx.engine, cx.this, from, to)
    }

    /// Takes the item out and destroys it.
    #[ljos(invokable, name = "removeItem")]
    fn remove_item(cx: &Cx, item: Option<ObjectId>) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        begin(e, me)?;
        let Some(at) = item.and_then(|i| each(e, me).position(|x| x == i)) else {
            return Ok(());
        };
        if let Some(item) = take(e, me, at)? {
            e.destroy(item);
        }
        Ok(())
    }

    /// Takes the item at `index` out and returns it.
    #[ljos(invokable, name = "takeItem", object = "Item")]
    fn take_item(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        begin(cx.engine, cx.this)?;
        let Some(at) = index_arg(&index).and_then(|i| usize::try_from(i).ok()) else {
            return Ok(Value::Null);
        };
        Ok(take(cx.engine, cx.this, at)?.map_or(Value::Null, Value::Object))
    }

    #[ljos(invokable, name = "setCurrentIndex")]
    fn set_current_index(cx: &Cx, index: Value) -> Result<(), EngineError> {
        if let Some(i) = index_arg(&index) {
            set_current(cx.engine, cx.this, i as i32);
        }
        Ok(())
    }

    /// One item further, not past the last.
    #[ljos(invokable, name = "incrementCurrentIndex")]
    fn increment_current_index(cx: &Cx) {
        let (e, me) = (cx.engine, cx.this);
        let i = current_index(e, me);
        if i + 1 < count(e, me) {
            set_current(e, me, i + 1);
        }
    }

    /// One item back, not before the first.
    #[ljos(invokable, name = "decrementCurrentIndex")]
    fn decrement_current_index(cx: &Cx) {
        let (e, me) = (cx.engine, cx.this);
        let i = current_index(e, me);
        if i > 0 {
            set_current(e, me, i - 1);
        }
    }

    #[ljos(on_create)]
    fn created(cx: &Cx) -> Result<(), EngineError> {
        let model = own_model(cx)?;
        cx.with_mut(|c: &mut Container| {
            c.state.model.set(Some(model));
            c.content_model = Value::Object(model);
        })
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        begin(cx.engine, cx.this)
    }
}

pub(crate) fn state_of(engine: &Engine, me: ObjectId) -> Option<Rc<ContainerState>> {
    engine.with::<Container, _>(me, |c| c.state.clone()).ok()
}

/// Makes the `contentModel` of a container or a menu: there from its
/// creation, as on Qt. A view declared inside is complete before the
/// container is, and one that found its model only then would have it for
/// another model, which starts at the first row again.
pub(crate) fn own_model(cx: &Cx) -> Result<ObjectId, EngineError> {
    cx.engine
        .create_native(ObjectModel::default(), Some(cx.this))
}

/// The items, in order.
pub(crate) fn items(engine: &Engine, me: ObjectId) -> Vec<ObjectId> {
    each(engine, me).collect()
}

/// The items, in order, one after the other and without a copy of the
/// list: what runs for every item that comes or goes uses this, or adding
/// many costs the square of how many they are. Each step finds the list as
/// it is by then.
pub(crate) fn each(engine: &Engine, me: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
    let st = state_of(engine, me);
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let item = *st.as_ref()?.items.borrow().get(at)?;
            at += 1;
            if engine.is_alive(item) {
                return Some(item);
            }
        }
    })
}

pub(crate) fn current_index(engine: &Engine, me: ObjectId) -> i32 {
    engine
        .untrack(|| engine.read(me, Container::CURRENT_INDEX.index))
        .to_number() as i32
}

fn count(engine: &Engine, me: ObjectId) -> i32 {
    each(engine, me).count() as i32
}

/// Makes `index` the current one as the container itself does (a click on
/// a tab, a swipe): a binding the author put on `currentIndex` stays.
pub(crate) fn set_current(engine: &Engine, me: ObjectId, index: i32) {
    let r = crate::util::set_derived(
        engine,
        me,
        Container::CURRENT_INDEX.index,
        Value::Int(index),
    );
    check(engine, "currentIndex", r);
}

/// Lists `obj` in `contentData` if it is not there.
fn keep(e: &Engine, me: ObjectId, obj: ObjectId) -> Result<(), EngineError> {
    let known = matches!(
        e.untrack(|| e.read(me, Container::CONTENT_DATA.index)),
        Value::List(l) if l.iter().any(|v| v.as_object() == Some(obj))
    );
    if !known {
        e.list_push(me, Container::CONTENT_DATA.index, obj)?;
    }
    Ok(())
}

/// Whether what was declared in the container is taken in ([`begin`]).
pub(crate) fn is_begun(e: &Engine, me: ObjectId) -> bool {
    state_of(e, me).is_some_and(|st| st.begun.get())
}

/// Whether the container is making an item, which it takes in itself once
/// it is what it is to be.
fn is_making(e: &Engine, me: ObjectId) -> bool {
    crate::dialog::is_making(e, me) || crate::menu_bar::is_making(e, me)
}

/// Takes in what was declared in the container, once: when it is complete,
/// or before that when a method changes its items (called from what its
/// children run as they complete, such as an `Instantiator`'s
/// `onObjectAdded`). On qml6 what is declared is the container's from the
/// start, so the index such a method is given counts it.
pub(crate) fn begin(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    match state_of(e, me) {
        Some(st) if !st.begun.replace(true) => init(e, me),
        _ => Ok(()),
    }
}

fn init(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    // When a method begins it the style's is still the component it is made
    // from, which holds no items: on qml6 the content item is there from
    // when it is first asked for.
    crate::parts::make_content_part(e, me);
    if makes_its_content_item(e, me) {
        make_content_item(e, me, HOST)?;
    }
    let mut declared: Vec<ObjectId> = match e.untrack(|| e.read(me, Container::CONTENT_DATA.index))
    {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    };
    if crate::menu_bar::is_bar(e, me) {
        // The items of the declared menus are listed, not the menus.
        e.list_clear(me, Container::CONTENT_DATA.index)?;
        declared.extend(crate::menu_bar::declared_menus(e, me));
    }
    for child in declared {
        if e.is_alive(child) {
            e.warn_if_inside(child, take_in(e, me, child, None))?;
        }
    }
    crate::dialog::make_standard(e, me)?;
    bind_default(e, me, Container::CONTENT_WIDTH.index, move |e| {
        Value::Real(content_size(e, me, true))
    })?;
    bind_default(e, me, Container::CONTENT_HEIGHT.index, move |e| {
        Value::Real(content_size(e, me, false))
    })?;
    e.bind_initial(me, Control::IMPLICIT_CONTENT_WIDTH.index, move |e| {
        implicit_content(e, me, true)
    })?;
    e.bind_initial(me, Control::IMPLICIT_CONTENT_HEIGHT.index, move |e| {
        implicit_content(e, me, false)
    })?;
    e.watch(me, Control::CONTENT_ITEM.index, move |e, _| {
        check(e, "contentItem", rehome(e, me));
    })?;
    e.watch(me, Container::CURRENT_INDEX.index, move |e, _| {
        check(e, "currentIndex", current_changed(e, me));
    })?;
    rehome(e, me)?;
    changed(e, me, Change::Declared)?;
    if let Some(st) = state_of(e, me) {
        st.settled.set(true);
    }
    taking::accept(e, me, "container", take_child);
    Ok(())
}

/// Whether the container makes a content item when its style gives it none.
/// The others have none then (qml6).
fn makes_its_content_item(e: &Engine, me: ObjectId) -> bool {
    crate::dialog::is_box(e, me) || crate::menu_bar::is_bar(e, me)
}

/// Whether the container holds an item of the kind of `item`: a button box
/// holds buttons alone, and a menu bar its items.
fn holds(e: &Engine, me: ObjectId, item: ObjectId) -> bool {
    if crate::dialog::is_box(e, me) {
        is_a::<AbstractButton>(e, item)
    } else {
        !crate::menu_bar::is_bar(e, me) || crate::menu_bar::holds(e, me, item)
    }
}

/// An item that becomes a child of the container is its last item. One
/// that holds only buttons takes nothing else, and a container with no
/// content item has nowhere to put one (measured on Qt 6.12.1).
fn take_child(e: &Engine, me: ObjectId, child: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    let part = |prop: PropIndex| object(e, me, prop);
    let content = part(Control::CONTENT_ITEM.index).filter(|c| is_item(e, *c));
    if content.is_none()
        || content == Some(child)
        || part(Control::BACKGROUND.index) == Some(child)
        || st.items.borrow().contains(&child)
        || st.repeaters.borrow().contains(&child)
        || !crate::tab_bar::takes(e, me, child)
        || !(holds(e, me, child) || is_a::<Repeater>(e, child))
        || is_making(e, me)
    {
        return Ok(());
    }
    if crate::dialog::is_box(e, me) && !is_a::<Repeater>(e, child) {
        crate::dialog::take_child(e, me, child);
        return Ok(());
    }
    take_in(e, me, child, None)?;
    changed(e, me, Change::Added)
}

/// What holds the items: the content item, or what it scrolls. None while
/// there is no content item, or something that is no item in its place.
fn home_of(e: &Engine, me: ObjectId) -> Option<ObjectId> {
    e.untrack(|| object(e, me, Control::CONTENT_ITEM.index))
        .filter(|ci| is_item(e, *ci))
        .map(|ci| rows::home(e, ci))
}

/// Refuses `obj` if the container is it or is inside it. It is listed no
/// more either, which one declared or inserted is by now: the lists and
/// `count` tell what the container holds.
fn admit(e: &Engine, me: ObjectId, obj: ObjectId) -> Result<(), EngineError> {
    if !is_inside(e, me, obj) && !home_of(e, me).is_some_and(|h| is_inside(e, h, obj)) {
        return Ok(());
    }
    e.list_remove(me, Container::CONTENT_DATA.index, obj)?;
    Err(EngineError::InsideItself)
}

/// Makes `obj` an item, the `at`-th or the last. A repeater's items are
/// items where the repeater stands; anything else is only kept, but for an
/// item of a kind the container does not hold, which it lets go of (qml6).
/// [`changed`] is to be called after it.
pub(crate) fn take_in(
    e: &Engine,
    me: ObjectId,
    obj: ObjectId,
    at: Option<usize>,
) -> Result<(), EngineError> {
    if is_a::<Repeater>(e, obj) {
        return take_in_repeater(e, me, obj);
    }
    let obj = crate::menu_bar::item_for(e, me, obj)?;
    let taken = take_in_item(e, me, obj, at);
    if taken.is_err() {
        crate::menu_bar::give_up(e, me, obj);
    }
    taken
}

/// As [`take_in`], for what is no repeater and no menu of a menu bar.
fn take_in_item(
    e: &Engine,
    me: ObjectId,
    obj: ObjectId,
    at: Option<usize>,
) -> Result<(), EngineError> {
    if !is_item(e, obj) {
        return keep(e, me, obj);
    }
    if !holds(e, me, obj) {
        return e
            .list_remove(me, Container::CONTENT_DATA.index, obj)
            .map(drop);
    }
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    let known = st.items.borrow().contains(&obj);
    // What hears of it below may add another item, which comes after it.
    let last = st.items.borrow().len();
    if !known {
        admit(e, me, obj)?;
        // One put in later leaves where it was shown even when there is no
        // content item to show it in. One declared here keeps the parent it
        // was written with (both measured on Qt 6.11.2).
        let home = home_of(e, me);
        if home.is_some() || st.settled.get() {
            set_parent_item(e, obj, home)?;
        }
    }
    keep(e, me, obj)?;
    st.watched.watch(e, me, obj, "container", |e, me, item| {
        let at = items(e, me).iter().position(|i| *i == item);
        match at {
            Some(at) => take(e, me, at).map(|_| ()),
            None => Ok(()),
        }
    })?;
    crate::dialog::join(e, me, obj)?;
    crate::menu_bar::join(e, me, obj)?;
    let mut list = st.items.borrow_mut();
    if let Some(from) = list.iter().position(|i| *i == obj) {
        // Already an item: it moves.
        if let Some(to) = at {
            let item = list.remove(from);
            let to = to.min(list.len());
            list.insert(to, item);
        }
        return Ok(());
    }
    let at = at.unwrap_or(last).min(list.len());
    list.insert(at, obj);
    Ok(())
}

/// A `Repeater` declared in a container is no item: what it makes are.
fn take_in_repeater(e: &Engine, me: ObjectId, repeater: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    if st.repeaters.borrow().contains(&repeater) {
        return keep(e, me, repeater);
    }
    admit(e, me, repeater)?;
    keep(e, me, repeater)?;
    st.repeaters.borrow_mut().push(repeater);
    let item_of = |args: &[Value]| {
        let index = args.first().map(|v| v.to_number() as usize);
        args.get(1).and_then(Value::as_object).zip(index)
    };
    e.connect_by_name(repeater, "itemAdded", move |e, args| {
        if let Some((item, index)) = item_of(args).filter(|_| e.is_alive(me)) {
            let at = repeated_place(e, me, repeater, index);
            let r = take_in(e, me, item, Some(at)).and_then(|()| changed(e, me, Change::Added));
            check(e, "container", r);
        }
    })?;
    e.connect_by_name(repeater, "itemRemoved", move |e, args| {
        if let Some((item, _)) = item_of(args).filter(|_| e.is_alive(me)) {
            let at = each(e, me).position(|i| i == item);
            if let Some(at) = at {
                check(e, "container", take(e, me, at).map(|_| ()));
            }
        }
    })?;
    // The repeater makes its items beside itself, which is among the
    // container's items.
    if let Some(home) = home_of(e, me) {
        Repeater::carry_to(e, repeater, home)?;
    }
    for (index, item) in rows::made_by(e, repeater) {
        let at = repeated_place(e, me, repeater, index);
        e.warn_if_inside(item, take_in(e, me, item, Some(at)))?;
    }
    Ok(())
}

/// Where the `index`-th item of `repeater` goes among the items: after
/// the items of the same repeater before it, or last when there are none.
fn repeated_place(e: &Engine, me: ObjectId, repeater: ObjectId, index: usize) -> usize {
    let Some(st) = state_of(e, me) else {
        return 0;
    };
    let items = st.items.borrow();
    let last = e.with::<Repeater, _>(repeater, |r| {
        let rows = r.delegates()?;
        // Both from the end: an item that comes last finds the one before
        // it at once.
        items.iter().rposition(|item| {
            (0..index)
                .rev()
                .any(|row| rows.object_at(row) == Some(*item))
        })
    });
    last.ok().flatten().map_or(items.len(), |at| at + 1)
}

pub(crate) fn insert(
    e: &Engine,
    me: ObjectId,
    item: Option<ObjectId>,
    at: Option<usize>,
) -> Result<(), EngineError> {
    let Some(item) = item.filter(|i| e.is_alive(*i) && is_item(e, *i)) else {
        return Ok(());
    };
    begin(e, me)?;
    if let Some(from) = each(e, me).position(|i| i == item) {
        let to = at.unwrap_or(usize::MAX).min(count(e, me) as usize - 1);
        return move_rows(e, me, from as i64, to as i64);
    }
    let taken = take_in(e, me, item, at);
    if taken.is_err() {
        return e.warn_if_inside(item, taken);
    }
    changed(e, me, Change::Added)
}

/// Past the last place is the last (qml6).
fn move_rows(e: &Engine, me: ObjectId, from: i64, to: i64) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    let n = count(e, me) as i64;
    if from < 0 || to < 0 || from >= n {
        return Ok(());
    }
    let to = to.min(n - 1);
    if from == to {
        return Ok(());
    }
    {
        let mut list = st.items.borrow_mut();
        list.retain(|i| e.is_alive(*i));
        let item = list.remove(from as usize);
        list.insert(to as usize, item);
    }
    // The current item stays current wherever it goes.
    let cur = i64::from(current_index(e, me));
    let now = if cur == from {
        to
    } else if from < cur && to >= cur {
        cur - 1
    } else if from > cur && to <= cur {
        cur + 1
    } else {
        cur
    };
    changed(e, me, Change::Moved((now != cur).then_some(now as i32)))
}

/// Takes the `at`-th item out: it is no child of the content item any
/// more. None if there is no such item.
pub(crate) fn take(e: &Engine, me: ObjectId, at: usize) -> Result<Option<ObjectId>, EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(None);
    };
    let item = {
        let mut list = st.items.borrow_mut();
        list.retain(|i| e.is_alive(*i));
        if at >= list.len() {
            return Ok(None);
        }
        list.remove(at)
    };
    st.watched.unwatch(e, item);
    let left = count(e, me);
    let cur = current_index(e, me);
    e.list_remove(me, Container::CONTENT_DATA.index, item)?;
    crate::dialog::left(e, me, item)?;
    crate::menu_bar::left(e, me, item)?;
    // While the item is alive: a view lets go of its row.
    sync(e, me, Change::Removed(None))?;
    crate::swipe_view::left(e, me, item);
    if e.untrack(|| e.visual_parent(item)).is_some() {
        set_parent_item(e, item, None)?;
    }
    crate::tab_bar::left(e, me, item);
    crate::split_view::left(e, me, item);
    let at = at as i32;
    let now = if left == 0 {
        -1
    } else if at < cur {
        cur - 1
    } else if at == cur {
        (cur - 1).max(0)
    } else {
        cur
    };
    // The buttons left are put in order, and the current one stays so.
    let now = arrange(e, me, now).unwrap_or(now);
    changed(e, me, Change::Removed((now != cur).then_some(now)))?;
    Ok(Some(item))
}

/// What happened to the items.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    /// What was declared in the container is in it.
    Declared,
    Added,
    /// The index the current item has now, if it is another. The items are
    /// told of first, and then the index once, with that item (qml6).
    Moved(Option<i32>),
    /// As for one that moved; another item is current when it was the
    /// current one that left.
    Removed(Option<i32>),
    /// A button box has another order for the same buttons.
    Sorted,
}

/// The items changed: their number or their order.
pub(crate) fn changed(e: &Engine, me: ObjectId, change: Change) -> Result<(), EngineError> {
    // Moving a button by hand puts it out of order, and it stays there
    // until another comes or goes (qml6).
    let now = match change {
        Change::Added | Change::Sorted => arrange(e, me, current_index(e, me)),
        // An index that was declared is one of the row as it is shown.
        Change::Declared => {
            arrange(e, me, -1);
            None
        }
        Change::Moved(now) | Change::Removed(now) => now,
    };
    sync(e, me, change)?;
    if matches!(change, Change::Moved(_)) && !makes_its_content_item(e, me) {
        restack(e, me)?;
    }
    let was_empty = state_of(e, me).is_some_and(|st| st.was_empty.get());
    // The first item of an empty container is current (qml6).
    let added = matches!(change, Change::Added | Change::Declared);
    if added && was_empty && current_index(e, me) < 0 && count(e, me) > 0 {
        set_current(e, me, 0);
        return Ok(());
    }
    if let Some(now) = now.filter(|now| *now != current_index(e, me)) {
        set_current(e, me, now);
        return Ok(());
    }
    current_changed(e, me)
}

/// Puts the buttons of a button box in the order of its platform. Where the
/// one at the index `current` is then: it stays the current one (qml6).
fn arrange(e: &Engine, me: ObjectId, current: i32) -> Option<i32> {
    let row = crate::dialog::in_order(e, me)?;
    let current = usize::try_from(current)
        .ok()
        .and_then(|i| each(e, me).nth(i));
    let now = current.and_then(|c| row.iter().position(|i| *i == c));
    state_of(e, me)?.items.replace(row);
    now.map(|i| i as i32)
}

/// Brings `count`, `contentChildren` and the rows of `contentModel` in step
/// with the items, after `what` happened to them.
fn sync(e: &Engine, me: ObjectId, what: Change) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    st.items.borrow_mut().retain(|i| e.is_alive(*i));
    let before = e.untrack(|| e.read(me, Container::COUNT.index)).to_number() as usize;
    st.was_empty.set(before == 0);
    if let Some(model) = st.model.get().filter(|m| e.is_alive(*m))
        && let Some(rows) = object_model_rows(e, model)
        && let Some(change) = {
            // Let go of before a view is told, which may change them.
            let items = st.items.borrow();
            rows.difference(items.iter().copied())
        }
    {
        // A view moves its current row on past rows that arrive at or
        // before it. Into an empty view, though, the first row arrives
        // where the current one is to be, and moves nothing (qml6); the
        // container says which item is current then. Without this, a view
        // whose index is already bound (to a tab bar's) counts the items.
        let view = st.view.get().map(|(v, _)| v).filter(|v| e.is_alive(*v));
        let held = view
            .filter(|_| before == 0)
            .map(|v| e.untrack(|| e.read(v, ItemView::CURRENT_INDEX.index)));
        st.syncing.set(held.is_some());
        let _done = Unset(&st.syncing);
        let edit = rows.follow(e, &change);
        object_model_changed(e, model, &edit);
        // The container says which item is current, whatever rows the
        // view saw arrive before it: a repeater's items come one by one,
        // after the view has laid out its first. Where one moves or leaves,
        // both follow the item that is current: a view whose index nobody
        // bound does so by itself, and one bound to the container's hears
        // of it from there, once.
        let follows = |view| {
            matches!(what, Change::Moved(_) | Change::Removed(_))
                && !e.is_bound(view, ItemView::CURRENT_INDEX.index)
        };
        if let Some(view) = view.filter(|v| !follows(*v)) {
            ljos_quick::view_keep_current(e, view);
        }
        if let Some((view, held)) = view.zip(held) {
            crate::util::set_derived(e, view, ItemView::CURRENT_INDEX.index, held)?;
        }
    }
    crate::menu_bar::put_in_order(e, me)?;
    let children = Container::CONTENT_CHILDREN.index;
    let count = st.items.borrow().len() as i32;
    // `None` the second time taking an item out comes here: nothing is told
    // twice.
    let change = e.list_difference(me, children, st.items.borrow().iter().copied());
    // `count` tells of it first (qml6), and any handler finds all of them.
    e.batch(|| {
        set_computed(e, me, Container::COUNT.index, Value::Int(count))?;
        change.map_or(Ok(()), |c| e.list_splice(me, children, &c))?;
        crate::menu_bar::sync_menus(e, me)
    })?;
    crate::tab_bar::items_changed(e, me);
    crate::swipe_view::items_changed(e, me);
    crate::split_view::items_changed(e, me);
    Ok(())
}

/// Clears the flag however the scope is left.
struct Unset<'a>(&'a Cell<bool>);

impl Drop for Unset<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// Under a content item that is no view the order of the children is the
/// order of the items (a `Row` places them so). A box places its buttons
/// itself, and a menu bar has its own way ([`crate::menu_bar::put_in_order`]).
fn restack(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let Some(ci) = e
        .untrack(|| object(e, me, Control::CONTENT_ITEM.index))
        .filter(|c| is_item(e, *c))
    else {
        return Ok(());
    };
    if is_a::<ItemView>(e, ci) {
        return Ok(());
    }
    let home = rows::home(e, ci);
    for item in items(e, me) {
        // One the container was put inside since cannot come back.
        if !is_inside(e, home, item) {
            set_parent_item(e, item, None)?;
            set_parent_item(e, item, Some(home))?;
        }
    }
    Ok(())
}

/// The content item was set or replaced: the items go into it, and a view
/// in it is followed.
fn rehome(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    if let Some((_, conn)) = st.view.take() {
        e.disconnect(conn);
    }
    let Some(ci) = e
        .untrack(|| object(e, me, Control::CONTENT_ITEM.index))
        .filter(|c| is_item(e, *c))
    else {
        return Ok(());
    };
    let home = rows::home(e, ci);
    if makes_its_content_item(e, me) {
        adopt_controllers(e, me, HOST, home)?;
    }
    for repeater in st.repeaters.borrow().clone() {
        if e.is_alive(repeater) {
            e.warn_if_inside(repeater, set_parent_item(e, repeater, Some(home)))?;
        }
    }
    for item in items(e, me) {
        if e.untrack(|| e.visual_parent(item)) != Some(home) {
            e.warn_if_inside(item, set_parent_item(e, item, Some(home)))?;
        }
    }
    if is_a::<ItemView>(e, ci) {
        // A swipe or a key moves the view's current row; the container's
        // follows.
        let conn = e.connect_by_name(ci, "currentIndexChanged", move |e, _| {
            if !e.is_alive(me)
                || !e.is_alive(ci)
                || state_of(e, me).is_some_and(|st| st.syncing.get())
            {
                return;
            }
            let at = e
                .untrack(|| e.read(ci, ItemView::CURRENT_INDEX.index))
                .to_number() as i32;
            if at >= 0 && at != current_index(e, me) {
                set_current(e, me, at);
            }
        })?;
        st.view.set(Some((ci, conn)));
    }
    crate::dialog::rehomed(e, me)
}

/// Registers the templates of this wave's navigation controls. A
/// `SplitHandle` is only what a handle reads, so it is also what
/// `QtQuick.Controls` names; a `Container` there takes a size from its
/// parts, which Basic's `Container.qml` says for every style.
pub(crate) fn register(engine: &Engine) {
    use ljos_engine::{LjosType, MetaRef, Version};
    for meta in [
        Container::static_meta(),
        crate::tab_bar::TabBar::static_meta(),
        crate::tab_bar::TabButton::static_meta(),
        crate::swipe_view::SwipeView::static_meta(),
        crate::stack_view::StackView::static_meta(),
        crate::popup::Drawer::static_meta(),
        crate::split_view::SplitView::static_meta(),
        crate::split_view::SplitHandle::static_meta(),
    ] {
        engine.register_type(
            "QtQuick.Templates",
            Version::new(2, 15),
            MetaRef::Static(meta),
        );
    }
    for uri in crate::CONTROLS {
        let handle = crate::split_view::SplitHandle::static_meta();
        engine.register_type(uri, Version::new(2, 15), MetaRef::Static(handle));
    }
    crate::split_view::register(engine);
}

/// `currentItem` follows `currentIndex` and the items.
fn current_changed(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let i = current_index(e, me);
    let item = usize::try_from(i).ok().and_then(|i| each(e, me).nth(i));
    set_computed(
        e,
        me,
        Container::CURRENT_ITEM.index,
        item.map_or(Value::Null, Value::Object),
    )?;
    crate::tab_bar::current_changed(e, me);
    crate::swipe_view::current_changed(e, me);
    Ok(())
}
