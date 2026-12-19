//! State the runtime keeps for itself, whoever's work changes it.
//!
//! What a change to it allocates is the runtime's
//! ([`ljos_runtime::RuntimeWork`]): a host counts the app's work in an App
//! scope, and the timers a handler arms or the calls it queues are the
//! runtime's machinery all the same (`ljos_runtime::counting_alloc` has the
//! rule).

use core::cell::{BorrowError, BorrowMutError, Ref, RefCell, RefMut};
use core::ops::{Deref, DerefMut};

use ljos_runtime::RuntimeWork;

/// A `RefCell` whose mutable borrows are the runtime's own work.
#[derive(Debug, Default)]
pub(crate) struct RuntimeOwned<T>(RefCell<T>);

impl<T> RuntimeOwned<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(RefCell::new(value))
    }

    pub(crate) fn borrow(&self) -> Ref<'_, T> {
        self.0.borrow()
    }

    pub(crate) fn try_borrow(&self) -> Result<Ref<'_, T>, BorrowError> {
        self.0.try_borrow()
    }

    pub(crate) fn borrow_mut(&self) -> RuntimeRefMut<'_, T> {
        RuntimeRefMut {
            inner: self.0.borrow_mut(),
            _work: RuntimeWork::begin(),
        }
    }

    pub(crate) fn try_borrow_mut(&self) -> Result<RuntimeRefMut<'_, T>, BorrowMutError> {
        Ok(RuntimeRefMut {
            inner: self.0.try_borrow_mut()?,
            _work: RuntimeWork::begin(),
        })
    }
}

/// A mutable borrow of [`RuntimeOwned`] state: what is allocated while it
/// lives is the runtime's.
pub(crate) struct RuntimeRefMut<'a, T> {
    inner: RefMut<'a, T>,
    _work: RuntimeWork,
}

impl<T> Deref for RuntimeRefMut<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inner
    }
}

impl<T> DerefMut for RuntimeRefMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}
