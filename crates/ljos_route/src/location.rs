//! A location: a path and its search, as a router keeps it.

use crate::encode::{decode, decode_query, encode_query};

/// Where a router is: a path, its search (the part after `?`) and the
/// part after `#`, which a router keeps and does not match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Location {
    /// From `/`, escaped as it was written; never empty, and with no `/`
    /// at its end unless it is the root.
    pub path: String,
    /// The search's names and values, decoded, in their order.
    pub search: Vec<(String, String)>,
    /// After `#`, as written; `None` when there is no `#`.
    pub hash: Option<String>,
}

impl Location {
    /// Reads a location as `navigate` takes it: `/users/7?tab=posts`. A
    /// path with no `/` at its start is read from the root.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        let (rest, hash) = match s.split_once('#') {
            Some((r, h)) => (r, Some(h.to_owned())),
            None => (s, None),
        };
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        Self {
            path: normal_path(path),
            search: parse_query(query),
            hash,
        }
    }

    /// The path's segments, decoded: what a pattern matches.
    #[must_use]
    pub fn segments(&self) -> Vec<String> {
        self.path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(decode)
            .collect()
    }

    /// The search as it is written after `?`, empty when there is none.
    #[must_use]
    pub fn query(&self) -> String {
        encode_query(self.search.iter().map(|(n, v)| (n.as_str(), v.as_str())))
    }
}

impl std::fmt::Display for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.path)?;
        if !self.search.is_empty() {
            write!(f, "?{}", self.query())?;
        }
        if let Some(h) = &self.hash {
            write!(f, "#{h}")?;
        }
        Ok(())
    }
}

/// `path` from the root, its empty segments and closing `/` dropped.
fn normal_path(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    format!("/{}", parts.join("/"))
}

fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (n, v) = p.split_once('=').unwrap_or((p, ""));
            (decode_query(n), decode_query(v))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_path_its_search_and_hash() {
        let l = Location::parse("/users/7?tab=posts&q=a+b#top");
        assert_eq!(l.path, "/users/7");
        assert_eq!(
            l.search,
            [("tab".into(), "posts".into()), ("q".into(), "a b".into())]
        );
        assert_eq!(l.hash.as_deref(), Some("top"));
        assert_eq!(l.to_string(), "/users/7?tab=posts&q=a+b#top");
    }

    #[test]
    fn makes_a_path_whole() {
        assert_eq!(Location::parse("").path, "/");
        assert_eq!(Location::parse("users//7/").path, "/users/7");
        assert_eq!(Location::parse("/?").to_string(), "/");
    }

    #[test]
    fn writes_the_search_back_escaped() {
        let l = Location::parse("/login?next=%2Fsettings");
        assert_eq!(l.search, [("next".into(), "/settings".into())]);
        assert_eq!(l.to_string(), "/login?next=%2Fsettings");
    }

    #[test]
    fn decodes_segments() {
        assert_eq!(Location::parse("/a%20b/c").segments(), ["a b", "c"]);
    }
}
