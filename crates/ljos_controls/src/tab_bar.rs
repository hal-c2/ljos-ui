//! `TabBar` and `TabButton` (QtQuick.Templates).
//!
//! A tab bar is a container of buttons, one of which is checked: the
//! current one. The bar shares its width out among the buttons that were
//! given none, and makes them all as high as the highest asks.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-tabbar.html and
//! `-tabbutton.html`. The sizes and which checks follow which were read
//! off a running Qt 6.11.2; `features/controls/tab-bar.feature` pins them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ljos_engine::{
    ConnectionId, Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId,
    OverrideContent, OverrideId, PropIndex, QtObject, RestoreMode, Value, WriteKind, ljos_impl,
};
use ljos_quick::{Item, Repeater, follows_implicit_size};

use crate::button::AbstractButton;
use crate::container::{self, Container};
use crate::control::Control;
use crate::taking;
use crate::util::{check, flag, is_a, is_complete, num, set_computed};

fn tab_bar_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![("Position", vec![("Header", 0), ("Footer", 1)])]
}

/// What a bar holds on each of its buttons.
#[derive(Debug, Default)]
struct Held {
    width: Option<OverrideId>,
    height: Option<OverrideId>,
    checked: Option<ConnectionId>,
}

#[derive(Debug, Default)]
pub(crate) struct TabBarState {
    held: RefCell<HashMap<ObjectId, Held>>,
}

/// `TabBar`.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "TabBar",
    extends = Container,
    enums = tab_bar_enums,
    attached = TabBarAttached
)]
pub struct TabBar {
    #[ljos(base)]
    pub container: Container,
    /// `TabBar.Header` or `TabBar.Footer`, for a style that draws the two
    /// differently.
    #[ljos(notify, enumeration = "Position")]
    pub position: i32,
    #[ljos(skip)]
    pub(crate) state: Rc<TabBarState>,
}

/// What `TabBar.index` and its neighbours read on a button of a bar.
#[derive(Debug, LjosObject)]
#[ljos(name = "TabBarAttached", enums = tab_bar_enums)]
pub struct TabBarAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub index: i32,
    #[ljos(notify, readonly, object = "TabBar")]
    pub tab_bar: Option<ObjectId>,
    #[ljos(notify, readonly, enumeration = "Position")]
    pub position: i32,
}

impl Default for TabBarAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            index: -1,
            tab_bar: None,
            position: 0,
        }
    }
}

/// `TabButton`: a checkable button that is a tab of a bar.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "TabButton", extends = AbstractButton)]
pub struct TabButton {
    #[ljos(base)]
    pub button: AbstractButton,
}

impl Default for TabButton {
    fn default() -> Self {
        Self {
            button: AbstractButton {
                checkable: true,
                auto_exclusive: true,
                ..AbstractButton::default()
            },
        }
    }
}

#[ljos_impl]
impl TabBar {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, bar) = (cx.engine, cx.this);
        e.effect_in(bar, move |e| check(e, "TabBar", layout(e, bar)))?;
        e.watch(bar, TabBar::POSITION.index, move |e, _| attach_all(e, bar))?;
        items_changed(e, bar);
        current_changed(e, bar);
        Ok(())
    }
}

fn state_of(engine: &Engine, bar: ObjectId) -> Option<Rc<TabBarState>> {
    engine.with::<TabBar, _>(bar, |b| b.state.clone()).ok()
}

fn attacher() -> MetaRef {
    MetaRef::Static(TabBar::static_meta())
}

/// The tab buttons of a bar, in order and without a copy of the list, as
/// [`container::each`] has them. Anything else declared in one stands among
/// them at its own size: it has no part in the bar's size nor in how the
/// bar shares its width out (qml6).
fn tabs(engine: &Engine, bar: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
    container::each(engine, bar).filter(move |i| is_a::<TabButton>(engine, *i))
}

/// Whether an item that becomes a child of the container `me` is taken in
/// as far as a tab bar goes, which takes no item but its buttons. What a
/// repeater makes is taken in one by one.
pub(crate) fn takes(e: &Engine, me: ObjectId, child: ObjectId) -> bool {
    !is_a::<TabBar>(e, me) || is_a::<TabButton>(e, child) || is_a::<Repeater>(e, child)
}

/// What the bar's tab buttons ask for together along one axis (tracked):
/// the widths one beside the other with the spacing between, or the highest
/// height. None for a container that is no tab bar.
pub(crate) fn content_size(engine: &Engine, bar: ObjectId, horizontal: bool) -> Option<f64> {
    if !is_a::<TabBar>(engine, bar) {
        return None;
    }
    let _ = engine.read(bar, Container::COUNT.index);
    let held = state_of(engine, bar)?;
    let asked = |item: ObjectId, h: bool| -> f64 {
        let ours = held.held.borrow().get(&item).is_some_and(|x| {
            if h {
                x.width.is_some()
            } else {
                x.height.is_some()
            }
        });
        let (size, implicit) = if h {
            (Item::WIDTH, Item::IMPLICIT_WIDTH)
        } else {
            (Item::HEIGHT, Item::IMPLICIT_HEIGHT)
        };
        // Both are read, so that a button the bar holds only after this
        // first ran still brings it back when what it asks for changes:
        // the bar may hold it at the very size it had.
        let implicit = num(engine, item, implicit.index);
        let size = num(engine, item, size.index);
        if ours { implicit } else { size }
    };
    if horizontal {
        let spacing = num(engine, bar, Control::SPACING.index);
        let (count, widths) =
            tabs(engine, bar).fold((0_usize, 0.0), |(n, sum), i| (n + 1, sum + asked(i, true)));
        Some(widths + count.saturating_sub(1) as f64 * spacing)
    } else {
        Some(
            tabs(engine, bar)
                .map(|i| asked(i, false))
                .fold(0.0, f64::max),
        )
    }
}

/// The tab buttons that were given no width share what the others leave
/// of the bar; every one that was given no height is as high as the
/// content.
fn layout(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, bar) else {
        return Ok(());
    };
    let _ = e.read(bar, Container::COUNT.index);
    let available = num(e, bar, Control::AVAILABLE_WIDTH.index);
    let spacing = num(e, bar, Control::SPACING.index);
    let height = num(e, bar, Container::CONTENT_HEIGHT.index);
    let mut free = available - tabs(e, bar).count().saturating_sub(1) as f64 * spacing;
    let mut shared = 0usize;
    for item in tabs(e, bar) {
        if st
            .held
            .borrow()
            .get(&item)
            .is_some_and(|h| h.width.is_some())
        {
            shared += 1;
        } else {
            free -= num(e, item, Item::WIDTH.index);
        }
    }
    let each = if shared > 0 {
        (free / shared as f64).max(0.0)
    } else {
        0.0
    };
    e.untrack(|| {
        for item in tabs(e, bar) {
            let (w, h) = {
                let held = st.held.borrow();
                let Some(x) = held.get(&item) else { continue };
                (x.width, x.height)
            };
            let put = |prop: PropIndex, layer: OverrideId, v: f64| {
                if e.read(item, prop).to_number() == v {
                    return Ok(());
                }
                e.write_internal(item, prop, Value::Real(v), WriteKind::Override(layer))
            };
            if let Some(w) = w {
                put(Item::WIDTH.index, w, each)?;
            }
            if let Some(h) = h {
                put(Item::HEIGHT.index, h, height)?;
            }
        }
        Ok(())
    })
}

fn hold(e: &Engine, item: ObjectId, prop: PropIndex) -> Result<OverrideId, EngineError> {
    let now = e.untrack(|| e.read(item, prop));
    e.push_override(item, prop, OverrideContent::Value(now))
}

/// The bar's items changed: each knows where it is, and the bar holds the
/// size of the new tab buttons.
pub(crate) fn items_changed(e: &Engine, bar: ObjectId) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    for item in container::each(e, bar) {
        if st.held.borrow().contains_key(&item) {
            continue;
        }
        let mut held = Held::default();
        let complete = is_complete(e, item);
        let r = (|| -> Result<(), EngineError> {
            if complete {
                hold_size(e, item, &mut held)?;
            }
            if is_a::<AbstractButton>(e, item) {
                held.checked = Some(e.connect_by_name(item, "checkedChanged", move |e, _| {
                    checked_changed(e, bar, item);
                })?);
            }
            Ok(())
        })();
        check(e, "TabBar", r);
        st.held.borrow_mut().insert(item, held);
        if !complete && is_a::<AbstractButton>(e, item) {
            taking::when_complete(e, item, move |e| button_completed(e, bar, item));
        }
    }
    attach_all(e, bar);
}

/// Holds the width and the height that a tab button was not given.
fn hold_size(e: &Engine, item: ObjectId, held: &mut Held) -> Result<(), EngineError> {
    if !is_a::<TabButton>(e, item) {
        return Ok(());
    }
    if e.untrack(|| follows_implicit_size(e, item, true)) {
        held.width = Some(hold(e, item, Item::WIDTH.index)?);
    }
    if e.untrack(|| follows_implicit_size(e, item, false)) {
        held.height = Some(hold(e, item, Item::HEIGHT.index)?);
    }
    Ok(())
}

/// A button that was put in the bar as it was made has what it was made
/// with: whether it has a size of its own, and whether it is checked.
fn button_completed(e: &Engine, bar: ObjectId, item: ObjectId) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    // It may have left meanwhile.
    let Some(mut held) = st.held.borrow_mut().remove(&item) else {
        return;
    };
    let r = hold_size(e, item, &mut held);
    st.held.borrow_mut().insert(item, held);
    check(e, "TabBar", r);
    if e.untrack(|| flag(e, item, AbstractButton::CHECKED.index)) {
        checked_changed(e, bar, item);
    }
    current_changed(e, bar);
    check(e, "TabBar", e.untrack(|| layout(e, bar)));
}

/// `item` left the bar: what the bar held on it goes.
pub(crate) fn left(e: &Engine, bar: ObjectId, item: ObjectId) {
    let Some(st) = state_of(e, bar) else {
        return;
    };
    let Some(held) = st.held.borrow_mut().remove(&item) else {
        return;
    };
    if let Some(c) = held.checked {
        e.disconnect(c);
    }
    for (prop, layer) in [
        (Item::WIDTH.index, held.width),
        (Item::HEIGHT.index, held.height),
    ] {
        if let Some(layer) = layer {
            let _ = e.remove_override(item, prop, layer, RestoreMode::BindingOrValue);
        }
    }
    if let Some(att) = e.existing_attached_object(item, &attacher()) {
        let r = set_computed(e, att, TabBarAttached::INDEX.index, Value::Int(-1))
            .and_then(|()| set_computed(e, att, TabBarAttached::TAB_BAR.index, Value::Null));
        check(e, "TabBar", r);
    }
}

fn attach_all(e: &Engine, bar: ObjectId) {
    let position = e.untrack(|| num(e, bar, TabBar::POSITION.index)) as i32;
    for (i, item) in container::each(e, bar).enumerate() {
        let r = e.attached_object(item, &attacher()).and_then(|att| {
            set_computed(e, att, TabBarAttached::INDEX.index, Value::Int(i as i32))?;
            set_computed(e, att, TabBarAttached::TAB_BAR.index, Value::Object(bar))?;
            set_computed(e, att, TabBarAttached::POSITION.index, Value::Int(position))
        });
        check(e, "TabBar", r);
    }
}

/// The current button is the checked one.
pub(crate) fn current_changed(e: &Engine, bar: ObjectId) {
    if !is_a::<TabBar>(e, bar) {
        return;
    }
    let cur = container::current_index(e, bar);
    for (i, item) in container::each(e, bar).enumerate() {
        // One that is still being made is seen to when it is complete.
        if !is_a::<AbstractButton>(e, item) || !is_complete(e, item) {
            continue;
        }
        let on = i as i32 == cur;
        let was = e.untrack(|| flag(e, item, AbstractButton::CHECKED.index));
        if on != was {
            let r =
                crate::util::set_derived(e, item, AbstractButton::CHECKED.index, Value::Bool(on));
            check(e, "TabBar", r);
        }
    }
}

/// A button that is checked, by a click or by its author, is the current
/// one.
fn checked_changed(e: &Engine, bar: ObjectId, item: ObjectId) {
    if !e.is_alive(bar) || !e.is_alive(item) {
        return;
    }
    if !e.untrack(|| flag(e, item, AbstractButton::CHECKED.index)) {
        return;
    }
    if let Some(i) = container::each(e, bar).position(|x| x == item) {
        container::set_current(e, bar, i as i32);
    }
}
