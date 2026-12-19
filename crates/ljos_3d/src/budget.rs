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

/// How many times their bytes a file's pictures may decode to. A
/// photograph decodes to ten to thirty times its PNG or JPEG, a flat map
/// to hundreds, and deflate cannot pass about a thousand; 256 leaves room
/// for flat maps among photographs. Pictures are held to a budget of
/// their own: one measured against the file's geometry would refuse
/// ordinary textured models.
pub(crate) const PIXEL_FACTOR: usize = 256;

/// What any file's pictures may decode to however small it is: one
/// picture of the largest size a reader takes (`gltf::MAX_IMAGE_SIDE`),
/// so that no picture a file may have is refused for the file's size.
pub(crate) const PIXEL_FLOOR: usize = 256 << 20;

/// What a file read so far has grown to, against what it may.
#[derive(Debug)]
pub(crate) struct Budget {
    factor: usize,
    floor: usize,
    input: usize,
    spent: usize,
}

impl Budget {
    /// The budget of a file of `input` bytes, counting the files it named
    /// that were read beside it.
    pub(crate) fn for_input(input: usize) -> Self {
        Budget {
            factor: FACTOR,
            floor: FLOOR,
            input,
            spent: 0,
        }
    }

    /// The budget of the pictures of a file of `input` bytes.
    pub(crate) fn for_pixels(input: usize) -> Self {
        Budget {
            factor: PIXEL_FACTOR,
            floor: PIXEL_FLOOR,
            input,
            spent: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn of(limit: usize) -> Self {
        Budget {
            factor: 1,
            floor: limit,
            input: 0,
            spent: 0,
        }
    }

    pub(crate) fn limit(&self) -> usize {
        self.input.saturating_mul(self.factor).max(self.floor)
    }

    /// Counts `bytes` more of input, read after the budget was made: a
    /// picture fetched beside the file widens what its pictures may hold.
    pub(crate) fn widen(&mut self, bytes: usize) {
        self.input = self.input.saturating_add(bytes);
    }

    /// Counts `cost` bytes if they fit. Nothing is counted when they do
    /// not: a part left out costs nothing, and a smaller one after it may
    /// still fit.
    pub(crate) fn take(&mut self, cost: usize) -> bool {
        match self.spent.checked_add(cost) {
            Some(total) if total <= self.limit() => {
                self.spent = total;
                true
            }
            _ => false,
        }
    }
}

/// What a budget left out, told as one warning when the file is read: a
/// file that names one large thing a thousand times gets one line, not a
/// thousand.
#[derive(Debug, Default)]
pub(crate) struct LeftOut {
    first: Option<String>,
    more: usize,
}

impl LeftOut {
    pub(crate) fn add(&mut self, what: String) {
        match self.first {
            None => self.first = Some(what),
            Some(_) => self.more += 1,
        }
    }

    /// The warning, `why` after its colon; None when nothing was left out.
    pub(crate) fn warning(&mut self, why: &str) -> Option<String> {
        let first = self.first.take()?;
        let more = std::mem::take(&mut self.more);
        let and = match more {
            0 => String::new(),
            1 => ", and 1 more part after it,".to_owned(),
            n => format!(", and {n} more parts after it,"),
        };
        let verb = if more == 0 { "is" } else { "are" };
        Some(format!("{first}{and} {verb} left out: {why}"))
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

    #[test]
    fn pictures_have_a_floor_and_factor_of_their_own_and_widen_with_what_is_fetched() {
        let mut b = Budget::for_pixels(10);
        assert_eq!(b.limit(), PIXEL_FLOOR);
        b.widen(PIXEL_FLOOR);
        assert_eq!(b.limit(), (PIXEL_FLOOR + 10) * PIXEL_FACTOR);
        b.widen(usize::MAX);
        assert_eq!(b.limit(), usize::MAX, "saturates rather than wraps");
    }

    #[test]
    fn what_is_left_out_is_one_warning_naming_the_first() {
        let mut l = LeftOut::default();
        assert_eq!(l.warning("why"), None);
        l.add("a".to_owned());
        assert_eq!(l.warning("why").unwrap(), "a is left out: why");
        for what in ["a", "b", "c"] {
            l.add(what.to_owned());
        }
        assert_eq!(
            l.warning("why").unwrap(),
            "a, and 2 more parts after it, are left out: why"
        );
    }
}
