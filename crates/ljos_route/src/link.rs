//! A link from outside the application: the location it opens, if it is
//! the router's.

/// The location `url` opens in a router of `scheme` that answers for
/// `hosts` over https, or `None` when it is not the router's.
///
/// - `scheme:` and anything after it: `demo://users/42`, `demo:/users/42`
///   and `demo:///users/42` all open `/users/42`, so a link reads the same
///   whether its writer took the first segment for a host or not.
/// - `https://host/path?search` with `host` among `hosts` (a port and
///   user info are ignored, case is not) opens `/path?search`.
///
/// Schemes are compared without case, as URLs are.
#[must_use]
pub fn deep_link(url: &str, scheme: Option<&str>, hosts: &[&str]) -> Option<String> {
    let (s, rest) = url.split_once(':')?;
    let valid = s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid {
        return None;
    }
    if let Some(own) = scheme.filter(|o| !o.is_empty())
        && s.eq_ignore_ascii_case(own)
    {
        return Some(format!("/{}", rest.trim_start_matches('/')));
    }
    if !s.eq_ignore_ascii_case("https") {
        return None;
    }
    let rest = rest.strip_prefix("//")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let host = match host.rsplit_once(':') {
        Some((h, port)) if port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => host,
    };
    if !hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
        return None;
    }
    Some(if tail.starts_with('/') {
        tail.to_owned()
    } else {
        format!("/{tail}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTS: &[&str] = &["example.org"];

    fn open(url: &str) -> Option<String> {
        deep_link(url, Some("demo"), HOSTS)
    }

    #[test]
    fn its_scheme_opens_the_path_after_it() {
        assert_eq!(open("demo://users/42").as_deref(), Some("/users/42"));
        assert_eq!(open("demo:///about").as_deref(), Some("/about"));
        assert_eq!(open("demo:/about?x=1").as_deref(), Some("/about?x=1"));
        assert_eq!(open("DEMO://about").as_deref(), Some("/about"));
        assert_eq!(open("demo:").as_deref(), Some("/"));
    }

    #[test]
    fn https_on_its_hosts_opens_the_path_and_search() {
        assert_eq!(
            open("https://example.org/users/7?x=1").as_deref(),
            Some("/users/7?x=1")
        );
        assert_eq!(open("https://Example.org:443").as_deref(), Some("/"));
        assert_eq!(open("https://me@example.org/a").as_deref(), Some("/a"));
        assert_eq!(open("https://example.org?x=1").as_deref(), Some("/?x=1"));
    }

    #[test]
    fn anything_else_is_not_the_routers() {
        assert_eq!(open("https://elsewhere.org/users/7"), None);
        assert_eq!(open("http://example.org/users/7"), None);
        assert_eq!(open("mailto:a@example.org"), None);
        assert_eq!(open("/users/7"), None);
        assert_eq!(deep_link("demo://x", None, &[]), None);
        assert_eq!(deep_link("demo://x", Some(""), &[]), None);
    }
}
