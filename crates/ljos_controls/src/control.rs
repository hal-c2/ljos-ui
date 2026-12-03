//! `Control` (QtQuick.Templates): what every control is.
//!
//! A control is an item with a `background` behind it and a `contentItem`
//! inside its padding, and it knows how big those two would like to be.
//! Behaviour follows doc.qt.io/qt-6/qml-qtquick-controls-control.html and
//! is pinned by `features/controls/control.feature`.

use std::rc::Rc;

use ljos_engine::{
    Cx, Engine, EngineError, Font, LjosObject, LjosType, ObjectId, Value, ljos_impl,
};
use ljos_quick::focus::{FocusReason, focus_by_key, focus_reason, force_active_focus};
use ljos_quick::{
    Item, MouseButtons, PointerEvent, PointerItem, is_mirrored, register_pointer_item,
};
use ljos_render::kurbo;

use crate::containers::{Page, Pane, page_bars};
use crate::inherit::{self, InheritState, Kind};
use crate::parts::{PartKind, manage_part, settle_parts};
use crate::util::{bind_default, check, flag, is_a, num, object, set_computed};

/// `Qt.FocusPolicy`, the bits of it.
pub(crate) mod focus_policy {
    /// `Qt.NoFocus`: the keyboard does not come to the control.
    pub const NONE: i32 = 0;
    /// Tab stops at the control.
    pub const TAB: i32 = 1;
    /// A click gives the control the keyboard.
    pub const CLICK: i32 = 2;
    /// `Qt.StrongFocus`: both, as a button has it.
    pub const STRONG: i32 = 11;
}

/// `Control`.
///
/// `focusPolicy` says how the keyboard comes to a control: `Qt.TabFocus`
/// makes it a stop of Tab (`activeFocusOnTab` follows the policy when the
/// policy changes, and is the author's to set apart from it), and
/// `Qt.ClickFocus` gives it the keyboard on a press. `visualFocus` is on
/// while the keyboard is there because a key brought it. The defaults per
/// type and these rules are what Qt 6.11 shows from QML
/// (`features/controls/focus.feature`).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "Control",
    extends = Item,
    reset_inherited(baseline_offset = CONTENT_BASELINE)
)]
pub struct Control {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify, reset)]
    pub padding: f64,
    #[ljos(notify, reset = WIDER_PADDING)]
    pub top_padding: f64,
    #[ljos(notify, reset = WIDER_PADDING)]
    pub left_padding: f64,
    #[ljos(notify, reset = WIDER_PADDING)]
    pub right_padding: f64,
    #[ljos(notify, reset = WIDER_PADDING)]
    pub bottom_padding: f64,
    #[ljos(notify, reset = WIDER_PADDING)]
    pub horizontal_padding: f64,
    #[ljos(notify, reset = WIDER_PADDING)]
    pub vertical_padding: f64,
    #[ljos(notify, reset)]
    pub top_inset: f64,
    #[ljos(notify, reset)]
    pub left_inset: f64,
    #[ljos(notify, reset)]
    pub right_inset: f64,
    #[ljos(notify, reset)]
    pub bottom_inset: f64,
    #[ljos(notify, reset)]
    pub spacing: f64,
    #[ljos(notify, readonly)]
    pub available_width: f64,
    #[ljos(notify, readonly)]
    pub available_height: f64,
    #[ljos(notify, readonly)]
    pub implicit_background_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_background_height: f64,
    #[ljos(notify, readonly)]
    pub implicit_content_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_content_height: f64,
    #[ljos(notify, holds = "Item")]
    pub background: Option<ObjectId>,
    #[ljos(notify, holds = "Item")]
    pub content_item: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub hovered: bool,
    #[ljos(notify, reset)]
    pub hover_enabled: bool,
    /// Stored: nothing built so far scrolls.
    #[ljos(notify)]
    pub wheel_enabled: bool,
    #[ljos(notify, readonly)]
    pub mirrored: bool,
    #[ljos(notify, reset = inherit::FONT_RESET)]
    pub font: Font,
    /// The nearest control's above until it is given (`inherit.rs`).
    /// TODO(i18n): a right-to-left locale should mirror the control.
    #[ljos(notify, reset = inherit::LOCALE_RESET)]
    pub locale: Value,
    #[ljos(notify, enumeration = "Qt.FocusPolicy")]
    pub focus_policy: i32,
    #[ljos(notify, readonly, enumeration = "Qt.FocusReason")]
    pub focus_reason: i32,
    #[ljos(notify, readonly)]
    pub visual_focus: bool,
    #[ljos(skip)]
    pub(crate) inherit: Rc<InheritState>,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            item: Item::default(),
            padding: 0.0,
            top_padding: 0.0,
            left_padding: 0.0,
            right_padding: 0.0,
            bottom_padding: 0.0,
            horizontal_padding: 0.0,
            vertical_padding: 0.0,
            top_inset: 0.0,
            left_inset: 0.0,
            right_inset: 0.0,
            bottom_inset: 0.0,
            spacing: 0.0,
            available_width: 0.0,
            available_height: 0.0,
            implicit_background_width: 0.0,
            implicit_background_height: 0.0,
            implicit_content_width: 0.0,
            implicit_content_height: 0.0,
            background: None,
            content_item: None,
            hovered: false,
            hover_enabled: true,
            wheel_enabled: false,
            mirrored: false,
            font: Font::default(),
            locale: Value::Undefined,
            focus_policy: focus_policy::NONE,
            focus_reason: FocusReason::Other as i32,
            visual_focus: false,
            inherit: Rc::default(),
        }
    }
}

/// `leftPadding = undefined`: a padding that is taken back follows the
/// wider one again, a side its axis and an axis `padding`.
const WIDER_PADDING: ljos_engine::Reset = ljos_engine::Reset::Follow(wider_padding);

fn wider_padding(engine: &Engine, obj: ObjectId, p: ljos_engine::PropIndex) -> Value {
    let sides = |a: ljos_engine::Prop<f64>, b: ljos_engine::Prop<f64>| p == a.index || p == b.index;
    let from = if sides(Control::LEFT_PADDING, Control::RIGHT_PADDING) {
        Control::HORIZONTAL_PADDING
    } else if sides(Control::TOP_PADDING, Control::BOTTOM_PADDING) {
        Control::VERTICAL_PADDING
    } else {
        Control::PADDING
    };
    engine.read(obj, from.index)
}

/// `baselineOffset = undefined`: a control that was given no baseline has
/// its content item's, moved down by the top padding, so that controls
/// line up on their text. Without a content item it is 0 (checked on
/// qml6; `features/bindings/property-reset-baseline.feature`).
const CONTENT_BASELINE: ljos_engine::Reset = ljos_engine::Reset::Follow(content_baseline);

fn content_baseline(engine: &Engine, obj: ObjectId, _baseline: ljos_engine::PropIndex) -> Value {
    let at = object(engine, obj, Control::CONTENT_ITEM.index)
        .filter(|c| is_a::<Item>(engine, *c))
        .map_or(0.0, |c| {
            num(engine, obj, Control::TOP_PADDING.index)
                + num(engine, c, Item::BASELINE_OFFSET.index)
        });
    Value::Real(at)
}

#[ljos_impl]
impl Control {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_control(cx.engine, cx.this)
    }
}

fn init_control(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    // The more specific padding wins: a side, then the axis, then
    // `padding`. Each follows the next until it is given a value.
    let follow = |prop: ljos_engine::Prop<f64>, from: ljos_engine::Prop<f64>| {
        bind_default(engine, obj, prop.index, move |e| {
            Value::Real(num(e, obj, from.index))
        })
    };
    follow(Control::HORIZONTAL_PADDING, Control::PADDING)?;
    follow(Control::VERTICAL_PADDING, Control::PADDING)?;
    follow(Control::LEFT_PADDING, Control::HORIZONTAL_PADDING)?;
    follow(Control::RIGHT_PADDING, Control::HORIZONTAL_PADDING)?;
    follow(Control::TOP_PADDING, Control::VERTICAL_PADDING)?;
    follow(Control::BOTTOM_PADDING, Control::VERTICAL_PADDING)?;
    let baseline = Item::BASELINE_OFFSET.index;
    bind_default(engine, obj, baseline, move |e| {
        content_baseline(e, obj, baseline)
    })?;

    engine.bind_initial(obj, Control::AVAILABLE_WIDTH.index, move |e| {
        let w = num(e, obj, Item::WIDTH.index)
            - num(e, obj, Control::LEFT_PADDING.index)
            - num(e, obj, Control::RIGHT_PADDING.index);
        Value::Real(w.max(0.0))
    })?;
    engine.bind_initial(obj, Control::AVAILABLE_HEIGHT.index, move |e| {
        let h = num(e, obj, Item::HEIGHT.index)
            - num(e, obj, Control::TOP_PADDING.index)
            - num(e, obj, Control::BOTTOM_PADDING.index);
        Value::Real(h.max(0.0))
    })?;

    let implicit_of = |part: ljos_engine::Prop<Option<ObjectId>>, size: ljos_engine::Prop<f64>| {
        move |e: &Engine| match object(e, obj, part.index) {
            Some(p) if ljos_quick::is_item(e, p) => Value::Real(num(e, p, size.index)),
            _ => Value::Real(0.0),
        }
    };
    engine.bind_initial(
        obj,
        Control::IMPLICIT_BACKGROUND_WIDTH.index,
        implicit_of(Control::BACKGROUND, Item::IMPLICIT_WIDTH),
    )?;
    engine.bind_initial(
        obj,
        Control::IMPLICIT_BACKGROUND_HEIGHT.index,
        implicit_of(Control::BACKGROUND, Item::IMPLICIT_HEIGHT),
    )?;
    engine.bind_initial(
        obj,
        Control::IMPLICIT_CONTENT_WIDTH.index,
        implicit_of(Control::CONTENT_ITEM, Item::IMPLICIT_WIDTH),
    )?;
    engine.bind_initial(
        obj,
        Control::IMPLICIT_CONTENT_HEIGHT.index,
        implicit_of(Control::CONTENT_ITEM, Item::IMPLICIT_HEIGHT),
    )?;
    engine.bind_initial(obj, Control::MIRRORED.index, move |e| {
        Value::Bool(is_mirrored(e, obj))
    })?;

    settle_parts(engine, obj);
    manage_part(
        engine,
        obj,
        Control::BACKGROUND.index,
        PartKind::Background(Some([
            Control::LEFT_INSET.index,
            Control::TOP_INSET.index,
            Control::RIGHT_INSET.index,
            Control::BOTTOM_INSET.index,
        ])),
    )?;
    manage_part(
        engine,
        obj,
        Control::CONTENT_ITEM.index,
        PartKind::Content(content_rect),
    )?;

    let holds_controls = is_a::<Pane>(engine, obj);
    inherit::attach(engine, obj, Kind::Control, holds_controls)?;

    // A control that stops taking hover is not hovered.
    engine.watch(obj, Control::HOVER_ENABLED.index, move |e, v| {
        if !v.to_boolean() {
            let _ = set_computed(e, obj, Control::HOVERED.index, Value::Bool(false));
        }
    })?;
    init_focus(engine, obj)
}

/// Tab stops where the policy says, and the control knows why it has the
/// keyboard.
fn init_focus(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    crate::focus::link_policy(engine, obj, Control::FOCUS_POLICY.index, false)?;
    // Why the keyboard came, and why it went: the scene knows both by the
    // time the flag changes. Only a key shows where the keyboard is.
    engine.watch(obj, Item::ACTIVE_FOCUS.index, move |e, v| {
        let reason = focus_reason(e, obj);
        // An arrow that moves within a group (tab to tab) shows it too.
        // Qt 6.11: that move's reason is Other and visualFocus stays false.
        let by_key = matches!(
            reason,
            FocusReason::Tab | FocusReason::Backtab | FocusReason::Shortcut
        ) || focus_by_key(e, obj);
        let r = set_computed(
            e,
            obj,
            Control::FOCUS_REASON.index,
            Value::Int(reason as i32),
        );
        check(e, "focusReason", r);
        let shown = Value::Bool(v.to_boolean() && by_key);
        check(
            e,
            "visualFocus",
            set_computed(e, obj, Control::VISUAL_FOCUS.index, shown),
        );
    })?;
    Ok(())
}

/// A press on a control whose policy has `Qt.ClickFocus` brings the
/// keyboard to it.
pub(crate) fn click_focus(engine: &Engine, obj: ObjectId) {
    let policy = engine.untrack(|| num(engine, obj, Control::FOCUS_POLICY.index)) as i32;
    if policy & focus_policy::CLICK != 0 {
        force_active_focus(engine, obj, FocusReason::Mouse);
    }
}

/// Where a control's content item is: inside the padding, and on a page
/// between the header and the footer (tracked).
fn content_rect(engine: &Engine, obj: ObjectId) -> [f64; 4] {
    // The content item of a scroll bar is its handle.
    if let Some(handle) = crate::scroll_bar::handle_rect(engine, obj) {
        return handle;
    }
    // That of a button box is around its buttons.
    if let Some(row) = crate::dialog::button_box_rect(engine, obj) {
        return row;
    }
    // A swiped row's content moves with it.
    let x =
        num(engine, obj, Control::LEFT_PADDING.index) + crate::swipe_delegate::offset(engine, obj);
    let mut y = num(engine, obj, Control::TOP_PADDING.index);
    let w = num(engine, obj, Control::AVAILABLE_WIDTH.index);
    let mut h = num(engine, obj, Control::AVAILABLE_HEIGHT.index);
    if is_a::<Page>(engine, obj) {
        let (top, bottom) = page_bars(engine, obj);
        y += top;
        h = (h - top - bottom).max(0.0);
    }
    [x, y, w, h]
}

/// Whether the control reacts to the pointer: it is enabled, and so is
/// everything it is inside (in a scene `enabled` reads as that).
pub(crate) fn takes_input(engine: &Engine, obj: ObjectId) -> bool {
    engine.untrack(|| flag(engine, obj, Item::ENABLED.index))
}

pub(crate) fn is_left(ev: &PointerEvent) -> bool {
    ev.button.is_none_or(|b| b == MouseButtons::LEFT)
}

fn press(engine: &Engine, obj: ObjectId, ev: &PointerEvent, _at: kurbo::Point) -> bool {
    // A control is opaque to the pointer: what is behind it does not get
    // the click. A disabled one lets it through (checked on qml6).
    if !(takes_input(engine, obj) && is_left(ev)) {
        return false;
    }
    click_focus(engine, obj);
    true
}

// The hooks a control takes no part in, shared so each registration names
// what it leaves alone instead of carrying its own empty function.
pub(crate) fn ignore(_: &Engine, _: ObjectId, _: &PointerEvent, _: kurbo::Point) {}

pub(crate) fn ignore_cancel(_: &Engine, _: ObjectId) {}

pub(crate) fn no_key(_: &Engine, _: ObjectId, _: &ljos_quick::KeyEvent) -> bool {
    false
}

/// A press is the scene's to deliver; a control with no other action takes
/// nothing else.
pub(crate) fn no_action(_: &Engine, _: ObjectId, _: ljos_quick::AccessibleAction) -> bool {
    false
}

pub(crate) fn hover(engine: &Engine, obj: ObjectId, over: bool) {
    let on = over && engine.untrack(|| flag(engine, obj, Control::HOVER_ENABLED.index));
    let _ = set_computed(engine, obj, Control::HOVERED.index, Value::Bool(on));
}

pub(crate) fn register(engine: &Engine) {
    register_pointer_item(
        engine,
        ljos_engine::MetaRef::Static(Control::static_meta()),
        PointerItem {
            press,
            moved: ignore,
            release: ignore,
            cancel: ignore_cancel,
            hover,
        },
    );
}
