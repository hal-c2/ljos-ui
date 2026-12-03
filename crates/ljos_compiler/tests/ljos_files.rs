//! A session's files keep the extension they have on disk (docs/DIALECT.md
//! §4.23) as they are renamed while it runs.

use ljos_compiler::ReloadSession;
use ljos_front::QtTypeOracle;
use ljos_ir::Dialect;

const QT: &str = "import QtQuick\nItem { }\n";
const LJOS: &str = "import Ljos.Ui\nItem { }\n";

#[test]
fn a_file_renamed_between_qml_and_ljos_takes_its_new_extension() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("Main.qml"),
        "import QtQuick\nItem { Gauge { } }\n",
    )
    .unwrap();
    std::fs::write(root.join("Gauge.qml"), QT).unwrap();
    let mut s = ReloadSession::open(root, QtTypeOracle).unwrap();
    s.start();
    assert_eq!(s.dialect("Gauge"), Dialect::Qml);

    // Renamed and rewritten in Ljós's API: the key is the one it had.
    std::fs::remove_file(root.join("Gauge.qml")).unwrap();
    std::fs::write(root.join("Gauge.ljos"), LJOS).unwrap();
    s.set_file("Gauge", LJOS);
    assert_eq!(s.dialect("Gauge"), Dialect::Ljos);
    assert_eq!(s.path_of("Gauge"), Some(root.join("Gauge.ljos")));

    // Renamed back with its text as it is: only the extension changed.
    std::fs::remove_file(root.join("Gauge.ljos")).unwrap();
    std::fs::write(root.join("Gauge.qml"), LJOS).unwrap();
    s.set_file("Gauge", LJOS);
    assert_eq!(s.dialect("Gauge"), Dialect::Qml);
    assert_eq!(s.path_of("Gauge"), Some(root.join("Gauge.qml")));
}
