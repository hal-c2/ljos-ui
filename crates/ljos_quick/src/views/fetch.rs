//! Asking a model for more rows when a view reaches its end.
//!
//! A pass that reaches the last row asks the model whether it has more
//! (`can_fetch_more`) and, after the pass, has it read them
//! (`fetch_more`). The call waits for the pass to end because a model may
//! insert its rows at once, and rows that change under a pass would be
//! laid out half old and half new. It is a due-now timer, so it runs on
//! the engine's next turn of timers. The passes before it runs ask
//! nothing more of the model: one call for however many passes reached
//! the end.
//!
//! A model that has its rows from another (`rows_from`), as a
//! `SortFilterProxyModel` has, may show none of those a page brought, and
//! then has nothing to tell its views. So a view at the end of one also
//! hears of the rows the model behind it reads, and looks again whether it
//! is still at the end. (Qt 6.12.1 does not, and stops there.)

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use ljos_engine::{Engine, ItemModel, ModelChange, ObjectId, models_read};

/// A view that asks its model for more: what it shows, and how it is laid
/// out again.
pub(crate) trait Reads: 'static {
    fn of(e: &Engine, view: ObjectId) -> Option<Rc<Self>>;
    fn read_on(&self) -> &End;
    /// The model whose last row is the end of the view.
    fn reads(&self) -> Option<Rc<dyn ItemModel>>;
    /// Has the view lay its rows out, and so ask again if it is at its end.
    fn look_again(&self, e: &Engine, view: ObjectId);
}

/// What a view keeps of its end.
#[derive(Default)]
pub(crate) struct End {
    /// The last pass reached the last row.
    reached: Cell<bool>,
    /// A call is on the way.
    asked: Cell<bool>,
    behind: RefCell<Option<Heard>>,
}

/// The view's place among the listeners of the model that does the
/// reading, behind the one the view shows.
struct Heard {
    model: Weak<dyn ItemModel>,
    id: u64,
}

impl Drop for Heard {
    fn drop(&mut self) {
        if let Some(m) = self.model.upgrade() {
            m.unsubscribe(self.id);
        }
    }
}

/// A pass has laid the rows of `view` out, the last of them too when
/// `at_end`: the model reads more soon, unless it has none or was asked
/// already.
pub(crate) fn laid_out<V: Reads>(e: &Engine, view: ObjectId, st: &V, at_end: bool) {
    let end = st.read_on();
    end.reached.set(at_end);
    if !at_end {
        return;
    }
    let Some(model) = st.reads() else {
        return;
    };
    hear::<V>(view, end, &model);
    if end.asked.get() || !model.can_fetch_more() {
        return;
    }
    end.asked.set(true);
    let asked: Vec<_> = models_read(model).collect();
    e.call_at(e.now(), move |e| {
        let Some(st) = V::of(e, view).filter(|_| e.is_alive(view)) else {
            return;
        };
        st.read_on().asked.set(false);
        let Some(model) = st.reads() else {
            return;
        };
        // Another model, or another one behind it, has not said that its
        // end was reached. The passes that asked nothing because of this
        // call may have reached it.
        let now: Vec<_> = models_read(model.clone()).collect();
        let same =
            now.len() == asked.len() && now.iter().zip(&asked).all(|(a, b)| Rc::ptr_eq(a, b));
        if !same {
            st.look_again(e, view);
        } else if model.can_fetch_more() {
            model.fetch_more(e);
        }
    });
}

/// Hears of the rows read behind `model`, once for a model.
fn hear<V: Reads>(view: ObjectId, end: &End, model: &Rc<dyn ItemModel>) {
    let source = models_read(model.clone()).last();
    let source = source.filter(|s| !Rc::ptr_eq(s, model));
    let now = source.as_ref().map(Rc::downgrade);
    let same = match (&*end.behind.borrow(), &now) {
        (Some(heard), Some(now)) => heard.model.ptr_eq(now),
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    let heard = source.zip(now).map(|(source, model)| Heard {
        id: source.subscribe(Rc::new(move |e: &Engine, change: &ModelChange| {
            if matches!(change, ModelChange::RowsInserted { .. })
                && let Some(st) = V::of(e, view).filter(|_| e.is_alive(view))
                && st.read_on().reached.get()
            {
                st.look_again(e, view);
            }
        })),
        model,
    });
    // Let go outside the borrow: the model may have more to drop.
    let before = end.behind.replace(heard);
    drop(before);
}
