//! `ScrollView` (QtQuick.Templates): a pane that scrolls its content.
//!
//! The content item of a view is a Flickable: the one declared in the
//! view, when that is all that was declared in it, or one the view makes
//! and puts what was declared into. The scroll bars are attached to the
//! view (`ScrollBar.vertical`), where the style declares them, and follow
//! that Flickable ([`crate::scroll_bar`]).
//!
//! A `TextArea` that is the one item of a view fills it: as wide as the
//! view while it wraps and no narrower while it does not, no lower than
//! the view, whatever size it was given, and the view follows its cursor (the TextArea documentation's
//! "Scrollable TextArea"; `features/controls/text-area-in-scroll-view.feature`).
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-scrollview.html.
//! What the documentation leaves open (which keys scroll, what the
//! content size is when nothing says) was learned by running `qml6`
//! (Qt 6.11.2); `features/controls/scroll-view.feature` pins it.

use std::cell::Cell;
use std::rc::Rc;

use ljos_a11y::accesskit::Role as AkRole;
use ljos_a11y::{NodeData, Role};
use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, Rect, Value, WriteKind,
    ljos_impl,
};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::{AccessibleAction, AccessibleItem, register_accessible_item};
use ljos_quick::{
    Flickable, Item, KeyEvent, TextEditor, flickable, is_item, place, set_parent_item,
};

use crate::containers::Pane;
use crate::control::{Control, no_key};
use crate::scroll_bar::{scroll_bars, step};
use crate::text_area::TextArea;
use crate::util::{flag, is_a, is_unset, num, object};

/// `ScrollView`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "ScrollView", extends = Pane)]
pub struct ScrollView {
    #[ljos(base)]
    pub pane: Pane,
    #[ljos(notify, readonly)]
    pub effective_scroll_bar_width: f64,
    #[ljos(notify, readonly)]
    pub effective_scroll_bar_height: f64,
    #[ljos(skip)]
    state: Rc<ViewState>,
}

impl Default for ScrollView {
    fn default() -> Self {
        let mut pane = Pane::default();
        // A view is there to be scrolled.
        pane.control.wheel_enabled = true;
        Self {
            pane,
            effective_scroll_bar_width: 0.0,
            effective_scroll_bar_height: 0.0,
            state: Rc::default(),
        }
    }
}

#[derive(Debug, Default)]
struct ViewState {
    /// The Flickable the view made, if it made one.
    made: Cell<Option<ObjectId>>,
    /// Whether the content width and the content height were left for
    /// the view to say.
    derived: [Cell<bool>; 2],
}

fn state_of(engine: &Engine, obj: ObjectId) -> Option<Rc<ViewState>> {
    engine.with(obj, |v: &ScrollView| v.state.clone()).ok()
}

/// The Flickable a view scrolls (tracked).
fn flickable_of(engine: &Engine, view: ObjectId) -> Option<ObjectId> {
    object(engine, view, Control::CONTENT_ITEM.index)
        .filter(|c| flickable::is_flickable(engine, *c))
}

fn items_in(engine: &Engine, view: ObjectId) -> Vec<ObjectId> {
    match engine.read(view, Pane::CONTENT_CHILDREN.index) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| engine.is_alive(*o) && is_item(engine, *o))
            .collect(),
        _ => Vec::new(),
    }
}

/// Gives a view its Flickable before the pane in it looks for a content
/// item: called first thing when a pane is complete, for every pane.
pub(crate) fn prepare(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(engine, obj) else {
        return Ok(());
    };
    let sizes = [Pane::CONTENT_WIDTH.index, Pane::CONTENT_HEIGHT.index];
    for (derived, prop) in st.derived.iter().zip(sizes) {
        derived.set(is_unset(engine, obj, prop));
    }
    let given = engine.untrack(|| object(engine, obj, Control::CONTENT_ITEM.index));
    if given.is_some() {
        return Ok(());
    }
    let declared = engine.untrack(|| items_in(engine, obj));
    let flick = match declared.as_slice() {
        [one] if flickable::is_flickable(engine, *one) => *one,
        _ => {
            let f = engine.create_native_incomplete(Flickable::default(), Some(obj))?;
            // What is scrolled out of the view is not to be seen beside
            // it, and the content of a view rests on whole pixels.
            for prop in [Item::CLIP.index, Flickable::PIXEL_ALIGNED.index] {
                engine.write_internal(f, prop, Value::Bool(true), WriteKind::Initial)?;
            }
            engine.complete(f)?;
            st.made.set(Some(f));
            f
        }
    };
    engine.write_internal(
        obj,
        Control::CONTENT_ITEM.index,
        Value::Object(flick),
        WriteKind::Initial,
    )
}

/// How big the content of a view is in one direction when its author did
/// not say: what the Flickable declared in it says, or what the one item
/// in the Flickable the view made asks for. -1 when nothing says, which
/// leaves it to the Flickable (tracked).
fn content_extent(engine: &Engine, view: ObjectId, st: &ViewState, horizontal: bool) -> f64 {
    let Some(f) = flickable_of(engine, view) else {
        return -1.0;
    };
    if st.made.get() != Some(f) {
        let size = if horizontal {
            Flickable::CONTENT_WIDTH.index
        } else {
            Flickable::CONTENT_HEIGHT.index
        };
        return num(engine, f, size);
    }
    let implicit = if horizontal {
        Item::IMPLICIT_WIDTH.index
    } else {
        Item::IMPLICIT_HEIGHT.index
    };
    match items_in(engine, view).as_slice() {
        [one] => Some(num(engine, *one, implicit))
            .filter(|n| *n > 0.0)
            .unwrap_or(-1.0),
        _ => -1.0,
    }
}

/// Whether anything was declared in the view (tracked).
fn has_content(engine: &Engine, view: ObjectId) -> bool {
    matches!(engine.read(view, Pane::CONTENT_DATA.index), Value::List(l) if !l.is_empty())
}

#[ljos_impl]
impl ScrollView {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        let st = e.with(obj, |v: &ScrollView| v.state.clone())?;
        let axes = [
            (
                Pane::CONTENT_WIDTH.index,
                Flickable::CONTENT_WIDTH.index,
                Control::IMPLICIT_CONTENT_WIDTH.index,
            ),
            (
                Pane::CONTENT_HEIGHT.index,
                Flickable::CONTENT_HEIGHT.index,
                Control::IMPLICIT_CONTENT_HEIGHT.index,
            ),
        ];
        for (i, (size, of_flickable, implicit)) in axes.into_iter().enumerate() {
            if st.derived[i].get() {
                // Instead of what a pane says: its content is not what a
                // view scrolls.
                let st = st.clone();
                e.bind(obj, size, move |e| {
                    Value::Real(content_extent(e, obj, &st, i == 0))
                })?;
            }
            // The content size of the view is the content size of its
            // Flickable, whichever of the two was given it.
            e.effect_in(obj, move |e| {
                let Some(f) = flickable_of(e, obj) else {
                    return;
                };
                let given = e.read(obj, size);
                e.untrack(|| {
                    if !e.read(f, of_flickable).change_equals(&given) {
                        crate::util::check(
                            e,
                            "content size",
                            e.write_derived(f, of_flickable, given),
                        );
                    }
                });
            })?;
            // A view nothing was declared in asks for the -1 it has;
            // otherwise for no less than nothing (checked on qml6).
            e.bind_initial(obj, implicit, move |e| {
                let size = num(e, obj, size);
                Value::Real(if has_content(e, obj) {
                    size.max(0.0)
                } else {
                    size
                })
            })?;
        }

        // What a bar takes of the view: its thickness while it is there.
        let thickness = move |e: &Engine, vertical: bool| {
            let bar = scroll_bars(e, obj)[usize::from(vertical)];
            let across = if vertical {
                Item::WIDTH.index
            } else {
                Item::HEIGHT.index
            };
            match bar {
                Some(b) if flag(e, b, Item::VISIBLE.index) => num(e, b, across),
                _ => 0.0,
            }
        };
        e.bind_initial(
            obj,
            ScrollView::EFFECTIVE_SCROLL_BAR_WIDTH.index,
            move |e| Value::Real(thickness(e, true)),
        )?;
        e.bind_initial(
            obj,
            ScrollView::EFFECTIVE_SCROLL_BAR_HEIGHT.index,
            move |e| Value::Real(thickness(e, false)),
        )?;

        if let Some(f) = st.made.get()
            && let [area] = e.untrack(|| items_in(e, obj)).as_slice()
            && is_a::<TextArea>(e, *area)
        {
            fill_with_text_area(e, f, *area)?;
        }

        raise_bars(e, obj)?;
        e.watch(obj, Control::CONTENT_ITEM.index, move |e, _| {
            crate::util::check(e, "the bars of a view", raise_bars(e, obj));
        })?;

        // The wheel scrolls the Flickable as long as the view lets it.
        e.effect_in(obj, move |e| {
            let on = flag(e, obj, Control::WHEEL_ENABLED.index);
            if let Some(f) = flickable_of(e, obj) {
                flickable::set_wheel_enabled(e, f, on);
            }
        })?;
        Ok(())
    }
}

/// Sizes a TextArea to the Flickable a view made for it, and keeps its
/// cursor in view. The view owns the size of the area it scrolls, as a
/// layout owns its items' sizes, so a size the area declares or a script
/// assigns does not take it out of the view's hands.
fn fill_with_text_area(e: &Engine, f: ObjectId, area: ObjectId) -> Result<(), EngineError> {
    // Qt 6.11: the view sizes the area again only when the Flickable's
    // size or the size the area asks for changes, so a size given in
    // between stands until then, and turning wrapping on leaves an area
    // wider than the view as wide.
    e.effect_in(area, move |e| {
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
                crate::util::check(
                    e,
                    "the size of a text area",
                    place(e, area, prop, Value::Real(v)),
                );
            }
        });
    })?;
    // Only the cursor moving scrolls: the user scrolling away from it
    // does not bring it back.
    e.effect_in(area, move |e| {
        let Value::Rect(cursor) = e.read(area, TextEditor::CURSOR_RECTANGLE.index) else {
            return;
        };
        e.untrack(|| follow_cursor(e, f, area, &cursor));
    })?;
    Ok(())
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

/// Puts the bars of a view above what it scrolls. The style declares
/// them, so they are children of the view before its Flickable is, and
/// would be under it and out of the pointer's reach.
fn raise_bars(engine: &Engine, view: ObjectId) -> Result<(), EngineError> {
    let bars = engine.untrack(|| scroll_bars(engine, view));
    for bar in bars.into_iter().rev().flatten() {
        if engine.untrack(|| engine.visual_parent(bar)) == Some(view) {
            set_parent_item(engine, bar, None)?;
            set_parent_item(engine, bar, Some(view))?;
        }
    }
    Ok(())
}

/// The bar an arrow key steps and which way, for the keys that scroll a
/// view. Qt scrolls with the four arrows only: the page keys, Home, End
/// and Space do nothing in a view (checked on qml6).
fn arrow(key: i32) -> Option<(bool, bool)> {
    match key {
        key::UP => Some((true, false)),
        key::DOWN => Some((true, true)),
        key::LEFT => Some((false, false)),
        key::RIGHT => Some((false, true)),
        _ => None,
    }
}

fn key_press(engine: &Engine, obj: ObjectId, ev: &KeyEvent) -> bool {
    let Some((vertical, forward)) = arrow(ev.key) else {
        return false;
    };
    let Some(bar) = engine.untrack(|| scroll_bars(engine, obj))[usize::from(vertical)] else {
        return false;
    };
    step(engine, bar, forward);
    // Taken also where the bar could go no further.
    true
}

/// The node of a view says how far it is scrolled; the scroll actions
/// scroll its Flickable. A view nobody gave a role is a scroll view to an
/// assistive technology, which Qt's roles have no word for.
fn describe(engine: &Engine, obj: ObjectId, data: &mut NodeData) {
    if data.qt_role == Role::Pane {
        data.role = AkRole::ScrollView;
    }
    if let Some(f) = flickable_of(engine, obj) {
        data.scroll = Some(flickable::scroll_extent(engine, f));
        data.clips_children = flag(engine, f, Item::CLIP.index);
    }
}

fn act(engine: &Engine, obj: ObjectId, action: AccessibleAction) -> bool {
    engine
        .untrack(|| flickable_of(engine, obj))
        .is_some_and(|f| flickable::scroll_by_action(engine, f, action))
}

pub(crate) fn register(engine: &Engine) {
    register_accessible_item(
        engine,
        MetaRef::Static(ScrollView::static_meta()),
        AccessibleItem { describe, act },
    );
    register_key_item(
        engine,
        MetaRef::Static(ScrollView::static_meta()),
        KeyItem {
            shortcut_override: no_key,
            press: key_press,
            release: no_key,
        },
    );
}

/// Whether `obj` is a view that scrolls.
pub(crate) fn is_scroll_view(engine: &Engine, obj: ObjectId) -> bool {
    is_a::<ScrollView>(engine, obj)
}
