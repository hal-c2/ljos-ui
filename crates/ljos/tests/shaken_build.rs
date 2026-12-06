//! A build that shakes (`build::Options::with_shake`): what it packs, the
//! `modules.rs` it writes beside the pack, and what it refuses
//! (docs/research/14-tree-shaking.md §4, §5, §6.2 and §7 S7,
//! features/tooling/tree-shaking.feature).

use std::collections::BTreeSet;
use std::path::Path;

use ljos::build::{BuildError, Need, Options, Shake};

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A page only a computed address loads, kept by a pattern, which draws
/// with a component of its directory nothing else names; and a file
/// nothing reaches.
fn project(dir: &Path) {
    write(
        dir,
        "Main.qml",
        "import QtQuick\nItem {\n  property string page: \"Home\"\n  Loader { source: \"pages/\" + page + \".qml\" }\n}\n",
    );
    write(dir, "pages/Home.qml", "import QtQuick\nItem { Dial { } }\n");
    write(dir, "pages/Dial.qml", "import QtQuick\nCanvas { }\n");
    write(dir, "Old.qml", "import QtQuick\nFlickable { }\n");
}

fn built(
    options: Options,
    dir: &Path,
    out: &Path,
) -> Result<(ljos::MapSource, String), BuildError> {
    let pack = out.join("qml.pack");
    options.compile_dirs(&[dir], |_| {}, &pack)?;
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let modules = std::fs::read_to_string(out.join(ljos::build::MODULES_FILE)).unwrap();
    Ok((source, modules))
}

#[test]
fn a_kept_file_keeps_what_it_reaches_and_an_unreached_one_is_left_out() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    project(dir.path());
    let options = Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .keeping("pages/Home*.qml");

    let (source, modules) = built(options, dir.path(), out.path()).unwrap();

    let compiled: Vec<&str> = source.keys().collect();
    assert_eq!(compiled, ["Main", "pages/Dial", "pages/Home"], "{modules}");
    let failed: Vec<(&str, &str)> = source.failures().collect();
    assert_eq!(failed, [("Old", ljos_engine::LEFT_OUT)]);
    // The page's component draws on a Canvas: its part is kept. Nothing
    // the program reaches is a Flickable: that part is left out, and the
    // program is told so.
    assert!(
        modules.contains("::ljos::registration::quick::CANVAS);"),
        "{modules}"
    );
    assert!(
        !modules.contains("::ljos::registration::quick::FLICKABLE);"),
        "{modules}"
    );
    assert!(modules.contains("engine.set_shaken("), "{modules}");
    assert!(modules.contains("(--shake types)"), "{modules}");
}

#[test]
fn a_build_that_does_not_shake_registers_every_part_and_packs_every_file() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    project(dir.path());

    let (source, modules) =
        built(Options::new().without_sources(), dir.path(), out.path()).unwrap();

    let compiled: Vec<&str> = source.keys().collect();
    assert_eq!(compiled, ["Main", "Old", "pages/Dial", "pages/Home"]);
    assert!(
        modules.contains("::ljos::registration::quick::FLICKABLE);"),
        "{modules}"
    );
    assert!(!modules.contains("set_shaken"), "{modules}");
}

#[test]
fn a_name_a_shaken_build_cannot_find_stops_it() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem { Loader { source: \"Missing.qml\" } }\n",
    );
    let shaken = Options::new().without_sources().with_shake(Shake::Types);

    let Err(BuildError::Unresolved { names }) = built(shaken, dir.path(), out.path()) else {
        panic!("a shaken build of a project that names a missing file built");
    };
    assert!(
        names.iter().any(|name| name.contains("Missing")),
        "{names:?}"
    );
    // Not shaken, it builds: the run says the file is not there.
    built(Options::new().without_sources(), dir.path(), out.path()).unwrap();
}

#[test]
fn a_shaken_build_without_a_dependency_its_qml_needs_stops_and_names_it() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nColumn {\n  Image { source: \"https://example.org/logo.png\" }\n  \
         TextInput { validator: RegularExpressionValidator { regularExpression: /[a-z]+/ } }\n}\n",
    );
    let shaken = || Options::new().without_sources().with_shake(Shake::Types);

    let Err(BuildError::Needs { needs }) =
        built(shaken().linking(Vec::<Need>::new()), dir.path(), out.path())
    else {
        panic!("a shaken build without the network client or the patterns built");
    };
    assert_eq!(needs, ["network", "regex"]);
    let message = BuildError::Needs { needs }.to_string();
    assert!(message.contains("--with network,regex"), "{message}");

    // With what it needs it builds, and so does one whose script does not
    // say what the program links.
    built(
        shaken().linking([Need::Network, Need::Regex]),
        dir.path(),
        out.path(),
    )
    .unwrap();
    built(shaken(), dir.path(), out.path()).unwrap();
    // Not shaken, it builds: the program carries every type and is built
    // with what its package chose.
    built(
        Options::new().without_sources().linking(Vec::<Need>::new()),
        dir.path(),
        out.path(),
    )
    .unwrap();
}

/// A picture named without its suffix, a font named in a list, and a
/// picture and a font nothing names.
fn pictures(dir: &Path) {
    write(
        dir,
        "Main.qml",
        "import QtQuick\nItem {\n  property var fonts: [\"fonts/body.ttf\"]\n  Image { source: \"img/sun\" }\n}\n",
    );
    for file in [
        "img/sun.png",
        "img/sun@2x.png",
        "img/moon.png",
        "fonts/body.ttf",
        "fonts/title.ttf",
    ] {
        write(dir, file, "not read as a picture");
    }
}

fn reach_beside(out: &Path) -> ljos::build::Reach {
    let text = std::fs::read_to_string(out.join(ljos::build::reach::FILE_NAME)).unwrap();
    ljos::build::Reach::from_json(&text).unwrap()
}

#[test]
fn a_shaken_build_carries_the_files_its_qml_names_and_lists_the_others() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    pictures(dir.path());
    let shaken = || Options::new().without_sources().with_shake(Shake::Types);

    let (source, _) = built(shaken(), dir.path(), out.path()).unwrap();

    let carried: Vec<&str> = source.resources().map(|(path, _)| path).collect();
    assert_eq!(carried, ["fonts/body.ttf", "img/sun.png", "img/sun@2x.png"]);
    let left_out: Vec<&str> = source.left_out_files().collect();
    assert_eq!(left_out, ["fonts/title.ttf", "img/moon.png"]);
    let report = shaken()
        .carried_files(&[dir.path()], &reach_beside(out.path()))
        .unwrap();
    assert_eq!(report.line(), "leaves out fonts/title.ttf, img/moon.png");

    // A pattern keeps what nothing names.
    let (source, _) = built(shaken().keeping("img/*.png"), dir.path(), out.path()).unwrap();
    let left_out: Vec<&str> = source.left_out_files().collect();
    assert_eq!(left_out, ["fonts/title.ttf"]);
}

#[test]
fn a_build_that_does_not_shake_or_keeps_its_sources_carries_every_file() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    pictures(dir.path());

    for options in [
        Options::new().without_sources(),
        Options::new().with_sources().with_shake(Shake::Types),
    ] {
        let (source, _) = built(options.clone(), dir.path(), out.path()).unwrap();
        assert_eq!(source.resources().count(), 5);
        assert_eq!(source.left_out_files().count(), 0);
        let report = options
            .carried_files(&[dir.path()], &reach_beside(out.path()))
            .unwrap();
        assert_eq!(report, ljos::build::CarriedFiles::Every);
        assert_eq!(report.line(), "carries every file");
    }
}

/// A page that makes one of its two inline components and reads one of a
/// module's two exports, imports a module it reads nothing of, and is
/// described.
fn dead_code(dir: &Path) {
    write(
        dir,
        "Main.ljos",
        "import * as Logic from \"./logic.lts\"\nimport * as Unread from \"./unread.lts\"\n\n\
         /// The program's one page.\nItem {\n    /// A card it shows.\n    \
         component Card: Rectangle {\n        Item {\n        }\n    }\n\n    \
         /// A card it no longer shows.\n    \
         component Old: Rectangle {\n        Item {\n        }\n    }\n\n    \
         width: Logic.square(3)\n\n    Card {\n    }\n}\n",
    );
    write(
        dir,
        "logic.lts",
        "export function square(n: number): number {\n  return n * n\n}\n\n\
         export function cube(n: number): number {\n  return n * n * n\n}\n",
    );
    write(dir, "unread.lts", "export const answer: number = 42\n");
}

/// What the pack carries of `Main`: by inline component, how many objects
/// it has; which components are described (`None` for the file's own);
/// and the text of each module it imports, by key.
struct Packed {
    objects: Vec<(String, usize)>,
    described: Vec<Option<String>>,
    modules: Vec<(String, String)>,
}

impl Packed {
    fn of(source: &ljos::MapSource) -> Packed {
        use ljos_engine::ComponentSource as _;
        let main = source.load("Main").expect("Main is packed");
        Packed {
            objects: main
                .components
                .iter()
                .map(|c| (c.name.clone(), c.objects.len()))
                .collect(),
            described: main
                .docs
                .entries
                .iter()
                .map(|doc| doc.component.clone())
                .collect(),
            modules: main
                .scripts
                .iter()
                .map(|script| (script.key.clone(), script.source.clone()))
                .collect(),
        }
    }

    fn objects(&self, component: &str) -> usize {
        self.objects
            .iter()
            .find(|(name, _)| name == component)
            .map(|(_, objects)| *objects)
            .unwrap_or_else(|| panic!("Main has no {component}: {:?}", self.objects))
    }

    fn module(&self, key: &str) -> &str {
        self.modules
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, text)| text.as_str())
            .unwrap_or_else(|| panic!("Main imports no {key}: {:?}", self.modules))
    }

    fn describes(&self, component: Option<&str>) -> bool {
        self.described.iter().any(|c| c.as_deref() == component)
    }
}

fn names(names: &[&str]) -> Option<BTreeSet<String>> {
    Some(names.iter().map(|name| (*name).to_owned()).collect())
}

#[test]
fn a_shaken_build_leaves_out_what_nothing_uses_and_the_descriptions() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dead_code(dir.path());
    let shaken = || Options::new().without_sources().with_shake(Shake::Types);

    let (source, _) = built(shaken(), dir.path(), out.path()).unwrap();

    let main = Packed::of(&source);
    // Each keeps its place; the one nothing makes keeps only its root.
    assert_eq!(main.objects("Card"), 2);
    assert_eq!(main.objects("Old"), 1);
    assert!(main.described.is_empty(), "{:?}", main.described);
    let exports = ljos_compiler::prune::exports;
    assert_eq!(exports(main.module("logic.lts")), names(&["square"]));
    assert_eq!(
        main.module("unread.lts"),
        ljos_compiler::prune::SKIPPED_MODULE
    );

    // The report says the same of the files as compiled.
    let compiled = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail).unwrap();
    let dead = shaken().dead_code(&compiled, &reach_beside(out.path()));
    assert_eq!(
        dead.line(),
        "drops Main.ljos Old, logic.lts cube, unread.lts (not run)"
    );
}

#[test]
fn a_shaken_build_told_to_keep_the_descriptions_carries_them() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dead_code(dir.path());
    let options = Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .keeping_docs();

    let (source, _) = built(options, dir.path(), out.path()).unwrap();

    let main = Packed::of(&source);
    assert_eq!(main.objects("Old"), 1);
    assert!(main.describes(None), "{:?}", main.described);
    assert!(main.describes(Some("Card")), "{:?}", main.described);
    // The description of what it left out goes with it.
    assert!(!main.describes(Some("Old")), "{:?}", main.described);
}

#[test]
fn a_build_that_does_not_shake_or_keeps_its_sources_keeps_every_component_and_export() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dead_code(dir.path());
    let compiled = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail).unwrap();

    for options in [
        Options::new().without_sources(),
        // Its users' tools read the descriptions, whatever the build says.
        Options::new()
            .with_sources()
            .with_shake(Shake::Types)
            .stripping_docs(),
    ] {
        let (source, _) = built(options.clone(), dir.path(), out.path()).unwrap();

        let main = Packed::of(&source);
        assert_eq!(main.objects("Old"), 2);
        assert!(main.describes(Some("Old")), "{:?}", main.described);
        let exports = ljos_compiler::prune::exports;
        assert_eq!(
            exports(main.module("logic.lts")),
            names(&["cube", "square"])
        );
        assert_eq!(exports(main.module("unread.lts")), names(&["answer"]));
        let dead = options.dead_code(&compiled, &reach_beside(out.path()));
        assert_eq!(dead, ljos::build::DeadCode::Kept);
        assert_eq!(dead.line(), "keeps every component and export");
    }
}

#[test]
fn a_build_that_does_not_shake_drops_the_descriptions_when_told() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dead_code(dir.path());
    let options = Options::new().without_sources().stripping_docs();

    let (source, _) = built(options, dir.path(), out.path()).unwrap();

    let main = Packed::of(&source);
    assert!(main.described.is_empty(), "{:?}", main.described);
    assert_eq!(main.objects("Old"), 2);
}

/// The kept set a build wrote beside its pack.
fn kept_beside(out: &Path) -> ljos::build::Installed {
    let text = std::fs::read_to_string(out.join(ljos::build::KEPT_FILE)).unwrap();
    ljos::build::Installed::from_json(&text).unwrap()
}

/// A program that draws an Item, and an update of it that draws a Shape.
fn program_and_update(dir: &Path, update: &Path) {
    write(dir, "Main.qml", "import QtQuick\nItem { }\n");
    write(
        update,
        "Main.qml",
        "import QtQuick\nimport QtQuick.Shapes\nItem { Shape { } }\n",
    );
}

#[test]
fn a_shaken_build_says_what_it_kept_in_its_program_and_beside_its_pack() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(dir.path(), "Main.qml", "import QtQuick\nItem { }\n");
    let options = Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .linking([Need::Regex])
        .keeping("QtQuick.Canvas");

    let (_, modules) = built(options, dir.path(), out.path()).unwrap();

    let kept = kept_beside(out.path());
    assert_eq!(kept.shake, "types");
    assert!(
        kept.left_out["QtQuick.Shapes"].contains("Shape"),
        "{kept:?}"
    );
    assert!(!kept.left_out["QtQuick"].contains("Canvas"), "{kept:?}");
    assert!(kept.modules.contains("QtQuick"), "{kept:?}");
    assert_eq!(kept.needs, Some(BTreeSet::from(["regex".to_owned()])));
    assert_eq!(kept.keep, ["QtQuick.Canvas"]);
    // The program carries the same set, where `ljos update` finds it.
    assert!(modules.contains("pub static KEPT: &str"), "{modules}");
    let found = ljos::build::Installed::find(modules.as_bytes());
    assert!(found.is_some(), "{modules}");
}

#[test]
fn an_update_reaching_a_type_the_program_left_out_is_refused_and_not_written() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    program_and_update(dir.path(), update.path());
    let shaken = Options::new().without_sources().with_shake(Shake::Types);
    built(shaken, dir.path(), out.path()).unwrap();
    let kept = kept_beside(out.path());
    let pack = out.path().join("update.pack");

    let refused =
        Options::for_installed(&kept).write_update(&[update.path()], |_| {}, &kept, &pack);

    let Err(BuildError::Refused(missing)) = refused else {
        panic!("an update reaching a Shape was made for a program without one: {refused:?}");
    };
    assert!(
        missing.types["QtQuick.Shapes"].contains("Shape"),
        "{missing:?}"
    );
    assert!(
        missing.to_string().contains("QtQuick.Shapes.Shape"),
        "{missing}"
    );
    assert!(!pack.exists());
}

#[test]
fn an_update_that_fits_carries_what_it_reaches_and_the_program_takes_it() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    // The update draws with what the program kept, and nothing else.
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem { Text { text: \"first\" } }\n",
    );
    write(
        update.path(),
        "Main.qml",
        "import QtQuick\nItem { Text { text: \"second\" } }\n",
    );
    let shaken = Options::new().without_sources().with_shake(Shake::Types);
    built(shaken, dir.path(), out.path()).unwrap();
    let kept = kept_beside(out.path());
    let pack = out.path().join("update.pack");

    let wants = Options::for_installed(&kept)
        .write_update(&[update.path()], |_| {}, &kept, &pack)
        .unwrap();

    assert!(wants.types["QtQuick"].contains("Text"), "{wants:?}");
    let taken = ljos::update::check(&kept, &std::fs::read(&pack).unwrap()).unwrap();
    assert!(taken.keys().any(|key| key == "Main"));
}

#[test]
fn a_program_that_does_not_shake_takes_an_update_reaching_anything() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    program_and_update(dir.path(), update.path());
    built(Options::new().without_sources(), dir.path(), out.path()).unwrap();
    let kept = kept_beside(out.path());
    assert!(!kept.is_shaken());
    assert!(kept.left_out.is_empty() && kept.style_files.is_none() && kept.needs.is_none());
    let pack = out.path().join("update.pack");

    Options::for_installed(&kept)
        .write_update(&[update.path()], |_| {}, &kept, &pack)
        .unwrap();

    ljos::update::check(&kept, &std::fs::read(&pack).unwrap()).unwrap();
}
