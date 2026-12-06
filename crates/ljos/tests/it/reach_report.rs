//! The reach a build writes beside its pack (`build::reach_path`), and
//! what it reads to write it (docs/research/14-tree-shaking.md §3).

use std::path::Path;

fn write(root: &Path, name: &str, text: &str) {
    std::fs::write(root.join(name), text).unwrap();
}

/// A project whose `Main` loads `Page.qml` through a script, beside a
/// `Fake.qml` nothing loads.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n    Loader { source: (\"Page.qml\") }\n}\n",
    );
    write(dir.path(), "Page.qml", "import QtQuick\nItem {}\n");
    write(dir.path(), "Fake.qml", "import QtQuick\nItem {}\n");
    dir
}

#[test]
fn a_pack_keeps_reach_json_beside_it_and_any_other_pack_a_reach_of_its_own() {
    assert_eq!(
        ljos::build::reach_path(Path::new("out/qml.pack")),
        Path::new("out/reach.json")
    );
    assert_eq!(
        ljos::build::reach_path(Path::new("out/app.pack")),
        Path::new("out/app.reach.json")
    );
    assert_eq!(
        ljos::build::reach_path(Path::new("out/reach.json")),
        Path::new("out/reach.reach.json")
    );
}

#[test]
fn a_pack_named_as_the_reach_is_not_written_over() {
    let dir = project();
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("reach.json");
    ljos::build::compile_dirs(&[dir.path()], |_| {}, &pack).unwrap();

    ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).expect("the pack is a pack");
    let reach = std::fs::read_to_string(out.path().join("reach.reach.json")).unwrap();
    ljos::build::Reach::from_json(&reach).expect("its reach is beside it");
}

#[test]
fn two_packs_in_one_directory_keep_a_reach_each() {
    let (a, b) = (project(), tempfile::tempdir().unwrap());
    write(b.path(), "Main.qml", "import QtQuick\nItem {}\n");
    let out = tempfile::tempdir().unwrap();
    ljos::build::compile_dirs(&[a.path()], |_| {}, &out.path().join("a.pack")).unwrap();
    ljos::build::compile_dirs(&[b.path()], |_| {}, &out.path().join("b.pack")).unwrap();

    let read = |name: &str| {
        let text = std::fs::read_to_string(out.path().join(name)).unwrap();
        ljos::build::Reach::from_json(&text).unwrap().files
    };
    assert!(read("a.reach.json").contains("Page.qml"));
    assert!(!read("b.reach.json").contains("Page.qml"));
}

#[test]
fn a_text_edited_since_the_compile_is_not_read_for_the_pack() {
    let dir = project();
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("qml.pack");
    ljos::build::compile_dirs(&[dir.path()], |_| {}, &pack).unwrap();
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let reach =
        || ljos::build::Options::new().reach(&source, &[dir.path()], &ljos_front::QtTypeOracle);
    assert!(reach().files.contains("Page.qml"), "{:?}", reach().files);

    // The same places, another file: the pack still loads `Page.qml`.
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n    Loader { source: (\"Fake.qml\") }\n}\n",
    );
    let after = reach();
    assert!(!after.files.contains("Fake.qml"), "{:?}", after.files);
    assert!(
        after
            .dynamic
            .iter()
            .all(|d| d.keep.iter().all(|k| k != "Fake.qml")),
        "{:?}",
        after.dynamic
    );
}
