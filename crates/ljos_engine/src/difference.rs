//! How one list of objects differs from another, as the one run that has
//! to change. A list that follows another (a control's `contentChildren`
//! its content item's `children`) is changed by it where it is, so that a
//! child that comes or goes costs what it is and not what the list is.

use alloc::vec::Vec;

use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::value::Value;

/// `gone` entries from `at` on make room for `put`. Everything before and
/// after them is the same in both lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference<T = ObjectId> {
    pub at: usize,
    pub gone: usize,
    pub put: Vec<T>,
}

impl<T: PartialEq> Difference<T> {
    /// What to change in `now` for it to be `want`, or `None` when they are
    /// the same. Only the entries that change are collected.
    pub fn between(
        mut now: impl DoubleEndedIterator<Item = T> + Clone,
        mut want: impl DoubleEndedIterator<Item = T> + Clone,
    ) -> Option<Self> {
        let mut at = 0;
        loop {
            let ahead = (now.clone(), want.clone());
            match (now.next(), want.next()) {
                (None, None) => return None,
                (Some(a), Some(b)) if a == b => at += 1,
                _ => {
                    (now, want) = ahead;
                    break;
                }
            }
        }
        loop {
            let ahead = (now.clone(), want.clone());
            match (now.next_back(), want.next_back()) {
                (Some(a), Some(b)) if a == b => {}
                _ => {
                    (now, want) = ahead;
                    break;
                }
            }
        }
        Some(Self {
            at,
            gone: now.count(),
            put: want.collect(),
        })
    }
}

impl<T> Difference<T> {
    /// The places from which on, and before which, an entry may have
    /// another index than it had, in the list as it is after the change.
    pub fn renumbered(&self, len: usize) -> core::ops::Range<usize> {
        let end = if self.gone == self.put.len() {
            self.at + self.gone
        } else {
            len
        };
        self.at.min(len)..end.min(len)
    }
}

impl Engine {
    /// What to change in the list property `prop` of `obj` for it to hold
    /// `want`, or `None` when it does. Not tracked, and it writes nothing:
    /// [`Engine::list_splice`] does, once the caller has let go of what
    /// `want` borrows, since handlers of the change may need that.
    pub fn list_difference(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        want: impl DoubleEndedIterator<Item = ObjectId> + Clone,
    ) -> Option<Difference> {
        let now = self.untrack(|| self.read(obj, prop));
        let now = match &now {
            Value::List(l) => l.as_slice(),
            _ => &[],
        };
        let Difference { at, gone, put } =
            Difference::between(now.iter().map(Value::as_object), want.map(Some))?;
        Some(Difference {
            at,
            gone,
            put: put.into_iter().flatten().collect(),
        })
    }

    /// Makes a change [`Engine::list_difference`] found, without the
    /// property's hooks. The list is changed where it is, in one change. It
    /// takes the objects [`Engine::list_push`] takes, and none of them when
    /// it is refused one.
    pub fn list_splice(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        change: &Difference,
    ) -> Result<(), EngineError> {
        let mut put = Vec::with_capacity(change.put.len());
        for item in &change.put {
            put.extend(self.list_entry_put(obj, prop, "insert", *item)?);
        }
        self.list_edit(obj, prop, &|items| {
            let from = change.at.min(items.len());
            let to = from.saturating_add(change.gone).min(items.len());
            items.splice(from..to, put.iter().cloned());
        })
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    fn between(now: &[i32], want: &[i32]) -> Option<(usize, usize, Vec<i32>)> {
        let d = Difference::between(now.iter().copied(), want.iter().copied())?;
        let mut made = now.to_vec();
        made.splice(d.at..d.at + d.gone, d.put.iter().copied());
        assert_eq!(made, want, "the change makes the one of the other");
        Some((d.at, d.gone, d.put))
    }

    #[test]
    fn a_difference_is_only_the_run_that_changes() {
        assert_eq!(between(&[], &[]), None);
        assert_eq!(between(&[1, 2, 3], &[1, 2, 3]), None);
        assert_eq!(between(&[1, 2], &[1, 2, 3]), Some((2, 0, vec![3])));
        assert_eq!(between(&[1, 3], &[1, 2, 3]), Some((1, 0, vec![2])));
        assert_eq!(between(&[1, 2, 3], &[2, 3]), Some((0, 1, vec![])));
        assert_eq!(between(&[1, 2, 3], &[]), Some((0, 3, vec![])));
        assert_eq!(
            between(&[1, 2, 3, 4], &[1, 3, 2, 4]),
            Some((1, 2, vec![3, 2]))
        );
        // An entry that is there twice is matched from one end only.
        assert_eq!(between(&[1, 1], &[1]), Some((1, 1, vec![])));
        assert_eq!(between(&[1, 2, 1], &[1]), Some((1, 2, vec![])));
    }

    /// Every list of up to four entries out of three.
    fn small_lists() -> Vec<Vec<i32>> {
        let mut lists = vec![vec![]];
        let mut from = 0;
        for _ in 0..4 {
            let to = lists.len();
            for i in from..to {
                for entry in 1..=3 {
                    let mut longer = lists[i].clone();
                    longer.push(entry);
                    lists.push(longer);
                }
            }
            from = to;
        }
        lists
    }

    #[test]
    fn a_difference_makes_any_small_list_of_any_other() {
        let lists = small_lists();
        assert_eq!(lists.len(), 1 + 3 + 9 + 27 + 81);
        for now in &lists {
            for want in &lists {
                assert_eq!(between(now, want).is_none(), now == want);
            }
        }
    }

    #[test]
    fn the_places_after_a_change_that_keeps_the_length_keep_their_index() {
        let renumbered = |now: &[i32], want: &[i32]| {
            Difference::between(now.iter().copied(), want.iter().copied())
                .expect("they differ")
                .renumbered(want.len())
        };
        assert_eq!(renumbered(&[1, 2, 3, 4], &[1, 3, 2, 4]), 1..3);
        assert_eq!(renumbered(&[1, 2, 3], &[1, 3]), 1..2);
        assert_eq!(renumbered(&[1, 2], &[1, 2, 3]), 2..3);
        assert_eq!(renumbered(&[1, 2], &[1]), 1..1);
    }

    /// The entries before and after the run may be filtered, as a control
    /// filters out what is not alive.
    #[test]
    fn a_filtered_list_compares_by_what_it_lets_through() {
        let odd = [1, 2, 3, 4, 5];
        let odd = odd.iter().copied().filter(|n| n % 2 == 1);
        assert_eq!(
            Difference::between([1, 3, 5].into_iter(), odd.clone()),
            None
        );
        let d = Difference::between([1, 5].into_iter(), odd).expect("they differ");
        assert_eq!((d.at, d.gone, d.put), (1, 0, vec![3]));
    }
}
