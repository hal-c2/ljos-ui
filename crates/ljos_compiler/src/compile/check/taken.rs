//! Which types were found to go where which are wanted, and the pairs being
//! compared.

use std::collections::HashMap;

use super::ty::Ty;

/// The type wanted, the type given, and whether variance is held to.
pub(super) type Pair = (Ty, Ty, bool);

/// What is known of a pair.
#[derive(Clone, Copy)]
enum Known {
    UnderWay,
    Taken,
    Refused,
}

/// The pairs `Checker::takes_in` compared.
///
/// One met while it is compared is taken as taken: a type that refers to
/// itself goes where another does if nothing in it says otherwise. What was
/// taken on the word of a pair that is then refused was not found out, and
/// is forgotten with it.
#[derive(Default)]
pub(super) struct Taken {
    known: HashMap<Pair, Known>,
    /// The pairs being compared while type parameters stand for something,
    /// each in the one before it. What is found of them is not kept.
    put: Vec<Pair>,
    /// The pairs found to be taken while another is under way, in order.
    found: Vec<Pair>,
    /// How many times a pair under way was taken as taken.
    leaned: usize,
    /// How many pairs are under way.
    depth: usize,
}

/// Where the comparing of a pair began.
#[derive(Clone, Copy)]
pub(super) struct Begun {
    found: usize,
    leaned: usize,
}

impl Taken {
    /// Whether `pair` is taken, where that is known or it is under way;
    /// `kept` where no type parameter stands for something.
    pub(super) fn known(&mut self, pair: Pair, kept: bool) -> Option<bool> {
        if !kept {
            let under_way = self.put.contains(&pair);
            self.leaned += usize::from(under_way);
            return under_way.then_some(true);
        }
        match self.known.get(&pair)? {
            Known::UnderWay => {
                self.leaned += 1;
                Some(true)
            }
            Known::Taken => Some(true),
            Known::Refused => Some(false),
        }
    }

    pub(super) fn begin(&mut self, pair: Pair, kept: bool) -> Begun {
        if kept {
            self.known.insert(pair, Known::UnderWay);
        } else {
            self.put.push(pair);
        }
        self.depth += 1;
        Begun {
            found: self.found.len(),
            leaned: self.leaned,
        }
    }

    /// Ends the comparing of `pair`, which `taken` says goes.
    pub(super) fn end(&mut self, pair: Pair, kept: bool, begun: Begun, taken: bool) {
        self.depth -= 1;
        if !taken && self.leaned > begun.leaned {
            for found in self.found.drain(begun.found..) {
                self.known.remove(&found);
            }
        }
        if !kept {
            self.put.pop();
        } else if taken {
            self.known.insert(pair, Known::Taken);
            self.found.push(pair);
        } else {
            self.known.insert(pair, Known::Refused);
        }
        if self.depth == 0 {
            self.found.clear();
        }
    }

    /// Forgets all that was found.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Pair = (Ty::NUMBER, Ty::STRING, true);
    const B: Pair = (Ty::STRING, Ty::NUMBER, true);
    const C: Pair = (Ty::BOOLEAN, Ty::NUMBER, true);

    /// `a` has a `b`, which has an `a`, and a member that does not go: the
    /// `b` was taken on the word of the `a`.
    #[test]
    fn what_was_taken_on_the_word_of_a_refused_pair_is_not_known() {
        let mut taken = Taken::default();
        let a = taken.begin(A, true);
        let b = taken.begin(B, true);
        assert_eq!(taken.known(A, true), Some(true));
        taken.end(B, true, b, true);
        assert_eq!(taken.known(B, true), Some(true));
        taken.end(A, true, a, false);
        assert_eq!(taken.known(A, true), Some(false));
        assert_eq!(taken.known(B, true), None);
    }

    /// What leaned on nothing under way is known whatever comes of it.
    #[test]
    fn what_was_found_out_is_kept() {
        let mut taken = Taken::default();
        let a = taken.begin(A, true);
        let b = taken.begin(B, true);
        taken.end(B, true, b, true);
        taken.end(A, true, a, false);
        assert_eq!(taken.known(B, true), Some(true));
    }

    /// With type parameters put, a pair is known only while it is under
    /// way.
    #[test]
    fn what_type_parameters_stand_for_is_not_kept() {
        let mut taken = Taken::default();
        let a = taken.begin(A, false);
        assert_eq!(taken.known(A, false), Some(true));
        let c = taken.begin(C, true);
        assert_eq!(taken.known(A, false), Some(true));
        taken.end(C, true, c, true);
        taken.end(A, false, a, false);
        assert_eq!(taken.known(A, false), None);
        assert_eq!(taken.known(C, true), None);
    }
}
