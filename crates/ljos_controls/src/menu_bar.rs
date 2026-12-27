//! `MenuBar` and `MenuBarItem` (QtQuick.Templates).
//!
//! A menu bar is a `Container` of buttons, one for each of its menus. What
//! is declared in it becomes one of them: a `Menu` as an item made from the
//! bar's `delegate`, a `MenuBarItem` as it is. One item at most is the
//! bar's highlighted one: the item under the pointer, or the item whose
//! menu is open. `currentIndex`, which the bar has from its container, is
//! another matter: neither moves the other (qml6).
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-menubar.html and
//! `-menubaritem.html`. When a menu opens and closes, which item is
//! highlighted, where the keyboard is and what the arrow keys do were
//! read off a running Qt 6.11.2; `features/controls/menu-bar.feature`
//! and `menu-bar-item.feature` pin them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ljos_engine::{
    ConnectionId, Cx, Engine, EngineError, LjosList, LjosObject, LjosType, MetaRef, ObjectId,
    Value, WriteKind, ljos_impl,
};
use ljos_quick::focus::{FocusReason, force_active_focus, register_focus_scope};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::{Item, ItemView, KeyEvent, Modifiers, is_item, set_parent_item};

use crate::button::{AbstractButton, held_by_pointer};
use crate::container::{self, Change, Container};
use crate::control::{Control, focus_policy, no_key, takes_input};
use crate::menu::Menu;
use crate::popup::{self, Popup, close_policy};
use crate::rows;
use crate::util::{check, flag, is_a, is_unset, num, object, set_computed};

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
    #[ljos(notify, readonly, object = "MenuBar")]
    pub menu_bar: Option<ObjectId>,
    /// The menu the item opens.
    #[ljos(notify, object = "Menu")]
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

/// What a bar put on an item of it.
#[derive(Debug)]
struct Slot {
    /// The bar made the item, for a menu.
    made: bool,
    /// What the bar listens to on the item.
    conns: Vec<ConnectionId>,
    /// The menu the bar took for the item's, and what it listens to on it.
    menu: Option<(ObjectId, Vec<ConnectionId>)>,
}

/// What a bar remembers that QML does not see, beside what its container
/// does.
#[derive(Debug, Default)]
pub(crate) struct BarState {
    slots: RefCell<HashMap<ObjectId, Slot>>,
    /// The bar is making an item, which it puts in itself.
    making: Cell<bool>,
    /// The items it made that are none of its items yet: more than one
    /// while what hears of the first adds another menu.
    made: RefCell<Vec<ObjectId>>,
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
    extends = Container,
    default = "contentData"
)]
pub struct MenuBar {
    #[ljos(base)]
    pub container: Container,
    /// What the item of a menu is made from.
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    /// The menus of the items, in the order of the bar.
    #[ljos(notify, list, append = menus_append, holds = "Menu")]
    pub menus: LjosList,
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

/// What the bar's items ask for together along one axis (tracked): their
/// implicit widths one beside the other with the bar's spacing between, or
/// the highest implicit height. The content item only places them, so what
/// it asks for itself is not counted (qml6). None for a container that is
/// no menu bar.
pub(crate) fn content_size(engine: &Engine, bar: ObjectId, horizontal: bool) -> Option<f64> {
    if !is_bar(engine, bar) {
        return None;
    }
    let _ = engine.read(bar, Container::COUNT.index);
    Some(if horizontal {
        let (count, widths) = container::each(engine, bar).fold((0_usize, 0.0), |(n, sum), i| {
            (n + 1, sum + num(engine, i, Item::IMPLICIT_WIDTH.index))
        });
        widths + count.saturating_sub(1) as f64 * num(engine, bar, Control::SPACING.index)
    } else {
        container::each(engine, bar)
            .map(|i| num(engine, i, Item::IMPLICIT_HEIGHT.index))
            .fold(0.0, f64::max)
    })
}

impl Default for MenuBar {
    fn default() -> Self {
        Self {
            container: Container {
                control: Control {
                    // `Qt.ClickFocus`.
                    focus_policy: focus_policy::CLICK,
                    ..Control::default()
                },
                ..Container::default()
            },
            delegate: None,
            menus: LjosList::default(),
            menubar_keys: false,
            state: Rc::default(),
        }
    }
}

fn menus_append(cx: &Cx, menu: ObjectId) -> Result<(), EngineError> {
    let (e, bar) = (cx.engine, cx.this);
    if !container::is_begun(e, bar) {
        // Taken in with what is declared in the bar.
        return e.list_push(bar, MenuBar::MENUS.index, menu);
    }
    add_menu(e, bar, Some(menu), None)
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
    #[ljos(invokable, reads_only, name = "menuAt")]
    fn menu_at(cx: &Cx, index: Value) -> Value {
        let e = cx.engine;
        or_null(
            index_arg(&index)
                .and_then(|i| container::each(e, cx.this).nth(i))
                .and_then(|item| menu_of(e, item)),
        )
    }

    #[ljos(invokable, name = "addMenu")]
    fn add_menu(cx: &Cx, menu: Option<ObjectId>) -> Result<(), EngineError> {
        add_menu(cx.engine, cx.this, menu, None)
    }

    #[ljos(invokable, name = "insertMenu")]
    fn insert_menu(cx: &Cx, index: Value, menu: Option<ObjectId>) -> Result<(), EngineError> {
        add_menu(cx.engine, cx.this, menu, index_arg(&index))
    }

    /// Takes the menu out of the bar and destroys it, with its item.
    #[ljos(invokable, name = "removeMenu")]
    fn remove_menu(cx: &Cx, menu: Option<ObjectId>) -> Result<(), EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        let Some(menu) = menu else {
            return Ok(());
        };
        container::begin(e, bar)?;
        let at = container::each(e, bar).position(|i| menu_of(e, i) == Some(menu));
        if let Some(at) = at {
            take_with_menu(e, bar, at)?;
            e.destroy(menu);
        }
        Ok(())
    }

    /// Takes the menu at `index` out of the bar and returns it. The item
    /// the bar made for it is destroyed.
    #[ljos(invokable, name = "takeMenu")]
    fn take_menu(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        container::begin(e, bar)?;
        let place = index_arg(&index).and_then(|at| {
            let menu = menu_of(e, container::each(e, bar).nth(at)?)?;
            Some((at, menu))
        });
        let Some((at, menu)) = place else {
            return Ok(Value::Null);
        };
        take_with_menu(e, bar, at)?;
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

/// Whether the container is a menu bar.
pub(crate) fn is_bar(engine: &Engine, me: ObjectId) -> bool {
    is_a::<MenuBar>(engine, me)
}

/// Whether the container is a bar that is making an item.
pub(crate) fn is_making(engine: &Engine, me: ObjectId) -> bool {
    state_of(engine, me).is_some_and(|st| st.making.get())
}

/// Whether `item` has a place in the bar: a `MenuBarItem`, or what the
/// bar's delegate made for a menu.
pub(crate) fn holds(engine: &Engine, bar: ObjectId, item: ObjectId) -> bool {
    is_a::<MenuBarItem>(engine, item)
        || state_of(engine, bar).is_some_and(|st| st.made.borrow().contains(&item))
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

fn init_bar(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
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
                highlight(e, bar, back.or_else(|| keys.first().copied()));
            }
        } else {
            highlight(e, bar, None);
        }
    })?;
    Ok(())
}

/// The menus given to the bar's `menus` before it took in what was
/// declared in it. None for a container that is no menu bar.
pub(crate) fn declared_menus(e: &Engine, bar: ObjectId) -> Vec<ObjectId> {
    if !is_bar(e, bar) {
        return Vec::new();
    }
    match e.untrack(|| e.read(bar, MenuBar::MENUS.index)) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    }
}

/// The item of `menu` in the bar.
fn item_of(e: &Engine, bar: ObjectId, menu: ObjectId) -> Option<ObjectId> {
    container::each(e, bar).find(|i| menu_of(e, *i) == Some(menu))
}

/// What stands for `obj` among the items: for a menu given to a menu bar
/// the item it has there, or one made for it now, and else `obj` itself.
pub(crate) fn item_for(e: &Engine, bar: ObjectId, obj: ObjectId) -> Result<ObjectId, EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(obj);
    };
    if !is_a::<Menu>(e, obj) {
        return Ok(obj);
    }
    if let Some(item) = item_of(e, bar, obj) {
        return Ok(item);
    }
    let item = make_item(e, bar, &st)?;
    st.made.borrow_mut().push(item);
    let named = if is_a::<MenuBarItem>(e, item) {
        e.write(
            item,
            MenuBarItem::MENU.index,
            Value::Object(obj),
            WriteKind::Imperative,
        )
    } else {
        // A MenuBarItem names its menu itself; another button from the
        // delegate is bound to the title.
        e.bind(item, AbstractButton::TEXT.index, move |e| {
            if e.is_alive(obj) {
                e.read(obj, Menu::TITLE.index)
            } else {
                e.untrack(|| e.read(item, AbstractButton::TEXT.index))
            }
        })
    };
    match named {
        Ok(()) => Ok(item),
        Err(err) => {
            give_up(e, bar, item);
            Err(err)
        }
    }
}

/// `item` could not be made one of the items: one that the bar made for it
/// goes, as nothing else knows of it.
pub(crate) fn give_up(e: &Engine, bar: ObjectId, item: ObjectId) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    if container::each(e, bar).any(|i| i == item) {
        return;
    }
    let joined = st.slots.borrow().get(&item).is_some_and(|s| s.made);
    check(e, "menu bar", left(e, bar, item));
    if unmade(&st, item) || joined {
        let kept = e.list_remove(bar, Container::CONTENT_DATA.index, item);
        check(e, "menu bar", kept.map(drop));
        e.destroy(item);
    }
}

/// Whether the bar made `item` and has not taken it in yet, which it does
/// now, or never will.
fn unmade(st: &BarState, item: ObjectId) -> bool {
    let mut made = st.made.borrow_mut();
    let at = made.iter().position(|i| *i == item);
    at.map(|at| made.swap_remove(at)).is_some()
}

/// An item from the bar's `delegate`, or a plain `MenuBarItem` if that
/// makes none.
fn make_item(e: &Engine, bar: ObjectId, st: &BarState) -> Result<ObjectId, EngineError> {
    st.making.set(true);
    let item = item_from_delegate(e, bar);
    st.making.set(false);
    item
}

fn item_from_delegate(e: &Engine, bar: ObjectId) -> Result<ObjectId, EngineError> {
    if let Some(d) = e.untrack(|| object(e, bar, MenuBar::DELEGATE.index)) {
        match e.component_create(d, Some(bar), Vec::new()) {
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

/// The container `bar` takes `item` in. One that is no menu bar does
/// nothing more with it.
pub(crate) fn join(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    if st.slots.borrow().contains_key(&item) {
        return Ok(());
    }
    let mut conns = Vec::new();
    if is_a::<MenuBarItem>(e, item) {
        set_computed(e, item, MenuBarItem::MENU_BAR.index, Value::Object(bar))?;
        conns = vec![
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
    // One the bar made is among `made` until nothing here can fail any
    // more: that is where `give_up` looks for it.
    let slot = Slot {
        made: unmade(&st, item),
        conns,
        menu: None,
    };
    st.slots.borrow_mut().insert(item, slot);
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
        let Some(slot) = slots.get_mut(&item) else {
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
                    highlight(e, bar, Some(item));
                }
            })?,
            e.connect_by_name(menu, "closed", move |e, _| menu_closed(e, bar, item))?,
        ];
        if let Some(slot) = st.slots.borrow_mut().get_mut(&item) {
            slot.menu = Some((menu, conns));
        }
    }
    Ok(())
}

/// `item` left the container `bar`: its menu closes.
pub(crate) fn left(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let slot = st.slots.borrow_mut().remove(&item);
    let Some(slot) = slot else {
        return Ok(());
    };
    for c in slot.conns {
        e.disconnect(c);
    }
    if let Some((menu, conns)) = slot.menu {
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
    if e.is_alive(item) && is_a::<MenuBarItem>(e, item) {
        set_computed(e, item, MenuBarItem::MENU_BAR.index, Value::Null)?;
        crate::util::set_derived(e, item, MenuBarItem::HIGHLIGHTED.index, Value::Bool(false))?;
    }
    Ok(())
}

/// Takes the `at`-th item out of the bar for its menu, which is to be on
/// its own again: an item the bar made for it is destroyed.
fn take_with_menu(e: &Engine, bar: ObjectId, at: usize) -> Result<(), EngineError> {
    let made = |item: ObjectId| {
        state_of(e, bar).is_some_and(|st| st.slots.borrow().get(&item).is_some_and(|s| s.made))
    };
    let made = container::each(e, bar).nth(at).is_some_and(made);
    if let Some(item) = container::take(e, bar, at)?
        && made
    {
        e.destroy(item);
    }
    Ok(())
}

/// `addMenu`, `insertMenu` and what is pushed into `menus`.
fn add_menu(
    e: &Engine,
    bar: ObjectId,
    menu: Option<ObjectId>,
    at: Option<usize>,
) -> Result<(), EngineError> {
    let Some(menu) = menu.filter(|m| e.is_alive(*m) && is_a::<Menu>(e, *m)) else {
        return Ok(());
    };
    container::begin(e, bar)?;
    if item_of(e, bar, menu).is_some() {
        // It stays where it is (qml6): `moveItem` moves it.
        let title = e.to_js_string(&e.untrack(|| e.read(menu, Menu::TITLE.index)));
        let what = if at.is_some() { "insert" } else { "add" };
        crate::util::warn(
            e,
            format!("MenuBar: cannot {what} menu: '{title}' is already in the MenuBar."),
        );
        return Ok(());
    }
    let taken = container::take_in(e, bar, menu, at);
    if taken.is_err() {
        return e.warn_if_inside(menu, taken);
    }
    container::changed(e, bar, Change::Added)
}

/// Brings the `menus` of a menu bar in step with its items.
pub(crate) fn sync_menus(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let change = {
        let slots = st.slots.borrow();
        let menus: Vec<ObjectId> = container::each(e, bar)
            .filter_map(|i| slots.get(&i)?.menu.as_ref().map(|(menu, _)| *menu))
            .filter(|m| e.is_alive(*m))
            .collect();
        e.list_difference(bar, MenuBar::MENUS.index, menus.iter().copied())
    };
    change.map_or(Ok(()), |c| e.list_splice(bar, MenuBar::MENUS.index, &c))
}

/// Makes the items of a menu bar children of its content item in their
/// order, unless that is a view, which places them itself. The row shows
/// its children in theirs, and a child only ever goes to the end: the items
/// from the first that is not where it belongs all go again.
pub(crate) fn put_in_order(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    if !is_bar(e, bar) {
        return Ok(());
    }
    let ci = e.untrack(|| object(e, bar, Control::CONTENT_ITEM.index));
    let Some(ci) = ci.filter(|ci| is_item(e, *ci) && !is_a::<ItemView>(e, *ci)) else {
        return Ok(());
    };
    let ci = rows::home(e, ci);
    let kept = match e.untrack(|| e.read(ci, Item::CHILDREN.index)) {
        Value::List(l) => {
            let mut children = l.iter().filter_map(Value::as_object);
            container::each(e, bar)
                .take_while(|item| children.any(|c| c == *item))
                .count()
        }
        _ => 0,
    };
    let again: Vec<ObjectId> = container::each(e, bar).skip(kept).collect();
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
fn highlight(e: &Engine, bar: ObjectId, item: Option<ObjectId>) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    st.current.set(item);
    if item.is_some() {
        st.last.set(item);
    }
    for i in container::each(e, bar) {
        if is_a::<MenuBarItem>(e, i) {
            let on = Value::Bool(Some(i) == item);
            let r = crate::util::set_derived(e, i, MenuBarItem::HIGHLIGHTED.index, on);
            check(e, "highlighted", r);
        }
    }
}

/// The menu of the bar that is open, and its item.
fn open_one(e: &Engine, bar: ObjectId) -> Option<(ObjectId, ObjectId)> {
    container::each(e, bar).find_map(|i| menu_of(e, i).filter(|m| is_open(e, *m)).map(|m| (i, m)))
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
        highlight(e, bar, None);
    }
}

/// The item was chosen: its menu opens, or closes if it is open.
fn item_triggered(e: &Engine, bar: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    highlight(e, bar, Some(item));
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
            highlight(e, bar, None);
        }
        return Ok(());
    }
    if !can_highlight(e, item) {
        return Ok(());
    }
    match open_one(e, bar) {
        Some((other, open)) if other != item => {
            close_quietly(e, &st, open)?;
            highlight(e, bar, Some(item));
            match menu {
                Some(menu) => open_under(e, item, menu),
                None => Ok(()),
            }
        }
        _ => {
            highlight(e, bar, Some(item));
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
    let items = container::items(e, bar);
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
        highlight(e, bar, Some(to));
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
    container::items(e, bar)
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
        highlight(e, bar, Some(keys[to]));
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
