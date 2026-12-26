//! An application's QML compiled ahead of time against the type dump
//! file its own test writes: the build step reads the file and runs none
//! of the application's code, and a member the native types do not have
//! fails the build.

use ljos::prelude::*;

#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Example",
    name = "Counter",
    enums = counter_enums,
    attached = Tally
)]
pub struct Counter {
    #[ljos(notify)]
    pub count: i32,
    #[ljos(notify)]
    pub label: Atom,
    #[ljos(group)]
    pub limits: Limits,
}

/// `Counter`'s `limits` group: a type of the application's that no module
/// exports by name.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "CounterLimits", uncreatable)]
pub struct Limits {
    #[ljos(notify)]
    pub max: i32,
}

/// What `Counter.` attaches to an object.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "CounterTally", uncreatable)]
pub struct Tally {
    #[ljos(notify)]
    pub weight: i32,
}

#[ljos_impl]
impl Tally {
    #[ljos(signal)]
    fn tallied();
}

fn counter_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![("Step", vec![("One", 1), ("Ten", 10)])]
}

#[ljos_impl]
impl Counter {
    #[ljos(signal)]
    fn bumped(by: i32);

    #[ljos(invokable)]
    fn increment(cx: &Cx) -> Result<(), EngineError> {
        let n = cx.get(Counter::COUNT)?;
        cx.set(Counter::COUNT, n + 1)
    }

    #[ljos(invokable)]
    fn total(cx: &Cx) -> Result<i32, EngineError> {
        cx.get(Counter::COUNT)
    }
}

/// A native singleton: a file reads its members and makes none.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Settings")]
#[ljos_singleton]
pub struct Settings {
    #[ljos(notify)]
    pub start: i32,
}

fn register(engine: &Engine) {
    engine.register_module(ljos::module!("Example" 1.0 => [Counter]));
    engine.register_singleton::<Settings>("Example", Version::new(1, 0));
}

const MAIN: &str = r#"
import QtQuick
import Example
Item {
    Counter {
        id: counter
        count: 41 + Settings.start
        label: "n"
        limits.max: 100
        onBumped: (by) => counter.count += by
        onCountChanged: root.changes++
    }
    id: root
    property int changes: 0
    property int seen: counter.count + 1
    property int step: Counter.Ten
    Counter.weight: 2
    Counter.onTallied: changes++
}
"#;

/// A QML directory with `Main.qml` holding `main`, and the type dump
/// file written beside it as the application's test writes it.
fn project(main: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("qml")).unwrap();
    std::fs::write(dir.path().join("qml/Main.qml"), main).unwrap();
    let dump = ljos::types::dump(register);
    std::fs::write(dir.path().join("ljostypes.json"), dump.to_json()).unwrap();
    dir
}

/// The build's error, where a build that succeeds is the failure.
fn build_error(dir: &tempfile::TempDir) -> String {
    // Not `expect_err`, which would print the whole pack.
    match compile(dir) {
        Ok(_) => panic!("the build succeeded"),
        Err(e) => e,
    }
}

fn compile(dir: &tempfile::TempDir) -> Result<Vec<u8>, String> {
    let pack = dir.path().join("qml.pack");
    ljos::build::compile_dir_with_types(
        &dir.path().join("qml"),
        &dir.path().join("ljostypes.json"),
        &pack,
    )
    .map_err(|e| e.to_string())?;
    Ok(std::fs::read(pack).unwrap())
}

#[test]
fn the_dump_holds_the_applications_types_and_not_the_toolkits() {
    let dump = ljos::types::dump(register);
    let names: Vec<(&str, &str)> = dump
        .modules
        .iter()
        .flat_map(|m| m.types.iter().map(|t| (m.uri.as_str(), t.name.as_str())))
        .collect();
    assert_eq!(names, [("Example", "Counter"), ("Example", "Settings")]);
    let settings = &dump.modules[0].types[1];
    assert!(settings.singleton);
    let text = dump.to_json();
    assert_eq!(ljos::types::TypeDump::from_json(&text).unwrap(), dump);
}

#[test]
fn qml_compiled_against_the_dump_runs_with_the_native_types() {
    let dir = project(MAIN);
    let pack = compile(&dir).unwrap();
    let (engine, root) = ljos::App::new("Ahead of time")
        .register(register)
        .source(ljos::MapSource::from_pack(&pack).unwrap())
        .root("Main")
        .build()
        .unwrap();
    assert_eq!(engine.read_by_name(root, "seen").to_number(), 42.0);
    assert_eq!(engine.read_by_name(root, "step").to_number(), 10.0);
}

/// What a native method gives is the type the dump records for it, not
/// `unknown`: a file in Ljós's API that takes it as that type builds, and
/// one that takes it as another type fails the build.
#[test]
fn a_native_method_gives_the_type_the_dump_records() {
    let total = |binding: &str| {
        let dir = project(MAIN);
        std::fs::write(
            dir.path().join("qml/Total.ljos"),
            format!(
                "import Ljos.Ui\nimport Example\n\nItem {{\n    Counter {{ id: counter }}\n    property int seen: {binding}\n}}\n"
            ),
        )
        .unwrap();
        dir
    };
    compile(&total("counter.total() + 1")).unwrap();
    let err = build_error(&total("counter.total().length"));
    assert!(err.contains("length"), "{err}");
}

#[test]
fn a_property_the_native_type_lacks_fails_the_build() {
    let dir = project(&MAIN.replace("label: \"n\"", "lable: \"n\""));
    let err = build_error(&dir);
    assert!(err.contains("lable"), "{err}");
}

#[test]
fn a_signal_the_native_type_lacks_fails_the_build() {
    let dir = project(&MAIN.replace("onBumped:", "onBumpd:"));
    let err = build_error(&dir);
    assert!(err.contains("onBumpd"), "{err}");
}

#[test]
fn an_enum_key_the_native_type_lacks_fails_the_build() {
    let dir = project(&MAIN.replace("Counter.Ten", "Counter.Eleven"));
    let err = build_error(&dir);
    assert!(err.contains("Eleven"), "{err}");
}

#[test]
fn a_member_of_a_singleton_the_native_type_lacks_fails_the_build() {
    let dir = project(&MAIN.replace("Settings.start", "Settings.strat"));
    let err = build_error(&dir);
    assert!(err.contains("Settings.strat"), "{err}");
}

#[test]
fn a_member_of_a_native_group_the_type_lacks_fails_the_build() {
    let dir = project(&MAIN.replace("limits.max:", "limits.mx:"));
    let err = build_error(&dir);
    assert!(err.contains("`limits.mx`"), "{err}");
}

#[test]
fn a_member_of_a_native_attached_type_it_lacks_fails_the_build() {
    let dir = project(&MAIN.replace("Counter.weight:", "Counter.wieght:"));
    let err = build_error(&dir);
    assert!(err.contains("`Counter.wieght`"), "{err}");
    let dir = project(&MAIN.replace("Counter.onTallied:", "Counter.onTalied:"));
    let err = build_error(&dir);
    assert!(err.contains("`Counter.onTalied`"), "{err}");
}

#[test]
fn the_live_engine_build_checks_groups_and_attached_types_too() {
    let dir = project(&MAIN.replace("limits.max:", "limits.mx:"));
    let err = ljos::build::compile_dir(
        &dir.path().join("qml"),
        register,
        &dir.path().join("qml.pack"),
    )
    .expect_err("the build succeeded")
    .to_string();
    assert!(err.contains("`limits.mx`"), "{err}");
}

#[test]
fn a_component_built_on_a_native_type_is_checked_as_the_type() {
    let dir = project(MAIN);
    std::fs::write(
        dir.path().join("qml/BigCounter.qml"),
        "import Example\nCounter { property int big: 100 }\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("qml/Use.qml"),
        "import QtQuick\nItem { BigCounter { big: 1; count: 2; lable: \"x\" } }\n",
    )
    .unwrap();
    let err = build_error(&dir);
    assert!(
        err.contains("`lable` is not a property of `BigCounter`"),
        "{err}"
    );
    assert!(!err.contains("`big`") && !err.contains("`count`"), "{err}");
}

#[test]
fn the_build_against_a_live_engine_checks_the_same() {
    let dir = project(&MAIN.replace("label: \"n\"", "lable: \"n\""));
    let err = ljos::build::compile_dir(
        &dir.path().join("qml"),
        register,
        &dir.path().join("qml.pack"),
    )
    .expect_err("the build succeeded")
    .to_string();
    assert!(err.contains("lable"), "{err}");
}

/// A method added to the Rust and called from a file in Ljós's API
/// before the dump is written again: the checker cannot know the method
/// yet, and the build's error says which file is behind and what writes it.
#[test]
fn a_method_the_dump_lacks_fails_the_build_and_says_how_to_write_it() {
    let dir = project(MAIN);
    std::fs::write(
        dir.path().join("qml/Bump.ljos"),
        "import Ljos.Ui\nimport Example\n\nItem {\n    Counter { id: counter }\n    function bump(): void { counter.reset(2) }\n}\n",
    )
    .unwrap();
    let err = build_error(&dir);
    assert!(err.contains("reset"), "{err}");
    assert!(err.contains("ljostypes.json"), "{err}");
    assert!(
        err.contains("LJOS_TYPES=write cargo test --no-fail-fast"),
        "{err}"
    );
}

#[test]
fn a_missing_dump_says_how_to_write_it() {
    let dir = project(MAIN);
    std::fs::remove_file(dir.path().join("ljostypes.json")).unwrap();
    let err = build_error(&dir);
    assert!(err.contains("LJOS_TYPES=write"), "{err}");
}

#[test]
fn check_file_accepts_a_current_dump_and_names_a_stale_one() {
    let dir = project(MAIN);
    let file = dir.path().join("ljostypes.json");
    ljos::types::check_file(&file, register).unwrap();
    // The application has grown a type the file does not describe.
    let err = ljos::types::check_file(&file, |e: &Engine| {
        register(e);
        e.register_module(ljos::module!("Example.More" 1.0 => [Counter]));
    })
    .unwrap_err();
    assert!(
        matches!(err, ljos::types::TypesError::Stale { .. }),
        "{err:?}"
    );
    assert!(err.to_string().contains("LJOS_TYPES=write"), "{err}");
}

/// A functional block (ADR 0003): its members are a type's like any other,
/// and the dump marks it so a block registry can list it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Example",
    name = "Player",
    block,
    category = "Media",
    summary = "Plays one source"
)]
pub struct Player {
    #[ljos(notify, readonly)]
    pub playing: bool,
}

/// A block that says nothing of itself for a palette.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Clock", block)]
pub struct Clock {
    #[ljos(notify, readonly)]
    pub now: i32,
}

#[test]
fn a_block_is_marked_in_the_dump_and_no_other_type_is() {
    let dump = ljos::types::dump(|engine| {
        engine.register_module(ljos::module!("Example" 1.0 => [Counter, Player, Clock]));
    });
    let blocks: Vec<(&str, Option<&ljos::types::BlockEntry>)> = dump.modules[0]
        .types
        .iter()
        .map(|t| (t.name.as_str(), t.block.as_ref()))
        .collect();
    let player = ljos::types::BlockEntry {
        category: Some("Media".into()),
        summary: Some("Plays one source".into()),
    };
    assert_eq!(
        blocks,
        [
            ("Counter", None),
            ("Player", Some(&player)),
            ("Clock", Some(&ljos::types::BlockEntry::default())),
        ]
    );
    let text = dump.to_json();
    assert_eq!(ljos::types::TypeDump::from_json(&text).unwrap(), dump);
    // Only the blocks carry the key, so a dump without blocks is the text
    // it always was.
    assert_eq!(text.matches("\"block\"").count(), 2, "{text}");
    assert!(text.contains("\"block\": {}"), "{text}");
}

#[test]
fn a_dump_without_blocks_has_no_block_key() {
    let text = ljos::types::dump(register).to_json();
    assert!(!text.contains("\"block\""), "{text}");
}

/// A native block whose slot holds `Ljos.Blocks` contributions.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Toolbar", block)]
pub struct Toolbar {
    #[ljos(notify, list, holds = "Ljos.Blocks.Contribution")]
    pub tools: LjosList,
    #[ljos(notify)]
    pub title: Atom,
}

#[test]
fn a_list_of_contributions_is_a_slot_to_a_block_registry() {
    let dump = ljos::types::dump(|engine| {
        engine.register_module(ljos::module!("Example" 1.0 => [Toolbar]));
    });
    let registry = ljos_blocks::BlockRegistry::from_type_dump(&dump.to_json()).unwrap();
    let toolbar = registry
        .get("Example", "Toolbar")
        .expect("Toolbar is a block");
    let slots: Vec<(&str, &str)> = toolbar
        .slots
        .iter()
        .map(|s| (s.name.as_str(), s.accepts.as_str()))
        .collect();
    assert_eq!(slots, [("tools", "Contribution")]);
    assert!(toolbar.inputs.iter().any(|i| i.name == "title"));
    assert!(toolbar.inputs.iter().all(|i| i.name != "tools"));
}

/// An application's own library of QML files: `Kit.Palette` says
/// `pragma Singleton`, `Kit.Swatch` does not.
fn register_kit(engine: &Engine) {
    let mut project = ljos_compiler::Project::new(ljos_front::QtTypeOracle);
    project.add(
        "Kit/Palette",
        "pragma Singleton\nimport QtQml\nQtObject {\n    property string accent: \"teal\"\n}\n",
    );
    project.add("Kit/Swatch", "import QtQml\nQtObject { }\n");
    let mut library = ljos::MapSource::new();
    for key in ["Kit/Palette", "Kit/Swatch"] {
        let c = ljos_compiler::compile_file(&project, key).unwrap_or_else(|d| panic!("{d:?}"));
        assert!(!c.has_errors(), "{key}: {:?}", c.diagnostics);
        library.insert(key, c.file);
    }
    engine.add_component_library(library);
    for key in ["Kit/Palette", "Kit/Swatch"] {
        engine
            .register_file_type("Kit", Version::new(1, 0), key)
            .unwrap();
    }
}

/// `main` in a QML directory beside the dump of [`register_kit`].
fn kit_project(main: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("qml")).unwrap();
    std::fs::write(dir.path().join("qml/Main.qml"), main).unwrap();
    let dump = ljos::types::dump(register_kit);
    std::fs::write(dir.path().join("ljostypes.json"), dump.to_json()).unwrap();
    dir
}

/// A singleton written in QML is one object, as a native one is. The
/// build reads only the dump, so the dump has to say so: without it a
/// file that declares `Palette { }` built, and made an object nothing of
/// the declaration reached, where Qt refuses the file (#973).
#[test]
fn the_dump_says_which_library_files_are_singletons() {
    let dump = ljos::types::dump(register_kit);
    let kit = dump.modules.iter().find(|m| m.uri == "Kit").expect("Kit");
    let singleton_file = |name: &str| {
        let ty = kit.types.iter().find(|t| t.name == name).expect(name);
        (ty.singleton, ty.singleton_file)
    };
    assert_eq!(singleton_file("Palette"), (false, true));
    assert_eq!(singleton_file("Swatch"), (false, false));
    let text = dump.to_json();
    assert_eq!(text.matches("\"singletonFile\"").count(), 1, "{text}");
    assert_eq!(ljos::types::TypeDump::from_json(&text).unwrap(), dump);
}

#[test]
fn a_build_refuses_an_object_of_a_library_singleton_file() {
    let dir = kit_project("import QtQuick\nimport Kit\nItem {\n    Palette { }\n}\n");
    let err = build_error(&dir);
    assert!(
        err.contains("Composite Singleton Type Palette is not creatable."),
        "{err}"
    );

    // Its members are read from the one object, and a file of the library
    // that is not a singleton is still made.
    let dir = kit_project(
        "import QtQuick\nimport Kit\nItem {\n    property string accent: Palette.accent\n    Swatch { }\n}\n",
    );
    compile(&dir).unwrap_or_else(|e| panic!("{e}"));
}

/// A type dump describes every type of every module, so it reads every
/// file of every QML-written type (each control of each style). Kept,
/// those files were most of what `ljos observe` held, which builds its
/// type oracle from a dump (#1456): each is let go of once its type is
/// described.
#[test]
fn a_type_dump_keeps_no_library_file_it_read_only_to_describe() {
    let engine = ljos::engine();
    let _ = engine.type_dump();
    assert_eq!(engine.compiled_memory().files, 0);
}

/// A file let go of after the dump is read again when an object of its
/// type is made, and the object is of the type the dump described.
#[test]
fn a_library_file_let_go_of_after_a_dump_makes_the_type_it_described() {
    let engine = ljos::engine();
    let mut project = ljos_compiler::Project::new(ljos_front::QtTypeOracle);
    project.add(
        "Kit/Badge",
        "import QtQml\nQtObject {\n    property int size: 3\n}\n",
    );
    project.add("Main", "import QtQml\nimport Kit\nBadge { size: 4 }\n");
    project.add_type("Kit", "Badge", "Kit/Badge");
    let compiled = |key: &str| {
        let c = ljos_compiler::compile_file(&project, key).unwrap_or_else(|d| panic!("{d:?}"));
        assert!(!c.has_errors(), "{key}: {:?}", c.diagnostics);
        c.file
    };
    let mut library = ljos::MapSource::new();
    library.insert("Kit/Badge", compiled("Kit/Badge"));
    engine.add_component_library(library);
    engine
        .register_file_type("Kit", Version::new(1, 0), "Kit/Badge")
        .unwrap();
    let _ = engine.type_dump();
    assert_eq!(engine.compiled_memory().files, 0);
    let badge = engine.lookup_type("Kit", "Badge").expect("Badge");
    let mut app = ljos::MapSource::new();
    app.insert("Main", compiled("Main"));
    engine.set_component_source(app);
    let root = engine.create_from_url("Main", None, Vec::new()).unwrap();
    let meta = engine.meta_of(root).expect("made");
    let base = meta.base.as_ref().expect("Main derives from Badge");
    assert!(MetaRef::ptr_eq(base, &badge));
    assert_eq!(engine.library_key_of(&badge).as_deref(), Some("Kit/Badge"));
}
