//! `SplitView` (QtQuick.Templates): a container that lays its items out
//! side by side, with a handle between each two that the user drags to
//! give one more room and its neighbour less.
//!
//! Each item is as long as it prefers (`SplitView.preferredWidth`, or its
//! implicit size), kept between its minimum and its maximum. One item
//! fills what is left: the first that says `SplitView.fillWidth` (or
//! `fillHeight`), or else the last. A handle is made from the `handle`
//! component for every item but the last, as a child of the view, and
//! dragging it sets the preferred size of the item on the side away from
//! the one that fills.
//!
//! An item that is not visible takes no room and is left where it was, as
//! Qt's view leaves it. The handle after it is hidden, and so is the handle
//! after the last item shown, which has nothing after it to separate.
//!
//! `saveState()` gives the preferred sizes that were set, by index, and
//! `restoreState()` puts them back. Qt's state is an `ArrayBuffer`; Ljós
//! has no such value, so it is a string here, as opaque.
//!
//! `windowSplitter`, Ljós's own and off unless a style turns it on, makes
//! each handle a window splitter (WAI-ARIA APG): it takes the keyboard on
//! Tab, tells an assistive technology where it is as a share of the view,
//! between where the item it resizes lets it go, and the keys move it.
//! Left and Right move it in a row, mirrored with the view, Up and Down in
//! a column, Home and End as far as it goes, and Enter folds the item up
//! to its least and opens it again over `collapseDuration`. A row of such
//! a view that is mirrored reads from the right. Qt's handles take no
//! keyboard and its row reads from the left whatever the view's mirroring,
//! so the compatible styles leave it off.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-splitview.html.
//! The sizes, the handle and what the items read of `SplitView.` were read
//! off a running Qt 6.11.2; `features/controls/split-view.feature` pins
//! them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_a11y::Role;
use ljos_engine::{
    Atom, Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, QtObject, Value,
    ljos_impl,
};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::{
    Accessible, AccessibleAttached, Animation, Item, KeyEvent, NumberAnimation, PointerEvent,
    PointerItem, PropertyAnimation, register_hover_move, register_pointer_item, set_parent_item,
};
use ljos_render::kurbo;

use crate::container::{self, Container};
use crate::control::{Control, hover, is_left, no_key, takes_input};
use crate::util::{author_set, check, flag, is_a, is_unset, num, object, set_computed, warn};

/// `Qt.Horizontal`.
const HORIZONTAL: i32 = 1;
/// `Qt.Vertical`.
const VERTICAL: i32 = 2;

/// How far an arrow key, or an assistive technology's increase, moves a
/// window splitter, in pixels: a step a pointer could make, and few
/// enough of them across a pane.
const KEY_STEP: f64 = 16.0;

/// What a split view keeps that QML does not see.
#[derive(Debug, Default)]
pub(crate) struct SplitState {
    /// The handle after each item but the last, in order.
    handles: RefCell<Vec<ObjectId>>,
    /// The handle the pointer drags, if any.
    drag: Cell<Option<Drag>>,
    /// The handle the pointer is over.
    over: Cell<Option<ObjectId>>,
    /// Each handle whose item Enter folded up, and how long the item was.
    folded: RefCell<Vec<(ObjectId, f64)>>,
    /// What folds an item up and opens it again.
    anim: Cell<Option<ObjectId>>,
    /// Where the fold `anim` runs ends, so that one stopped part way is
    /// put there: its handle's `collapsed` and what Enter opens it to
    /// again were written for that end.
    fold_to: Cell<Option<FoldTo>>,
}

/// The end of a fold that is running.
#[derive(Clone, Copy, Debug)]
struct FoldTo {
    handle: ObjectId,
    item: ObjectId,
    vertical: bool,
    to: f64,
}

/// A drag of a handle: which item it resizes, from where.
#[derive(Clone, Copy, Debug)]
struct Drag {
    handle: ObjectId,
    item: ObjectId,
    /// Where the press was along the view.
    from: f64,
    /// How long the item was then.
    size: f64,
    /// +1 when the item is before the handle (dragging away from it makes
    /// it longer), -1 when it is after.
    sign: f64,
}

/// `SplitView`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "SplitView",
    extends = Container,
    attached = SplitViewAttached
)]
pub struct SplitView {
    #[ljos(base)]
    pub container: Container,
    /// `Qt.Horizontal` or `Qt.Vertical`.
    #[ljos(notify, enumeration = "Qt.Orientation")]
    pub orientation: i32,
    /// Whether the user is dragging a handle.
    #[ljos(notify, readonly)]
    pub resizing: bool,
    /// What each handle is made from.
    #[ljos(notify, object = "Component")]
    pub handle: Option<ObjectId>,
    /// Ljós's own; Qt has no such property. Each handle is a window
    /// splitter that the keyboard and an assistive technology move, and a
    /// mirrored row reads from the right.
    #[ljos(notify)]
    pub window_splitter: bool,
    /// Ljós's own; Qt has no such property. How long, in milliseconds,
    /// Enter takes to fold an item up or open it again; 0 is at once.
    #[ljos(notify)]
    pub collapse_duration: i32,
    #[ljos(skip)]
    pub(crate) state: Rc<SplitState>,
}

impl Default for SplitView {
    fn default() -> Self {
        Self {
            container: Container::default(),
            orientation: HORIZONTAL,
            resizing: false,
            handle: None,
            window_splitter: false,
            collapse_duration: 0,
            state: Rc::default(),
        }
    }
}

/// What `SplitView.` reads and sets on an item of a view.
#[derive(Debug, LjosObject)]
#[ljos(name = "SplitViewAttached")]
pub struct SplitViewAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly, object = "SplitView")]
    pub view: Option<ObjectId>,
    #[ljos(notify, reset)]
    pub minimum_width: f64,
    #[ljos(notify, reset)]
    pub minimum_height: f64,
    /// -1: as long as the item's implicit size.
    #[ljos(notify, reset)]
    pub preferred_width: f64,
    #[ljos(notify, reset)]
    pub preferred_height: f64,
    #[ljos(notify, reset)]
    pub maximum_width: f64,
    #[ljos(notify, reset)]
    pub maximum_height: f64,
    #[ljos(notify)]
    pub fill_width: bool,
    #[ljos(notify)]
    pub fill_height: bool,
}

impl Default for SplitViewAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            view: None,
            minimum_width: 0.0,
            minimum_height: 0.0,
            preferred_width: -1.0,
            preferred_height: -1.0,
            maximum_width: f64::INFINITY,
            maximum_height: f64::INFINITY,
            fill_width: false,
            fill_height: false,
        }
    }
}

/// `SplitHandle`: only what it attaches to a handle.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "SplitHandle",
    attached = SplitHandleAttached,
    uncreatable
)]
pub struct SplitHandle {}

/// What `SplitHandle.` reads on a handle.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "SplitHandleAttached")]
pub struct SplitHandleAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub hovered: bool,
    #[ljos(notify, readonly)]
    pub pressed: bool,
    /// Ljós's own, as the rest: where a window splitter is, as a percentage
    /// of the view from where it reads from. 0 with `windowSplitter` off.
    #[ljos(notify, readonly)]
    pub value: f64,
    /// The least `value` the item it resizes lets it have.
    #[ljos(notify, readonly)]
    pub minimum_value: f64,
    /// The greatest.
    #[ljos(notify, readonly)]
    pub maximum_value: f64,
    /// How far a key moves it, as a percentage.
    #[ljos(notify, readonly)]
    pub step_size: f64,
    /// Whether Enter folded the item it resizes up.
    #[ljos(notify, readonly)]
    pub collapsed: bool,
}

#[ljos_impl]
impl SplitView {
    /// The preferred sizes that were set, by index.
    #[ljos(invokable, name = "saveState")]
    fn save_state(cx: &Cx) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let mut kept = Vec::new();
        for (i, item) in container::items(e, me).into_iter().enumerate() {
            let Some(att) = e.existing_attached_object(item, &attacher()) else {
                continue;
            };
            let (w, h) = e.untrack(|| {
                (
                    num(e, att, SplitViewAttached::PREFERRED_WIDTH.index),
                    num(e, att, SplitViewAttached::PREFERRED_HEIGHT.index),
                )
            });
            if w >= 0.0 || h >= 0.0 {
                kept.push(Kept {
                    index: i,
                    width: w,
                    height: h,
                });
            }
        }
        Value::String(encode(&kept).into())
    }

    /// Puts back the preferred sizes `saveState()` gave. False, with a
    /// warning, for anything else.
    #[ljos(invokable, name = "restoreState")]
    fn restore_state(cx: &Cx, state: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let decoded = match &state {
            Value::String(s) => decode(s),
            _ => None,
        };
        let Some(kept) = decoded else {
            warn(
                e,
                "Error reading SplitView state: not a state saveState() gave",
            );
            return Value::Bool(false);
        };
        let items = container::items(e, me);
        for k in kept {
            let Some(item) = items.get(k.index) else {
                continue;
            };
            let r = e.attached_object(*item, &attacher()).and_then(|att| {
                set_computed(
                    e,
                    att,
                    SplitViewAttached::PREFERRED_WIDTH.index,
                    Value::Real(k.width),
                )?;
                set_computed(
                    e,
                    att,
                    SplitViewAttached::PREFERRED_HEIGHT.index,
                    Value::Real(k.height),
                )
            });
            check(e, "SplitView", r);
        }
        Value::Bool(true)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        make_content_item(e, me)?;
        e.watch(me, SplitView::HANDLE.index, move |e, _| {
            check(e, "SplitView", remake_handles(e, me));
        })?;
        items_changed(e, me);
        // Handles made again are exposed or not, as the view now says:
        // what made one a window splitter is undone with it.
        e.watch(me, SplitView::WINDOW_SPLITTER.index, move |e, _| {
            check(e, "SplitView", remake_handles(e, me));
        })?;
        expose_handles(e, me);
        e.effect_in(me, move |e| check(e, "SplitView", layout(e, me)))?;
        Ok(())
    }
}

/// The template lays its items out in an item of its own, unless it was
/// given one.
pub(crate) fn make_content_item(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    if e.untrack(|| object(e, me, Control::CONTENT_ITEM.index))
        .is_some()
    {
        return Ok(());
    }
    let ci = e.create_native_incomplete(Item::default(), Some(me))?;
    e.complete(ci)?;
    crate::util::set_derived(e, me, Control::CONTENT_ITEM.index, Value::Object(ci))
}

fn state_of(engine: &Engine, me: ObjectId) -> Option<Rc<SplitState>> {
    engine.with::<SplitView, _>(me, |v| v.state.clone()).ok()
}

fn attacher() -> MetaRef {
    MetaRef::Static(SplitView::static_meta())
}

fn handle_attacher() -> MetaRef {
    MetaRef::Static(SplitHandle::static_meta())
}

fn is_vertical(engine: &Engine, me: ObjectId) -> bool {
    num(engine, me, SplitView::ORIENTATION.index) as i32 == VERTICAL
}

fn is_splitter(engine: &Engine, me: ObjectId) -> bool {
    flag(engine, me, SplitView::WINDOW_SPLITTER.index)
}

/// Whether the view's row reads from the right (tracked).
fn reads_from_right(engine: &Engine, me: ObjectId) -> bool {
    is_splitter(engine, me) && !is_vertical(engine, me) && flag(engine, me, Control::MIRRORED.index)
}

// ---------------------------------------------------------------- layout

/// What an item asks for along the view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ask {
    implicit: f64,
    minimum: f64,
    /// Negative: none, the implicit size is preferred.
    preferred: f64,
    maximum: f64,
    fill: bool,
    /// False: the item is hidden and takes no room.
    shown: bool,
}

impl Default for Ask {
    fn default() -> Self {
        Self {
            implicit: 0.0,
            minimum: 0.0,
            preferred: -1.0,
            maximum: f64::INFINITY,
            fill: false,
            shown: true,
        }
    }
}

impl Ask {
    fn clamp(&self, v: f64) -> f64 {
        v.min(self.maximum).max(self.minimum)
    }

    fn wanted(&self) -> f64 {
        self.clamp(if self.preferred >= 0.0 {
            self.preferred
        } else {
            self.implicit
        })
    }
}

/// The item that takes what is left: the first shown that fills, or the
/// last shown.
fn filler(asks: &[Ask]) -> Option<usize> {
    asks.iter()
        .position(|a| a.shown && a.fill)
        .or_else(|| asks.iter().rposition(|a| a.shown))
}

/// Where each item starts along the view and how long it is, with `room`
/// to share and handles `handle` long between the items shown. A hidden
/// item has no place.
fn lay_out(asks: &[Ask], room: f64, handle: f64) -> Vec<Option<(f64, f64)>> {
    let fill = filler(asks);
    let shown = asks.iter().filter(|a| a.shown).count();
    let handles = handle * shown.saturating_sub(1) as f64;
    let others: f64 = asks
        .iter()
        .enumerate()
        .filter(|(i, a)| a.shown && Some(*i) != fill)
        .map(|(_, a)| a.wanted())
        .sum();
    let mut at = 0.0;
    asks.iter()
        .enumerate()
        .map(|(i, a)| {
            if !a.shown {
                return None;
            }
            let size = if Some(i) == fill {
                a.clamp((room - others - handles).max(0.0))
            } else {
                a.wanted()
            };
            let start = at;
            at += size + handle;
            Some((start, size))
        })
        .collect()
}

/// Whether the handle after each item but the last is shown: only between
/// an item shown and a later one shown.
fn handles_shown(asks: &[Ask]) -> Vec<bool> {
    let last = asks.iter().rposition(|a| a.shown);
    (0..asks.len().saturating_sub(1))
        .map(|i| asks[i].shown && last.is_some_and(|l| i < l))
        .collect()
}

/// The item that dragging the handle after item `i` resizes, and +1 when
/// it is before the handle or -1 when after: the one on the handle's side
/// away from the item that fills, and past any hidden ones.
fn resized(asks: &[Ask], i: usize) -> Option<(usize, f64)> {
    if filler(asks).is_some_and(|f| i < f) {
        return Some((i, 1.0));
    }
    let next = (i + 1..asks.len()).find(|j| asks[*j].shown)?;
    Some((next, -1.0))
}

/// How far the handle after item `i` can go, as the item it resizes and
/// the one that fills let it, along the view from where it reads from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    /// The item it resizes, and +1 when that is before it.
    item: usize,
    sign: f64,
    /// Where the handle starts.
    at: f64,
    /// How long the item is, and how short and how long it can be.
    size: f64,
    lo: f64,
    hi: f64,
}

impl Reach {
    /// The least and the greatest place the handle can start at.
    fn span(&self) -> (f64, f64) {
        let (less, more) = (self.size - self.lo, self.hi - self.size);
        if self.sign > 0.0 {
            (self.at - less, self.at + more)
        } else {
            (self.at - more, self.at + less)
        }
    }

    /// How long the item is with the handle at `to`.
    fn size_for(&self, to: f64) -> f64 {
        (self.size + self.sign * (to - self.at)).clamp(self.lo, self.hi)
    }
}

/// The reach of the handle after item `i`, with the items placed as
/// [`lay_out`] places them. The item that fills gives what it can above
/// its minimum, and takes what it can below its maximum.
fn reach(asks: &[Ask], placed: &[Option<(f64, f64)>], i: usize) -> Option<Reach> {
    let (item, sign) = resized(asks, i)?;
    let (start, len) = (*placed.get(i)?)?;
    let (_, size) = (*placed.get(item)?)?;
    let a = asks[item];
    let (mut lo, mut hi) = (a.minimum, a.maximum);
    if let Some(f) = filler(asks)
        && let Some((_, room)) = placed[f]
    {
        hi = hi.min(size + room - asks[f].minimum);
        lo = lo.max(size - (asks[f].maximum - room));
    }
    Some(Reach {
        item,
        sign,
        at: start + len,
        size,
        lo: lo.min(size),
        hi: hi.max(size),
    })
}

/// What `item` asks for along the view (tracked).
fn ask_of(e: &Engine, item: ObjectId, vertical: bool) -> Ask {
    let implicit = if vertical {
        Item::IMPLICIT_HEIGHT
    } else {
        Item::IMPLICIT_WIDTH
    };
    let mut ask = Ask {
        implicit: num(e, item, implicit.index),
        ..Ask::default()
    };
    if let Some(att) = e.existing_attached_object(item, &attacher()) {
        let ([min, pref, max], fill) = if vertical {
            (
                [
                    SplitViewAttached::MINIMUM_HEIGHT,
                    SplitViewAttached::PREFERRED_HEIGHT,
                    SplitViewAttached::MAXIMUM_HEIGHT,
                ]
                .map(|p| p.index),
                SplitViewAttached::FILL_HEIGHT.index,
            )
        } else {
            (
                [
                    SplitViewAttached::MINIMUM_WIDTH,
                    SplitViewAttached::PREFERRED_WIDTH,
                    SplitViewAttached::MAXIMUM_WIDTH,
                ]
                .map(|p| p.index),
                SplitViewAttached::FILL_WIDTH.index,
            )
        };
        ask.minimum = num(e, att, min);
        ask.preferred = num(e, att, pref);
        ask.maximum = num(e, att, max);
        ask.fill = flag(e, att, fill);
    }
    ask
}

/// What each of `items` asks for (tracked), and whether it is shown.
fn asks_of(e: &Engine, items: &[ObjectId], vertical: bool) -> Vec<Ask> {
    items
        .iter()
        .map(|item| Ask {
            shown: flag(e, *item, Item::VISIBLE.index),
            ..ask_of(e, *item, vertical)
        })
        .collect()
}

/// How long a handle is along the view (tracked).
fn handle_length(e: &Engine, handle: ObjectId, vertical: bool) -> f64 {
    let p = if vertical {
        Item::IMPLICIT_HEIGHT
    } else {
        Item::IMPLICIT_WIDTH
    };
    num(e, handle, p.index)
}

/// Puts each item and each handle where the asks say. Everything it reads
/// is a dependency.
fn layout(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    // A hidden view makes every item read `visible: false`, which is not
    // the items hiding: it lays nothing out until it is shown, and keeps
    // the room each had. Qt 6.11: a hidden view does not lay out at all,
    // not even after its size changes.
    if !flag(e, me, Item::VISIBLE.index) {
        return Ok(());
    }
    let _ = e.read(me, Container::COUNT.index);
    let vertical = is_vertical(e, me);
    let items = container::items(e, me);
    let handles = st.handles.borrow().clone();
    let asks = asks_of(e, &items, vertical);
    let handle = handles
        .first()
        .map_or(0.0, |h| handle_length(e, *h, vertical));
    let (w, h) = (
        num(e, me, Control::AVAILABLE_WIDTH.index),
        num(e, me, Control::AVAILABLE_HEIGHT.index),
    );
    let (left, top) = (
        num(e, me, Control::LEFT_PADDING.index),
        num(e, me, Control::TOP_PADDING.index),
    );
    let (room, across) = if vertical { (h, w) } else { (w, h) };
    let placed = lay_out(&asks, room, handle);
    let shown = handles_shown(&asks);
    let splitter = is_splitter(e, me);
    let from_right = reads_from_right(e, me);
    e.untrack(|| {
        e.batch(|| {
            let put = |obj: ObjectId, start: f64, size: f64, across: f64, at: (f64, f64)| {
                let start = if from_right {
                    room - start - size
                } else {
                    start
                };
                let (x, y, w, h) = if vertical {
                    (at.0, at.1 + start, across, size)
                } else {
                    (at.0 + start, at.1, size, across)
                };
                set_computed(e, obj, Item::X.index, Value::Real(x))?;
                set_computed(e, obj, Item::Y.index, Value::Real(y))?;
                set_computed(e, obj, Item::WIDTH.index, Value::Real(w))?;
                set_computed(e, obj, Item::HEIGHT.index, Value::Real(h))
            };
            for (item, at) in items.iter().zip(&placed) {
                if let Some((start, size)) = at {
                    put(*item, *start, *size, across, (0.0, 0.0))?;
                }
            }
            // A handle is a child of the view, past the padding. One after
            // a hidden item stays where it was, as the item does.
            for ((handle_item, at), shown) in handles.iter().zip(&placed).zip(&shown) {
                if let Some((start, size)) = at {
                    put(*handle_item, start + size, handle, across, (left, top))?;
                }
                set_computed(e, *handle_item, Item::VISIBLE.index, Value::Bool(*shown))?;
            }
            if splitter {
                for (i, handle_item) in handles.iter().enumerate() {
                    if let Some(r) = reach(&asks, &placed, i) {
                        tell_reach(e, *handle_item, &r, room)?;
                    }
                }
            }
            Ok(())
        })
    })
}

/// Puts where a window splitter is, and how far it goes, on its
/// `SplitHandle.`, as percentages of `room`.
fn tell_reach(e: &Engine, handle: ObjectId, r: &Reach, room: f64) -> Result<(), EngineError> {
    let share = |px: f64| {
        if room > 0.0 { 100.0 * px / room } else { 0.0 }
    };
    let (lo, hi) = r.span();
    let att = e.attached_object(handle, &handle_attacher())?;
    for (p, v) in [
        (SplitHandleAttached::VALUE, r.at),
        (SplitHandleAttached::MINIMUM_VALUE, lo),
        (SplitHandleAttached::MAXIMUM_VALUE, hi),
        (SplitHandleAttached::STEP_SIZE, KEY_STEP),
    ] {
        set_computed(e, att, p.index, Value::Real(share(v)))?;
    }
    Ok(())
}

// ----------------------------------------------------------- the items

/// The items changed: each knows its view, and there is a handle after
/// every one but the last.
pub(crate) fn items_changed(e: &Engine, me: ObjectId) {
    if !is_a::<SplitView>(e, me) {
        return;
    }
    let Some(st) = state_of(e, me) else {
        return;
    };
    let mut items = 0usize;
    for item in container::each(e, me) {
        items += 1;
        let r = e
            .attached_object(item, &attacher())
            .and_then(|att| set_computed(e, att, SplitViewAttached::VIEW.index, Value::Object(me)));
        check(e, "SplitView", r);
    }
    let want = items.saturating_sub(1);
    if st.handles.borrow().len() != want {
        check(e, "SplitView", fit_handles(e, me, &st, want));
    }
}

/// An item that left the view no longer reads it.
pub(crate) fn left(e: &Engine, me: ObjectId, item: ObjectId) {
    if !is_a::<SplitView>(e, me) {
        return;
    }
    if let Some(att) = e.existing_attached_object(item, &attacher()) {
        check(
            e,
            "SplitView",
            set_computed(e, att, SplitViewAttached::VIEW.index, Value::Null),
        );
    }
}

/// Makes or destroys handles until there are `want`.
fn fit_handles(e: &Engine, me: ObjectId, st: &SplitState, want: usize) -> Result<(), EngineError> {
    let component = e.untrack(|| object(e, me, SplitView::HANDLE.index));
    loop {
        let have = st.handles.borrow().len();
        if have > want {
            let popped = st.handles.borrow_mut().pop();
            if let Some(h) = popped {
                if st.fold_to.get().is_some_and(|f| f.handle == h) {
                    stop_fold(e, st);
                }
                st.folded.borrow_mut().retain(|(f, _)| *f != h);
                e.destroy(h);
            }
            continue;
        }
        if have == want {
            return Ok(());
        }
        let Some(c) = component else {
            return Ok(());
        };
        // The view owns it, but it is none of the view's items.
        let h = e.component_create_owned(c, me, |e, h| {
            if ljos_quick::is_item(e, h) {
                let put = || set_parent_item(e, h, Some(me));
                check(e, "SplitView", crate::taking::without(e, me, put));
            }
        })?;
        if !ljos_quick::is_item(e, h) {
            e.destroy(h);
            return Ok(());
        }
        st.handles.borrow_mut().push(h);
        if e.untrack(|| is_splitter(e, me)) {
            check(e, "SplitHandle", expose(e, me, h));
        }
    }
}

/// The handle component was replaced: every handle is made again.
fn remake_handles(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    st.drag.set(None);
    st.over.set(None);
    stop_fold(e, &st);
    st.folded.borrow_mut().clear();
    for h in st.handles.borrow_mut().drain(..) {
        e.destroy(h);
    }
    let want = container::items(e, me).len().saturating_sub(1);
    fit_handles(e, me, &st, want)
}

// ----------------------------------------------------------- the pointer

/// The handle under `at`, a point in the view, and its index.
fn handle_at(e: &Engine, st: &SplitState, at: kurbo::Point) -> Option<(usize, ObjectId)> {
    e.untrack(|| {
        st.handles
            .borrow()
            .iter()
            .copied()
            .enumerate()
            .find(|(_, h)| {
                if !flag(e, *h, Item::VISIBLE.index) {
                    return false;
                }
                let x = num(e, *h, Item::X.index);
                let y = num(e, *h, Item::Y.index);
                ljos_quick::contains_point(e, *h, at - kurbo::Vec2::new(x, y))
            })
    })
}

fn mark(e: &Engine, handle: ObjectId, prop: ljos_engine::PropIndex, on: bool) {
    if !e.is_alive(handle) {
        return;
    }
    let r = e
        .attached_object(handle, &handle_attacher())
        .and_then(|att| set_computed(e, att, prop, Value::Bool(on)));
    check(e, "SplitHandle", r);
}

fn along(e: &Engine, me: ObjectId, at: kurbo::Point) -> f64 {
    if e.untrack(|| is_vertical(e, me)) {
        at.y
    } else {
        at.x
    }
}

fn press(e: &Engine, me: ObjectId, ev: &PointerEvent, at: kurbo::Point) -> bool {
    if !(takes_input(e, me) && is_left(ev)) {
        return false;
    }
    let Some(st) = state_of(e, me) else {
        return false;
    };
    let Some((i, handle)) = handle_at(e, &st, at) else {
        // A view is opaque to the pointer, as any control.
        return true;
    };
    // A fold running is put at its end first: the drag starts from there.
    stop_fold(e, &st);
    let items = container::items(e, me);
    let vertical = e.untrack(|| is_vertical(e, me));
    let asks = e.untrack(|| asks_of(e, &items, vertical));
    let Some((index, sign)) = resized(&asks, i) else {
        return true;
    };
    let Some(item) = items.get(index).copied() else {
        return true;
    };
    let size = e.untrack(|| {
        let p = if vertical { Item::HEIGHT } else { Item::WIDTH };
        num(e, item, p.index)
    });
    // A row that reads from the right has its items the other way round.
    let sign = if e.untrack(|| reads_from_right(e, me)) {
        -sign
    } else {
        sign
    };
    unfold(e, &st, handle);
    st.drag.set(Some(Drag {
        handle,
        item,
        from: along(e, me, at),
        size,
        sign,
    }));
    mark(e, handle, SplitHandleAttached::PRESSED.index, true);
    check(
        e,
        "SplitView",
        set_computed(e, me, SplitView::RESIZING.index, Value::Bool(true)),
    );
    true
}

fn moved(e: &Engine, me: ObjectId, _ev: &PointerEvent, at: kurbo::Point) {
    let Some(st) = state_of(e, me) else {
        return;
    };
    let Some(d) = st.drag.get() else {
        return;
    };
    if !e.is_alive(d.item) {
        return;
    }
    let vertical = e.untrack(|| is_vertical(e, me));
    let ask = e.untrack(|| ask_of(e, d.item, vertical));
    let to = ask.clamp(d.size + d.sign * (along(e, me, at) - d.from));
    let pref = if vertical {
        SplitViewAttached::PREFERRED_HEIGHT
    } else {
        SplitViewAttached::PREFERRED_WIDTH
    };
    let r = e
        .attached_object(d.item, &attacher())
        .and_then(|att| set_computed(e, att, pref.index, Value::Real(to)));
    check(e, "SplitView", r);
}

fn end_drag(e: &Engine, me: ObjectId) {
    let Some(st) = state_of(e, me) else {
        return;
    };
    if let Some(d) = st.drag.take() {
        mark(e, d.handle, SplitHandleAttached::PRESSED.index, false);
        check(
            e,
            "SplitView",
            set_computed(e, me, SplitView::RESIZING.index, Value::Bool(false)),
        );
    }
}

fn release(e: &Engine, me: ObjectId, ev: &PointerEvent, at: kurbo::Point) {
    moved(e, me, ev, at);
    end_drag(e, me);
}

fn cancel(e: &Engine, me: ObjectId) {
    end_drag(e, me);
}

/// The handle under the pointer is hovered.
fn hover_moved(e: &Engine, me: ObjectId, at: kurbo::Point) {
    let Some(st) = state_of(e, me) else {
        return;
    };
    let now = handle_at(e, &st, at).map(|(_, h)| h);
    let was = st.over.replace(now);
    if was != now {
        if let Some(h) = was {
            mark(e, h, SplitHandleAttached::HOVERED.index, false);
        }
        if let Some(h) = now {
            mark(e, h, SplitHandleAttached::HOVERED.index, true);
        }
    }
}

fn view_hover(e: &Engine, me: ObjectId, over: bool) {
    hover(e, me, over);
    if !over
        && let Some(st) = state_of(e, me)
        && let Some(h) = st.over.take()
    {
        mark(e, h, SplitHandleAttached::HOVERED.index, false);
    }
}

// ------------------------------------------------- the window splitter

/// Where the items and handles are, as the layout has them, read without
/// tracking.
struct Measured {
    items: Vec<ObjectId>,
    handles: Vec<ObjectId>,
    asks: Vec<Ask>,
    placed: Vec<Option<(f64, f64)>>,
    vertical: bool,
}

fn measure(e: &Engine, me: ObjectId, st: &SplitState) -> Measured {
    e.untrack(|| {
        let vertical = is_vertical(e, me);
        let items = container::items(e, me);
        let handles = st.handles.borrow().clone();
        let asks = asks_of(e, &items, vertical);
        let handle = handles
            .first()
            .map_or(0.0, |h| handle_length(e, *h, vertical));
        let room = num(
            e,
            me,
            if vertical {
                Control::AVAILABLE_HEIGHT
            } else {
                Control::AVAILABLE_WIDTH
            }
            .index,
        );
        let placed = lay_out(&asks, room, handle);
        Measured {
            items,
            handles,
            asks,
            placed,
            vertical,
        }
    })
}

fn preferred(vertical: bool) -> ljos_engine::PropIndex {
    if vertical {
        SplitViewAttached::PREFERRED_HEIGHT.index
    } else {
        SplitViewAttached::PREFERRED_WIDTH.index
    }
}

/// Where a key or an assistive technology puts a window splitter.
#[derive(Clone, Copy, Debug)]
enum Move {
    /// This far along the view from where it reads from.
    By(f64),
    /// As near its start as it goes.
    Least,
    /// As near its end.
    Most,
}

/// Moves the handle after item `i`, as the user asked. False when it
/// cannot be moved.
fn move_handle(e: &Engine, me: ObjectId, i: usize, how: Move) -> bool {
    let Some(st) = state_of(e, me) else {
        return false;
    };
    // A fold running is put at its end first: the move starts from there.
    stop_fold(e, &st);
    let m = measure(e, me, &st);
    let Some(r) = reach(&m.asks, &m.placed, i) else {
        return false;
    };
    let (lo, hi) = r.span();
    let to = match how {
        Move::By(d) => r.at + d,
        Move::Least => lo,
        Move::Most => hi,
    };
    if let Some(h) = m.handles.get(i) {
        unfold(e, &st, *h);
    }
    set_size(e, m.items[r.item], m.vertical, r.size_for(to));
    true
}

fn set_size(e: &Engine, item: ObjectId, vertical: bool, size: f64) {
    let r = e
        .attached_object(item, &attacher())
        .and_then(|att| set_computed(e, att, preferred(vertical), Value::Real(size)));
    check(e, "SplitView", r);
}

/// Enter: folds the item the handle after item `i` resizes up to its
/// least, or opens it again to how long it was.
fn fold(e: &Engine, me: ObjectId, i: usize) -> bool {
    let Some(st) = state_of(e, me) else {
        return false;
    };
    // A fold running is put at its end first, the other's or this one's:
    // Enter again opens what it folded, from where it folded it to.
    stop_fold(e, &st);
    let m = measure(e, me, &st);
    let (Some(r), Some(handle)) = (reach(&m.asks, &m.placed, i), m.handles.get(i).copied()) else {
        return false;
    };
    let was = st
        .folded
        .borrow()
        .iter()
        .find(|(h, _)| *h == handle)
        .map(|(_, size)| *size);
    let to = match was {
        Some(size) => {
            unfold(e, &st, handle);
            size.clamp(r.lo, r.hi)
        }
        None => {
            // An item already at its least opens to what it asks for.
            let back = if r.size > r.lo {
                r.size
            } else {
                m.asks[r.item].clamp(m.asks[r.item].implicit)
            };
            if back <= r.lo {
                return false;
            }
            st.folded.borrow_mut().push((handle, back));
            mark(e, handle, SplitHandleAttached::COLLAPSED.index, true);
            r.lo
        }
    };
    let end = FoldTo {
        handle,
        item: m.items[r.item],
        vertical: m.vertical,
        to,
    };
    animate(e, me, &st, end, r.size);
    true
}

/// The item the handle resizes is no longer folded up.
fn unfold(e: &Engine, st: &SplitState, handle: ObjectId) {
    let had = {
        let mut folded = st.folded.borrow_mut();
        let before = folded.len();
        folded.retain(|(h, _)| *h != handle);
        folded.len() != before
    };
    if had {
        mark(e, handle, SplitHandleAttached::COLLAPSED.index, false);
    }
}

/// Stops a fold that is running and puts its item where the fold ends,
/// as though it had run out.
fn stop_fold(e: &Engine, st: &SplitState) {
    let end = st.fold_to.take();
    let Some(a) = st.anim.get().filter(|a| e.is_alive(*a)) else {
        return;
    };
    if !e.untrack(|| flag(e, a, Animation::RUNNING.index)) {
        return;
    }
    check(e, "SplitView", e.set(a, Animation::RUNNING, false));
    if let Some(end) = end.filter(|end| e.is_alive(end.item)) {
        set_size(e, end.item, end.vertical, end.to);
    }
}

/// Takes the preferred size of the fold's item from `from` to its end
/// over the view's `collapseDuration`. Reduced motion puts a size at its
/// end at once.
fn animate(e: &Engine, me: ObjectId, st: &SplitState, end: FoldTo, from: f64) {
    let FoldTo {
        item, vertical, to, ..
    } = end;
    stop_fold(e, st);
    let ms = e.untrack(|| num(e, me, SplitView::COLLAPSE_DURATION.index));
    let att = match e.attached_object(item, &attacher()) {
        Ok(att) => att,
        Err(err) => return check(e, "SplitView", Err(err)),
    };
    if ms < 1.0 || from == to {
        return set_size(e, item, vertical, to);
    }
    let anim = match st.anim.get().filter(|a| e.is_alive(*a)) {
        Some(a) => a,
        None => {
            let made = e
                .create_native_incomplete(NumberAnimation::default(), Some(me))
                .and_then(|a| {
                    e.complete(a)?;
                    Ok(a)
                });
            match made {
                Ok(a) => {
                    st.anim.set(Some(a));
                    a
                }
                Err(err) => return check(e, "SplitView", Err(err)),
            }
        }
    };
    let name = if vertical {
        "preferredHeight"
    } else {
        "preferredWidth"
    };
    let r = e
        .set(anim, PropertyAnimation::TARGET, Some(att))
        .and_then(|()| e.set(anim, PropertyAnimation::PROPERTY, Atom::from(name)))
        .and_then(|()| e.set(anim, PropertyAnimation::FROM, Value::Real(from)))
        .and_then(|()| e.set(anim, PropertyAnimation::TO, Value::Real(to)))
        .and_then(|()| e.set(anim, PropertyAnimation::DURATION, ms.round() as i32))
        .and_then(|()| e.set(anim, Animation::RUNNING, true));
    if r.is_ok() {
        st.fold_to.set(Some(end));
    }
    check(e, "SplitView", r);
}

/// The handle with the keyboard, and its index.
fn focused_handle(e: &Engine, st: &SplitState) -> Option<usize> {
    e.untrack(|| {
        st.handles
            .borrow()
            .iter()
            .position(|h| flag(e, *h, Item::ACTIVE_FOCUS.index))
    })
}

fn key_press(e: &Engine, me: ObjectId, ev: &KeyEvent) -> bool {
    if !(e.untrack(|| is_splitter(e, me)) && takes_input(e, me)) {
        return false;
    }
    let Some(st) = state_of(e, me) else {
        return false;
    };
    let Some(i) = focused_handle(e, &st) else {
        return false;
    };
    let (vertical, from_right) = e.untrack(|| (is_vertical(e, me), reads_from_right(e, me)));
    // Towards the end of the row on the screen is towards where it reads
    // to, unless it reads from the right.
    let ahead = if from_right { -KEY_STEP } else { KEY_STEP };
    let how = match ev.key {
        key::RIGHT if !vertical => Move::By(ahead),
        key::LEFT if !vertical => Move::By(-ahead),
        key::DOWN if vertical => Move::By(KEY_STEP),
        key::UP if vertical => Move::By(-KEY_STEP),
        key::HOME => Move::Least,
        key::END => Move::Most,
        key::RETURN | key::ENTER => {
            fold(e, me, i);
            return true;
        }
        _ => return false,
    };
    move_handle(e, me, i, how);
    true
}

/// Makes every handle a window splitter, if the view says so.
fn expose_handles(e: &Engine, me: ObjectId) {
    if !e.untrack(|| is_splitter(e, me)) {
        return;
    }
    let Some(st) = state_of(e, me) else {
        return;
    };
    let handles = st.handles.borrow().clone();
    for h in handles {
        check(e, "SplitHandle", expose(e, me, h));
    }
}

/// Makes `handle` a window splitter: one Tab stops at, that an assistive
/// technology reads as a splitter and steps. What it tells of where it is
/// is the style's to give, in the handle's own `value`, `minimumValue`,
/// `maximumValue` and `stepSize`, as a slider's handle does; the
/// `SplitHandle.` of the same names has them. The author's own focus,
/// role and handlers on the handle win.
fn expose(e: &Engine, me: ObjectId, handle: ObjectId) -> Result<(), EngineError> {
    if is_unset(e, handle, Item::ACTIVE_FOCUS_ON_TAB.index) {
        e.write_derived(handle, Item::ACTIVE_FOCUS_ON_TAB.index, Value::Bool(true))?;
    }
    let att = e.attached_object(handle, &MetaRef::Static(Accessible::static_meta()))?;
    let role = AccessibleAttached::ROLE.index;
    if is_unset(e, att, role) {
        e.write_derived(att, role, Value::Int(Role::Splitter.qt_value()))?;
    }
    let focusable = AccessibleAttached::FOCUSABLE.index;
    if !author_set(e, att, focusable) {
        e.write_derived(att, focusable, Value::Bool(true))?;
    }
    for (signal, ahead) in [("increaseAction", KEY_STEP), ("decreaseAction", -KEY_STEP)] {
        // A handler the author declared on the handle is connected before
        // it is exposed, so it does it instead; one connected later (with
        // `connect()` or `Connections`) runs as well as this.
        let taken = e
            .signal_index(att, signal)
            .is_ok_and(|s| e.signal_connected(att, s));
        if taken {
            continue;
        }
        e.connect_by_name(att, signal, move |e, _| {
            if !(e.untrack(|| is_splitter(e, me)) && takes_input(e, me)) {
                return;
            }
            let Some(st) = state_of(e, me) else {
                return;
            };
            let at = e.untrack(|| st.handles.borrow().iter().position(|h| *h == handle));
            if let Some(i) = at {
                move_handle(e, me, i, Move::By(ahead));
            }
        })?;
    }
    Ok(())
}

pub(crate) fn register(engine: &Engine) {
    let meta = MetaRef::Static(SplitView::static_meta());
    register_key_item(
        engine,
        meta.clone(),
        KeyItem {
            shortcut_override: no_key,
            press: key_press,
            release: no_key,
        },
    );
    register_pointer_item(
        engine,
        meta.clone(),
        PointerItem {
            press,
            moved,
            release,
            cancel,
            hover: view_hover,
        },
    );
    register_hover_move(engine, meta, hover_moved);
}

// ------------------------------------------------------------ the state

/// A preferred size that was set, as `saveState()` keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Kept {
    index: usize,
    width: f64,
    height: f64,
}

/// What a saved state starts with, so that a string that is not one is
/// told apart.
const STATE_TAG: &str = "SplitView/1";

fn encode(kept: &[Kept]) -> String {
    let mut s = String::from(STATE_TAG);
    for k in kept {
        s.push_str(&format!(" {}:{}:{}", k.index, k.width, k.height));
    }
    s
}

fn decode(s: &str) -> Option<Vec<Kept>> {
    let mut words = s.split_whitespace();
    if words.next()? != STATE_TAG {
        return None;
    }
    words
        .map(|w| {
            let mut parts = w.split(':');
            let k = Kept {
                index: parts.next()?.parse().ok()?,
                width: parts.next()?.parse().ok()?,
                height: parts.next()?.parse().ok()?,
            };
            parts.next().is_none().then_some(k)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Ask, Kept, decode, encode, filler, handles_shown, lay_out, reach, resized};

    fn ask(implicit: f64) -> Ask {
        Ask {
            implicit,
            ..Ask::default()
        }
    }

    #[test]
    fn the_item_that_fills_takes_what_the_others_leave() {
        let a = Ask {
            minimum: 50.0,
            ..ask(100.0)
        };
        let b = Ask {
            fill: true,
            ..ask(80.0)
        };
        let c = Ask {
            preferred: 70.0,
            maximum: 120.0,
            ..ask(0.0)
        };
        assert_eq!(
            lay_out(&[a, b, c], 400.0, 6.0),
            vec![
                Some((0.0, 100.0)),
                Some((106.0, 218.0)),
                Some((330.0, 70.0))
            ]
        );
    }

    #[test]
    fn without_one_that_fills_the_last_does_within_its_maximum() {
        let a = ask(30.0);
        let b = ask(20.0);
        assert_eq!(
            lay_out(&[a, b], 100.0, 6.0),
            vec![Some((0.0, 30.0)), Some((36.0, 64.0))]
        );
        let c = Ask {
            maximum: 120.0,
            ..ask(70.0)
        };
        assert_eq!(
            lay_out(&[ask(50.0), ask(80.0), c], 400.0, 6.0),
            vec![Some((0.0, 50.0)), Some((56.0, 80.0)), Some((142.0, 120.0))]
        );
    }

    #[test]
    fn a_preferred_size_is_kept_between_the_minimum_and_the_maximum() {
        let a = Ask {
            minimum: 50.0,
            preferred: 10.0,
            ..ask(100.0)
        };
        assert_eq!(a.wanted(), 50.0);
        let c = Ask {
            preferred: 300.0,
            maximum: 120.0,
            ..ask(0.0)
        };
        assert_eq!(c.wanted(), 120.0);
    }

    fn hidden(a: Ask) -> Ask {
        Ask { shown: false, ..a }
    }

    /// The view of `features/controls/split-view-hidden-items.feature`.
    fn three() -> [Ask; 3] {
        [
            Ask {
                minimum: 50.0,
                ..ask(100.0)
            },
            Ask {
                fill: true,
                ..ask(80.0)
            },
            Ask {
                preferred: 70.0,
                maximum: 120.0,
                ..ask(0.0)
            },
        ]
    }

    #[test]
    fn a_hidden_item_takes_no_room_nor_a_handle() {
        let [a, b, c] = three();
        assert_eq!(
            lay_out(&[a, b, hidden(c)], 400.0, 6.0),
            vec![Some((0.0, 100.0)), Some((106.0, 294.0)), None]
        );
        assert_eq!(
            lay_out(&[hidden(a), b, c], 400.0, 6.0),
            vec![None, Some((0.0, 324.0)), Some((330.0, 70.0))]
        );
    }

    #[test]
    fn when_the_item_that_fills_is_hidden_the_last_shown_fills() {
        let [a, b, c] = three();
        let asks = [a, hidden(b), c];
        assert_eq!(filler(&asks), Some(2));
        assert_eq!(
            lay_out(&asks, 400.0, 6.0),
            vec![Some((0.0, 100.0)), None, Some((106.0, 120.0))]
        );
        let asks = [a, b, hidden(c)];
        assert_eq!(filler(&[a, hidden(b), hidden(c)]), Some(0));
        assert_eq!(filler(&asks), Some(1));
    }

    #[test]
    fn with_nothing_shown_nothing_is_placed() {
        let [a, b, c] = three();
        let asks = [hidden(a), hidden(b), hidden(c)];
        assert_eq!(filler(&asks), None);
        assert_eq!(lay_out(&asks, 400.0, 6.0), vec![None, None, None]);
        assert_eq!(handles_shown(&asks), vec![false, false]);
    }

    #[test]
    fn a_handle_is_shown_only_between_two_items_shown() {
        let [a, b, c] = three();
        assert_eq!(handles_shown(&[a, b, c]), vec![true, true]);
        assert_eq!(handles_shown(&[a, b, hidden(c)]), vec![true, false]);
        assert_eq!(handles_shown(&[a, hidden(b), c]), vec![true, false]);
        assert_eq!(handles_shown(&[hidden(a), b, c]), vec![false, true]);
        assert_eq!(
            handles_shown(&[a, hidden(b), hidden(c)]),
            vec![false, false]
        );
        assert_eq!(handles_shown(&[a]), Vec::<bool>::new());
    }

    #[test]
    fn a_handle_resizes_the_next_item_shown_past_hidden_ones() {
        let [a, b, c] = three();
        // Before the item that fills: the item before the handle.
        assert_eq!(resized(&[a, b, c], 0), Some((0, 1.0)));
        // After it: the item after the handle, past one that is hidden.
        let fills = Ask { fill: true, ..a };
        assert_eq!(resized(&[fills, hidden(b), c], 0), Some((2, -1.0)));
        assert_eq!(resized(&[fills, b, hidden(c)], 1), None);
    }

    #[test]
    fn a_handle_goes_as_far_as_its_item_and_the_one_that_fills_let_it() {
        // 100 (50..200) | 6 | fills (at least 150) in 400.
        let asks = [
            Ask {
                minimum: 50.0,
                maximum: 200.0,
                ..ask(100.0)
            },
            Ask {
                minimum: 150.0,
                fill: true,
                ..ask(0.0)
            },
        ];
        let placed = lay_out(&asks, 400.0, 6.0);
        let r = reach(&asks, &placed, 0).unwrap();
        assert_eq!((r.item, r.sign, r.at, r.size), (0, 1.0, 100.0, 100.0));
        // The filler has 294 and gives up to 144 of it.
        assert_eq!(r.span(), (50.0, 200.0));
        assert_eq!(r.size_for(130.0), 130.0);
        assert_eq!(r.size_for(500.0), 200.0);
    }

    #[test]
    fn a_handle_before_the_item_it_resizes_moves_the_other_way() {
        let asks = [
            Ask {
                fill: true,
                ..ask(0.0)
            },
            Ask {
                minimum: 40.0,
                ..ask(100.0)
            },
        ];
        let placed = lay_out(&asks, 300.0, 0.0);
        let r = reach(&asks, &placed, 0).unwrap();
        assert_eq!((r.item, r.sign, r.at), (1, -1.0, 200.0));
        // Shrinking the item to 40 moves the handle to 260; the filler
        // gives all it has.
        assert_eq!(r.span(), (0.0, 260.0));
        assert_eq!(r.size_for(150.0), 150.0);
    }

    #[test]
    fn a_saved_state_reads_back() {
        let kept = vec![Kept {
            index: 2,
            width: 70.0,
            height: -1.0,
        }];
        assert_eq!(decode(&encode(&kept)), Some(kept));
        assert_eq!(decode(&encode(&[])), Some(vec![]));
        assert_eq!(decode("junk"), None);
        assert_eq!(decode("SplitView/1 2:x:1"), None);
    }
}
