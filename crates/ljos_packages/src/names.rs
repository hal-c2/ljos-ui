//! What a name in a package may be: a kind, an id, a host, a tool, and the
//! path of an entry.

/// A kind: `shell`, `plugin`, or one the application names.
pub(crate) fn is_kind(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 32
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// An id: lower case, so that it names one folder on a file system that
/// ignores case as on one that does not, and with no `..`, so that it
/// names a folder and never climbs out of one.
pub(crate) fn is_id(s: &str) -> bool {
    let edge = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let inner = |c: char| edge(c) || matches!(c, '.' | '_' | '-');
    !s.is_empty()
        && s.len() <= 128
        && s.starts_with(edge)
        && s.ends_with(edge)
        && s.chars().all(inner)
        && !s.contains("..")
}

/// A host on the network, or `*.` and one, for every name under it.
pub(crate) fn is_host(s: &str) -> bool {
    let name = s.strip_prefix("*.").unwrap_or(s);
    !name.is_empty()
        && name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

/// An MCP tool's name, as Ljós's own tools are named.
pub(crate) fn is_tool(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 64
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Why the path of an entry is refused, or nothing when it names a place
/// inside the package on every system: relative, with `/` alone between
/// its parts, none of them `..`, `.` or empty, and no character one of
/// the systems it may be unpacked on reads as something else.
pub(crate) fn check_entry_name(name: &str) -> Result<(), &'static str> {
    if name.contains('\\') {
        return Err("has a backslash");
    }
    if name.starts_with('/') || has_drive(name) {
        return Err("is absolute");
    }
    let name = name.strip_suffix('/').unwrap_or(name);
    if name.is_empty() {
        return Err("is empty");
    }
    for part in name.split('/') {
        match part {
            ".." => return Err("climbs out of the package"),
            "" | "." => return Err("has an empty part"),
            _ => {}
        }
        if part
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        {
            return Err("has a character a file name cannot have on every system");
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Err("has a part that ends in a dot or a space");
        }
    }
    Ok(())
}

fn has_drive(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_one_lower_case_folder() {
        assert!(is_id("org.example.hello"));
        assert!(is_id("a"));
        assert!(is_id("notes_2-beta"));
        for bad in ["", "../escape", "Org", "a b", ".hidden", "a..b", "a/", "x-"] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn entry_names_stay_inside() {
        assert!(check_entry_name("Main.ljos").is_ok());
        assert!(check_entry_name("sub/dir/").is_ok());
        assert_eq!(check_entry_name("../x"), Err("climbs out of the package"));
        assert_eq!(
            check_entry_name("a/../../x"),
            Err("climbs out of the package")
        );
        assert_eq!(check_entry_name("/etc/x"), Err("is absolute"));
        assert_eq!(check_entry_name("C:/x"), Err("is absolute"));
        assert_eq!(check_entry_name("c:x"), Err("is absolute"));
        assert_eq!(check_entry_name("a\\b"), Err("has a backslash"));
        assert!(check_entry_name("a//b").is_err());
        assert!(check_entry_name("a/./b").is_err());
        assert!(check_entry_name("con:").is_err());
        assert!(check_entry_name("trail.").is_err());
    }

    #[test]
    fn hosts_and_tools() {
        assert!(is_host("api.example.org"));
        assert!(is_host("*.example.org"));
        assert!(!is_host("*"));
        assert!(!is_host("http://x"));
        assert!(!is_host("a..b"));
        assert!(is_tool("hello_greet"));
        assert!(!is_tool("Hello"));
        assert!(!is_tool("1x"));
    }
}
