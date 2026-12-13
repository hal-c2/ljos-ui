//! The run as text: one line of totals, the tolerance, a table per corpus
//! and per feature, then what the gate fails on and what is known. It is
//! Markdown, so a pull request can carry it as it is. [`files`] adds a line
//! for every file, for `--report`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::check::{DEFAULT_PATCH, DEFAULT_TOLERANCE, Verdict};
use crate::features::Feature;

#[derive(Default)]
struct Row {
    files: usize,
    right: usize,
    known: usize,
    new: usize,
    fixed: usize,
}

/// The report of `verdict`.
#[must_use]
pub fn text(verdict: &Verdict) -> String {
    let mut out = String::new();
    let files = verdict.outcomes.len();
    let right = verdict.outcomes.iter().filter(|o| o.right).count();
    let known = verdict
        .outcomes
        .iter()
        .filter(|o| verdict.known_failure(o))
        .count();
    let _ = write!(
        out,
        "Lottie conformance: {files} files, {right} drawn right, {known} known failures, {} new, {} fixed",
        verdict.new.len(),
        verdict.fixed.len()
    );
    if !verdict.stale.is_empty() {
        let _ = write!(out, ", {} listed but gone", verdict.stale.len());
    }
    out.push_str("\n\n");
    let _ = writeln!(
        out,
        "Tolerance: a frame passes when at least {DEFAULT_TOLERANCE} of its content pixels match \
         its picture and no more than {DEFAULT_PATCH} differing pixels touch; {} files have \
         their own limits in a tolerances.txt.\n",
        verdict.own_tolerances
    );

    let mut corpora: BTreeMap<&str, Row> = BTreeMap::new();
    let mut rows: BTreeMap<Feature, Row> = BTreeMap::new();
    for outcome in &verdict.outcomes {
        let listed =
            verdict.known.contains_key(&outcome.name) && !verdict.new.contains(&outcome.name);
        let corpus = outcome.name.split_once('/').map_or(".", |(dir, _)| dir);
        corpora
            .entry(corpus)
            .or_default()
            .count(outcome.right, listed);
        for feature in &outcome.features {
            rows.entry(*feature)
                .or_default()
                .count(outcome.right, listed);
        }
    }
    if corpora.len() > 1 {
        out.push_str("| Corpus | Files | Right | Known | New | Fixed |\n");
        out.push_str("|---|---:|---:|---:|---:|---:|\n");
        for (corpus, row) in &corpora {
            let _ = writeln!(out, "| {corpus} | {} |", row.cells());
        }
        out.push('\n');
    }
    let mut rows: Vec<(Feature, Row)> = rows.into_iter().collect();
    rows.sort_by(|a, b| b.1.files.cmp(&a.1.files).then(a.0.cmp(&b.0)));
    out.push_str("| Feature | Files | Right | Known | New | Fixed |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|\n");
    for (feature, row) in &rows {
        let _ = writeln!(out, "| {} | {} |", feature.name(), row.cells());
    }

    let why = |name: &str| {
        verdict
            .outcomes
            .iter()
            .find(|o| o.name == name)
            .map(|o| o.why.as_str())
            .unwrap_or_default()
    };
    section(
        &mut out,
        "New failures",
        verdict.new.iter().map(|n| format!("{n}: {}", why(n))),
    );
    section(
        &mut out,
        "Drawn right but listed as known (remove the line, or run with --update)",
        verdict.fixed.iter().cloned(),
    );
    section(
        &mut out,
        "Listed as known but not in the corpus",
        verdict.stale.iter().cloned(),
    );
    section(
        &mut out,
        "Known failures",
        verdict
            .outcomes
            .iter()
            .filter(|o| verdict.known_failure(o))
            .map(|o| match &o.worst {
                Some((score, frame)) => format!(
                    "{}: {} (now {score:.3} at frame {frame})",
                    o.name, verdict.known[&o.name]
                ),
                None => format!("{}: {}", o.name, o.why),
            }),
    );
    if let Some(n) = verdict.written {
        let _ = writeln!(out, "\nWrote the baseline: {n} known failures.");
    }
    out
}

/// A line for every file: its verdict, its worst score and why it failed,
/// so a file that is skipped or excluded cannot go unseen.
#[must_use]
pub fn files(verdict: &Verdict) -> String {
    let mut out = String::from("| File | Verdict | Score | Why |\n|---|---|---|---|\n");
    for outcome in &verdict.outcomes {
        let listed =
            verdict.known.contains_key(&outcome.name) && !verdict.new.contains(&outcome.name);
        let said = match (outcome.right, listed) {
            (true, false) => "pass",
            (true, true) => "pass, listed as known",
            (false, true) => "fail, known",
            (false, false) => "fail, new",
        };
        let score = outcome
            .worst
            .map(|(score, frame)| format!("{score:.3} at frame {frame}"))
            .unwrap_or_default();
        let why = if outcome.right {
            String::new()
        } else if listed && outcome.worst.is_none() {
            verdict.known[&outcome.name].clone()
        } else {
            outcome.why.clone()
        };
        row(&mut out, &[&cell(&outcome.name), said, &score, &cell(&why)]);
    }
    out
}

/// A table row whose empty cells are one space wide, as a person writes
/// them, so a search for a row finds it.
fn row(out: &mut String, cells: &[&str]) {
    out.push('|');
    for text in cells {
        if text.is_empty() {
            out.push_str(" |");
        } else {
            let _ = write!(out, " {text} |");
        }
    }
    out.push('\n');
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

impl Row {
    fn count(&mut self, right: bool, listed: bool) {
        self.files += 1;
        match (right, listed) {
            (true, false) => self.right += 1,
            (true, true) => {
                self.right += 1;
                self.fixed += 1;
            }
            (false, true) => self.known += 1,
            (false, false) => self.new += 1,
        }
    }

    fn cells(&self) -> String {
        format!(
            "{} | {} | {} | {} | {}",
            self.files, self.right, self.known, self.new, self.fixed
        )
    }
}

fn section(out: &mut String, title: &str, lines: impl Iterator<Item = String>) {
    let mut lines = lines.peekable();
    if lines.peek().is_none() {
        return;
    }
    let _ = writeln!(out, "\n{title}:");
    for line in lines {
        let _ = writeln!(out, "- {line}");
    }
}
