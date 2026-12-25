//! `TextArea` (QtQuick.Templates): a `TextEdit` with a background and a
//! placeholder, which takes its font and its colours from the controls
//! it is inside.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-textarea.html;
//! pinned by `features/controls/text-area.feature`. What it shares with
//! `TextField` is in [`crate::text_control`].
//!
//! An area is attached to a Flickable (`TextArea.flickable`) by the
//! Flickable that holds it there, or by a `ScrollView` it is the one item
//! of. It then fills the Flickable, the Flickable scrolls it and follows
//! its cursor, and its background moves into the Flickable and fills it,
//! so the box stays put while the text scrolls (the TextArea
//! documentation's "Scrollable TextArea";
//! `features/controls/text-area-flickable.feature`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;

use ljos_engine::{
    Atom, Color, Cx, Engine, EngineError, LjosObject, NodeId, ObjectId, QtObject, Rect, Value,
    ljos_impl,
};
use ljos_quick::focus::FocusReason;
use ljos_quick::{
    Flickable, Item, TextEdit, TextEditor, flickable, is_item, place, set_parent_item,
};

use crate::inherit::{InheritState, Kind};
use crate::text_control::{self, FieldState, Props};
use crate::util::{check, is_a, is_unset, num, object};

/// `TextArea`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "TextArea",
    extends = TextEdit,
    attached = TextAreaAttached,
    // A control's implicit size takes in its padding and background, and a
    // program may set it, as a text edit's own may not be.
    writable_inherited(implicit_width, implicit_height)
)]
pub struct TextArea {
    #[ljos(base)]
    pub edit: TextEdit,
    #[ljos(notify, holds = "Item")]
    pub background: Option<ObjectId>,
    #[ljos(notify, reset)]
    pub top_inset: f64,
    #[ljos(notify, reset)]
    pub left_inset: f64,
    #[ljos(notify, reset)]
    pub right_inset: f64,
    #[ljos(notify, reset)]
    pub bottom_inset: f64,
    #[ljos(notify, readonly)]
    pub implicit_background_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_background_height: f64,
    /// Shown by the style while the area is empty.
    #[ljos(notify)]
    pub placeholder_text: Atom,
    #[ljos(notify)]
    pub placeholder_text_color: Color,
    #[ljos(notify, readonly)]
    pub hovered: bool,
    #[ljos(notify, reset)]
    pub hover_enabled: bool,
    /// Why the area last got or lost the keyboard (`Qt.FocusReason`).
    #[ljos(notify, readonly, enumeration = "Qt.FocusReason")]
    pub focus_reason: i32,
    /// How the area takes the keyboard (`Qt.FocusPolicy`). Nothing is
    /// written here to begin with: Tab stops at the area because
    /// `activeFocusOnTab` is true, which reads back as `Qt.TabFocus`.
    #[ljos(notify, enumeration = "Qt.FocusPolicy")]
    pub focus_policy: i32,
    #[ljos(skip)]
    pub(crate) inherit: Rc<InheritState>,
    #[ljos(skip)]
    pub(crate) state: Rc<FieldState>,
    #[ljos(skip)]
    attach: Rc<Attach>,
}

/// What `TextArea.flickable` attaches to a Flickable.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "TextAreaAttached")]
pub struct TextAreaAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// The area the Flickable scrolls.
    #[ljos(notify, holds = "TextArea")]
    pub flickable: Option<ObjectId>,
}

/// The Flickable an area is attached to, kept until the area is complete:
/// its background is placed only then.
#[derive(Debug, Default)]
struct Attach {
    complete: Cell<bool>,
    pending: Cell<Option<(ObjectId, Content)>>,
    /// The Flickable the area is attached to, which holds its background.
    flickable: Cell<Option<ObjectId>>,
    /// What keeps the area filling that Flickable, stopped when the
    /// Flickable is given another area.
    effects: RefCell<Vec<NodeId>>,
}

/// Who says how big the content of the Flickable is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// The area, through the Flickable's content size.
    Area,
    /// A view the Flickable is in, which reads the area itself.
    View,
}

impl Default for TextArea {
    fn default() -> Self {
        let mut edit = TextEdit::default();
        // An area is a stop of the Tab key; a bare `TextEdit` is not.
        edit.editor.item.active_focus_on_tab = true;
        Self {
            edit,
            background: None,
            top_inset: 0.0,
            left_inset: 0.0,
            right_inset: 0.0,
            bottom_inset: 0.0,
            implicit_background_width: 0.0,
            implicit_background_height: 0.0,
            placeholder_text: Atom::EMPTY,
            placeholder_text_color: Color::TRANSPARENT,
            hovered: false,
            hover_enabled: true,
            focus_reason: FocusReason::Other as i32,
            focus_policy: crate::control::focus_policy::NONE,
            inherit: Rc::default(),
            state: Rc::default(),
            attach: Rc::default(),
        }
    }
}

impl TextArea {
    pub(crate) fn props() -> &'static Props {
        static PROPS: OnceLock<Props> = OnceLock::new();
        PROPS.get_or_init(|| Props {
            kind: Kind::TextArea,
            background: Self::BACKGROUND.index,
            insets: [
                Self::LEFT_INSET.index,
                Self::TOP_INSET.index,
                Self::RIGHT_INSET.index,
                Self::BOTTOM_INSET.index,
            ],
            implicit_background: [
                Self::IMPLICIT_BACKGROUND_WIDTH.index,
                Self::IMPLICIT_BACKGROUND_HEIGHT.index,
            ],
            placeholder_text: Self::PLACEHOLDER_TEXT.index,
            hovered: Self::HOVERED.index,
            hover_enabled: Self::HOVER_ENABLED.index,
            focus_reason: Self::FOCUS_REASON.index,
            focus_policy: Self::FOCUS_POLICY.index,
        })
    }
}

#[ljos_impl]
impl TextArea {
    /// A press landed on the area; `event` is a `MouseEvent`.
    #[ljos(signal, name = "pressed", object = "MouseEvent")]
    fn press_signal(event: Option<ObjectId>);

    #[ljos(signal, object = "MouseEvent")]
    fn released(event: Option<ObjectId>);

    /// The press stayed where it was for the platform's hold time.
    #[ljos(signal, name = "pressAndHold", object = "MouseEvent")]
    fn press_and_hold(event: Option<ObjectId>);

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, area) = (cx.engine, cx.this);
        text_control::completed(e, area, Self::props())?;
        let st = e.with(area, |a: &TextArea| a.attach.clone())?;
        st.complete.set(true);
        match st.pending.take() {
            Some((f, content)) => attach_now(e, f, area, content),
            None => Ok(()),
        }
    }
}

/// Attaches `area` to the Flickable `f`, now or once the area is complete.
pub(crate) fn attach(
    e: &Engine,
    f: ObjectId,
    area: ObjectId,
    content: Content,
) -> Result<(), EngineError> {
    let st = e.with(area, |a: &TextArea| a.attach.clone())?;
    if st.complete.get() {
        attach_now(e, f, area, content)
    } else {
        st.pending.set(Some((f, content)));
        Ok(())
    }
}

fn attach_now(
    e: &Engine,
    f: ObjectId,
    area: ObjectId,
    content: Content,
) -> Result<(), EngineError> {
    let st = st_of(e, area)?;
    // An area given to another Flickable leaves the one it was in; one
    // attached again to the same Flickable only stops what fills it, so
    // it is not filled twice over.
    match st.flickable.get() {
        Some(old) if old != f => detach(e, area, old)?,
        _ => stop_filling(e, &st),
    }
    if content == Content::Area
        && let Some(ci) = flickable::content_item(e, f)
    {
        set_parent_item(e, area, Some(ci))?;
    }
    *st.effects.borrow_mut() = fill(e, f, area)?;
    // The background moves into the Flickable, so the box stays where the
    // Flickable is while the text scrolls in it. One given the area later
    // is put there by the area's part placement, which asks
    // [`background_parent`], rather than moved after it.
    st.flickable.set(Some(f));
    match e.untrack(|| object(e, area, TextArea::BACKGROUND.index)) {
        Some(b) if is_item(e, b) => set_parent_item(e, b, Some(f)),
        _ => Ok(()),
    }
}

fn stop_filling(e: &Engine, st: &Attach) {
    for effect in st.effects.take() {
        e.stop_effect(effect);
    }
}

/// Takes `area` out of `f`, as when `f` is given another area or the area
/// is given to another Flickable: it stops filling and scrolling `f`,
/// leaves its content, and takes its background back. An area already
/// attached elsewhere is left alone.
fn detach(e: &Engine, area: ObjectId, f: ObjectId) -> Result<(), EngineError> {
    let st = st_of(e, area)?;
    if st.pending.get().is_some_and(|(p, _)| p == f) {
        st.pending.set(None);
    }
    if st.flickable.get() != Some(f) {
        return Ok(());
    }
    st.flickable.set(None);
    stop_filling(e, &st);
    if let Some(b) = e.untrack(|| object(e, area, TextArea::BACKGROUND.index))
        && is_item(e, b)
        && e.untrack(|| e.visual_parent(b)) == Some(f)
    {
        set_parent_item(e, b, Some(area))?;
    }
    let in_content = flickable::content_item(e, f)
        .is_some_and(|ci| e.untrack(|| e.visual_parent(area)) == Some(ci));
    if in_content {
        set_parent_item(e, area, None)?;
    }
    Ok(())
}

fn st_of(e: &Engine, area: ObjectId) -> Result<Rc<Attach>, EngineError> {
    e.with(area, |a: &TextArea| a.attach.clone())
}

/// Where the background of `control` goes: the Flickable it is attached
/// to, for a text area that is, and the control itself otherwise.
pub(crate) fn background_parent(e: &Engine, control: ObjectId) -> ObjectId {
    if !is_a::<TextArea>(e, control) {
        return control;
    }
    st_of(e, control)
        .ok()
        .and_then(|st| st.flickable.get())
        .filter(|f| e.is_alive(*f))
        .unwrap_or(control)
}

/// Sizes an area to the Flickable it is attached to, and keeps its cursor
/// in view. The Flickable owns the size of the area it scrolls, as a
/// layout owns its items' sizes, so a size the area declares or a script
/// assigns does not take it out of the Flickable's hands.
fn fill(e: &Engine, f: ObjectId, area: ObjectId) -> Result<Vec<NodeId>, EngineError> {
    // Qt 6.11: the Flickable sizes the area again only when its own size
    // or the size the area asks for changes, so a size given in between
    // stands until then, and turning wrapping on leaves an area wider
    // than the Flickable as wide.
    let size = e.effect_in(area, move |e| {
        let (width, height) = (num(e, f, Item::WIDTH.index), num(e, f, Item::HEIGHT.index));
        let (implicit_width, implicit_height) = (
            num(e, area, Item::IMPLICIT_WIDTH.index),
            num(e, area, Item::IMPLICIT_HEIGHT.index),
        );
        e.untrack(|| {
            // A wrapping area asks for the width of its wrapped lines,
            // which would never let them wrap wider.
            let wraps = num(e, area, TextEditor::WRAP_MODE.index) as i32 != 0;
            let width = if wraps {
                width
            } else {
                width.max(implicit_width)
            };
            // Placed rather than assigned: a binding the author gave the
            // size stays, as it does in Qt, and gives its value again
            // when it next runs.
            for (prop, v) in [
                (Item::WIDTH.index, width),
                (Item::HEIGHT.index, height.max(implicit_height)),
            ] {
                check(
                    e,
                    "the size of a text area",
                    place(e, area, prop, Value::Real(v)),
                );
            }
        });
    })?;
    // Only the cursor moving scrolls: the user scrolling away from it
    // does not bring it back.
    let cursor = e.effect_in(area, move |e| {
        let Value::Rect(cursor) = e.read(area, TextEditor::CURSOR_RECTANGLE.index) else {
            return;
        };
        e.untrack(|| follow_cursor(e, f, area, &cursor));
    })?;
    Ok(vec![size, cursor])
}

/// Scrolls `f` the least that shows `cursor` of `area` with the area's
/// padding around it, as far as the content goes.
fn follow_cursor(e: &Engine, f: ObjectId, area: ObjectId, cursor: &Rect) {
    let axes = [
        (
            Item::X.index,
            Flickable::CONTENT_X.index,
            Item::WIDTH.index,
            Flickable::CONTENT_WIDTH.index,
            TextEditor::LEFT_PADDING.index,
            TextEditor::RIGHT_PADDING.index,
            cursor.x,
            cursor.x + cursor.width,
        ),
        (
            Item::Y.index,
            Flickable::CONTENT_Y.index,
            Item::HEIGHT.index,
            Flickable::CONTENT_HEIGHT.index,
            TextEditor::TOP_PADDING.index,
            TextEditor::BOTTOM_PADDING.index,
            cursor.y,
            cursor.y + cursor.height,
        ),
    ];
    for (horizontal, (at, position, view, content, before, after, lo, hi)) in
        [true, false].into_iter().zip(axes)
    {
        let offset = num(e, area, at);
        let lo = offset + lo - num(e, area, before);
        let hi = offset + hi + num(e, area, after);
        let (now, view) = (num(e, f, position), num(e, f, view));
        let wanted = if lo < now {
            lo
        } else if hi > now + view {
            hi - view
        } else {
            continue;
        };
        let end = (num(e, f, content) - view).max(0.0);
        let to = wanted.clamp(0.0, end);
        if to != now {
            flickable::scroll(e, f, horizontal, to);
        }
    }
}

/// The background of an area, when it is in the Flickable the area is
/// attached to: the Flickable it fills instead of the area.
pub(crate) fn background_host(e: &Engine, area: ObjectId, background: ObjectId) -> ObjectId {
    match e.visual_parent(background) {
        Some(p) if p != area && flickable::is_flickable(e, p) => p,
        _ => area,
    }
}

/// A Flickable that holds an area in `TextArea.flickable` attaches it.
/// The Flickable scrolls what the area it holds asks for, as wide as its
/// lines and as tall as all of them (checked on qml6), following
/// whichever area `TextArea.flickable` names, unless the author sized
/// the content. An area given to another Flickable since is no longer
/// followed: the content keeps the size it had when the area left.
fn content_size(e: &Engine, f: ObjectId, att: ObjectId) -> Result<(), EngineError> {
    for (size, implicit) in [
        (Flickable::CONTENT_WIDTH.index, Item::IMPLICIT_WIDTH.index),
        (Flickable::CONTENT_HEIGHT.index, Item::IMPLICIT_HEIGHT.index),
    ] {
        if is_unset(e, f, size) {
            e.bind_computed(f, size, move |e| {
                let area = object(e, att, TextAreaAttached::FLICKABLE.index)
                    .filter(|a| e.is_alive(*a) && is_a::<TextArea>(e, *a));
                match area {
                    // Qt 6.11: the Flickable the area left keeps its
                    // content size, though it still names the area.
                    Some(a) if is_elsewhere(e, a, f) => e.peek(f, size),
                    Some(a) => Value::Real(num(e, a, implicit)),
                    // -1 is a Flickable's own "not given".
                    None => Value::Real(-1.0),
                }
            })?;
        }
    }
    Ok(())
}

/// Whether `area` is attached, or waits to be, to a Flickable other
/// than `f`.
fn is_elsewhere(e: &Engine, area: ObjectId, f: ObjectId) -> bool {
    st_of(e, area).is_ok_and(|st| {
        st.flickable.get().is_some_and(|x| x != f) || st.pending.get().is_some_and(|(p, _)| p != f)
    })
}

pub(crate) fn register(engine: &Engine) {
    engine.on_attached_created_of::<TextAreaAttached>(|e, owner, att| {
        if !flickable::is_flickable(e, owner) {
            return true;
        }
        let area_of = move |area: Option<ObjectId>, e: &Engine| {
            area.filter(|a| e.is_alive(*a) && is_a::<TextArea>(e, *a))
        };
        let held = Rc::new(Cell::new(None::<ObjectId>));
        let sized = Rc::new(Cell::new(false));
        let take = move |e: &Engine, area: Option<ObjectId>| -> Result<(), EngineError> {
            let area = area_of(area, e);
            if held.get() == area {
                return Ok(());
            }
            // Qt 6.11: the area given before leaves the Flickable and
            // takes its background back; the new one takes its place.
            if let Some(old) = held.replace(area)
                && e.is_alive(old)
            {
                detach(e, old, owner)?;
            }
            let Some(a) = area else {
                return Ok(());
            };
            attach(e, owner, a, Content::Area)?;
            if !sized.replace(true) {
                content_size(e, owner, att)?;
            }
            Ok(())
        };
        let now = e.untrack(|| object(e, att, TextAreaAttached::FLICKABLE.index));
        check(e, "TextArea.flickable", take(e, now));
        let r = e.watch(att, TextAreaAttached::FLICKABLE.index, move |e, v| {
            check(e, "TextArea.flickable", take(e, v.as_object()));
        });
        check(e, "TextArea.flickable", r.map(|_| ()));
        true
    });
}
