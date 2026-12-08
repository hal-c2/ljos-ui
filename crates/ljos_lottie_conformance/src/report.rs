//! The run as text: one line of totals, a table per feature, then what the
//! gate fails on and what is known. It is Markdown, so a pull request can
//! carry it as it is.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::check::Verdict;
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
        .filter(|o| !o.right && verdict.known.contains_key(&o.name))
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

    let mut rows: BTreeMap<Feature, Row> = BTreeMap::new();
    for outcome in &verdict.outcomes {
        for feature in &outcome.features {
            let row = rows.entry(*feature).or_default();
            row.files += 1;
            let listed = verdict.known.contains_key(&outcome.name);
            match (outcome.right, listed) {
                (true, false) => row.right += 1,
                (true, true) => {
                    row.right += 1;
                    row.fixed += 1;
                }
                (false, true) => row.known += 1,
                (false, false) => row.new += 1,
            }
        }
    }
    let mut rows: Vec<(Feature, Row)> = rows.into_iter().collect();
    rows.sort_by(|a, b| b.1.files.cmp(&a.1.files).then(a.0.cmp(&b.0)));
    out.push_str("| Feature | Files | Right | Known | New | Fixed |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|\n");
    for (feature, row) in &rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            feature.name(),
            row.files,
            row.right,
            row.known,
            row.new,
            row.fixed
        );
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
            .filter(|o| !o.right && verdict.known.contains_key(&o.name))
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
