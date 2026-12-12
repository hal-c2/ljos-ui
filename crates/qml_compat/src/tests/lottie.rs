//! Tests of Qt's Lottie player, `Qt.labs.lottieqt`, whose types `Ljos.Lottie`
//! has under their own names.

use super::*;

/// The import becomes `Ljos.Lottie`', on a line of its own, and nothing of
/// its types changes: an enum read through its type's name either.
#[test]
fn a_file_of_lottie_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    LottieAnimation { source: \"wave.json\"; loops: LottieAnimation.Infinite }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport Qt.labs.lottieqt\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Lottie\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport Qt.labs.lottieqt as A\nItem { A.LottieAnimation { } }\n"),
        lowered("import QtQuick\nimport Qt.labs.lottieqt\nItem { LottieAnimation { } }\n")
    );
}

/// Every type of `Qt.labs.lottieqt` the table describes is `Ljos.Lottie`', or
/// keeps a file that makes one.
#[test]
fn a_type_of_qt_labs_lottieqt_ljos_lottie_has_not_keeps_the_file() {
    let ljos = qt_types::module(LOTTIE).expect("Ljos.Lottie is described");
    let types = qt_types::native_types("Qt.labs.lottieqt").expect("Qt.labs.lottieqt is described");
    assert!(types.contains(&"LottieAnimation"), "{types:?}");
    // A value type's name starts in lower case, and is not written as an
    // object.
    for name in types
        .into_iter()
        .filter(|name| name.starts_with(char::is_uppercase))
    {
        let source = format!("import QtQuick\nimport Qt.labs.lottieqt\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(kept.to_string(), format!("`{name}` is not in {LOTTIE} yet"));
            }
            (has, other) => panic!("{name} (in Ljos.Lottie: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `Qt.labs.lottieqt`
/// names the module that takes its place.
#[test]
fn ljos_lottie_takes_the_place_of_qt_labs_lottieqt() {
    assert_eq!(crate::ljos_module_for("Qt.labs.lottieqt"), Some(LOTTIE));
    assert_eq!(crate::ljos_module_as_is("Qt.labs.lottieqt"), Some(LOTTIE));
}
