//! A route's path: literal segments, `:name` and a closing `*`.

use crate::encode::{decode, encode_segment};

/// One segment of a [`Pattern`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Matches itself, compared decoded.
    Literal(String),
    /// `:name`: any one segment that is not empty.
    Param(String),
    /// `*`, last: the rest of the path, none of it too.
    Splat,
}

/// Why a path is not a pattern.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatternError {
    /// `*` before the end.
    #[error("\"{0}\": `*` can only end a path")]
    SplatNotLast(String),
    /// `:` with no name after it, or a name that is not one.
    #[error("\"{0}\": `:` needs a name of letters, digits and `_`")]
    BadName(String),
    /// The same parameter twice.
    #[error("\"{path}\": the parameter {name} is named twice")]
    Twice { path: String, name: String },
    /// A child of a route that ends in `*`.
    #[error("\"{0}\": nothing can follow a `*`")]
    AfterSplat(String),
}

/// Why a pattern cannot be filled from the parameters given.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FillError {
    /// The pattern names parameters that were not given (in its order),
    /// and was given ones it does not name.
    #[error("{}", fill_message(.pattern, .missing, .unknown))]
    Params {
        pattern: String,
        missing: Vec<String>,
        unknown: Vec<String>,
    },
    /// A `:name` given nothing: the path made would not match the pattern
    /// it came from, as a `:name` matches only a segment with something in
    /// it.
    #[error("\"{pattern}\" needs something in the parameter {name}")]
    Empty { pattern: String, name: String },
}

fn fill_message(pattern: &str, missing: &[String], unknown: &[String]) -> String {
    let mut out = format!("\"{pattern}\"");
    let list = |v: &[String]| v.join(", ");
    match (missing.len(), unknown.len()) {
        (0, 0) => out.push_str(" takes these parameters"),
        (m, 0) => out.push_str(&format!(
            " needs the parameter{} {}",
            plural(m),
            list(missing)
        )),
        (0, u) => out.push_str(&format!(" has no parameter{} {}", plural(u), list(unknown))),
        (m, u) => out.push_str(&format!(
            " needs the parameter{} {} and has no parameter{} {}",
            plural(m),
            list(missing),
            plural(u),
            list(unknown)
        )),
    }
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// A path a route answers to, from the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    segments: Vec<Segment>,
}

impl Pattern {
    /// The root: `/`.
    #[must_use]
    pub fn root() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// `path` read from the root, with or without its leading `/`.
    ///
    /// # Errors
    /// A `*` that does not end it, or a parameter with no name or the
    /// name of another.
    pub fn parse(path: &str) -> Result<Self, PatternError> {
        Self::root().join(path)
    }

    /// `path` read below this one: a child route's own path. One that
    /// starts with `/` is still read below, as a nested route's is.
    ///
    /// # Errors
    /// As [`Pattern::parse`], and anything below a `*`.
    pub fn join(&self, path: &str) -> Result<Self, PatternError> {
        let mut segments = self.segments.clone();
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if !parts.is_empty() && segments.last() == Some(&Segment::Splat) {
            return Err(PatternError::AfterSplat(path.to_owned()));
        }
        for (i, part) in parts.iter().enumerate() {
            let seg = if *part == "*" {
                if i + 1 != parts.len() {
                    return Err(PatternError::SplatNotLast(path.to_owned()));
                }
                // The rest a `*` matches is the parameter `splat`: with a
                // `:splat` above it, one name would hold two values, and
                // `fill` could give them only one.
                if segments
                    .iter()
                    .any(|s| matches!(s, Segment::Param(n) if n == crate::SPLAT))
                {
                    return Err(PatternError::Twice {
                        path: path.to_owned(),
                        name: crate::SPLAT.to_owned(),
                    });
                }
                Segment::Splat
            } else if let Some(name) = part.strip_prefix(':') {
                let ok = !name.is_empty()
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && !name.starts_with(|c: char| c.is_ascii_digit());
                if !ok {
                    return Err(PatternError::BadName(path.to_owned()));
                }
                if segments
                    .iter()
                    .any(|s| matches!(s, Segment::Param(n) if n == name))
                {
                    return Err(PatternError::Twice {
                        path: path.to_owned(),
                        name: name.to_owned(),
                    });
                }
                Segment::Param(name.to_owned())
            } else {
                Segment::Literal(decode(part))
            };
            segments.push(seg);
        }
        Ok(Self { segments })
    }

    /// Its segments, from the root.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The names of its parameters in order, [`crate::SPLAT`] for a `*`.
    pub fn params(&self) -> impl Iterator<Item = &str> {
        self.segments.iter().filter_map(|s| match s {
            Segment::Param(n) => Some(n.as_str()),
            Segment::Splat => Some(crate::SPLAT),
            Segment::Literal(_) => None,
        })
    }

    /// Whether it ends in `*`.
    #[must_use]
    pub fn has_splat(&self) -> bool {
        self.segments.last() == Some(&Segment::Splat)
    }

    /// The parameters a path's decoded segments give it, or `None` when it
    /// does not match all of them.
    #[must_use]
    pub fn matches(&self, segments: &[String]) -> Option<Vec<(String, String)>> {
        let mut params = Vec::new();
        for (i, seg) in self.segments.iter().enumerate() {
            match seg {
                Segment::Splat => {
                    params.push((crate::SPLAT.to_owned(), segments.get(i..)?.join("/")));
                    return Some(params);
                }
                Segment::Literal(l) => {
                    if segments.get(i)? != l {
                        return None;
                    }
                }
                Segment::Param(n) => {
                    let v = segments.get(i)?;
                    params.push((n.clone(), v.clone()));
                }
            }
        }
        (segments.len() == self.segments.len()).then_some(params)
    }

    /// How specific it is, to choose between patterns that match the same
    /// path: the one without a `*` first, then segment by segment a
    /// literal over a parameter over a `*`.
    pub(crate) fn rank(&self) -> (bool, Vec<u8>) {
        let scores = self
            .segments
            .iter()
            .map(|s| match s {
                Segment::Literal(_) => 3,
                Segment::Param(_) => 2,
                Segment::Splat => 1,
            })
            .collect();
        (!self.has_splat(), scores)
    }

    /// The path it names with these parameters, each escaped as one
    /// segment (a `*`'s rest keeps its `/`s).
    ///
    /// # Errors
    /// A parameter it names that is not given, or one given it does not
    /// name.
    pub fn fill<'a>(
        &self,
        params: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<String, FillError> {
        let given: Vec<(&str, &str)> = params.into_iter().collect();
        let names: Vec<&str> = self.params().collect();
        let missing: Vec<String> = names
            .iter()
            .filter(|n| **n != crate::SPLAT && !given.iter().any(|(g, _)| g == *n))
            .map(|n| (*n).to_owned())
            .collect();
        let unknown: Vec<String> = given
            .iter()
            .filter(|(g, _)| !names.contains(g))
            .map(|(g, _)| (*g).to_owned())
            .collect();
        if !missing.is_empty() || !unknown.is_empty() {
            return Err(FillError::Params {
                pattern: self.to_string(),
                missing,
                unknown,
            });
        }
        let value = |n: &str| given.iter().find(|(g, _)| *g == n).map_or("", |(_, v)| v);
        if let Some(Segment::Param(name)) = self
            .segments
            .iter()
            .find(|seg| matches!(seg, Segment::Param(n) if value(n).is_empty()))
        {
            return Err(FillError::Empty {
                pattern: self.to_string(),
                name: name.to_string(),
            });
        }
        let mut out = String::new();
        for seg in &self.segments {
            out.push('/');
            match seg {
                Segment::Literal(l) => out.push_str(&encode_segment(l)),
                Segment::Param(n) => out.push_str(&encode_segment(value(n))),
                Segment::Splat => {
                    let rest: Vec<String> = value(crate::SPLAT)
                        .split('/')
                        .filter(|s| !s.is_empty())
                        .map(encode_segment)
                        .collect();
                    out.push_str(&rest.join("/"));
                }
            }
        }
        // An empty rest leaves a `/` of its own behind.
        if out.len() > 1 && out.ends_with('/') {
            out.pop();
        }
        if out.is_empty() {
            out.push('/');
        }
        Ok(out)
    }
}

impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.segments.is_empty() {
            return f.write_str("/");
        }
        for seg in &self.segments {
            f.write_str("/")?;
            match seg {
                Segment::Literal(l) => f.write_str(&literal_text(l))?,
                Segment::Param(n) => write!(f, ":{n}")?,
                Segment::Splat => f.write_str("*")?,
            }
        }
        Ok(())
    }
}

/// A literal segment as a pattern writes it. A segment keeps `:` and `*`
/// as they are, but here a leading `:` would read back as a parameter and
/// a lone `*` as the rest of the path, so those are escaped.
fn literal_text(l: &str) -> String {
    match l.strip_prefix(':') {
        Some(rest) => format!("%3A{}", encode_segment(rest)),
        None if l == "*" => "%2A".to_owned(),
        None => encode_segment(l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segs(path: &str) -> Vec<String> {
        crate::Location::parse(path).segments()
    }

    #[test]
    fn reads_literals_params_and_a_splat() {
        let p = Pattern::parse("/users/:id/files/*").unwrap();
        assert_eq!(p.to_string(), "/users/:id/files/*");
        assert_eq!(p.params().collect::<Vec<_>>(), ["id", "splat"]);
        assert_eq!(Pattern::parse("").unwrap().to_string(), "/");
        assert_eq!(Pattern::parse("/").unwrap(), Pattern::root());
    }

    #[test]
    fn refuses_what_is_not_a_pattern() {
        assert!(matches!(
            Pattern::parse("/*/x"),
            Err(PatternError::SplatNotLast(_))
        ));
        assert!(matches!(
            Pattern::parse("/:"),
            Err(PatternError::BadName(_))
        ));
        assert!(matches!(
            Pattern::parse("/:a/:a"),
            Err(PatternError::Twice { .. })
        ));
        let splat = Pattern::parse("/files/*").unwrap();
        assert!(matches!(splat.join("x"), Err(PatternError::AfterSplat(_))));
    }

    #[test]
    fn a_star_is_refused_where_splat_is_already_a_parameter() {
        assert!(matches!(
            Pattern::parse("/groups/:splat/*"),
            Err(PatternError::Twice { ref name, .. }) if name == "splat"
        ));
        let team = Pattern::parse("/teams/:splat").unwrap();
        assert!(matches!(
            team.join("*"),
            Err(PatternError::Twice { ref name, .. }) if name == "splat"
        ));
        // Another name, or a `:splat` with no `*`, names it once.
        assert!(Pattern::parse("/teams/:team/*").is_ok());
        assert!(team.join(":id").is_ok());
    }

    #[test]
    fn a_literal_colon_or_star_reads_back_as_a_literal() {
        let colon = Pattern::parse("/docs/%3Aid").unwrap();
        assert_eq!(colon.segments()[1], Segment::Literal(":id".into()));
        assert_eq!(colon.to_string(), "/docs/%3Aid");
        let star = Pattern::parse("/docs/%2A").unwrap();
        assert_eq!(star.to_string(), "/docs/%2A");
        // What reads as a literal already is told as it is.
        for path in [
            "/docs/%3Aid",
            "/docs/%2A",
            "/a/b:c",
            "/x/*y",
            "/users/:id/*",
        ] {
            let p = Pattern::parse(path).unwrap();
            assert_eq!(Pattern::parse(&p.to_string()).unwrap(), p, "{path}");
        }
        assert_eq!(Pattern::parse("/a/b:c").unwrap().to_string(), "/a/b:c");
    }

    #[test]
    fn a_child_is_read_below_its_parent() {
        let users = Pattern::parse("/users").unwrap();
        assert_eq!(users.join(":id").unwrap().to_string(), "/users/:id");
        assert_eq!(users.join("").unwrap(), users);
    }

    #[test]
    fn matches_whole_paths() {
        let p = Pattern::parse("/users/:id").unwrap();
        assert_eq!(
            p.matches(&segs("/users/ada%20lovelace")),
            Some(vec![("id".into(), "ada lovelace".into())])
        );
        assert_eq!(p.matches(&segs("/users")), None);
        assert_eq!(p.matches(&segs("/users/1/x")), None);
        let s = Pattern::parse("/files/*").unwrap();
        assert_eq!(
            s.matches(&segs("/files/a/b.txt")),
            Some(vec![("splat".into(), "a/b.txt".into())])
        );
        assert_eq!(
            s.matches(&segs("/files")),
            Some(vec![("splat".into(), String::new())])
        );
    }

    #[test]
    fn fills_parameters_escaped() {
        let p = Pattern::parse("/users/:id").unwrap();
        assert_eq!(p.fill([("id", "a b")]).unwrap(), "/users/a%20b");
        assert_eq!(Pattern::root().fill([]).unwrap(), "/");
        let s = Pattern::parse("/files/*").unwrap();
        assert_eq!(s.fill([("splat", "a/b c")]).unwrap(), "/files/a/b%20c");
        assert_eq!(s.fill([]).unwrap(), "/files");
    }

    #[test]
    fn says_which_parameters_do_not_fit() {
        let p = Pattern::parse("/users/:id").unwrap();
        assert_eq!(
            p.fill([]).unwrap_err().to_string(),
            "\"/users/:id\" needs the parameter id"
        );
        assert_eq!(
            p.fill([("name", "ada")]).unwrap_err().to_string(),
            "\"/users/:id\" needs the parameter id and has no parameter name"
        );
        assert_eq!(
            Pattern::root()
                .fill([("a", "1"), ("b", "2")])
                .unwrap_err()
                .to_string(),
            "\"/\" has no parameters a, b"
        );
    }

    #[test]
    fn an_empty_parameter_is_refused_as_it_would_not_route_back() {
        let p = Pattern::parse("/users/:id").unwrap();
        assert_eq!(
            p.fill([("id", "")]).unwrap_err().to_string(),
            "\"/users/:id\" needs something in the parameter id"
        );
        // A `*` matches an empty rest, so it may be filled with one.
        let s = Pattern::parse("/files/*").unwrap();
        assert_eq!(s.fill([("splat", "")]).unwrap(), "/files");
    }
}
