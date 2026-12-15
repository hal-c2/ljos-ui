//! The files a pack carries besides its QML when the build packs several
//! directories (`build::Options::pack`): a module's `qrc:` address names
//! the files of its own directory alone (features/tooling/pack-files.feature
//! packs one).

fn write(root: &std::path::Path, name: &str, bytes: &[u8]) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn a_modules_address_names_the_files_of_its_own_directory() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "Shapes/ring.png", b"not the module's");
    write(b.path(), "Shapes/qmldir", b"module Shapes\n");
    write(b.path(), "Shapes/dot.png", b"the module's");

    let pack = ljos::build::Options::new()
        .without_sources()
        .pack(&ljos::MapSource::new(), &[a.path(), b.path()])
        .unwrap();
    let source = ljos::MapSource::from_pack(&pack).unwrap();

    let carried: Vec<&str> = source.resources().map(|(key, _)| key).collect();
    assert_eq!(carried, ["Shapes/dot.png", "Shapes/ring.png"]);
    let named: Vec<(&str, &str)> = source.resource_addresses().collect();
    assert_eq!(named, [("qrc:/qt/qml/Shapes/dot.png", "Shapes/dot.png")]);
}

/// What a pack carries, by key, and the key at each of its addresses.
type Packed = (Vec<(String, Vec<u8>)>, Vec<(String, String)>);

/// The [`Packed`] of a pack of `dirs`.
fn packed(options: ljos::build::Options, dirs: &[&std::path::Path]) -> Packed {
    let pack = options
        .without_sources()
        .pack(&ljos::MapSource::new(), dirs)
        .unwrap();
    let source = ljos::MapSource::from_pack(&pack).unwrap();
    let carried = source
        .resources()
        .map(|(key, bytes)| (key.to_owned(), bytes.to_vec()))
        .collect();
    let named = source
        .resource_addresses()
        .map(|(address, key)| (address.to_owned(), key.to_owned()))
        .collect();
    (carried, named)
}

/// The bytes the pack serves at `address`.
fn at<'a>((carried, named): &'a Packed, address: &str) -> Option<&'a [u8]> {
    let (_, key) = named.iter().find(|(a, _)| a == address)?;
    carried
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, bytes)| bytes.as_slice())
}

#[test]
fn a_modules_file_at_a_path_another_directory_also_has_is_still_at_its_address() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "Shapes/dot.png", b"not the module's");
    write(b.path(), "Shapes/qmldir", b"module Shapes\n");
    write(b.path(), "Shapes/dot.png", b"the module's");

    let pack = packed(ljos::build::Options::new(), &[a.path(), b.path()]);

    assert_eq!(
        at(&pack, "qrc:/qt/qml/Shapes/dot.png"),
        Some(&b"the module's"[..]),
        "{pack:?}"
    );
    // The path itself is still the first directory's file.
    let plain = pack.0.iter().find(|(k, _)| k == "Shapes/dot.png");
    assert_eq!(
        plain.map(|(_, b)| b.as_slice()),
        Some(&b"not the module's"[..])
    );
}

#[test]
fn a_file_a_modules_build_keeps_at_a_path_another_directory_also_has_is_its_own() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "Shapes/t.csv", b"not the module's");
    write(b.path(), "Shapes/qmldir", b"module Shapes\n");
    write(
        b.path(),
        "Shapes/CMakeLists.txt",
        b"qt_add_qml_module(shapes URI Shapes RESOURCES t.csv)\n",
    );
    write(b.path(), "Shapes/t.csv", b"the module's");

    // Carrying no other files, only the module's is carried.
    let pack = packed(
        ljos::build::Options::new().without_files(),
        &[a.path(), b.path()],
    );
    assert_eq!(
        at(&pack, "qrc:/qt/qml/Shapes/t.csv"),
        Some(&b"the module's"[..]),
        "{pack:?}"
    );

    // Carrying csv files, the first directory's file has the path, and
    // the address still names the module's.
    let pack = packed(
        ljos::build::Options::new().with_files(["csv"]),
        &[a.path(), b.path()],
    );
    assert_eq!(
        at(&pack, "qrc:/qt/qml/Shapes/t.csv"),
        Some(&b"the module's"[..]),
        "{pack:?}"
    );
    let plain = pack.0.iter().find(|(k, _)| k == "Shapes/t.csv");
    assert_eq!(
        plain.map(|(_, b)| b.as_slice()),
        Some(&b"not the module's"[..])
    );
}

const SHAPES: &[u8] = b"module Shapes\nRing 1.0 Ring.qml\n";
const RING: &[u8] = b"import QtQuick\nItem {}\n";

#[test]
fn a_file_the_build_of_a_module_no_import_sees_keeps_has_no_address() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "Shapes/qmldir", SHAPES);
    write(root.path(), "Shapes/Ring.qml", RING);
    write(
        root.path(),
        "old/CMakeLists.txt",
        b"qt_add_qml_module(old_shapes URI Shapes RESOURCES icons/old.png)\n",
    );
    write(root.path(), "old/icons/old.png", b"the stand-in's");

    let pack = packed(ljos::build::Options::new(), &[root.path()]);

    assert_eq!(
        at(&pack, "qrc:/qt/qml/Shapes/icons/old.png"),
        None,
        "{pack:?}"
    );
    assert!(pack.0.iter().any(|(k, _)| k == "old/icons/old.png"));
}

#[test]
fn an_import_chooses_a_modules_directory_over_all_the_packed_ones() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "old/qmldir", SHAPES);
    write(a.path(), "old/Ring.qml", RING);
    write(
        a.path(),
        "old/CMakeLists.txt",
        b"qt_add_qml_module(old_shapes URI Shapes RESOURCES old.csv)\n",
    );
    write(a.path(), "old/old.csv", b"the stand-in's");
    write(a.path(), "old/dot.png", b"the stand-in's");
    write(b.path(), "Shapes/qmldir", SHAPES);
    write(b.path(), "Shapes/Ring.qml", RING);
    write(b.path(), "Shapes/dot.png", b"the module's");

    let pack = packed(ljos::build::Options::new(), &[a.path(), b.path()]);

    assert_eq!(
        at(&pack, "qrc:/qt/qml/Shapes/dot.png"),
        Some(&b"the module's"[..]),
        "{pack:?}"
    );
    assert_eq!(at(&pack, "qrc:/qt/qml/Shapes/old.csv"), None, "{pack:?}");
    assert!(pack.0.iter().any(|(k, _)| k == "old/old.csv"));
}

#[test]
fn a_nested_modules_address_is_its_own_files_not_its_parents() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "app/qmldir", b"module App\n");
    write(root.path(), "app/Sub/x.png", b"the parent's");
    write(root.path(), "sub/qmldir", b"module App.Sub\n");
    write(root.path(), "sub/x.png", b"the nested module's");

    let pack = packed(ljos::build::Options::new(), &[root.path()]);

    assert_eq!(
        at(&pack, "qrc:/qt/qml/App/Sub/x.png"),
        Some(&b"the nested module's"[..]),
        "{pack:?}"
    );
}

#[test]
fn a_file_a_later_directorys_module_lists_has_its_address() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "App/qmldir", b"module App\n");
    write(a.path(), "App/Sub/x.png", b"the parent's");
    write(b.path(), "App/Sub/qmldir", b"module App.Sub\n");
    write(
        b.path(),
        "App/Sub/CMakeLists.txt",
        b"qt_add_qml_module(sub URI App.Sub RESOURCES x.png)\n",
    );
    write(b.path(), "App/Sub/x.png", b"the nested module's");

    let pack = packed(ljos::build::Options::new(), &[a.path(), b.path()]);

    assert_eq!(
        at(&pack, "qrc:/qt/qml/App/Sub/x.png"),
        Some(&b"the nested module's"[..]),
        "{pack:?}"
    );
}

#[test]
fn a_file_carried_for_its_address_alone_is_registered_there_alone() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "Shapes/dot.png", b"not the module's");
    write(b.path(), "Shapes/qmldir", b"module Shapes\n");
    write(b.path(), "Shapes/dot.png", b"the module's");
    let pack = ljos::build::Options::new()
        .without_sources()
        .pack(&ljos::MapSource::new(), &[a.path(), b.path()])
        .unwrap();
    let engine = ljos::engine();

    ljos::register_pack_files(&engine, &ljos::MapSource::from_pack(&pack).unwrap());

    let platform = ljos_platform::Platform::of(&engine);
    let loaded = |url: &str| platform.resource(url).map(|bytes| bytes.to_vec());
    let address = "qrc:/qt/qml/Shapes/dot.png";
    assert_eq!(loaded(address), Some(b"the module's".to_vec()));
    assert_eq!(
        loaded("file:///Shapes/dot.png"),
        Some(b"not the module's".to_vec())
    );
    assert_eq!(loaded(&format!("file:///{address}")), None);
}

#[test]
fn a_file_a_build_lists_above_its_own_directory_is_carried_at_its_address() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "App/CMakeLists.txt",
        b"qt_add_qml_module(app URI App RESOURCES ../images/a.csv)\n",
    );
    write(root.path(), "images/a.csv", b"the listed one");

    let pack = packed(ljos::build::Options::new(), &[root.path()]);

    let carried: Vec<&str> = pack.0.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(carried, ["images/a.csv"]);
    assert_eq!(
        at(&pack, "qrc:/qt/qml/App/../images/a.csv"),
        Some(&b"the listed one"[..]),
        "{pack:?}"
    );
}

/// The bytes of the pack a build script writes of `root`.
fn built(root: &std::path::Path) -> Vec<u8> {
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("qml.pack");
    ljos::build::compile_dirs(&[root], |_| {}, &pack).unwrap();
    std::fs::read(&pack).unwrap()
}

#[test]
fn a_file_listed_above_its_module_is_found_by_the_url_its_qml_names_it_by() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "App/CMakeLists.txt",
        b"qt_add_qml_module(app URI App QML_FILES Main.qml RESOURCES ../images/a.csv)\n",
    );
    write(
        root.path(),
        "App/Main.qml",
        br#"import QtQml
QtObject {
    property string beside: Qt.resolvedUrl("../images/a.csv")
    property string listed: Qt.resolvedUrl("qrc:/qt/qml/App/../images/a.csv")
}
"#,
    );
    write(root.path(), "images/a.csv", b"the listed one");
    let pack = built(root.path());

    for base in [None, Some("qrc:/qt/qml")] {
        let mut source = ljos::MapSource::from_pack(&pack).unwrap();
        if let Some(base) = base {
            source = source.with_base_url(base);
        }
        let engine = ljos::engine();
        let made = ljos::create_root(&engine, source, "App/Main").unwrap();
        let platform = ljos_platform::Platform::of(&engine);
        for name in ["beside", "listed"] {
            let url = engine.read_by_name(made, name).to_js_string().to_string();
            assert_eq!(
                platform.resource(&url).as_deref(),
                Some(&b"the listed one"[..]),
                "{name} is {url}, with the base {base:?}"
            );
        }
    }
}

#[test]
fn a_pack_carries_the_program_each_shader_source_compiles_to() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "CMakeLists.txt",
        b"qt_add_resources(app s PREFIX /s FILES fx.frag)\n",
    );
    write(
        root.path(),
        "fx.frag",
        include_bytes!("../../../ljos_shader/defaults/default.frag"),
    );
    // A `.ljsh` the project made itself is carried as it is.
    write(root.path(), "own.frag", b"not GLSL a ShaderEffect reads");
    write(root.path(), "own.frag.ljsh", b"the project's own");
    // A Quick3D material's snippet is no ShaderEffect's program.
    write(
        root.path(),
        "snippet.frag",
        b"void MAIN() { FRAGCOLOR = vec4(1.0); }\n",
    );
    write(
        root.path(),
        "Main.qml",
        br#"import QtQuick
Item {
    ShaderEffect { width: 20; height: 20; fragmentShader: "qrc:/s/fx.frag" }
    ShaderEffect { width: 20; height: 20; fragmentShader: "own.frag" }
    property url snippet: "snippet.frag"
}
"#,
    );
    let pack = built(root.path());
    drop(root);

    let engine = ljos::engine();
    let source = ljos::MapSource::from_pack(&pack).unwrap();
    let carried: Vec<String> = source.resources().map(|(key, _)| key.to_owned()).collect();
    let by_key = source.resource_url("fx.frag.ljsh");
    let own = source.resource_url("own.frag.ljsh");
    ljos::create_root(&engine, source, "Main").unwrap();
    let platform = ljos_platform::Platform::of(&engine);
    // Found where a ShaderEffect looks for it: beside the source's URL.
    for url in [by_key.as_str(), "qrc:/s/fx.frag.ljsh"] {
        let bytes = platform
            .resource(url)
            .unwrap_or_else(|| panic!("{url} in {carried:?}"));
        let text = std::str::from_utf8(&bytes).unwrap();
        let compiled = ljos_shader::Compiled::from_artifact(text).unwrap();
        assert_eq!(compiled.stage, ljos_shader::Stage::Fragment, "{url}");
    }
    assert_eq!(
        platform.resource(&own).as_deref(),
        Some(&b"the project's own"[..])
    );
    assert!(
        !carried.iter().any(|key| key == "snippet.frag.ljsh"),
        "{carried:?}"
    );
}

#[test]
fn the_program_a_project_made_answers_at_its_sources_address() {
    let root = tempfile::tempdir().unwrap();
    // The build lists the source alone; the program beside it is the
    // project's, made by `ljos shaders`.
    write(
        root.path(),
        "CMakeLists.txt",
        b"qt_add_resources(app s PREFIX /s FILES fx.frag)\n",
    );
    let glsl = include_bytes!("../../../ljos_shader/defaults/default.frag");
    write(root.path(), "fx.frag", glsl);
    let own = ljos_shader::compile(
        std::str::from_utf8(glsl).unwrap(),
        ljos_shader::Stage::Fragment,
    )
    .unwrap()
    .to_artifact();
    write(root.path(), "fx.frag.ljsh", own.as_bytes());
    write(
        root.path(),
        "Main.qml",
        br#"import QtQuick
ShaderEffect { width: 20; height: 20; fragmentShader: "qrc:/s/fx.frag" }
"#,
    );
    let pack = built(root.path());
    drop(root);

    let engine = ljos::engine();
    let source = ljos::MapSource::from_pack(&pack).unwrap();
    let addresses: Vec<(String, String)> = source
        .resource_addresses()
        .map(|(address, key)| (address.to_owned(), key.to_owned()))
        .collect();
    ljos::create_root(&engine, source, "Main").unwrap();
    let platform = ljos_platform::Platform::of(&engine);
    // Where a ShaderEffect without the compiler looks for it, as it is.
    assert_eq!(
        platform.resource("qrc:/s/fx.frag.ljsh").as_deref(),
        Some(own.as_bytes()),
        "{addresses:?}"
    );
}

#[test]
fn a_shader_effect_compiles_the_source_its_pack_carries() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "CMakeLists.txt",
        b"qt_add_resources(app s PREFIX /s FILES fx.frag)\n",
    );
    write(
        root.path(),
        "fx.frag",
        include_bytes!("../../../ljos_shader/defaults/default.frag"),
    );
    write(
        root.path(),
        "Main.qml",
        br#"import QtQuick
ShaderEffect { width: 20; height: 20; fragmentShader: "qrc:/s/fx.frag" }
"#,
    );
    let pack = built(root.path());
    // The pack is all the program has.
    drop(root);

    let engine = ljos::engine();
    let source = ljos::MapSource::from_pack(&pack).unwrap();
    let effect = ljos::create_root(&engine, source, "Main").unwrap();
    let platform = ljos_platform::Platform::of(&engine);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while platform.awaited() > 0 && std::time::Instant::now() < until {
        platform.deliver(&engine);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    platform.deliver(&engine);

    assert_eq!(
        engine.read_by_name(effect, "status").to_number(),
        0.0,
        "{}",
        engine.read_by_name(effect, "log").to_js_string()
    );
}

/// A shader beside the QML that names it is carried by a default pack,
/// with nothing listing it: it is one of the [`ljos::build::FILE_KINDS`].
#[test]
fn a_shader_beside_its_qml_is_carried_by_a_default_pack() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "fx.frag",
        include_bytes!("../../../ljos_shader/defaults/default.frag"),
    );
    write(
        root.path(),
        "Main.qml",
        br#"import QtQuick
ShaderEffect { width: 20; height: 20; fragmentShader: "fx.frag" }
"#,
    );
    let pack = built(root.path());
    drop(root);

    let engine = ljos::engine();
    let source = ljos::MapSource::from_pack(&pack).unwrap();
    let effect = ljos::create_root(&engine, source, "Main").unwrap();
    let platform = ljos_platform::Platform::of(&engine);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while platform.awaited() > 0 && std::time::Instant::now() < until {
        platform.deliver(&engine);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    platform.deliver(&engine);

    assert_eq!(
        engine.read_by_name(effect, "status").to_number(),
        0.0,
        "{}",
        engine.read_by_name(effect, "log").to_js_string()
    );
}

/// A shader's source is carried compiled too, so a program built without
/// `shader-compile` draws it with no naga; one the project compiled
/// itself is carried as it is.
#[test]
fn a_pack_carries_each_shader_source_compiled_unless_it_has_its_own() {
    let root = tempfile::tempdir().unwrap();
    let wgsl = "@fragment fn fragment() -> @location(0) vec4f { return vec4f(ljos.opacity); }\n";
    write(root.path(), "fx.wgsl", wgsl.as_bytes());
    write(
        root.path(),
        "own.frag",
        include_bytes!("../../../ljos_shader/defaults/default.frag"),
    );
    write(root.path(), "own.frag.ljsh", b"the project's own");

    let pack = packed(ljos::build::Options::new(), &[root.path()]);

    let carried: Vec<&str> = pack.0.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        carried,
        ["fx.wgsl", "fx.wgsl.ljsh", "own.frag", "own.frag.ljsh"]
    );
    let artifact = |key: &str| {
        let (_, bytes) = pack.0.iter().find(|(k, _)| k == key).unwrap();
        String::from_utf8(bytes.clone()).unwrap()
    };
    let stages = ljos_shader::read_artifact(&artifact("fx.wgsl.ljsh")).unwrap();
    assert_eq!(
        stages,
        ljos_shader::compile_file("fx.wgsl", wgsl).unwrap().unwrap()
    );
    assert_eq!(artifact("own.frag.ljsh"), "the project's own");
}

#[test]
fn a_file_carried_for_its_address_alone_has_that_for_its_url() {
    let address = "qrc:/qt/qml/Shapes/dot.png";
    for source in [
        ljos::MapSource::new(),
        ljos::MapSource::new().with_base_url("qrc:/app"),
    ] {
        assert_eq!(source.resource_url(address), address);
    }
}
