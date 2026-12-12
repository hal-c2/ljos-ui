//! Tests of Qt's PDF documents, `QtQuick.Pdf`, whose types `Ljos.Pdf` has
//! under their own names.

use super::*;

/// The import becomes `Ljos.Pdf`'s, on a line of its own, and nothing of
/// the document or its viewer changes.
#[test]
fn a_file_of_a_pdf_document_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    PdfDocument { id: doc; source: \"manual.pdf\" }\n\
    PdfMultiPageView { anchors.fill: parent; document: doc }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtQuick.Pdf\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Pdf\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick.Pdf as P\nItem { P.PdfDocument { } }\n"),
        lowered("import QtQuick\nimport QtQuick.Pdf\nItem { PdfDocument { } }\n")
    );
}

/// Every type of `QtQuick.Pdf`, native or a viewer, is `Ljos.Pdf`'s.
#[test]
fn every_type_of_qt_pdf_is_ljos_pdf_s() {
    let pdf = qt_types::module(PDF).expect("Ljos.Pdf is described");
    let native = qt_types::native_types("QtQuick.Pdf").expect("QtQuick.Pdf is described");
    let written = qt_types::written_types("QtQuick.Pdf").unwrap_or_default();
    assert!(native.contains(&"PdfDocument"), "{native:?}");
    assert!(written.contains(&"PdfMultiPageView"), "{written:?}");
    for name in native.into_iter().chain(written) {
        assert!(pdf.type_named(name).is_some(), "`{name}` is not in {PDF}");
        let source = format!("import QtQuick\nimport QtQuick.Pdf\nItem {{ {name} {{ }} }}\n");
        assert!(
            matches!(lower(&source, &no_locals), Outcome::Lowered(_)),
            "{name}: {:?}",
            lower(&source, &no_locals)
        );
    }
}

/// The checker's error for a `.ljos` file that imports `QtQuick.Pdf` names
/// the module that takes its place.
#[test]
fn ljos_pdf_takes_the_place_of_qt_pdf() {
    assert_eq!(crate::ljos_module_for("QtQuick.Pdf"), Some(PDF));
    assert_eq!(crate::ljos_module_as_is("QtQuick.Pdf"), Some(PDF));
}
