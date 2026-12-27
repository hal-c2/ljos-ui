//! `ljos fmt`: lay `.ljos` and `.qml` files and `.lts` and `.ts` modules
//! out.
//!
//! The layout is `ljos_fmt`'s, the same one the authoring server's
//! `qml_format` gives, so a file an agent formatted is one this command
//! leaves alone. What it prints is for a script as much as for a person:
//!
//! | To | What |
//! |---|---|
//! | stdout | `formatted <file>` (or `would format <file>`, or the diff) for each file that is not laid out, then `N files, M formatted` |
//! | stderr | `<file>:<line>:<column>: error: <message>` for a file that does not parse; such a file is never written |
//!
//! | Status | Means |
//! |---|---|
//! | 0 | Every file is laid out (or was, or `--diff` showed what would change). |
//! | 1 | `--check` found a file that is not laid out. |
//! | 2 | A file does not parse, could not be read or written, or was changed after it was read, which it is left with; the others were still handled. |

use std::{
    io::Read as _,
    path::{Path, PathBuf},
};

use clap::Args;
use ljos_compiler::staged::rewrite;

use crate::stdout::{out, outln};
use crate::walk::files_below;

#[derive(Args)]
pub struct Fmt {
    /// The files to lay out, or directories for every `.ljos`, `.qml`,
    /// `.lts` and `.ts` file below them (not a `.d.ts`); `-` reads standard
    /// input and writes the result to standard output.
    #[arg(required = true)]
    paths: Vec<PathBuf>,
    /// What standard input is, by the extension of a file of it: `qml`,
    /// `ljos`, `lts` or `ts`.
    #[arg(long = "as", value_name = "EXTENSION", default_value = "qml", value_parser = kind)]
    kind: ljos_fmt::Kind,
    /// Change nothing; name the files that are not laid out and exit with
    /// status 1 if there is one.
    #[arg(long)]
    check: bool,
    /// Change nothing; print what would change as a unified diff.
    #[arg(long)]
    diff: bool,
}

fn kind(extension: &str) -> Result<ljos_fmt::Kind, String> {
    ljos_fmt::Kind::of_extension(extension.trim_start_matches('.'))
        .ok_or_else(|| format!("`{extension}` is not one of qml, ljos, lts, ts"))
}

/// A file `ljos fmt` lays out.
fn is_formatted(path: &Path) -> bool {
    ljos_fmt::Kind::of_path(path).is_some()
}

/// A path as a report names it: as it was given, without the `./` a walk
/// from `.` puts in front.
pub(crate) fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix("./").unwrap_or(&text).to_owned()
}

#[derive(Default)]
struct Tally {
    files: usize,
    /// Files that are not laid out (and were written, unless nothing is).
    changed: usize,
    not_parsed: usize,
    /// A path that is not there, a file that cannot be read or written, or
    /// a fault of the formatter.
    failed: usize,
}

impl Fmt {
    /// Whether files are left as they are.
    fn dry(&self) -> bool {
        self.check || self.diff
    }

    /// Does the work and gives the exit status.
    pub fn run(&self) -> i32 {
        if self.paths.iter().any(|p| p.as_os_str() == "-") {
            if self.paths.len() > 1 {
                eprintln!("ljos: `-` (standard input) cannot be mixed with files");
                return 2;
            }
            return self.stdin();
        }
        let mut tally = Tally::default();
        for path in &self.paths {
            if path.is_dir() {
                let mut files = Vec::new();
                if let Err(e) = files_below(path, is_formatted, &mut files) {
                    eprintln!("{}: error: {e}", shown(path));
                    tally.failed += 1;
                }
                for file in files {
                    self.file(&file, false, &mut tally);
                }
            } else {
                self.file(path, true, &mut tally);
            }
        }
        let verb = if self.dry() {
            "would be formatted"
        } else {
            "formatted"
        };
        let mut summary = format!("{} files, {} {verb}", tally.files, tally.changed);
        if tally.not_parsed > 0 {
            summary.push_str(&format!(", {} not parsed", tally.not_parsed));
        }
        outln!("{summary}");
        if tally.not_parsed > 0 || tally.failed > 0 {
            2
        } else if self.check && tally.changed > 0 {
            1
        } else {
            0
        }
    }

    fn file(&self, path: &Path, named: bool, tally: &mut Tally) {
        let name = shown(path);
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(e) => {
                eprintln!("{name}: error: {e}");
                tally.failed += 1;
                return;
            }
        };
        // A Qt Linguist translation shares `.ts` with TypeScript; it is not
        // laid out, and not counted. One a walk finds is passed over
        // quietly; one named on its own is said to be.
        if ljos_fmt::Kind::of_path(path).is_some()
            && ljos_fmt::Kind::of_text(path, &source).is_none()
        {
            if named {
                eprintln!("{name}: skipped: a Qt Linguist translation, not a module");
            }
            return;
        }
        tally.files += 1;
        // A file named on its own is laid out whatever its name, as a QML
        // file unless its extension says otherwise.
        let kind = ljos_fmt::Kind::of_path(path).unwrap_or(ljos_fmt::Kind::Qml);
        let formatted = match ljos_fmt::format_as(kind, &source) {
            Ok(formatted) => formatted,
            Err(ljos_fmt::Error::Syntax(errors)) => {
                for e in errors {
                    eprintln!("{name}:{}:{}: error: {}", e.line, e.column, e.message);
                }
                tally.not_parsed += 1;
                return;
            }
            Err(e @ ljos_fmt::Error::Unstable(_)) => {
                eprintln!("{name}: error: {e}");
                tally.failed += 1;
                return;
            }
        };
        if formatted == source {
            return;
        }
        if self.diff {
            out!("{}", ljos_fmt::unified_diff(&name, &source, &formatted));
        } else if self.check {
            outln!("would format {name}");
        } else if let Err(e) = rewrite(path, Some(&source), &formatted) {
            eprintln!("{name}: error: {e}");
            tally.failed += 1;
            return;
        } else {
            outln!("formatted {name}");
        }
        tally.changed += 1;
    }

    /// Standard input to standard output, for an editor: the result and
    /// nothing else, or with `--check` nothing but the status.
    fn stdin(&self) -> i32 {
        const NAME: &str = "<stdin>";
        let mut source = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut source) {
            eprintln!("{NAME}: error: {e}");
            return 2;
        }
        let formatted = match ljos_fmt::format_as(self.kind, &source) {
            Ok(formatted) => formatted,
            Err(ljos_fmt::Error::Syntax(errors)) => {
                for e in errors {
                    eprintln!("{NAME}:{}:{}: error: {}", e.line, e.column, e.message);
                }
                return 2;
            }
            Err(e @ ljos_fmt::Error::Unstable(_)) => {
                eprintln!("{NAME}: error: {e}");
                return 2;
            }
        };
        if self.diff {
            out!("{}", ljos_fmt::unified_diff(NAME, &source, &formatted));
        } else if !self.check {
            out!("{formatted}");
        }
        i32::from(self.check && formatted != source)
    }
}
