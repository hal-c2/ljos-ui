//! A build that shakes (`build::Options::with_shake`): what it packs, the
//! `modules.rs` it writes beside the pack, and what it refuses
//! (docs/research/14-tree-shaking.md §4 and §6.2,
//! features/tooling/tree-shaking.feature).

use std::path::Path;

use ljos::build::{BuildError, Crate, Options, Shake};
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
