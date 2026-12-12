//! Tests of Qt's SQLite storage, `QtQuick.LocalStorage`, whose singleton
//! `Ljos.LocalStorage` has under its own name.

use super::*;

/// The import becomes `Ljos.LocalStorage`', on a line of its own, and
/// nothing of the singleton changes, imported under a name or not.
#[test]
fn a_file_of_local_storage_lowers_with_its_singleton_as_it_is() {
    let body = "Item {\n\
    function open() { return LocalStorage.openDatabaseSync(\"notes\", \"1.0\", \"Notes\", 1000) }\n\
}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport QtQuick.LocalStorage\n{body}"
        )),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.LocalStorage\n{body}")
    );
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport QtQuick.LocalStorage as S\n{}",
            body.replace("LocalStorage.", "S.LocalStorage.")
        )),
        lowered(&format!(
            "import QtQuick\nimport QtQuick.LocalStorage\n{body}"
        ))
    );
}

/// Every type of `QtQuick.LocalStorage` the table describes is
/// `Ljos.LocalStorage`', or keeps a file that makes one.
#[test]
fn a_type_of_qtquick_localstorage_ljos_localstorage_has_not_keeps_the_file() {
    let ljos = qt_types::module(LOCAL_STORAGE).expect("Ljos.LocalStorage is described");
    let types =
        qt_types::native_types("QtQuick.LocalStorage").expect("QtQuick.LocalStorage is described");
    assert!(types.contains(&"LocalStorage"), "{types:?}");
    // A value type's name starts in lower case, and is not written as an
    // object.
    for name in types
        .into_iter()
        .filter(|name| name.starts_with(char::is_uppercase))
    {
        let source =
            format!("import QtQuick\nimport QtQuick.LocalStorage\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {LOCAL_STORAGE} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.LocalStorage: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtQuick.LocalStorage`
/// names the module that takes its place.
#[test]
fn ljos_localstorage_takes_the_place_of_qtquick_localstorage() {
    assert_eq!(
        crate::ljos_module_for("QtQuick.LocalStorage"),
        Some(LOCAL_STORAGE)
    );
    assert_eq!(
        crate::ljos_module_as_is("QtQuick.LocalStorage"),
        Some(LOCAL_STORAGE)
    );
}
