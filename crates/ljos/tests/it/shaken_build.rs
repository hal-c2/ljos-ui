//! A build that shakes (`build::Options::with_shake`): what it packs, the
//! `modules.rs` it writes beside the pack, and what it refuses
//! (docs/research/14-tree-shaking.md §4, §5, §6.2 and §7 S7,
//! features/tooling/tree-shaking.feature).

use std::collections::BTreeSet;
use std::path::Path;

use ljos::build::{BuildError, Crate, EngineOracle, Need, Options, Reach, Shake};
use ljos::prelude::*;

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

#[test]
fn a_build_the_processor_draws_alone_stops_at_what_needs_a_gpu() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n  Glow { }\n  ShaderEffect { }\n}\n",
    );
    write(dir.path(), "Glow.qml", "import QtQuick\nShaderEffect { }\n");
    // Whether it shakes or not: the processor draws it no better.
    for shake in [Shake::None, Shake::Types] {
        let options = || Options::new().without_sources().with_shake(shake);
        let Err(BuildError::NeedsGpu(gpu)) = built(options().without_gpu(), dir.path(), out.path())
        else {
            panic!("a build without a GPU painter took a ShaderEffect ({shake:?})");
        };
        assert_eq!(gpu.places().len(), 2);
        let message = BuildError::NeedsGpu(gpu).to_string();
        assert!(
            message.starts_with("needs the GPU: Glow.qml:2:1: ShaderEffect (and 1 more place)\n"),
            "{message}"
        );
        // One that may draw on a GPU builds.
        built(options(), dir.path(), out.path()).unwrap();
        // A reach the caller hands over is held to the same.
        let reach = reach_beside(out.path());
        let source = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail).unwrap();
        let pack = |options: Options| options.pack_reached(&source, &[dir.path()], &reach);
        assert!(
            matches!(pack(options().without_gpu()), Err(BuildError::NeedsGpu(_))),
            "{shake:?}"
        );
        pack(options()).unwrap();
    }
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n  Rectangle { }\n}\n",
    );
    // What nothing reaches is not drawn.
    let without_gpu = || {
        Options::new()
            .without_sources()
            .with_shake(Shake::Types)
            .without_gpu()
    };
    built(without_gpu(), dir.path(), out.path()).unwrap();
    // The processor draws a window that can be seen through, over black.
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nWindow { color: \"transparent\" }\n",
    );
    built(without_gpu(), dir.path(), out.path()).unwrap();
}

/// A program's own type named as one of the runtime's that needs a
/// dependency (`Ljos.Core`'s `Worker`): it is the program's, and needs
/// none of it.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Slow", name = "Worker")]
struct SlowWorker {}

#[test]
fn a_type_of_the_programs_own_named_as_the_runtimes_needs_nothing_of_it() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nimport Slow\nItem {\n  Worker { }\n}\n",
    );
    let register = |engine: &Engine| {
        engine.register_module(ljos::module!("Slow" 1.0 => [SlowWorker]));
    };
    let pack = out.path().join("qml.pack");

    Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .linking(Vec::<Need>::new())
        .compile_dirs(&[dir.path()], register, &pack)
        .unwrap();

    let reach = reach_beside(out.path());
    assert!(reach.needs.is_empty(), "{:?}", reach.modules);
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
        Packed::of_file(source, "Main")
    }

    fn of_file(source: &ljos::MapSource, key: &str) -> Packed {
        use ljos_engine::ComponentSource as _;
        let main = source
            .load(key)
            .unwrap_or_else(|| panic!("{key} is packed"));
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
fn a_build_that_keeps_its_sources_reports_what_it_packs_for_a_rooted_reach() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dead_code(dir.path());
    let compiled = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail).unwrap();
    // The reach a shaken build writes has a root, which the one a build
    // that keeps its sources writes may not.
    let shaken = Options::new().without_sources().with_shake(Shake::Types);
    built(shaken, dir.path(), out.path()).unwrap();
    let reach = reach_beside(out.path());
    assert!(reach.root.is_some());

    let malleable = Options::new().with_sources().with_shake(Shake::Types);
    let pack = malleable
        .pack_reached(&compiled, &[dir.path()], &reach)
        .unwrap();
    let packed = Packed::of(&ljos::MapSource::from_pack(&pack).unwrap());
    assert_eq!(packed.objects("Old"), 2);
    assert_eq!(
        malleable.dead_code(&compiled, &reach),
        ljos::build::DeadCode::Kept
    );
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
    // The JS engine among them: a build script that does not say
    // otherwise links it (`without_js`).
    assert_eq!(
        kept.needs,
        Some(BTreeSet::from([
            ljos::update::JS.to_owned(),
            "regex".to_owned()
        ]))
    );
    assert_eq!(kept.keep, ["QtQuick.Canvas"]);
    // The program carries the same set, where `ljos update` finds it.
    assert!(
        modules.contains("pub static KEPT: &[u8] = b\"LJOSKEPT"),
        "{modules}"
    );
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

/// A program all of whose QML is lowered, built without the JS engine,
/// and an update with a binding only the engine runs (a regular
/// expression), at line 3.
fn without_the_js_engine(dir: &Path, update: &Path, out: &Path) -> ljos::build::Installed {
    write(
        dir,
        "Main.qml",
        "import QtQuick\nItem {\n  width: 10\n  height: width * 2\n}\n",
    );
    write(
        update,
        "Main.qml",
        "import QtQuick\nItem {\n  visible: /^a+$/.test(\"aaa\")\n}\n",
    );
    let options = Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .linking(Vec::<Need>::new())
        .without_js();
    built(options, dir, out).unwrap();
    kept_beside(out)
}

/// `Main.qml` of `dir`, `body` in its root, beside a module whose one
/// function the build can write as Rust.
fn scripted(dir: &Path, body: &str) {
    write(
        dir,
        "logic.js",
        "export function twice(x) {\n  return x * 2\n}\n",
    );
    write(
        dir,
        "Main.qml",
        &format!("import QtQuick\nimport \"logic.js\" as Logic\nItem {{\n{body}}}\n"),
    );
}

/// A build of `dir`'s for a program without the JS engine, which links
/// no dependency.
fn no_js() -> Options {
    Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .linking(Vec::<Need>::new())
        .without_js()
}

#[test]
fn a_program_without_the_js_engine_registers_the_rust_of_its_scripts() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    scripted(dir.path(), "  width: Logic.twice(5)\n  height: width + 1\n");

    let (_, modules) = built(no_js(), dir.path(), out.path()).unwrap();
    assert!(
        modules.contains(".register_compiled(compiled::COMPILED)"),
        "{modules}"
    );
    assert!(modules.contains("scripts: &[\"logic.js\"]"), "{modules}");

    // With the engine the program runs the script on it, and is no larger.
    let with_js = Options::new().without_sources().with_shake(Shake::Types);
    let (_, modules) = built(with_js, dir.path(), out.path()).unwrap();
    assert!(!modules.contains("mod compiled"), "{modules}");
}

#[test]
fn a_program_the_compiler_lowered_whole_has_no_rust_to_register() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n  width: 10\n  height: width * 2\n}\n",
    );

    let (_, modules) = built(no_js(), dir.path(), out.path()).unwrap();

    assert!(!modules.contains("mod compiled"), "{modules}");
}

/// Whether the program of `dir` needs the JS engine, as `options` builds
/// it: what `ljos check --reaches` prints.
fn says_of_js(options: &Options, dir: &Path) -> String {
    let engine = ljos::engine();
    let dirs = [dir];
    let source = options
        .compile_against_quietly(&dirs, &engine)
        .expect("it compiles");
    let oracle = EngineOracle::from_engine(&engine);
    let reach = options.reach(&source, &dirs, &oracle);
    options.js_engine(&source, &engine, &reach, &oracle).line()
}

#[test]
fn a_script_needs_the_js_engine_only_where_no_rust_comes_with_it() {
    let dir = tempfile::tempdir().unwrap();
    scripted(dir.path(), "  width: Logic.twice(5)\n");
    assert_eq!(
        says_of_js(&no_js(), dir.path()),
        "runs without the JS engine"
    );

    // Its updates bring none.
    let signed = no_js().with_update_key(&"ab".repeat(32)).unwrap();
    let line = says_of_js(&signed, dir.path());
    assert!(
        line.starts_with("needs the JS engine: Main.qml: script \"logic.js\""),
        "{line}"
    );
}

#[test]
fn a_binding_no_rust_is_written_for_needs_the_js_engine_though_it_has_a_program() {
    let dir = tempfile::tempdir().unwrap();
    // `Qt` has no such key: the program the compiler made only ever stops.
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n  visible: Qt.Nonesuch === undefined\n}\n",
    );
    let line = says_of_js(&no_js(), dir.path());
    assert!(
        line.starts_with("needs the JS engine: Main.qml:3:"),
        "{line}"
    );
}

#[test]
fn a_file_only_the_toolkit_s_rust_makes_is_judged_as_one_the_qml_names() {
    let dir = tempfile::tempdir().unwrap();
    // `Colors` is what the palette asks whether it is dark.
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nimport Ljos.Design\nItem {\n  width: Motion.enterSmall\n}\n",
    );
    let line = says_of_js(&no_js(), dir.path());
    assert!(
        line.starts_with("needs the JS engine: Ljos/Design/Colors.qml:"),
        "{line}"
    );
}

#[test]
fn a_component_left_out_is_no_reason_for_the_js_engine() {
    let dir = tempfile::tempdir().unwrap();
    let old = "  component Old: Item {\n    visible: /^a+$/.test(\"aaa\")\n  }\n";
    write(
        dir.path(),
        "Main.qml",
        &format!("import QtQuick\nItem {{\n{old}}}\n"),
    );
    assert_eq!(
        says_of_js(&no_js(), dir.path()),
        "runs without the JS engine"
    );

    write(
        dir.path(),
        "Main.qml",
        &format!("import QtQuick\nItem {{\n{old}  Old {{ }}\n}}\n"),
    );
    let line = says_of_js(&no_js(), dir.path());
    assert!(
        line.starts_with("needs the JS engine: Main.qml:4:"),
        "{line}"
    );
}

#[test]
fn an_update_of_a_program_without_the_js_engine_brings_no_script() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    scripted(dir.path(), "  width: Logic.twice(5)\n");
    built(no_js(), dir.path(), out.path()).unwrap();
    let kept = kept_beside(out.path());
    let pack = out.path().join("update.pack");

    // Not even the program's own: its Rust is matched to the file it was
    // written from, and the update may change that.
    let refused = Options::for_installed(&kept).write_update(&[dir.path()], |_| {}, &kept, &pack);

    let Err(BuildError::Refused(missing)) = refused else {
        panic!("an update with a script was made for a program without the engine: {refused:?}");
    };
    assert_eq!(missing.js_places[0], "Main.qml: script \"logic.js\"");
    assert!(!pack.exists());
}

#[test]
fn an_update_that_needs_the_js_engine_is_refused_for_a_program_built_without_it() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    let kept = without_the_js_engine(dir.path(), update.path(), out.path());
    assert_eq!(kept.needs, Some(BTreeSet::new()), "{kept:?}");
    let pack = out.path().join("update.pack");

    let refused =
        Options::for_installed(&kept).write_update(&[update.path()], |_| {}, &kept, &pack);

    let Err(BuildError::Refused(missing)) = refused else {
        panic!("an update that needs the JS engine was made for a program without it: {refused:?}");
    };
    assert_eq!(missing.needs, BTreeSet::from([ljos::update::JS.to_owned()]));
    let [place] = missing.js_places.as_slice() else {
        panic!("{missing:?}");
    };
    assert!(
        place.starts_with("Main.qml:3:") && place.ends_with(": binding"),
        "{place}"
    );
    assert!(
        missing.to_string().contains("the JS engine (Main.qml:3:"),
        "{missing}"
    );
    assert!(!pack.exists());
}

#[test]
fn an_update_for_a_kept_set_that_does_not_record_the_js_engine_does_not_name_it() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    let kept = without_the_js_engine(dir.path(), update.path(), out.path());
    // As a program built before the engine was recorded wrote it: its
    // runtime takes no update that names the engine, which it links.
    let mut before = kept.clone();
    before.format = 1;
    let before = ljos::build::Installed::from_json(&before.to_json()).unwrap();
    assert!(!before.records_js());
    let pack = out.path().join("update.pack");

    let wants = Options::for_installed(&before)
        .write_update(&[update.path()], |_| {}, &before, &pack)
        .unwrap();

    assert!(!wants.needs.contains(ljos::update::JS), "{wants:?}");
    // The program of that format, which never records the engine, takes it.
    let mut program = before.clone();
    program.needs.as_mut().unwrap().remove(ljos::update::JS);
    ljos::update::check(&program, &std::fs::read(&pack).unwrap()).unwrap();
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

#[test]
fn an_update_built_without_shaking_says_which_readers_its_pictures_need() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", "import QtQuick\nItem { }\n");
    // A JPEG saved as `photo.png`, read by its bytes as the program reads it.
    write(
        update.path(),
        "Main.qml",
        "import QtQuick\nImage { source: \"photo.png\" }\n",
    );
    std::fs::write(
        update.path().join("photo.png"),
        [0xff, 0xd8, 0xff, 0xe0, 0, 0x10, b'J', b'F', b'I', b'F'],
    )
    .unwrap();
    built(Options::new().without_sources(), dir.path(), out.path()).unwrap();
    let kept = kept_beside(out.path());
    let pack = out.path().join("update.pack");

    let wants = Options::for_installed(&kept)
        .write_update(&[update.path()], |_| {}, &kept, &pack)
        .unwrap();

    assert!(wants.needs.contains("jpeg"), "{:?}", wants.needs);
}

#[test]
fn an_update_carries_the_kinds_of_files_its_program_was_built_to_carry() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let update = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", "import QtQuick\nItem { }\n");
    write(update.path(), "Main.qml", "import QtQuick\nItem { }\n");
    write(update.path(), "rows.csv", "a,b\n");
    write(update.path(), "dot.png", "not a picture");
    let options = Options::new().without_sources().with_files(["csv"]);
    built(options, dir.path(), out.path()).unwrap();
    let kept = kept_beside(out.path());
    assert_eq!(kept.files, Some(vec!["csv".to_owned()]));
    let pack = out.path().join("update.pack");

    Options::for_installed(&kept)
        .write_update(&[update.path()], |_| {}, &kept, &pack)
        .unwrap();

    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    // Beside the program's files, every update carries what it reaches,
    // in the binary form and as JSON for programs built before it.
    let carried: Vec<&str> = source.resources().map(|(key, _)| key).collect();
    assert_eq!(
        carried,
        [ljos::update::WANTS, ljos::update::LEGACY_WANTS, "rows.csv"]
    );
}

#[test]
fn a_kept_set_names_no_kinds_of_files_for_a_build_that_carries_the_defaults() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(dir.path(), "Main.qml", "import QtQuick\nItem { }\n");
    built(Options::new().without_sources(), dir.path(), out.path()).unwrap();
    assert_eq!(kept_beside(out.path()).files, None);
}

#[test]
fn a_pack_reached_by_a_build_that_does_not_shake_keeps_the_descriptions_as_its_build_does() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dead_code(dir.path());
    let options = Options::new().without_sources();
    let (built, _) = built(options.clone(), dir.path(), out.path()).unwrap();
    let compiled = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail).unwrap();

    let pack = options
        .pack_reached(&compiled, &[dir.path()], &reach_beside(out.path()))
        .unwrap();

    let reached = Packed::of(&ljos::MapSource::from_pack(&pack).unwrap());
    let built = Packed::of(&built);
    assert!(built.describes(Some("Old")), "{:?}", built.described);
    assert_eq!(reached.described, built.described);
    assert_eq!(reached.objects("Old"), 2);
}

/// `Shared.qml` with two inline components, which `Main.qml` (`main`)
/// and the page `Kept.qml` (`kept`) make; nothing names the page.
fn shared(dir: &Path, main: &str, kept: &str) {
    write(
        dir,
        "Shared.qml",
        "import QtQuick\nItem {\n  component Live: Rectangle { Item { } }\n  component Needed: Rectangle { Item { } }\n}\n",
    );
    write(
        dir,
        "Main.qml",
        &format!("import QtQuick\nItem {{\n{main}}}\n"),
    );
    write(
        dir,
        "Kept.qml",
        &format!("import QtQuick\nItem {{\n{kept}}}\n"),
    );
}

/// Shared's `Needed` is carried whole, and the report does not drop it.
fn carries_needed(dir: &Path, out: &Path) {
    let shaken = || {
        Options::new()
            .without_sources()
            .with_shake(Shake::Types)
            .keeping("Kept.qml")
    };
    let (source, _) = built(shaken(), dir, out).unwrap();

    let packed = Packed::of_file(&source, "Shared");
    assert_eq!(packed.objects("Needed"), 2);
    assert_eq!(packed.objects("Live"), 2);
    let compiled = ljos::dev::compile(dir, None, ljos::dev::OnError::Fail).unwrap();
    let dead = shaken().dead_code(&compiled, &reach_beside(out));
    assert!(!dead.line().contains("Needed"), "{}", dead.line());
}

/// What Main reaches of a file but does not make, a kept page makes: the
/// two reaches of the file are one.
#[test]
fn an_inline_component_only_a_kept_page_makes_is_kept() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    shared(dir.path(), "  Shared.Live { }\n", "  Shared.Needed { }\n");
    carries_needed(dir.path(), out.path());
}

/// Main reaches the kept page only by one of its inline components: the
/// page's root, which a computed address may load, is walked too.
#[test]
fn a_kept_page_main_reaches_by_an_inline_component_has_its_root_walked() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    shared(
        dir.path(),
        "  Shared.Live { }\n  Kept.Part { }\n",
        "  component Part: Rectangle { }\n  Shared.Needed { }\n",
    );
    carries_needed(dir.path(), out.path());
}

/// A Worker's thread calls its module's `onMessage`, which no file names.
#[test]
fn a_worker_s_module_keeps_its_on_message() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "squares.lts",
        "export function onMessage(n: number): number {\n  return n * n\n}\n\n\
         export function unused(n: number): number {\n  return n\n}\n",
    );
    write(
        dir.path(),
        "Main.ljos",
        "Item {\n    Worker {\n        module: \"./squares.lts\"\n    }\n}\n",
    );
    let shaken = Options::new().without_sources().with_shake(Shake::Types);

    let (source, _) = built(shaken, dir.path(), out.path()).unwrap();

    let main = Packed::of(&source);
    assert_eq!(
        ljos_compiler::prune::exports(main.module("squares.lts")),
        names(&["onMessage"])
    );
}

/// An expression of a component left out has no Rust, though a kept one
/// of the same text shares its function.
#[test]
fn an_expression_of_a_component_left_out_is_not_compiled_to_rust() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n  component Card: Rectangle { width: height + 1 }\n  component Old: Rectangle { width: height + 1 }\n  Card { }\n}\n",
    );
    let compiled = |options: Options| {
        let pack = out.path().join("qml.pack");
        let files = options
            .compile_dirs_to_rust(&[dir.path()], |_| {}, &pack)
            .unwrap();
        let main = files.iter().find(|file| file.key == "Main").unwrap();
        let rust = std::fs::read_to_string(pack.with_extension("rs")).unwrap();
        (main.compiled, main.refused.clone(), rust)
    };

    let (whole, _, rust) = compiled(Options::new().without_sources());
    assert_eq!(whole, 2, "{rust}");
    let (shaken, refused, rust) =
        compiled(Options::new().without_sources().with_shake(Shake::Types));
    assert_eq!(shaken, 1, "{rust}");
    assert!(refused.is_empty(), "{refused:?}");
    assert!(rust.contains("// left-out"), "{rust}");
}

#[test]
fn a_type_kept_by_any_name_it_is_registered_under_keeps_what_it_needs() {
    let kept = |pattern: &str| {
        Options::new()
            .without_sources()
            .with_shake(Shake::Types)
            .keeping(pattern)
            .needs(&Reach::default())
    };
    for pattern in [
        "QtQuick.RegularExpressionValidator",
        "Ljos.Ui.RegularExpressionValidator",
        "*.RegularExpressionValidator",
    ] {
        assert!(kept(pattern).contains(&Need::Regex), "{pattern}");
    }
    assert!(kept("Ljos.Ui.TextInput").is_empty());
    // A build that keeps whole modules keeps it with Ljos.Ui.
    let mut reach = Reach::default();
    reach
        .modules
        .insert("Ljos.Ui".to_owned(), Default::default());
    let whole = Options::new()
        .without_sources()
        .with_shake(Shake::Modules)
        .needs(&reach);
    assert!(whole.contains(&Need::Regex), "{whole:?}");
}

/// A type of a crate of its own, as a module library of a set is.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example.Glow", name = "Glow")]
pub struct Glow {
    #[ljos(notify)]
    pub level: f64,
}

fn register_glow(engine: &Engine) {
    engine.register_module(ljos::module!("Example.Glow" 1.0 => [Glow]));
}

const GLOW: Crate = Crate {
    path: "glow::register",
    register: register_glow,
};

/// A program on the shared runtime loads a module library when a file
/// imports it (docs/research/15-runtime-modules.md §4): its QML is
/// compiled against the crate, and the program neither registers nor
/// links it. One that registers the crate names it in `modules.rs`.
#[test]
fn a_crate_the_set_loads_is_compiled_against_and_left_out_of_the_registration() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nimport Example.Glow\nItem { Glow { level: 2 } }\n",
    );
    let shaken = || Options::new().without_sources().with_shake(Shake::Types);

    let (source, modules) = built(shaken().loading(&[GLOW]), dir.path(), out.path()).unwrap();
    let compiled: Vec<&str> = source.keys().collect();
    assert_eq!(compiled, ["Main"], "{modules}");
    assert_eq!(source.failures().count(), 0, "{modules}");
    assert!(!modules.contains("glow::register"), "{modules}");

    let (_, modules) = built(shaken().registering(&[GLOW]), dir.path(), out.path()).unwrap();
    assert!(modules.contains("    glow::register(engine);"), "{modules}");

    // Neither registered nor loaded, the import names nothing installed:
    // the build stops, or the file is packed as one that failed.
    if let Ok((source, modules)) = built(shaken(), dir.path(), out.path()) {
        assert_eq!(source.failures().count(), 1, "{modules}");
    }
}

/// What a bake of glyphs is cut to keeps what the pack carries: every
/// catalogue's every message when the build does not shake, only the
/// reached messages of the shipped languages when it does.
#[test]
fn the_characters_kept_are_those_of_the_catalogues_the_pack_carries() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", "import QtQuick\nItem { }\n");
    write(
        dir.path(),
        "i18n/is.po",
        "msgid \"\"\nmsgstr \"\"\n\nmsgctxt \"Main\"\nmsgid \"Quiet\"\nmsgstr \"Þögn\"\n",
    );
    let reach = Reach {
        root: Some("Main.qml".to_owned()),
        ..Reach::default()
    };
    let whole = Options::new()
        .with_locales(["de"])
        .kept_characters(&[dir.path()], &reach)
        .unwrap();
    assert!(whole.contains(&'Þ') && whole.contains(&'ö'), "{whole:?}");
    // A build that ships its sources (the default with `user-qml-module`,
    // which a workspace's unified features turn on) keeps every message:
    // this one ships none, so it shakes whatever features are on.
    let shaken = Options::new()
        .without_sources()
        .with_shake(Shake::Types)
        .kept_characters(&[dir.path()], &reach)
        .unwrap();
    assert!(!shaken.contains(&'Þ'), "{shaken:?}");
}
