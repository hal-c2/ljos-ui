//! `ljos check` for a size tier (docs/research/17-size-tiers.md §6): where
//! the tier comes from, and what is said of one that is not built yet.
//! What a tier lacks is `ljos_compiler`'s to test (`tests/it/tier.rs`).

use std::path::Path;
use std::process::Command;

/// The exit status of `ljos check` with `args` in `dir`, and all it said.
fn check(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .arg("check")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("ljos runs");
    let said = [out.stdout, out.stderr].concat();
    (
        out.status.code().expect("an exit status"),
        String::from_utf8(said).expect("UTF-8"),
    )
}

fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
    std::fs::write(path, text).expect("written");
}

const LIST: &str = "import Ljos.Ui\nItem {\n    ListView {}\n}\n";
const OUTSIDE: &str = "Main.ljos:3:5: error: ListView is not in the \"device\" tier";

#[test]
fn the_manifest_sets_the_tier_and_the_option_overrides_it() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(dir.path(), "Main.ljos", LIST);
    let (status, said) = check(dir.path(), &["."]);
    assert_eq!(status, 0, "an app without a manifest: {said}");

    write(
        dir.path(),
        "Cargo.toml",
        "[package.metadata.ljos]\ntier = \"device\"\n",
    );
    let (status, said) = check(dir.path(), &["."]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains(OUTSIDE), "{said}");
    assert!(said.contains("[outside-tier]"), "{said}");
    let (status, said) = check(dir.path(), &["--tier", "app", "."]);
    assert_eq!(status, 0, "{said}");
}

/// Status 2 is a command line that is wrong; a manifest that is wrong is a
/// check that failed, and names the file.
#[test]
fn a_tier_there_is_none_of_is_refused_wherever_it_is_named() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(dir.path(), "Main.ljos", "import Ljos.Ui\nItem {}\n");
    let (status, said) = check(dir.path(), &["--tier", "tiny", "."]);
    assert_eq!(status, 2, "{said}");
    assert!(said.contains("device, panel, compact, app, full"), "{said}");
    write(
        dir.path(),
        "Cargo.toml",
        "[package.metadata.ljos]\ntier = \"tiny\"\n",
    );
    let (status, said) = check(dir.path(), &["."]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("Cargo.toml"), "{said}");
    assert!(said.contains("device, panel, compact, app, full"), "{said}");
}

/// A file that is right for `compact` has not been shown to run there, and
/// the check says so, once, even when it is told to be quiet.
#[test]
fn a_tier_that_is_not_built_is_said_to_be() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for project in ["a/one", "a/two"] {
        write(
            dir.path(),
            &format!("{project}/Main.ljos"),
            "import Ljos.Ui\nItem {}\n",
        );
    }
    for (tier, notes) in [
        ("device", 0),
        ("panel", 1),
        ("compact", 1),
        ("app", 0),
        ("full", 0),
    ] {
        let (status, said) = check(dir.path(), &["--quiet", "--tree", "--tier", tier, "."]);
        assert_eq!(status, 0, "{tier}: {said}");
        let said_it = said.matches("tier is not built yet").count();
        assert_eq!(said_it, notes, "{tier}: {said}");
    }
}

#[test]
fn each_project_of_a_tree_has_its_own_tier() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(dir.path(), "a/watch/Main.ljos", LIST);
    write(
        dir.path(),
        "a/watch/Cargo.toml",
        "[package.metadata.ljos]\ntier = \"device\"\n",
    );
    write(dir.path(), "a/window/Main.ljos", LIST);
    let (status, said) = check(dir.path(), &["--tree", "."]);
    assert_eq!(status, 1, "{said}");
    assert_eq!(said.matches("[outside-tier]").count(), 1, "{said}");
    assert!(said.contains("a/watch/Main.ljos:3:5: error: "), "{said}");
}

/// A manifest that is wrong is its own project's error: every other project
/// of the tree is checked, and each has its declarations written.
#[test]
fn a_wrong_manifest_does_not_stop_the_tree() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        dir.path(),
        "a/broken/Main.ljos",
        "import Ljos.Ui\nItem {\n    width 4\n}\n",
    );
    write(dir.path(), "a/broken/Cargo.toml", "[package\n");
    write(dir.path(), "a/watch/Main.ljos", LIST);
    write(
        dir.path(),
        "a/watch/size.lts",
        "export const size: number = 4\n",
    );
    write(
        dir.path(),
        "a/watch/Cargo.toml",
        "[package.metadata.ljos]\ntier = \"device\"\n",
    );
    let (status, said) = check(dir.path(), &["--quiet", "--tree", "."]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("a/broken: error: checked for the "), "{said}");
    assert!(said.contains("a/broken/Main.ljos:"), "{said}");
    assert!(said.contains("a/watch/Main.ljos:3:5: error: "), "{said}");
    assert!(dir.path().join("a/watch/.ljos").is_dir(), "{said}");
}

/// What an import path's component is made of is known, and the component
/// itself is not the project's to have findings of.
#[test]
fn a_component_of_the_import_path_is_what_it_is_made_of() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        dir.path(),
        "lib/Bricks/qmldir",
        "module Bricks\nBrick 1.0 Brick.ljos\n",
    );
    write(
        dir.path(),
        "lib/Bricks/Brick.ljos",
        "import Ljos.Ui\nRectangle {\n    property string transitions: \"\"\n    state: \"off\"\n}\n",
    );
    write(
        dir.path(),
        "app/Main.ljos",
        "import Ljos.Ui\nimport Bricks\nItem {\n    Brick {\n        transitions: \"fast\"\n        \
         state: \"on\"\n    }\n}\n",
    );
    let (status, said) = check(dir.path(), &["--tier", "device", "-I", "lib", "app"]);
    assert_eq!(status, 1, "{said}");
    assert_eq!(said.matches("[outside-tier]").count(), 1, "{said}");
    assert!(said.contains("Main.ljos:6:16: error: "), "{said}");
}

/// What a component of the import path declares is told of its `parent`
/// only where the program has the component.
#[test]
fn a_component_of_the_import_path_counts_where_the_program_has_it() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        dir.path(),
        "lib/Bricks/qmldir",
        "module Bricks\nBrick 1.0 Brick.ljos\n",
    );
    write(
        dir.path(),
        "lib/Bricks/Brick.ljos",
        "import Ljos.Ui\nItem { property string state: \"\" }\n",
    );
    write(
        dir.path(),
        "app/Glow.ljos",
        "import Ljos.Ui\nItem { visible: parent.state === \"on\" }\n",
    );
    let main = |bricks: &str| {
        format!("import Ljos.Ui\nimport Bricks\nItem {{\n    Glow {{}}\n{bricks}}}\n")
    };
    let args = ["--tier", "device", "--no-lint", "-I", "lib", "app"];
    write(dir.path(), "app/Main.ljos", &main("    Brick {}\n"));
    let (status, said) = check(dir.path(), &args);
    assert_eq!(status, 0, "{said}");
    write(dir.path(), "app/Main.ljos", &main(""));
    let (status, said) = check(dir.path(), &args);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("Glow.ljos:2:17: error: "), "{said}");
}

/// A file `Main` does not reach is no part of the program.
#[test]
fn a_file_nothing_reaches_is_not_held_to_the_tier() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(dir.path(), "Main.ljos", "import Ljos.Ui\nItem {}\n");
    write(dir.path(), "Spare.ljos", LIST);
    let (status, said) = check(dir.path(), &["--tier", "device", "."]);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("[unreached-file]"), "{said}");
}

/// The binding needs the engine, by the rule `--stats` lists it by.
#[test]
fn a_binding_that_runs_as_a_script_is_an_error_on_a_device() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        dir.path(),
        "Main.ljos",
        "import Ljos.Ui\nItem {\n    width: \"a-b\".split(\"-\").reduce((sum, part) => sum + \
         part.length, 0)\n}\n",
    );
    let (status, said) = check(dir.path(), &["--tier", "device", "."]);
    assert_eq!(status, 1, "{said}");
    assert!(
        said.contains("Main.ljos:3:12: error: this binding runs as a script"),
        "{said}"
    );
    let (status, said) = check(dir.path(), &["--stats", "."]);
    assert_eq!(status, 0, "{said}");
    assert!(
        said.contains("Main.ljos:3:12: needs the JavaScript engine: binding: tier 1: "),
        "{said}"
    );
}

/// The program that runs on a microcontroller is right for one.
#[test]
fn the_smartwatch_is_right_for_a_device() {
    let watch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/smartwatch");
    // A copy: a check writes `.ljos/` where it finds `.lts` modules.
    let dir = tempfile::tempdir().expect("a temporary directory");
    copy(&watch, dir.path());
    let (status, said) = check(dir.path(), &["--tier", "device", "."]);
    assert_eq!(status, 0, "{said}");
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory");
    for entry in std::fs::read_dir(from).expect("readable") {
        let entry = entry.expect("an entry");
        let to = to.join(entry.file_name());
        if entry.file_type().expect("its type").is_dir() {
            copy(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).expect("copied");
        }
    }
}
