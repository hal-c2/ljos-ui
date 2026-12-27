//! Items a control replaced: views in them get no more of the rows a
//! model shares among its views (a `DelegateModel`'s, an `ObjectModel`'s).
//!
//! Such a row is one object in one place, and the last view to ask for it
//! has it. A control given another item for one of its parts takes the old
//! one out of its place, but the old one is as alive as before when the
//! application holds it, or until the turn ends when nothing does: a list
//! in it would go on asking, and take the rows out of what replaced it.
//! The control says so here ([`Engine::put_out_of_use`]), and the views
//! ask before they ask their model.

use alloc::rc::{Rc, Weak};
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::collections::HashMap;
use crate::delegate_row::{DelegateRow, RowFollowers};
use crate::engine::Engine;
use crate::ids::ObjectId;
use crate::model::ItemModel;

/// How an item put out of use comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutOfUse {
    /// By getting a visual parent: it is taken out of the one it has, and
    /// any other place will do.
    UntilPlaced,
    /// Only by [`Engine::put_in_use`]: an item whose visual parent says
    /// nothing of its use, as a popup's.
    UntilPutBack,
}

/// The items out of use. Most applications have none, and then this is not
/// made and every question is one look for it.
///
/// Who follows a delegate's row is kept with them: as rare, and the record
/// every engine has does not grow for it.
#[derive(Default)]
pub(crate) struct OutOfUseItems {
    items: RefCell<HashMap<ObjectId, OutOfUse>>,
    pub(crate) rows: RowFollowers,
}

impl OutOfUseItems {
    pub(crate) fn forget(&self, gone: &[ObjectId]) {
        self.rows.forget(gone);
        let mut items = self.items.borrow_mut();
        if items.is_empty() {
            return;
        }
        for o in gone {
            items.remove(o);
        }
    }
}

/// The delegates of a view, as what puts the view in and out of use sees
/// them.
pub(crate) trait RowsView {
    /// Lets go of every row, as if the view had none.
    fn let_go_all(self: Rc<Self>, engine: &Engine);
    /// The view is in use again: it asks for the rows it was refused.
    fn back_in_use(self: Rc<Self>, engine: &Engine);
    /// The row `object` is the delegate of here.
    fn row_of(&self, engine: &Engine, object: ObjectId) -> Option<DelegateRow>;
}

/// A view that has a model: the model, and the view's delegates.
pub(crate) struct ShownBy {
    pub(crate) model: Weak<dyn ItemModel>,
    pub(crate) rows: Weak<dyn RowsView>,
}

impl Engine {
    /// `item` was replaced where it was used: the views in it are given
    /// no more rows that a model shares among its views. They keep what
    /// they have until another view asks for it.
    pub fn put_out_of_use(&self, item: ObjectId, until: OutOfUse) {
        if self.is_alive(item) {
            let items = self.inner.out_of_use.made();
            items.items.borrow_mut().insert(item, until);
        }
    }

    /// `item` is used again: the views in it ask for the rows they were
    /// refused. Nothing for an item that was in use.
    pub fn put_in_use(&self, item: ObjectId) {
        let items = self.inner.out_of_use.get();
        if items.is_some_and(|i| i.items.borrow_mut().remove(&item).is_some()) {
            self.back_in_use(item);
        }
    }

    /// Has the views in `item` that are in use ask for the rows they were
    /// refused.
    fn back_in_use(&self, item: ObjectId) {
        let mut views: Vec<ObjectId> = {
            let shown = self.inner.shown.0.borrow();
            let inside = |v: &ObjectId| self.is_inside(*v, item);
            shown.keys().copied().filter(inside).collect()
        };
        // The same order in every run: the first to ask has the rows.
        views.sort_unstable();
        for view in views {
            if self.in_use(view)
                && let Some(rows) = self.rows_view(view)
            {
                rows.back_in_use(self);
            }
        }
    }

    /// `item`, which was out of use itself or in an item that is, got
    /// another visual parent, or none.
    pub(crate) fn moved_out_of_use(&self, item: ObjectId, parent: Option<ObjectId>) {
        let items = self.inner.out_of_use.get();
        let own = items.and_then(|i| i.items.borrow().get(&item).copied());
        match (own, parent) {
            (Some(OutOfUse::UntilPlaced), Some(_)) => self.put_in_use(item),
            (Some(_), _) => {}
            // Taken out of what was replaced, it is in use as little as
            // before, until it is put somewhere that is.
            (None, None) => self.put_out_of_use(item, OutOfUse::UntilPlaced),
            (None, Some(_)) => self.back_in_use(item),
        }
    }

    /// Whether `view` or an item it is in was put out of use.
    pub(crate) fn is_out_of_use(&self, view: ObjectId) -> bool {
        let Some(items) = self.inner.out_of_use.get() else {
            return false;
        };
        let items = items.items.borrow();
        if items.is_empty() {
            return false;
        }
        let store = self.inner.store.borrow();
        let mut at = Some(view);
        while let Some(o) = at {
            if items.contains_key(&o) {
                return true;
            }
            at = store.objects.get(o).and_then(|h| h.visual_parent);
        }
        false
    }

    /// Those of `items` that are out of use.
    pub(crate) fn out_of_use_among(&self, items: &[ObjectId]) -> Vec<ObjectId> {
        let out = self.inner.out_of_use.get();
        if out.is_none_or(|out| out.items.borrow().is_empty()) {
            return Vec::new();
        }
        let items = items.iter().copied();
        items.filter(|i| self.is_out_of_use(*i)).collect()
    }

    /// Whether `view` may have rows a model shares among its views: not
    /// on its way out, nor in an item that was replaced.
    pub(crate) fn in_use(&self, view: ObjectId) -> bool {
        !self.is_going(view) && !self.is_out_of_use(view)
    }

    /// Whether `view` is `item` or somewhere in it.
    fn is_inside(&self, view: ObjectId, item: ObjectId) -> bool {
        let store = self.inner.store.borrow();
        let mut at = Some(view);
        while let Some(o) = at {
            if o == item {
                return true;
            }
            at = store.objects.get(o).and_then(|h| h.visual_parent);
        }
        false
    }

    /// Has each of `views` that is not in use let go of its rows.
    pub(crate) fn recall_rows(&self, mut views: Vec<ObjectId>) {
        views.sort_unstable();
        views.dedup();
        for view in views {
            if !self.in_use(view)
                && let Some(rows) = self.rows_view(view)
            {
                rows.let_go_all(self);
            }
        }
    }

    pub(crate) fn rows_view(&self, view: ObjectId) -> Option<Rc<dyn RowsView>> {
        self.inner.shown.0.borrow().get(&view)?.rows.upgrade()
    }
}
