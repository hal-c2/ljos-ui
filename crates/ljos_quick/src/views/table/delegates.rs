//! The delegates of a table's cells, by cell.
//!
//! Most models have data, and the view makes a delegate for each cell of
//! it. A `DelegateModel` and an `ObjectModel` bring what shows their rows
//! ([`DelegateSource`](ljos_engine::DelegateSource)): the table shows
//! those objects in one column, by the model's rows and not by its own
//! [`Cells`]. Such an object is in one place, so another view may show the
//! row this table has; the table leaves it there and lays the row out by
//! its size, as Qt 6.12 does.

use std::rc::Rc;

use ljos_engine::{Engine, Made, ObjectId, Urgency, ViewDelegates};

use super::Cells;

#[derive(Clone)]
pub(crate) struct CellDelegates {
    pub(super) all: ViewDelegates,
    pub(super) cells: Rc<Cells>,
    /// The model brings its rows' objects.
    pub(super) brought: bool,
}

impl CellDelegates {
    /// The row of the delegates' model that cell `cell` shows.
    fn row_at(&self, cell: usize) -> usize {
        if self.brought {
            self.cells.logical_row(cell)
        } else {
            cell
        }
    }

    /// The cell that shows row `row` of the delegates' model.
    pub(crate) fn cell_at(&self, row: usize) -> usize {
        if self.brought {
            self.cells.visual_row(row)
        } else {
            row
        }
    }

    fn shows(&self, e: &Engine, object: ObjectId) -> bool {
        !self.brought || self.all.shows(e, object)
    }

    /// The delegate of a cell, made now if there is none.
    pub(crate) fn request(&self, e: &Engine, cell: usize) -> Option<(ObjectId, Made)> {
        self.all.request(e, self.row_at(cell), Urgency::Now)
    }

    /// The delegate this view shows a cell with, when it has one.
    pub(crate) fn object_at(&self, e: &Engine, cell: usize) -> Option<ObjectId> {
        let object = self.all.object_at(self.row_at(cell))?;
        self.shows(e, object).then_some(object)
    }

    /// The object a cell is as large as: its delegate, or the one another
    /// view shows its row with.
    pub(crate) fn sized_at(&self, e: &Engine, cell: usize) -> Option<ObjectId> {
        let row = self.row_at(cell);
        let own = self.all.object_at(row);
        own.or_else(|| self.brought.then(|| self.all.shared_at(e, row))?)
    }

    /// The cell `object` is the delegate of here.
    pub(crate) fn index_of(&self, e: &Engine, object: ObjectId) -> Option<usize> {
        let row = self.all.index_of(object)?;
        self.shows(e, object).then(|| self.cell_at(row))
    }

    /// The cells with a delegate this view shows, in no order.
    pub(crate) fn live(&self, e: &Engine) -> Vec<(usize, ObjectId)> {
        let mut live = self.held();
        live.retain(|(_, o)| self.shows(e, *o));
        live
    }

    /// The cells with a delegate, one that another view took and shows
    /// now included: that is still to be given back.
    pub(crate) fn held(&self) -> Vec<(usize, ObjectId)> {
        let mut held = self.all.live();
        for (row, _) in &mut held {
            *row = self.cell_at(*row);
        }
        held
    }

    /// [`ViewDelegates::release`].
    pub(crate) fn release(&self, e: &Engine, object: ObjectId, reuse: bool) -> bool {
        self.all.release(e, object, reuse)
    }
}
