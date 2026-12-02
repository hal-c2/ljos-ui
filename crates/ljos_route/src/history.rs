//! The locations a router went through, and where Back goes.

/// A router's history: the locations it went through and the one it is
/// at. Going somewhere new drops the ones gone back from, as a browser
/// does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    entries: Vec<String>,
    at: usize,
}

impl History {
    /// A history that starts at `location`.
    #[must_use]
    pub fn new(location: impl Into<String>) -> Self {
        Self {
            entries: vec![location.into()],
            at: 0,
        }
    }

    /// Where it is.
    #[must_use]
    pub fn current(&self) -> &str {
        &self.entries[self.at]
    }

    /// Goes to `location`, after the one it is at.
    pub fn push(&mut self, location: impl Into<String>) {
        self.entries.truncate(self.at + 1);
        self.entries.push(location.into());
        self.at += 1;
    }

    /// Puts `location` where the one it is at was.
    pub fn replace(&mut self, location: impl Into<String>) {
        self.entries[self.at] = location.into();
    }

    /// Whether there is a location before this one.
    #[must_use]
    pub fn can_go_back(&self) -> bool {
        self.at > 0
    }

    /// The location Back goes to, without going.
    #[must_use]
    pub fn previous(&self) -> Option<&str> {
        self.at.checked_sub(1).map(|i| self.entries[i].as_str())
    }

    /// Goes back one, giving where it is then; `None` at the first.
    pub fn back(&mut self) -> Option<&str> {
        self.at = self.at.checked_sub(1)?;
        Some(&self.entries[self.at])
    }

    /// Every location, the first first.
    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// The index of where it is in [`History::entries`].
    #[must_use]
    pub fn index(&self) -> usize {
        self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_goes_through_what_was_pushed() {
        let mut h = History::new("/");
        assert!(!h.can_go_back());
        h.push("/a");
        h.push("/b");
        assert_eq!(h.previous(), Some("/a"));
        assert_eq!(h.back(), Some("/a"));
        assert_eq!(h.back(), Some("/"));
        assert_eq!(h.back(), None);
        assert_eq!(h.current(), "/");
    }

    #[test]
    fn going_somewhere_drops_what_was_gone_back_from() {
        let mut h = History::new("/");
        h.push("/a");
        h.back();
        h.push("/c");
        assert_eq!(h.entries(), ["/", "/c"]);
        assert_eq!(h.index(), 1);
    }

    #[test]
    fn replace_leaves_nothing_to_go_back_to() {
        let mut h = History::new("/");
        h.replace("/about");
        assert!(!h.can_go_back());
        assert_eq!(h.current(), "/about");
    }
}
