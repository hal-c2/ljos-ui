//! The proof the formatter is held to: every `.qml` and `.ljos` file and
//! every typed module of the repository that parses is the same document
//! after formatting, and formatting it again changes nothing. Nothing is
//! written: the files are only read.

use std::path::{Path, PathBuf};

use ljos_fmt::Kind;
use ljos_syntax::Scripts;

fn files_below(dir: &Path, kinds: &[Kind], out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(t) if t.is_dir() && entry.file_name() != "target" => files_below(&path, kinds, out),
            Ok(t) if t.is_file() && Kind::of_path(&path).is_some_and(|k| kinds.contains(&k)) => {
                out.push(path);
            }
            _ => {}
        }
    }
}

/// What is left of a text when everything the formatter may add or drop is
/// taken out: white space, the `;` after a member and the `,` of a list of
/// objects. A check that does not go through the parser.
fn ink(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != ';' && *c != ',' && *c != '\u{feff}')
        .collect()
}

struct Tally {
    files: usize,
    formatted: usize,
    refused: usize,
}

fn prove(dirs: &[&str], kinds: &[Kind]) -> Tally {
    let mut files = Vec::new();
    for dir in dirs {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dir);
        files_below(&root, kinds, &mut files);
    }
    files.sort();
    let mut tally = Tally {
        files: files.len(),
        formatted: 0,
        refused: 0,
    };
    let mut faults = Vec::new();
    for path in &files {
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };
        let kind = Kind::of_path(path).expect("only files of a kind are walked");
        let formatted = match ljos_fmt::format_as(kind, &source) {
            Ok(text) => text,
            Err(ljos_fmt::Error::Syntax(_)) => {
                tally.refused += 1;
                continue;
            }
            Err(e) => {
                faults.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        tally.formatted += 1;
        // A module was compared tree to tree by `format_as` itself.
        if kind != Kind::Module
            && let Err(e) =
                ljos_fmt::same_tree(&source, &formatted, Scripts::of(kind == Kind::Ljos))
        {
            faults.push(format!("{}: not the same tree: {e}", path.display()));
        }
        if ink(&source) != ink(&formatted) {
            faults.push(format!("{}: a character came or went", path.display()));
        }
        match ljos_fmt::format_as(kind, &formatted) {
            Ok(again) if again == formatted => {}
            Ok(_) => faults.push(format!("{}: not idempotent", path.display())),
            Err(e) => faults.push(format!("{}: second pass: {e}", path.display())),
        }
        if !formatted.ends_with('\n') || formatted.ends_with("\n\n") || formatted.contains('\r') {
            faults.push(format!("{}: line ends", path.display()));
        }
    }
    assert!(
        faults.is_empty(),
        "{} fault(s):\n{}",
        faults.len(),
        faults.join("\n")
    );
    tally
}

#[test]
fn every_qml_file_of_the_crates_survives_formatting() {
    let tally = prove(&["crates"], &[Kind::Qml]);
    assert!(
        tally.formatted >= 40,
        "only {} of {} files",
        tally.formatted,
        tally.files
    );
    // Fixtures of other tests are broken on purpose; those are refused.
    assert!(
        tally.refused * 10 <= tally.files,
        "{} of {} refused",
        tally.refused,
        tally.files
    );
}

#[test]
fn every_qml_file_of_the_qtdoc_corpus_survives_formatting() {
    // A submodule that was not fetched leaves its directory behind, empty.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/qtdoc/examples");
    if !root.is_dir() {
        // The corpus is fetched, not checked in: without it there is
        // nothing to prove here.
        eprintln!("corpus/qtdoc is not there; skipped");
        return;
    }
    let tally = prove(&["corpus/qtdoc"], &[Kind::Qml]);
    assert!(
        tally.formatted >= 400,
        "only {} of {} files",
        tally.formatted,
        tally.files
    );
    // Qt's own examples are valid QML; a handful may use syntax the parser
    // does not have yet, and those are refused, not mangled.
    assert!(
        tally.refused * 20 <= tally.files,
        "{} of {} refused",
        tally.refused,
        tally.files
    );
}

#[test]
fn every_ljos_file_and_module_of_the_repository_survives_formatting() {
    let tally = prove(
        &["crates", "examples", "bench", "tools", "features"],
        &[Kind::Ljos, Kind::Module],
    );
    assert!(
        tally.formatted >= 400,
        "only {} of {} files",
        tally.formatted,
        tally.files
    );
    // Fixtures of other tests are broken on purpose; those are refused.
    assert!(
        tally.refused * 10 <= tally.files,
        "{} of {} refused",
        tally.refused,
        tally.files
    );
}
