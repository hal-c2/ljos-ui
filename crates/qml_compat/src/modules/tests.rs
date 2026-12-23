use super::*;

fn rows(uris: &[&str]) -> Vec<&'static Row> {
    uris.iter()
        .map(|uri| row(uri).unwrap_or_else(|| panic!("no row of {uri}")))
        .collect()
}

#[test]
fn each_qt_module_has_one_row() {
    for (i, row) in ROWS.iter().enumerate() {
        assert!(
            ROWS[..i].iter().all(|other| other.uri != row.uri),
            "{} has two rows",
            row.uri
        );
    }
    // The modules of one kind lower to one Ljós module.
    for row in ROWS {
        assert_eq!(row.qt.lowers_to(), row.lowers_to, "{}", row.uri);
    }
}

/// Whether the types of `row`'s module are looked up as its own, rather
/// than among `QtQuick`'s, which has them all.
fn is_looked_up(row: &Row) -> bool {
    LOOKED_UP.iter().any(|group| group.contains(&row.qt)) || row.qt == Qt::Qml
}

/// A module that is looked up is described, and one that is not has only
/// types that are.
#[test]
fn what_is_looked_up_is_described() {
    for row in ROWS {
        if is_looked_up(row) {
            assert_ne!(row.described, Described::No, "{}", row.uri);
        } else {
            assert!([Qt::Models, Qt::Window].contains(&row.qt), "{}", row.uri);
        }
    }
}

#[test]
fn each_ljos_module_takes_one_line() {
    use Line::{Emptied, Takes};
    let lines = |uris: &[&str]| lines(&rows(uris));
    assert_eq!(
        lines(&["QtQuick", "QtQuick.Shapes", "QtQuick.Window"]),
        [Takes(Ljos::Ui), Emptied, Emptied]
    );
    // The last of an import that lowers to a module takes its line, and
    // every other is emptied: none is left as Qt's.
    assert_eq!(
        lines(&[
            "QtQuick",
            "QtQml",
            "QtQuick",
            "QtQml.Models",
            "QtQml.Models"
        ]),
        [
            Emptied,
            Takes(Ljos::Core),
            Takes(Ljos::Ui),
            Emptied,
            Takes(Ljos::Models)
        ]
    );
    // Of the controls and the dialogs, the first.
    assert_eq!(
        lines(&[
            "QtQuick.Dialogs",
            "QtQuick.Controls",
            "QtQuick.Controls.Basic"
        ]),
        [Takes(Ljos::Controls), Emptied, Emptied]
    );
    assert_eq!(
        lines(&["QtQuick.Layouts", "QtQuick.Layouts"]),
        [Emptied, Takes(Ljos::Layout)]
    );
}

#[test]
fn the_shared_line_names_what_has_no_line_of_its_own() {
    let none = |_: Ljos| false;
    let all = |_: Ljos| true;
    assert_eq!(
        shared_line(Ljos::Ui, |l| l == Ljos::Ui, none, none),
        "pragma Scripts: JavaScript; import Ljos.Ui"
    );
    assert_eq!(
        shared_line(Ljos::Ui, |l| l == Ljos::Ui, all, none),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core; \
         import Ljos.Models; import Ljos.Layout"
    );
    // A file of QtQml alone names Ljos.Ui first, as every other file does.
    assert_eq!(
        shared_line(Ljos::Core, |l| l == Ljos::Core, |l| l == Ljos::Ui, none),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core"
    );
    // A module with a line of its own is not named again, and Ljós's
    // controls are only ever on theirs.
    assert_eq!(
        shared_line(
            Ljos::Ui,
            |l| matches!(l, Ljos::Ui | Ljos::Core | Ljos::Controls),
            all,
            none
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Models; import Ljos.Layout"
    );
    // Nor is one the file imports itself, beside Qt's modules.
    assert_eq!(
        shared_line(Ljos::Ui, |l| l == Ljos::Ui, all, |l| l == Ljos::Core),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Models; import Ljos.Layout"
    );
    assert_eq!(
        shared_line(Ljos::Core, |l| l == Ljos::Core, none, |l| l == Ljos::Core),
        "pragma Scripts: JavaScript"
    );
}

#[test]
fn a_module_with_no_line_shares_one() {
    let mut modules = Modules::new().expect("Qt's and Ljós's modules are described");
    modules.imported(Ljos::Core, 2);
    modules.imported(Ljos::Controls, 3);
    modules.imported(Ljos::Controls, 5);
    modules.share_lines();
    assert_eq!(modules.line(Ljos::Core), Some(2));
    // QtQml's line is Ljos.Ui's, and so Ljos.Models' and Ljos.Layout's.
    assert_eq!(modules.line(Ljos::Ui), Some(2));
    assert_eq!(modules.line(Ljos::Models), Some(2));
    assert_eq!(modules.line(Ljos::Layout), Some(2));
    // The first of the controls' imports.
    assert_eq!(modules.line(Ljos::Controls), Some(3));

    let mut modules = Modules::new().expect("Qt's and Ljós's modules are described");
    modules.imported(Ljos::Ui, 0);
    modules.imported(Ljos::Ui, 4);
    modules.share_lines();
    assert_eq!(modules.line(Ljos::Ui), Some(4));
    assert_eq!(modules.line(Ljos::Core), Some(4));
    assert_eq!(modules.line(Ljos::Controls), None);
}

/// [`Modules::qt_type`] is asked of several modules in one order: it is the
/// same type in whichever of them has it, so the order says nothing.
#[test]
fn no_two_qt_modules_have_a_name_for_two_types() {
    let uris = ROWS
        .iter()
        .filter(|row| is_looked_up(row))
        .map(|row| row.uri);
    let described: Vec<(&str, &'static Module)> = uris
        .filter_map(|uri| Some((uri, qt_types::module(uri)?)))
        .collect();
    // What every file is looked up in is described, so the check compares
    // something.
    for row in ROWS.iter().filter(|row| row.described == Described::Always) {
        assert!(
            described.iter().any(|(uri, _)| *uri == row.uri),
            "{} is not described",
            row.uri
        );
    }
    // DECISION: Material's style by name has a type of its own for every
    // control (`ApplicationWindow` drawn in Material), as each style does.
    // A file that imports it beside Qt's controls (QT_CONTROLS) names the one
    // Qt does (LOOKED_UP); the order of PLACED, Material
    // first, is the one such files are written in, and only says which
    // type's members a binding is read against, which the two share.
    // Every other style by name is so too, and a file imports one style by
    // name.
    let by_name: Vec<&str> = ROWS
        .iter()
        .map(|row| row.uri)
        .filter(|uri| uri.starts_with("QtQuick.Controls.") && !crate::QT_CONTROLS.contains(uri))
        .collect();
    // DECISION: Qt's 3D scenes have a `Camera` of their own, as its media
    // do, and a `Material`, as Material's style does. Those modules are one
    // group of LOOKED_UP too, so the file names the type of the one Qt
    // does, and the lowered file names the same or is not written
    // (`Cause::AnotherIsLater`).
    // DECISION: `Qt.labs.platform`'s `Menu` is the system's, where the
    // controls' is drawn, and Qt's description gives the module dialogs and
    // `StandardPaths` too, as `QtQuick.Dialogs` and `QtCore` have them. A
    // file that imports two of them names the one Qt does, or is
    // kept where the lowered one would not (`Cause::AnotherIsLater`); the
    // pass finds `Ljos.Platform.Menus` no `StandardPaths`, and keeps the
    // file.
    let labs = |c: &str| {
        crate::QT_CONTROLS.contains(&c)
            || by_name.contains(&c)
            || [crate::QT_DIALOGS, "QtCore"].contains(&c)
    };
    let one_group = |a: &str, b: &str| {
        [(a, b), (b, a)].into_iter().any(|(m, c)| {
            (by_name.contains(&m) && (crate::QT_CONTROLS.contains(&c) || by_name.contains(&c)))
                || (m == "QtQuick3D" && [crate::QT_MATERIAL, "QtMultimedia"].contains(&c))
                || (m == "Qt.labs.platform" && labs(c))
        })
    };
    for (i, (a, of_a)) in described.iter().enumerate() {
        for (b, of_b) in &described[i + 1..] {
            if one_group(a, b) {
                continue;
            }
            let names = [a, b].into_iter().flat_map(|uri| {
                qt_types::native_types(uri)
                    .unwrap_or_default()
                    .into_iter()
                    .chain(qt_types::written_types(uri).unwrap_or_default())
            });
            for name in names {
                if let (Some(x), Some(y)) = (of_a.type_named(name), of_b.type_named(name)) {
                    assert!(
                        std::ptr::eq(x, y),
                        "{name} is one type of {a} and another of {b}"
                    );
                }
            }
        }
    }
}
