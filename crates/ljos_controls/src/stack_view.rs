//! `StackView` (QtQuick.Templates): a stack of pages, of which the top one
//! is shown.
//!
//! A page is pushed as an item, as a `Component` or as the URL of a file;
//! several pushed at once are made only when they are needed (the top one
//! at once, the others when they come to the top or are asked for with
//! `StackView.ForceLoad`). A page the view made is destroyed when it leaves
//! the stack; an item pushed as it is goes back to its parent, hidden.
//!
//! A page under the top one is hidden and frozen (ARCHITECTURE.md §8.3):
//! its effects, timers and animations wait until it is shown again. Only
//! the pages a transition moves are awake under the top one.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-stackview.html. The
//! order of the attached signals, which pages are made when, and where a
//! page that leaves goes were read off a running Qt 6.11.2;
//! `features/controls/stack-view.feature` pins them.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use ljos_engine::{
    Component, Cx, Engine, EngineError, Initial, LjosObject, LjosType, MetaRef, Migrate, NodeId,
    ObjectId, OverrideContent, OverrideId, PropIndex, QtObject, RestoreMode, Value, WriteKind,
    ljos_impl,
};
use ljos_quick::{Item, Passage, Transition, follows_implicit_size, is_item, set_parent_item};

use crate::control::Control;
use crate::popup::is_inside;
use crate::util::{check, is_a, num, object, set_computed, warn};
use crate::window::Window;

fn stack_view_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "Status",
            vec![
                ("Inactive", 0),
                ("Deactivating", 1),
                ("Activating", 2),
                ("Active", 3),
            ],
        ),
        ("LoadBehavior", vec![("DontLoad", 0), ("ForceLoad", 1)]),
        (
            "Operation",
            vec![
                ("Transition", -1),
                ("Immediate", 0),
                ("PushTransition", 1),
                ("ReplaceTransition", 2),
                ("PopTransition", 3),
            ],
        ),
    ]
}

mod status {
    pub const INACTIVE: i32 = 0;
    pub const DEACTIVATING: i32 = 1;
    pub const ACTIVATING: i32 = 2;
    pub const ACTIVE: i32 = 3;
}

mod op {
    pub const IMMEDIATE: i32 = 0;
    pub const PUSH: i32 = 1;
    pub const REPLACE: i32 = 2;
    pub const POP: i32 = 3;
}

const FORCE_LOAD: i32 = 1;

/// Where a page comes from.
#[derive(Debug, Clone)]
enum Source {
    /// An item pushed as it is.
    Given(ObjectId),
    Component(ObjectId),
    Url(String),
}

/// A page of the stack, made or still to be made.
#[derive(Debug)]
struct Entry {
    /// Which page it is while it is being made, wherever the stack has
    /// it by then; 0 until its making begins.
    id: u64,
    source: Source,
    props: Vec<(String, Value)>,
    /// How `props` are set: as `incubateObject` sets them, at the place of
    /// the push that gave them.
    how: Initial,
    item: Option<ObjectId>,
    /// Made by the view, so destroyed when it leaves.
    owned: bool,
    /// The parent a given item had before it was pushed.
    home: Option<ObjectId>,
    width: Option<OverrideId>,
    height: Option<OverrideId>,
    /// What shows, hides and freezes the page as `StackView.visible` says.
    follow: Option<NodeId>,
}

impl Entry {
    fn new(source: Source, props: Vec<(String, Value)>, how: Initial) -> Self {
        Self {
            id: 0,
            source,
            props,
            how,
            item: None,
            owned: false,
            home: None,
            width: None,
            height: None,
            follow: None,
        }
    }
}

/// What a page is told when its transition ends, or what waits for the
/// view to be still.
type Finish = Box<dyn FnOnce(&Engine)>;

/// A page an operation moves, until it is told its end.
struct PageRun {
    /// The operation, counted.
    op: u64,
    page: ObjectId,
    /// What moves it. `None`: it is told its end with the last run of its
    /// operation.
    transition: Option<ObjectId>,
    end: Finish,
}

#[derive(Default)]
pub(crate) struct StackState {
    entries: RefCell<Vec<Entry>>,
    /// The pages under way, in the order Qt tells pages whose runs end
    /// together.
    runs: RefCell<Vec<PageRun>>,
    /// What waits until nothing moves: pages that left the stack are
    /// removed after `busy` goes false (qml6).
    after: RefCell<Vec<Finish>>,
    ops: Cell<u64>,
    /// The last [`Entry::id`] given.
    ids: Cell<u64>,
    /// The operation that is changing the stack ([`Doing`]).
    doing: Cell<Option<&'static str>>,
    /// How many pages `initialItem` made, and how many of them are still
    /// at the bottom of the stack: what a reload makes again by itself.
    first: Cell<usize>,
    kept: Cell<usize>,
    done: Cell<bool>,
    /// What a reload carried, until the view completes.
    restore: RefCell<Option<CarriedPages>>,
}

impl fmt::Debug for StackState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StackState")
            .field("entries", &self.entries)
            .field("runs", &self.runs.borrow().len())
            .finish_non_exhaustive()
    }
}

/// `StackView`.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "StackView",
    extends = Control,
    enums = stack_view_enums,
    attached = StackViewAttached
)]
pub struct StackView {
    #[ljos(base)]
    pub control: Control,
    #[ljos(notify, readonly)]
    pub busy: bool,
    #[ljos(notify, readonly, holds = "Item")]
    pub current_item: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub depth: i32,
    #[ljos(notify, readonly)]
    pub empty: bool,
    /// The first page: an item, a `Component` or a URL.
    #[ljos(notify)]
    pub initial_item: Value,
    #[ljos(notify, object = "Transition")]
    pub push_enter: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub push_exit: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub pop_enter: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub pop_exit: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub replace_enter: Option<ObjectId>,
    #[ljos(notify, object = "Transition")]
    pub replace_exit: Option<ObjectId>,
    #[ljos(skip)]
    pub(crate) state: Rc<StackState>,
}

/// What `StackView.status` and its neighbours read on a page.
#[derive(Debug, LjosObject)]
#[ljos(name = "StackViewAttached", enums = stack_view_enums)]
pub struct StackViewAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub index: i32,
    #[ljos(notify, readonly, object = "StackView")]
    pub view: Option<ObjectId>,
    #[ljos(notify, readonly, enumeration = "Status")]
    pub status: i32,
    /// Whether the page is shown. The view hides a page it covers; a page
    /// that wants to be seen under the one coming in can say so; taking it
    /// back leaves it to the view again.
    #[ljos(notify, reset = SHOWN_BY_VIEW)]
    pub visible: bool,
}

const SHOWN_BY_VIEW: ljos_engine::Reset = ljos_engine::Reset::Absent {
    absent: |_| false,
    value: shown_by_view,
};

/// Whether the view shows the page: it shows the current one only.
fn shown_by_view(e: &Engine, att: ObjectId, _: PropIndex) -> Value {
    let page = e.owner(att);
    let shown = match object(e, att, StackViewAttached::VIEW.index) {
        Some(view) => object(e, view, StackView::CURRENT_ITEM.index) == page,
        None => true,
    };
    Value::Bool(shown)
}

impl Default for StackViewAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            index: -1,
            view: None,
            status: status::INACTIVE,
            visible: true,
        }
    }
}

#[ljos_impl]
impl StackViewAttached {
    #[ljos(signal)]
    fn activated();
    #[ljos(signal)]
    fn activating();
    #[ljos(signal)]
    fn deactivated();
    #[ljos(signal)]
    fn deactivating();
    #[ljos(signal)]
    fn removed();
}

impl StackState {
    /// Where the page `id` is now, and the item it has.
    fn place_of(&self, e: &Engine, id: u64) -> Option<(usize, Option<ObjectId>)> {
        let entries = self.entries.borrow();
        let at = entries.iter().position(|en| en.id == id)?;
        Some((at, entries[at].item.filter(|i| e.is_alive(*i))))
    }

    /// Takes the pages from the `at`-th up off the stack.
    fn take_from(&self, at: usize) -> Vec<Entry> {
        let mut entries = self.entries.borrow_mut();
        let at = at.min(entries.len());
        entries.split_off(at)
    }
}

/// An operation under way, until it is dropped. The code of the pages it
/// makes and tells runs in the middle of it, with some of the stack in
/// the operation's hands: a change such code asks for is refused, as in
/// Qt ([`refused`]).
struct Doing {
    st: Rc<StackState>,
    before: Option<&'static str>,
}

impl Doing {
    fn begin(st: &Rc<StackState>, op: &'static str) -> Self {
        Self {
            st: st.clone(),
            before: st.doing.replace(Some(op)),
        }
    }
}

impl Drop for Doing {
    fn drop(&mut self) {
        self.st.doing.set(self.before);
    }
}

/// Whether the view is in the middle of an operation, and says so of the
/// `op` that is asked for. Qt looks at this before the arguments.
fn refused(e: &Engine, me: ObjectId, op: &str) -> bool {
    let Some(doing) = state_of(e, me).and_then(|st| st.doing.get()) else {
        return false;
    };
    complain(
        e,
        me,
        &format!("cannot {op} while already in the process of completing a {doing}"),
    );
    true
}

/// A request read from the arguments of a method: the pages, and the
/// operation if one was given.
#[derive(Debug, Default)]
struct Request {
    pages: Vec<Entry>,
    operation: Option<i32>,
    /// Why a page is not among them was said already.
    said: bool,
}

fn is_number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Real(_) | Value::Enum(_))
}

/// Reads pages and an operation from arguments as `push` takes them: an
/// item, a component or a URL, each followed by its properties, or an
/// array of those, then the operation. `op` is what asks, for the warning
/// about an object that is no page: with one among them there is no request
/// at all, so that none of the pages comes (qml6).
// Qt 6.11: `pushItems` and an array given to `replaceCurrentItem` put in the
// page before such an object once more, or crash. Here they are as `push`.
fn request(e: &Engine, me: ObjectId, op: &str, args: &[Value]) -> Request {
    let mut out = Request::default();
    let mut flat: Vec<Value> = Vec::new();
    for a in args {
        match a {
            Value::List(l) => flat.extend(l.iter().cloned()),
            other => flat.push(other.clone()),
        }
    }
    let mut left_out = false;
    for v in flat {
        let after_left_out = std::mem::take(&mut left_out);
        match &v {
            Value::Object(o) if e.is_alive(*o) && is_a::<Component>(e, *o) => {
                out.pages.push(Entry::new(
                    Source::Component(*o),
                    Vec::new(),
                    Initial::Native,
                ));
            }
            Value::Object(o) if e.is_alive(*o) && is_page(e, *o) => {
                // No page, so that the view has as many as it can show.
                if is_inside(e, me, *o) {
                    let refused = e.warn_if_inside(*o, Err(EngineError::InsideItself));
                    check(e, "StackView", refused);
                    left_out = true;
                    out.said = true;
                    continue;
                }
                out.pages
                    .push(Entry::new(Source::Given(*o), Vec::new(), Initial::Native));
            }
            Value::Object(o) if e.is_alive(*o) => {
                let ty = e
                    .meta_of(*o)
                    .map_or_else(String::new, |m| m.name.to_string());
                let ty = e.warning_type_name(*o, &ty);
                say(
                    e,
                    me,
                    op,
                    &format!("{ty} is not supported. Must be Item or Component."),
                );
                return Request {
                    said: true,
                    ..Request::default()
                };
            }
            Value::String(s) | Value::Url(s) => {
                let url = e.resolve_url(me, s);
                out.pages
                    .push(Entry::new(Source::Url(url), Vec::new(), Initial::Native));
            }
            // The properties of the page that is not there.
            Value::Js(_) | Value::Map(_) if after_left_out => {}
            Value::Js(_) | Value::Map(_) => {
                if let Some(last) = out.pages.last_mut().filter(|p| p.props.is_empty()) {
                    last.props = e.js_initial_values(&v);
                    // Taken now: the page may be made later, when no
                    // script runs.
                    last.how = Initial::incubated_here(e, &last.props);
                }
            }
            v if is_number(v) => out.operation = Some(v.to_number() as i32),
            _ => {}
        }
    }
    out
}

/// The [`request`] of a method that needs a page, which says so when it is
/// given none.
fn request_page(e: &Engine, me: ObjectId, op: &str, args: &[Value]) -> Request {
    let r = request(e, me, op, args);
    if args.iter().all(|a| matches!(a, Value::Undefined)) {
        say(e, me, op, "missing arguments");
    } else if r.pages.is_empty() && !r.said {
        say(e, me, op, "nothing to push");
    }
    r
}

/// Whether `obj` can be a page: an item, and no `Window`, which Qt has as
/// no item. The view would show one that is hidden, and take one that is
/// shown out of the application's hands.
fn is_page(e: &Engine, obj: ObjectId) -> bool {
    is_item(e, obj) && !is_a::<Window>(e, obj)
}

fn state_of(e: &Engine, me: ObjectId) -> Option<Rc<StackState>> {
    e.with::<StackView, _>(me, |s| s.state.clone()).ok()
}

fn attacher() -> MetaRef {
    MetaRef::Static(StackView::static_meta())
}

fn depth_of(e: &Engine, me: ObjectId) -> usize {
    state_of(e, me).map_or(0, |st| st.entries.borrow().len())
}

fn item_of(e: &Engine, me: ObjectId, index: usize) -> Option<ObjectId> {
    let st = state_of(e, me)?;
    let entries = st.entries.borrow();
    entries.get(index)?.item.filter(|i| e.is_alive(*i))
}

/// The page on top, if it is made.
fn item_of_top(e: &Engine, me: ObjectId) -> Option<ObjectId> {
    item_of(e, me, depth_of(e, me).checked_sub(1)?)
}

fn index_of(e: &Engine, me: ObjectId, item: ObjectId) -> Option<usize> {
    let st = state_of(e, me)?;
    let entries = st.entries.borrow();
    entries.iter().position(|en| en.item == Some(item))
}

fn reply(item: Option<ObjectId>) -> Value {
    item.map_or(Value::Null, Value::Object)
}

#[ljos_impl]
impl StackView {
    /// `push(item, properties, operation)`, `push([items], operation)` and
    /// the other forms: the pages go on top, and the last is shown.
    #[ljos(invokable)]
    fn push(cx: &Cx, a: Value, b: Value, c: Value, d: Value) -> Result<Value, EngineError> {
        if refused(cx.engine, cx.this, "push") {
            return Ok(Value::Undefined);
        }
        let r = request_page(cx.engine, cx.this, "push", &[a, b, c, d]);
        push(cx.engine, cx.this, "push", r)
    }

    #[ljos(invokable, name = "pushItem")]
    fn push_item(
        cx: &Cx,
        item: Value,
        props: Value,
        operation: Value,
    ) -> Result<Value, EngineError> {
        if refused(cx.engine, cx.this, "pushItem") {
            return Ok(Value::Null);
        }
        let r = request_page(cx.engine, cx.this, "pushItem", &[item, props, operation]);
        push(cx.engine, cx.this, "pushItem", r)
    }

    #[ljos(invokable, name = "pushItems")]
    fn push_items(cx: &Cx, items: Value, operation: Value) -> Result<Value, EngineError> {
        // Qt calls it by the other's name here.
        if refused(cx.engine, cx.this, "pushItem") {
            return Ok(Value::Null);
        }
        let r = request(cx.engine, cx.this, "pushItems", &[items, operation]);
        push(cx.engine, cx.this, "pushItem", r)
    }

    /// `pop(item, operation)`: pops the top page, or every page above
    /// `item`, or every page but the first for `null`. Never the last.
    #[ljos(invokable)]
    fn pop(cx: &Cx, a: Value, b: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        if refused(e, me, "pop") {
            return Ok(Value::Null);
        }
        let depth = depth_of(e, me);
        let (keep, operation) = match &a {
            Value::Object(o) => {
                let at = index_of(e, me, *o);
                if at.is_none() && depth > 1 {
                    no_such_page(e, me, *o);
                }
                (at.map(|i| i + 1), number(&b))
            }
            Value::Null => (Some(1), number(&b)),
            v if is_number(v) => (Some(depth.saturating_sub(1)), number(v)),
            _ => (Some(depth.saturating_sub(1)), number(&b)),
        };
        let Some(keep) = keep.filter(|k| *k >= 1 && *k < depth) else {
            return Ok(Value::Null);
        };
        popped(e, me, pop_to(e, me, keep, operation))
    }

    #[ljos(invokable, name = "popToItem")]
    fn pop_to_item(
        cx: &Cx,
        item: Option<ObjectId>,
        operation: Value,
    ) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        if refused(e, me, "pop") {
            return Ok(Value::Null);
        }
        if depth_of(e, me) == 0 {
            say(e, me, "pop", "no items to pop");
            return Ok(Value::Null);
        }
        let Some(item) = item else {
            say(e, me, "pop", "item cannot be null");
            return Ok(Value::Null);
        };
        let Some(at) = index_of(e, me, item) else {
            no_such_page(e, me, item);
            return Ok(Value::Null);
        };
        popped(e, me, pop_to(e, me, at + 1, number(&operation)))
    }

    #[ljos(invokable, name = "popToIndex")]
    fn pop_to_index(cx: &Cx, index: Value, operation: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let Some(index) = number(&index) else {
            return Ok(Value::Null);
        };
        let depth = depth_of(e, me);
        let Some(i) = usize::try_from(index).ok().filter(|i| *i < depth) else {
            let what = format!("index {index} is out of bounds ({depth} item(s))");
            say(e, me, "popToIndex", &what);
            return Ok(Value::Null);
        };
        // Qt looks at the index before it refuses, and has nothing to say
        // of the page on top.
        if i + 1 == depth || refused(e, me, "pop") {
            return Ok(Value::Null);
        }
        popped(e, me, pop_to(e, me, i + 1, number(&operation)))
    }

    /// Pops the top page, the last one too.
    #[ljos(invokable, name = "popCurrentItem")]
    fn pop_current_item(cx: &Cx, operation: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let depth = depth_of(e, me);
        if depth == 0 {
            say(e, me, "pop", "no items to pop");
            return Ok(Value::Null);
        }
        // To Qt the last page goes by a `clear`.
        if depth == 1 && refused(e, me, "clear") {
            return Ok(reply(item_of(e, me, 0)));
        }
        if depth > 1 && refused(e, me, "pop") {
            return Ok(Value::Null);
        }
        popped(e, me, pop_to(e, me, depth - 1, number(&operation)))
    }

    /// `replace(target, item, properties, operation)`: the pages from
    /// `target` up (every page for `null`), or without a target the top
    /// one, are replaced.
    #[ljos(invokable)]
    fn replace(cx: &Cx, a: Value, b: Value, c: Value, d: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        if refused(e, me, "replace") {
            return Ok(Value::Null);
        }
        let depth = depth_of(e, me);
        let pages_follow = |v: &Value| {
            matches!(
                v,
                Value::Object(_) | Value::String(_) | Value::Url(_) | Value::List(_)
            )
        };
        let target = match &a {
            Value::Null if pages_follow(&b) => Some(0),
            Value::Object(o) if pages_follow(&b) => index_of(e, me, *o),
            _ => None,
        };
        let (keep, r) = match target {
            Some(keep) => (keep, request_page(e, me, "replace", &[b, c, d])),
            None => (
                depth.saturating_sub(1),
                request_page(e, me, "replace", &[a, b, c, d]),
            ),
        };
        replace(e, me, keep, r)
    }

    #[ljos(invokable, name = "replaceCurrentItem")]
    fn replace_current_item(cx: &Cx, a: Value, b: Value, c: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        if refused(e, me, "replace") {
            return Ok(Value::Null);
        }
        let keep = depth_of(e, me).saturating_sub(1);
        let r = request_page(e, me, "replaceCurrentItem", &[a, b, c]);
        replace(e, me, keep, r)
    }

    /// Every page leaves; they are only told that they were removed.
    #[ljos(invokable)]
    fn clear(cx: &Cx, _operation: Value) -> Result<(), EngineError> {
        if refused(cx.engine, cx.this, "clear") {
            return Ok(());
        }
        clear(cx.engine, cx.this)
    }

    /// `get(index, behavior)`: the page at `index`, made first with
    /// `StackView.ForceLoad` if it was not.
    #[ljos(invokable)]
    fn get(cx: &Cx, index: Value, behavior: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let Some(i) = number(&index).and_then(|i| usize::try_from(i).ok()) else {
            return Ok(Value::Null);
        };
        if i >= depth_of(e, me) {
            return Ok(Value::Null);
        }
        if number(&behavior) == Some(FORCE_LOAD) {
            return load(e, me, i).map(reply);
        }
        Ok(reply(item_of(e, me, i)))
    }

    /// `find(callback, behavior)`: the first page from the top for which
    /// `callback(item, index)` is true.
    #[ljos(invokable)]
    fn find(cx: &Cx, callback: Value, behavior: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let force = number(&behavior) == Some(FORCE_LOAD);
        for i in (0..depth_of(e, me)).rev() {
            let item = if force {
                load(e, me, i)?
            } else {
                item_of(e, me, i)
            };
            let Some(item) = item else { continue };
            let said = e.call_js(&callback, &[Value::Object(item), Value::Int(i as i32)]);
            if said.is_some_and(|v| v.to_boolean()) {
                return Ok(Value::Object(item));
            }
        }
        Ok(Value::Null)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        e.effect_in(me, move |e| {
            let w = num(e, me, Control::AVAILABLE_WIDTH.index);
            let h = num(e, me, Control::AVAILABLE_HEIGHT.index);
            check(e, "StackView", e.untrack(|| fit(e, me, w, h)));
        })?;
        let initial = e.untrack(|| e.read(me, StackView::INITIAL_ITEM.index));
        let r = request(e, me, "initialItem", &[initial]);
        let Some(st) = state_of(e, me) else {
            return Ok(());
        };
        st.first.set(r.pages.len());
        st.kept.set(r.pages.len());
        st.entries.borrow_mut().extend(r.pages);
        restored(&st);
        st.done.set(true);
        let Some(top) = depth_of(e, me).checked_sub(1) else {
            return update(e, me);
        };
        let item = load(e, me, top)?;
        update(e, me)?;
        // The first page is only told that it is active (qml6). Its own
        // code may have put another over it by now, which was told.
        if let Some(item) = item.filter(|i| item_of_top(e, me) == Some(*i)) {
            tell(e, item, status::ACTIVE, "activated");
        }
        Ok(())
    }
}

/// The pages a running application pushed, carried across a dev reload:
/// the view made from the new file shows them again, from their sources
/// (a page's own state starts afresh).
#[derive(Debug)]
pub struct CarriedPages {
    kept: usize,
    pages: Vec<Entry>,
}

impl Migrate for StackView {
    const VERSION: u32 = 1;
    type State = CarriedPages;

    fn snapshot(engine: &Engine, obj: ObjectId) -> Option<CarriedPages> {
        // Not for an error boundary's restart in a shipped app: the pages
        // pushed may be what failed.
        if !engine.reload_tracking() {
            return None;
        }
        let st = state_of(engine, obj)?;
        let entries = st.entries.borrow();
        let kept = st.kept.get().min(entries.len());
        if kept == entries.len() && kept == st.first.get() {
            return None;
        }
        let pages = entries[kept..]
            .iter()
            .map(|en| Entry::new(en.source.clone(), en.props.clone(), en.how.clone()))
            .collect();
        Some(CarriedPages { kept, pages })
    }

    fn migrate(
        engine: &Engine,
        obj: ObjectId,
        _from: u32,
        state: CarriedPages,
    ) -> Result<(), String> {
        let st = state_of(engine, obj).ok_or("not a StackView")?;
        // Translated now: the old tree's objects have counterparts only
        // until the reload is finished.
        let object = |o: ObjectId| match engine.reload_translate(Value::Object(o)) {
            Some(Value::Object(o)) => Some(o),
            _ => None,
        };
        let pages = state
            .pages
            .into_iter()
            .filter_map(|en| {
                let source = match en.source {
                    Source::Given(o) => Source::Given(object(o)?),
                    Source::Component(o) => Source::Component(object(o)?),
                    url @ Source::Url(_) => url,
                };
                let props = en
                    .props
                    .into_iter()
                    .filter_map(|(name, v)| Some((name, engine.reload_translate(v)?)))
                    .collect();
                Some(Entry::new(source, props, en.how))
            })
            .collect();
        let carried = CarriedPages {
            kept: state.kept,
            pages,
        };
        if !st.done.get() {
            *st.restore.borrow_mut() = Some(carried);
            return Ok(());
        }
        // Made and completed already (an error boundary's restart).
        let CarriedPages { kept, pages } = carried;
        let immediate = Some(op::IMMEDIATE);
        let r = pop_to(engine, obj, kept.max(1), immediate).and_then(|_| {
            if kept == 0 {
                clear(engine, obj)?;
            }
            push(
                engine,
                obj,
                "push",
                Request {
                    pages,
                    operation: immediate,
                    ..Request::default()
                },
            )
            .map(|_| ())
        });
        r.map_err(|err| err.to_string())
    }
}

/// Puts the carried pages over the ones `initialItem` made, before the top
/// one is loaded.
fn restored(st: &StackState) {
    let Some(CarriedPages { kept, pages }) = st.restore.borrow_mut().take() else {
        return;
    };
    let mut entries = st.entries.borrow_mut();
    let kept = kept.min(entries.len());
    entries.truncate(kept);
    st.kept.set(kept);
    entries.extend(pages);
}

fn number(v: &Value) -> Option<i32> {
    is_number(v).then(|| v.to_number() as i32)
}

/// Makes the page at `index` if it was not made, and gives it its place.
/// The page's own code runs meanwhile, and what `StackView.get` makes is
/// made in no operation: that code may take the page off the stack, which
/// leaves `None`, or have it made by another `get`, which is then the page.
fn load(e: &Engine, me: ObjectId, index: usize) -> Result<Option<ObjectId>, EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(None);
    };
    let (id, source, props, how) = {
        let mut entries = st.entries.borrow_mut();
        let Some(entry) = entries.get_mut(index) else {
            return Ok(None);
        };
        if let Some(item) = entry.item.filter(|i| e.is_alive(*i)) {
            return Ok(Some(item));
        }
        if entry.id == 0 {
            st.ids.set(st.ids.get() + 1);
            entry.id = st.ids.get();
        }
        let (source, props) = (entry.source.clone(), entry.props.clone());
        (entry.id, source, props, entry.how.clone())
    };
    let made = match source {
        Source::Given(item) => {
            if !e.is_alive(item) {
                return Ok(None);
            }
            let home = e.untrack(|| e.visual_parent(item));
            check(e, "StackView", e.set_properties_as(item, &props, &how));
            Ok((item, false, home))
        }
        Source::Component(c) => made_from(e, me, c, props, how).map(|page| (page, true, None)),
        Source::Url(url) => from_url(e, me, &url, props, how).map(|page| (page, true, None)),
    };
    let there = st.place_of(e, id);
    let index = match there {
        Some((index, None)) => index,
        _ => {
            if let Ok((item, true, _)) = made {
                e.destroy(item);
            }
            return match there.and_then(|(_, item)| item) {
                Some(item) => Ok(Some(item)),
                None => made.map(|_| None),
            };
        }
    };
    let (item, owned, home) = made?;
    if !is_page(e, item) {
        if owned {
            e.destroy(item);
        }
        return Ok(None);
    }
    // The page's from here on: what goes wrong below leaves the stack
    // something to let go of.
    if let Some(entry) = st.entries.borrow_mut().get_mut(index) {
        entry.item = Some(item);
        entry.owned = owned;
        entry.home = home;
    }
    match set_parent_item(e, item, Some(me)) {
        Err(err @ EngineError::InsideItself) => {
            // A page still to be loaded, which the view was put inside
            // since. It stays where it is, with the view in it: letting go
            // of it would hide both.
            with_entry(&st, id, |entry| {
                entry.item = None;
                entry.owned = false;
                entry.home = None;
            });
            return e.warn_if_inside(item, Err(err)).map(|()| None);
        }
        placed => placed?,
    }
    let width = hold(e, item, Item::WIDTH.index)?;
    let height = hold(e, item, Item::HEIGHT.index)?;
    let index = with_entry(&st, id, |entry| {
        entry.width = width;
        entry.height = height;
    })
    .unwrap_or(index);
    let att = e.attached_object(item, &attacher())?;
    set_computed(e, att, StackViewAttached::VIEW.index, Value::Object(me))?;
    set_computed(
        e,
        att,
        StackViewAttached::INDEX.index,
        Value::Int(index as i32),
    )?;
    // Shown before anything follows it: until the view makes it current,
    // the page would read hidden, and every item in it would be covered
    // and uncovered again on its way in. A page made under another, for a
    // look or as its own code put one over it, is hidden like the others
    // there, unless it is the one on top as well.
    // Qt 6.11: such a page shows, over or under the one on top.
    let on_top = index + 1 == depth_of(e, me) || item_of_top(e, me) == Some(item);
    show(e, item, on_top);
    // In the view's scope, not the page's: the page's own effects wait
    // while it is frozen, and this one is what thaws it.
    let follow = e.effect_in(me, move |e| {
        let shown = e.read(att, StackViewAttached::VISIBLE.index).to_boolean();
        e.untrack(|| follow_shown(e, me, item, shown));
    })?;
    if with_entry(&st, id, |entry| entry.follow = Some(follow)).is_none() {
        // It was let go as it was given its place.
        release(
            e,
            Entry {
                item: Some(item),
                owned,
                home,
                width,
                height,
                follow: Some(follow),
                ..Entry::new(Source::Given(item), Vec::new(), Initial::Native)
            },
        );
        return Ok(None);
    }
    let w = e.untrack(|| num(e, me, Control::AVAILABLE_WIDTH.index));
    let h = e.untrack(|| num(e, me, Control::AVAILABLE_HEIGHT.index));
    fit(e, me, w, h)?;
    Ok(Some(item))
}

/// Does `f` to the page `id`, and says where it is; `None` for one that
/// left the stack.
fn with_entry(st: &StackState, id: u64, f: impl FnOnce(&mut Entry)) -> Option<usize> {
    let mut entries = st.entries.borrow_mut();
    let at = entries.iter().position(|en| en.id == id)?;
    f(&mut entries[at]);
    Some(at)
}

/// A page made from a file is made in the view's context, so it sees the
/// names around the view, as in Qt.
fn from_url(
    e: &Engine,
    me: ObjectId,
    url: &str,
    props: Vec<(String, Value)>,
    how: Initial,
) -> Result<ObjectId, EngineError> {
    // Told that it is going, as a Loader's `source` then: the component
    // made here for the file would not know.
    if e.past_making(me) {
        return Err(EngineError::InvalidContext);
    }
    let Some(ctx) = e.context_of(me) else {
        let req = ljos_engine::Request::url(url)
            .parent(Some(me))
            .props(props, how);
        return e.make(req).map(|(page, _)| page);
    };
    let c = e.create_component(url, Some(me))?;
    let made = e
        .set_component_context(c, ctx)
        .and_then(|()| made_from(e, me, c, props, how));
    e.destroy(c);
    made
}

/// A page the component `c` makes: what a script gave it is set as
/// `incubateObject` sets it.
fn made_from(
    e: &Engine,
    me: ObjectId,
    c: ObjectId,
    props: Vec<(String, Value)>,
    how: Initial,
) -> Result<ObjectId, EngineError> {
    let req = ljos_engine::Request::component(c)
        .parent(Some(me))
        .props(props, how);
    e.make(req).map(|(page, _)| page)
}

/// A page that was given no size is as large as the view.
fn hold(e: &Engine, item: ObjectId, prop: PropIndex) -> Result<Option<OverrideId>, EngineError> {
    let horizontal = prop == Item::WIDTH.index;
    if !e.untrack(|| follows_implicit_size(e, item, horizontal)) {
        return Ok(None);
    }
    let now = e.untrack(|| e.read(item, prop));
    e.push_override(item, prop, OverrideContent::Value(now))
        .map(Some)
}

fn fit(e: &Engine, me: ObjectId, w: f64, h: f64) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    let sized: Vec<(ObjectId, Option<OverrideId>, Option<OverrideId>)> = st
        .entries
        .borrow()
        .iter()
        .filter_map(|en| Some((en.item?, en.width, en.height)))
        .collect();
    for (item, lw, lh) in sized {
        if !e.is_alive(item) {
            continue;
        }
        for (layer, prop, v) in [(lw, Item::WIDTH.index, w), (lh, Item::HEIGHT.index, h)] {
            if let Some(layer) = layer
                && e.untrack(|| e.read(item, prop)).to_number() != v
            {
                e.write_internal(item, prop, Value::Real(v), WriteKind::Override(layer))?;
            }
        }
    }
    Ok(())
}

/// Shows or hides a page, and freezes it while hidden (ARCHITECTURE.md
/// §8.3): it keeps its objects and values, but its effects, timers and
/// animations wait until it is shown again. A page that asks to be seen
/// under the one on top is not frozen.
///
/// Freezing a page freezes what it owns, and a page can own another page
/// of the stack: one declared inside it and pushed over it. A page stays
/// awake while it owns one that is shown.
fn follow_shown(e: &Engine, me: ObjectId, item: ObjectId, shown: bool) {
    if !e.is_alive(item) {
        return;
    }
    let pages: Vec<ObjectId> = state_of(e, me).map_or_else(Vec::new, |st| {
        st.entries
            .borrow()
            .iter()
            .filter_map(|en| en.item)
            .filter(|i| e.is_alive(*i))
            .collect()
    });
    let holders: Vec<ObjectId> = pages
        .iter()
        .copied()
        .filter(|p| *p != item && owns(e, *p, item))
        .collect();
    if shown {
        check(e, "StackView", e.set_frozen(item, false));
        for holder in &holders {
            check(e, "StackView", e.set_frozen(*holder, false));
        }
    }
    let r = set_computed(e, item, Item::VISIBLE.index, Value::Bool(shown));
    check(e, "StackView.visible", r);
    if !shown {
        // Takes hold once the page has seen itself hidden.
        for page in std::iter::once(item).chain(holders) {
            let awake = is_shown(e, page)
                || pages
                    .iter()
                    .any(|p| *p != page && is_shown(e, *p) && owns(e, page, *p));
            if !awake {
                check(e, "StackView", e.set_frozen(page, true));
            }
        }
    }
}

/// Whether `holder` owns `obj`, directly or through what it owns.
fn owns(e: &Engine, holder: ObjectId, obj: ObjectId) -> bool {
    let mut at = e.owner(obj);
    while let Some(o) = at {
        if o == holder {
            return true;
        }
        at = e.owner(o);
    }
    false
}

/// Whether the view shows `page` now.
fn is_shown(e: &Engine, page: ObjectId) -> bool {
    e.existing_attached_object(page, &attacher())
        .is_some_and(|att| e.read(att, StackViewAttached::VISIBLE.index).to_boolean())
}

fn show(e: &Engine, item: ObjectId, on: bool) {
    if let Some(att) = e.existing_attached_object(item, &attacher()) {
        check(
            e,
            "StackView.visible",
            crate::util::set_derived(e, att, StackViewAttached::VISIBLE.index, Value::Bool(on)),
        );
    }
}

/// Sets the page's status and says so with `signal`.
fn tell(e: &Engine, item: ObjectId, status: i32, signal: &str) {
    if !e.is_alive(item) {
        return;
    }
    let Some(att) = e.existing_attached_object(item, &attacher()) else {
        return;
    };
    check(
        e,
        "StackView.status",
        set_computed(e, att, StackViewAttached::STATUS.index, Value::Int(status)),
    );
    check(e, signal, e.emit_by_name(att, signal, &[]));
}

/// `depth`, `empty`, `currentItem` and each page's index follow the stack.
fn update(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    let (depth, top, made) = {
        let entries = st.entries.borrow();
        let made: Vec<(usize, ObjectId)> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, en)| Some((i, en.item?)))
            .collect();
        (entries.len(), entries.last().and_then(|en| en.item), made)
    };
    for (i, item) in made {
        if let Some(att) = e.existing_attached_object(item, &attacher()) {
            set_computed(e, att, StackViewAttached::INDEX.index, Value::Int(i as i32))?;
        }
    }
    e.batch(|| {
        set_computed(e, me, StackView::DEPTH.index, Value::Int(depth as i32))?;
        set_computed(e, me, StackView::EMPTY.index, Value::Bool(depth == 0))?;
        set_computed(e, me, StackView::CURRENT_ITEM.index, reply(top))
    })
}

/// The page has left the stack: it is told, hidden, and destroyed if the
/// view made it, or given back to its parent.
fn release(e: &Engine, entry: Entry) {
    if let Some(follow) = entry.follow {
        let _ = e.graph().dispose(follow);
    }
    let Some(item) = entry.item.filter(|i| e.is_alive(*i)) else {
        return;
    };
    show(e, item, false);
    // Nothing follows the page any more: it leaves hidden, and awake.
    let r = set_computed(e, item, Item::VISIBLE.index, Value::Bool(false));
    check(e, "StackView.visible", r);
    check(e, "StackView", e.set_frozen(item, false));
    for (prop, layer) in [
        (Item::WIDTH.index, entry.width),
        (Item::HEIGHT.index, entry.height),
    ] {
        if let Some(layer) = layer {
            let _ = e.remove_override(item, prop, layer, RestoreMode::BindingOrValue);
        }
    }
    if let Some(att) = e.existing_attached_object(item, &attacher()) {
        let r = set_computed(e, att, StackViewAttached::INDEX.index, Value::Int(-1))
            .and_then(|()| set_computed(e, att, StackViewAttached::VIEW.index, Value::Null));
        check(e, "StackView", r);
    }
    if entry.owned {
        e.destroy(item);
    } else {
        check(e, "StackView", set_parent_item(e, item, entry.home));
    }
}

fn removed(e: &Engine, entries: Vec<Entry>) {
    for entry in &entries {
        if let Some(item) = entry.item {
            tell(e, item, status::INACTIVE, "removed");
        }
    }
    for entry in entries {
        release(e, entry);
    }
}

/// Which pair of transitions an operation runs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Push,
    Pop,
    Replace,
}

fn transitions(
    e: &Engine,
    me: ObjectId,
    kind: Kind,
    operation: Option<i32>,
) -> Option<(Option<ObjectId>, Option<ObjectId>)> {
    let kind = match operation {
        Some(op::IMMEDIATE) => return None,
        Some(op::PUSH) => Kind::Push,
        Some(op::POP) => Kind::Pop,
        Some(op::REPLACE) => Kind::Replace,
        _ => kind,
    };
    let (enter, exit) = match kind {
        Kind::Push => (StackView::PUSH_ENTER, StackView::PUSH_EXIT),
        Kind::Pop => (StackView::POP_ENTER, StackView::POP_EXIT),
        Kind::Replace => (StackView::REPLACE_ENTER, StackView::REPLACE_EXIT),
    };
    let get = |p: PropIndex| {
        e.untrack(|| e.read(me, p))
            .as_object()
            .filter(|t| e.is_alive(*t) && is_a::<Transition>(e, *t))
    };
    let pair = (get(enter.index), get(exit.index));
    (pair.0.is_some() || pair.1.is_some()).then_some(pair)
}

/// An operation comes while pages of an earlier one move (qml6, with
/// transitions of `NumberAnimation`s). The pages it moves again (`taken`)
/// are not told how the earlier one ended, so a page pushed and at once
/// covered is never activated; they go from where they are. The other
/// pages run on to their own end. Only where a transition the new
/// operation runs (`needed`) is still moving another page does that page
/// end at once, hidden if it went under: a `Transition` here moves one
/// page at a time, where Qt's runs on both.
fn interrupt(e: &Engine, me: ObjectId, taken: &[Option<ObjectId>], needed: &[ObjectId]) {
    let Some(st) = state_of(e, me) else {
        return;
    };
    let out: Vec<PageRun> = {
        let mut runs = st.runs.borrow_mut();
        let (out, keep) = std::mem::take(&mut *runs).into_iter().partition(|r| {
            taken.contains(&Some(r.page)) || r.transition.is_some_and(|t| needed.contains(&t))
        });
        *runs = keep;
        out
    };
    if out.is_empty() {
        return;
    }
    let top = st.entries.borrow().last().and_then(|en| en.item);
    for r in out {
        if let Some(t) = r.transition.filter(|t| e.is_alive(*t)) {
            ljos_quick::stop_transition(e, t);
        }
        if taken.contains(&Some(r.page)) {
            continue;
        }
        (r.end)(e);
        if Some(r.page) != top && e.is_alive(r.page) {
            show(e, r.page, false);
        }
    }
    end_still(e, &st);
}

/// The pages of an operation that no transition moves are told their end
/// once its last run has ended.
fn end_still(e: &Engine, st: &StackState) {
    loop {
        let done: Vec<PageRun> = {
            let mut runs = st.runs.borrow_mut();
            let moving: Vec<u64> = runs
                .iter()
                .filter(|r| r.transition.is_some())
                .map(|r| r.op)
                .collect();
            let (done, keep) = std::mem::take(&mut *runs)
                .into_iter()
                .partition(|r| r.transition.is_none() && !moving.contains(&r.op));
            *runs = keep;
            done
        };
        if done.is_empty() {
            return;
        }
        for r in done {
            (r.end)(e);
        }
    }
}

/// Nothing moves any more: `busy` goes false, then what waited for it.
fn idle(e: &Engine, me: ObjectId) {
    let Some(st) = state_of(e, me) else {
        return;
    };
    if !st.runs.borrow().is_empty() {
        return;
    }
    check(
        e,
        "StackView",
        set_computed(e, me, StackView::BUSY.index, Value::Bool(false)),
    );
    loop {
        let after = std::mem::take(&mut *st.after.borrow_mut());
        if after.is_empty() {
            break;
        }
        for f in after {
            f(e);
        }
    }
}

/// One page of an operation: the transition it runs, if any, and what it
/// is told at the end.
struct Step {
    page: ObjectId,
    transition: Option<ObjectId>,
    /// Whether the page comes or goes, which reduced motion fades it by.
    passage: Passage,
    end: Finish,
}

fn step(
    page: ObjectId,
    transition: Option<ObjectId>,
    passage: Passage,
    end: impl FnOnce(&Engine) + 'static,
) -> Step {
    Step {
        page,
        transition,
        passage,
        end: Box::new(end),
    }
}

/// Runs the transition of each page. A page is told its end when its own
/// run ends, as in Qt (a quick exit is over before a slow enter), and a
/// page without one when the last run of the operation ends. At once when
/// no page has a transition.
fn animate(e: &Engine, me: ObjectId, steps: Vec<Step>) {
    let Some(st) = state_of(e, me) else {
        for s in steps {
            (s.end)(e);
        }
        return;
    };
    let op = st.ops.get() + 1;
    st.ops.set(op);
    // A transition moves one page at a time.
    let mut used: Vec<ObjectId> = Vec::new();
    let mut runs: Vec<PageRun> = Vec::new();
    let mut moving: Vec<(ObjectId, ObjectId, Passage)> = Vec::new();
    for s in steps {
        let transition = s.transition.filter(|t| !used.contains(t));
        used.extend(transition);
        moving.extend(transition.map(|t| (t, s.page, s.passage)));
        runs.push(PageRun {
            op,
            page: s.page,
            transition,
            end: s.end,
        });
    }
    if used.is_empty() {
        for r in runs {
            (r.end)(e);
        }
        idle(e, me);
        return;
    }
    st.runs.borrow_mut().extend(runs);
    check(
        e,
        "StackView",
        set_computed(e, me, StackView::BUSY.index, Value::Bool(true)),
    );
    for (transition, page, passage) in moving {
        let st = st.clone();
        let is_it =
            move |r: &PageRun| r.op == op && r.page == page && r.transition == Some(transition);
        // The end of a run before it, over at once, may have led to an
        // operation that took this one out.
        if !st.runs.borrow().iter().any(is_it) {
            continue;
        }
        // Qt tells the end of an animation, a short one too, when the
        // operation is over: the page may navigate then.
        let later = animated(e, transition);
        ljos_quick::run_passage(e, transition, page, passage, move |e| {
            let run = {
                let mut runs = st.runs.borrow_mut();
                let at = runs.iter().position(is_it);
                at.map(|i| runs.remove(i))
            };
            let Some(run) = run else {
                return;
            };
            let doing = later.then(|| st.doing.take()).flatten();
            (run.end)(e);
            end_still(e, &st);
            if e.is_alive(me) {
                idle(e, me);
            }
            if doing.is_some() {
                st.doing.set(doing);
            }
        });
    }
}

/// Whether `transition` has an animation to run.
fn animated(e: &Engine, transition: ObjectId) -> bool {
    let read = |p: PropIndex| e.untrack(|| e.read(transition, p));
    read(Transition::ENABLED.index).to_boolean()
        && matches!(read(Transition::ANIMATIONS.index), Value::List(l) if !l.is_empty())
}

fn both(pair: Option<(Option<ObjectId>, Option<ObjectId>)>) -> Vec<ObjectId> {
    pair.map(|(a, b)| a.into_iter().chain(b).collect())
        .unwrap_or_default()
}

/// A page that comes without a transition is where the view shows it.
fn place_still(e: &Engine, item: ObjectId) {
    for p in [Item::X.index, Item::Y.index] {
        if e.untrack(|| e.read(item, p)).to_number() != 0.0 {
            check(
                e,
                "StackView",
                e.write_internal(item, p, Value::Real(0.0), WriteKind::Host),
            );
        }
    }
}

/// Puts the requested pages on top. `op` is what refuses another
/// operation meanwhile.
fn push(e: &Engine, me: ObjectId, op: &'static str, r: Request) -> Result<Value, EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(Value::Null);
    };
    if r.pages.is_empty() {
        return Ok(Value::Null);
    }
    let _doing = Doing::begin(&st, op);
    let old = st.entries.borrow().last().and_then(|en| en.item);
    let pair = old.and_then(|_| transitions(e, me, Kind::Push, r.operation));
    interrupt(e, me, &[old], &both(pair));
    let before = depth_of(e, me);
    st.entries.borrow_mut().extend(r.pages);
    let made = load(e, me, depth_of(e, me) - 1);
    let Ok(Some(new)) = made else {
        // Nothing could be made of it: the stack is as it was. A page
        // under it may have been made, by a `get` in the code of the one
        // that failed.
        let out = st.take_from(before);
        update(e, me)?;
        removed(e, out);
        idle(e, me);
        cannot_make(e, me, "push", made);
        return Ok(Value::Null);
    };
    update(e, me)?;
    match pair {
        None => {
            place_still(e, new);
            tell(e, new, status::ACTIVATING, "activating");
            tell(e, new, status::ACTIVE, "activated");
            if let Some(old) = old {
                tell(e, old, status::DEACTIVATING, "deactivating");
                tell(e, old, status::INACTIVE, "deactivated");
                show(e, old, false);
            }
            idle(e, me);
        }
        Some((enter, exit)) => {
            tell(e, new, status::ACTIVATING, "activating");
            if let Some(old) = old {
                tell(e, old, status::DEACTIVATING, "deactivating");
            }
            let mut steps = vec![step(new, enter, Passage::Enter, move |e| {
                tell(e, new, status::ACTIVE, "activated");
            })];
            if let Some(old) = old {
                steps.push(step(old, exit, Passage::Exit, move |e| {
                    tell(e, old, status::INACTIVE, "deactivated");
                    show(e, old, false);
                }));
            }
            animate(e, me, steps);
        }
    }
    Ok(Value::Object(new))
}

/// Says, as qml6 does, why `op` made no page: a file that cannot be
/// loaded warns, and the code that asked goes on.
fn cannot_make(e: &Engine, me: ObjectId, op: &str, made: Result<Option<ObjectId>, EngineError>) {
    if let Err(err) = made {
        say(e, me, op, &err.to_string());
    }
}

fn no_such_page(e: &Engine, me: ObjectId, item: ObjectId) {
    let item = e.to_js_string(&Value::Object(item));
    say(e, me, "pop", &format!("can't find item to pop: {item}"));
}

fn say(e: &Engine, me: ObjectId, op: &str, what: &str) {
    complain(e, me, &format!("{op}: {what}"));
}

fn complain(e: &Engine, me: ObjectId, what: &str) {
    let at = e.declared_at(me).unwrap_or_default();
    let ty = e.warning_type_name(me, "StackView");
    warn(e, format!("{at}QML {ty}: {what}"));
}

/// What a script gets from a pop: the page that was on top, or `null` and
/// a warning when the one it goes back to could not be made.
fn popped(
    e: &Engine,
    me: ObjectId,
    top: Result<Option<ObjectId>, EngineError>,
) -> Result<Value, EngineError> {
    if top.is_err() {
        cannot_make(e, me, "pop", top);
        return Ok(Value::Null);
    }
    top.map(reply)
}

/// Pops every page above the first `keep`, and returns the one that was
/// on top.
fn pop_to(
    e: &Engine,
    me: ObjectId,
    keep: usize,
    operation: Option<i32>,
) -> Result<Option<ObjectId>, EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(None);
    };
    if keep >= depth_of(e, me) {
        return Ok(None);
    }
    let _doing = Doing::begin(&st, "pop");
    let taken = {
        let entries = st.entries.borrow();
        let below = keep.checked_sub(1).and_then(|k| entries.get(k));
        [
            entries.last().and_then(|en| en.item),
            below.and_then(|en| en.item),
        ]
    };
    let pair = (keep >= 1)
        .then(|| transitions(e, me, Kind::Pop, operation))
        .flatten();
    interrupt(e, me, &taken, &both(pair));
    let mut gone = st.take_from(keep);
    st.kept.set(st.kept.get().min(keep));
    let new = match keep {
        0 => None,
        k => {
            let made = load(e, me, k - 1);
            if !matches!(made, Ok(Some(_))) {
                // The pages above it stay, shown and in the stack, which is
                // what removes them one day. The one that cannot be made
                // leaves it, so that the next pop gets past it.
                let out = st.take_from(k - 1);
                st.entries.borrow_mut().extend(gone);
                st.kept.set(st.kept.get().min(k - 1));
                update(e, me)?;
                removed(e, out);
                idle(e, me);
                return made;
            }
            made?
        }
    };
    // The top page first: the others were covered and are only removed.
    let top = gone.pop();
    let old = top.as_ref().and_then(|en| en.item);
    update(e, me)?;
    let pair = new.and(old).and(pair);
    match pair {
        None => {
            if let Some(old) = old {
                tell(e, old, status::DEACTIVATING, "deactivating");
                tell(e, old, status::INACTIVE, "deactivated");
            }
            let mut all: Vec<Entry> = top.into_iter().collect();
            all.extend(gone);
            removed(e, all);
            if let Some(new) = new {
                show(e, new, true);
                place_still(e, new);
                tell(e, new, status::ACTIVATING, "activating");
                tell(e, new, status::ACTIVE, "activated");
            }
            idle(e, me);
        }
        Some((enter, exit)) => {
            if let Some(old) = old {
                tell(e, old, status::DEACTIVATING, "deactivating");
            }
            if let Some(new) = new {
                show(e, new, true);
                tell(e, new, status::ACTIVATING, "activating");
            }
            st.after.borrow_mut().push(Box::new(move |e| {
                let mut all: Vec<Entry> = top.into_iter().collect();
                all.extend(gone);
                removed(e, all);
            }));
            let mut steps = Vec::new();
            if let Some(old) = old {
                steps.push(step(old, exit, Passage::Exit, move |e| {
                    tell(e, old, status::INACTIVE, "deactivated");
                }));
            }
            if let Some(new) = new {
                steps.push(step(new, enter, Passage::Enter, move |e| {
                    tell(e, new, status::ACTIVE, "activated");
                }));
            }
            animate(e, me, steps);
        }
    }
    Ok(old)
}

/// Replaces the pages from the `keep`-th up with the requested ones, and
/// returns the new top page.
fn replace(e: &Engine, me: ObjectId, keep: usize, r: Request) -> Result<Value, EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(Value::Null);
    };
    if r.pages.is_empty() {
        return Ok(Value::Null);
    }
    let _doing = Doing::begin(&st, "replace");
    let old = st.entries.borrow().last().and_then(|en| en.item);
    let pair = transitions(e, me, Kind::Replace, r.operation);
    interrupt(e, me, &[old], &both(pair));
    let keep = keep.min(depth_of(e, me));
    let mut gone = st.take_from(keep);
    let kept = st.kept.replace(st.kept.get().min(keep));
    st.entries.borrow_mut().extend(r.pages);
    let at = depth_of(e, me) - 1;
    let made = load(e, me, at);
    let Ok(Some(new)) = made else {
        // The pages it would replace stay: out of the stack they would
        // be held, never removed, for as long as the application runs.
        let out = st.take_from(keep);
        st.entries.borrow_mut().extend(gone);
        st.kept.set(kept);
        update(e, me)?;
        removed(e, out);
        idle(e, me);
        cannot_make(e, me, "replace", made);
        return Ok(reply(old));
    };
    let top = gone.pop();
    update(e, me)?;
    let pair = old.and(pair);
    let mut all: Vec<Entry> = top.into_iter().collect();
    all.extend(gone);
    match pair {
        None => {
            if let Some(old) = old {
                tell(e, old, status::DEACTIVATING, "deactivating");
                tell(e, old, status::INACTIVE, "deactivated");
            }
            removed(e, all);
            place_still(e, new);
            tell(e, new, status::ACTIVATING, "activating");
            tell(e, new, status::ACTIVE, "activated");
            idle(e, me);
        }
        Some((enter, exit)) => {
            tell(e, new, status::ACTIVATING, "activating");
            if let Some(old) = old {
                tell(e, old, status::DEACTIVATING, "deactivating");
            }
            st.after
                .borrow_mut()
                .push(Box::new(move |e| removed(e, all)));
            let mut steps = vec![step(new, enter, Passage::Enter, move |e| {
                tell(e, new, status::ACTIVE, "activated");
            })];
            if let Some(old) = old {
                steps.push(step(old, exit, Passage::Exit, move |e| {
                    tell(e, old, status::INACTIVE, "deactivated");
                }));
            }
            animate(e, me, steps);
        }
    }
    Ok(Value::Object(new))
}

/// Every page leaves at once, transitions under way or not.
fn clear(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let Some(st) = state_of(e, me) else {
        return Ok(());
    };
    let _doing = Doing::begin(&st, "clear");
    let all: Vec<ObjectId> = st
        .runs
        .borrow()
        .iter()
        .filter_map(|r| r.transition)
        .collect();
    interrupt(e, me, &[], &all);
    let all = st.take_from(0);
    st.kept.set(0);
    update(e, me)?;
    removed(e, all);
    idle(e, me);
    Ok(())
}
