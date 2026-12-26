//! A name a file reads is one of what the file imports, whatever else the
//! application registers by it, and of two modules that have the name the
//! one imported last, as Qt has it. The same for a file compiled ahead of
//! time against the application's type dump and one compiled as it is
//! loaded.

use ljos::prelude::*;

/// The application's own `Theme`: `Ljos.Controls` has one too, written in
/// QML, and so has the module `Other`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "App", name = "Theme", uncreatable)]
#[ljos_singleton]
pub struct AppTheme {
    #[ljos(notify)]
    pub loaded: bool,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Other", name = "Theme", uncreatable)]
#[ljos_singleton]
pub struct OtherTheme {
    #[ljos(notify)]
    pub spare: bool,
}

/// `App`'s after `Other`'s in the order they are registered, and before
/// it.
fn app_last(engine: &Engine) {
    engine.register_singleton::<OtherTheme>("Other", Version::new(1, 0));
    engine.register_singleton::<AppTheme>("App", Version::new(1, 0));
}

fn app_first(engine: &Engine) {
    engine.register_singleton::<AppTheme>("App", Version::new(1, 0));
    engine.register_singleton::<OtherTheme>("Other", Version::new(1, 0));
}

fn write(main: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("qml")).unwrap();
    std::fs::write(dir.path().join("qml/Main.qml"), main).unwrap();
    dir
}

/// The property `seen` of `main`, of a pack built against the type dump of
/// an application that has `described`, and run by one that registers
/// `registered`.
fn ahead_of_time(main: &str, described: fn(&Engine), registered: fn(&Engine)) -> String {
    let dir = write(main);
    let types = dir.path().join("ljostypes.json");
    std::fs::write(&types, ljos::types::dump(described).to_json()).unwrap();
    let pack = dir.path().join("qml.pack");
    ljos::build::compile_dir_with_types(&dir.path().join("qml"), &types, &pack).unwrap();
    let (engine, root) = ljos::App::new("Imported names")
        .register(registered)
        .source(ljos::MapSource::from_pack(&std::fs::read(pack).unwrap()).unwrap())
        .root("Main")
        .build()
        .unwrap();
    engine.read_by_name(root, "seen").to_js_string().to_string()
}

/// The same of a pack that carries only what the program reaches.
fn shaken(main: &str, registered: fn(&Engine)) -> String {
    let dir = write(main);
    let pack = dir.path().join("qml.pack");
    ljos::build::Options::new()
        .without_sources()
        .with_shake(ljos::build::Shake::Types)
        .compile_dirs(&[&dir.path().join("qml")], registered, &pack)
        .unwrap();
    let (engine, root) = ljos::App::new("Imported names")
        .register(registered)
        .source(ljos::MapSource::from_pack(&std::fs::read(pack).unwrap()).unwrap())
        .root("Main")
        .build()
        .unwrap();
    engine.read_by_name(root, "seen").to_js_string().to_string()
}

/// The same of a file compiled as the program runs.
fn as_it_loads(main: &str, registered: fn(&Engine)) -> String {
    let dir = write(main);
    let engine = ljos::engine();
    registered(&engine);
    let source = ljos::dev::compile_dir_with(&dir.path().join("qml"), &engine).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    engine.read_by_name(root, "seen").to_js_string().to_string()
}

/// `seen` is which of the three a `Theme` read as `name` is. Its members are
/// read by a key: the compiler refuses one that the type it knows has not.
fn main(imports: &str, name: &str) -> String {
    format!(
        r#"import QtQuick
{imports}

Item {{
    function seenIn(theme, members) {{
        return Object.keys(members).filter(key => theme[key] !== undefined).map(key => members[key]).join()
    }}
    readonly property string seen: seenIn({name}, {{ canvas: "controls", loaded: "app", spare: "other" }})
}}
"#
    )
}

fn every_way(imports: &str, name: &str, expected: &str) {
    let main = main(imports, name);
    for registered in [app_last as fn(&Engine), app_first] {
        assert_eq!(as_it_loads(&main, registered), expected, "{imports}");
        assert_eq!(shaken(&main, registered), expected, "{imports}");
        assert_eq!(
            ahead_of_time(&main, registered, registered),
            expected,
            "{imports}"
        );
    }
}

#[test]
fn a_module_nothing_imports_does_not_give_the_name() {
    every_way("import Ljos.Controls", "Theme", "controls");
    every_way("import App", "Theme", "app");
    every_way("import Other", "Theme", "other");
}

/// The build knows nothing of the application's `Theme`: it was described
/// before that was written.
#[test]
fn a_type_the_build_did_not_know_does_not_take_the_name() {
    let main = main("import Ljos.Controls", "Theme");
    assert_eq!(ahead_of_time(&main, |_| {}, app_last), "controls");
}

#[test]
fn of_two_modules_with_the_name_the_last_imported_has_it() {
    every_way("import App\nimport Other", "Theme", "other");
    every_way("import Other\nimport App", "Theme", "app");
    every_way("import App\nimport Ljos.Controls", "Theme", "controls");
    every_way("import Ljos.Controls\nimport App", "Theme", "app");
}

#[test]
fn a_named_import_keeps_its_types_to_its_name() {
    every_way("import App\nimport Other as O", "Theme", "app");
    every_way("import App\nimport Other as O", "O.Theme", "other");
    every_way(
        "import Ljos.Controls as C\nimport App",
        "C.Theme",
        "controls",
    );
    every_way(
        "import App as C\nimport Ljos.Controls as C",
        "C.Theme",
        "controls",
    );
}

/// A script that works the name out, and one that reads it in a function.
#[test]
fn a_name_a_script_reads_is_of_the_files_imports() {
    let main = r#"import QtQuick
import Ljos.Controls
import Ljos.Controls as C

Item {
    readonly property string key: "Theme"
    function read() { return Theme.loaded === undefined && Theme.canvas !== undefined }
    readonly property string seen: [read(), C[key].loaded === undefined, C[key] === Theme].join()
}
"#;
    for registered in [app_last as fn(&Engine), app_first] {
        assert_eq!(as_it_loads(main, registered), "true,true,true");
        assert_eq!(
            ahead_of_time(main, registered, registered),
            "true,true,true"
        );
    }
}

/// A build that knows none of the application's modules leaves the name to
/// be looked up as the program runs: in the modules the file imports.
#[test]
fn a_name_looked_up_as_the_program_runs_is_of_the_files_imports() {
    let read = |imports, name| {
        let dir = write(&main(imports, name));
        let source = ljos::dev::compile_dir(&dir.path().join("qml")).unwrap();
        [app_last as fn(&Engine), app_first].map(|registered| {
            let engine = ljos::engine();
            registered(&engine);
            let root = ljos::create_root(&engine, source.clone(), "Main").unwrap();
            engine.read_by_name(root, "seen").to_js_string().to_string()
        })
    };
    assert_eq!(read("import App", "Theme"), ["app", "app"]);
    assert_eq!(read("import Other", "Theme"), ["other", "other"]);
    assert_eq!(
        read("import App\nimport Other", "Theme"),
        ["other", "other"]
    );
    assert_eq!(read("import Other\nimport App", "Theme"), ["app", "app"]);
    let named = "import Other as O\nimport App as A";
    assert_eq!(read(named, "A.Theme"), ["app", "app"]);
    assert_eq!(read(named, "O.Theme"), ["other", "other"]);
    // Nothing that is imported has it: a ReferenceError, and no value.
    assert_eq!(read("import App as A", "Theme"), ["", ""]);
}

/// The same of a file of functions, which reads names by the imports of the
/// file that imports it.
#[test]
fn a_file_of_functions_finds_a_name_behind_its_importer_s_import() {
    let dir = write(
        r#"import QtQuick
import Other as O
import App as A
import "look.js" as Look

Item {
    readonly property string seen: Look.seen()
}
"#,
    );
    std::fs::write(
        dir.path().join("qml/look.js"),
        r#"function seen() {
    const spare = key => O[key].spare
    return [A.Theme.loaded, A.Theme.spare, O.Theme.spare, spare("Theme"), typeof A.Missing].join()
}
"#,
    )
    .unwrap();
    let engine = ljos::engine();
    app_last(&engine);
    let source = ljos::dev::compile_dir(&dir.path().join("qml")).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_eq!(
        engine.read_by_name(root, "seen").to_js_string().to_string(),
        "false,,false,false,undefined"
    );
}
