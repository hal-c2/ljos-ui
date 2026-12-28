//! Which row of a view an object shows, for what is attached to a delegate
//! or to anything written inside one and says where its row is.
//!
//! A view tells its delegates their row as `index`, and nobody else. What
//! asks here is told by the view when it asks ([`Engine::row_of_delegate`])
//! and again whenever its row is another ([`Engine::follow_row`]).

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use crate::collections::HashMap;
use crate::engine::Engine;
use crate::ids::ObjectId;

/// The row a view made a delegate for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegateRow {
    /// This row of the view's model.
    At(i32),
    /// The row left the model, which has this many rows before where it
    /// was. The delegate is on its way out.
    Left(i32),
    /// A row of a model that brings its delegates
    /// ([`DelegateSource::Component`](crate::DelegateSource::Component)),
    /// which says itself where it is.
    OfModel,
    /// A cell of a table, which has a row and a column.
    Cell,
}

type Follower = Rc<dyn Fn(&Engine, DelegateRow)>;

/// Who follows the row of a delegate, and the delegate that goes now.
#[derive(Default)]
pub(crate) struct RowFollowers {
    followers: RefCell<HashMap<ObjectId, Follower>>,
    /// The delegate whose `Component.onDestruction` runs: its view has
    /// taken it off its list by then.
    going: Cell<Option<(ObjectId, DelegateRow)>>,
}

impl RowFollowers {
    pub(crate) fn forget(&self, gone: &[ObjectId]) {
        let mut followers = self.followers.borrow_mut();
        if followers.is_empty() {
            return;
        }
        for o in gone {
            followers.remove(o);
        }
    }
}

impl Engine {
    /// `obj`, and what it was written inside of, from the inside out: the
    /// root of the component it is declared in, of the one that is
    /// declared in, and so on. Where it was declared counts, not what its
    /// parent is now.
    pub fn made_inside(&self, obj: ObjectId) -> Vec<ObjectId> {
        let mut roots = vec![obj];
        let mut next = self.context_of(obj);
        while let Some(ctx) = next {
            let Some((root, _, parent)) = self.context_use(ctx) else {
                break;
            };
            next = parent;
            if let Some(root) = root.filter(|r| !roots.contains(r)) {
                roots.push(root);
            }
        }
        roots
    }

    /// The row `object` is the delegate of. `None` for what is no view's
    /// delegate, a header and a row that is an object of the model's own
    /// ([`DelegateSource::Rows`](crate::DelegateSource::Rows)) among them.
    pub fn row_of_delegate(&self, object: ObjectId) -> Option<DelegateRow> {
        let going = self.inner.out_of_use.get().and_then(|o| o.rows.going.get());
        if let Some((_, row)) = going.filter(|(o, _)| *o == object) {
            return Some(row);
        }
        self.rows_view(self.owner(object)?)?.row_of(self, object)
    }

    /// Has `f` called with the row of the delegate `object` whenever it is
    /// another, together with the change of its `index`. Once the row left
    /// the model `index` stays -1, and `f` hears whenever another number of
    /// rows is before where it was. One at a time: `f` takes the place of
    /// the one before.
    pub fn follow_row(&self, object: ObjectId, f: impl Fn(&Engine, DelegateRow) + 'static) {
        if self.is_alive(object) {
            let rows = &self.inner.out_of_use.made().rows;
            rows.followers.borrow_mut().insert(object, Rc::new(f));
        }
    }

    /// Who follows the row of the delegate `of` gives, which is asked for
    /// only when anybody follows one.
    pub(crate) fn row_follower(&self, of: impl FnOnce() -> Option<ObjectId>) -> Option<Follower> {
        let followers = self.inner.out_of_use.get()?.rows.followers.borrow();
        if followers.is_empty() {
            return None;
        }
        followers.get(&of()?).cloned()
    }

    /// Whether anybody follows the row of the delegate `object`.
    pub(crate) fn row_is_followed(&self, object: ObjectId) -> bool {
        let made = self.inner.out_of_use.get();
        made.is_some_and(|o| o.rows.followers.borrow().contains_key(&object))
    }

    /// Runs the `Component.onDestruction` of `object`, the delegate of
    /// `row`, which is off its view's list.
    pub(crate) fn tell_row_goes(&self, object: ObjectId, row: DelegateRow) {
        let rows = &self.inner.out_of_use.made().rows;
        let before = rows.going.replace(Some((object, row)));
        self.tell_destruction(object, false);
        rows.going.set(before);
    }
}
