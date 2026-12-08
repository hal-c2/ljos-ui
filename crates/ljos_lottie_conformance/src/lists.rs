//! The plain-text lists beside a corpus: the known failures (the baseline),
//! per-file tolerances, and what the schema said of each file.
//!
//! One line per file, its corpus name first, so a change to any of them is a
//! one-line diff a reviewer can read. `#` starts a comment line.

use std::collections::BTreeMap;
use std::path::Path;

/// `name rest-of-line` pairs. A missing file is an empty list.
pub fn read(path: &Path) -> std::io::Result<BTreeMap<String, String>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e),
    };
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.split_once(char::is_whitespace) {
            Some((name, rest)) => (name.to_owned(), rest.trim().to_owned()),
            None => (l.to_owned(), String::new()),
        })
        .collect())
}

/// Writes `entries` under a comment that says what the list is.
pub fn write(path: &Path, header: &str, entries: &BTreeMap<String, String>) -> std::io::Result<()> {
    let mut text = String::new();
    for line in header.lines() {
        text.push_str("# ");
        text.push_str(line);
        text.push('\n');
    }
    for (name, rest) in entries {
        text.push_str(name);
        if !rest.is_empty() {
            text.push(' ');
            text.push_str(rest);
        }
        text.push('\n');
    }
    std::fs::write(path, text)
}

/// What the baseline file says at its top.
pub const KNOWN_HEADER: &str = "\
Lottie files the conformance gate knows Ljós draws wrong, with why.
The gate fails on a failure not listed here and on a listed file that now
passes; `mise run lottie:conformance --update` rewrites the list and keeps
the reasons already written. A fix removes its line.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_it_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known.txt");
        let mut entries = BTreeMap::new();
        entries.insert("a/b.json".to_owned(), "masks: inverted".to_owned());
        entries.insert("c.json".to_owned(), String::new());
        write(&path, KNOWN_HEADER, &entries).unwrap();
        assert_eq!(read(&path).unwrap(), entries);
    }

    #[test]
    fn a_missing_list_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read(&dir.path().join("none.txt")).unwrap().is_empty());
    }
}
