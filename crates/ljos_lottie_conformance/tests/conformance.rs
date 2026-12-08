//! The gate itself: the committed corpus against its baseline. CI runs it
//! whenever `ljos_lottie` or anything it draws through changes.

use std::path::PathBuf;

use ljos_lottie_conformance::check::{self, Options};
use ljos_lottie_conformance::report;

fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("corpus")
}

#[test]
fn the_corpus_agrees_with_its_baseline() {
    let verdict = check::run(&Options::new(corpus())).expect("the corpus is readable");
    assert_eq!(
        verdict.status(),
        0,
        "the Lottie conformance gate fails; `mise run lottie:conformance --pictures` shows \
         each failure, and `--update` rewrites the baseline when a change is meant:\n{}",
        report::text(&verdict)
    );
}

/// A file is only worth its place when it is scored: a missing picture or
/// schema line would be listed once and then never looked at again.
#[test]
fn every_file_has_pictures_and_a_schema_verdict() {
    let verdict = check::run(&Options::new(corpus())).expect("the corpus is readable");
    let unscored: Vec<String> = verdict
        .outcomes
        .iter()
        .filter(|o| {
            o.why.starts_with("no reference pictures") || o.why.starts_with("not in schema")
        })
        .map(|o| format!("{}: {}", o.name, o.why))
        .collect();
    assert!(unscored.is_empty(), "{unscored:#?}");
}
