//! State few programs come to have, made when one does.
//!
//! An engine has one of each of its parts whatever the program does, and on
//! a device each byte of them is one less for the program. A part that stays
//! empty in most programs is held by a [`Rarely`], one word until it is
//! needed.

use alloc::boxed::Box;
use core::cell::OnceCell;

use ljos_runtime::runtime_work;

/// A `T` that is made the first time something is put in it. What only asks
/// uses [`Rarely::get`], and takes `None` for an empty one.
pub(crate) struct Rarely<T>(OnceCell<Box<T>>);

impl<T> Default for Rarely<T> {
    fn default() -> Self {
        Self(OnceCell::new())
    }
}

impl<T: Default> Rarely<T> {
    pub(crate) fn get(&self) -> Option<&T> {
        self.0.get().map(|made| &**made)
    }

    /// The state, made now if it was not. It is a part of the engine, so its
    /// memory is the runtime's, whoever's work asks for it.
    pub(crate) fn made(&self) -> &T {
        self.0.get_or_init(|| runtime_work(Box::default))
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::Rarely;

    #[test]
    fn it_is_one_word_until_something_is_put_in_it() {
        let held: Rarely<Cell<[u64; 8]>> = Rarely::default();
        assert_eq!(size_of_val(&held), size_of::<usize>());
        assert!(held.get().is_none());

        held.made().set([7; 8]);
        assert_eq!(held.get().map(Cell::get), Some([7; 8]));
        assert_eq!(held.made().get(), [7; 8], "it is made once");
    }
}
