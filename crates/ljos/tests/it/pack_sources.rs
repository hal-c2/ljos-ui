//! A pack built for a program its users change carries the sources its
//! files were compiled from (`build::Options::with_sources`), and runs as
//! one without them does (ARCHITECTURE.md §12.1).

use ljos_compiler::sources::{PackSources, SourcesError};

const MAIN: &str = "import QtQuick\nItem { property int seen: card.width; Card { id: card } }\n";
const CARD: &str = "import QtQuick\nRectangle { width: 10 }\n";

fn qml_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), MAIN).unwrap();
    std::fs::write(dir.path().join("Card.qml"), CARD).unwrap();
    std::fs::write(dir.path().join("notes.txt"), "not a source").unwrap();
    dir
}

fn pack(options: &ljos::build::Options) -> Vec<u8> {
    let dir = qml_dir();
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("qml.pack");
    options.compile_dirs(&[dir.path()], |_| {}, &pack).unwrap();
    std::fs::read(&pack).unwrap()
}

#[test]
fn a_pack_with_its_sources_carries_the_text_of_every_file_it_compiled() {
    let bytes = pack(&ljos::build::Options::new().with_sources());
    let source = ljos::MapSource::from_pack(&bytes).unwrap();
    let carried = PackSources::decode(source.trailer().expect("a trailer")).unwrap();
    assert_eq!(
        carried.files.get("Main.qml").map(String::as_str),
        Some(MAIN)
    );
    assert_eq!(
        carried.files.get("Card.qml").map(String::as_str),
        Some(CARD)
    );
    assert!(!carried.files.contains_key("notes.txt"));

    // It runs as the pack without them does.
    let (engine, root) = ljos::App::new("Test")
        .source(source)
        .root("Main")
        .build()
        .unwrap();
    assert_eq!(engine.read_by_name(root, "seen").to_number(), 10.0);
}

#[test]
fn a_pack_without_its_sources_carries_its_files_alone() {
    let without = pack(&ljos::build::Options::new().without_sources());
    let with = pack(&ljos::build::Options::new().with_sources());
    let source = ljos::MapSource::from_pack(&without).unwrap();
    assert!(
        source
            .trailer()
            .is_none_or(|t| matches!(PackSources::decode(t), Err(SourcesError::Missing)))
    );
    assert!(without.len() < with.len());
    // A build script whose `ljos` has no `user-qml` packs no sources
    // unless asked.
    let default = pack(&ljos::build::Options::default());
    assert_eq!(
        default,
        if cfg!(feature = "user-qml") {
            with
        } else {
            without
        }
    );
}

#[test]
fn a_pack_carries_of_each_name_the_file_it_compiled_from_the_first_directory_that_has_one() {
    let top = tempfile::tempdir().unwrap();
    let (first, second) = (top.path().join("first"), top.path().join("second"));
    for (dir, name, text) in [
        (&first, "Main.qml", MAIN),
        (&first, "Card.qml", CARD),
        (
            &second,
            "Card.ljos",
            "import Ljos.Ui\nRectangle { width: 20 }\n",
        ),
    ] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }
    let pack = top.path().join("qml.pack");
    ljos::build::Options::new()
        .with_sources()
        .compile_dirs(&[first.as_path(), second.as_path()], |_| {}, &pack)
        .unwrap();
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let carried = PackSources::decode(source.trailer().expect("a trailer")).unwrap();
    let names: Vec<&str> = carried.files.keys().map(String::as_str).collect();
    assert_eq!(names, ["Card.qml", "Main.qml"]);
}

#[test]
fn a_directory_with_two_files_of_one_name_is_built_from_the_ljos_one() {
    let dir = qml_dir();
    std::fs::write(
        dir.path().join("Card.ljos"),
        "import Ljos.Ui\nRectangle { width: 20 }\n",
    )
    .unwrap();
    let pack = dir.path().join("qml.pack");
    ljos::build::Options::new()
        .compile_dirs(&[dir.path()], |_| {}, &pack)
        .unwrap();
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let (engine, root) = ljos::App::new("Test")
        .source(source)
        .root("Main")
        .build()
        .unwrap();
    assert_eq!(engine.read_by_name(root, "seen").to_number(), 20.0);
}

#[test]
fn a_pack_carries_neither_file_of_a_name_whose_ljos_one_cannot_be_read() {
    let dir = qml_dir();
    std::fs::write(dir.path().join("Pad.ljos"), b"Item { \xff\xfe }").unwrap();
    std::fs::write(dir.path().join("Pad.qml"), CARD).unwrap();
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("qml.pack");
    ljos::build::Options::new()
        .with_sources()
        .compile_dirs(&[dir.path()], |_| {}, &pack)
        .unwrap();
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let carried = PackSources::decode(source.trailer().expect("a trailer")).unwrap();
    let names: Vec<&str> = carried.files.keys().map(String::as_str).collect();
    assert_eq!(names, ["Card.qml", "Main.qml"]);

    // It runs, and has no file of that name to run.
    let engine = ljos::engine();
    assert_eq!(source.keys().collect::<Vec<_>>(), ["Card", "Main"]);
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_eq!(engine.read_by_name(root, "seen").to_number(), 10.0);
}

#[cfg(unix)]
#[test]
fn a_pack_carries_no_file_that_is_a_link_and_no_qml_one_in_its_place() {
    use std::os::unix::fs::symlink;

    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::create_dir(elsewhere.path().join("parts")).unwrap();
    for (name, text) in [
        ("Pad.ljos", "import Ljos.Ui\nItem { }\n"),
        ("calc.js", "function side() { return 1 }\n"),
        ("parts/Far.qml", CARD),
    ] {
        std::fs::write(elsewhere.path().join(name), text).unwrap();
    }
    let dir = qml_dir();
    std::fs::write(dir.path().join("Pad.qml"), CARD).unwrap();
    std::fs::write(dir.path().join("stray.js"), b"\xff\xfe").unwrap();
    for name in ["Pad.ljos", "calc.js", "parts"] {
        symlink(elsewhere.path().join(name), dir.path().join(name)).unwrap();
    }
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("qml.pack");
    ljos::build::Options::new()
        .with_sources()
        .compile_dirs(&[dir.path()], |_| {}, &pack)
        .unwrap();
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let carried = PackSources::decode(source.trailer().expect("a trailer")).unwrap();
    let names: Vec<&str> = carried.files.keys().map(String::as_str).collect();
    assert_eq!(names, ["Card.qml", "Main.qml"]);
    assert_eq!(source.keys().collect::<Vec<_>>(), ["Card", "Main"]);
}
