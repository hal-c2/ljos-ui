//! A route tree, and the route a location matches in it.

use crate::location::Location;
use crate::pattern::{Pattern, PatternError};

/// A route of a [`Table`], by the order it was added in.
pub type RouteId = usize;

#[derive(Clone, Debug)]
struct Entry {
    parent: Option<RouteId>,
    /// As the route wrote it.
    own: String,
    /// From the root.
    pattern: Pattern,
    depth: usize,
}

/// A tree of routes: each a path below its parent's.
#[derive(Clone, Debug, Default)]
pub struct Table {
    entries: Vec<Entry>,
}

/// The route a location matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    /// From the outermost route to the one matched: the page of each is
    /// shown in the outlet of the one before.
    pub chain: Vec<RouteId>,
    /// Every parameter of the path, decoded, in its order.
    pub params: Vec<(String, String)>,
}

impl Table {
    /// No routes.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a route with its own `path` below `parent` (`None`: at the
    /// top), giving its id.
    ///
    /// # Errors
    /// A path that is not a pattern, or one below a `*`.
    ///
    /// # Panics
    /// A `parent` that was not added.
    pub fn add(&mut self, parent: Option<RouteId>, path: &str) -> Result<RouteId, PatternError> {
        let (pattern, depth) = match parent {
            Some(p) => (
                self.entries[p].pattern.join(path)?,
                self.entries[p].depth + 1,
            ),
            None => (Pattern::parse(path)?, 0),
        };
        self.entries.push(Entry {
            parent,
            own: path.to_owned(),
            pattern,
            depth,
        });
        Ok(self.entries.len() - 1)
    }

    /// How many routes it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// A route's path from the root.
    #[must_use]
    pub fn pattern(&self, id: RouteId) -> &Pattern {
        &self.entries[id].pattern
    }

    /// A route's own path, as written.
    #[must_use]
    pub fn own_path(&self, id: RouteId) -> &str {
        &self.entries[id].own
    }

    /// The route a route is below.
    #[must_use]
    pub fn parent(&self, id: RouteId) -> Option<RouteId> {
        self.entries[id].parent
    }

    /// How many routes it is below.
    #[must_use]
    pub fn depth(&self, id: RouteId) -> usize {
        self.entries[id].depth
    }

    /// The routes that match `location`, the most specific: one without
    /// a `*` over one with, then segment by segment a literal over a
    /// parameter over a `*`. Where two patterns are the same (a layout and
    /// its index route), the deeper one, and then the one added first.
    #[must_use]
    pub fn find(&self, location: &Location) -> Option<Match> {
        let segments = location.segments();
        let mut best: Option<(RouteId, Vec<(String, String)>)> = None;
        for (id, e) in self.entries.iter().enumerate() {
            let Some(params) = e.pattern.matches(&segments) else {
                continue;
            };
            let better = match &best {
                None => true,
                Some((b, _)) => {
                    let (mine, theirs) = (e.pattern.rank(), self.entries[*b].pattern.rank());
                    mine > theirs || mine == theirs && e.depth > self.entries[*b].depth
                }
            };
            if better {
                best = Some((id, params));
            }
        }
        let (id, params) = best?;
        let mut chain = vec![id];
        let mut at = id;
        while let Some(p) = self.entries[at].parent {
            chain.push(p);
            at = p;
        }
        chain.reverse();
        Some(Match { chain, params })
    }

    /// The patterns of every route, in the order they were added: what a
    /// checker or a tool lists.
    pub fn patterns(&self) -> impl Iterator<Item = &Pattern> {
        self.entries.iter().map(|e| &e.pattern)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tree of `features/navigation/router.feature`.
    fn table() -> Table {
        let mut t = Table::new();
        t.add(None, "/").unwrap();
        let users = t.add(None, "/users").unwrap();
        t.add(Some(users), "").unwrap();
        t.add(Some(users), ":id").unwrap();
        t.add(None, "/files/*").unwrap();
        t.add(None, "*").unwrap();
        t
    }

    fn find(t: &Table, l: &str) -> Option<Match> {
        t.find(&Location::parse(l))
    }

    #[test]
    fn the_root_is_its_own_route() {
        assert_eq!(find(&table(), "/").unwrap().chain, [0]);
    }

    #[test]
    fn a_layout_shows_its_index_or_its_child() {
        let t = table();
        assert_eq!(find(&t, "/users").unwrap().chain, [1, 2]);
        let m = find(&t, "/users/42").unwrap();
        assert_eq!(m.chain, [1, 3]);
        assert_eq!(m.params, [("id".into(), "42".into())]);
    }

    #[test]
    fn a_splat_takes_the_rest_and_the_catch_all_what_is_left() {
        let t = table();
        let m = find(&t, "/files/a/b.txt").unwrap();
        assert_eq!(m.chain, [4]);
        assert_eq!(m.params, [("splat".into(), "a/b.txt".into())]);
        assert_eq!(find(&t, "/nowhere/at/all").unwrap().chain, [5]);
        assert_eq!(find(&t, "/users/1/more").unwrap().chain, [5]);
    }

    #[test]
    fn a_literal_wins_over_a_parameter() {
        let mut t = Table::new();
        let a = t.add(None, "/users/:id").unwrap();
        let b = t.add(None, "/users/new").unwrap();
        assert_eq!(find(&t, "/users/new").unwrap().chain, [b]);
        assert_eq!(find(&t, "/users/old").unwrap().chain, [a]);
    }

    #[test]
    fn nothing_matches_without_a_catch_all() {
        let mut t = Table::new();
        t.add(None, "/").unwrap();
        assert_eq!(find(&t, "/x"), None);
    }

    #[test]
    fn lists_patterns_from_the_root() {
        let t = table();
        let all: Vec<String> = t.patterns().map(ToString::to_string).collect();
        assert_eq!(
            all,
            ["/", "/users", "/users", "/users/:id", "/files/*", "/*"]
        );
        assert_eq!(t.own_path(3), ":id");
        assert_eq!(t.parent(3), Some(1));
        assert_eq!(t.depth(3), 1);
    }
}
