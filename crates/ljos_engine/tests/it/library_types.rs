//! A type of a module written in a library file that does not load: the
//! module no longer has it, and whoever asks for it is told why the file
//! did not load (features/components/library-types-that-do-not-load.feature).

use crate::support;

use ljos_engine::{EngineError, Value, Version};
use support::{compile, engine};

/// An engine whose module `Kit` has the type `Badge`, written in a file
/// the library carries compiled for an IR version no engine reads, as a
/// library built before the engine was would.
fn with_stale_badge() -> support::Harness {
    let h = engine();
    let mut library = compile(&[("Kit/Badge", "import QtQuick\nItem { }\n")]);
    let mut stale = ljos_engine::ComponentSource::load(&library, "Kit/Badge")
        .expect("compiled")
        .as_ref()
        .clone();
    stale.version = 0;
    library.insert("Kit/Badge", stale);
    h.engine.add_component_library(library);
    h.engine
        .register_file_type("Kit", Version::new(1, 0), "Kit/Badge")
        .expect("the library has the file");
    h
}

fn not_loaded(err: &EngineError) {
    let EngineError::TypeNotLoaded {
        uri,
        name,
        file,
        cause,
    } = err
    else {
        panic!("not a type whose file did not load: {err:?}");
    };
    assert_eq!((uri.as_str(), name.as_str()), ("Kit", "Badge"));
    assert!(file.contains("Kit/Badge"), "{file}");
    assert!(
        cause.to_string().contains("compiled for IR version 0"),
        "{cause}"
    );
    let said = err.to_string();
    assert!(
        said.starts_with("type \"Badge\" is not in module \"Kit\": its file"),
        "{said}"
    );
    assert!(said.contains("compiled for IR version 0"), "{said}");
}

#[test]
fn a_type_whose_file_does_not_load_is_missing_with_the_files_reason() {
    let h = with_stale_badge();
    let err = h
        .engine
        .create_by_name("Kit", "Badge", None)
        .expect_err("the file does not load");
    not_loaded(&err);
    // The file is named once, where the error says why.
    assert_eq!(err.to_string().matches("Kit/Badge").count(), 1, "{err}");
}

/// The first lookup lets go of the type; the next finds nothing to load
/// and is told the same reason.
#[test]
fn a_later_lookup_of_the_type_is_told_the_same_reason() {
    let h = with_stale_badge();
    let first = h.engine.create_by_name("Kit", "Badge", None).unwrap_err();
    let again = h.engine.create_by_name("Kit", "Badge", None).unwrap_err();
    not_loaded(&again);
    assert_eq!(first, again);
    let warned: Vec<String> = h
        .warnings()
        .into_iter()
        .filter(|w| w.contains("Kit.Badge"))
        .collect();
    assert_eq!(warned.len(), 1, "{warned:?}");
}

#[test]
fn a_type_registered_again_is_no_longer_missing() {
    let h = with_stale_badge();
    h.engine.create_by_name("Kit", "Badge", None).unwrap_err();
    h.engine
        .add_component_library(compile(&[("Fresh/Badge", "import QtQuick\nItem { }\n")]));
    h.engine
        .register_file_type("Kit", Version::new(1, 0), "Fresh/Badge")
        .unwrap();
    h.engine.create_by_name("Kit", "Badge", None).unwrap();
}

#[test]
fn a_name_the_module_never_had_is_only_missing() {
    let h = with_stale_badge();
    h.engine.create_by_name("Kit", "Badge", None).unwrap_err();
    let err = h.engine.create_by_name("Kit", "Label", None).unwrap_err();
    assert!(matches!(err, EngineError::UnknownType { .. }), "{err:?}");
}

#[test]
fn create_component_by_module_and_name_says_why_the_file_did_not_load() {
    let h = with_stale_badge();
    let said = h
        .engine
        .eval_js("Qt.createComponent(\"Kit\", \"Badge\").errorString()")
        .unwrap();
    let Value::String(said) = said else {
        panic!("{said:?}");
    };
    assert!(
        said.starts_with(
            "<Unknown File>: Module \"Kit\" contains no type named \"Badge\": its file"
        ),
        "{said}"
    );
    assert!(said.contains("compiled for IR version 0"), "{said}");
}
