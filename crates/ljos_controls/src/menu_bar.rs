//! `MenuBar` and `MenuBarItem` (QtQuick.Templates).
//!
//! A menu bar is a row of buttons, one for each of its menus. What is
//! declared in it becomes one of them: a `Menu` as an item made from the
//! bar's `delegate`, a `MenuBarItem` as it is. One item at most is the
//! bar's current one, the one that shows `highlighted`: the item under
//! the pointer, or the item whose menu is open.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-menubar.html and
//! `-menubaritem.html`. When a menu opens and closes, which item is
//! highlighted, where the keyboard is and what the arrow keys do were
//! read off a running Qt 6.11.2; `features/controls/menu-bar.feature`
//! and `menu-bar-item.feature` pin them.
//!
//! Qt's bar is a `Container`. This one has the items and the menus and
//! none of the rest of a container (`currentIndex`, `moveItem`,
//! `contentModel`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{
    ConnectionId, Cx, Engine, EngineError, LjosList, LjosObject, LjosType, MetaRef, ObjectId,
    Value, WriteKind, ljos_impl,
};
use ljos_quick::focus::{FocusReason, force_active_focus, register_focus_scope};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::{Item, KeyEvent, Modifiers, is_item, set_parent_item};

use crate::button::{AbstractButton, held_by_pointer};
use crate::containers::{Host, host_complete};
use crate::control::{Control, focus_policy, no_key, takes_input};
use crate::menu::Menu;
use crate::popup::{self, Popup, close_policy};
use crate::taking::{self, Watched};
use crate::util::{bind_default, check, flag, is_a, is_unset, num, object, set_computed};

/// What a menu of a bar closes on: a press on its own item is the item's
/// to answer (measured on Qt 6.11.2, where a menu on its own has 17).
const BAR_MENU_POLICY: i32 = close_policy::ON_ESCAPE
    | close_policy::ON_PRESS_OUTSIDE_PARENT
    | close_policy::ON_RELEASE_OUTSIDE_PARENT;

// ---------------------------------------------------------- MenuBarItem

/// `MenuBarItem`: the button of one menu of a bar.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "MenuBarItem",
    extends = AbstractButton
)]
pub struct MenuBarItem {
    #[ljos(base)]
    pub button: AbstractButton,
    /// The bar the item is in.
    #[ljos(notify, readonly)]
    pub menu_bar: Option<ObjectId>,
    /// The menu the item opens.
    #[ljos(notify)]
    pub menu: Option<ObjectId>,
    /// The item is the bar's current one.
    #[ljos(notify)]
    pub highlighted: bool,
    /// The press that is down, or was last, came from the pointer.
    #[ljos(skip)]
    by_pointer: Rc<Cell<bool>>,
    /// What the item hears its menu's title by, and whether its text is
    /// the title it took.
    #[ljos(skip)]
    title: Rc<TitleFollow>,
}

#[derive(Debug, Default)]
struct TitleFollow {
    conn: Cell<Option<(ObjectId, ConnectionId)>>,
    taken: Cell<bool>,
}

impl Default for MenuBarItem {
    fn default() -> Self {
        let mut button = AbstractButton::default();
        // The keyboard reaches a bar through its menus, not by Tab.
        button.control.focus_policy = focus_policy::NONE;
        Self {
            button,
            menu_bar: None,
            menu: None,
            highlighted: false,
            by_pointer: Rc::default(),
            title: Rc::default(),
        }
    }
}

#[ljos_impl]
impl MenuBarItem {
    /// The user chose the item: its menu is to open, or to close.
    #[ljos(signal)]
    fn triggered();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, item) = (cx.engine, cx.this);
        let by_pointer = e.with::<MenuBarItem, _>(item, |i| i.by_pointer.clone())?;
        let say = move |e: &Engine| {
            if e.is_alive(item) {
                check(e, "triggered", e.emit_by_name(item, "triggered", &[]));
            }
        };
        // The pointer chooses when it goes down, a key when the click is
        // done (the order of the two signals on Qt 6.11.2).
        let flag = by_pointer.clone();
        e.connect_by_name(item, "pressed", move |e, _| {
            let pointer = held_by_pointer(e, item);
            flag.set(pointer);
            if pointer {
                say(e);
            }
        })?;
        e.connect_by_name(item, "clicked", move |e, _| {
            if !by_pointer.get() {
                say(e);
            }
        })?;
        e.connect_by_name(item, "menuChanged", move |e, _| {
            check(e, "menu bar item", follow_title(e, item));
        })?;
        follow_title(e, item)
    }
}

/// The item names its menu, in a bar or not: it takes the menu's title
/// when the menu becomes its, unless its own text was given, and every
/// time the title changes after, given or not (as on Qt 6.11.2).
fn follow_title(e: &Engine, item: ObjectId) -> Result<(), EngineError> {
    let follow = e.with::<MenuBarItem, _>(item, |i| i.title.clone())?;
    if let Some((menu, conn)) = follow.conn.take()
        && e.is_alive(menu)
    {
        e.disconnect(conn);
    }
    let Some(menu) = menu_of(e, item) else {
        return Ok(());
    };
    let take = move |e: &Engine| -> Result<(), EngineError> {
        let title = e.untrack(|| e.read(menu, Menu::TITLE.index));
        set_computed(e, item, AbstractButton::TEXT.index, title)?;
        follow.taken.set(true);
        Ok(())
    };
    let given = !is_unset(e, item, AbstractButton::TEXT.index);
    let taken = e.with::<MenuBarItem, _>(item, |i| i.title.taken.get())?;
    if !given || taken {
        take.clone()(e)?;
    }
    let conn = e.connect_by_name(menu, "titleChanged", move |e, _| {
        if e.is_alive(item) {
            check(e, "menu bar item", take(e));
        }
    })?;
    e.with::<MenuBarItem, _>(item, |i| i.title.conn.set(Some((menu, conn))))?;
    Ok(())
}

// -------------------------------------------------------------- MenuBar

/// An item of a bar and what the bar put on it.
#[derive(Debug)]
struct Slot {
    item: ObjectId,
    /// The bar made the item, for a menu.
    made: bool,
    /// What the bar listens to on the item.
    conns: Vec<ConnectionId>,
    /// The menu the bar took for the item's, and what it listens to on it.
    menu: Option<(ObjectId, Vec<ConnectionId>)>,
}

/// What a bar remembers that QML does not see.
#[derive(Debug, Default)]
pub(crate) struct BarState {
    slots: RefCell<Vec<Slot>>,
    /// What was declared in the bar and is no item of it.
    others: RefCell<Vec<ObjectId>>,
    /// The bar is making an item, which is put in it as it is made.
    making: Cell<bool>,
    watched: Rc<Watched>,
    /// What was declared in the bar is taken in: from here on what comes
    /// is taken in as it comes.
    declared_in: Cell<bool>,
    /// The highlighted item.
    current: Cell<Option<ObjectId>>,
    /// The item highlighted last: the one the keyboard comes back to.
    last: Cell<Option<ObjectId>>,
    /// The bar is closing a menu itself, to open another or because its
    /// item was chosen again: the item stays what it was.
    switching: Cell<bool>,
}

/// `MenuBar`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "MenuBar",
    extends = Control,
    default = "contentData"
)]
pub struct MenuBar {
    #[ljos(base)]
    pub control: Control,
    #[ljos(notify, list, append = bar_append, holds = "QtObject")]
    pub content_data: LjosList,
    #[ljos(notify, list, append = bar_append, holds = "QtQuick.Item")]
    pub content_children: LjosList,
    /// How many items the bar has.
    #[ljos(notify, readonly)]
    pub count: i32,
    /// What the item of a menu is made from.
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    /// The menus of the items, in the order of the bar.
    #[ljos(notify, list, append = menus_append, holds = "Menu")]
    pub menus: LjosList,
    #[ljos(notify, reset = CONTENT_ASKED)]
    pub content_width: f64,
    #[ljos(notify, reset = CONTENT_ASKED)]
    pub content_height: f64,
    /// Not Qt's: the keys of WAI-ARIA's menubar pattern. The bar with the
    /// keyboard highlights an item; Left and Right go from one to the
    /// next, around the ends, Home and End to the first and the last;
    /// Down, Return, Enter and Space open its menu on its first item, Up
    /// on its last. Ljós's own style sets it; off, the keyboard reaches
    /// a bar only through its open menus, as on Qt 6.11.
    #[ljos(notify)]
    pub menubar_keys: bool,
    #[ljos(skip)]
    pub(crate) state: Rc<BarState>,
}

/// `contentWidth = undefined`: the bar has what its content asks for again.
const CONTENT_ASKED: ljos_engine::Reset = ljos_engine::Reset::Follow(content_asked);

fn content_asked(engine: &Engine, bar: ObjectId, size: ljos_engine::PropIndex) -> Value {
    Value::Real(content_size(
        engine,
        bar,
        size == MenuBar::CONTENT_WIDTH.index,
    ))
}

/// What the bar's items ask for together along one axis (tracked): their
/// implicit widths one beside the other with the bar's spacing between, or
/// the highest implicit height. The content item only places them, so what
/// it asks for itself is not counted (qml6).
fn content_size(engine: &Engine, bar: ObjectId, horizontal: bool) -> f64 {
    let _ = engine.read(bar, MenuBar::COUNT.index);
    if horizontal {
        let (count, widths) = each(engine, bar).fold((0_usize, 0.0), |(n, sum), i| {
            (n + 1, sum + num(engine, i, Item::IMPLICIT_WIDTH.index))
        });
        widths + count.saturating_sub(1) as f64 * num(engine, bar, Control::SPACING.index)
    } else {
        each(engine, bar)
            .map(|i| num(engine, i, Item::IMPLICIT_HEIGHT.index))
            .fold(0.0, f64::max)
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        Self {
            control: Control {
                // `Qt.ClickFocus`.
                focus_policy: focus_policy::CLICK,
                ..Control::default()
            },
            content_data: LjosList::default(),
            content_children: LjosList::default(),
            count: 0,
            delegate: None,
            menus: LjosList::default(),
            content_width: 0.0,
            content_height: 0.0,
            menubar_keys: false,
            state: Rc::default(),
        }
    }
}

const BAR: Host = Host {
    content_item: Control::CONTENT_ITEM.index,
    content_data: MenuBar::CONTENT_DATA.index,
    content_children: MenuBar::CONTENT_CHILDREN.index,
    follows: false,
    owns: false,
};

fn bar_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let (e, bar) = (cx.engine, cx.this);
    if !declared_in(e, bar) {
        // Taken in when the bar is complete, when its delegate is known.
        return e.list_push(bar, BAR.content_data, child);
    }
    if state_of(e, bar).is_some_and(|s| s.making.get()) {
        // The bar takes in what it makes itself.
        return Ok(());
    }
    take_in(e, bar, child, None)?;
    changed(e, bar)
}

fn menus_append(cx: &Cx, menu: ObjectId) -> Result<(), EngineError> {
    let (e, bar) = (cx.engine, cx.this);
    if !declared_in(e, bar) {
        return e.list_push(bar, MenuBar::MENUS.index, menu);
    }
    if is_a::<Menu>(e, menu) {
        take_in(e, bar, menu, None)?;
        changed(e, bar)?;
    }
    Ok(())
}

fn index_arg(v: &Value) -> Option<usize> {
    match v {
        Value::Int(_) | Value::Real(_) => usize::try_from(v.to_number() as i64).ok(),
        _ => None,
    }
}

fn or_null(o: Option<ObjectId>) -> Value {
    o.map_or(Value::Null, Value::Object)
}

#[ljos_impl]
impl MenuBar {
    #[ljos(invokable, reads_only, name = "itemAt", object = "Item")]
    fn item_at(cx: &Cx, index: Value) -> Value {
        or_null(index_arg(&index).and_then(|i| each(cx.engine, cx.this).nth(i)))
    }

    #[ljos(invokable, name = "addItem")]
    fn add_item(cx: &Cx, item: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, item, None, false)
    }

    #[ljos(invokable, name = "insertItem")]
    fn insert_item(cx: &Cx, index: Value, item: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, item, index_arg(&index), false)
    }

    /// Takes the item out of the bar and destroys it.
    #[ljos(invokable, name = "removeItem")]
    fn remove_item(cx: &Cx, item: Option<ObjectId>) -> Result<(), EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        declared_first(e, bar)?;
        if let Some(item) = item
            && leave(e, bar, item)?.is_some()
        {
            e.destroy(item);
            changed(e, bar)?;
        }
        Ok(())
    }

    /// Takes the item at `index` out of the bar and returns it.
    #[ljos(invokable, name = "takeItem", object = "Item")]
    fn take_item(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        declared_first(e, bar)?;
        let Some(item) = index_arg(&index).and_then(|i| each(e, bar).nth(i)) else {
            return Ok(Value::Null);
        };
        leave(e, bar, item)?;
        changed(e, bar)?;
        Ok(Value::Object(item))
    }

    #[ljos(invokable, reads_only, name = "menuAt")]
    fn menu_at(cx: &Cx, index: Value) -> Value {
        let e = cx.engine;
        or_null(
            index_arg(&index)
                .and_then(|i| each(e, cx.this).nth(i))
                .and_then(|item| menu_of(e, item)),
        )
    }

    #[ljos(invokable, name = "addMenu")]
    fn add_menu(cx: &Cx, menu: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, menu, None, true)
    }

    #[ljos(invokable, name = "insertMenu")]
    fn insert_menu(cx: &Cx, index: Value, menu: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, menu, index_arg(&index), true)
    }

    /// Takes the menu out of the bar and destroys it, with its item.
    #[ljos(invokable, name = "removeMenu")]
    fn remove_menu(cx: &Cx, menu: Option<ObjectId>) -> Result<(), EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        let Some(menu) = menu else {
            return Ok(());
        };
        declared_first(e, bar)?;
        let Some(item) = items(e, bar)
            .into_iter()
            .find(|i| menu_of(e, *i) == Some(menu))
        else {
            return Ok(());
        };
        if leave(e, bar, item)?.is_some_and(|slot| slot.made) {
            e.destroy(item);
        }
        e.destroy(menu);
        changed(e, bar)
    }

    /// Takes the menu at `index` out of the bar and returns it. The item
    /// the bar made for it is destroyed.
    #[ljos(invokable, name = "takeMenu")]
    fn take_menu(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        declared_first(e, bar)?;
        let Some(item) = index_arg(&index).and_then(|i| each(e, bar).nth(i)) else {
            return Ok(Value::Null);
        };
        let Some(menu) = menu_of(e, item) else {
            return Ok(Value::Null);
        };
        if leave(e, bar, item)?.is_some_and(|slot| slot.made) {
            e.destroy(item);
        }
        changed(e, bar)?;
        Ok(Value::Object(menu))
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_bar(cx.engine, cx.this)?;
        crate::system_menu::adopt(cx.engine, cx.this)
    }
}

fn state_of(engine: &Engine, bar: ObjectId) -> Option<Rc<BarState>> {
    engine.with::<MenuBar, _>(bar, |b| b.state.clone()).ok()
}

/// The items of a bar, in order.
fn items(engine: &Engine, bar: ObjectId) -> Vec<ObjectId> {
    each(engine, bar).collect()
}

/// The items of a bar, in order, one after the other and without a copy
/// of the list, for what runs each time an item comes or goes. Each step
/// finds the items as they are by then.
fn each(engine: &Engine, bar: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
    let st = state_of(engine, bar);
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let item = st.as_ref()?.slots.borrow().get(at)?.item;
            at += 1;
            if engine.is_alive(item) {
                return Some(item);
            }
        }
    })
}

/// The menu `item` opens.
fn menu_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    if !is_a::<MenuBarItem>(engine, item) {
        return None;
    }
    engine
        .untrack(|| object(engine, item, MenuBarItem::MENU.index))
        .filter(|m| is_a::<Menu>(engine, *m))
}

fn is_open(engine: &Engine, menu: ObjectId) -> bool {
    engine.untrack(|| flag(engine, menu, Popup::VISIBLE.index))
}

fn declared_in(e: &Engine, bar: ObjectId) -> bool {
    state_of(e, bar).is_some_and(|s| s.declared_in.get())
}

fn init_bar(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    take_in_declared(e, bar)?;
    changed(e, bar)?;

    bind_default(e, bar, MenuBar::CONTENT_WIDTH.index, move |e| {
        Value::Real(content_size(e, bar, true))
    })?;
    bind_default(e, bar, MenuBar::CONTENT_HEIGHT.index, move |e| {
        Value::Real(content_size(e, bar, false))
    })?;
    e.bind_initial(bar, Control::IMPLICIT_CONTENT_WIDTH.index, move |e| {
        Value::Real(num(e, bar, MenuBar::CONTENT_WIDTH.index))
    })?;
    e.bind_initial(bar, Control::IMPLICIT_CONTENT_HEIGHT.index, move |e| {
        Value::Real(num(e, bar, MenuBar::CONTENT_HEIGHT.index))
    })?;
    // The bar that takes the keys shows where they are: an item is
    // highlighted while the bar has the keyboard and no menu is open.
    e.watch(bar, Item::ACTIVE_FOCUS.index, move |e, v| {
        if !has_menubar_keys(e, bar) || open_one(e, bar).is_some() {
            return;
        }
        let Some(st) = state_of(e, bar) else {
            return;
        };
        if v.to_boolean() {
            if st.current.get().is_none() {
                let keys = keyed_items(e, bar);
                let back = st.last.get().filter(|i| keys.contains(i));
                set_current(e, bar, back.or_else(|| keys.first().copied()));
            }
        } else {
            set_current(e, bar, None);
        }
    })?;
    taking::accept(e, bar, "menu bar", take_child);
    Ok(())
}

/// A menu bar item that becomes a child of the bar is its last item;
/// anything else is only a child (measured on Qt 6.12.1).
fn take_child(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let known = st.slots.borrow().iter().any(|s| s.item == item);
    if known || st.making.get() || !is_a::<MenuBarItem>(e, item) {
        return Ok(());
    }
    join(e, bar, item, None, false)?;
    changed(e, bar)
}

/// Takes in what was declared in the bar, once: when the bar is complete,
/// or before that when a method changes its items (called from what its
/// children run as they complete, such as an `Instantiator`'s
/// `onObjectAdded`). On qml6 the declared menus are the bar's from the
/// start, so the index such a method is given counts them.
/// It says whether this was the time it ran.
fn take_in_declared(e: &Engine, bar: ObjectId) -> Result<bool, EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(false);
    };
    if st.declared_in.replace(true) {
        return Ok(false);
    }
    let listed = |prop| match e.untrack(|| e.read(bar, prop)) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let declared = listed(BAR.content_data);
    let menus = listed(MenuBar::MENUS.index);
    // Both lists are written anew from the items once those are known.
    e.list_clear(bar, BAR.content_data)?;
    host_complete(e, bar, BAR)?;
    for child in declared.into_iter().chain(menus) {
        if e.is_alive(child) {
            e.warn_if_inside(child, take_in(e, bar, child, None))?;
        }
    }
    Ok(true)
}

/// [`take_in_declared`] for a method, which publishes what was taken in
/// even when the method itself then changes nothing.
fn declared_first(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    if take_in_declared(e, bar)? {
        changed(e, bar)?;
    }
    Ok(())
}

/// Makes `obj` an item of the bar, the `at`-th or the last: a
/// `MenuBarItem` as it is, a menu as an item made for it. Any other item
/// has no place in a bar (as on Qt 6.11.2), and what is no item is only
/// kept.
fn take_in(e: &Engine, bar: ObjectId, obj: ObjectId, at: Option<usize>) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    if is_a::<MenuBarItem>(e, obj) {
        return join(e, bar, obj, at, false);
    }
    if is_a::<Menu>(e, obj) {
        let known = each(e, bar).find(|i| menu_of(e, *i) == Some(obj));
        if let Some(item) = known {
            return join(e, bar, item, at, false);
        }
        let item = make_item(e, bar, &st)?;
        if is_a::<MenuBarItem>(e, item) {
            e.write(
                item,
                MenuBarItem::MENU.index,
                Value::Object(obj),
                WriteKind::Imperative,
            )?;
        }
        // A MenuBarItem names its menu itself; another button from the
        // delegate is bound to the title.
        if !is_a::<MenuBarItem>(e, item) {
            e.bind(item, AbstractButton::TEXT.index, move |e| {
                if e.is_alive(obj) {
                    e.read(obj, Menu::TITLE.index)
                } else {
                    e.untrack(|| e.read(item, AbstractButton::TEXT.index))
                }
            })?;
        }
        return join(e, bar, item, at, true);
    }
    if !is_item(e, obj) && !st.others.borrow().contains(&obj) {
        st.others.borrow_mut().push(obj);
    }
    Ok(())
}

/// An item from the bar's `delegate`, or a plain `MenuBarItem` if that
/// makes none.
fn make_item(e: &Engine, bar: ObjectId, st: &BarState) -> Result<ObjectId, EngineError> {
    if let Some(d) = e.untrack(|| object(e, bar, MenuBar::DELEGATE.index)) {
        st.making.set(true);
        let made = e.component_create(d, Some(bar), Vec::new());
        st.making.set(false);
        match made {
            Ok(item) if is_item(e, item) => return Ok(item),
            Ok(other) => {
                e.destroy(other);
            }
            // Its tree is going, and so is the need for a plain one.
            Err(err @ EngineError::InvalidContext) => return Err(err),
            Err(err) => check(e, "delegate", Err(err)),
        }
    }
    let item = e.create_native_incomplete(MenuBarItem::default(), Some(bar))?;
    e.complete(item)?;
    Ok(item)
}

/// Takes `item` into the bar as its `at`-th item, or its last. An item
/// that is in the bar already moves there.
fn join(
    e: &Engine,
    bar: ObjectId,
    item: ObjectId,
    at: Option<usize>,
    made: bool,
) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    {
        let mut slots = st.slots.borrow_mut();
        if let Some(from) = slots.iter().position(|s| s.item == item) {
            if let Some(to) = at {
                let slot = slots.remove(from);
                let to = to.min(slots.len());
                slots.insert(to, slot);
            }
            return Ok(());
        }
    }
    // Refused before it is one of the items, which tell the lists and
    // `count` what the bar holds.
    if popup::is_inside(e, bar, item) {
        return Err(EngineError::InsideItself);
    }
    let mut slot = Slot {
        item,
        made,
        conns: Vec::new(),
        menu: None,
    };
    if is_a::<MenuBarItem>(e, item) {
        set_computed(e, item, MenuBarItem::MENU_BAR.index, Value::Object(bar))?;
        slot.conns = vec![
            e.connect_by_name(item, "triggered", move |e, _| {
                check(e, "menu bar", item_triggered(e, bar, item));
            })?,
            e.connect_by_name(item, "hoveredChanged", move |e, _| {
                check(e, "menu bar", item_hovered(e, bar, item));
            })?,
            e.connect_by_name(item, "menuChanged", move |e, _| {
                let r = wire(e, bar, item).and_then(|()| sync_menus(e, bar));
                check(e, "menu bar", r);
            })?,
        ];
    }
    {
        let mut slots = st.slots.borrow_mut();
        let at = at.map_or(slots.len(), |i| i.min(slots.len()));
        slots.insert(at, slot);
    }
    st.watched.watch(e, bar, item, "menu bar", |e, bar, item| {
        leave(e, bar, item)?;
        changed(e, bar)
    })?;
    wire(e, bar, item)
}

/// Makes the menu `item` has now the one the bar opens for it. `menus` is
/// brought in step after it ([`sync_menus`]).
fn wire(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let menu = menu_of(e, item);
    let old = {
        let mut slots = st.slots.borrow_mut();
        let Some(slot) = slots.iter_mut().find(|s| s.item == item) else {
            return Ok(());
        };
        if slot.menu.as_ref().map(|(m, _)| *m) == menu {
            return Ok(());
        }
        slot.menu.take()
    };
    if let Some((_, conns)) = old {
        for c in conns {
            e.disconnect(c);
        }
    }
    if let Some(menu) = menu {
        // A menu of a bar is placed from its item.
        e.write(
            menu,
            Popup::PARENT.index,
            Value::Object(item),
            WriteKind::Imperative,
        )?;
        let policy = Popup::CLOSE_POLICY.index;
        if is_unset(e, menu, policy) {
            crate::util::set_derived(e, menu, policy, Value::Int(BAR_MENU_POLICY))?;
        }
        let conns = vec![
            e.connect_by_name(menu, "aboutToShow", move |e, _| {
                if e.is_alive(item) {
                    set_current(e, bar, Some(item));
                }
            })?,
            e.connect_by_name(menu, "closed", move |e, _| menu_closed(e, bar, item))?,
        ];
        if let Some(slot) = st.slots.borrow_mut().iter_mut().find(|s| s.item == item) {
            slot.menu = Some((menu, conns));
        }
    }
    Ok(())
}

/// Takes `item` out of the bar: it is no child of it any more. None if
/// it was not in the bar.
fn leave(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<Option<Slot>, EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(None);
    };
    let mut slot = {
        let mut slots = st.slots.borrow_mut();
        match slots.iter().position(|s| s.item == item) {
            Some(i) => slots.remove(i),
            None => return Ok(None),
        }
    };
    for c in slot.conns.drain(..) {
        e.disconnect(c);
    }
    st.watched.unwatch(e, item);
    if let Some((menu, conns)) = slot.menu.take() {
        for c in conns {
            e.disconnect(c);
        }
        if e.is_alive(menu) && is_open(e, menu) {
            popup::close(e, menu)?;
        }
    }
    if st.current.get() == Some(item) {
        st.current.set(None);
    }
    if !e.is_alive(item) {
        return Ok(Some(slot));
    }
    set_parent_item(e, item, None)?;
    if is_a::<MenuBarItem>(e, item) {
        set_computed(e, item, MenuBarItem::MENU_BAR.index, Value::Null)?;
        crate::util::set_derived(e, item, MenuBarItem::HIGHLIGHTED.index, Value::Bool(false))?;
    }
    Ok(Some(slot))
}

/// `addItem`, `addMenu` and their `insert` forms.
fn add(
    e: &Engine,
    bar: ObjectId,
    obj: Option<ObjectId>,
    at: Option<usize>,
    menu: bool,
) -> Result<(), EngineError> {
    let Some(obj) = obj.filter(|o| e.is_alive(*o)) else {
        return Ok(());
    };
    let fits = if menu {
        is_a::<Menu>(e, obj)
    } else {
        is_a::<MenuBarItem>(e, obj)
    };
    if !fits {
        return Ok(());
    }
    declared_first(e, bar)?;
    let taken = take_in(e, bar, obj, at);
    if taken.is_err() {
        return e.warn_if_inside(obj, taken);
    }
    changed(e, bar)
}

/// Brings `menus` in step with the items.
fn sync_menus(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let change = {
        let slots = st.slots.borrow();
        let menus = slots
            .iter()
            .filter(|s| e.is_alive(s.item))
            .filter_map(|s| s.menu.as_ref().map(|(menu, _)| *menu))
            .filter(|m| e.is_alive(*m));
        e.list_difference(bar, MenuBar::MENUS.index, menus)
    };
    change.map_or(Ok(()), |c| e.list_splice(bar, MenuBar::MENUS.index, &c))
}

/// The items of the bar changed: their number, the lists that name them
/// and the order they stand in.
fn changed(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    st.slots.borrow_mut().retain(|s| e.is_alive(s.item));
    st.others.borrow_mut().retain(|o| e.is_alive(*o));
    if let Some(ci) = e.untrack(|| object(e, bar, BAR.content_item)) {
        put_in_order(e, bar, ci)?;
    }

    let (count, children, data) = {
        let (slots, others) = (st.slots.borrow(), st.others.borrow());
        let items = slots.iter().map(|s| s.item);
        (
            slots.len() as i32,
            e.list_difference(bar, BAR.content_children, items.clone()),
            e.list_difference(bar, BAR.content_data, items.chain(others.iter().copied())),
        )
    };
    // Told of in this order, and the first handler finds all of them
    // changed (qml6).
    e.batch(|| {
        set_computed(e, bar, MenuBar::COUNT.index, Value::Int(count))?;
        for (prop, change) in [(BAR.content_children, children), (BAR.content_data, data)] {
            if let Some(change) = change {
                e.list_splice(bar, prop, &change)?;
            }
        }
        sync_menus(e, bar)
    })
}

/// Makes the items children of `ci` in their order. The row shows its
/// children in theirs, and a child only ever goes to the end: the items
/// from the first that is not where it belongs all go again.
fn put_in_order(e: &Engine, bar: ObjectId, ci: ObjectId) -> Result<(), EngineError> {
    let kept = match e.untrack(|| e.read(ci, Item::CHILDREN.index)) {
        Value::List(l) => {
            let mut children = l.iter().filter_map(Value::as_object);
            each(e, bar)
                .take_while(|item| children.any(|c| c == *item))
                .count()
        }
        _ => 0,
    };
    let again: Vec<ObjectId> = each(e, bar).skip(kept).collect();
    if again.is_empty() {
        return Ok(());
    }
    e.batch(|| {
        for item in &again {
            if e.untrack(|| e.visual_parent(*item)) == Some(ci) {
                set_parent_item(e, *item, None)?;
            }
        }
        for item in &again {
            e.warn_if_inside(*item, set_parent_item(e, *item, Some(ci)))?;
        }
        Ok(())
    })
}

// ------------------------------------------------------ the current item

/// Makes `item` the highlighted one, or none.
fn set_current(e: &Engine, bar: ObjectId, item: Option<ObjectId>) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    st.current.set(item);
    if item.is_some() {
        st.last.set(item);
    }
    for i in each(e, bar) {
        if is_a::<MenuBarItem>(e, i) {
            let on = Value::Bool(Some(i) == item);
            let r = crate::util::set_derived(e, i, MenuBarItem::HIGHLIGHTED.index, on);
            check(e, "highlighted", r);
        }
    }
}

/// The menu of the bar that is open, and its item.
fn open_one(e: &Engine, bar: ObjectId) -> Option<(ObjectId, ObjectId)> {
    each(e, bar).find_map(|i| menu_of(e, i).filter(|m| is_open(e, *m)).map(|m| (i, m)))
}

/// Closes a menu as the bar's own doing: its item stays what it is.
fn close_quietly(e: &Engine, st: &BarState, menu: ObjectId) -> Result<(), EngineError> {
    let before = st.switching.replace(true);
    let closed = popup::close(e, menu);
    st.switching.set(before);
    closed
}

/// Opens the menu of `item` under it.
fn open_under(e: &Engine, item: ObjectId, menu: ObjectId) -> Result<(), EngineError> {
    let below = e.untrack(|| num(e, item, Item::HEIGHT.index));
    popup::move_to(e, menu, 0.0, below)?;
    popup::open(e, menu)
}

/// A menu of the bar closed. When the user turned away from it (Escape,
/// a press beside it, an item chosen) its item is no longer the current
/// one, wherever the pointer is. A bar that takes the keys and has the
/// keyboard back keeps it highlighted: the keys go on from there.
fn menu_closed(e: &Engine, bar: ObjectId, item: ObjectId) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    let keyed = has_menubar_keys(e, bar)
        && e.untrack(|| flag(e, bar, Item::ACTIVE_FOCUS.index))
        && keyed_items(e, bar).contains(&item);
    if !st.switching.get() && !keyed && st.current.get() == Some(item) {
        set_current(e, bar, None);
    }
}

/// The item was chosen: its menu opens, or closes if it is open.
fn item_triggered(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    set_current(e, bar, Some(item));
    let Some(menu) = menu_of(e, item) else {
        return Ok(());
    };
    if is_open(e, menu) {
        close_quietly(e, &st, menu)?;
        // The item that sent its menu away has the keyboard.
        if e.is_alive(item) {
            force_active_focus(e, item, FocusReason::Mouse);
        }
        return Ok(());
    }
    if let Some((_, other)) = open_one(e, bar) {
        close_quietly(e, &st, other)?;
    }
    open_under(e, item, menu)
}

/// The pointer came over an item, or left it. Over an item while another
/// item's menu is open, the open menu becomes this item's.
fn item_hovered(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let over = e.untrack(|| flag(e, item, Control::HOVERED.index));
    let menu = menu_of(e, item);
    if !over {
        // The item of an open menu stays highlighted, and so does the
        // keyboard's: the keys go on from it.
        let keyed =
            has_menubar_keys(e, bar) && e.untrack(|| flag(e, bar, Item::ACTIVE_FOCUS.index));
        if st.current.get() == Some(item) && !keyed && !menu.is_some_and(|m| is_open(e, m)) {
            set_current(e, bar, None);
        }
        return Ok(());
    }
    if !can_highlight(e, item) {
        return Ok(());
    }
    match open_one(e, bar) {
        Some((other, open)) if other != item => {
            close_quietly(e, &st, open)?;
            set_current(e, bar, Some(item));
            match menu {
                Some(menu) => open_under(e, item, menu),
                None => Ok(()),
            }
        }
        _ => {
            set_current(e, bar, Some(item));
            Ok(())
        }
    }
}

// ----------------------------------------------------------------- keys

/// An arrow key that an open menu has no use for goes to the bar the
/// menu is in: the menu closes and the next one of the bar opens, or the
/// one before, around the ends. `menu` is the menu the bar opened. False
/// if it is in no bar, or the bar has no other menu.
pub(crate) fn step(e: &Engine, menu: ObjectId, forward: bool) -> bool {
    let Some(item) = e
        .untrack(|| object(e, menu, Popup::PARENT.index))
        .filter(|i| menu_of(e, *i) == Some(menu))
    else {
        return false;
    };
    let Some(bar) = e
        .untrack(|| object(e, item, MenuBarItem::MENU_BAR.index))
        .filter(|b| is_a::<MenuBar>(e, *b))
    else {
        return false;
    };
    let Some(st) = state_of(e, bar) else {
        return false;
    };
    let items = items(e, bar);
    let Some(from) = items.iter().position(|i| *i == item) else {
        return false;
    };
    let n = items.len();
    let next = (1..n)
        .map(|k| {
            if forward {
                (from + k) % n
            } else {
                (from + n - k) % n
            }
        })
        .map(|i| items[i])
        .find_map(|i| {
            menu_of(e, i)
                .filter(|_| can_highlight(e, i))
                .map(|m| (i, m))
        });
    let Some((to, to_menu)) = next else {
        return false;
    };
    let moved = close_quietly(e, &st, menu).and_then(|()| {
        set_current(e, bar, Some(to));
        open_under(e, to, to_menu)
    });
    // A menu that did not open is not entered: its keys would move a
    // highlight nobody sees.
    let opened = moved.is_ok();
    check(e, "menu bar", moved);
    if opened && has_menubar_keys(e, bar) {
        crate::menu::enter(e, to_menu, false);
    }
    true
}

fn has_menubar_keys(e: &Engine, bar: ObjectId) -> bool {
    e.untrack(|| flag(e, bar, MenuBar::MENUBAR_KEYS.index))
}

/// Whether the keys and the pointer can highlight `item`: one that is
/// disabled or not shown is passed over (WAI-ARIA's menubar pattern).
fn can_highlight(e: &Engine, item: ObjectId) -> bool {
    takes_input(e, item) && e.untrack(|| flag(e, item, Item::VISIBLE.index))
}

/// The items of a bar the keyboard can highlight.
fn keyed_items(e: &Engine, bar: ObjectId) -> Vec<ObjectId> {
    items(e, bar)
        .into_iter()
        .filter(|i| is_a::<MenuBarItem>(e, *i) && can_highlight(e, *i))
        .collect()
}

/// A key pressed on a bar that has the keyboard (`menubarKeys`).
fn key_press(e: &Engine, bar: ObjectId, ev: &KeyEvent) -> bool {
    // A modified key is another command, a shortcut's or the parent's
    // (as Tab with one is, keys/dispatch.rs `tab_direction`).
    if !has_menubar_keys(e, bar)
        || ev
            .modifiers
            .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
    {
        return false;
    }
    let Some(st) = state_of(e, bar) else {
        return false;
    };
    let keys = keyed_items(e, bar);
    let n = keys.len();
    if n == 0 {
        return false;
    }
    let from = st
        .current
        .get()
        .and_then(|c| keys.iter().position(|i| *i == c));
    let mirrored = e.untrack(|| flag(e, bar, Control::MIRRORED.index));
    let (next, back) = if mirrored {
        (key::LEFT, key::RIGHT)
    } else {
        (key::RIGHT, key::LEFT)
    };
    let to = match ev.key {
        k if k == next => Some(from.map_or(0, |f| (f + 1) % n)),
        k if k == back => Some(from.map_or(n - 1, |f| (f + n - 1) % n)),
        key::HOME => Some(0),
        key::END => Some(n - 1),
        _ => None,
    };
    if let Some(to) = to {
        set_current(e, bar, Some(keys[to]));
        return true;
    }
    let last = match ev.key {
        key::DOWN | key::RETURN | key::ENTER | key::SPACE => false,
        key::UP => true,
        _ => return false,
    };
    let Some(item) = from.map(|f| keys[f]) else {
        return false;
    };
    let Some(menu) = menu_of(e, item) else {
        return false;
    };
    let opened = open_under(e, item, menu);
    let ok = opened.is_ok();
    check(e, "menu bar", opened);
    if ok {
        crate::menu::enter(e, menu, last);
    }
    true
}

pub(crate) fn register(engine: &Engine) {
    // The keyboard an item has is the bar's (`activeFocus` of both, on
    // Qt 6.11.2).
    register_focus_scope(engine, MetaRef::Static(MenuBar::static_meta()));
    register_key_item(
        engine,
        MetaRef::Static(MenuBar::static_meta()),
        KeyItem {
            shortcut_override: no_key,
            press: key_press,
            release: no_key,
        },
    );
}
