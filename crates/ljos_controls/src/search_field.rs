//! `SearchField` (QtQuick.Templates): a field to type a search in, with a
//! popup of the suggestions that match it, a search button and a clear
//! button.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html.
//! The rows, the popup and its delegates are a combo box's
//! ([`crate::popup_list`]). Where the documentation is silent, what a
//! running Qt 6.12 does was read off it with Qt Test, and
//! `features/controls/search-field.feature` pins it:
//!
//! - Typing makes `text` what was typed, says `textEdited`, forgets the
//!   current suggestion, says `searchTriggered` when the field is `live`,
//!   and opens the popup on the first suggestion while there is text and a
//!   suggestion to show. A text the application gives opens it too.
//! - Up and Down move through the open popup, and stop at its ends.
//! - Return picks the highlighted suggestion of an open popup, as a click
//!   on it does, and then says `accepted` and `searchTriggered`.
//! - Escape closes the open popup, and empties the field when it is
//!   closed, keeping the current suggestion.
//! - A press on the clear button empties the field and forgets the
//!   current suggestion; a press on the search button closes the popup.
//!   Each says so with its own signal.
//! - The pointer over a suggestion does not highlight it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;

use ljos_engine::{
    Atom, ConnectionId, Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId,
    PropIndex, Value, ljos_impl,
};
use ljos_quick::focus::{FocusReason, focus_reason, force_active_focus, register_focus_scope};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::{
    Item, KeyEvent, PointerEvent, PointerItem, TextEditor, TextInput, is_item, register_hover_move,
    register_pointer_item,
};
use ljos_render::kurbo;

use crate::control::{Control, focus_policy, hover, is_left, no_key, takes_input};
use crate::parts::{PartKind, manage_part};
use crate::popup_list::{self as list, ListKind, ListState, int};
use crate::spin_box::SpinButton;
use crate::util::{check, flag, is_a, is_unset, num, object, on_model_made, set_computed};

/// `SearchField`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "SearchField", extends = Control)]
pub struct SearchField {
    #[ljos(base)]
    pub control: Control,
    /// A number, a list or a model object: what `Repeater` takes.
    #[ljos(notify)]
    pub suggestion_model: Value,
    /// A `DelegateModel`: the model of the popup's list.
    #[ljos(notify, readonly)]
    pub delegate_model: Value,
    #[ljos(notify, readonly)]
    pub suggestion_count: i32,
    /// The suggestion the user last picked; -1 once the text is edited.
    #[ljos(notify)]
    pub current_index: i32,
    /// The suggestion of the open popup the keys are on.
    #[ljos(notify, readonly)]
    pub highlighted_index: i32,
    #[ljos(notify)]
    pub text: Atom,
    #[ljos(notify)]
    pub text_role: Atom,
    /// Every edit is a search (`searchTriggered`), not only Return.
    #[ljos(notify)]
    pub live: bool,
    #[ljos(group)]
    pub search_indicator: SpinButton,
    #[ljos(group)]
    pub clear_indicator: SpinButton,
    #[ljos(notify, holds = "Popup")]
    pub popup: Option<ObjectId>,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    #[ljos(skip)]
    pub(crate) state: Rc<SearchState>,
    #[ljos(skip)]
    pub(crate) list: Rc<ListState>,
}

impl Default for SearchField {
    fn default() -> Self {
        // `Qt.StrongFocus`, as Qt reports it.
        let control = Control {
            focus_policy: focus_policy::STRONG,
            ..Control::default()
        };
        Self {
            control,
            suggestion_model: Value::Undefined,
            delegate_model: Value::Null,
            suggestion_count: 0,
            current_index: -1,
            highlighted_index: -1,
            text: Atom::EMPTY,
            text_role: Atom::EMPTY,
            live: true,
            search_indicator: SpinButton::default(),
            clear_indicator: SpinButton::default(),
            popup: None,
            delegate: None,
            state: Rc::default(),
            list: Rc::default(),
        }
    }
}

#[ljos_impl]
impl SearchField {
    /// The user picked a suggestion: with the pointer or with Return.
    #[ljos(signal)]
    fn activated(index: i32);

    /// The user moved to a suggestion of the open popup.
    #[ljos(signal)]
    fn highlighted(index: i32);

    /// Return or Enter.
    #[ljos(signal)]
    fn accepted();

    /// A search is due: on Return, and on every edit of a `live` field.
    #[ljos(signal, name = "searchTriggered")]
    fn search_triggered();

    /// The user changed the text by typing.
    #[ljos(signal, name = "textEdited")]
    fn text_edited();

    #[ljos(signal, name = "searchButtonPressed")]
    fn search_button_pressed();

    #[ljos(signal, name = "clearButtonPressed")]
    fn clear_button_pressed();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init(cx.engine, cx.this)
    }
}

/// What a search field remembers that QML does not see, besides its rows
/// ([`ListState`]).
#[derive(Debug, Default)]
pub(crate) struct SearchState {
    /// The text the field last gave `text` itself: a write of anything
    /// else is the application's.
    own_text: RefCell<Atom>,
    /// The button a press of the pointer is holding.
    held: Cell<Option<Button>>,
    /// The field the search field listens to, and what it hears with.
    listening: RefCell<Option<(ObjectId, Vec<ConnectionId>)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Search,
    Clear,
}

const BUTTONS: [Button; 2] = [Button::Search, Button::Clear];

/// The properties of one of the buttons, which are group properties and
/// have no constants of their own.
#[derive(Debug)]
struct ButtonProps {
    pressed: PropIndex,
    indicator: PropIndex,
    hovered: PropIndex,
    implicit: [PropIndex; 2],
}

fn button_props(button: Button) -> &'static ButtonProps {
    static PROPS: OnceLock<[ButtonProps; 2]> = OnceLock::new();
    let all = PROPS.get_or_init(|| {
        let meta = SearchField::static_meta();
        let p = |name: String| {
            meta.property_index(&name)
                .expect("a search field has the property")
        };
        let of = |group: &str| ButtonProps {
            pressed: p(format!("{group}.pressed")),
            indicator: p(format!("{group}.indicator")),
            hovered: p(format!("{group}.hovered")),
            implicit: [
                p(format!("{group}.implicitIndicatorWidth")),
                p(format!("{group}.implicitIndicatorHeight")),
            ],
        };
        [of("searchIndicator"), of("clearIndicator")]
    });
    match button {
        Button::Search => &all[0],
        Button::Clear => &all[1],
    }
}

fn state_of(engine: &Engine, obj: ObjectId) -> Option<Rc<SearchState>> {
    engine.with::<SearchField, _>(obj, |s| s.state.clone()).ok()
}

fn list_state(engine: &Engine, obj: ObjectId) -> Option<Rc<ListState>> {
    engine.with::<SearchField, _>(obj, |s| s.list.clone()).ok()
}

/// Where a search field keeps its suggestions and its popup.
static LIST: ListKind = ListKind {
    name: "SearchField",
    model: SearchField::SUGGESTION_MODEL.index,
    delegate_model: SearchField::DELEGATE_MODEL.index,
    delegate: SearchField::DELEGATE.index,
    popup: SearchField::POPUP.index,
    count: SearchField::SUGGESTION_COUNT.index,
    text_role: SearchField::TEXT_ROLE,
    other_roles: &[],
    current_index: SearchField::CURRENT_INDEX.index,
    highlighted_index: SearchField::HIGHLIGHTED_INDEX.index,
    state: list_state,
    pick,
    // The popup stays as it is, and so do the current and the highlighted
    // suggestion, whatever rows they then name (read off qml6).
    rows_changed: |_, _, _| {},
    switched: popup_switched,
    shown_at: SearchField::HIGHLIGHTED_INDEX.index,
    hover_highlights: false,
};

fn emit(engine: &Engine, obj: ObjectId, signal: &str) {
    if engine.is_alive(obj) {
        check(engine, signal, engine.emit_by_name(obj, signal, &[]));
    }
}

fn text(engine: &Engine, obj: ObjectId) -> Atom {
    engine.untrack(|| engine.get(obj, SearchField::TEXT).unwrap_or_default())
}

/// Gives `text` a value of the field's own: the popup is left as it is.
fn set_text(engine: &Engine, obj: ObjectId, text: Atom) {
    if let Some(st) = state_of(engine, obj) {
        *st.own_text.borrow_mut() = text.clone();
    }
    list::put(
        &LIST,
        engine,
        obj,
        SearchField::TEXT.index,
        Value::String(text),
    );
}

fn forget_current(engine: &Engine, obj: ObjectId) {
    if int(engine, obj, SearchField::CURRENT_INDEX.index) != -1 {
        list::put(
            &LIST,
            engine,
            obj,
            SearchField::CURRENT_INDEX.index,
            Value::Int(-1),
        );
    }
}

/// Opens the popup when there is a text to suggest for and a suggestion
/// to show, and closes it when the text is gone.
fn suggest(engine: &Engine, obj: ObjectId) {
    if text(engine, obj).is_empty() {
        list::close_popup(&LIST, engine, obj);
    } else if list::rows_of(&LIST, engine, obj) > 0 {
        list::open_popup(&LIST, engine, obj);
    }
}

/// The popup opens on the first suggestion and closes with none.
fn popup_switched(engine: &Engine, obj: ObjectId, open: bool) {
    let row = if open && list::rows_of(&LIST, engine, obj) > 0 {
        0
    } else {
        -1
    };
    list::highlight(&LIST, engine, obj, row, false);
}

/// The user picked a suggestion: it is the current one, and the text is
/// its text.
fn pick(engine: &Engine, obj: ObjectId, index: i32) {
    if int(engine, obj, SearchField::CURRENT_INDEX.index) != index {
        list::put(
            &LIST,
            engine,
            obj,
            SearchField::CURRENT_INDEX.index,
            Value::Int(index),
        );
    }
    if let Ok(row) = usize::try_from(index) {
        set_text(engine, obj, list::text_of(&LIST, engine, obj, row));
    }
    list::emit(engine, obj, "activated", index);
    if engine.is_alive(obj) {
        list::close_popup(&LIST, engine, obj);
    }
}

/// Empties the field, as Escape on a closed popup and the clear button
/// do. Nothing was typed, so nothing is searched for. The current
/// suggestion stays: Qt 6.12 keeps it through Escape, and only the clear
/// button forgets it (`features/controls/search-field.feature`).
fn clear(engine: &Engine, obj: ObjectId) {
    set_text(engine, obj, Atom::EMPTY);
    list::close_popup(&LIST, engine, obj);
}

// ------------------------------------------------------------ the field

/// The field: the content item, when it is one to type in.
fn editor(engine: &Engine, obj: ObjectId) -> Option<ObjectId> {
    engine
        .untrack(|| object(engine, obj, Control::CONTENT_ITEM.index))
        .filter(|c| is_a::<TextInput>(engine, *c))
}

/// The user typed in the field.
fn edited(engine: &Engine, obj: ObjectId, field: ObjectId) {
    if editor(engine, obj) != Some(field) {
        return;
    }
    let typed = match engine.untrack(|| engine.read(field, TextEditor::TEXT.index)) {
        Value::String(s) => s,
        _ => Atom::EMPTY,
    };
    set_text(engine, obj, typed);
    emit(engine, obj, "textEdited");
    forget_current(engine, obj);
    if engine.untrack(|| flag(engine, obj, SearchField::LIVE.index)) {
        emit(engine, obj, "searchTriggered");
    }
    if engine.is_alive(obj) {
        suggest(engine, obj);
    }
}

/// A press on the field shows the suggestions for the text in it again.
fn field_pressed(engine: &Engine, obj: ObjectId, field: ObjectId) {
    if editor(engine, obj) == Some(field) {
        suggest(engine, obj);
    }
}

/// Listens to the field the search field has now.
fn listen(engine: &Engine, obj: ObjectId) {
    let Some(st) = state_of(engine, obj) else {
        return;
    };
    let field = editor(engine, obj);
    if st.listening.borrow().as_ref().map(|(f, _)| *f) == field {
        return;
    }
    if let Some((_, heard)) = st.listening.take() {
        for c in heard {
            engine.disconnect(c);
        }
    }
    let Some(field) = field else {
        return;
    };
    let mut heard = Vec::new();
    type Hook = fn(&Engine, ObjectId, ObjectId);
    let hooks: [(&str, Hook); 2] = [("textEdited", edited), ("pressed", field_pressed)];
    for (signal, then) in hooks {
        // A field that is no `TextField` has no `pressed`.
        if signal == "pressed" && !is_a::<crate::text_field::TextField>(engine, field) {
            continue;
        }
        match engine.connect_by_name(field, signal, move |e, _| {
            if e.is_alive(obj) {
                then(e, obj, field);
            }
        }) {
            Ok(c) => heard.push(c),
            Err(err) => check(engine, "contentItem", Err(err)),
        }
    }
    *st.listening.borrow_mut() = Some((field, heard));
    // The field is where the Tab key stops; the search field is not.
    if is_unset(engine, field, Item::ACTIVE_FOCUS_ON_TAB.index) {
        let r = engine.write_derived(field, Item::ACTIVE_FOCUS_ON_TAB.index, Value::Bool(true));
        check(engine, "contentItem", r);
    }
}

// ----------------------------------------------------------------- init

fn init(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    for button in BUTTONS {
        let b = button_props(button);
        manage_part(engine, obj, b.indicator, PartKind::Free)?;
        for (i, size) in [Item::IMPLICIT_WIDTH.index, Item::IMPLICIT_HEIGHT.index]
            .into_iter()
            .enumerate()
        {
            let indicator = b.indicator;
            engine.bind_initial(obj, b.implicit[i], move |e| {
                match object(e, obj, indicator) {
                    Some(part) if is_item(e, part) => Value::Real(num(e, part, size)),
                    _ => Value::Real(0.0),
                }
            })?;
        }
    }
    list::drop_unused_popups(&LIST, engine, obj);
    list::make_delegate_model(&LIST, engine, obj)?;
    let adopt = move |e: &Engine| {
        list::adopt_model(&LIST, e, obj);
        list::model_adopted(&LIST, e, obj);
    };
    // Heard before the first one is taken: a `suggestionModel` that reads
    // `suggestionCount` changes as that is told.
    engine.watch(obj, SearchField::SUGGESTION_MODEL.index, move |e, _| {
        adopt(e)
    })?;
    on_model_made(engine, obj, SearchField::SUGGESTION_MODEL.index, adopt)?;
    engine.warn_if_read_back(
        obj,
        SearchField::SUGGESTION_MODEL.index,
        SearchField::SUGGESTION_COUNT.index,
    );
    adopt(engine);
    engine.watch(obj, SearchField::TEXT_ROLE.index, move |e, _| {
        list::notify_rows(&LIST, e, obj)
    })?;

    // A text the application gives shows its suggestions, as one typed
    // does.
    if let Some(st) = state_of(engine, obj) {
        *st.own_text.borrow_mut() = text(engine, obj);
    }
    engine.watch(obj, SearchField::TEXT.index, move |e, v| {
        let Some(st) = state_of(e, obj) else {
            return;
        };
        let now = match v {
            Value::String(s) => s.clone(),
            _ => Atom::EMPTY,
        };
        if *st.own_text.borrow() == now {
            return;
        }
        *st.own_text.borrow_mut() = now;
        suggest(e, obj);
    })?;

    listen(engine, obj);
    engine.watch(obj, Control::CONTENT_ITEM.index, move |e, _| listen(e, obj))?;

    // The keyboard that comes to the search field goes on to the field.
    engine.watch(obj, Item::ACTIVE_FOCUS.index, move |e, v| {
        if v.to_boolean()
            && let Some(field) = editor(e, obj)
            && !e.untrack(|| flag(e, field, Item::ACTIVE_FOCUS.index))
        {
            force_active_focus(e, field, focus_reason(e, obj));
        }
    })?;

    list::follow_popup(&LIST, engine, obj)?;
    // The popup does not outlive the field's being usable, nor its having
    // the keyboard.
    for p in [
        Item::ENABLED.index,
        Item::VISIBLE.index,
        Item::ACTIVE_FOCUS.index,
    ] {
        engine.watch(obj, p, move |e, v| {
            if !v.to_boolean() {
                cancel(e, obj);
                list::close_popup(&LIST, e, obj);
            }
        })?;
    }
    Ok(())
}

// ---------------------------------------------------------------- input

/// Whether the point, in the field's own coordinates, is on the item.
fn in_item(engine: &Engine, item: ObjectId, at: kurbo::Point) -> bool {
    let x = num(engine, item, Item::X.index);
    let y = num(engine, item, Item::Y.index);
    let w = num(engine, item, Item::WIDTH.index);
    let h = num(engine, item, Item::HEIGHT.index);
    at.x >= x && at.x < x + w && at.y >= y && at.y < y + h
}

/// The button the point is on: one that is shown and enabled.
fn button_at(engine: &Engine, obj: ObjectId, at: kurbo::Point) -> Option<Button> {
    engine.untrack(|| {
        BUTTONS.into_iter().find(|b| {
            object(engine, obj, button_props(*b).indicator).is_some_and(|part| {
                is_item(engine, part)
                    && flag(engine, part, Item::VISIBLE.index)
                    && flag(engine, part, Item::ENABLED.index)
                    && in_item(engine, part, at)
            })
        })
    })
}

/// Sets one flag of each button: on for `on`'s, off for the other.
fn set_buttons(
    engine: &Engine,
    obj: ObjectId,
    flag_of: fn(&ButtonProps) -> PropIndex,
    on: Option<Button>,
) {
    for b in BUTTONS {
        let r = set_computed(
            engine,
            obj,
            flag_of(button_props(b)),
            Value::Bool(on == Some(b)),
        );
        check(engine, "SearchField", r);
    }
}

/// A button does what it does when it is pressed, not when it is let go
/// (read off qml6). The keyboard stays in the field.
fn press(engine: &Engine, obj: ObjectId, ev: &PointerEvent, at: kurbo::Point) -> bool {
    if !takes_input(engine, obj) || !is_left(ev) {
        return false;
    }
    let Some(st) = state_of(engine, obj) else {
        return false;
    };
    force_active_focus(engine, obj, FocusReason::Mouse);
    let button = button_at(engine, obj, at);
    st.held.set(button);
    set_buttons(engine, obj, |b| b.pressed, button);
    match button {
        Some(Button::Search) => {
            list::close_popup(&LIST, engine, obj);
            emit(engine, obj, "searchButtonPressed");
        }
        Some(Button::Clear) => {
            clear(engine, obj);
            forget_current(engine, obj);
            emit(engine, obj, "clearButtonPressed");
        }
        // The field around the text, as the text itself.
        None => suggest(engine, obj),
    }
    true
}

fn moved(engine: &Engine, obj: ObjectId, _ev: &PointerEvent, at: kurbo::Point) {
    let Some(held) = state_of(engine, obj).and_then(|st| st.held.get()) else {
        return;
    };
    // Off the button it is no longer pressed; back on it, it is again.
    let on = (button_at(engine, obj, at) == Some(held)).then_some(held);
    set_buttons(engine, obj, |b| b.pressed, on);
}

fn release(engine: &Engine, obj: ObjectId, _ev: &PointerEvent, _at: kurbo::Point) {
    cancel(engine, obj);
}

fn cancel(engine: &Engine, obj: ObjectId) {
    if let Some(st) = state_of(engine, obj)
        && st.held.take().is_some()
    {
        set_buttons(engine, obj, |b| b.pressed, None);
    }
}

fn hover_field(engine: &Engine, obj: ObjectId, over: bool) {
    hover(engine, obj, over);
    if !over {
        set_buttons(engine, obj, |b| b.hovered, None);
    }
}

/// The pointer moved over the field: the button it is on is hovered.
fn hover_moved(engine: &Engine, obj: ObjectId, at: kurbo::Point) {
    let wanted = engine.untrack(|| flag(engine, obj, Control::HOVER_ENABLED.index));
    let on = button_at(engine, obj, at).filter(|_| wanted);
    set_buttons(engine, obj, |b| b.hovered, on);
}

/// The keys the field does not take itself reach the search field: Up,
/// Down, Escape, and Return after the field has said `accepted`.
fn key_press(engine: &Engine, obj: ObjectId, ev: &KeyEvent) -> bool {
    if !takes_input(engine, obj) {
        return false;
    }
    let open = list::is_open(&LIST, engine, obj);
    match ev.key {
        key::UP | key::DOWN if open => {
            let rows = list::rows_of(&LIST, engine, obj) as i32;
            let from = int(engine, obj, SearchField::HIGHLIGHTED_INDEX.index);
            let to = if ev.key == key::UP {
                (from - 1).max(0)
            } else {
                (from + 1).min(rows - 1)
            };
            if to != from && to >= 0 {
                list::highlight(&LIST, engine, obj, to, true);
            }
            true
        }
        key::RETURN | key::ENTER => {
            let row = int(engine, obj, SearchField::HIGHLIGHTED_INDEX.index);
            if open && row >= 0 {
                pick(engine, obj, row);
            } else if open {
                list::close_popup(&LIST, engine, obj);
            }
            emit(engine, obj, "accepted");
            emit(engine, obj, "searchTriggered");
            true
        }
        key::ESCAPE if open => list::escape(&LIST, engine, obj),
        key::ESCAPE if !text(engine, obj).is_empty() => {
            clear(engine, obj);
            true
        }
        _ => false,
    }
}

pub(crate) fn register(engine: &Engine) {
    let meta = || MetaRef::Static(SearchField::static_meta());
    register_pointer_item(
        engine,
        meta(),
        PointerItem {
            press,
            moved,
            release,
            cancel,
            hover: hover_field,
        },
    );
    register_hover_move(engine, meta(), hover_moved);
    register_key_item(
        engine,
        meta(),
        KeyItem {
            shortcut_override: no_key,
            press: key_press,
            release: no_key,
        },
    );
    // The field has the keyboard on the search field's behalf.
    register_focus_scope(engine, meta());
}
