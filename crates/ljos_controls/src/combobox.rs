//! `ComboBox` and `ItemDelegate` (QtQuick.Templates).
//!
//! A combo box shows one row of a model and has a popup with a delegate
//! for every row. An `editable` one has a field to type in as its content
//! item: what is typed is `editText`, a row that starts with it completes
//! it, and Return accepts it.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-combobox.html and
//! `-itemdelegate.html`. What a click, a key and the wheel do, what a
//! change of the model does to the current row, and how `find` reads its
//! flags were read off a running Qt 6.11.2; `features/controls/
//! combobox.feature`, `combobox-pointer.feature` and
//! `combobox-editable.feature` pin them.
//!
//! `delegateModel` is a `DelegateModel` of the rows and the delegate,
//! which the combo box feeds once its popup has opened. A popup whose
//! content item is a view (the Basic style's is a `ListView` on that
//! model) makes the delegates of the rows it shows; under any other
//! content item the combo box makes one for every row itself, as children
//! of that item in the order of the rows.
//!
//! `implicitContentWidth` is the content item's implicit width, or the
//! width its field needs for the widest row (`implicitContentWidthPolicy`).
//! When that is measured was read off a running Qt 6.12.1;
//! `features/controls/combobox-widest-text.feature` pins it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use ljos_a11y::NodeData;
use ljos_engine::{
    Atom, ConnectionId, Cx, DelegateSource, Engine, EngineError, Font, LjosObject, LjosType,
    MetaRef, ModelChange, ObjectId, PropIndex, Value, WriteKind, ljos_impl,
};
use ljos_quick::flickable::{WheelItem, register_wheel_item};
use ljos_quick::focus::{
    FocusReason, focus_reason, force_active_focus, register_focus_scope, scope_focus_item,
};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::text_input::{input_method_hint, last_edit_typed, widest_line};
use ljos_quick::{
    AccessibleAction, AccessibleItem, Item, KeyEvent, PointerEvent, PointerItem, TextEditor,
    TextInput, TextStyle, WheelEvent, contains_point, is_item, register_accessible_item,
    register_pointer_item, shown_text_style,
};
use ljos_render::kurbo;

use crate::button::AbstractButton;
use crate::control::{Control, focus_policy, hover, is_left, no_key, takes_input};
use crate::parts::{PartKind, manage_part};
use crate::popup::Popup;
use crate::popup_list::{self as list, ListKind, ListState, int};
use crate::util::{
    bind_default, check, flag, is_a, is_unset, num, object, on_model_made, set_computed,
    set_derived, warn,
};

/// `Qt.MatchFlag`, as `find` reads it.
mod match_flag {
    pub const CONTAINS: i32 = 1;
    pub const STARTS_WITH: i32 = 2;
    pub const ENDS_WITH: i32 = 3;
    pub const REGULAR_EXPRESSION: i32 = 4;
    pub const WILDCARD: i32 = 5;
    /// The bits that say how to compare.
    pub const HOW: i32 = 0x0f;
    pub const CASE_SENSITIVE: i32 = 16;
}

/// `ComboBox.implicitContentWidthPolicy`.
mod width_policy {
    /// The width of the widest row, measured again with the rows.
    pub const WIDEST_TEXT: i32 = 1;
    /// The same, measured once: when the combo box first has rows.
    pub const WIDEST_TEXT_WHEN_COMPLETED: i32 = 2;
}

// --------------------------------------------------------- ItemDelegate

/// `ItemDelegate`: a button that is one row of a list.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "ItemDelegate", extends = AbstractButton)]
pub struct ItemDelegate {
    #[ljos(base)]
    pub button: AbstractButton,
    /// The row is the one the keys or the pointer are on.
    #[ljos(notify)]
    pub highlighted: bool,
}

impl Default for ItemDelegate {
    fn default() -> Self {
        let mut button = AbstractButton::default();
        // `Qt.NoFocus`: the keyboard stays with the view the row is in.
        button.control.focus_policy = focus_policy::NONE;
        Self {
            button,
            highlighted: false,
        }
    }
}

// ------------------------------------------------------------- ComboBox

/// What a combo box remembers that QML does not see, besides its rows
/// ([`ListState`]).
#[derive(Debug, Default)]
pub(crate) struct ComboState {
    /// The value the combo box last gave `currentValue`: a write of
    /// anything else is the application's.
    own_value: RefCell<Value>,
    /// A press of the pointer that landed on the combo box has not ended.
    held: Cell<bool>,
    /// Space, Return or Enter is down.
    key_held: Cell<bool>,
    /// The field the combo box listens to, and what it hears with.
    listening: RefCell<Option<(ObjectId, Vec<ConnectionId>)>>,
    /// The rows are taken: what `implicitContentWidthPolicy` asks for can
    /// be measured.
    made: Cell<bool>,
    /// `implicitContentWidth` is bound to what [`follow_widest`] says.
    sized: Cell<bool>,
    /// `WidestTextWhenCompleted` measured rows, which it does once.
    measured_once: Cell<bool>,
    /// The width of the widest row, and what it was measured with. None
    /// once a row changed.
    widest: RefCell<Option<Widest>>,
}

#[derive(Debug)]
struct Widest {
    role: Atom,
    font: Arc<Font>,
    style: TextStyle,
    width: f64,
}

fn combo_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "ImplicitContentWidthPolicy",
        vec![
            ("ContentItemImplicitWidth", 0),
            ("WidestText", 1),
            ("WidestTextWhenCompleted", 2),
        ],
    )]
}

/// `ComboBox`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "ComboBox",
    extends = Control,
    enums = combo_enums
)]
pub struct ComboBox {
    #[ljos(base)]
    pub control: Control,
    #[ljos(notify, readonly)]
    pub count: i32,
    /// A number, a list or a model object: what `Repeater` takes.
    #[ljos(notify)]
    pub model: Value,
    /// A `DelegateModel`: the model of the popup's list. It says it
    /// changed whenever a row did, which is what a binding on `textAt` or
    /// `valueAt` waits for.
    #[ljos(notify, readonly)]
    pub delegate_model: Value,
    #[ljos(notify, readonly)]
    pub pressed: bool,
    /// The row of the open popup the keys or the pointer are on.
    #[ljos(notify, readonly)]
    pub highlighted_index: i32,
    #[ljos(notify)]
    pub current_index: i32,
    #[ljos(notify, readonly)]
    pub current_text: Atom,
    /// Follows `currentText` until it is given a value.
    #[ljos(notify)]
    pub display_text: Atom,
    #[ljos(notify)]
    pub text_role: Atom,
    #[ljos(notify)]
    pub value_role: Atom,
    /// Writing it makes the row that has the value current.
    #[ljos(notify)]
    pub current_value: Value,
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    #[ljos(notify, holds = "Item")]
    pub indicator: Option<ObjectId>,
    #[ljos(notify, holds = "Popup")]
    pub popup: Option<ObjectId>,
    #[ljos(notify)]
    pub flat: bool,
    /// Follows `pressed` and the popup until it is given a value.
    #[ljos(notify)]
    pub down: bool,
    #[ljos(notify)]
    pub editable: bool,
    #[ljos(notify)]
    pub edit_text: Atom,
    #[ljos(notify)]
    pub validator: Option<ObjectId>,
    #[ljos(notify, flags = "Qt.InputMethodHints")]
    pub input_method_hints: i32,
    #[ljos(notify, readonly)]
    pub input_method_composing: bool,
    #[ljos(notify, readonly)]
    pub acceptable_input: bool,
    #[ljos(notify)]
    pub select_text_by_mouse: bool,
    #[ljos(notify, readonly)]
    pub implicit_indicator_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_indicator_height: f64,
    /// What `implicitContentWidth` is ([`width_policy`]).
    #[ljos(
        notify,
        change = width_policy_changed,
        enumeration = "ImplicitContentWidthPolicy"
    )]
    pub implicit_content_width_policy: i32,
    #[ljos(skip)]
    pub(crate) state: Rc<ComboState>,
    #[ljos(skip)]
    pub(crate) list: Rc<ListState>,
}

impl Default for ComboBox {
    fn default() -> Self {
        // `Qt.StrongFocus`: a combo box takes the keyboard on a click and
        // on Tab.
        let mut control = Control {
            focus_policy: focus_policy::STRONG,
            ..Control::default()
        };
        control.item.active_focus_on_tab = true;
        Self {
            control,
            count: 0,
            model: Value::Undefined,
            delegate_model: Value::Null,
            pressed: false,
            highlighted_index: -1,
            current_index: -1,
            current_text: Atom::EMPTY,
            display_text: Atom::EMPTY,
            text_role: Atom::EMPTY,
            value_role: Atom::EMPTY,
            current_value: Value::Undefined,
            delegate: None,
            indicator: None,
            popup: None,
            flat: false,
            down: false,
            editable: false,
            edit_text: Atom::EMPTY,
            validator: None,
            // What is typed is completed from the rows, not by the
            // keyboard.
            input_method_hints: input_method_hint::NO_PREDICTIVE_TEXT,
            input_method_composing: false,
            acceptable_input: true,
            select_text_by_mouse: false,
            implicit_indicator_width: 0.0,
            implicit_indicator_height: 0.0,
            implicit_content_width_policy: 0,
            state: Rc::default(),
            list: Rc::default(),
        }
    }
}

#[ljos_impl]
impl ComboBox {
    /// The user picked a row: with the pointer, with the keys or with the
    /// wheel. The row may be the one that was current already.
    #[ljos(signal)]
    fn activated(index: i32);

    /// The user moved to a row of the open popup.
    #[ljos(signal)]
    fn highlighted(index: i32);

    /// Return in the field of an editable combo box, when the text is
    /// acceptable.
    #[ljos(signal)]
    fn accepted();

    /// What the Down key does: the next row becomes current, or
    /// highlighted while the popup is open.
    #[ljos(invokable, name = "incrementCurrentIndex")]
    fn increment_current_index(cx: &Cx) -> Result<(), EngineError> {
        step(cx.engine, cx.this, Step::Next);
        Ok(())
    }

    #[ljos(invokable, name = "decrementCurrentIndex")]
    fn decrement_current_index(cx: &Cx) -> Result<(), EngineError> {
        step(cx.engine, cx.this, Step::Previous);
        Ok(())
    }

    /// The first row whose text matches `text` the way `flags` (a
    /// `Qt.MatchFlag`) says; -1 when none does.
    #[ljos(invokable)]
    fn find(cx: &Cx, text: Value, flags: Value) -> Value {
        let (e, combo) = (cx.engine, cx.this);
        depend_on_rows(e, combo);
        let flags = match flags {
            Value::Undefined => 0,
            f => f.to_number() as i32,
        };
        let wanted = e.to_js_string(&text);
        Value::Int(find(e, combo, wanted.as_str(), flags))
    }

    /// The row whose value is `value`; -1 when none has it.
    #[ljos(invokable, reads_only, name = "indexOfValue")]
    fn index_of_value(cx: &Cx, value: Value) -> Value {
        depend_on_rows(cx.engine, cx.this);
        Value::Int(index_of_value(cx.engine, cx.this, &value))
    }

    /// Selects the text of the field.
    #[ljos(invokable, name = "selectAll")]
    fn select_all(cx: &Cx) -> Result<(), EngineError> {
        match editor(cx.engine, cx.this) {
            Some(field) => cx
                .engine
                .invoke_by_name(field, "selectAll", &[])
                .map(|_| ()),
            None => Ok(()),
        }
    }

    #[ljos(invokable, reads_only, name = "textAt")]
    fn text_at(cx: &Cx, index: Value) -> Value {
        let (e, combo) = (cx.engine, cx.this);
        depend_on_rows(e, combo);
        let text = row_arg(&index).map_or(Atom::EMPTY, |row| text_of(e, combo, row));
        Value::String(text)
    }

    #[ljos(invokable, reads_only, name = "valueAt")]
    fn value_at(cx: &Cx, index: Value) -> Value {
        let (e, combo) = (cx.engine, cx.this);
        depend_on_rows(e, combo);
        row_arg(&index).map_or(Value::Undefined, |row| value_of(e, combo, row))
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_combo(cx.engine, cx.this)
    }
}

fn state_of(engine: &Engine, combo: ObjectId) -> Option<Rc<ComboState>> {
    engine.with::<ComboBox, _>(combo, |c| c.state.clone()).ok()
}

fn list_state(engine: &Engine, combo: ObjectId) -> Option<Rc<ListState>> {
    engine.with::<ComboBox, _>(combo, |c| c.list.clone()).ok()
}

/// Where a combo box keeps its rows and its popup.
static LIST: ListKind = ListKind {
    name: "ComboBox",
    model: ComboBox::MODEL.index,
    delegate_model: ComboBox::DELEGATE_MODEL.index,
    delegate: ComboBox::DELEGATE.index,
    popup: ComboBox::POPUP.index,
    count: ComboBox::COUNT.index,
    text_role: ComboBox::TEXT_ROLE,
    other_roles: &[ComboBox::VALUE_ROLE.index],
    current_index: ComboBox::CURRENT_INDEX.index,
    highlighted_index: ComboBox::HIGHLIGHTED_INDEX.index,
    state: list_state,
    pick,
    rows_changed: model_changed,
    switched: popup_switched,
    shown_at: ComboBox::CURRENT_INDEX.index,
    hover_highlights: true,
};

fn rows(engine: &Engine, combo: ObjectId) -> usize {
    list::rows_of(&LIST, engine, combo)
}

fn depend_on_rows(engine: &Engine, combo: ObjectId) {
    list::depend_on_rows(&LIST, engine, combo);
}

fn row_arg(index: &Value) -> Option<usize> {
    let n = index.as_number()?;
    (n >= 0.0 && n.is_finite()).then_some(n as usize)
}

fn is_open(engine: &Engine, combo: ObjectId) -> bool {
    list::is_open(&LIST, engine, combo)
}

fn put(engine: &Engine, combo: ObjectId, prop: PropIndex, v: Value) {
    list::put(&LIST, engine, combo, prop, v);
}

fn text_of(engine: &Engine, combo: ObjectId, row: usize) -> Atom {
    list::text_of(&LIST, engine, combo, row)
}

fn open_popup(engine: &Engine, combo: ObjectId) {
    list::open_popup(&LIST, engine, combo);
}

fn close_popup(engine: &Engine, combo: ObjectId) {
    list::close_popup(&LIST, engine, combo);
}

fn highlight(engine: &Engine, combo: ObjectId, index: i32, by_user: bool) {
    list::highlight(&LIST, engine, combo, index, by_user);
}

fn value_of(engine: &Engine, combo: ObjectId, row: usize) -> Value {
    let Some(model) = list_state(engine, combo).and_then(|s| s.model()) else {
        return Value::Undefined;
    };
    if row >= model.row_count() {
        return Value::Undefined;
    }
    let role = engine.untrack(|| engine.get(combo, ComboBox::VALUE_ROLE).unwrap_or_default());
    if role.is_empty() && model.delegate_source() == DelegateSource::Rows {
        // The items of an `ObjectModel` are no values (Qt 6.12).
        return Value::Undefined;
    }
    engine.row_value(&*model, row, role.as_str())
}

/// `==` as far as a value of a row goes: numbers, strings and booleans
/// compare by what they say, anything else by what it is.
fn same_value(a: &Value, b: &Value) -> bool {
    if a.strict_equals(b) {
        return true;
    }
    let plain = |v: &Value| {
        matches!(
            v,
            Value::Bool(_) | Value::Int(_) | Value::Real(_) | Value::String(_)
        )
    };
    if !plain(a) || !plain(b) {
        return false;
    }
    match (a, b) {
        (Value::String(_), Value::String(_)) => false,
        (Value::String(s), n) | (n, Value::String(s)) => {
            s.as_str().trim().parse::<f64>().ok() == Some(n.to_number())
        }
        _ => a.to_number() == b.to_number(),
    }
}

fn index_of_value(engine: &Engine, combo: ObjectId, value: &Value) -> i32 {
    if matches!(value, Value::Undefined | Value::Null) {
        return -1;
    }
    let rows = rows(engine, combo);
    (0..rows)
        .find(|row| same_value(&value_of(engine, combo, *row), value))
        .map_or(-1, |row| row as i32)
}

/// Whether `text` matches `pattern`, in which `*` stands for any run of
/// characters and `?` for any one.
fn wildcard(pattern: &[char], text: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => (0..=text.len()).any(|skip| wildcard(rest, &text[skip..])),
        Some(('?', rest)) => !text.is_empty() && wildcard(rest, &text[1..]),
        Some((c, rest)) => text.first() == Some(c) && wildcard(rest, &text[1..]),
    }
}

fn find(engine: &Engine, combo: ObjectId, wanted: &str, flags: i32) -> i32 {
    let how = flags & match_flag::HOW;
    if how == match_flag::REGULAR_EXPRESSION {
        warn(
            engine,
            "ComboBox.find: Qt.MatchRegularExpression is not supported",
        );
        return -1;
    }
    // Looking exactly compares the strings as they are, whatever the
    // flag for the case says (checked on qml6).
    let fold = how != 0 && flags & match_flag::CASE_SENSITIVE == 0;
    let cased = |s: &str| if fold { s.to_lowercase() } else { s.to_owned() };
    let wanted = cased(wanted);
    let pattern: Vec<char> = wanted.chars().collect();
    let rows = rows(engine, combo);
    (0..rows)
        .find(|row| {
            let text = cased(text_of(engine, combo, *row).as_str());
            match how {
                match_flag::CONTAINS => text.contains(&wanted),
                match_flag::STARTS_WITH => text.starts_with(&wanted),
                match_flag::ENDS_WITH => text.ends_with(&wanted),
                match_flag::WILDCARD => wildcard(&pattern, &text.chars().collect::<Vec<char>>()),
                // Exactly (0) and as a fixed string (8): the whole text.
                _ => text == wanted,
            }
        })
        .map_or(-1, |row| row as i32)
}

/// Shows the row `currentIndex` names: its text and its value, or none
/// where the index names no row.
fn refresh(engine: &Engine, combo: ObjectId) {
    let Some(st) = state_of(engine, combo) else {
        return;
    };
    let current = int(engine, combo, ComboBox::CURRENT_INDEX.index);
    let (text, value) = match usize::try_from(current) {
        Ok(row) if row < rows(engine, combo) => {
            (text_of(engine, combo, row), value_of(engine, combo, row))
        }
        _ => (Atom::EMPTY, Value::Undefined),
    };
    let r = set_computed(
        engine,
        combo,
        ComboBox::CURRENT_TEXT.index,
        Value::String(text),
    );
    check(engine, "currentText", r);
    *st.own_value.borrow_mut() = value.clone();
    put(engine, combo, ComboBox::CURRENT_VALUE.index, value);
}

fn set_current(engine: &Engine, combo: ObjectId, index: i32) {
    put(
        engine,
        combo,
        ComboBox::CURRENT_INDEX.index,
        Value::Int(index),
    );
    // Now, not when the watch gets to it: what is said next (`activated`)
    // finds the row's text in place.
    refresh(engine, combo);
}

/// Takes the rows of `model`. With `restart` the first row becomes
/// current, as Qt does for a model given after the combo box was made.
fn adopt_model(engine: &Engine, combo: ObjectId, restart: bool) {
    list::adopt_model(&LIST, engine, combo);
    // A bound index that the same change ran again is evaluated after the
    // reset on Qt, so it keeps the row it names.
    if restart && !engine.ran_this_change(combo, ComboBox::CURRENT_INDEX.index) {
        let first = if rows(engine, combo) > 0 { 0 } else { -1 };
        put(
            engine,
            combo,
            ComboBox::CURRENT_INDEX.index,
            Value::Int(first),
        );
    }
    refresh(engine, combo);
    if let Some(st) = state_of(engine, combo) {
        st.widest.take();
        st.made.set(true);
        measure_rows(engine, combo, &st);
    }
    list::model_adopted(&LIST, engine, combo);
}

/// The model's rows changed. The index stays where it is, whatever row
/// it then names, except that an emptied model has no current row.
fn model_changed(engine: &Engine, combo: ObjectId, change: &ModelChange) {
    if rows(engine, combo) == 0 {
        put(engine, combo, ComboBox::CURRENT_INDEX.index, Value::Int(-1));
    }
    refresh(engine, combo);
    let Some(st) = state_of(engine, combo) else {
        return;
    };
    st.widest.take();
    // Qt 6.12: rows that come, go or move are measured. A row whose text
    // changed is not, until something else has the rows measured.
    if matches!(
        change,
        ModelChange::RowsInserted { .. }
            | ModelChange::RowsRemoved { .. }
            | ModelChange::RowsMoved { .. }
            | ModelChange::ModelReset
    ) {
        measure_rows(engine, combo, &st);
    }
}

// ------------------------------------------------------ the widest row

/// Qt 6.12: a combo box that goes back to its content item's implicit
/// width keeps the width it has until that item's next changes.
fn width_policy_changed(cx: &Cx<'_>, _: PropIndex) {
    if let Some(st) = state_of(cx.engine, cx.this)
        && st.made.get()
    {
        measure_rows(cx.engine, cx.this, &st);
    }
}

fn policy_of(engine: &Engine, combo: ObjectId) -> i32 {
    int(engine, combo, ComboBox::IMPLICIT_CONTENT_WIDTH_POLICY.index)
}

/// Makes `implicitContentWidth` the width of the widest row, where the
/// policy wants that now.
fn measure_rows(engine: &Engine, combo: ObjectId, st: &Rc<ComboState>) {
    match policy_of(engine, combo) {
        width_policy::WIDEST_TEXT => {}
        width_policy::WIDEST_TEXT_WHEN_COMPLETED if !st.measured_once.get() => {
            st.measured_once.set(rows(engine, combo) > 0);
        }
        _ => return,
    }
    let width = engine.untrack(|| widest_content(engine, combo, st));
    let r = if st.sized.replace(true) {
        set_derived(
            engine,
            combo,
            Control::IMPLICIT_CONTENT_WIDTH.index,
            Value::Real(width),
        )
    } else {
        follow_widest(engine, combo, st, width)
    };
    check(engine, "implicitContentWidth", r);
}

/// Has `implicitContentWidth` start at `width` and follow the content item
/// from there: the widest row in a new one, or in one whose implicit width
/// changed, for `WidestText`, and else its implicit width. Bound with the
/// first measurement, so a combo box without a policy has nothing for it.
fn follow_widest(
    engine: &Engine,
    combo: ObjectId,
    st: &Rc<ComboState>,
    width: f64,
) -> Result<(), EngineError> {
    let st = Rc::downgrade(st);
    let mut start = Some(width);
    engine.bind_initial(combo, Control::IMPLICIT_CONTENT_WIDTH.index, move |e| {
        let own = object(e, combo, Control::CONTENT_ITEM.index)
            .filter(|c| is_item(e, *c))
            .map_or(0.0, |c| num(e, c, Item::IMPLICIT_WIDTH.index));
        Value::Real(match (start.take(), st.upgrade()) {
            (Some(width), _) => width,
            (None, Some(st)) if policy_of(e, combo) == width_policy::WIDEST_TEXT => {
                e.untrack(|| widest_content(e, combo, &st))
            }
            _ => own,
        })
    })
}

/// The implicit width the content item would have with the widest row in
/// it. That is a field's to have: under any other content item it is 0,
/// and so it is without rows.
fn widest_content(engine: &Engine, combo: ObjectId, st: &ComboState) -> f64 {
    let rows = rows(engine, combo);
    let Some(field) = editor(engine, combo).filter(|_| rows > 0) else {
        return 0.0;
    };
    let font = match engine.read(field, TextEditor::FONT.index) {
        Value::Font(f) => f,
        _ => Arc::default(),
    };
    let style = shown_text_style(engine, &font);
    let role = engine.get(combo, ComboBox::TEXT_ROLE).unwrap_or_default();
    let known = st
        .widest
        .borrow()
        .as_ref()
        .filter(|w| w.role == role && w.font == font && w.style == style)
        .map(|w| w.width);
    let width = known.unwrap_or_else(|| {
        let texts = (0..rows).map(|row| text_of(engine, combo, row));
        let width = widest_line(&font, &style, texts);
        *st.widest.borrow_mut() = Some(Widest {
            role,
            font,
            style,
            width,
        });
        width
    });
    width
        + num(engine, field, TextEditor::LEFT_PADDING.index)
        + num(engine, field, TextEditor::RIGHT_PADDING.index)
}

/// The user chose a row of the open popup.
fn pick(engine: &Engine, combo: ObjectId, index: i32) {
    if int(engine, combo, ComboBox::CURRENT_INDEX.index) != index {
        set_current(engine, combo, index);
    }
    list::emit(engine, combo, "activated", index);
    if engine.is_alive(combo) {
        close_popup(engine, combo);
    }
}

#[derive(Clone, Copy)]
enum Step {
    Previous,
    Next,
    First,
    Last,
    /// The next row whose text starts with the character, going round.
    Letter(char),
}

/// Moves on from the highlighted row of the open popup, or from the
/// current row of a closed one, which the user is then said to have
/// activated. True if there was a row to move to.
fn step(engine: &Engine, combo: ObjectId, step: Step) -> bool {
    let rows = rows(engine, combo) as i32;
    let open = is_open(engine, combo);
    let from = if open {
        int(engine, combo, ComboBox::HIGHLIGHTED_INDEX.index)
    } else {
        int(engine, combo, ComboBox::CURRENT_INDEX.index)
    };
    let to = match step {
        Step::Previous if from > 0 => from - 1,
        Step::Next if from < rows - 1 => from + 1,
        Step::First if rows > 0 => 0,
        Step::Last if rows > 0 => rows - 1,
        Step::Letter(c) => {
            let starts = |row: &i32| {
                text_of(engine, combo, *row as usize)
                    .as_str()
                    .chars()
                    .next()
                    .is_some_and(|first| first.to_lowercase().eq(c.to_lowercase()))
            };
            let after = from.max(-1) + 1;
            (after..rows)
                .chain(0..after.min(rows))
                .find(starts)
                .unwrap_or(from)
        }
        _ => from,
    };
    if to == from {
        return false;
    }
    if open {
        highlight(engine, combo, to, true);
    } else {
        set_current(engine, combo, to);
        list::emit(engine, combo, "activated", to);
    }
    true
}

/// The popup opened or closed: it opens with the current row highlighted
/// and closes with none.
fn popup_switched(engine: &Engine, combo: ObjectId, open: bool) {
    let row = if open {
        int(engine, combo, ComboBox::CURRENT_INDEX.index)
    } else {
        -1
    };
    highlight(engine, combo, row, false);
}

// ------------------------------------------------------------ the field

/// The field of the combo box: its content item, when that is one to
/// type in.
fn editor(engine: &Engine, combo: ObjectId) -> Option<ObjectId> {
    engine
        .untrack(|| object(engine, combo, Control::CONTENT_ITEM.index))
        .filter(|c| is_a::<TextInput>(engine, *c))
}

fn is_editable(engine: &Engine, combo: ObjectId) -> bool {
    engine.untrack(|| flag(engine, combo, ComboBox::EDITABLE.index))
}

fn text_in(engine: &Engine, field: ObjectId) -> String {
    match engine.untrack(|| engine.read(field, TextEditor::TEXT.index)) {
        Value::String(s) => s.to_string(),
        _ => String::new(),
    }
}

/// The first row whose text is `wanted`, whatever the case of its
/// letters; with `starts`, the first that starts with it.
fn row_like(engine: &Engine, combo: ObjectId, wanted: &str, starts: bool) -> Option<usize> {
    let wanted = wanted.to_lowercase();
    let rows = rows(engine, combo);
    (0..rows).find(|row| {
        let text = text_of(engine, combo, *row).as_str().to_lowercase();
        if starts {
            text.starts_with(&wanted)
        } else {
            text == wanted
        }
    })
}

/// Something was typed into the field: it is the edit text, and a row
/// that starts with it completes it. The completion is selected, so the
/// next character goes over it. A key that takes characters away
/// completes nothing (read off qml6).
fn edited(engine: &Engine, combo: ObjectId, field: ObjectId) {
    if editor(engine, combo) != Some(field) || !is_editable(engine, combo) {
        return;
    }
    engine.untrack(|| {
        let typed = text_in(engine, field);
        let at_end = int(engine, field, TextEditor::CURSOR_POSITION.index)
            == int(engine, field, TextEditor::LENGTH.index);
        let rest = (last_edit_typed(engine, field) && at_end && !typed.is_empty())
            .then(|| row_like(engine, combo, &typed, true))
            .flatten()
            .map(|row| text_of(engine, combo, row))
            .and_then(|full| {
                // What was typed stays as it was typed: "t" becomes "two".
                let rest: String = full.as_str().chars().skip(typed.chars().count()).collect();
                (!rest.is_empty()).then_some(rest)
            });
        let Some(rest) = rest else {
            put(
                engine,
                combo,
                ComboBox::EDIT_TEXT.index,
                Value::String(Atom::from(typed.as_str())),
            );
            return;
        };
        let shown = format!("{typed}{rest}");
        let text = Value::String(Atom::from(shown.as_str()));
        // The field first: the style's binding on the edit text then
        // finds nothing to change and leaves the selection alone.
        let r = engine.write_derived(field, TextEditor::TEXT.index, text.clone());
        check(engine, "contentItem", r);
        let units = |s: &str| Value::Int(s.encode_utf16().count() as i32);
        let r = engine
            .invoke_by_name(field, "select", &[units(&shown), units(&typed)])
            .map(|_| ());
        check(engine, "contentItem", r);
        put(engine, combo, ComboBox::EDIT_TEXT.index, text);
    });
}

/// Return in the field. A row with the text becomes the current one
/// before the application is told; a text that is no row is looked for
/// again afterwards, since the handler may have added it, and leaves no
/// row current otherwise (read off qml6).
fn accept(engine: &Engine, combo: ObjectId, field: ObjectId) {
    if editor(engine, combo) != Some(field) || !is_editable(engine, combo) {
        return;
    }
    let text = text_in(engine, field);
    let found = row_like(engine, combo, &text, false);
    if let Some(row) = found {
        choose_typed(engine, combo, row);
    }
    check(
        engine,
        "accepted",
        engine.emit_by_name(combo, "accepted", &[]),
    );
    if found.is_some() || !engine.is_alive(combo) {
        return;
    }
    match row_like(engine, combo, &text, false) {
        Some(row) => choose_typed(engine, combo, row),
        None => {
            set_current(engine, combo, -1);
            // What was typed stays in the field.
            put(
                engine,
                combo,
                ComboBox::EDIT_TEXT.index,
                Value::String(Atom::from(text.as_str())),
            );
        }
    }
}

/// Makes `row` current because its text was typed: the field shows the
/// text as the row has it.
fn choose_typed(engine: &Engine, combo: ObjectId, row: usize) {
    set_current(engine, combo, row as i32);
    put(
        engine,
        combo,
        ComboBox::EDIT_TEXT.index,
        Value::String(text_of(engine, combo, row)),
    );
}

/// Listens to the field the combo box has now.
fn listen(engine: &Engine, combo: ObjectId) {
    let Some(st) = state_of(engine, combo) else {
        return;
    };
    let field = editor(engine, combo);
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
    let hooks: [(&str, Hook); 2] = [("textEdited", edited), ("accepted", accept)];
    for (signal, then) in hooks {
        match engine.connect_by_name(field, signal, move |e, _| {
            if e.is_alive(combo) {
                then(e, combo, field);
            }
        }) {
            Ok(c) => heard.push(c),
            Err(err) => check(engine, "contentItem", Err(err)),
        }
    }
    // A press on the field while the popup is open means typing.
    let r = engine.watch(field, Item::ACTIVE_FOCUS.index, move |e, v| {
        if v.to_boolean() && e.is_alive(combo) && editor(e, combo) == Some(field) {
            close_popup(e, combo);
        }
    });
    check(engine, "contentItem", r.map(|_| ()));
    for p in [TextEditor::TEXT.index, TextInput::ACCEPTABLE_INPUT.index] {
        let r = engine.watch(field, p, move |e, _| {
            if e.is_alive(combo) && editor(e, combo) == Some(field) {
                judge(e, combo, field);
            }
        });
        check(engine, "contentItem", r.map(|_| ()));
    }
    judge(engine, combo, field);
    *st.listening.borrow_mut() = Some((field, heard));
}

/// `acceptableInput` is what the validator said of the last text an
/// editable combo box had: a combo box that stops being editable keeps
/// the answer, and one that becomes editable has none until its text
/// changes (measured on Qt 6.11.2).
fn judge(engine: &Engine, combo: ObjectId, field: ObjectId) {
    if !engine.untrack(|| is_editable(engine, combo)) {
        return;
    }
    let ok = engine.untrack(|| flag(engine, field, TextInput::ACCEPTABLE_INPUT.index));
    put(
        engine,
        combo,
        ComboBox::ACCEPTABLE_INPUT.index,
        Value::Bool(ok),
    );
}

/// The keyboard is the combo box's own, and not its field's: a press on
/// the indicator takes it from the field.
fn focus_self(engine: &Engine, combo: ObjectId, reason: FocusReason) {
    if let Some(field) = editor(engine, combo)
        && scope_focus_item(engine, combo) == Some(field)
    {
        let r = engine.write(
            field,
            Item::FOCUS.index,
            Value::Bool(false),
            WriteKind::Imperative,
        );
        check(engine, "contentItem", r);
    }
    force_active_focus(engine, combo, reason);
}

// ----------------------------------------------------------------- init

fn init_combo(engine: &Engine, combo: ObjectId) -> Result<(), EngineError> {
    if state_of(engine, combo).is_none() {
        return Ok(());
    }
    for (prop, size) in [
        (ComboBox::IMPLICIT_INDICATOR_WIDTH, Item::IMPLICIT_WIDTH),
        (ComboBox::IMPLICIT_INDICATOR_HEIGHT, Item::IMPLICIT_HEIGHT),
    ] {
        engine.bind_initial(combo, prop.index, move |e| {
            match object(e, combo, ComboBox::INDICATOR.index) {
                Some(i) if is_item(e, i) => Value::Real(num(e, i, size.index)),
                _ => Value::Real(0.0),
            }
        })?;
    }
    manage_part(engine, combo, ComboBox::INDICATOR.index, PartKind::Free)?;

    list::drop_unused_popups(&LIST, engine, combo);

    bind_default(engine, combo, ComboBox::DOWN.index, move |e| {
        let open = object(e, combo, ComboBox::POPUP.index)
            .filter(|p| is_a::<Popup>(e, *p))
            .is_some_and(|p| flag(e, p, Popup::VISIBLE.index));
        Value::Bool(flag(e, combo, ComboBox::PRESSED.index) || open)
    })?;
    for p in [ComboBox::DISPLAY_TEXT.index, ComboBox::EDIT_TEXT.index] {
        bind_default(engine, combo, p, move |e| {
            e.read(combo, ComboBox::CURRENT_TEXT.index)
        })?;
    }

    list::make_delegate_model(&LIST, engine, combo)?;

    // A declared `currentIndex` is kept, whatever the model has.
    let restart = is_unset(engine, combo, ComboBox::CURRENT_INDEX.index);
    // Heard before the first one is taken: a `model` that reads `count`
    // changes as that is told.
    engine.watch(combo, ComboBox::MODEL.index, move |e, _| {
        adopt_model(e, combo, true);
    })?;
    on_model_made(engine, combo, ComboBox::MODEL.index, move |e| {
        adopt_model(e, combo, true);
    })?;
    adopt_model(engine, combo, restart);
    for p in [
        ComboBox::CURRENT_INDEX.index,
        ComboBox::TEXT_ROLE.index,
        ComboBox::VALUE_ROLE.index,
    ] {
        engine.watch(combo, p, move |e, _| refresh(e, combo))?;
    }
    engine.watch(combo, ComboBox::CURRENT_VALUE.index, move |e, v| {
        let Some(st) = state_of(e, combo) else {
            return;
        };
        if v.change_equals(&st.own_value.borrow()) {
            return;
        }
        // The application asks for the row that has the value.
        let row = index_of_value(e, combo, v);
        set_current(e, combo, row);
    })?;

    // The field: what it is typing, whether its text is acceptable, and
    // the Tab key, which stops in it and not at the combo box around it.
    listen(engine, combo);
    engine.watch(combo, Control::CONTENT_ITEM.index, move |e, _| {
        listen(e, combo)
    })?;
    let field_of = move |e: &Engine| {
        object(e, combo, Control::CONTENT_ITEM.index).filter(|c| is_a::<TextInput>(e, *c))
    };
    engine.bind_initial(combo, ComboBox::INPUT_METHOD_COMPOSING.index, move |e| {
        let composing =
            field_of(e).is_some_and(|f| flag(e, f, TextEditor::INPUT_METHOD_COMPOSING.index));
        Value::Bool(composing)
    })?;
    engine.watch(combo, Item::ACTIVE_FOCUS.index, move |e, v| {
        if !v.to_boolean() || !is_editable(e, combo) {
            return;
        }
        let reason = focus_reason(e, combo);
        if matches!(reason, FocusReason::Tab | FocusReason::Backtab)
            && let Some(field) = editor(e, combo)
            && !e.untrack(|| flag(e, field, Item::ACTIVE_FOCUS.index))
        {
            force_active_focus(e, field, reason);
        }
    })?;

    // The popup: which one it is, and whether it is open.
    list::follow_popup(&LIST, engine, combo)?;

    // The popup does not outlive the combo box's being usable, nor its
    // having the keyboard.
    for p in [
        Item::ENABLED.index,
        Item::VISIBLE.index,
        Item::ACTIVE_FOCUS.index,
    ] {
        engine.watch(combo, p, move |e, v| {
            if !v.to_boolean() {
                cancel(e, combo);
                close_popup(e, combo);
            }
        })?;
    }
    Ok(())
}

// ---------------------------------------------------------------- input

fn set_pressed(engine: &Engine, combo: ObjectId, on: bool) {
    let r = set_computed(engine, combo, ComboBox::PRESSED.index, Value::Bool(on));
    check(engine, "pressed", r);
}

fn toggle_popup(engine: &Engine, combo: ObjectId) {
    if is_open(engine, combo) {
        close_popup(engine, combo);
    } else {
        open_popup(engine, combo);
    }
}

fn press(engine: &Engine, combo: ObjectId, ev: &PointerEvent, _at: kurbo::Point) -> bool {
    if !takes_input(engine, combo) || !is_left(ev) {
        return false;
    }
    let Some(st) = state_of(engine, combo) else {
        return false;
    };
    st.held.set(true);
    focus_self(engine, combo, FocusReason::Mouse);
    set_pressed(engine, combo, true);
    true
}

fn moved(engine: &Engine, combo: ObjectId, _ev: &PointerEvent, at: kurbo::Point) {
    if state_of(engine, combo).is_some_and(|s| s.held.get()) {
        // Leaving the combo box lets go of it; coming back takes it again.
        set_pressed(engine, combo, contains_point(engine, combo, at));
    }
}

fn release(engine: &Engine, combo: ObjectId, _ev: &PointerEvent, _at: kurbo::Point) {
    let Some(st) = state_of(engine, combo) else {
        return;
    };
    if !st.held.replace(false) {
        return;
    }
    let was_pressed = engine.untrack(|| flag(engine, combo, ComboBox::PRESSED.index));
    set_pressed(engine, combo, false);
    if was_pressed {
        toggle_popup(engine, combo);
    }
}

fn cancel(engine: &Engine, combo: ObjectId) {
    let Some(st) = state_of(engine, combo) else {
        return;
    };
    let held = st.held.replace(false);
    if st.key_held.replace(false) || held {
        set_pressed(engine, combo, false);
    }
}

/// The character a key types, when it is one a row could start with.
fn typed(ev: &KeyEvent) -> Option<char> {
    let mut chars = ev.text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_control() && !c.is_whitespace() => Some(c),
        (None, _) if (key::A..=key::Z).contains(&ev.key) => char::from_u32(ev.key as u32),
        _ => None,
    }
}

fn key_press(engine: &Engine, combo: ObjectId, ev: &KeyEvent) -> bool {
    if !takes_input(engine, combo) {
        return false;
    }
    let Some(st) = state_of(engine, combo) else {
        return false;
    };
    // An editable combo box that has the keyboard itself, and not its
    // field, takes no text; Return still picks a row of the open popup
    // (read off qml6).
    let editable = is_editable(engine, combo);
    match ev.key {
        key::SPACE if editable => false,
        key::RETURN | key::ENTER if editable && !is_open(engine, combo) => false,
        key::SPACE | key::RETURN | key::ENTER => {
            if !ev.auto_repeat {
                st.key_held.set(true);
                set_pressed(engine, combo, true);
            }
            true
        }
        // The popup does not have the keyboard, so its own Escape never
        // comes: the combo box hands it the key.
        key::ESCAPE => list::escape(&LIST, engine, combo),
        key::DOWN => {
            step(engine, combo, Step::Next);
            true
        }
        key::UP => {
            step(engine, combo, Step::Previous);
            true
        }
        key::HOME => {
            step(engine, combo, Step::First);
            true
        }
        key::END => {
            step(engine, combo, Step::Last);
            true
        }
        _ => match typed(ev) {
            Some(c) if !editable => {
                step(engine, combo, Step::Letter(c));
                true
            }
            _ => false,
        },
    }
}

fn key_release(engine: &Engine, combo: ObjectId, ev: &KeyEvent) -> bool {
    if !matches!(ev.key, key::SPACE | key::RETURN | key::ENTER) {
        return false;
    }
    let Some(st) = state_of(engine, combo) else {
        return false;
    };
    if !st.key_held.replace(false) {
        return false;
    }
    set_pressed(engine, combo, false);
    if is_open(engine, combo) {
        // The highlighted row is picked, and the popup closes whether or
        // not there is one.
        let row = int(engine, combo, ComboBox::HIGHLIGHTED_INDEX.index);
        if row >= 0 {
            pick(engine, combo, row);
        } else {
            close_popup(engine, combo);
        }
    } else {
        open_popup(engine, combo);
    }
    true
}

fn wheel(engine: &Engine, combo: ObjectId, ev: &WheelEvent, _at: kurbo::Point) -> bool {
    let wanted = engine.untrack(|| flag(engine, combo, Control::WHEEL_ENABLED.index));
    if !wanted || !takes_input(engine, combo) || is_open(engine, combo) {
        return false;
    }
    // Away from the user is up the list.
    if ev.angle_delta.y > 0.0 {
        step(engine, combo, Step::Previous);
    } else if ev.angle_delta.y < 0.0 {
        step(engine, combo, Step::Next);
    }
    true
}

pub(crate) fn register(engine: &Engine) {
    let meta = || MetaRef::Static(ComboBox::static_meta());
    register_pointer_item(
        engine,
        meta(),
        PointerItem {
            press,
            moved,
            release,
            cancel,
            hover,
        },
    );
    register_key_item(
        engine,
        meta(),
        KeyItem {
            shortcut_override: no_key,
            press: key_press,
            release: key_release,
        },
    );
    register_wheel_item(engine, meta(), WheelItem { wheel });
    register_accessible_item(engine, meta(), AccessibleItem { describe, act });
    // The field of an editable combo box has the keyboard inside it.
    register_focus_scope(engine, meta());
}

// --------------------------------------------------------- accessibility

/// A combo box holds the text it shows, and has a list it shows and hides.
/// Runs inside the effect that describes the item, so the node follows the
/// choice, what is typed and the popup.
fn describe(engine: &Engine, combo: ObjectId, node: &mut NodeData) {
    // Its name is this text too until the application gives it one: the
    // value is told either way, so it is still there once it has.
    let shown = if flag(engine, combo, ComboBox::EDITABLE.index) {
        ComboBox::EDIT_TEXT.index
    } else {
        ComboBox::DISPLAY_TEXT.index
    };
    node.value_text = engine.read(combo, shown).to_js_string().to_string();
    // What the application said of it stays.
    if node.expanded.is_some() {
        return;
    }
    node.expanded = Some(list::is_open_tracked(&LIST, engine, combo));
}

fn act(engine: &Engine, combo: ObjectId, action: AccessibleAction) -> bool {
    if !takes_input(engine, combo) {
        return false;
    }
    match action {
        AccessibleAction::Expand => open_popup(engine, combo),
        AccessibleAction::Collapse => close_popup(engine, combo),
        _ => return false,
    }
    true
}
