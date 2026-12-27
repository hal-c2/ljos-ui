//! Two lists of [`Change`]s made one after the other, as one list.

use crate::{Change, splice};

/// The changes that make of `source` in one step what `first` and then
/// `second` make of it, where `second` is of the text `first` made. Both are
/// in order and do not overlap, and so are the changes given back: each of
/// `first` as it was, but where one of `second` touches it the two are one.
///
/// ```
/// # use ljos_edit::{Change, compose, splice};
/// let change = |range, text: &str| Change { range, replacement: text.to_owned() };
/// let source = "width: 1; height: 2";
/// let first = [change(7..8, "100")];
/// let second = [change(20..21, "20")];
/// let both = compose(source, &first, &second);
/// assert_eq!(splice(source, &both), "width: 100; height: 20");
/// assert_eq!(both[1].range, 18..19);
/// ```
#[must_use]
pub fn compose(source: &str, first: &[Change], second: &[Change]) -> Vec<Change> {
    let text = splice(source, first);
    // Where what each of `first` wrote is in the text it made.
    let mut written = Vec::with_capacity(first.len());
    let mut end_in_source = 0;
    let mut end_in_text = 0;
    for change in first {
        let start = end_in_text + (change.range.start - end_in_source);
        let end = start + change.replacement.len();
        written.push(start..end);
        end_in_source = change.range.end;
        end_in_text = end;
    }

    let mut composed = Vec::with_capacity(first.len() + second.len());
    let (mut a, mut b) = (0, 0);
    while a < first.len() || b < second.len() {
        // The run of changes, of both lists, that touch one another.
        let (from_a, from_b) = (a, b);
        let start = match (written.get(a), second.get(b)) {
            (Some(one), Some(other)) => one.start.min(other.range.start),
            (Some(one), None) => one.start,
            (None, Some(other)) => other.range.start,
            (None, None) => break,
        };
        let mut end = start;
        loop {
            if let Some(range) = written.get(a).filter(|range| range.start <= end) {
                end = end.max(range.end);
                a += 1;
            } else if let Some(change) = second.get(b).filter(|c| c.range.start <= end) {
                end = end.max(change.range.end);
                b += 1;
            } else {
                break;
            }
        }
        if from_b == b {
            composed.extend_from_slice(&first[from_a..a]);
            continue;
        }
        // Outside what `first` wrote the text is the source's, so an offset
        // there is as far from the change before it in both.
        let in_source = |at: usize, before: usize| match before {
            0 => at,
            n => first[n - 1].range.end + (at - written[n - 1].end),
        };
        let range = in_source(start, from_a)..in_source(end, a);
        let inside: Vec<Change> = second[from_b..b]
            .iter()
            .map(|change| Change {
                range: change.range.start - start..change.range.end - start,
                replacement: change.replacement.clone(),
            })
            .collect();
        composed.push(Change {
            range,
            replacement: splice(&text[start..end], &inside),
        });
    }
    composed
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use proptest::prelude::*;

    use super::*;

    fn change(range: Range<usize>, text: &str) -> Change {
        Change {
            range,
            replacement: text.to_owned(),
        }
    }

    #[test]
    fn a_change_of_text_the_first_left_alone_is_one_of_its_own() {
        let source = "Rectangle { color: Map.red; id: a }";
        let first = [change(0..9, "Rect"), change(12..17, "fill")];
        let text = splice(source, &first);
        let at = text.find("Map").unwrap();
        let both = compose(source, &first, &[change(at..at + 3, "MapItem")]);
        assert_eq!(
            both,
            [
                change(0..9, "Rect"),
                change(12..17, "fill"),
                change(19..22, "MapItem")
            ]
        );
    }

    #[test]
    fn a_change_inside_what_the_first_wrote_is_part_of_it() {
        let source = "a(old)b";
        let first = [change(2..5, "x Map y")];
        let both = compose(source, &first, &[change(4..7, "Own")]);
        assert_eq!(both, [change(2..5, "x Own y")]);
    }

    #[test]
    fn a_change_at_the_end_of_what_the_first_wrote_is_part_of_it() {
        let source = "import QtQuick\nItem { }";
        let first = [change(0..14, "import Ljos.Ui")];
        let both = compose(source, &first, &[change(14..14, "; import B")]);
        assert_eq!(both, [change(0..14, "import Ljos.Ui; import B")]);
    }

    #[test]
    fn a_change_over_two_of_the_first_makes_the_three_one() {
        let source = "0123456789";
        let first = [change(2..3, "aa"), change(6..7, "bb")];
        // `01aa345bb789`, of which `a345b` is replaced.
        let both = compose(source, &first, &[change(3..8, "-")]);
        assert_eq!(both, [change(2..7, "a-b")]);
    }

    /// Changes of a text `len` long, in order and not overlapping.
    fn changes(len: usize) -> impl Strategy<Value = Vec<Change>> {
        proptest::collection::vec((0..=len, 0..4_usize, "[A-Z]{0,3}"), 0..6).prop_map(
            move |mut of| {
                of.sort_by_key(|(at, _, _)| *at);
                let mut end = 0;
                let mut out: Vec<Change> = Vec::new();
                for (at, taken, text) in of {
                    let start = at.max(end);
                    end = (start + taken).min(len);
                    out.push(Change {
                        range: start..end,
                        replacement: text,
                    });
                }
                out
            },
        )
    }

    proptest! {
        #[test]
        fn one_step_makes_what_the_two_make(
            (source, first, second) in "[a-z]{0,24}"
                .prop_flat_map(|source| {
                    let len = source.len();
                    (Just(source), changes(len))
                })
                .prop_flat_map(|(source, first)| {
                    let len = splice(&source, &first).len();
                    (Just(source), Just(first), changes(len))
                })
        ) {
            let both = compose(&source, &first, &second);
            prop_assert_eq!(
                splice(&source, &both),
                splice(&splice(&source, &first), &second)
            );
            for pair in both.windows(2) {
                prop_assert!(pair[0].range.end <= pair[1].range.start);
            }
        }
    }
}
