//! Room for lists that grow one entry at a time and are then kept.
//!
//! A `Vec` makes room for four entries at its first and doubles when it is
//! full. A program that keeps thousands of short lists for as long as it
//! runs (an object's children, a scope's nodes, who read a property) keeps
//! most of that room empty: on a watch whose heap is its whole memory, tens
//! of kilobytes for each kind of list (#1585). Without the standard library
//! [`push`] and [`more`] make room for one entry at a time while a list is
//! short and for a quarter more once it is long, so at most a fifth of it is
//! ever spare and a push is still a constant number of moves on average.
//! With it they do what `Vec` does: a desktop has the memory, and its
//! allocations are counted (the allocation budget).

use alloc::vec::Vec;

use smallvec::{Array, SmallVec};

/// How many entries a full list of `len` makes room for, where room is
/// scarce.
const fn sparing(len: usize) -> usize {
    if len < 8 { 1 } else { len / 4 }
}

/// How many entries a full list of `len` makes room for.
pub const fn more(len: usize) -> usize {
    if cfg!(feature = "std") {
        if len < 4 { 4 - len } else { len }
    } else {
        sparing(len)
    }
}

/// `list.push(item)`, with room made by [`more`] when it is full.
pub fn push<T>(list: &mut Vec<T>, item: T) {
    if list.len() == list.capacity() {
        list.reserve_exact(more(list.len()));
    }
    list.push(item);
}

/// [`push`] for a list whose first entries are kept in place.
pub fn push_small<A: Array>(list: &mut SmallVec<A>, item: A::Item) {
    if list.len() == list.capacity() {
        list.reserve_exact(more(list.len()));
    }
    list.push(item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_a_fifth_of_a_list_is_spare_and_a_push_moves_few_entries() {
        let (mut room, mut moved) = (0, 0);
        for len in 0..10_000 {
            if len == room {
                moved += len;
                room += sparing(len);
            }
            let spare = room - (len + 1);
            assert!(spare * 5 <= room, "{spare} of {room} spare");
        }
        assert!(moved <= 6 * 10_000, "{moved} moves");
    }

    #[test]
    fn a_list_pushed_onto_holds_what_was_pushed() {
        let mut list = Vec::new();
        for i in 0..100 {
            push(&mut list, i);
        }
        assert!(list.iter().copied().eq(0..100));
        let mut small: SmallVec<[u32; 2]> = SmallVec::new();
        for i in 0..100 {
            push_small(&mut small, i);
        }
        assert!(small.iter().copied().eq(0..100));
    }
}
