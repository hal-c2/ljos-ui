//! The gate itself: the committed corpus against its baseline. CI runs it
//! whenever `ljos_lottie` or anything it draws through changes.

use std::path::PathBuf;

use ljos_lottie_conformance::check::{self, Options};
use ljos_lottie_conformance::corpus::cases;
use ljos_lottie_conformance::{lists, report};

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
/// schema line would be listed once and then never looked at again. Read from
/// the corpus and the list, not the run's reasons: a file drawn wrong reports
/// its pixels and never reaches the schema check.
#[test]
fn every_file_has_pictures_and_a_schema_verdict() {
    let corpus = corpus();
    let schema = lists::read(&corpus.join("schema.txt")).expect("schema.txt is readable");
    let unscored: Vec<String> = cases(&corpus, &corpus)
        .expect("the corpus is readable")
        .into_iter()
        .flat_map(|case| {
            let pictures = case
                .references
                .is_empty()
                .then(|| format!("{}: no reference pictures", case.name));
            let verdict = (!schema.contains_key(&case.name))
                .then(|| format!("{}: not in schema.txt", case.name));
            pictures.into_iter().chain(verdict)
        })
        .collect();
    assert!(unscored.is_empty(), "{unscored:#?}");
}
