//! An application's own native types, imported by the QML the
//! application compiles with `App::qml_dir` (the `dev-qml` feature).
//!
//! The compiler's table of types does not know an application's
//! natives (ARCHITECTURE.md D1), so the table-only
//! `ljos::dev::compile_dir` still cannot compile this directory's
//! root — pinned below. `compile_dir_with` and `App::qml_dir` snapshot the
//! natives an Engine has registered (for `App`, the modules
//! `register`ed before the `qml_dir` call) and compile against
//! them, so `import Example` works with no oracle named by the user.

use ljos::prelude::*;

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Counter")]
pub struct Counter {
    #[ljos(notify)]
    pub count: i32,
}

#[ljos_impl]
impl Counter {
    #[ljos(signal)]
    fn bumped();

    #[ljos(invokable)]
    fn increment(cx: &Cx) -> Result<(), EngineError> {
        let n = cx.get(Counter::COUNT)?;
        cx.set(Counter::COUNT, n + 1)
    }
}

fn register(engine: &Engine) {
    engine.register_module(ljos::module!("Example" 1.0 => [Counter]));
}

const MAIN: &str = r#"
import QtQuick
import Example
Item {
    Counter { id: counter; count: 41 }
    property int seen: counter.count
    function bump() { counter.increment() }
}
"#;

fn qml_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), MAIN).unwrap();
    dir
}

fn number(engine: &Engine, obj: ObjectId, name: &str) -> f64 {
    engine.read_by_name(obj, name).to_number()
}

#[test]
fn register_then_qml_dir_imports_the_native_type() {
    let dir = qml_dir();
    let (engine, root) = ljos::App::new("Test")
        .register(register)
        .qml_dir(dir.path(), "Main")
        .unwrap()
        .build()
        .unwrap();
    // The native object exists with the property the QML gave it,
    // and its method runs through the root.
    assert_eq!(number(&engine, root, "seen"), 41.0);
    engine.invoke_by_name(root, "bump", &[]).unwrap();
    assert_eq!(number(&engine, root, "seen"), 42.0);
}

#[test]
fn compile_dir_with_compiles_against_the_engines_natives() {
    let dir = qml_dir();
    let engine = ljos::engine();
    register(&engine);
    let source = ljos::dev::compile_dir_with(dir.path(), &engine).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_eq!(number(&engine, root, "seen"), 41.0);
}

#[test]
fn compile_dir_stays_table_only_and_does_not_know_the_native_type() {
    let dir = qml_dir();
    // The file is recorded as not compiling; making it says why.
    let source = ljos::dev::compile_dir(dir.path()).unwrap();
    let engine = ljos::engine();
    register(&engine);
    let err = ljos::create_root(&engine, source, "Main")
        .unwrap_err()
        .to_string();
    assert!(err.contains("`Counter` is not a type"), "{err}");

    let err = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail)
        .unwrap_err()
        .to_string();
    assert!(err.contains("did not compile"), "{err}");
    assert!(err.contains("`Counter` is not a type"), "{err}");
}

#[test]
fn qml_dir_before_register_fails_where_the_root_is_made() {
    let dir = qml_dir();
    // The module is registered only after `qml_dir` runs, so the
    // snapshot has no `Example` in it: an ordinary compile error,
    // recorded, which making the root reports — not a panic.
    let app = ljos::App::new("Test")
        .qml_dir(dir.path(), "Main")
        .unwrap()
        .register(register);
    let err = app.build().err().unwrap().to_string();
    assert!(err.contains("`Counter` is not a type"), "{err}");

    // Strict, the same mistake fails `qml_dir` itself.
    let err = match ljos::App::new("Test")
        .qml_errors(ljos::dev::OnError::Fail)
        .qml_dir(dir.path(), "Main")
    {
        Ok(_) => panic!("a strict qml_dir before register compiled"),
        Err(err) => err.to_string(),
    };
    assert!(err.contains("did not compile"), "{err}");
    assert!(err.contains("`Counter` is not a type"), "{err}");
}

#[test]
fn build_compiles_ahead_of_time_against_the_natives_into_a_pack() {
    let dir = qml_dir();
    let out = tempfile::tempdir().unwrap();
    let pack = out.path().join("qml.pack");
    ljos::build::compile_dir(dir.path(), register, &pack).unwrap();
    // What the program does with `include_qml!`, from the bytes.
    let source = ljos::MapSource::from_pack(&std::fs::read(&pack).unwrap()).unwrap();
    let (engine, root) = ljos::App::new("Test")
        .register(register)
        .source(source)
        .root("Main")
        .build()
        .unwrap();
    assert_eq!(number(&engine, root, "seen"), 41.0);

    // What ships is clean: without the natives the build fails.
    let err = ljos::build::compile_dir(dir.path(), |_| {}, &pack)
        .unwrap_err()
        .to_string();
    assert!(err.contains("`Counter` is not a type"), "{err}");

    // A pack cut short is a broken build, not an empty program.
    let bytes = std::fs::read(&pack).unwrap();
    assert!(ljos::MapSource::from_pack(&bytes[..bytes.len() - 1]).is_err());
}
