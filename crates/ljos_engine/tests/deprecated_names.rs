// rename-qml: keep-file
//! The names from before the rename away from "QML" (scripts/rename-qml.py)
//! still build for one release: a crate written against them compiles and
//! its type works. Nothing else in the workspace uses them, so this is what
//! notices a forwarder or alias that went missing before a dependent does.
#![allow(deprecated)]

use ljos_engine::{
    Engine, QmlList, QmlObject, QmlText, QmlTextCompiler, QmlTextError, QmlType, Version, qml_impl,
};

#[derive(Debug, Default, QmlObject)]
#[qml(module = "Old", name = "Counter")]
pub struct Counter {
    #[qml(notify)]
    pub count: i32,
}

#[qml_impl]
impl Counter {
    #[qml(invokable)]
    fn twice(&self) -> i32 {
        self.count * 2
    }
}

/// The new spellings and the old ones are the same items.
fn same_as_new(_: &dyn ljos_engine::LjosObject) {}

#[test]
fn a_type_written_with_the_old_names_works() {
    let e = Engine::new();
    e.register_module(ljos_engine::module!("Old" 1.0 => [Counter]));
    let c = e.create_by_name("Old", "Counter", None).unwrap();
    e.set(c, Counter::COUNT, 3).unwrap();
    assert_eq!(e.get(c, Counter::COUNT), Ok(3));
    assert_eq!(<Counter as QmlType>::static_meta().name, "Counter");
    same_as_new(&Counter::default());
}

#[test]
fn the_old_aliases_name_the_new_types() {
    let list: QmlList = ljos_engine::LjosList::default();
    let _: &ljos_engine::LjosList = &list;
    let err: QmlTextError = ljos_engine::ComponentTextError {
        line: 1,
        column: 1,
        message: String::new(),
    };
    assert_eq!(err.line, 1);
    let _: Option<QmlTextCompiler> = None;
    fn takes(_: QmlText<'_>) {}
    let _ = takes;
}

#[test]
fn the_old_engine_methods_forward() {
    let e = Engine::new();
    e.set_qml_text_compiler(None);
    assert!(
        e.register_qml_type("Old", Version { major: 1, minor: 0 }, "nowhere/Counter")
            .is_err()
    );
}
