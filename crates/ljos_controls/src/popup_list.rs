//! The rows of a model shown as delegates in a popup: what `ComboBox` and
//! `SearchField` share.
//!
//! A control of either type reads its rows from a model, names one of
//! their roles as the text of a row, offers `delegateModel` (a
//! `DelegateModel` of the rows and the delegate, which a view in the popup
//! shows) and highlights one row of the open popup. What a click on a row
//! does, what a change of the model does to the control and which row the
//! popup starts at are the type's own, and a [`ListKind`] names them with
//! the properties the type keeps them in.
//!
//! A popup whose content item is a view makes the delegates of the rows it
//! shows; under any other content item the control makes one for every
//! row itself, as children of that item in the order of the rows. A view
//! somewhere inside that other content item, given `delegateModel`, shows
//! them instead for as long as it is there and has that model.
//!
//! A model that brings what shows its rows, an `ObjectModel` or a
//! `DelegateModel` of the application's own, is `delegateModel` itself, as
//! on Qt: the control's `delegate` is then used for nothing, and the
//! control hears of the model's own objects.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ljos_a11y::Role;
use ljos_engine::{
    Atom, ConnectionId, DelegateHost, DelegateNews, DelegateRows, DelegateSource, Delegates,
    Engine, EngineError, ItemModel, ModelChange, NodeId, ObjectId, OutOfUse, Prop, PropIndex,
    RemovalOrder, Value, WriteKind,
};
use ljos_quick::{
    DelegateModel, DelegateModelAttached, Item, ItemView, drive_delegate_model, follow_data,
    is_item, set_parent_item, set_parent_item_before, tell_driven_place, unfollow_data,
    view_row_of,
};

use crate::button::AbstractButton;
use crate::control::Control;
use crate::parts;
use crate::popup::{self, Popup};
use crate::rows;
use crate::util::{check, flag, is_a, num, object, set_computed, warn};

/// What one type of control keeps where, and what it does that the other
/// does not.
pub(crate) struct ListKind {
    /// The type's name, for what is said to the author.
    pub name: &'static str,
    pub model: PropIndex,
    pub delegate_model: PropIndex,
    pub delegate: PropIndex,
    pub popup: PropIndex,
    /// How many rows there are.
    pub count: PropIndex,
    pub text_role: Prop<Atom>,
    /// The roles besides the text's that a binding on a row follows.
    pub other_roles: &'static [PropIndex],
    pub current_index: PropIndex,
    pub highlighted_index: PropIndex,
    /// Where the control keeps its [`ListState`].
    pub state: fn(&Engine, ObjectId) -> Option<Rc<ListState>>,
    /// The user clicked row `index` of the popup.
    pub pick: fn(&Engine, ObjectId, i32),
    /// The rows of the model changed.
    pub rows_changed: fn(&Engine, ObjectId, &ModelChange),
    /// The popup opened (true) or closed.
    pub switched: fn(&Engine, ObjectId, bool),
    /// The row a view in the popup starts at when it is shown.
    pub shown_at: PropIndex,
    /// The pointer over a row highlights it.
    pub hover_highlights: bool,
}

/// What such a control remembers that QML does not see.
#[derive(Default)]
pub(crate) struct ListState {
    /// The rows, read from the model.
    model: RefCell<Option<Rc<dyn ItemModel>>>,
    /// The control's own ear on the model.
    subscription: Cell<u64>,
    /// The delegates the control makes itself, once the popup was opened,
    /// where its content item is no view. They are the rows of
    /// `delegateModel`, which a view given that shares.
    delegates: RefCell<Option<Delegates>>,
    /// The `DelegateModel` the control made, of its model and its delegate,
    /// and its rows: what `delegateModel` is, unless the model brings what
    /// shows its rows.
    own_model: Cell<Option<ObjectId>>,
    list_rows: RefCell<Option<Rc<DelegateRows>>>,
    /// The model brings what shows its rows.
    brought: Cell<bool>,
    /// The control's ear on those objects, and what it connected to each
    /// that shows a row.
    heard: Cell<u64>,
    listened: RefCell<HashMap<ObjectId, RowConnections>>,
    /// The popup was opened: a control whose popup never is has no
    /// delegates, unless a view elsewhere shows them.
    opened: Cell<bool>,
    /// A view that is not in the popup was given `delegateModel` before
    /// that ([`offer_rows`]).
    offered: Cell<bool>,
    /// The popup the control listens to.
    wired: RefCell<Option<(ObjectId, ConnectionId)>>,
    /// That popup's content item when the delegates were last given their
    /// source: another one, given to the same popup, gets them anew.
    content: Cell<Option<ObjectId>>,
    /// Whether the delegates the control places itself are as [`order`]
    /// leaves them.
    row_order: RowOrder,
    /// The views inside that content item, itself no view, that show
    /// `delegateModel` ([`look_for_lists`]).
    inner_lists: RefCell<Vec<ObjectId>>,
    /// Told when a view is given `delegateModel` or has it no more: what
    /// follows the views reads it. Made at the first opening.
    views: News,
    /// Told when rows come, go, move or change. `delegateModel` stays the
    /// object it is then, and is told only of another model, as on Qt.
    /// Made when a binding first asks about a row.
    rows_news: News,
    /// The last of those lists went, and the next turn sees whether another
    /// came.
    lists_went: Cell<bool>,
    /// It went while the popup was closed, or was closing: the control has
    /// the rows to make at the next opening.
    rows_due: Cell<bool>,
    /// Every delegate of `delegateModel` there is, whoever made it, or
    /// every item the model brings, and where it put itself.
    own_places: RefCell<HashMap<ObjectId, OwnPlace>>,
}

/// Something a list has to tell that is no property: what has read it runs
/// again each time.
#[derive(Default)]
struct News {
    node: Cell<Option<NodeId>>,
    told: Cell<i32>,
}

impl News {
    /// Makes what is read, unless it is there.
    fn node(&self, engine: &Engine, owner: ObjectId) -> Result<Option<NodeId>, EngineError> {
        if let Some(node) = self.node.get() {
            return Ok(Some(node));
        }
        let Some(scope) = engine.object_scope(owner) else {
            return Ok(None);
        };
        let node = engine.graph().property(scope, Value::Int(0))?;
        self.node.set(Some(node));
        Ok(Some(node))
    }

    /// Runs what has read it again.
    fn tell(&self, engine: &Engine) {
        if let Some(node) = self.node.get() {
            self.told.set(self.told.get().wrapping_add(1));
            let n = Value::Int(self.told.get());
            let _ = engine.graph().write(node, n, WriteKind::Initial);
        }
    }
}

/// Where a delegate put itself, as `x` and `y`: read when it was made,
/// before the view it was made for placed it, and of an item the model
/// brings when it became a row here. None for one that is bound,
/// which the binding says again.
type OwnPlace = [Option<f64>; 2];

const PLACE: [PropIndex; 2] = [Item::X.index, Item::Y.index];

/// What is known of the order of the rows among the children of the item
/// they are in, without a look through them for each row put there.
///
/// Every change of that item's `data` is counted. The rows are in order
/// while the only changes since [`order`] ran are a row put in its place
/// or taken out; a child someone else puts among them, or takes, is one
/// change more than those account for.
#[derive(Default)]
struct RowOrder {
    /// The item whose changes are counted.
    of: Cell<Option<ObjectId>>,
    changes: Rc<Cell<u64>>,
    /// The count at which the rows were last in order.
    known_at: Cell<Option<u64>>,
}

impl RowOrder {
    /// Counts the changes of `content` from now on, on behalf of `owner`.
    fn follow(&self, e: &Engine, owner: ObjectId, content: ObjectId) {
        let old = self.of.replace(Some(content));
        if old == Some(content) {
            return;
        }
        if let Some(old) = old {
            unfollow_data(e, old, owner);
        }
        self.known_at.set(None);
        let changes = self.changes.clone();
        let count = Rc::new(move |_: &Engine| changes.set(changes.get() + 1));
        follow_data(e, content, owner, count);
    }

    /// Whether the rows are in order among the children of `content`.
    fn is_known(&self, content: ObjectId) -> bool {
        self.of.get() == Some(content) && self.known_at.get() == Some(self.changes.get())
    }

    /// Runs `edit`, which puts one row in its place among the followed
    /// item's children or takes one out of them: rows in order before it
    /// are in order after it, unless what heard of it changed the children
    /// too.
    fn keeping<T>(&self, edit: impl FnOnce() -> T) -> T {
        let known = self.known_at.get() == Some(self.changes.get());
        let after = self.changes.get() + 1;
        let done = edit();
        if known && self.changes.get() == after {
            self.known_at.set(Some(after));
        }
        done
    }

    /// Runs `order`, which says whether it changed `data`.
    fn made(&self, order: impl FnOnce() -> Result<bool, EngineError>) -> Result<(), EngineError> {
        let before = self.changes.get();
        let own = u64::from(order()?);
        let now = self.changes.get();
        // Its own change may be told only when the batch ends. The rows are
        // put in order once more then, which changes nothing.
        self.known_at.set((now <= before + own).then_some(now));
        Ok(())
    }
}

impl Drop for ListState {
    fn drop(&mut self) {
        // The model may outlive the control, and would go on telling it.
        if let Some(model) = self.model.get_mut().take() {
            model.unsubscribe(self.subscription.get());
            model.unlisten_to_delegates(self.heard.get());
        }
    }
}

impl std::fmt::Debug for ListState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListState")
            .field("rows", &self.rows())
            .field("opened", &self.opened.get())
            .finish()
    }
}

impl ListState {
    pub(crate) fn model(&self) -> Option<Rc<dyn ItemModel>> {
        self.model.borrow().clone()
    }

    pub(crate) fn rows(&self) -> usize {
        self.model.borrow().as_ref().map_or(0, |m| m.row_count())
    }

    fn delegates(&self) -> Option<Delegates> {
        self.delegates.borrow().clone()
    }

    /// The rows of `delegateModel`: what a view in the popup shows.
    fn shown_rows(&self) -> Option<Rc<dyn ItemModel>> {
        if self.brought.get() {
            return self.model();
        }
        let rows = self.list_rows.borrow().clone();
        rows.map(|r| r as Rc<dyn ItemModel>)
    }

    /// The popup was not opened yet, and there are rows a view in it could
    /// have already: a view elsewhere shows them, or may, as the model has
    /// what shows them before anything opens.
    fn lent(&self) -> bool {
        (self.offered.get() || self.brought.get()) && !self.opened.get()
    }

    /// `view` was given `delegateModel`, or has it no more.
    fn view_moved(&self, engine: &Engine, owner: ObjectId, view: ObjectId) {
        // The control's own delegates come and go by what is found here.
        if view != owner {
            self.look_again(engine);
        }
    }

    /// Runs what follows the views again.
    fn look_again(&self, engine: &Engine) {
        self.views.tell(engine);
    }
}

/// The number of rows the control has now.
pub(crate) fn rows_of(k: &ListKind, engine: &Engine, owner: ObjectId) -> usize {
    (k.state)(engine, owner).map_or(0, |s| s.rows())
}

pub(crate) fn int(engine: &Engine, obj: ObjectId, p: PropIndex) -> i32 {
    engine.untrack(|| num(engine, obj, p)) as i32
}

/// Writes a property the application may have bound, as the type's own
/// code does: the binding stays.
pub(crate) fn put(k: &ListKind, engine: &Engine, owner: ObjectId, prop: PropIndex, v: Value) {
    check(
        engine,
        k.name,
        crate::util::set_derived(engine, owner, prop, v),
    );
}

/// Emits `signal` with a row.
pub(crate) fn emit(engine: &Engine, owner: ObjectId, signal: &str, index: i32) {
    if engine.is_alive(owner) {
        let r = engine.emit_by_name(owner, signal, &[Value::Int(index)]);
        check(engine, signal, r);
    }
}

// ------------------------------------------------------------- the rows

/// A binding that asks about a row is run again when the rows or the
/// roles change: a delegate's `text: control.textAt(index)` follows a row
/// that is renamed.
pub(crate) fn depend_on_rows(k: &ListKind, engine: &Engine, owner: ObjectId) {
    if !engine.graph().is_tracking() {
        return;
    }
    let _ = engine.read(owner, k.delegate_model);
    if let Some(st) = (k.state)(engine, owner)
        && let Ok(Some(node)) = st.rows_news.node(engine, owner)
    {
        engine.graph().get(node);
    }
    let _ = engine.read(owner, k.text_role.index);
    for p in k.other_roles {
        let _ = engine.read(owner, *p);
    }
}

/// Runs what depends on the rows again ([`depend_on_rows`]).
pub(crate) fn notify_rows(k: &ListKind, engine: &Engine, owner: ObjectId) {
    if let Some(st) = (k.state)(engine, owner) {
        st.rows_news.tell(engine);
    }
}

/// The text of a row: its text role, or the row itself where a row is
/// one value. A row that has neither reads as no text.
pub(crate) fn text_of(k: &ListKind, engine: &Engine, owner: ObjectId, row: usize) -> Atom {
    let Some(model) = (k.state)(engine, owner).and_then(|s| s.model()) else {
        return Atom::EMPTY;
    };
    if row >= model.row_count() {
        return Atom::EMPTY;
    }
    let role = engine.untrack(|| engine.get(owner, k.text_role).unwrap_or_default());
    engine.row_text(&*model, row, role.as_str())
}

fn set_count(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    let n = Value::Int(st.rows() as i32);
    check(engine, "count", set_computed(engine, owner, k.count, n));
}

/// Takes the rows of the model the control has now, and listens to them.
/// What the type does with the new rows is up to it: call
/// [`model_adopted`] once it has.
pub(crate) fn adopt_model(k: &'static ListKind, engine: &Engine, owner: ObjectId) {
    let Some(st) = (k.state)(engine, owner) else {
        return;
    };
    let value = engine.untrack(|| engine.read(owner, k.model));
    let model = engine.untrack(|| engine.model_from_value(&value, Some(owner)));
    let id = model.subscribe(Rc::new(move |e: &Engine, change: &ModelChange| {
        if !e.is_alive(owner) {
            return;
        }
        let state = (k.state)(e, owner);
        // One that stands for another model may be given one that brings
        // its delegates, or one that does not.
        let other = state
            .as_ref()
            .is_some_and(|st| st.brought.get() != brings_rows(st));
        if let Some(st) = &state {
            set_count(k, e, owner, st);
            if other {
                hear_rows(k, e, owner, st);
            } else if st.brought.get() && matches!(change, ModelChange::ModelReset) {
                take_rows(k, e, owner, st);
            }
        }
        (k.rows_changed)(e, owner, change);
        notify_rows(k, e, owner);
        if let Some(st) = state.filter(|_| other) {
            resource(k, e, owner, &st);
            st.look_again(e);
        }
    }));
    let old = st.model.replace(Some(model));
    if let Some(old) = old {
        old.unsubscribe(st.subscription.get());
        old.unlisten_to_delegates(st.heard.take());
    }
    st.subscription.set(id);
    hear_rows(k, engine, owner, &st);
    set_count(k, engine, owner, &st);
}

/// Whether the model brings what shows its rows.
fn brings_rows(st: &ListState) -> bool {
    st.model()
        .is_some_and(|m| m.delegate_source() != DelegateSource::View)
}

/// Listens to the objects that show the rows of a model that brings them,
/// and no more to those of the model before.
fn hear_rows(k: &'static ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    for (object, connections) in st.listened.take() {
        st.own_places.borrow_mut().remove(&object);
        disconnect(engine, connections);
    }
    if st.brought.get() {
        share_none(engine, owner);
    }
    st.brought.set(brings_rows(st));
    if st.lent()
        && let Some(popup) = popup_of(k, engine, owner)
    {
        // Before a list in it is given the rows.
        lend_rows(k, engine, owner, popup, st);
    }
    let Some(model) = st.model().filter(|_| st.brought.get()) else {
        return;
    };
    if st.heard.get() == 0 {
        st.heard
            .set(model.listen_to_delegates(Rc::new(move |e: &Engine, news| {
                if !e.is_alive(owner) {
                    return;
                }
                let Some(st) = (k.state)(e, owner).filter(|st| st.brought.get()) else {
                    return;
                };
                match *news {
                    DelegateNews::Allocated(object) => share_row(e, k, owner, object),
                    DelegateNews::Made(object) => take_row(k, e, owner, &st, object),
                    DelegateNews::Gone(object) => drop_row(e, owner, &st, object),
                    DelegateNews::Views(view) => st.view_moved(e, owner, view),
                }
            })));
    }
    take_rows(k, engine, owner, st);
}

/// Takes the objects that show rows already, in views elsewhere.
fn take_rows(k: &'static ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    let Some(model) = st.model() else {
        return;
    };
    engine.untrack(|| {
        for row in 0..model.row_count() {
            if let Some((object, _)) = model.shared_delegate(engine, row) {
                take_row(k, engine, owner, st, object);
            }
        }
    });
}

/// What follows the rows once the type has taken them: the delegates, and
/// bindings on the rows.
pub(crate) fn model_adopted(k: &'static ListKind, engine: &Engine, owner: ObjectId) {
    if let Some(st) = (k.state)(engine, owner) {
        let named = || engine.untrack(|| engine.read(owner, k.delegate_model));
        let before = named();
        resource(k, engine, owner, &st);
        // Another model is news of `delegateModel`, though the control's
        // own one stays the same object. It is told once.
        if named().change_equals(&before) {
            let r = engine.notify(owner, k.delegate_model);
            check(engine, "delegateModel", r);
        }
        // `delegateModel` may be another model now, with other views.
        st.look_again(engine);
    }
}

// ------------------------------------------------------------ the popup

pub(crate) fn popup_of(k: &ListKind, engine: &Engine, owner: ObjectId) -> Option<ObjectId> {
    engine
        .untrack(|| object(engine, owner, k.popup))
        .filter(|p| is_a::<Popup>(engine, *p))
}

pub(crate) fn is_open(k: &ListKind, engine: &Engine, owner: ObjectId) -> bool {
    popup_of(k, engine, owner)
        .is_some_and(|p| engine.untrack(|| flag(engine, p, Popup::VISIBLE.index)))
}

/// Whether the popup is open, followed by the binding or effect that asks.
pub(crate) fn is_open_tracked(k: &ListKind, engine: &Engine, owner: ObjectId) -> bool {
    object(engine, owner, k.popup)
        .filter(|p| is_a::<Popup>(engine, *p))
        .is_some_and(|p| flag(engine, p, Popup::VISIBLE.index))
}

pub(crate) fn open_popup(k: &ListKind, engine: &Engine, owner: ObjectId) {
    if let Some(p) = popup_of(k, engine, owner) {
        check(engine, "popup", popup::open(engine, p));
    }
}

pub(crate) fn close_popup(k: &ListKind, engine: &Engine, owner: ObjectId) {
    if let Some(p) = popup_of(k, engine, owner) {
        check(engine, "popup", popup::close(engine, p));
    }
}

/// Hands Escape to the open popup, which does not have the keyboard and
/// so never hears it itself. True if the popup took it.
pub(crate) fn escape(k: &ListKind, engine: &Engine, owner: ObjectId) -> bool {
    popup_of(k, engine, owner)
        .filter(|_| is_open(k, engine, owner))
        .is_some_and(|p| popup::escape(engine, p))
}

/// Moves the highlight of the open popup. `by_user` says the user moved
/// it, which the application is told; that the popup opened on a row is
/// not said (checked on qml6).
pub(crate) fn highlight(k: &ListKind, engine: &Engine, owner: ObjectId, index: i32, by_user: bool) {
    if int(engine, owner, k.highlighted_index) == index {
        return;
    }
    check(
        engine,
        "highlightedIndex",
        set_computed(engine, owner, k.highlighted_index, Value::Int(index)),
    );
    if by_user {
        emit(engine, owner, "highlighted", index);
    }
}

/// The popup the style declared, when the application gave its own: it
/// was made, since a style file is instantiated whole, and nothing can
/// reach it.
pub(crate) fn drop_unused_popups(k: &ListKind, engine: &Engine, owner: ObjectId) {
    let current = popup_of(k, engine, owner);
    for child in engine.untrack(|| engine.children(owner)) {
        if is_a::<Popup>(engine, child)
            && Some(child) != current
            && parts::declared_by_style(engine, child)
        {
            engine.destroy(child);
        }
    }
}

/// `ListView.Beginning`, for `positionViewAtIndex`.
const AT_BEGINNING: i32 = 0;

/// The popup is on the screen: its rows start at the type's row, as far
/// as they go (read off qml6), whatever was in view when it was last
/// open.
fn popup_shown(k: &'static ListKind, engine: &Engine, owner: ObjectId) {
    if !engine.is_alive(owner) {
        return;
    }
    engine.untrack(|| {
        ensure_delegates(k, engine, owner);
        let Some(view) = list_of(k, engine, owner) else {
            // A list in the content item may have its model only while the
            // popup is visible.
            if let Some(st) = (k.state)(engine, owner)
                && (look_for_lists(k, engine, owner, &st) || st.rows_due.get())
            {
                resource(k, engine, owner, &st);
            }
            return;
        };
        let at = int(engine, owner, k.shown_at);
        let placed = if at >= 0 {
            let args = [Value::Int(at), Value::Int(AT_BEGINNING)];
            engine.invoke_by_name(view, "positionViewAtIndex", &args)
        } else {
            engine.invoke_by_name(view, "positionViewAtBeginning", &[])
        };
        check(engine, "popup", placed.map(|_| ()));
    });
}

/// Keeps the lists in the popup from taking rows that are lent
/// ([`ListState::lent`]), and lets them have the rows again. Those that
/// have had them since before the popup was the control's keep them for as
/// long as no view elsewhere shows them.
fn lend_rows(k: &ListKind, engine: &Engine, owner: ObjectId, popup: ObjectId, st: &ListState) {
    let Some(item) = popup::item_of(engine, popup) else {
        return;
    };
    let theirs = || {
        // Of any kind: a table, a path or a repeater elsewhere has them too.
        let rows = st.shown_rows();
        let mut views = rows.map_or_else(Vec::new, |rows| engine.views_showing(&*rows));
        // The rows the control shows itself are in the popup.
        views.retain(|v| *v != owner);
        !views.is_empty() && views.iter().all(|v| is_for_popup(k, engine, owner, *v))
    };
    if st.lent() && (st.brought.get() || !theirs()) {
        engine.put_out_of_use(item, OutOfUse::UntilPutBack);
        // A popup given later may have a list that has them already.
        if let Some(rows) = st.shown_rows() {
            engine.untrack(|| rows.recall_delegates(engine));
        }
    } else {
        engine.put_in_use(item);
    }
}

/// Moves the rows the control shows itself into the content item it has
/// now, when that is no view either: they are the same rows, with what each
/// holds. False if it shows none, or some are shown elsewhere by now.
fn carry_rows(k: &'static ListKind, engine: &Engine, owner: ObjectId, st: &ListState) -> bool {
    let Some(delegates) = st.delegates().filter(|d| d.count() > 0) else {
        return false;
    };
    let shown_here = (0..delegates.count()).map(|row| delegates.object_at(row));
    let Some(mut rows) = shown_here.collect::<Option<Vec<_>>>() else {
        return false;
    };
    rows.retain(|row| is_item(engine, *row));
    look_for_lists(k, engine, owner, st);
    if shown_in_list(k, engine, owner, st) {
        return false;
    }
    let Some(home) = rows_home(k, engine, owner) else {
        return false;
    };
    let host = Host { owner, kind: k };
    let moved = engine.batch(|| {
        for row in &rows {
            host.put_back(engine, home, *row)?;
            set_parent_item(engine, *row, Some(home))?;
        }
        host.put_in_order(engine, home, &rows)
    });
    check(engine, "delegate", moved);
    true
}

/// Listens to the popup the control has now.
fn wire_popup(k: &'static ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    let popup = popup_of(k, engine, owner);
    let content = content_of(k, engine, owner);
    if st.wired.borrow().map(|(p, _)| p) == popup {
        // The same popup with another content item: a view there shows
        // `delegateModel`, anything else gets the control's own rows.
        // Before the first opening there are none to make (lazy).
        let before = st.content.replace(content);
        if before != content {
            // Said here, as the popup's own item may hear of the change
            // after the control does.
            if let Some((item, before)) = popup.and_then(|p| popup::item_of(engine, p)).zip(before)
            {
                parts::replaced(engine, item, before);
            }
            // A list given back takes its rows before the control lets
            // go of them, which would be their end.
            if let Some(content) = content {
                engine.put_in_use(content);
            }
            if !carry_rows(k, engine, owner, st) {
                resource(k, engine, owner, st);
            }
            recall(k, engine, owner, st);
        }
        return;
    }
    st.content.set(content);
    if let Some((old, conn)) = st.wired.take() {
        engine.disconnect(conn);
        if engine.is_alive(old) {
            popup::set_flips(engine, old, popup::Flips::NONE);
            retire(engine, old);
        }
    }
    let Some(popup) = popup else {
        return;
    };
    lend_rows(k, engine, owner, popup, st);
    popup::set_flips(engine, popup, popup::Flips::VERTICAL);
    popup::when_shown(
        engine,
        popup,
        Some(Rc::new(move |e: &Engine| popup_shown(k, e, owner))),
    );
    // Before the popup is shown: it is placed with its rows in it.
    let conn = engine.connect_by_name(popup, "aboutToShow", move |e, _| {
        if e.is_alive(owner) {
            ensure_delegates(k, e, owner);
        }
    });
    match conn {
        Ok(c) => *st.wired.borrow_mut() = Some((popup, c)),
        Err(err) => check(engine, "popup", Err(err)),
    }
    // The delegates live in the content item of the popup they were made
    // for, and move with it.
    if !carry_rows(k, engine, owner, st) {
        resource(k, engine, owner, st);
    }
    recall(k, engine, owner, st);
}

/// `popup` is the control's no more: a list in it leaves the rows to the
/// one that is, until the application opens it by itself.
fn retire(engine: &Engine, popup: ObjectId) {
    let Some(item) = popup::item_of(engine, popup) else {
        popup::when_shown(engine, popup, None);
        return;
    };
    engine.put_out_of_use(item, OutOfUse::UntilPutBack);
    popup::when_shown(
        engine,
        popup,
        Some(Rc::new(move |e: &Engine| e.put_in_use(item))),
    );
}

/// Has the lists the control had before let go of the rows, which the
/// control shows itself now. A list it has now takes them from there when
/// it asks for them, with what each row holds.
fn recall(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    if content_of(k, engine, owner).is_none() || shown_in_list(k, engine, owner, st) {
        return;
    }
    if let Some(rows) = st.shown_rows() {
        engine.untrack(|| rows.recall_delegates(engine));
    }
    place_objects(k, engine, owner, st);
}

/// Shows the rows of an `ObjectModel` that a list let go of in a content
/// item that is no view. The rows of a `DelegateModel` pass from the one to
/// the other by themselves ([`Delegates::set_takes_freed`]). Rows that wait
/// for the next opening ([`ListState::rows_due`]) wait here too.
fn place_objects(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    if st.rows_due.get() {
        return;
    }
    let rows = st
        .shown_rows()
        .filter(|m| m.delegate_source() == DelegateSource::Rows);
    let (Some(rows), Some(delegates)) = (rows, st.delegates()) else {
        return;
    };
    if content_of(k, engine, owner).is_none() || shown_in_list(k, engine, owner, st) {
        return;
    }
    let nobodys = |row| {
        let shared = rows.shared_delegate(engine, row);
        shared.is_none_or(|(_, shown)| !shown)
    };
    if (0..rows.row_count()).any(nobodys) {
        engine.untrack(|| delegates.set_source(engine, Some(rows), None));
    }
}

/// Follows the popup: which one it is, its content item, and whether it
/// is open, which the type hears of through [`ListKind::switched`].
pub(crate) fn follow_popup(
    k: &'static ListKind,
    engine: &Engine,
    owner: ObjectId,
) -> Result<(), EngineError> {
    let Some(state) = (k.state)(engine, owner) else {
        return Ok(());
    };
    engine.effect_in(owner, move |e| {
        let popup = object(e, owner, k.popup).filter(|p| is_a::<Popup>(e, *p));
        let open = popup.is_some_and(|p| flag(e, p, Popup::VISIBLE.index));
        // Tracked: the delegates move when the popup gets another content
        // item.
        let _ = popup.map(|p| object(e, p, Popup::CONTENT_ITEM.index));
        e.untrack(|| {
            wire_popup(k, e, owner, &state);
            if open {
                ensure_delegates(k, e, owner);
            }
            (k.switched)(e, owner, open);
        });
    })?;
    engine.watch(owner, k.delegate, move |e, _| {
        // A model that brings what shows its rows uses none.
        if let Some(st) = (k.state)(e, owner).filter(|st| !st.brought.get()) {
            resource(k, e, owner, &st);
        }
    })?;
    Ok(())
}

// -------------------------------------------------------- the delegates

/// The content item of the popup.
fn content_of(k: &ListKind, engine: &Engine, owner: ObjectId) -> Option<ObjectId> {
    let popup = popup_of(k, engine, owner)?;
    engine
        .untrack(|| object(engine, popup, Popup::CONTENT_ITEM.index))
        .filter(|c| is_item(engine, *c))
}

/// The popup's content item, when it is a view: it makes the delegates of
/// the rows it shows, and puts each where its row is.
fn list_of(k: &ListKind, engine: &Engine, owner: ObjectId) -> Option<ObjectId> {
    content_of(k, engine, owner).filter(|c| is_a::<ItemView>(engine, *c))
}

/// The views that show the rows of `delegateModel`, wherever they are and
/// through whatever model hands them on (a `SortFilterProxyModel`).
fn views_of_rows(engine: &Engine, st: &ListState) -> Vec<ObjectId> {
    let Some(rows) = st.shown_rows() else {
        return Vec::new();
    };
    let mut views = engine.views_showing(&*rows);
    views.retain(|view| is_a::<ItemView>(engine, *view));
    views.sort_unstable();
    views
}

/// Those of them inside the popup's content item, when that is no view
/// itself.
fn lists_inside(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) -> Vec<ObjectId> {
    let content = content_of(k, engine, owner).filter(|c| !is_a::<ItemView>(engine, *c));
    let Some(content) = content else {
        return Vec::new();
    };
    let mut lists = views_of_rows(engine, st);
    lists.retain(|v| popup::is_inside(engine, *v, content));
    lists
}

/// Looks for the views inside the popup's content item that show
/// `delegateModel`, and says whether they are others than before.
fn look_for_lists(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) -> bool {
    let lists = lists_inside(k, engine, owner, st);
    let before = st.inner_lists.replace(lists);
    before != *st.inner_lists.borrow()
}

/// Follows the views that show `delegateModel` from the first opening on:
/// one may be given it, moved into the popup or out of it, or go, while
/// the popup and its content item stay.
fn follow_views(
    k: &'static ListKind,
    engine: &Engine,
    owner: ObjectId,
    st: &Rc<ListState>,
) -> Result<(), EngineError> {
    let Some(node) = st.views.node(engine, owner)? else {
        return Ok(());
    };
    let st = Rc::downgrade(st);
    engine.effect_in(owner, move |e| {
        e.graph().get(node);
        let Some(st) = st.upgrade() else {
            return;
        };
        for view in views_of_rows(e, &st) {
            // Tracked: a view moves with any item it is in.
            let mut at = Some(view);
            while let Some(item) = at {
                at = e.visual_parent(item);
            }
        }
        e.untrack(|| views_changed(k, e, owner, &st));
    })?;
    Ok(())
}

/// `view` was given `delegateModel`, or has it no more, and the popup was
/// not opened yet. The rows then have no delegate, so that a control whose
/// popup never opens makes none, but a view elsewhere shows them at once, as
/// on Qt 6.12. The lists in the popup get none before it opens: they take
/// theirs then.
fn offer_rows(
    k: &'static ListKind,
    engine: &Engine,
    owner: ObjectId,
    st: &ListState,
    view: ObjectId,
) {
    let shows_them = || {
        let rows = st.list_rows.borrow().clone();
        rows.is_some_and(|rows| engine.views_showing(&*rows).contains(&view))
    };
    if !shows_them() || is_for_popup(k, engine, owner, view) {
        return;
    }
    let before = st.offered.replace(true);
    if let Some(popup) = popup_of(k, engine, owner) {
        lend_rows(k, engine, owner, popup, st);
    }
    if !before {
        resource(k, engine, owner, st);
    }
}

/// Whether `view` is in the control's popup, or in the one its style
/// declared and the application replaced. While they are made, a view may
/// have its model before it, or the popup, is in its place: then what it is
/// declared in says so.
fn is_for_popup(k: &ListKind, engine: &Engine, owner: ObjectId, view: ObjectId) -> bool {
    let popup = popup_of(k, engine, owner);
    let of_popup = |o: ObjectId| {
        Some(o) == popup
            || is_a::<Popup>(engine, o)
                && engine.owner(o) == Some(owner)
                && (popup.is_none() || parts::declared_by_style(engine, o))
    };
    let mut at = Some(view);
    while let Some(o) = at {
        if of_popup(o) {
            return true;
        }
        at = engine.owner(o);
    }
    let item = popup.and_then(|p| popup::item_of(engine, p));
    item.is_some_and(|i| popup::is_inside(engine, view, i))
}

/// Other views may show `delegateModel` in the popup now: the control
/// makes no rows beside one that came, and shows them itself when the last
/// one went.
fn views_changed(k: &'static ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    let lists = lists_inside(k, engine, owner, st);
    if lists == *st.inner_lists.borrow() {
        // A list elsewhere may have had some of them.
        place_objects(k, engine, owner, st);
        return;
    }
    if !lists.is_empty() {
        resource(k, engine, owner, st);
        return;
    }
    // One list handing over to another has the model last, or first. The
    // rows are made for the content item only when none came by the next
    // turn, and none for a popup that is closed: opening it does.
    if !is_open(k, engine, owner) {
        lists_gone(st);
        return;
    }
    if st.lists_went.replace(true) {
        return;
    }
    engine.call_at(engine.now(), move |e| {
        let Some(st) = (k.state)(e, owner) else {
            return;
        };
        st.lists_went.set(false);
        if is_open(k, e, owner) {
            if look_for_lists(k, e, owner, &st) {
                resource(k, e, owner, &st);
            }
        } else if lists_inside(k, e, owner, &st).is_empty() {
            lists_gone(&st);
        }
    });
}

/// Forgets the lists that went from a closed popup, whose rows the control
/// makes at the next opening.
fn lists_gone(st: &ListState) {
    if !st.inner_lists.take().is_empty() {
        st.rows_due.set(true);
    }
}

/// Whether a list shows the rows: the popup's content item, or one in it.
/// The control then makes none, as they would lie beside the list.
fn shown_in_list(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) -> bool {
    list_of(k, engine, owner).is_some() || !st.inner_lists.borrow().is_empty()
}

/// Where the delegates the control makes itself go: what the popup's
/// content item scrolls, or that item itself.
fn rows_home(k: &ListKind, engine: &Engine, owner: ObjectId) -> Option<ObjectId> {
    content_of(k, engine, owner).map(|c| rows::home(engine, c))
}

/// Puts `items` at the end of `parent`'s lists of children, in their
/// order: a positioner lays its children out in the order of the list.
/// Whether `data` was not so already.
fn order(engine: &Engine, parent: ObjectId, items: &[ObjectId]) -> Result<bool, EngineError> {
    let mut changed = false;
    for p in [Item::CHILDREN.index, Item::DATA.index] {
        let Value::List(old) = engine.untrack(|| engine.read(parent, p)) else {
            continue;
        };
        let mine = |v: &Value| v.as_object().is_some_and(|o| items.contains(&o));
        let mut new: Vec<Value> = old.iter().filter(|v| !mine(v)).cloned().collect();
        new.extend(
            items
                .iter()
                .filter(|i| old.iter().any(|v| v.as_object() == Some(**i)))
                .map(|i| Value::Object(*i)),
        );
        // `data` is the last of the two.
        changed = new.as_slice() != old.as_slice();
        if changed {
            engine.write_internal(parent, p, Value::list(new), WriteKind::Initial)?;
        }
    }
    Ok(changed)
}

struct Host {
    owner: ObjectId,
    kind: &'static ListKind,
}

impl Host {
    /// Puts a row that comes from a view where it put itself when it was
    /// made. A view leaves a row it lets go of where the view had it, as
    /// Qt's do: in the next view, or a positioner, that is written over, but
    /// in an item that lays nothing out the row would stay there. A row that
    /// is in `content` already, or is still being made, is left as it is.
    fn put_back(&self, e: &Engine, content: ObjectId, object: ObjectId) -> Result<(), EngineError> {
        let Some(st) = (self.kind.state)(e, self.owner) else {
            return Ok(());
        };
        let own = st.own_places.borrow().get(&object).copied();
        let Some(own) = own.filter(|_| e.untrack(|| e.visual_parent(object)) != Some(content))
        else {
            return Ok(());
        };
        for (p, at) in PLACE.into_iter().zip(own) {
            if e.is_bound(object, p) {
                e.work_out_again(object, p);
            } else if let Some(at) = at.filter(|at| e.untrack(|| num(e, object, p)) != *at) {
                // As the view wrote it: no `Behavior` animates it.
                e.write_internal(object, p, Value::Real(at), WriteKind::Layout)?;
            }
        }
        Ok(())
    }

    /// Makes `object` a child of `content`, before the row after it. Only
    /// when something else came to the children since are all the rows put
    /// in order: done for each, a row would cost more the more there are.
    fn put(
        &self,
        e: &Engine,
        content: ObjectId,
        object: ObjectId,
        before: Option<ObjectId>,
    ) -> Result<(), EngineError> {
        let state = (self.kind.state)(e, self.owner);
        let known = state.as_ref().map(|s| &s.row_order);
        let parent = |o| e.untrack(|| e.visual_parent(o));
        if let Some(o) = known.filter(|o| o.is_known(content))
            && parent(object) != Some(content)
            && before.is_none_or(|b| parent(b) == Some(content))
        {
            let placed = o.keeping(|| match before {
                Some(b) => set_parent_item_before(e, object, content, b),
                None => set_parent_item(e, object, Some(content)).map(|()| true),
            })?;
            if placed {
                return Ok(());
            }
        }
        set_parent_item(e, object, Some(content))?;
        self.put_in_order(e, content, &self.with(e, object, before))
    }

    /// [`order`], and remembers that `content`'s rows are in it.
    fn put_in_order(
        &self,
        e: &Engine,
        content: ObjectId,
        rows: &[ObjectId],
    ) -> Result<(), EngineError> {
        match (self.kind.state)(e, self.owner) {
            Some(s) => {
                s.row_order.follow(e, self.owner, content);
                s.row_order.made(|| order(e, content, rows))
            }
            None => order(e, content, rows).map(drop),
        }
    }

    /// The delegates that exist, with `object` where row `index` puts it.
    fn with(&self, engine: &Engine, object: ObjectId, before: Option<ObjectId>) -> Vec<ObjectId> {
        let mut all = (self.kind.state)(engine, self.owner)
            .and_then(|s| s.delegates())
            .map(|d| d.objects())
            .unwrap_or_default();
        all.retain(|o| *o != object);
        let at = before
            .and_then(|b| all.iter().position(|o| *o == b))
            .unwrap_or(all.len());
        all.insert(at, object);
        all
    }
}

impl DelegateHost for Host {
    fn allocated(&self, e: &Engine, _: usize, object: ObjectId, before: Option<ObjectId>) {
        let (k, owner) = (self.kind, self.owner);
        if !is_item(e, object) {
            warn(e, format!("{}: Delegate must be of Item type", k.name));
            return;
        }
        if !brought(k, e, owner) {
            own_row(e, k, owner, object);
        }
        let Some(content) = rows_home(k, e, owner) else {
            return;
        };
        // Before the delegate's bindings run, so that `parent` reads
        // right in them.
        let placed = e.batch(|| {
            let back = self.put_back(e, content, object);
            self.put(e, content, object, before).and(back)
        });
        check(e, "delegate", placed);
    }

    fn added(&self, e: &Engine, _: usize, object: ObjectId) {
        // Rows of `delegateModel` are listened to once, when made.
        if !shares_rows(self.kind, e, self.owner) {
            listen_to_row(e, self.kind, self.owner, object, false);
        }
    }

    fn removed(&self, e: &Engine, _: usize, object: ObjectId) {
        // A row of `delegateModel` may live on in a view that holds it:
        // it is disowned when it goes.
        if !shares_rows(self.kind, e, self.owner) {
            disown_row(e, object);
        }
        // Out of the popup now; the object itself goes at the next frame.
        if is_item(e, object) {
            let out = || set_parent_item(e, object, None);
            let parent = e.untrack(|| e.visual_parent(object));
            let _ = match (self.kind.state)(e, self.owner) {
                Some(s) if parent.is_some() && parent == s.row_order.of.get() => {
                    s.row_order.keeping(out)
                }
                _ => out(),
            };
        }
    }

    fn moved(&self, e: &Engine) {
        let (k, owner) = (self.kind, self.owner);
        let (Some(content), Some(delegates)) = (
            rows_home(k, e, owner),
            (k.state)(e, owner).and_then(|s| s.delegates()),
        ) else {
            return;
        };
        check(
            e,
            "delegate",
            self.put_in_order(e, content, &delegates.objects()),
        );
    }

    fn count_changed(&self, _: &Engine, _: usize) {}
}

/// The control each delegate is a row of, so that a row can say where it
/// is without the control describing it.
#[derive(Default)]
struct RowOwners {
    of: RefCell<HashMap<ObjectId, RowOwner>>,
    /// The objects a model of the application's brings: more than one
    /// control may have that model, and the row is in one place at a time.
    shared: RefCell<HashMap<ObjectId, Vec<RowOwner>>>,
    /// Those that go are forgotten.
    forgets: Cell<bool>,
}

type RowOwner = (ObjectId, &'static ListKind);

/// What a control connected to a row: `clicked` and `hoveredChanged`.
type RowConnections = [Option<ConnectionId>; 2];

fn disconnect(e: &Engine, connections: RowConnections) {
    for c in connections.into_iter().flatten() {
        e.disconnect(c);
    }
}

/// `object` shows a row of the model `owner` was given.
fn share_row(e: &Engine, k: &'static ListKind, owner: ObjectId, object: ObjectId) {
    let owners = e.extension::<RowOwners>();
    if !owners.forgets.replace(true) {
        // The object and the control each may outlive the other.
        e.on_destroyed(|e, gone| {
            let owners = e.extension::<RowOwners>();
            let mut shared = owners.shared.borrow_mut();
            shared.retain(|object, of| {
                of.retain(|(o, _)| !gone.contains(o));
                !of.is_empty() && !gone.contains(object)
            });
        });
    }
    let mut shared = owners.shared.borrow_mut();
    let of = shared.entry(object).or_default();
    if !of.iter().any(|(o, _)| *o == owner) {
        of.push((owner, k));
    }
}

/// `owner` has none of the rows it shared.
fn share_none(e: &Engine, owner: ObjectId) {
    let owners = e.extension::<RowOwners>();
    owners.shared.borrow_mut().retain(|_, of| {
        of.retain(|(o, _)| *o != owner);
        !of.is_empty()
    });
}

/// `object`, of the model `owner` was given, is a row now, and is listened
/// to until it is none.
fn take_row(k: &'static ListKind, e: &Engine, owner: ObjectId, st: &ListState, object: ObjectId) {
    if st.listened.borrow().contains_key(&object) {
        return;
    }
    share_row(e, k, owner, object);
    let own = own_place(e, object);
    st.own_places.borrow_mut().insert(object, own);
    let connections = listen_to_row(e, k, owner, object, true);
    st.listened.borrow_mut().insert(object, connections);
}

fn drop_row(e: &Engine, owner: ObjectId, st: &ListState, object: ObjectId) {
    st.own_places.borrow_mut().remove(&object);
    let connections = st.listened.borrow_mut().remove(&object);
    disconnect(e, connections.unwrap_or_default());
    let owners = e.extension::<RowOwners>();
    let mut shared = owners.shared.borrow_mut();
    if let Some(of) = shared.get_mut(&object) {
        of.retain(|(o, _)| *o != owner);
        if of.is_empty() {
            shared.remove(&object);
        }
    }
}

/// Whether the control's model brings what shows its rows.
fn brought(k: &ListKind, e: &Engine, owner: ObjectId) -> bool {
    (k.state)(e, owner).is_some_and(|s| s.brought.get())
}

/// Whether the control's rows are those of its `delegateModel`.
fn shares_rows(k: &ListKind, e: &Engine, owner: ObjectId) -> bool {
    (k.state)(e, owner).is_some_and(|s| s.list_rows.borrow().is_some())
}

/// `object` is the delegate of a row of `owner`, whoever made it. False
/// if that was known.
fn own_row(e: &Engine, k: &'static ListKind, owner: ObjectId, object: ObjectId) -> bool {
    e.extension::<RowOwners>()
        .of
        .borrow_mut()
        .insert(object, (owner, k))
        .is_none()
}

fn disown_row(e: &Engine, object: ObjectId) {
    e.extension::<RowOwners>().of.borrow_mut().remove(&object);
}

fn own_place(e: &Engine, object: ObjectId) -> OwnPlace {
    if !is_item(e, object) {
        return [None; 2];
    }
    PLACE.map(|p| (!e.is_bound(object, p)).then(|| e.untrack(|| num(e, object, p))))
}

/// A click on a delegate picks its row, and, where the type says so, the
/// pointer over it highlights the row. With `outlives`, the row may be there
/// after the control.
fn listen_to_row(
    e: &Engine,
    k: &'static ListKind,
    owner: ObjectId,
    object: ObjectId,
    outlives: bool,
) -> RowConnections {
    type Heard = Box<dyn Fn(&Engine, &[Value])>;
    let connect = |signal: &str, heard: Heard| {
        let connected = if outlives {
            let signal = e.signal_index(object, signal);
            signal.and_then(|s| e.connect_to(object, s, owner, heard))
        } else {
            e.connect_by_name(object, signal, heard)
        };
        match connected {
            Ok(c) => Some(c),
            Err(err) => {
                check(e, "delegate", Err(err));
                None
            }
        }
    };
    let mut connections = RowConnections::default();
    if is_a::<AbstractButton>(e, object) {
        let clicked = move |e: &Engine, _: &[Value]| {
            if let Some(row) = row_of(k, e, owner, object) {
                (k.pick)(e, owner, row);
            }
        };
        connections[0] = connect("clicked", Box::new(clicked));
    }
    if k.hover_highlights && is_a::<Control>(e, object) {
        let hovered = move |e: &Engine, _: &[Value]| {
            let over = e.untrack(|| flag(e, object, Control::HOVERED.index));
            if over
                && is_open(k, e, owner)
                && let Some(row) = row_of(k, e, owner, object)
            {
                highlight(k, e, owner, row, true);
            }
        };
        connections[1] = connect("hoveredChanged", Box::new(hovered));
    }
    connections
}

/// Where a row is among the rows of its control.
pub(crate) struct RowPlace {
    /// From 1.
    pub place: usize,
    pub of: usize,
    /// The row is the control's current one.
    pub picked: bool,
}

/// What `delegate` tells an assistive technology of its place, when it is
/// a row of a combo box or a search field. Read inside an effect, it
/// follows the rows and the current index.
pub(crate) fn place_of_row(engine: &Engine, delegate: ObjectId) -> Option<RowPlace> {
    let owners = engine.extension::<RowOwners>();
    let own = owners.of.borrow().get(&delegate).copied();
    let (owner, k) = own.or_else(|| shown_by(engine, &owners, delegate))?;
    if !engine.is_alive(owner) {
        return None;
    }
    depend_on_rows(k, engine, owner);
    depend_on_views(k, engine, owner);
    let of = engine.read(owner, k.count).to_number() as usize;
    let current = engine.read(owner, k.current_index).to_number() as i32;
    let row = row_of(k, engine, owner, delegate)?;
    Some(RowPlace {
        place: row as usize + 1,
        of,
        picked: row == current,
    })
}

/// Another list may show a row.
fn depend_on_views(k: &ListKind, engine: &Engine, owner: ObjectId) {
    if let Some(n) = (k.state)(engine, owner).and_then(|s| s.views.node.get()) {
        engine.graph().get(n);
    }
}

/// A delegate of a control's own `delegateModel` that reads `DelegateModel.`
/// is told its row at once, and follows it after. The model has no entries
/// to tell it from: the control says what its rows are.
pub(crate) fn register(engine: &Engine) {
    engine.on_attached_created_of::<DelegateModelAttached>(|e, item, att| {
        let own = e.extension::<RowOwners>().of.borrow().get(&item).copied();
        let Some((owner, k)) = own else {
            return true;
        };
        let told = e.effect_in(att, move |e| {
            if !e.is_alive(owner) || !e.is_alive(item) {
                return;
            }
            let Some(st) = (k.state)(e, owner) else {
                return;
            };
            let Some(dm) = st.own_model.get() else {
                return;
            };
            depend_on_views(k, e, owner);
            // Those of a content item that is no view.
            if let Some(delegates) = st.delegates() {
                delegates.track(e);
            }
            let row = row_of(k, e, owner, item);
            tell_driven_place(e, att, dm, row.map(|r| r as usize));
        });
        check(e, "DelegateModel", told.map(drop));
        true
    });
}

/// The control whose popup shows `delegate`, one of a model's own objects:
/// it is no row of a control while a list elsewhere shows it. Tracked: it
/// moves from one to the other.
fn shown_by(engine: &Engine, owners: &RowOwners, delegate: ObjectId) -> Option<RowOwner> {
    // Asked first: an item may be there before it is a row of anything, and
    // is put into the popup when it becomes one.
    let mut at = engine.visual_parent(delegate);
    let shared = owners.shared.borrow().get(&delegate).cloned()?;
    let mut inside = Vec::new();
    while let Some(item) = at {
        inside.push(item);
        at = engine.visual_parent(item);
    }
    shared.into_iter().find(|(owner, k)| {
        engine.is_alive(*owner)
            && content_of(k, engine, *owner).is_some_and(|c| inside.contains(&c))
    })
}

fn row_of(k: &ListKind, engine: &Engine, owner: ObjectId, delegate: ObjectId) -> Option<i32> {
    let st = (k.state)(engine, owner)?;
    let rows = st.shown_rows();
    // The view that shows the row, wherever it is. A row being made has
    // none yet: one of the popup's lists makes it.
    let shower = rows
        .as_ref()
        .and_then(|r| r.delegate_shower(engine, delegate));
    let views = shower.filter(|v| is_a::<ItemView>(engine, *v));
    let lists = list_of(k, engine, owner);
    let inner = st.inner_lists.borrow().clone();
    // Tracked: a delegate the view's pool gives another row tells that
    // row's place.
    let mut views = views.into_iter().chain(lists).chain(inner);
    let row_in = |view: ObjectId| {
        let at = view_row_of(engine, view, delegate)?;
        // A model between has them in an order of its own.
        let own = rows.as_ref().and_then(|r| engine.row_shown(view, &**r, at));
        Some(own.unwrap_or(at))
    };
    if let Some(at) = views.find_map(row_in) {
        return Some(at as i32);
    }
    let delegates = st.delegates()?;
    let at = delegates.objects().iter().position(|o| *o == delegate)?;
    Some(at as i32)
}

/// Makes the delegates when the popup is first opened: a control whose
/// popup is never opened has none.
fn ensure_delegates(k: &'static ListKind, engine: &Engine, owner: ObjectId) {
    let Some(st) = (k.state)(engine, owner) else {
        return;
    };
    if st.delegates.borrow().is_some() {
        return;
    }
    st.opened.set(true);
    let host = Rc::new(Host { owner, kind: k });
    let delegates = Delegates::new(owner, host, RemovalOrder::FirstToLast);
    // A content item that is no view shows every row once the list that
    // showed them goes: a Ljós choice, as Qt shows none there.
    delegates.set_takes_freed(true);
    *st.delegates.borrow_mut() = Some(delegates);
    if let Some(p) = popup_of(k, engine, owner) {
        // The popup is a list of rows, not a dialog.
        check(engine, "popup", popup::set_role(engine, p, Role::List));
    }
    resource(k, engine, owner, &st);
    let followed = follow_views(k, engine, owner, &st);
    check(engine, "delegateModel", followed);
}

/// Makes the delegates again, of the delegate and the rows there are now:
/// a view in the popup does, of what `delegateModel` is given here, and
/// without one the control does.
fn resource(k: &'static ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    // A model that brings what shows its rows is given to the views as it
    // is, and the control's own `DelegateModel` has none.
    let brought = st.brought.get();
    let component = engine
        .untrack(|| object(engine, owner, k.delegate))
        .filter(|_| !brought);
    if brought {
        engine.untrack(|| name_delegate_model(k, engine, owner, st));
    }
    let rows = st.list_rows.borrow().clone();
    if let Some(rows) = rows {
        let model = st.model().filter(|_| !brought);
        let same = match (rows.model(), &model) {
            (Some(a), Some(b)) => std::ptr::addr_eq(Rc::as_ptr(&a), Rc::as_ptr(b)),
            (None, None) => true,
            _ => false,
        };
        // The model counts its rows from the start, and has their delegate
        // once the popup was opened or a view elsewhere shows them: a
        // control without either makes none.
        let shown = component.filter(|_| st.opened.get() || st.offered.get());
        engine.untrack(|| {
            // The popup's delegates let go of the rows first and take the
            // new delegate: the rows' reset would otherwise make them all
            // once more of the old one, before they are made of the new.
            if let Some(d) = st.delegates().filter(|_| !brought) {
                d.set_source(engine, None, component);
            }
            rows.set_component(engine, shown);
            if !same {
                rows.set_model(engine, model);
            }
            if !brought {
                describe_delegate_model(k, engine, owner, st, component);
                name_delegate_model(k, engine, owner, st);
            }
        });
    }
    if !st.lent()
        && let Some(popup) = popup_of(k, engine, owner)
    {
        // Lent no more, now that a list in it has the model it is to show.
        lend_rows(k, engine, owner, popup, st);
    }
    let Some(delegates) = st.delegates() else {
        return;
    };
    look_for_lists(k, engine, owner, st);
    st.rows_due.set(false);
    let in_view = shown_in_list(k, engine, owner, st);
    // The rows of `delegateModel`, so that a row is one object wherever
    // it is shown.
    let model = st
        .shown_rows()
        .or_else(|| st.model())
        .filter(|_| !in_view && content_of(k, engine, owner).is_some());
    engine.untrack(|| delegates.set_source(engine, model, component));
}

/// Has `delegateModel` read the model that has the objects of the rows: the
/// application's, or the one the control made.
fn name_delegate_model(k: &ListKind, engine: &Engine, owner: ObjectId, st: &ListState) {
    let model = if st.brought.get() {
        engine.read(owner, k.model)
    } else {
        st.own_model.get().map_or(Value::Null, Value::Object)
    };
    if !engine.read(owner, k.delegate_model).change_equals(&model) {
        let named = set_computed(engine, owner, k.delegate_model, model);
        check(engine, "delegateModel", named);
    }
}

/// What QML reads of the control's own `DelegateModel`: the control's
/// model and delegate.
fn describe_delegate_model(
    k: &ListKind,
    engine: &Engine,
    owner: ObjectId,
    st: &ListState,
    component: Option<ObjectId>,
) {
    let Some(dm) = st.own_model.get() else {
        return;
    };
    let model = engine.read(owner, k.model);
    let delegate = component.map_or(Value::Null, Value::Object);
    for (prop, now) in [
        (DelegateModel::MODEL.index, model),
        (DelegateModel::DELEGATE.index, delegate),
    ] {
        if !engine.read(dm, prop).change_equals(&now) {
            check(engine, "delegateModel", set_computed(engine, dm, prop, now));
        }
    }
}

/// Makes the `DelegateModel` that `delegateModel` reads. The control says
/// what its rows and its delegate are; the model tells it of every
/// delegate a view makes.
pub(crate) fn make_delegate_model(
    k: &'static ListKind,
    engine: &Engine,
    owner: ObjectId,
) -> Result<(), EngineError> {
    let Some(st) = (k.state)(engine, owner) else {
        return Ok(());
    };
    let model = engine.create_native_incomplete(DelegateModel::default(), Some(owner))?;
    let rows = drive_delegate_model(engine, model);
    engine.complete(model)?;
    if let Some(rows) = &rows {
        rows.listen_to_delegates(Rc::new(move |e: &Engine, news| {
            let st = (k.state)(e, owner);
            match *news {
                // Before the delegate's bindings run, so that a row knows
                // whose it is when it is first asked.
                DelegateNews::Allocated(object) if e.is_alive(owner) => {
                    own_row(e, k, owner, object);
                }
                DelegateNews::Made(object) if e.is_alive(owner) => {
                    // A delegate a view uses again for another row is
                    // listened to already.
                    let known = |s: &ListState| s.own_places.borrow().contains_key(&object);
                    if let Some(s) = st.filter(|s| !known(s)) {
                        let own = own_place(e, object);
                        s.own_places.borrow_mut().insert(object, own);
                        listen_to_row(e, k, owner, object, false);
                    }
                }
                DelegateNews::Gone(object) => {
                    if let Some(s) = st {
                        s.own_places.borrow_mut().remove(&object);
                    }
                    disown_row(e, object);
                }
                DelegateNews::Views(view) if e.is_alive(owner) => match st {
                    Some(s) if s.opened.get() => s.view_moved(e, owner, view),
                    Some(s) => offer_rows(k, e, owner, &s, view),
                    None => {}
                },
                _ => {}
            }
        }));
    }
    if let Some(rows) = &rows {
        rows.name(owner, k.name);
    }
    *st.list_rows.borrow_mut() = rows;
    st.own_model.set(Some(model));
    set_computed(engine, owner, k.delegate_model, Value::Object(model))
}
