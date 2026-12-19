//! How much a model file may grow to once it is read.
//!
//! A file names its data by reference, so a few bytes of it can name the
//! same large buffer many times over. What a reader cannot refuse (glTF
//! lets any number of primitives share an accessor) it counts here, and it
//! leaves out what would pass the budget rather than hold it. A `Model`'s
//! or a `RuntimeLoader`'s source may be fetched, so the file may come from
//! anyone.

/// How many times its own size a file may grow to. Reading widens a file
/// by a small factor: a byte index becomes four, a normalised byte a float,
/// and every attribute is interleaved into one buffer. An exporter adds a
/// few repeats on top (the same geometry under two materials, an LOD).
/// Sixteen leaves room for all of that; a file that needs more is naming
/// its data over and over.
pub(crate) const FACTOR: usize = 16;

/// What any file may grow to however small it is, so that a short file
/// over a few large shared buffers (an instanced scene, many morph
/// weightings of one mesh) still loads. 64 MiB is a large model's worth of
/// vertices on a phone.
pub(crate) const FLOOR: usize = 64 << 20;

/// What a file read so far has grown to, against what it may.
#[derive(Debug)]
pub(crate) struct Budget {
    limit: usize,
    spent: usize,
}

impl Budget {
    /// The budget of a file of `input` bytes, counting the files it named
    /// that were read beside it.
    pub(crate) fn for_input(input: usize) -> Self {
        Self::of(input.saturating_mul(FACTOR).max(FLOOR))
    }

    pub(crate) fn of(limit: usize) -> Self {
        Budget { limit, spent: 0 }
    }

    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    /// Counts `cost` bytes if they fit. Nothing is counted when they do
    /// not: a part left out costs nothing, and a smaller one after it may
    /// still fit.
    pub(crate) fn take(&mut self, cost: usize) -> bool {
        match self.spent.checked_add(cost) {
            Some(total) if total <= self.limit => {
                self.spent = total;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_file_gets_the_floor_and_a_large_one_its_factor() {
        assert_eq!(Budget::for_input(10).limit(), FLOOR);
        assert_eq!(Budget::for_input(FLOOR).limit(), FLOOR * FACTOR);
        assert_eq!(Budget::for_input(usize::MAX).limit(), usize::MAX);
    }

    #[test]
    fn what_fits_exactly_is_taken_and_a_byte_more_is_not() {
        let mut b = Budget::of(100);
        assert!(b.take(60));
        assert!(!b.take(41), "past the limit");
        assert_eq!(b.spent, 60, "a refusal costs nothing");
        assert!(b.take(40));
        assert_eq!(b.spent, 100);
        assert!(!b.take(1));
        assert!(!b.take(usize::MAX), "an overflowing cost is refused");
    }
}
