//! What each file said when it was last compiled, as a BLAKE3 hash.
//!
//! An editor saves without changing anything, touches a file to change its
//! time, or writes a backup and renames it back. None of that is a change
//! to the application, and a file event says only that something happened
//! to a path. The fingerprint says whether it matters.

use std::collections::BTreeMap;

use ljos_ir::Dialect;

/// What a file is, as far as compiling it goes: its text, and the API its
/// extension says it is written in. A file renamed from `.qml` to `.ljos`
/// keeps its key and its text and is another file.
pub type Said<'a> = (Dialect, &'a str);

/// File key to its extension and the hash of its text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fingerprints {
    seen: BTreeMap<String, (Dialect, blake3::Hash)>,
}

fn print((dialect, text): Said<'_>) -> (Dialect, blake3::Hash) {
    (dialect, blake3::hash(text.as_bytes()))
}

impl Fingerprints {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `said` (None: the file is gone) is something else than
    /// what was recorded for `key`.
    #[must_use]
    pub fn differs(&self, key: &str, said: Option<Said<'_>>) -> bool {
        self.seen.get(key).copied() != said.map(print)
    }

    /// Takes `said` as what `key` says from now on.
    pub fn record(&mut self, key: &str, said: Option<Said<'_>>) {
        match said {
            Some(said) => {
                self.seen.insert(key.to_owned(), print(said));
            }
            None => {
                self.seen.remove(key);
            }
        }
    }

    /// Takes `files` as everything there is. True when that is something
    /// else than what was recorded: a file more, a file less, another text
    /// or another extension.
    pub fn replace<'a>(&mut self, files: impl Iterator<Item = (&'a str, Said<'a>)>) -> bool {
        let now: BTreeMap<String, (Dialect, blake3::Hash)> = files
            .map(|(key, said)| (key.to_owned(), print(said)))
            .collect();
        let changed = now != self.seen;
        self.seen = now;
        changed
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qml(text: &str) -> Said<'_> {
        (Dialect::Qml, text)
    }

    #[test]
    fn the_same_text_is_no_change() {
        let mut f = Fingerprints::new();
        assert!(f.differs("Main", Some(qml("Item {}"))));
        f.record("Main", Some(qml("Item {}")));
        assert!(!f.differs("Main", Some(qml("Item {}"))));
        assert!(f.differs("Main", Some(qml("Item { }"))));
    }

    #[test]
    fn the_same_text_under_the_other_extension_is_a_change() {
        let mut f = Fingerprints::new();
        f.record("Main", Some(qml("Item {}")));
        assert!(f.differs("Main", Some((Dialect::Ljos, "Item {}"))));
        assert!(f.replace([("Main", (Dialect::Ljos, "Item {}"))].into_iter()));
    }

    #[test]
    fn a_file_that_goes_or_comes_is_a_change() {
        let mut f = Fingerprints::new();
        assert!(!f.differs("Gone", None));
        f.record("Main", Some(qml("Item {}")));
        assert!(f.differs("Main", None));
        f.record("Main", None);
        assert!(f.is_empty());
        assert!(!f.differs("Main", None));
    }

    #[test]
    fn replacing_everything_says_whether_anything_differs() {
        let mut f = Fingerprints::new();
        assert!(f.replace([("A", qml("1")), ("B", qml("2"))].into_iter()));
        assert!(!f.replace([("B", qml("2")), ("A", qml("1"))].into_iter()));
        assert!(f.replace([("A", qml("1"))].into_iter()));
        assert_eq!(f.len(), 1);
        assert!(f.replace([("A", qml("one"))].into_iter()));
    }
}
