//! Tests of Qt's media module, `QtMultimedia`, whose types `Ljos.Media`
//! has under their own names.

use super::*;

/// The import becomes `Ljos.Media`'s, on a line of its own, and nothing of
/// the player changes: an enum read through its type's name either.
#[test]
fn a_file_of_media_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    MediaPlayer {\n\
        source: \"clip.webm\"\n\
        audioOutput: AudioOutput { }\n\
        videoOutput: output\n\
        onMetaDataChanged: console.log(metaData.stringValue(MediaMetaData.Title))\n\
    }\n\
    VideoOutput { id: output; anchors.fill: parent }\n\
    SoundEffect { source: \"beep.wav\" }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtMultimedia\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Media\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtMultimedia as M\nItem { M.SoundEffect { } }\n"),
        lowered("import QtQuick\nimport QtMultimedia\nItem { SoundEffect { } }\n")
    );
}

/// A file in Ljós's API that imports `QtMultimedia` is the checker's
/// rename's to rewrite (`ljos_compiler::rename::qt_imports`), not the
/// pass's: beside `Ljos.Ui`, whose types Qt's name otherwise, it is not
/// lowered.
#[test]
fn a_file_in_ljos_api_beside_media_is_not_lowered() {
    assert!(!matches!(
        lower(
            "import Ljos.Ui\nimport QtMultimedia\nItem { MediaPlayer { } }\n",
            &no_locals
        ),
        Outcome::Lowered(_)
    ));
}

/// Every type of `QtMultimedia` the table describes is `Ljos.Media`'s, or
/// keeps a file that makes one.
#[test]
fn a_type_of_qt_multimedia_ljos_media_has_not_keeps_the_file() {
    let media = qt_types::module(MEDIA).expect("Ljos.Media is described");
    let types = qt_types::native_types("QtMultimedia").expect("QtMultimedia is described");
    assert!(types.contains(&"MediaPlayer"), "{types:?}");
    for name in types {
        let source = format!("import QtQuick\nimport QtMultimedia\nItem {{ {name} {{ }} }}\n");
        match (media.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(kept.to_string(), format!("`{name}` is not in {MEDIA} yet"));
            }
            (has, other) => panic!("{name} (in Ljos.Media: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtMultimedia`
/// names the module that takes its place.
#[test]
fn ljos_media_takes_the_place_of_qt_multimedia() {
    assert_eq!(crate::ljos_module_for("QtMultimedia"), Some(MEDIA));
    assert_eq!(crate::ljos_module_as_is("QtMultimedia"), Some(MEDIA));
}

/// A type `Ljos.Media` has not built is the one that keeps a file's
/// `import QtMultimedia`; one it has, or that another module has, is not.
#[test]
fn ljos_media_lacks_the_recorder_alone() {
    assert!(crate::ljos_module_lacks("QtMultimedia", "MediaRecorder"));
    assert!(!crate::ljos_module_lacks("QtMultimedia", "MediaPlayer"));
    assert!(!crate::ljos_module_lacks("QtMultimedia", "Item"));
    assert!(!crate::ljos_module_lacks(
        "QtQuick.Controls",
        "MediaRecorder"
    ));
}
