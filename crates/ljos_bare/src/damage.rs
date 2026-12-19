//! Which lines of the display changed since the last frame.
//!
//! A panel on SPI or a parallel bus takes whole lines; sending only the
//! lines that changed is what makes a frame cheap, where the bus, not the
//! drawing, is the slow part. The set is a few line ranges in a fixed
//! array, so marking damage never allocates.

use crate::seams::Band;

/// The most separate ranges kept. Past it the two closest merge: a frame
/// sends a few lines more instead of the set growing.
const RANGES: usize = 8;

/// Damaged lines, as ranges kept sorted and apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineDamage {
    /// `(top, end)` pairs, end exclusive; only the first `len` are used.
    ranges: [(u16, u16); RANGES],
    len: usize,
}

impl LineDamage {
    pub const fn new() -> Self {
        Self {
            ranges: [(0, 0); RANGES],
            len: 0,
        }
    }

    /// Marks `rows` lines from `top` damaged.
    pub fn add(&mut self, top: u16, rows: u16) {
        if rows == 0 {
            return;
        }
        let end = top.saturating_add(rows);
        let mut top = top;
        let mut end = end;
        // Take in every range that touches the new one, then put the
        // union back in order.
        let mut kept = [(0u16, 0u16); RANGES];
        let mut n = 0;
        for &(t, e) in &self.ranges[..self.len] {
            if e < top || t > end {
                kept[n] = (t, e);
                n += 1;
            } else {
                top = top.min(t);
                end = end.max(e);
            }
        }
        let at = kept[..n].iter().position(|&(t, _)| t > top).unwrap_or(n);
        if n == RANGES {
            // Full: merge the new range into its nearest neighbour.
            let (before, after) = (at.checked_sub(1), (at < n).then_some(at));
            let gap = |i: usize| {
                let (t, e) = kept[i];
                if t > end {
                    t - end
                } else {
                    top.saturating_sub(e)
                }
            };
            let into = match (before, after) {
                (Some(b), Some(a)) if gap(a) < gap(b) => a,
                (Some(b), _) => b,
                (None, Some(a)) => a,
                (None, None) => unreachable!("n == RANGES > 0"),
            };
            kept[into] = (kept[into].0.min(top), kept[into].1.max(end));
            self.ranges = kept;
            self.len = n;
            self.settle();
            return;
        }
        kept.copy_within(at..n, at + 1);
        kept[at] = (top, end);
        self.ranges = kept;
        self.len = n + 1;
    }

    /// After a merge the grown range may touch its neighbours.
    fn settle(&mut self) {
        let mut i = 0;
        while i + 1 < self.len {
            if self.ranges[i].1 >= self.ranges[i + 1].0 {
                self.ranges[i].1 = self.ranges[i].1.max(self.ranges[i + 1].1);
                self.ranges.copy_within(i + 2..self.len, i + 1);
                self.len -= 1;
            } else {
                i += 1;
            }
        }
    }

    /// Marks every line of a display `height` lines tall.
    pub fn add_all(&mut self, height: u16) {
        self.add(0, height);
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// The damaged ranges, top to bottom, as `(top, end)` with `end`
    /// exclusive.
    pub fn ranges(&self) -> &[(u16, u16)] {
        &self.ranges[..self.len]
    }

    /// How many lines are damaged.
    pub fn lines(&self) -> u32 {
        self.ranges().iter().map(|&(t, e)| u32::from(e - t)).sum()
    }

    /// The damaged lines of a display `height` lines tall, cut into bands
    /// of at most `rows` lines: what a buffer of `rows` lines draws and
    /// sends one at a time.
    pub fn bands(&self, height: u16, rows: u16) -> Bands<'_> {
        Bands {
            ranges: self.ranges(),
            height,
            rows: rows.max(1),
            next: None,
        }
    }
}

/// The bands of [`LineDamage::bands`].
#[derive(Clone, Debug)]
pub struct Bands<'a> {
    ranges: &'a [(u16, u16)],
    height: u16,
    rows: u16,
    /// Where the range being cut has got to, and its end.
    next: Option<(u16, u16)>,
}

impl Iterator for Bands<'_> {
    type Item = Band;

    fn next(&mut self) -> Option<Band> {
        loop {
            if let Some((top, end)) = self.next {
                let end = end.min(self.height);
                if top < end {
                    let rows = (end - top).min(self.rows);
                    self.next = Some((top + rows, end));
                    return Some(Band { top, rows });
                }
                self.next = None;
            }
            let (&first, rest) = self.ranges.split_first()?;
            self.ranges = rest;
            self.next = Some(first);
        }
    }
}
