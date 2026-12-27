//! A session over an application's files built ahead, with its user's
//! directory over them (ARCHITECTURE.md §12.1, a shipped application its
//! users change): what the build compiled is taken as it is when it was
//! compiled from the text the pack carries, and compiled again when not;
//! the user's files are read through the directory's checks only.

use std::collections::BTreeMap;
use std::sync::Arc;

use ljos_compiler::confine::UserDir;
use ljos_compiler::sources::PackSources;
use ljos_compiler::{FileSet, ReloadSession};
use ljos_front::QtTypeOracle;
use ljos_ir::Dialect;

const MAIN: &str = "import QtQuick\nItem { Card { objectName: \"card\" } }\n";
const CARD: &str = "import QtQuick\nRectangle { width: 10 }\n";

/// What a build compiled `files` to, as its pack holds them.
fn built(files: &[(&str, &str)]) -> FileSet {
    let mut s = ReloadSession::in_memory(QtTypeOracle);
    for (key, text) in files {
        s.set_file(key, *text);
    }
    s.start().clone()
}

fn base(files: &[(&str, &str)]) -> Arc<PackSources> {
    Arc::new(PackSources {
        files: files
            .iter()
            .map(|(key, text)| (format!("{key}.qml"), (*text).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        style: None,
    })
}

/// A layered session seeded with `pack`, its sources `sources`.
fn seeded(
    dir: &std::path::Path,
    sources: &[(&str, &str)],
    pack: &FileSet,
) -> (ReloadSession<QtTypeOracle>, Vec<bool>) {
    let mut s = ReloadSession::layered(UserDir::new(dir), base(sources), QtTypeOracle);
    let taken = sources
        .iter()
        .map(|(key, text)| s.seed(key, text, Arc::clone(&pack[*key])))
        .collect();
    let faults = s.start_seeded();
    assert!(faults.is_empty(), "{faults:?}");
    (s, taken)
}

#[test]
fn what_the_build_compiled_from_the_carried_text_is_taken_as_it_is() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    let (s, taken) = seeded(dir.path(), &files, &pack);
    assert_eq!(taken, [true, true]);
    for key in ["Main", "Card"] {
        assert!(
            Arc::ptr_eq(&s.live()[key], &pack[key]),
            "{key} compiled again"
        );
    }
}

#[test]
fn a_file_built_from_another_text_than_the_carried_one_is_compiled_again() {
    let pack = built(&[
        ("Main", MAIN),
        ("Card", "import QtQuick\nRectangle { width: 99 }\n"),
    ]);
    let files = [("Main", MAIN), ("Card", CARD)];
    let dir = tempfile::tempdir().unwrap();
    let (s, taken) = seeded(dir.path(), &files, &pack);
    assert_eq!(taken, [true, false]);
    // What uses it was compiled against the other text too: it is
    // compiled again, against the carried one.
    let now = built(&files);
    for key in ["Main", "Card"] {
        assert!(!Arc::ptr_eq(&s.live()[key], &pack[key]), "{key} taken");
        assert_eq!(s.live()[key], now[key], "{key}");
    }
}

#[test]
fn a_users_file_is_compiled_over_the_applications_and_the_rest_is_taken() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    let users = "import QtQuick\nRectangle { width: 30 }\n";
    std::fs::write(dir.path().join("Card.qml"), users).unwrap();
    let (s, _) = seeded(dir.path(), &files, &pack);
    assert_eq!(
        s.live()["Card"],
        built(&[("Main", MAIN), ("Card", users)])["Card"]
    );
    assert_ne!(s.live()["Card"], pack["Card"]);
}

#[test]
fn a_users_new_file_is_a_type_of_its_own() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Shell.qml"), "import QtQuick\nItem {}\n").unwrap();
    let (s, _) = seeded(dir.path(), &files, &pack);
    assert!(s.live().contains_key("Shell"));
    assert!(Arc::ptr_eq(&s.live()["Card"], &pack["Card"]));
}

#[test]
fn a_session_without_the_users_files_reads_them_at_the_next_rescan() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Card.qml"),
        "import QtQuick\nRectangle { width: 30 }\n",
    )
    .unwrap();
    let mut s = ReloadSession::layered_base(UserDir::new(dir.path()), base(&files), QtTypeOracle);
    for (key, text) in files {
        assert!(s.seed(key, text, Arc::clone(&pack[key])));
    }
    assert!(s.start_seeded().is_empty());
    assert!(Arc::ptr_eq(&s.live()["Card"], &pack["Card"]));
    s.rescan().unwrap();
    let patch = s.build().expect("compiles").expect("the user's file");
    assert_eq!(patch.files.len(), 1);
    assert_eq!(patch.files[0].file.file, "Card");
}

#[test]
fn a_users_file_that_is_removed_gives_the_applications_back() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Card.qml"),
        "import QtQuick\nRectangle { width: 30 }\n",
    )
    .unwrap();
    let (mut s, _) = seeded(dir.path(), &files, &pack);
    assert_ne!(s.live()["Card"], pack["Card"]);
    s.remove_file("Card");
    let patch = s
        .build()
        .expect("compiles")
        .expect("the application's file again");
    s.ack(patch.generation);
    assert_eq!(s.live()["Card"], pack["Card"]);
}

#[test]
fn a_users_ljos_file_that_is_removed_gives_the_applications_qml_file_back() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = seeded(dir.path(), &files, &pack);
    // The user's file is on no disk: its name alone says its API.
    s.set_file_as(
        "Card",
        ljos_ir::Dialect::Ljos,
        "import Ljos.Ui\nRectangle { width: 30 }\n",
    );
    assert_eq!(s.dialect("Card"), ljos_ir::Dialect::Ljos);
    let patch = s.build().expect("compiles").expect("the user's file");
    s.ack(patch.generation);
    assert_ne!(s.live()["Card"], pack["Card"]);
    s.remove_file("Card");
    // The application's file is `.qml`: it is read as Qt's QML again,
    // not in the API of the file that stood over it.
    assert_eq!(s.dialect("Card"), ljos_ir::Dialect::Qml);
    let patch = s
        .build()
        .expect("compiles")
        .expect("the application's file again");
    s.ack(patch.generation);
    assert_eq!(s.live()["Card"], pack["Card"]);
}

#[test]
fn a_path_outside_the_users_directory_is_refused_and_told() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("Evil.qml"), "import QtQuick\nItem {}\n").unwrap();
    let (mut s, _) = seeded(dir.path(), &files, &pack);
    assert!(s.read_file(&other.path().join("Evil.qml")).is_err());
    let told = s.take_refused();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].message.starts_with("refused: "),
        "{}",
        told[0].message
    );
    assert!(s.take_refused().is_empty(), "told once");
}

const USES: &str =
    "import QtQuick\nimport \"calc.js\" as Calc\nItem { property int n: Calc.n() }\n";
const CALC: &str = "function n() { return 1 }\n";

type Seeded = (
    ReloadSession<QtTypeOracle>,
    FileSet,
    Vec<ljos_compiler::CompileFault>,
);

/// A layered session over `Main` that imports `calc.js`, seeded with
/// what a build compiled from both.
fn seeded_with_script(dir: &std::path::Path) -> Seeded {
    seeded_with_scripts(dir, USES, &[("calc.js", CALC)])
}

/// A layered session over `Main` (`main`) and `scripts`, seeded with
/// what a build compiled from them.
fn seeded_with_scripts(dir: &std::path::Path, main: &str, scripts: &[(&str, &str)]) -> Seeded {
    let mut files = vec![("Main", main)];
    files.extend_from_slice(scripts);
    let pack = built(&files);
    let base = Arc::new(PackSources {
        files: files
            .iter()
            .map(|(k, t)| {
                let key = if k.ends_with(".js") {
                    (*k).to_owned()
                } else {
                    format!("{k}.qml")
                };
                (key, (*t).to_owned())
            })
            .collect(),
        style: None,
    });
    let mut s = ReloadSession::layered(UserDir::new(dir), base, QtTypeOracle);
    assert!(s.seed("Main", main, Arc::clone(&pack["Main"])));
    let faults = s.start_seeded();
    (s, pack, faults)
}

#[test]
fn a_users_script_compiles_again_what_imports_it() {
    let dir = tempfile::tempdir().unwrap();
    let theirs = "function n() { return 2 }\n";
    std::fs::write(dir.path().join("calc.js"), theirs).unwrap();
    let (s, pack, faults) = seeded_with_script(dir.path());
    assert!(faults.is_empty(), "{faults:?}");
    assert!(!Arc::ptr_eq(&s.live()["Main"], &pack["Main"]), "Main taken");
    assert_eq!(
        s.live()["Main"],
        built(&[("Main", USES), ("calc.js", theirs)])["Main"]
    );
}

#[test]
fn the_applications_script_keeps_what_imports_it_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (s, pack, faults) = seeded_with_script(dir.path());
    assert!(faults.is_empty(), "{faults:?}");
    assert!(Arc::ptr_eq(&s.live()["Main"], &pack["Main"]));
}

#[test]
fn a_users_script_that_does_not_parse_is_told_and_what_imports_it_runs_as_built() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), "function n( {\n").unwrap();
    let (mut s, pack, faults) = seeded_with_script(dir.path());
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert!(Arc::ptr_eq(&s.live()["Main"], &pack["Main"]));

    // A save that still does not parse is refused; one that does is built.
    std::fs::write(dir.path().join("calc.js"), "function n( {\n  return 3\n").unwrap();
    s.rescan().unwrap();
    assert!(s.build().is_err());
    std::fs::write(dir.path().join("calc.js"), "function n() { return 3 }\n").unwrap();
    s.rescan().unwrap();
    let patch = s.build().expect("compiles").expect("Main again");
    assert!(patch.files.iter().any(|f| f.file.file == "Main"));
}

const THROUGH: &str = "import QtQuick\nimport \"a.js\" as A\nItem { property int n: A.n() }\n";
const A_JS: &str = ".import \"calc.js\" as Calc\nfunction n() { return Calc.n() }\n";

#[test]
fn a_users_script_that_does_not_parse_behind_another_script_leaves_what_imports_them_as_built() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), "function n( {\n").unwrap();
    let (s, pack, faults) =
        seeded_with_scripts(dir.path(), THROUGH, &[("a.js", A_JS), ("calc.js", CALC)]);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert!(
        Arc::ptr_eq(&s.live()["Main"], &pack["Main"]),
        "Main compiled with the broken script"
    );
}

#[test]
fn a_users_script_behind_another_script_compiles_again_what_imports_them() {
    let theirs = "function n() { return 2 }\n";
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), theirs).unwrap();
    let (s, pack, faults) =
        seeded_with_scripts(dir.path(), THROUGH, &[("a.js", A_JS), ("calc.js", CALC)]);
    assert!(faults.is_empty(), "{faults:?}");
    assert!(!Arc::ptr_eq(&s.live()["Main"], &pack["Main"]), "Main taken");
    assert_eq!(
        s.live()["Main"],
        built(&[("Main", THROUGH), ("a.js", A_JS), ("calc.js", theirs)])["Main"]
    );
}

#[test]
fn a_users_script_that_does_not_parse_leaves_alone_a_users_file_whose_scripts_only_name_it() {
    // `a.js` names `calc.js` in a comment and imports nothing.
    let a = "// Not calc.js: a name of its own.\nfunction n() { return 1 }\n";
    let users = "import QtQuick\nimport \"a.js\" as A\nItem { property int n: A.n() + 1 }\n";
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), "function n( {\n").unwrap();
    std::fs::write(dir.path().join("Main.qml"), users).unwrap();
    let (s, pack, faults) =
        seeded_with_scripts(dir.path(), THROUGH, &[("a.js", a), ("calc.js", CALC)]);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert!(
        !Arc::ptr_eq(&s.live()["Main"], &pack["Main"]),
        "the user's Main discarded"
    );
    assert_eq!(
        s.live()["Main"],
        built(&[("Main", users), ("a.js", a), ("calc.js", CALC)])["Main"]
    );
}

const LISTS_CALC: &str = "Calc 1.0 calc.js\n";
const READS_LISTED: &str = "import QtQuick\nItem { property int n: Calc.n() }\n";
const READS_NOTHING: &str = "import QtQuick\nItem { property int n: 5 }\n";

/// What a project of `main` and `calc`, which its `qmldir` lists as
/// `Calc`, compiles to.
fn built_listing(main: &str, calc: &str) -> FileSet {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("qmldir", LISTS_CALC),
        ("calc.js", calc),
        ("Main.qml", main),
    ] {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let mut s = ReloadSession::open(dir.path(), QtTypeOracle).unwrap();
    s.start().clone()
}

/// A layered session over `main` and a `calc.js` its `qmldir` lists as
/// `Calc`, seeded with what a build compiled from them.
fn seeded_listing(dir: &std::path::Path, main: &str) -> Seeded {
    let pack = built_listing(main, CALC);
    let base = Arc::new(PackSources {
        files: [
            ("qmldir", LISTS_CALC),
            ("calc.js", CALC),
            ("Main.qml", main),
        ]
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .into(),
        style: None,
    });
    let mut s = ReloadSession::layered(UserDir::new(dir), base, QtTypeOracle);
    assert!(s.seed("Main", main, Arc::clone(&pack["Main"])));
    let faults = s.start_seeded();
    (s, pack, faults)
}

#[test]
fn a_users_script_a_qmldir_lists_compiles_again_what_reads_it() {
    let theirs = "function n() { return 2 }\n";
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), theirs).unwrap();
    let (s, pack, faults) = seeded_listing(dir.path(), READS_LISTED);
    assert!(faults.is_empty(), "{faults:?}");
    assert!(!Arc::ptr_eq(&s.live()["Main"], &pack["Main"]), "Main taken");
    assert_eq!(
        s.live()["Main"],
        built_listing(READS_LISTED, theirs)["Main"]
    );
}

#[test]
fn a_users_broken_script_a_qmldir_lists_leaves_what_reads_it_as_built() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), "function n( {\n").unwrap();
    let (s, pack, faults) = seeded_listing(dir.path(), READS_LISTED);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert!(
        Arc::ptr_eq(&s.live()["Main"], &pack["Main"]),
        "Main compiled with the broken script"
    );
}

/// The application's file reads no script, and the user's of its name reads
/// the broken one: which scripts it reads is what it says now, not what it
/// was built with (#2076).
#[test]
fn a_users_file_that_newly_reads_a_broken_listed_script_runs_as_built() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), "function n( {\n").unwrap();
    std::fs::write(dir.path().join("Main.qml"), READS_LISTED).unwrap();
    let (s, pack, faults) = seeded_listing(dir.path(), READS_NOTHING);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert!(
        Arc::ptr_eq(&s.live()["Main"], &pack["Main"]),
        "the user's Main runs with the broken script"
    );
}

/// The other way round: the user's file no longer reads it (#2076).
#[test]
fn a_users_file_that_no_longer_reads_a_broken_listed_script_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("calc.js"), "function n( {\n").unwrap();
    std::fs::write(dir.path().join("Main.qml"), READS_NOTHING).unwrap();
    let (s, pack, faults) = seeded_listing(dir.path(), READS_LISTED);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert!(
        !Arc::ptr_eq(&s.live()["Main"], &pack["Main"]),
        "the user's Main discarded"
    );
    assert_eq!(s.live()["Main"], built_listing(READS_NOTHING, CALC)["Main"]);
}

/// A user's file that does not compile runs its seed, and a text sees the
/// seed's text, also once a build finds nothing changed (review on #629).
#[test]
fn a_text_sees_the_seed_a_users_broken_file_runs_after_a_build_of_nothing() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Card.qml"),
        "import QtQuick\nRectangle { width: \n",
    )
    .unwrap();
    let mut s = ReloadSession::layered(UserDir::new(dir.path()), base(&files), QtTypeOracle);
    for (key, text) in files {
        assert!(s.seed(key, text, Arc::clone(&pack[key])));
    }
    let faults = s.start_seeded();
    assert!(!faults.is_empty(), "Card does not compile");
    assert!(faults.iter().all(|f| f.file == "Card.qml"), "{faults:?}");
    let makes_card = |s: &mut ReloadSession<QtTypeOracle>| {
        s.compile_text("inline", "Card { }\n", &[])
            .is_ok_and(|compiled| !compiled.has_errors())
    };
    assert!(makes_card(&mut s), "the seed runs");
    assert!(s.build().expect("nothing to compile").is_none());
    assert!(makes_card(&mut s), "the seed still runs");
}

const USERS_LJOS: &str = "import Ljos.Ui\nRectangle { width: 40 }\n";
const USERS_QML: &str = "import QtQuick\nRectangle { width: 30 }\n";

/// The files the session says it left out, each with why.
fn left_out(s: &ReloadSession<QtTypeOracle>) -> Vec<(String, String)> {
    s.left_out()
        .into_iter()
        .map(|f| (f.file, f.message))
        .collect()
}

#[test]
fn of_the_users_two_files_of_one_name_the_ljos_one_is_read_and_the_other_said() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Card.ljos"), USERS_LJOS).unwrap();
    std::fs::write(dir.path().join("Card.qml"), USERS_QML).unwrap();
    let (s, _) = seeded(dir.path(), &files, &pack);
    assert_eq!(s.dialect("Card"), Dialect::Ljos);
    assert_eq!(s.source("Card"), Some(USERS_LJOS));
    assert_eq!(
        left_out(&s),
        [(
            "Card.qml".to_owned(),
            "`Card.ljos` is read in its place".to_owned()
        )]
    );
}

#[test]
fn a_users_ljos_file_is_read_over_the_applications_qml_file_and_nothing_is_said() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let pack = built(&files);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Card.ljos"), USERS_LJOS).unwrap();
    let (s, _) = seeded(dir.path(), &files, &pack);
    assert_eq!(s.dialect("Card"), Dialect::Ljos);
    assert_eq!(s.source("Card"), Some(USERS_LJOS));
    assert_eq!(left_out(&s), []);
}

#[test]
fn a_users_qml_file_is_read_over_the_applications_ljos_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Card.qml"), USERS_QML).unwrap();
    let base = Arc::new(PackSources {
        files: [("Main.qml", MAIN), ("Card.ljos", USERS_LJOS)]
            .map(|(name, text)| (name.to_owned(), text.to_owned()))
            .into(),
        style: None,
    });
    let mut s = ReloadSession::layered(UserDir::new(dir.path()), base, QtTypeOracle);
    s.start();
    assert_eq!(s.dialect("Card"), Dialect::Qml);
    assert_eq!(s.source("Card"), Some(USERS_QML));
    assert_eq!(left_out(&s), []);

    std::fs::remove_file(dir.path().join("Card.qml")).unwrap();
    s.remove_file("Card");
    assert_eq!(s.dialect("Card"), Dialect::Ljos);
    assert_eq!(s.source("Card"), Some(USERS_LJOS));
}

#[test]
fn a_users_ljos_file_that_cannot_be_read_is_told_and_the_qml_one_beside_it_is_not_read() {
    let files = [("Main", MAIN), ("Card", CARD)];
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Card.ljos"), b"Item { \xff\xfe }").unwrap();
    std::fs::write(dir.path().join("Card.qml"), USERS_QML).unwrap();
    let mut s = ReloadSession::layered(UserDir::new(dir.path()), base(&files), QtTypeOracle);
    let faults: Vec<(String, String)> = s
        .start_seeded()
        .into_iter()
        .map(|f| (f.file, f.message))
        .collect();
    assert_eq!(faults, [("Card.ljos".to_owned(), "not UTF-8".to_owned())]);
    assert_eq!(s.source("Card"), Some(CARD));
    assert_eq!(
        left_out(&s),
        [(
            "Card.qml".to_owned(),
            "`Card.ljos` has its name, and cannot be read".to_owned()
        )]
    );
    // It was so at the start, and holds back no save of another file.
    s.set_file("Main", MAIN.replace("card", "other"));
    assert!(s.build().expect("compiles").is_some());
}

#[test]
fn a_users_script_that_cannot_be_read_is_told_and_what_imports_it_runs_as_built() {
    let dir = tempfile::tempdir().unwrap();
    let calc = dir.path().join("calc.js");
    std::fs::write(&calc, b"function n() { \xff\xfe }").unwrap();
    let (s, pack, faults) = seeded_with_script(dir.path());
    let told: Vec<(&str, &str)> = faults
        .iter()
        .map(|f| (f.file.as_str(), f.message.as_str()))
        .collect();
    assert_eq!(told, [("calc.js", "not UTF-8")]);
    assert!(Arc::ptr_eq(&s.live()["Main"], &pack["Main"]));
    assert_eq!(left_out(&s), [], "a fault, told as one");
}

#[test]
fn a_users_script_a_save_leaves_unreadable_keeps_the_text_it_ran_until_it_is_mended() {
    let dir = tempfile::tempdir().unwrap();
    let calc = dir.path().join("calc.js");
    let theirs = "function n() { return 2 }\n";
    std::fs::write(&calc, theirs).unwrap();
    let (mut s, _, faults) = seeded_with_script(dir.path());
    assert!(faults.is_empty(), "{faults:?}");
    std::fs::write(&calc, b"function n() { \xff\xfe }").unwrap();
    s.rescan().unwrap();
    let faults = s.build().expect_err("a build is held for it");
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].file, "calc.js");
    assert_eq!(faults[0].message, "not UTF-8");
    let text = |s: &ReloadSession<QtTypeOracle>| {
        s.scripts()
            .find(|(key, _)| *key == "calc.js")
            .map(|(_, text)| text.to_owned())
    };
    assert_eq!(text(&s).as_deref(), Some(theirs), "what ran stays");

    std::fs::write(&calc, "function n() { return 3 }\n").unwrap();
    s.rescan().unwrap();
    let patch = s.build().expect("compiles").expect("Main again");
    assert!(patch.files.iter().any(|f| f.file.file == "Main"));
}
