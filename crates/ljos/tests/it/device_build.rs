//! A program for a device (`ljos::build::Device`), as a build script makes
//! it: the scenarios are in `features/tooling/size-tiers.feature`.

use std::path::Path;

use ljos::build::tier::Tier;
use ljos::build::{BuildError, Device, DeviceProgram, GlyphStyle};

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
    std::fs::write(path, text).expect("written");
}

/// An application of `main` whose manifest says `tier`, and the files
/// `more` beside it.
fn app(tier: &str, main: &str, more: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let manifest = format!("[package]\nname = \"lamp\"\n\n[package.metadata.ljos]\n{tier}\n");
    write(dir.path(), "Cargo.toml", &manifest);
    write(dir.path(), "Main.ljos", main);
    for (name, text) in more {
        write(dir.path(), name, text);
    }
    dir
}

const DEVICE: &str = "tier = \"device\"";

fn built(dir: &tempfile::TempDir) -> Result<DeviceProgram, BuildError> {
    Device::of_package(dir.path()).compile(&[dir.path()])
}

fn refused(dir: &tempfile::TempDir) -> String {
    built(dir).expect_err("it is refused").to_string()
}

#[test]
fn the_firmware_is_given_the_files_their_rust_and_their_glyphs() {
    let dir = app(
        DEVICE,
        "import Ljos.Ui\nItem {\n  Glow { width: parent.width / 2 }\n}\n",
        &[
            (
                "Glow.ljos",
                "import Ljos.Ui\nRectangle {\n  Text { text: \"on\" }\n}\n",
            ),
            ("Unused.ljos", "import Ljos.Ui\nItem {}\n"),
        ],
    );
    let out = tempfile::tempdir().expect("a temporary directory");
    let program = Device::of_package(dir.path())
        .compile_dirs(&[dir.path()], out.path())
        .unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(program.files, ["Glow.ljos", "Main.ljos"]);
    assert_eq!(program.warnings, Vec::<String>::new());
    let read = |name: &str| std::fs::read(out.path().join(name)).expect(name);
    let files = String::from_utf8(read("files.rs")).expect("Rust is text");
    assert!(
        files.contains("MAIN") && files.contains("DESIGN"),
        "{files}"
    );
    let compiled = String::from_utf8(read("compiled.rs")).expect("Rust is text");
    assert!(compiled.contains("COMPILED"), "{compiled}");
    assert!(!read("glyphs.bake").is_empty());
}

/// `Ljos.Design` is linked by the file, as the application's own files are.
#[test]
fn the_design_module_is_kept_as_far_as_it_is_used() {
    let dir = app(
        DEVICE,
        "import Ljos.Ui\nimport Ljos.Design\nItem { width: Spacing.md }\n",
        &[],
    );
    let program = built(&dir).unwrap_or_else(|e| panic!("{e}"));
    let files: Vec<&str> = program.files.iter().map(String::as_str).collect();
    assert!(files.contains(&"Main.ljos"), "{files:?}");
    assert!(
        files.iter().any(|f| f.starts_with("Ljos/Design/Spacing.")),
        "{files:?}"
    );
    assert!(
        !files
            .iter()
            .any(|f| f.starts_with("Ljos/Design/Materials.")),
        "{files:?}"
    );
}

/// The module's own files are not held to the tier; one the application
/// has in the place of one is.
#[test]
fn a_file_of_the_application_in_the_design_modules_place_is_held_to_the_tier() {
    let dir = app(
        DEVICE,
        "import Ljos.Ui\nimport Ljos.Design\nItem {\n  PressBehavior {}\n}\n",
        &[(
            "Ljos/Design/PressBehavior.qml",
            "import QtQuick\nItem {\n  ListView { model: 3 }\n}\n",
        )],
    );
    let said = refused(&dir);
    assert!(
        said.contains("PressBehavior.qml:3:3: error: ListView is not in"),
        "{said}"
    );
}

/// What the device lacks and what the bake cannot know are one list, each
/// at its place: an author does not fix one to be told of the next.
#[test]
fn every_error_of_the_program_is_told_at_once() {
    let dir = app(
        DEVICE,
        "import Ljos.Ui\nItem {\n  ListView { model: 3 }\n  Text { text: \"a\"; font.pixelSize: parent.width / 3 }\n}\n",
        &[],
    );
    let said = refused(&dir);
    let main = dir.path().join("Main.ljos");
    assert!(
        said.contains(&format!(
            "{}:3:3: error: ListView is not in",
            main.display()
        )),
        "{said}"
    );
    assert!(said.contains(&format!("{}:4:", main.display())), "{said}");
    assert!(said.contains("Device::with_style"), "{said}");
}

#[test]
fn a_computed_font_is_baked_as_the_styles_it_is_told_of() {
    let dir = app(
        DEVICE,
        "import Ljos.Ui\nItem {\n  Text { text: \"a\"; font.pixelSize: parent.width / 3 }\n}\n",
        &[],
    );
    let program = Device::of_package(dir.path())
        .with_style(GlyphStyle {
            size_64: 20 * 64,
            ..GlyphStyle::default_style()
        })
        .compile(&[dir.path()])
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(program.warnings.len(), 1, "{:?}", program.warnings);
}

/// The tier an application has with none set is `app`, so a build that
/// took silence for a device would change what `ljos check` says of it.
#[test]
fn a_manifest_of_another_tier_is_refused() {
    for (tier, shown) in [
        ("", "\"app\""),
        ("tier = \"full\"", "\"full\""),
        ("tier = \"compact\"", "not built yet"),
    ] {
        let dir = app(tier, "import Ljos.Ui\nItem {}\n", &[]);
        let said = refused(&dir);
        assert!(said.contains(shown), "{said}");
        assert!(said.contains(DEVICE), "{said}");
    }
    let dir = app(DEVICE, "import Ljos.Ui\nItem {}\n", &[]);
    let set = ljos::build::tier::of_project(dir.path()).expect("it is read");
    assert_eq!(set, Tier::Device);
}

#[test]
fn a_program_with_no_root_is_refused() {
    let dir = app(DEVICE, "import Ljos.Ui\nItem {}\n", &[]);
    let error = Device::of_package(dir.path())
        .with_root("Face")
        .compile(&[dir.path()])
        .expect_err("there is no Face");
    assert!(matches!(&error, BuildError::NoRoot { root, .. } if root == "Face"));
    assert!(error.to_string().contains("Face"), "{error}");
}

/// What an author's own machine runs is held to the tier it is asked for,
/// and carries the scripts a device's files leave out. The styles the
/// build script names are not known to it.
#[test]
fn a_preview_is_held_to_the_tier_with_no_manifest_to_set_it() {
    let dir = app(
        "",
        "import Ljos.Ui\nItem {\n  property int n: 0\n  function up() { n += 1 }\n  Glow {}\n}\n",
        &[(
            "Glow.ljos",
            "import Ljos.Ui\nimport Ljos.Design\nText { text: \"a\"; font.pixelSize: Spacing.md / 3 }\n",
        )],
    );
    let of = |tier| Device::of_package(dir.path()).preview(&[dir.path()], tier);
    let preview = of(Tier::Panel).unwrap_or_else(|e| panic!("{e}"));
    let keys: Vec<&str> = preview.main.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["Glow", "Main"]);
    assert!(
        preview
            .design
            .iter()
            .any(|(key, _)| key == "Ljos/Design/Spacing"),
        "{:?}",
        preview.files
    );
    assert!(!preview.glyphs.is_empty());
    assert!(
        preview
            .warnings
            .iter()
            .any(|w| w.contains("Glow.ljos:3:") && w.contains("a font computed")),
        "{:?}",
        preview.warnings
    );

    write(
        dir.path(),
        "Glow.ljos",
        "import Ljos.Ui\nItem {\n  ListView { model: 3 }\n}\n",
    );
    for tier in [Tier::Device, Tier::Panel] {
        let said = of(tier).expect_err("a list is refused").to_string();
        let want = format!("Glow.ljos:3:3: error: ListView is not in the \"{tier}\" tier");
        assert!(said.contains(&want), "{said}");
    }
}

/// What a build refuses its plan does, and what the build is told of the
/// styles the plan is told too.
#[test]
fn a_plan_refuses_a_computed_font_as_the_build_does() {
    let dir = app(
        "tier = \"panel\"",
        "import Ljos.Ui\nItem {\n  Text { text: \"a\"; font.pixelSize: parent.width / 3 }\n}\n",
        &[],
    );
    let device = Device::of_package(dir.path());
    let built = refused(&dir);
    assert!(built.contains("Device::with_style"), "{built}");
    let planned = device
        .plan(&[dir.path()], Tier::Panel)
        .expect_err("it is refused");
    assert_eq!(planned.to_string(), built);

    let styled = device.with_style(GlyphStyle::default_style());
    let planned = styled.plan(&[dir.path()], Tier::Panel);
    assert_eq!(planned.unwrap_or_else(|e| panic!("{e}")).warnings.len(), 1);
}

/// The device would show the replacement glyph, and say so to nobody.
#[test]
fn a_character_no_font_draws_is_refused() {
    let dir = app(
        DEVICE,
        "import Ljos.Ui\nText { text: \"\u{10FFFD}\" }\n",
        &[],
    );
    let said = refused(&dir);
    assert!(said.contains("U+10FFFD"), "{said}");
}
