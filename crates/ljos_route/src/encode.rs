//! Percent-encoding, as a browser does it for the parts of a URL a router
//! writes: a path segment, and a query's names and values
//! (`application/x-www-form-urlencoded`, as `URLSearchParams` writes it).

use std::fmt::Write as _;

/// `s` with every `%XX` decoded; a `%` not followed by two hex digits,
/// and bytes that are not UTF-8 once decoded, are kept as they are
/// (the replacement character for the latter), as `decodeURIComponent`
/// would not throw for a location typed by hand.
#[must_use]
pub fn decode(s: &str) -> String {
    decode_bytes(s, false)
}

/// A query's name or value: `+` is a space too.
pub(crate) fn decode_query(s: &str) -> String {
    decode_bytes(s, true)
}

fn decode_bytes(s: &str, plus: bool) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let escaped = (b[i] == b'%')
            .then(|| {
                b.get(i + 1)
                    .and_then(|h| hex(*h))
                    .zip(b.get(i + 2).and_then(|l| hex(*l)))
            })
            .flatten();
        if let Some((hi, lo)) = escaped {
            out.push(hi << 4 | lo);
            i += 3;
            continue;
        }
        match b[i] {
            b'+' if plus => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// One path segment: everything but the unreserved characters and the
/// few that mean nothing in a segment is escaped, so a parameter holding
/// a `/`, `?` or `#` stays one segment.
#[must_use]
pub fn encode_segment(s: &str) -> String {
    escape(
        s,
        |c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    b'-' | b'.'
                        | b'_'
                        | b'~'
                        | b'!'
                        | b'$'
                        | b'&'
                        | b'\''
                        | b'('
                        | b')'
                        | b'*'
                        | b'+'
                        | b','
                        | b';'
                        | b'='
                        | b':'
                        | b'@'
                )
        },
        false,
    )
}

/// A query of names and values, as `URLSearchParams` writes it: a space
/// is `+`, and only `*-._` and the alphanumerics are kept.
#[must_use]
pub fn encode_query<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut out = String::new();
    for (name, value) in pairs {
        if !out.is_empty() {
            out.push('&');
        }
        out.push_str(&form(name));
        out.push('=');
        out.push_str(&form(value));
    }
    out
}

/// The ways other than as it is that a location may hold `s`: in a query
/// as `URLSearchParams` writes it (`blue+bird`), in a path segment, and as
/// `encodeURIComponent` writes it (`blue%20bird`). What hides a value in a
/// location hides these too.
#[must_use]
pub fn encoded_forms(s: &str) -> Vec<String> {
    let component = escape(
        s,
        |c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
                )
        },
        false,
    );
    let mut forms = vec![form(s), encode_segment(s), component];
    forms.sort_unstable();
    forms.dedup();
    forms.retain(|f| f != s);
    forms
}

fn form(s: &str) -> String {
    escape(
        s,
        |c| c.is_ascii_alphanumeric() || matches!(c, b'*' | b'-' | b'.' | b'_'),
        true,
    )
}

fn escape(s: &str, keep: impl Fn(u8) -> bool, plus: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for &c in s.as_bytes() {
        if keep(c) {
            out.push(c as char);
        } else if plus && c == b' ' {
            out.push('+');
        } else {
            let _ = write!(out, "%{c:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_has_each_form_a_location_may_write_it_in() {
        assert_eq!(
            encoded_forms("blue bird/1"),
            ["blue%20bird%2F1", "blue+bird%2F1"]
        );
        // A segment keeps `$`, which the other two escape.
        assert_eq!(encoded_forms("a$b"), ["a%24b"]);
        assert!(encoded_forms("swordfish").is_empty());
    }

    #[test]
    fn decodes_what_a_browser_encodes() {
        assert_eq!(decode("ada%20lovelace"), "ada lovelace");
        assert_eq!(decode("caf%C3%A9"), "café");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("%zz"), "%zz");
        assert_eq!(decode("a+b"), "a+b");
        assert_eq!(decode_query("a+b"), "a b");
    }

    #[test]
    fn a_segment_keeps_its_slash_escaped() {
        assert_eq!(encode_segment("a/b c"), "a%2Fb%20c");
        assert_eq!(encode_segment("café"), "caf%C3%A9");
        assert_eq!(encode_segment("x:y@z"), "x:y@z");
    }

    #[test]
    fn a_query_is_written_as_url_search_params_writes_it() {
        assert_eq!(encode_query([("next", "/settings")]), "next=%2Fsettings");
        assert_eq!(encode_query([("q", "a b"), ("page", "2")]), "q=a+b&page=2");
    }
}
