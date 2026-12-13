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
/// the corpus and the lists, not the run's reasons: a file drawn wrong reports
/// its pixels and never reaches the schema check. A file nothing can draw a
/// picture of (one that is not an animation, say) stays, with a known line
/// whose cause is `no-reference` saying why, so it is not dropped unseen.
#[test]
fn every_file_has_pictures_and_a_schema_verdict() {
    let corpus = corpus();
    let schema = lists::read(&corpus.join("schema.txt")).expect("schema.txt is readable");
    let known = lists::read_tree(&corpus, &corpus.join("known.txt"), "known.txt", true)
        .expect("the known lists are readable")
        .rests();
    let unscored: Vec<String> = cases(&corpus, &corpus)
        .expect("the corpus is readable")
        .into_iter()
        .flat_map(|case| {
            let excused = known
                .get(&case.name)
                .and_then(|rest| rest.strip_prefix("no-reference:"))
                .is_some_and(|why| !why.trim().is_empty());
            let pictures = (case.references.is_empty() && !excused)
                .then(|| format!("{}: no reference pictures and no reason why", case.name));
            let verdict = (!schema.contains_key(&case.name))
                .then(|| format!("{}: not in schema.txt", case.name));
            // The lists end a name at its first space.
            let name = case
                .name
                .contains(char::is_whitespace)
                .then(|| format!("{}: a space in its name, which no list can hold", case.name));
            pictures.into_iter().chain(verdict).chain(name)
        })
        .collect();
    assert!(unscored.is_empty(), "{unscored:#?}");
}

/// A `references.txt` says which files' pictures ThorVG drew; a line naming
/// no file in its directory says it of nothing.
#[test]
fn every_reference_note_names_a_file() {
    let corpus = corpus();
    let names: std::collections::BTreeSet<String> = cases(&corpus, &corpus)
        .expect("the corpus is readable")
        .into_iter()
        .map(|case| case.name)
        .collect();
    let mut stray = Vec::new();
    for entry in std::fs::read_dir(&corpus).expect("the corpus is readable") {
        let dir = entry.expect("the corpus is readable").path();
        // The corpus's own lists sit beside its source directories.
        if !dir.is_dir() {
            continue;
        }
        let notes = lists::read(&dir.join("references.txt")).expect("references.txt is readable");
        let top = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        for (name, why) in notes {
            let full = format!("{top}/{name}");
            if !names.contains(&full) {
                stray.push(format!(
                    "{full}: in {top}/references.txt, not in the corpus"
                ));
            } else if why.is_empty() {
                stray.push(format!("{full}: in {top}/references.txt with no reason"));
            }
        }
    }
    assert!(stray.is_empty(), "{stray:#?}");
}
