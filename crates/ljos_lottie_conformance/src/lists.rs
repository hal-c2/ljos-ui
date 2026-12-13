//! The plain-text lists beside a corpus: the known failures (the baseline),
//! per-file tolerances, and what the schema said of each file.
//!
//! One line per file, its corpus name first, so a change to any of them is a
//! one-line diff a reviewer can read. `#` starts a comment line.
//!
//! A corpus that holds several sources keeps a known list and a tolerance
//! list per source: `known.txt` in a directory names the files under that
//! directory, by their path from there. Work on one source then never edits
//! another's list, and the lanes that fix files in parallel each edit a
//! block of lines of their own (the known lists are written grouped by
//! cause), so their removals merge without conflicts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

/// Writes `entries` under a comment that says what the list is, grouped by
/// the cause each line starts with (see [`cause`]), each group under a
/// comment naming it and the lines without one last.
pub fn write(path: &Path, header: &str, entries: &BTreeMap<String, String>) -> std::io::Result<()> {
    let mut text = String::new();
    for line in header.lines() {
        text.push_str("# ");
        text.push_str(line);
        text.push('\n');
    }
    let mut groups: BTreeMap<(bool, &str), Vec<(&String, &String)>> = BTreeMap::new();
    for (name, rest) in entries {
        let key = cause(rest).map_or((true, ""), |c| (false, c));
        groups.entry(key).or_default().push((name, rest));
    }
    for ((_, cause), lines) in groups {
        text.push_str("\n# ");
        text.push_str(if cause.is_empty() {
            "no cause written yet"
        } else {
            cause
        });
        text.push('\n');
        for (name, rest) in lines {
            text.push_str(name);
            if !rest.is_empty() {
                text.push(' ');
                text.push_str(rest);
            }
            text.push('\n');
        }
    }
    std::fs::write(path, text)
}

/// The cause a known line's reason starts with: one word, then `: `, as in
/// `masks: not applied`. A reason the gate wrote itself (`score 0.412 at
/// frame 30`) has none until someone looks.
#[must_use]
pub fn cause(rest: &str) -> Option<&str> {
    let (cause, _) = rest.split_once(": ")?;
    (!cause.is_empty() && !cause.contains(char::is_whitespace)).then_some(cause)
}

/// A list kept per directory, read whole.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    /// Each line by its name from the corpus: the rest of the line and the
    /// list it is in.
    pub entries: BTreeMap<String, (String, PathBuf)>,
    /// Every list found below the corpus, by the directory it names files
    /// of (its path from the corpus, `/` after each part), deepest first.
    pub lists: Vec<(String, PathBuf)>,
}

impl Tree {
    /// The rest of each line, by name.
    #[must_use]
    pub fn rests(&self) -> BTreeMap<String, String> {
        self.entries
            .iter()
            .map(|(name, (rest, _))| (name.clone(), rest.clone()))
            .collect()
    }

    /// The list a line for `name` belongs in: the nearest one above it, else
    /// `top`.
    #[must_use]
    pub fn list_for<'a>(&'a self, name: &str, top: &'a Path) -> (&'a str, &'a Path) {
        self.lists
            .iter()
            .find(|(dir, _)| name.starts_with(dir.as_str()))
            .map_or(("", top), |(dir, list)| (dir.as_str(), list.as_path()))
    }
}

/// `top`, whose names are the corpus's own, and, when `nested`, the list
/// called `file` in every directory under `corpus`, whose names are taken
/// from its own directory. A name a deeper list gives too is the deeper
/// list's.
pub fn read_tree(corpus: &Path, top: &Path, file: &str, nested: bool) -> std::io::Result<Tree> {
    let mut tree = Tree::default();
    for (name, rest) in read(top)? {
        tree.entries.insert(name, (rest, top.to_owned()));
    }
    if !nested {
        return Ok(tree);
    }
    let mut dirs = Vec::new();
    subdirectories(corpus, &mut dirs)?;
    for dir in dirs {
        let list = dir.join(file);
        if !list.is_file() {
            continue;
        }
        let rel = dir.strip_prefix(corpus).unwrap_or(&dir);
        let mut prefix = String::new();
        for part in rel.components() {
            prefix.push_str(&part.as_os_str().to_string_lossy());
            prefix.push('/');
        }
        tree.lists.push((prefix, list));
    }
    tree.lists.sort_by(|a, b| {
        let depth = |p: &str| p.matches('/').count();
        depth(&a.0).cmp(&depth(&b.0)).then_with(|| a.0.cmp(&b.0))
    });
    for (prefix, list) in &tree.lists {
        for (name, rest) in read(list)? {
            tree.entries
                .insert(format!("{prefix}{name}"), (rest, list.clone()));
        }
    }
    tree.lists.reverse();
    Ok(tree)
}

fn subdirectories(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            subdirectories(&path, out)?;
            out.push(path);
        }
    }
    Ok(())
}

/// What the baseline file says at its top.
pub const KNOWN_HEADER: &str = "\
Lottie files the conformance gate knows Ljós draws wrong, with why: the
cause first (the lane that owns it), then what is wrong.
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
    fn lines_are_written_by_cause_and_the_uncaused_last() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known.txt");
        let entries: BTreeMap<String, String> = [
            ("a.json", "text: no glyphs"),
            ("b.json", "score 0.412 at frame 3"),
            ("c.json", "masks: inverted"),
            ("d.json", "text: wrong font"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .collect();
        write(&path, "head", &entries).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(
            lines,
            [
                "# head",
                "# masks",
                "c.json masks: inverted",
                "# text",
                "a.json text: no glyphs",
                "d.json text: wrong font",
                "# no cause written yet",
                "b.json score 0.412 at frame 3",
            ]
        );
    }

    #[test]
    fn a_cause_is_one_word_before_a_colon() {
        assert_eq!(cause("masks: not applied"), Some("masks"));
        assert_eq!(cause("score 0.4 at frame 3"), None);
        assert_eq!(cause("does not load: not a Lottie animation"), None);
        assert_eq!(cause(""), None);
    }

    #[test]
    fn a_directory_list_names_files_from_its_directory_and_the_deepest_wins() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("web/deep")).unwrap();
        std::fs::write(root.join("known.txt"), "top.json t: a\nweb/x.json t: top\n").unwrap();
        std::fs::write(root.join("web/known.txt"), "x.json t: web\n").unwrap();
        std::fs::write(root.join("web/deep/known.txt"), "y.json t: deep\n").unwrap();
        let tree = read_tree(root, &root.join("known.txt"), "known.txt", true).unwrap();
        let rests = tree.rests();
        assert_eq!(rests["top.json"], "t: a");
        assert_eq!(rests["web/x.json"], "t: web");
        assert_eq!(rests["web/deep/y.json"], "t: deep");
        let top = root.join("known.txt");
        assert_eq!(tree.list_for("web/deep/z.json", &top).0, "web/deep/");
        assert_eq!(tree.list_for("web/z.json", &top).0, "web/");
        assert_eq!(tree.list_for("other/z.json", &top), ("", top.as_path()));
        let flat = read_tree(root, &top, "known.txt", false).unwrap();
        assert_eq!(flat.rests()["web/x.json"], "t: top");
        assert!(!flat.rests().contains_key("web/deep/y.json"));
    }

    #[test]
    fn a_missing_list_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read(&dir.path().join("none.txt")).unwrap().is_empty());
    }
}
