//! `Menu`, `MenuItem` and `MenuSeparator` (QtQuick.Templates).
//!
//! A menu is a popup whose content is a column of items. What is declared
//! in it becomes an item of the column: a `MenuItem` or any other item as
//! it is, an `Action` as an item made from the menu's `delegate`, and a
//! `Menu` as an item that opens it beside its parent.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-menu.html,
//! `-menuitem.html` and `-menuseparator.html`. Which key does what, what
//! a click, a hover and a sub-menu do and in which order the signals
//! come were read off a running Qt 6.11.2; `features/controls/
//! menu.feature` and `menu-pointer.feature` pin them.
//!
//! The items are the rows of `contentModel`, an `ObjectModel` the menu
//! keeps in step with them. A content item that is a view (the Basic
//! style's is a `ListView` on that model) puts each item where its row
//! is, and scrolls a menu taller than its window; under any other content
//! item the column is laid out here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_a11y::Role;
use ljos_engine::{
    Atom, ConnectionId, Cx, Engine, EngineError, LjosObject, ObjectId, OverrideContent, OverrideId,
    PropIndex, RestoreMode, Timer, Value, WriteKind, ljos_impl,
};
use ljos_quick::focus::FocusReason;
use ljos_quick::keys::key;
use ljos_quick::{
    Item, ItemView, KeyEvent, ObjectModel, Repeater, follows_implicit_size, is_item,
    object_model_changed, object_model_rows, scene_transform, set_parent_item,
};
use ljos_render::kurbo;

use crate::action::Action;
use crate::button::{AbstractButton, Icon};
use crate::containers::{Page, host_append, host_insert};
use crate::control::{Control, focus_policy, takes_input};
use crate::parts::{self, PartKind, manage_part};
use crate::popup::{self, POPUP, Popup};
use crate::rows;
use crate::taking::Watched;
use crate::util::{bind_default, check, flag, is_a, is_complete, num, object, set_computed};

/// How long the pointer rests on an item before its sub-menu opens
/// (measured on Qt 6.11.2).
const SUB_MENU_DELAY_MS: i32 = 225;

// ------------------------------------------------------------- MenuItem

/// `MenuItem`: a button that is one line of a menu.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "MenuItem", extends = AbstractButton)]
pub struct MenuItem {
    #[ljos(base)]
    pub button: AbstractButton,
    /// The item is the menu's current one.
    #[ljos(notify)]
    pub highlighted: bool,
    /// What shows that the item opens a sub-menu.
    #[ljos(notify, holds = "Item")]
    pub arrow: Option<ObjectId>,
    /// The menu the item is in.
    #[ljos(notify, readonly)]
    pub menu: Option<ObjectId>,
    /// The menu the item opens.
    #[ljos(notify, readonly)]
    pub sub_menu: Option<ObjectId>,
    /// Stored: a style may use it to line up the texts of a menu.
    #[ljos(notify)]
    pub text_padding: f64,
    #[ljos(notify, readonly)]
    pub implicit_text_padding: f64,
}

impl Default for MenuItem {
    fn default() -> Self {
        let mut button = AbstractButton::default();
        // `Qt.StrongFocus`: the current item of an open menu has the
        // keyboard.
        button.control.focus_policy = focus_policy::STRONG;
        Self {
            button,
            highlighted: false,
            arrow: None,
            menu: None,
            sub_menu: None,
            text_padding: 0.0,
            implicit_text_padding: 0.0,
        }
    }
}

#[ljos_impl]
impl MenuItem {
    /// The user chose the item.
    #[ljos(signal)]
    fn triggered();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, item) = (cx.engine, cx.this);
        manage_part(e, item, MenuItem::ARROW.index, PartKind::Free)?;
        e.connect_by_name(item, "clicked", move |e, _| {
            if !e.is_alive(item) {
                return;
            }
            // `SystemMenu.role`: what had the keyboard before the menu
            // took it, or the window, does the system's item; the item is
            // triggered only when nobody does (#1286).
            let menu = e
                .untrack(|| object(e, item, MenuItem::MENU.index))
                .filter(|m| is_a::<Menu>(e, *m));
            let focus = menu.and_then(|m| popup::content_keyboard(e, m));
            let window = crate::window::enclosing_window(e, item);
            if crate::system_menu::perform_role(e, item, focus, window) {
                if let Some(menu) = menu {
                    check(e, "menu", close_chain(e, menu));
                }
                return;
            }
            check(e, "triggered", e.emit_by_name(item, "triggered", &[]));
        })?;
        Ok(())
    }
}

// -------------------------------------------------------- MenuSeparator

/// `MenuSeparator`: a line between two groups of items.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "MenuSeparator", extends = Control)]
pub struct MenuSeparator {
    #[ljos(base)]
    pub control: Control,
}

// ----------------------------------------------------------------- Menu

/// An item of a menu and what the menu put on it.
#[derive(Debug)]
struct Entry {
    item: ObjectId,
    /// The action or the menu the menu made the item for.
    made_for: Option<ObjectId>,
    /// What the menu listens to on the item.
    conns: Vec<ConnectionId>,
    /// Where the menu holds the item's position while it lays the column
    /// out itself, and its width unless the author gave it one.
    place: Option<(OverrideId, OverrideId)>,
    width: Option<OverrideId>,
}

/// What a menu remembers that QML does not see.
#[derive(Debug, Default)]
pub(crate) struct MenuState {
    entries: RefCell<Vec<Entry>>,
    /// The menu this one is a sub-menu of.
    parent_menu: Cell<Option<ObjectId>>,
    /// The sub-menu that is open beside this menu.
    open_sub: Cell<Option<ObjectId>>,
    /// The timer of the sub-menu the pointer rests on, and its item.
    timer: Cell<Option<ObjectId>>,
    waiting_for: Cell<Option<ObjectId>>,
    /// The menu is making an item from its delegate, which appends it.
    making: Cell<bool>,
    watched: Rc<Watched>,
    /// The repeaters whose items are items of the menu.
    repeaters: RefCell<Vec<ObjectId>>,
    /// The `ObjectModel` that `contentModel` reads.
    model: Cell<Option<ObjectId>>,
    /// What is declared in the menu was taken in, which happens once: a
    /// declared child taken out again stays out.
    declared_in: Cell<bool>,
    /// The delegate as it stood when the first declared child came, which
    /// makes the items of the declared actions and menus.
    declared_delegate: Cell<Option<Option<ObjectId>>>,
    /// The content item the rows were last laid out in.
    laid_in: Cell<Option<ObjectId>>,
}

/// `Menu`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "Menu", extends = Popup)]
pub struct Menu {
    #[ljos(base)]
    pub popup: Popup,
    #[ljos(notify)]
    pub title: Atom,
    #[ljos(notify, readonly)]
    pub count: i32,
    /// Whether a sub-menu opens beside its parent (true) or in its place.
    #[ljos(notify)]
    pub cascade: bool,
    /// How far a sub-menu that cascades lies over its parent.
    #[ljos(notify)]
    pub overlap: f64,
    /// What an item for an `Action` or a `Menu` is made from.
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    #[ljos(notify)]
    pub current_index: i32,
    #[ljos(group)]
    pub icon: Icon,
    /// The items as a model: an `ObjectModel`, for a view to show.
    #[ljos(notify, readonly)]
    pub content_model: Value,
    #[ljos(skip)]
    pub(crate) state: Rc<MenuState>,
}

impl Default for Menu {
    fn default() -> Self {
        // A menu takes the keyboard when it opens.
        let popup = Popup {
            focus: true,
            ..Popup::default()
        };
        Self {
            popup,
            title: Atom::EMPTY,
            count: 0,
            // Qt asks the platform; a desktop says yes.
            cascade: true,
            overlap: 0.0,
            delegate: None,
            current_index: -1,
            icon: Icon::default(),
            content_model: Value::Null,
            state: Rc::default(),
        }
    }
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
impl Menu {
    #[ljos(invokable, name = "itemAt")]
    fn item_at(cx: &Cx, index: Value) -> Value {
        or_null(index_arg(&index).and_then(|i| each(cx.engine, cx.this).nth(i)))
    }

    #[ljos(invokable, name = "addItem")]
    fn add_item(cx: &Cx, item: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, item, None, Kind::Item)
    }

    #[ljos(invokable, name = "insertItem")]
    fn insert_item(cx: &Cx, index: Value, item: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, item, index_arg(&index), Kind::Item)
    }

    #[ljos(invokable, name = "moveItem")]
    fn move_item(cx: &Cx, from: Value, to: Value) -> Result<(), EngineError> {
        let (e, menu) = (cx.engine, cx.this);
        declared_first(e, menu)?;
        let (Some(st), Some(from), Some(to)) =
            (state_of(e, menu), index_arg(&from), index_arg(&to))
        else {
            return Ok(());
        };
        {
            let mut entries = st.entries.borrow_mut();
            if from >= entries.len() || to >= entries.len() || from == to {
                return Ok(());
            }
            let entry = entries.remove(from);
            entries.insert(to, entry);
        }
        changed(e, menu)
    }

    /// Takes the item out of the menu and destroys it.
    #[ljos(invokable, name = "removeItem")]
    fn remove_item(cx: &Cx, item: Option<ObjectId>) -> Result<(), EngineError> {
        let (e, menu) = (cx.engine, cx.this);
        let Some(item) = item else {
            return Ok(());
        };
        declared_first(e, menu)?;
        if leave(e, menu, item)?.is_some() {
            e.destroy(item);
            changed(e, menu)?;
        }
        Ok(())
    }

    /// Takes the item at `index` out of the menu and returns it.
    #[ljos(invokable, name = "takeItem")]
    fn take_item(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        take(cx.engine, cx.this, index_arg(&index), Kind::Item)
    }

    #[ljos(invokable, name = "menuAt")]
    fn menu_at(cx: &Cx, index: Value) -> Value {
        let e = cx.engine;
        or_null(
            index_arg(&index)
                .and_then(|i| each(e, cx.this).nth(i))
                .and_then(|item| sub_menu_of(e, item)),
        )
    }

    #[ljos(invokable, name = "addMenu")]
    fn add_menu(cx: &Cx, menu: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, menu, None, Kind::Menu)
    }

    #[ljos(invokable, name = "insertMenu")]
    fn insert_menu(cx: &Cx, index: Value, menu: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, menu, index_arg(&index), Kind::Menu)
    }

    #[ljos(invokable, name = "removeMenu")]
    fn remove_menu(cx: &Cx, menu: Option<ObjectId>) -> Result<(), EngineError> {
        remove_made(cx.engine, cx.this, menu, Kind::Menu)
    }

    #[ljos(invokable, name = "takeMenu")]
    fn take_menu(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        take(cx.engine, cx.this, index_arg(&index), Kind::Menu)
    }

    #[ljos(invokable, name = "actionAt")]
    fn action_at(cx: &Cx, index: Value) -> Value {
        let e = cx.engine;
        or_null(
            index_arg(&index)
                .and_then(|i| each(e, cx.this).nth(i))
                .and_then(|item| action_of(e, item)),
        )
    }

    #[ljos(invokable, name = "addAction")]
    fn add_action(cx: &Cx, action: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, action, None, Kind::Action)
    }

    #[ljos(invokable, name = "insertAction")]
    fn insert_action(cx: &Cx, index: Value, action: Option<ObjectId>) -> Result<(), EngineError> {
        add(cx.engine, cx.this, action, index_arg(&index), Kind::Action)
    }

    #[ljos(invokable, name = "removeAction")]
    fn remove_action(cx: &Cx, action: Option<ObjectId>) -> Result<(), EngineError> {
        remove_made(cx.engine, cx.this, action, Kind::Action)
    }

    #[ljos(invokable, name = "takeAction")]
    fn take_action(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        take(cx.engine, cx.this, index_arg(&index), Kind::Action)
    }

    /// Opens the menu: `popup([parent,] [x, y | point,] [item])`. Without
    /// a position it opens where the pointer last was; with an item, so
    /// that the item is there and current.
    #[ljos(invokable)]
    fn popup(cx: &Cx, a: Value, b: Value, c: Value, d: Value) -> Result<(), EngineError> {
        popup_at(cx.engine, cx.this, &[a, b, c, d])
    }

    /// Closes the menu and every menu it is a sub-menu of.
    #[ljos(invokable)]
    fn dismiss(cx: &Cx) -> Result<(), EngineError> {
        close_chain(cx.engine, cx.this)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_menu(cx.engine, cx.this)
    }
}

/// What a method of the menu is about: its items, or the items that
/// stand for an action or for a sub-menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Item,
    Action,
    Menu,
}

fn state_of(engine: &Engine, menu: ObjectId) -> Option<Rc<MenuState>> {
    engine.with::<Menu, _>(menu, |m| m.state.clone()).ok()
}

/// The items of a menu, in order.
pub(crate) fn items(engine: &Engine, menu: ObjectId) -> Vec<ObjectId> {
    each(engine, menu).collect()
}

/// The items of a menu, in order, one after the other and without a copy
/// of the list, for what runs each time an item comes or goes. Each step
/// finds the items as they are by then.
fn each(engine: &Engine, menu: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
    let st = state_of(engine, menu);
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let item = st.as_ref()?.entries.borrow().get(at)?.item;
            at += 1;
            if engine.is_alive(item) {
                return Some(item);
            }
        }
    })
}

/// Where `item` is among the items of its menu that can be chosen, from
/// 1, and how many there are: what an assistive technology reads as
/// "2 of 3". A separator is not one of them. Read inside an effect, it
/// follows the menu's items.
pub(crate) fn place_of_item(engine: &Engine, item: ObjectId) -> Option<(usize, usize)> {
    if !is_a::<MenuItem>(engine, item) {
        return None;
    }
    let menu = object(engine, item, MenuItem::MENU.index).filter(|m| is_a::<Menu>(engine, *m))?;
    // Changes whenever an item joins or leaves.
    let _ = engine.read(menu, Menu::COUNT.index);
    let mut at = None;
    let mut choices = 0;
    for i in each(engine, menu).filter(|i| is_a::<MenuItem>(engine, *i)) {
        choices += 1;
        if i == item {
            at = Some(choices);
        }
    }
    Some((at?, choices))
}

pub(crate) fn sub_menu_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    if !is_a::<MenuItem>(engine, item) {
        return None;
    }
    engine
        .untrack(|| object(engine, item, MenuItem::SUB_MENU.index))
        .filter(|m| is_a::<Menu>(engine, *m))
}

pub(crate) fn action_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    if !is_a::<AbstractButton>(engine, item) {
        return None;
    }
    engine
        .untrack(|| object(engine, item, AbstractButton::ACTION.index))
        .filter(|a| is_a::<Action>(engine, *a))
}

fn current_index(engine: &Engine, menu: ObjectId) -> i32 {
    engine
        .untrack(|| engine.read(menu, Menu::CURRENT_INDEX.index))
        .to_number() as i32
}

fn current_item(engine: &Engine, menu: ObjectId) -> Option<ObjectId> {
    usize::try_from(current_index(engine, menu))
        .ok()
        .and_then(|i| each(engine, menu).nth(i))
}

fn set_current(engine: &Engine, menu: ObjectId, index: i32) {
    let r = crate::util::set_derived(engine, menu, Menu::CURRENT_INDEX.index, Value::Int(index));
    check(engine, "currentIndex", r);
}

fn cascades(engine: &Engine, menu: ObjectId) -> bool {
    engine.untrack(|| flag(engine, menu, Menu::CASCADE.index))
}

fn is_open(engine: &Engine, menu: ObjectId) -> bool {
    engine.untrack(|| flag(engine, menu, Popup::VISIBLE.index))
}

/// Whether the keyboard and the pointer can make `item` the current one:
/// a separator, a disabled item and one that is not shown are passed over.
fn can_be_current(engine: &Engine, item: ObjectId) -> bool {
    is_a::<MenuItem>(engine, item)
        && takes_input(engine, item)
        && engine.untrack(|| flag(engine, item, Item::VISIBLE.index))
}

fn first_choice(engine: &Engine, menu: ObjectId) -> i32 {
    items(engine, menu)
        .iter()
        .position(|i| can_be_current(engine, *i))
        .map_or(-1, |i| i as i32)
}

/// Makes the first item of `menu` the keyboard can go to its current
/// one, or the last: a menu bar opened it from the keyboard (WAI-ARIA's
/// menubar pattern).
pub(crate) fn enter(engine: &Engine, menu: ObjectId, last: bool) {
    let index = if last {
        items(engine, menu)
            .iter()
            .rposition(|i| can_be_current(engine, *i))
            .map_or(-1, |i| i as i32)
    } else {
        first_choice(engine, menu)
    };
    set_current(engine, menu, index);
}

// ------------------------------------------------------------- children

/// The append hook of a menu's `contentData`.
pub(crate) fn append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    put(cx, child, None)
}

/// The insert hook of a menu's `contentData`: [`append`], with `child`
/// right before the item `anchor`, or last when that is not one.
pub(crate) fn insert(cx: &Cx, child: ObjectId, anchor: ObjectId) -> Result<(), EngineError> {
    put(cx, child, Some(anchor))
}

fn put(cx: &Cx, child: ObjectId, anchor: Option<ObjectId>) -> Result<(), EngineError> {
    let (e, menu) = (cx.engine, cx.this);
    let complete = is_complete(e, menu);
    let declared_in = state_of(e, menu).is_some_and(|s| s.declared_in.get());
    if !complete && !declared_in {
        if let Some(st) = state_of(e, menu)
            && st.declared_delegate.get().is_none()
        {
            // Qt 6.12: a delegate given by a binding is not there yet when
            // the declared children come, so the style's delegate, or one
            // written in place, makes their items. Peeked: a read would
            // run the binding.
            let now = e.peek(menu, Menu::DELEGATE.index).as_object();
            st.declared_delegate.set(Some(now));
        }
        // Taken in when the menu is complete, when its delegate is known.
        return match anchor {
            Some(a) => host_insert(cx, child, a, POPUP),
            None => host_append(cx, child, POPUP),
        };
    }
    if state_of(e, menu).is_some_and(|s| s.making.get()) {
        // The menu takes in what it makes itself.
        return Ok(());
    }
    let at = anchor.and_then(|a| each(e, menu).position(|i| i == a));
    take_in(e, menu, child, at, false)?;
    changed(e, menu)
}

fn init_menu(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    let model = e.create_native_incomplete(ObjectModel::default(), Some(menu))?;
    e.complete(model)?;
    if let Some(st) = state_of(e, menu) {
        st.model.set(Some(model));
    }
    set_computed(e, menu, Menu::CONTENT_MODEL.index, Value::Object(model))?;
    take_in_declared(e, menu)?;
    home_early(e, menu)?;
    sync_count(e, menu)?;

    e.effect_in(menu, move |e| check(e, "menu", layout(e, menu)))?;
    e.watch(menu, Menu::CURRENT_INDEX.index, move |e, _| {
        apply_current(e, menu);
    })?;
    e.connect_by_name(menu, "opened", move |e, _| apply_current(e, menu))?;
    e.connect_by_name(menu, "aboutToHide", move |e, _| about_to_hide(e, menu))?;
    apply_current(e, menu);

    if let Some(item) = popup::item_of(e, menu) {
        // The popup's item is a page, which a title names.
        popup::follow(e, item, Page::TITLE.index, menu, Menu::TITLE.index)?;
    }
    popup::set_role(e, menu, Role::PopupMenu)
}

/// Takes in, last and in order, what is declared in the menu and is not
/// one of its items yet. It runs once, and says whether this was it.
fn take_in_declared(e: &Engine, menu: ObjectId) -> Result<bool, EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(false);
    };
    // Set first: a delegate made here may add an item while it completes,
    // and that must not take in what is declared a second time.
    if st.declared_in.replace(true) {
        return Ok(false);
    }
    let declared: Vec<ObjectId> = match e.untrack(|| e.read(menu, POPUP.content_data)) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    };
    for child in declared {
        // An action or a menu taken in already has its item, which it
        // must not get twice.
        let taken = st
            .entries
            .borrow()
            .iter()
            .any(|en| en.item == child || en.made_for == Some(child));
        if e.is_alive(child) && !taken {
            e.warn_if_inside(child, take_in(e, menu, child, None, true))?;
        }
    }
    Ok(true)
}

/// Before the menu is complete, a method that changes its items (called
/// from what its children run as they complete, such as an
/// `Instantiator`'s `onObjectAdded`) first takes in what is declared: on
/// qml6 the declared items are the menu's from the start, so the index it
/// is given counts them.
fn declared_first(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    let complete = is_complete(e, menu);
    if complete || !take_in_declared(e, menu)? {
        return Ok(());
    }
    // Even when the method itself changes nothing, the menu now counts
    // what it took in.
    changed(e, menu)
}

/// Makes `obj` an item of the menu, the `at`-th or the last: an item as
/// it is, an action or a menu as an item made for it. Anything else is
/// only kept.
fn take_in(
    e: &Engine,
    menu: ObjectId,
    obj: ObjectId,
    at: Option<usize>,
    declared: bool,
) -> Result<(), EngineError> {
    if is_a::<Repeater>(e, obj) {
        return take_in_repeater(e, menu, obj);
    }
    if is_item(e, obj) {
        return join(e, menu, obj, at, None);
    }
    let for_action = is_a::<Action>(e, obj);
    if !for_action && !is_a::<Menu>(e, obj) {
        return keep(e, menu, obj);
    }
    if obj == menu {
        return Ok(());
    }
    let item = make_item(e, menu, declared)?;
    if for_action {
        e.write(
            item,
            AbstractButton::ACTION.index,
            Value::Object(obj),
            WriteKind::Imperative,
        )?;
    } else if is_a::<MenuItem>(e, item) {
        set_computed(e, item, MenuItem::SUB_MENU.index, Value::Object(obj))?;
        e.bind(item, AbstractButton::TEXT.index, move |e| {
            if e.is_alive(obj) {
                e.read(obj, Menu::TITLE.index)
            } else {
                e.untrack(|| e.read(item, AbstractButton::TEXT.index))
            }
        })?;
        // A sub-menu is placed from its item.
        e.write(
            obj,
            Popup::PARENT.index,
            Value::Object(item),
            WriteKind::Imperative,
        )?;
        // And opens the way its parent does until it is told otherwise.
        bind_default(e, obj, Menu::CASCADE.index, move |e| {
            if e.is_alive(menu) {
                e.read(menu, Menu::CASCADE.index)
            } else {
                e.untrack(|| e.read(obj, Menu::CASCADE.index))
            }
        })?;
    }
    lend_until_complete(e, menu, item, obj)?;
    join(e, menu, item, at, Some(obj))
}

/// Before the menu completes, the item made for `stands_for` is owned by
/// it rather than by the menu. When the menu completes, the control
/// clears away the items its style declared that nothing shows
/// (`parts::settle_parts`), and an item made from the style's `delegate`
/// that has no row yet looks like one of them. [`home_early`] gives the
/// item back to the menu once it has its rows. A `stands_for` that is
/// not complete itself would clear it away just the same, so its item
/// stays the menu's.
fn lend_until_complete(
    e: &Engine,
    menu: ObjectId,
    item: ObjectId,
    stands_for: ObjectId,
) -> Result<(), EngineError> {
    if is_complete(e, menu) || !is_complete(e, stands_for) || e.owner(item) != Some(menu) {
        return Ok(());
    }
    e.set_owner(item, Some(stands_for))
}

/// A `Repeater` declared in a menu is no item of it: what it makes are,
/// where the repeater stands among the items (as on qml6).
fn take_in_repeater(e: &Engine, menu: ObjectId, repeater: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(());
    };
    if st.repeaters.borrow().contains(&repeater) {
        return keep(e, menu, repeater);
    }
    admit(e, menu, repeater)?;
    keep(e, menu, repeater)?;
    st.repeaters.borrow_mut().push(repeater);
    let item_of = |args: &[Value]| args.get(1).and_then(Value::as_object);
    e.connect_by_name(repeater, "itemAdded", move |e, args| {
        if let Some(item) = item_of(args).filter(|_| e.is_alive(menu)) {
            let index = args[0].to_number() as usize;
            let joined = join_repeated(e, menu, repeater, index, item);
            let r = joined.and_then(|()| changed(e, menu));
            check(e, "menu", r);
        }
    })?;
    e.connect_by_name(repeater, "itemRemoved", move |e, args| {
        if let Some(item) = item_of(args).filter(|_| e.is_alive(menu)) {
            let r = leave(e, menu, item).and_then(|_| changed(e, menu));
            check(e, "menu", r);
        }
    })?;
    // Among the rows, so that what it makes is made there.
    if let Some(home) = rows_home(e, menu) {
        Repeater::carry_to(e, repeater, home)?;
    }
    let made = e
        .with::<Repeater, _>(repeater, |r| r.delegates().map(|d| d.objects()))
        .ok()
        .flatten()
        .unwrap_or_default();
    for (index, item) in made.into_iter().enumerate() {
        let joined = join_repeated(e, menu, repeater, index, item);
        e.warn_if_inside(item, joined)?;
    }
    Ok(())
}

/// Takes in the `index`-th item a repeater made, where it goes.
fn join_repeated(
    e: &Engine,
    menu: ObjectId,
    repeater: ObjectId,
    index: usize,
    item: ObjectId,
) -> Result<(), EngineError> {
    if !is_item(e, item) || each(e, menu).any(|i| i == item) {
        return Ok(());
    }
    let at = repeated_place(e, menu, repeater, index);
    join(e, menu, item, Some(at), None)
}

/// Where the `index`-th item of `repeater` goes among the menu's items:
/// beside the nearest of the same repeater, or where the repeater is
/// declared when it has no other. Not read off the children of what holds
/// the rows: they are in the order they came, and all come anew to another
/// content item.
fn repeated_place(e: &Engine, menu: ObjectId, repeater: ObjectId, index: usize) -> usize {
    let Some(st) = state_of(e, menu) else {
        return 0;
    };
    let entries = st.entries.borrow();
    // From the end: an item that comes last finds the one before it at once.
    let place = |o: ObjectId| {
        let is = |en: &Entry| en.item == o || en.made_for == Some(o);
        entries.iter().rposition(is)
    };
    // The nearest item of `of` before its row `at`, and the nearest after.
    let nearest = |of: ObjectId, at: usize, before: bool| {
        let found = e.with::<Repeater, _>(of, |r| {
            let rows = r.delegates()?;
            let row = |at| rows.object_at(at).and_then(place);
            if before {
                (0..at.min(rows.count())).rev().find_map(row)
            } else {
                (at..rows.count()).find_map(row)
            }
        });
        found.ok().flatten()
    };
    if let Some(at) = nearest(repeater, index, true) {
        return at + 1;
    }
    if let Some(at) = nearest(repeater, index + 1, false) {
        return at;
    }
    let declared = e.untrack(|| e.read(menu, POPUP.content_data));
    let declared = match &declared {
        Value::List(l) => l.as_slice(),
        _ => &[],
    };
    let is_it = |v: &Value| v.as_object() == Some(repeater);
    let Some(own) = declared.iter().position(is_it) else {
        return entries.len();
    };
    let repeaters = st.repeaters.borrow();
    let beside = |v: &Value, before: bool| {
        let o = v.as_object()?;
        if repeaters.contains(&o) {
            nearest(o, if before { usize::MAX } else { 0 }, before)
        } else {
            place(o)
        }
    };
    let before = declared[..own].iter().rev().find_map(|v| beside(v, true));
    let after = || declared[own + 1..].iter().find_map(|v| beside(v, false));
    let at = before.map(|at| at + 1).or_else(after);
    at.unwrap_or(entries.len())
}

/// What holds the menu's rows. None while its `contentItem` is still the
/// component the style gives (a menu not complete yet, its items added
/// from an `Instantiator`'s `onObjectAdded`): an item put in that would
/// go when the component does, and [`home_early`] puts it in its place.
fn rows_home(e: &Engine, menu: ObjectId) -> Option<ObjectId> {
    e.untrack(|| object(e, menu, POPUP.content_item))
        .filter(|ci| is_item(e, *ci))
        .map(|ci| rows::home(e, ci))
}

/// Gives back to the menu the items [`lend_until_complete`] lent, and
/// puts among the rows what joined the menu before it had them.
fn home_early(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    for item in items(e, menu) {
        if made_for(e, menu, item).is_some_and(|f| e.owner(item) == Some(f)) {
            e.set_owner(item, Some(menu))?;
        }
    }
    home_strays(e, menu)
}

/// Puts among the menu's rows its items, and the repeaters of its items,
/// that are nowhere.
fn home_strays(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    let Some(home) = rows_home(e, menu) else {
        return Ok(());
    };
    let nowhere = |obj| e.is_alive(obj) && e.untrack(|| e.visual_parent(obj)).is_none();
    for item in items(e, menu) {
        if nowhere(item) {
            e.warn_if_inside(item, set_parent_item(e, item, Some(home)))?;
        }
    }
    let repeaters = state_of(e, menu).map(|st| st.repeaters.borrow().clone());
    for repeater in repeaters.unwrap_or_default() {
        if nowhere(repeater) {
            e.warn_if_inside(repeater, Repeater::carry_to(e, repeater, home))?;
        }
    }
    Ok(())
}

/// Puts the items in a content item that is no view and took the place of
/// `replaced`: a list in that one holds them still, and would take them
/// along when it goes.
fn bring_home(
    e: &Engine,
    menu: ObjectId,
    st: &MenuState,
    replaced: Option<ObjectId>,
) -> Result<(), EngineError> {
    // The popup's own item may hear of the change after the menu does.
    if let Some((item, replaced)) = popup::item_of(e, menu).zip(replaced) {
        parts::replaced(e, item, replaced);
    }
    if let Some(model) = st.model.get().filter(|m| e.is_alive(*m))
        && let Some(rows) = object_model_rows(e, model)
    {
        rows.recall(e);
    }
    home_strays(e, menu)
}

/// The action or sub-menu the menu made `item` for.
fn made_for(e: &Engine, menu: ObjectId, item: ObjectId) -> Option<ObjectId> {
    state_of(e, menu)?
        .entries
        .borrow()
        .iter()
        .find(|en| en.item == item)?
        .made_for
}

/// Refuses `obj` if it is what holds the menu's rows, or has that inside
/// it. It is listed no more either, which one declared or inserted is by
/// now: the lists and `count` tell what the menu holds.
fn admit(e: &Engine, menu: ObjectId, obj: ObjectId) -> Result<(), EngineError> {
    if !rows_home(e, menu).is_some_and(|home| popup::is_inside(e, home, obj)) {
        return Ok(());
    }
    e.list_remove(menu, POPUP.content_data, obj)?;
    e.list_remove(menu, POPUP.content_children, obj)?;
    Err(EngineError::InsideItself)
}

/// Lists `obj` in the menu's `contentData` if it is not there.
fn keep(e: &Engine, menu: ObjectId, obj: ObjectId) -> Result<(), EngineError> {
    let known = matches!(
        e.untrack(|| e.read(menu, POPUP.content_data)),
        Value::List(l) if l.iter().any(|v| v.as_object() == Some(obj))
    );
    if !known {
        e.list_push(menu, POPUP.content_data, obj)?;
        if is_item(e, obj) {
            e.list_push(menu, POPUP.content_children, obj)?;
        }
    }
    Ok(())
}

/// An item from the menu's `delegate`, or a plain `MenuItem` if that
/// makes none.
fn make_item(e: &Engine, menu: ObjectId, declared: bool) -> Result<ObjectId, EngineError> {
    let recorded = state_of(e, menu).and_then(|st| st.declared_delegate.get());
    let delegate = match recorded {
        Some(then) if declared => then,
        _ => e.untrack(|| object(e, menu, Menu::DELEGATE.index)),
    };
    if let (Some(d), Some(st)) = (delegate, state_of(e, menu)) {
        st.making.set(true);
        let made = e.component_create(d, Some(menu), Vec::new());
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
    let item = e.create_native_incomplete(MenuItem::default(), Some(menu))?;
    e.complete(item)?;
    Ok(item)
}

/// Takes `item` into the menu as its `at`-th item, or its last. An item
/// that is in the menu already moves there.
fn join(
    e: &Engine,
    menu: ObjectId,
    item: ObjectId,
    at: Option<usize>,
    made_for: Option<ObjectId>,
) -> Result<(), EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(());
    };
    {
        let mut entries = st.entries.borrow_mut();
        if let Some(from) = entries.iter().position(|en| en.item == item) {
            if let Some(to) = at {
                let entry = entries.remove(from);
                let to = to.min(entries.len());
                entries.insert(to, entry);
            }
            return Ok(());
        }
    }
    admit(e, menu, item)?;
    keep(e, menu, item)?;
    if let Some(home) = rows_home(e, menu) {
        set_parent_item(e, item, Some(home))?;
    }
    let own_width = e.untrack(|| !follows_implicit_size(e, item, true));
    let mut entry = Entry {
        item,
        made_for,
        conns: Vec::new(),
        // Held by the layout, which knows whether a view places the item.
        place: None,
        width: (!own_width)
            .then(|| hold(e, item, Item::WIDTH.index))
            .transpose()?,
    };
    if is_a::<MenuItem>(e, item) {
        set_computed(e, item, MenuItem::MENU.index, Value::Object(menu))?;
        entry.conns = vec![
            e.connect_by_name(item, "triggered", move |e, _| {
                check(e, "menu", item_triggered(e, menu, item));
            })?,
            e.connect_by_name(item, "pressed", move |e, _| item_pressed(e, menu, item))?,
            e.connect_by_name(item, "hoveredChanged", move |e, _| {
                item_hovered(e, menu, item);
            })?,
        ];
        if let Some(sub) = sub_menu_of(e, item)
            && let Some(sub_state) = state_of(e, sub)
        {
            sub_state.parent_menu.set(Some(menu));
        }
    }
    {
        let mut entries = st.entries.borrow_mut();
        let at = at.map_or(entries.len(), |i| i.min(entries.len()));
        entries.insert(at, entry);
    }
    st.watched.watch(e, menu, item, "menu", |e, menu, item| {
        leave(e, menu, item)?;
        changed(e, menu)
    })
}

/// Holds what `prop` of `item` reads now in a layer of the menu's own, so
/// that what the author gave the item comes back when it leaves.
fn hold(e: &Engine, item: ObjectId, prop: PropIndex) -> Result<OverrideId, EngineError> {
    let now = e.untrack(|| e.read(item, prop));
    e.push_override(item, prop, OverrideContent::Value(now))
}

/// Brings the rows of `contentModel` in step with the items, telling a
/// view of each row that came, went or moved.
fn sync_model(e: &Engine, st: &MenuState) {
    let Some(model) = st.model.get().filter(|m| e.is_alive(*m)) else {
        return;
    };
    let Some(rows) = object_model_rows(e, model) else {
        return;
    };
    let change = rows.difference(st.entries.borrow().iter().map(|en| en.item));
    if let Some(change) = change {
        let edit = rows.follow(e, &change);
        object_model_changed(e, model, &edit);
    }
}

/// Takes `item` out of the menu: it is no child of it any more and keeps
/// what it was given. None if it was not in the menu.
fn leave(e: &Engine, menu: ObjectId, item: ObjectId) -> Result<Option<Entry>, EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(None);
    };
    let entry = {
        let mut entries = st.entries.borrow_mut();
        match entries.iter().position(|en| en.item == item) {
            Some(i) => entries.remove(i),
            None => return Ok(None),
        }
    };
    for conn in &entry.conns {
        e.disconnect(*conn);
    }
    st.watched.unwatch(e, item);
    // While the item is alive: a view lets go of its row.
    sync_model(e, &st);
    if st.waiting_for.get() == Some(item) {
        stop_timer(e, &st);
    }
    if !e.is_alive(item) {
        return Ok(Some(entry));
    }
    if let Some(sub) = sub_menu_of(e, item) {
        if st.open_sub.get() == Some(sub) {
            popup::close(e, sub)?;
        }
        if let Some(sub_state) = state_of(e, sub) {
            sub_state.parent_menu.set(None);
        }
    }
    for (prop, layer) in [
        (Item::X.index, entry.place.map(|p| p.0)),
        (Item::Y.index, entry.place.map(|p| p.1)),
        (Item::WIDTH.index, entry.width),
    ] {
        if let Some(layer) = layer {
            let _ = e.remove_override(item, prop, layer, RestoreMode::BindingOrValue);
        }
    }
    e.list_remove(menu, POPUP.content_data, item)?;
    e.list_remove(menu, POPUP.content_children, item)?;
    set_parent_item(e, item, None)?;
    if is_a::<MenuItem>(e, item) {
        set_computed(e, item, MenuItem::MENU.index, Value::Null)?;
        crate::util::set_derived(e, item, MenuItem::HIGHLIGHTED.index, Value::Bool(false))?;
    }
    Ok(Some(entry))
}

/// `addItem`, `addAction`, `addMenu` and their `insert` forms.
fn add(
    e: &Engine,
    menu: ObjectId,
    obj: Option<ObjectId>,
    at: Option<usize>,
    kind: Kind,
) -> Result<(), EngineError> {
    let Some(obj) = obj.filter(|o| e.is_alive(*o)) else {
        return Ok(());
    };
    let fits = match kind {
        Kind::Item => is_item(e, obj),
        Kind::Action => is_a::<Action>(e, obj),
        Kind::Menu => is_a::<Menu>(e, obj),
    };
    if !fits {
        return Ok(());
    }
    declared_first(e, menu)?;
    let taken = take_in(e, menu, obj, at, false);
    if taken.is_err() {
        return e.warn_if_inside(obj, taken);
    }
    changed(e, menu)
}

/// `takeItem`, `takeAction` and `takeMenu`: what is returned is the
/// item, or what the item stood for, and null if the item at `index`
/// stands for no such thing.
fn take(
    e: &Engine,
    menu: ObjectId,
    index: Option<usize>,
    kind: Kind,
) -> Result<Value, EngineError> {
    declared_first(e, menu)?;
    let Some(item) = index.and_then(|i| each(e, menu).nth(i)) else {
        return Ok(Value::Null);
    };
    let taken = match kind {
        Kind::Item => Some(item),
        Kind::Action => action_of(e, item),
        Kind::Menu => sub_menu_of(e, item),
    };
    let Some(taken) = taken else {
        return Ok(Value::Null);
    };
    let entry = leave(e, menu, item)?;
    // The item of an action or of a menu was the menu's own.
    if kind != Kind::Item && entry.is_some_and(|en| en.made_for.is_some()) {
        e.destroy(item);
    } else if kind == Kind::Item {
        crate::button::left_menu(e, item);
    }
    changed(e, menu)?;
    Ok(Value::Object(taken))
}

/// `removeAction` and `removeMenu`.
fn remove_made(
    e: &Engine,
    menu: ObjectId,
    target: Option<ObjectId>,
    kind: Kind,
) -> Result<(), EngineError> {
    let Some(target) = target else {
        return Ok(());
    };
    declared_first(e, menu)?;
    let found = each(e, menu).find(|item| {
        let stands_for = match kind {
            Kind::Action => action_of(e, *item),
            _ => sub_menu_of(e, *item),
        };
        stands_for == Some(target)
    });
    let Some(item) = found else {
        return Ok(());
    };
    if leave(e, menu, item)?.is_some_and(|en| en.made_for.is_some()) {
        e.destroy(item);
    }
    changed(e, menu)
}

fn sync_count(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(());
    };
    st.entries.borrow_mut().retain(|en| e.is_alive(en.item));
    sync_model(e, &st);
    let count = st.entries.borrow().len() as i32;
    set_computed(e, menu, Menu::COUNT.index, Value::Int(count))
}

/// The items of the menu changed: their number, where they are and
/// which of them is the current one.
fn changed(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    sync_count(e, menu)?;
    e.untrack(|| layout(e, menu))?;
    apply_current(e, menu);
    Ok(())
}

// --------------------------------------------------------------- layout

/// Whether the menu's content item places the items itself.
fn placed_by_view(e: &Engine, content: ObjectId) -> bool {
    is_a::<ItemView>(e, content)
}

/// Makes the items as wide as the menu's content and, unless a view
/// places them, puts them below each other. What it reads is what moves
/// an item when it runs in an effect.
fn layout(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(());
    };
    let _ = e.read(menu, Menu::COUNT.index);
    let Some(ci) = object(e, menu, POPUP.content_item).filter(|c| is_item(e, *c)) else {
        return Ok(());
    };
    let in_view = placed_by_view(e, ci);
    let before = st.laid_in.replace(Some(ci));
    if before != Some(ci) && !in_view {
        e.untrack(|| bring_home(e, menu, &st, before))?;
    }
    let width = num(e, ci, Item::WIDTH.index);
    e.untrack(|| hold_places(e, &st, !in_view))?;
    // One item after the other, not a list of them all: this runs for each
    // that comes or goes.
    let mut top = 0.0;
    for at in 0.. {
        let entry = st
            .entries
            .borrow()
            .get(at)
            .map(|en| (en.item, en.place, en.width));
        let Some((item, place, w)) = entry else { break };
        if !e.is_alive(item) {
            continue;
        }
        // A view reads the heights itself.
        let height = if in_view {
            0.0
        } else {
            num(e, item, Item::HEIGHT.index)
        };
        e.untrack(|| {
            let put = |prop: PropIndex, layer: OverrideId, v: f64| {
                if e.read(item, prop).to_number() == v {
                    return Ok(());
                }
                e.write_internal(item, prop, Value::Real(v), WriteKind::Override(layer))
            };
            if let Some((x, y)) = place {
                put(Item::X.index, x, 0.0)?;
                put(Item::Y.index, y, top)?;
            }
            match w {
                Some(w) => put(Item::WIDTH.index, w, width),
                None => Ok(()),
            }
        })?;
        top += height;
    }
    Ok(())
}

/// The menu holds where each item is exactly while it lays the column out
/// itself: under a view the place is the view's to write.
fn hold_places(e: &Engine, st: &MenuState, held: bool) -> Result<(), EngineError> {
    for en in st.entries.borrow_mut().iter_mut() {
        if !e.is_alive(en.item) {
            continue;
        }
        match (held, en.place) {
            (true, None) => {
                en.place = Some((
                    hold(e, en.item, Item::X.index)?,
                    hold(e, en.item, Item::Y.index)?,
                ));
            }
            (false, Some((x, y))) => {
                en.place = None;
                for (prop, layer) in [(Item::X.index, x), (Item::Y.index, y)] {
                    let _ = e.remove_override(en.item, prop, layer, RestoreMode::BindingOrValue);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// ------------------------------------------------------- the current item

/// Makes what the items show, and where the keyboard is, agree with
/// `currentIndex`.
fn apply_current(e: &Engine, menu: ObjectId) {
    let Some(st) = state_of(e, menu) else {
        return;
    };
    let current = current_item(e, menu);
    for item in each(e, menu) {
        if is_a::<MenuItem>(e, item) {
            let on = Value::Bool(Some(item) == current);
            let r = crate::util::set_derived(e, item, MenuItem::HIGHLIGHTED.index, on);
            check(e, "highlighted", r);
        }
    }
    if st.waiting_for.get().is_some() && st.waiting_for.get() != current {
        stop_timer(e, &st);
    }
    // Only a menu that took the keyboard as it opened moves it about, and
    // not once it has begun to go: its overlay has given it on by then.
    if !popup::holds_keyboard(e, menu) {
        return;
    }
    match current {
        Some(item) => popup::focus_in(e, menu, item, FocusReason::Other),
        None => {
            // Back to the menu itself, which is what has the keyboard
            // when no item is current.
            for item in each(e, menu) {
                if e.is_alive(item) && e.untrack(|| flag(e, item, Item::FOCUS.index)) {
                    let r = e.write(
                        item,
                        Item::FOCUS.index,
                        Value::Bool(false),
                        WriteKind::Imperative,
                    );
                    check(e, "focus", r);
                }
            }
        }
    }
}

fn about_to_hide(e: &Engine, menu: ObjectId) {
    let Some(st) = state_of(e, menu) else {
        return;
    };
    stop_timer(e, &st);
    // The deepest menu goes first, so that the keyboard goes back one
    // menu at a time.
    if let Some(sub) = st.open_sub.take().filter(|s| e.is_alive(*s)) {
        check(e, "close", popup::close(e, sub));
    }
    if let Some(parent) = st.parent_menu.get()
        && let Some(parent_state) = state_of(e, parent)
        && parent_state.open_sub.get() == Some(menu)
    {
        parent_state.open_sub.set(None);
    }
    // A menu that takes the place of its parent comes back as it was
    // left; one that cascades starts anew (checked on Qt).
    if cascades(e, menu) {
        set_current(e, menu, -1);
    }
}

/// Closes `menu`, what is open beside it and what it is a sub-menu of.
fn close_chain(e: &Engine, menu: ObjectId) -> Result<(), EngineError> {
    let mut subs = Vec::new();
    let mut cur = menu;
    for _ in 0..64 {
        match state_of(e, cur).and_then(|s| s.open_sub.get()) {
            Some(sub) if e.is_alive(sub) => {
                subs.push(sub);
                cur = sub;
            }
            _ => break,
        }
    }
    let mut chain = vec![menu];
    let mut cur = menu;
    for _ in 0..64 {
        match state_of(e, cur).and_then(|s| s.parent_menu.get()) {
            Some(parent) if e.is_alive(parent) => {
                chain.push(parent);
                cur = parent;
            }
            _ => break,
        }
    }
    for m in subs.into_iter().rev().chain(chain) {
        if e.is_alive(m) {
            popup::close(e, m)?;
        }
    }
    Ok(())
}

fn item_triggered(e: &Engine, menu: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    match sub_menu_of(e, item) {
        Some(sub) => open_sub(e, menu, item, sub, true),
        None => close_chain(e, menu),
    }
}

fn index_of(e: &Engine, menu: ObjectId, item: ObjectId) -> Option<i32> {
    items(e, menu)
        .iter()
        .position(|i| *i == item)
        .map(|i| i as i32)
}

fn item_pressed(e: &Engine, menu: ObjectId, item: ObjectId) {
    if let Some(i) = index_of(e, menu, item) {
        set_current(e, menu, i);
    }
}

/// The pointer came over an item, or left it. Leaving changes nothing:
/// the item stays current until another is.
fn item_hovered(e: &Engine, menu: ObjectId, item: ObjectId) {
    let over = e.untrack(|| flag(e, item, Control::HOVERED.index));
    // A menu that does not cascade is one for a finger, which does not
    // hover (checked on Qt).
    if !over || !cascades(e, menu) || !takes_input(e, item) {
        return;
    }
    // The click that closes the menu ends over the item it chose: on the
    // way out that item neither lights up nor opens its sub-menu. (The
    // keyboard is safe either way: a menu that is going holds none.)
    if !popup::is_shown(e, menu) || popup::is_going(e, menu) {
        return;
    }
    let (Some(st), Some(index)) = (state_of(e, menu), index_of(e, menu, item)) else {
        return;
    };
    let sub = sub_menu_of(e, item);
    if let Some(open) = st.open_sub.get()
        && Some(open) != sub
    {
        check(e, "close", popup::close(e, open));
    }
    set_current(e, menu, index);
    if let Some(sub) = sub
        && !is_open(e, sub)
    {
        st.waiting_for.set(Some(item));
        start_timer(e, menu, &st);
    }
}

// ------------------------------------------------------------- sub-menus

/// Opens the sub-menu of `item`: beside the item if the menu cascades,
/// in the place of the menu if not.
fn open_sub(
    e: &Engine,
    menu: ObjectId,
    item: ObjectId,
    sub: ObjectId,
    select_first: bool,
) -> Result<(), EngineError> {
    let Some(st) = state_of(e, menu) else {
        return Ok(());
    };
    stop_timer(e, &st);
    if is_open(e, sub) {
        return Ok(());
    }
    e.untrack(|| {
        let (sw, sh) = (
            num(e, sub, Popup::WIDTH.index),
            num(e, sub, Popup::HEIGHT.index),
        );
        if cascades(e, menu) {
            if let Some(other) = st.open_sub.get().filter(|o| *o != sub) {
                popup::close(e, other)?;
            }
            // Beside the item, or on its other side when the menu is
            // mirrored; the placement moves it across when the other side
            // has more room.
            let overlap = num(e, menu, Menu::OVERLAP.index);
            let x = if flag(e, menu, Popup::MIRRORED.index) {
                overlap - sw
            } else {
                num(e, item, Item::WIDTH.index) - overlap
            };
            let y = -num(e, sub, Popup::TOP_PADDING.index);
            // The policy stays after it closes: a sub-menu opened again
            // by `open()` while its menu is open comes back where it
            // went, on the other side (measured on qml6, menu.feature).
            popup::set_flips(e, sub, popup::Flips::HORIZONTAL);
            popup::move_to(e, sub, x, y)?;
            set_current(e, sub, -1);
            st.open_sub.set(Some(sub));
            popup::open(e, sub)?;
            // Which items are shown is known once the sub-menu is: until
            // then each reads hidden with it.
            if select_first {
                set_current(e, sub, first_choice(e, sub));
            }
            Ok(())
        } else {
            let Some(mine) = popup::item_of(e, menu) else {
                return Ok(());
            };
            let corner = scene_transform(e, mine) * kurbo::Point::ZERO;
            let (mw, mh) = (
                num(e, mine, Item::WIDTH.index),
                num(e, mine, Item::HEIGHT.index),
            );
            popup::close(e, menu)?;
            let middle = kurbo::Point::new(corner.x + (mw - sw) / 2.0, corner.y + (mh - sh) / 2.0);
            let local = scene_transform(e, item).inverse() * middle;
            popup::set_flips(e, sub, popup::Flips::NONE);
            popup::move_to(e, sub, local.x, local.y)?;
            set_current(e, sub, -1);
            popup::open(e, sub)?;
            set_current(e, sub, first_choice(e, sub));
            Ok(())
        }
    })
}

fn start_timer(e: &Engine, menu: ObjectId, st: &MenuState) {
    let timer = match st.timer.get().filter(|t| e.is_alive(*t)) {
        Some(t) => t,
        None => {
            // An engine timer: it runs on the engine's clock and nothing
            // polls.
            let made = e
                .create_native_incomplete(Timer::default(), Some(menu))
                .and_then(|t| {
                    e.complete(t)?;
                    e.connect_by_name(t, "triggered", move |e, _| timer_fired(e, menu))?;
                    Ok(t)
                });
            match made {
                Ok(t) => {
                    st.timer.set(Some(t));
                    t
                }
                Err(err) => {
                    check(e, "timer", Err(err));
                    return;
                }
            }
        }
    };
    let r = e
        .set(timer, Timer::INTERVAL, SUB_MENU_DELAY_MS)
        .and_then(|()| e.invoke_by_name(timer, "restart", &[]).map(|_| ()));
    check(e, "timer", r);
}

fn stop_timer(e: &Engine, st: &MenuState) {
    st.waiting_for.set(None);
    if let Some(t) = st.timer.get().filter(|t| e.is_alive(*t)) {
        let _ = e.set(t, Timer::RUNNING, false);
    }
}

fn timer_fired(e: &Engine, menu: ObjectId) {
    let Some(st) = state_of(e, menu) else {
        return;
    };
    let Some(item) = st.waiting_for.take().filter(|i| e.is_alive(*i)) else {
        return;
    };
    if !popup::is_shown(e, menu) || current_item(e, menu) != Some(item) {
        return;
    }
    if let Some(sub) = sub_menu_of(e, item) {
        // Opened by resting on its item: nothing in it is chosen yet.
        check(e, "menu", open_sub(e, menu, item, sub, false));
    }
}

// ----------------------------------------------------------------- keys

/// The next item the keyboard can go to from `from`, one way or the
/// other.
fn step(e: &Engine, menu: ObjectId, from: i32, forward: bool, wrap: bool) -> i32 {
    let items = items(e, menu);
    let n = items.len() as i32;
    let mut i = from;
    for _ in 0..n {
        i += if forward { 1 } else { -1 };
        if i < 0 || i >= n {
            if !wrap {
                return from;
            }
            i = if forward { 0 } else { n - 1 };
        }
        if can_be_current(e, items[i as usize]) {
            return i;
        }
    }
    from
}

/// The menu `menu` is a sub-menu of, at the top.
fn root_of(e: &Engine, menu: ObjectId) -> ObjectId {
    let mut cur = menu;
    for _ in 0..64 {
        match state_of(e, cur).and_then(|s| s.parent_menu.get()) {
            Some(parent) if e.is_alive(parent) => cur = parent,
            _ => break,
        }
    }
    cur
}

/// A key pressed in a popup that may be a menu. True if the menu took
/// it.
pub(crate) fn key_press(e: &Engine, menu: ObjectId, ev: &KeyEvent) -> bool {
    let Some(st) = state_of(e, menu) else {
        return false;
    };
    let current = current_index(e, menu);
    let mirrored = e.untrack(|| flag(e, menu, Popup::MIRRORED.index));
    let (into, back) = if mirrored {
        (key::LEFT, key::RIGHT)
    } else {
        (key::RIGHT, key::LEFT)
    };
    match ev.key {
        key::DOWN => {
            set_current(e, menu, step(e, menu, current, true, false));
            true
        }
        key::UP => {
            // From no item there is nowhere to go up to.
            if current >= 0 {
                set_current(e, menu, step(e, menu, current, false, false));
            }
            true
        }
        key::TAB => {
            set_current(e, menu, step(e, menu, current, true, true));
            true
        }
        key::BACKTAB => {
            let from = if current < 0 {
                each(e, menu).count() as i32
            } else {
                current
            };
            let to = step(e, menu, from, false, true);
            set_current(e, menu, if to == from { current } else { to });
            true
        }
        key::RETURN | key::ENTER | key::SPACE => match current_item(e, menu) {
            Some(item) => {
                let r = e.invoke_by_name(item, "click", &[]).map(|_| ());
                check(e, "click", r);
                true
            }
            None => false,
        },
        k if k == into => {
            let sub = current_item(e, menu)
                .filter(|item| takes_input(e, *item))
                .and_then(|item| sub_menu_of(e, item).map(|sub| (item, sub)));
            match sub {
                Some((item, sub)) => {
                    check(e, "menu", open_sub(e, menu, item, sub, true));
                    true
                }
                // Nothing to go into here: the next menu of the bar.
                None => crate::menu_bar::step(e, root_of(e, menu), true),
            }
        }
        k if k == back => {
            let Some(parent) = st.parent_menu.get().filter(|p| e.is_alive(*p)) else {
                // Nothing to go back to: the menu before it in the bar.
                return crate::menu_bar::step(e, menu, false);
            };
            // What a sub-menu took the place of comes back.
            let reopen = !is_open(e, parent);
            let closed = popup::close(e, menu).and_then(|()| {
                if reopen {
                    popup::open(e, parent)
                } else {
                    Ok(())
                }
            });
            check(e, "menu", closed);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- popup()

fn is_number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Real(_))
}

/// Opens `menu` on `parent`, at `at` in its coordinates, as
/// `menu.popup(parent, at)` does.
pub(crate) fn popup_on(
    e: &Engine,
    menu: ObjectId,
    parent: ObjectId,
    at: kurbo::Point,
) -> Result<(), EngineError> {
    popup_at(
        e,
        menu,
        &[
            Value::Object(parent),
            Value::point(at.x, at.y),
            Value::Undefined,
            Value::Undefined,
        ],
    )
}

/// Puts `item` at the end of `menu`, as `menu.addItem(item)` does.
pub(crate) fn add_entry(e: &Engine, menu: ObjectId, item: ObjectId) -> Result<(), EngineError> {
    add(e, menu, Some(item), None, Kind::Item)
}

fn popup_at(e: &Engine, menu: ObjectId, args: &[Value; 4]) -> Result<(), EngineError> {
    let entries = items(e, menu);
    let mut next = 0;
    // An item that is not one of the menu's is what the menu opens from.
    if let Some(parent) = args[0]
        .as_object()
        .filter(|o| is_item(e, *o) && !entries.contains(o))
    {
        e.write(
            menu,
            Popup::PARENT.index,
            Value::Object(parent),
            WriteKind::Imperative,
        )?;
        next = 1;
    }
    let mut at = None;
    if let Value::Point(p) = &args[next] {
        at = Some((p.x, p.y));
        next += 1;
    } else if next + 1 < args.len() && is_number(&args[next]) && is_number(&args[next + 1]) {
        at = Some((args[next].to_number(), args[next + 1].to_number()));
        next += 2;
    }
    let (x, mut y) = at.unwrap_or_else(|| {
        // Where the pointer last was, seen from the parent.
        let parent = e
            .untrack(|| object(e, menu, Popup::PARENT.index))
            .filter(|p| is_item(e, *p));
        match (popup::last_pointer(e, menu), parent) {
            (Some(scene), Some(p)) => {
                let local = e.untrack(|| scene_transform(e, p)).inverse() * scene;
                (local.x, local.y)
            }
            _ => (0.0, 0.0),
        }
    });
    let chosen = args
        .get(next)
        .and_then(Value::as_object)
        .and_then(|o| entries.iter().position(|i| *i == o));
    if let Some(i) = chosen {
        // The item, not the top of the menu, is at the position.
        let above: f64 = entries[..i]
            .iter()
            .map(|item| e.untrack(|| num(e, *item, Item::HEIGHT.index)))
            .sum();
        y -= above + e.untrack(|| num(e, menu, Popup::TOP_PADDING.index));
    }
    popup::move_to(e, menu, x, y)?;
    set_current(e, menu, chosen.map_or(-1, |i| i as i32));
    popup::open(e, menu)
}
