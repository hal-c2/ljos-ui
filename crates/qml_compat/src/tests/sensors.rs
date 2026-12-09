//! Tests of Qt's sensors, `QtSensors`, whose types `Ljos.Sensors` has
//! under their own names.

use super::*;

/// The import becomes `Ljos.Sensors`', on a line of its own, and nothing
/// of the sensor or its reading changes.
#[test]
fn a_file_of_sensors_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    property real tilt: acc.reading ? acc.reading.x : 0\n\
    Accelerometer { id: acc; active: true }\n\
    Compass { onReadingChanged: console.log(reading.azimuth) }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtSensors\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Sensors\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtSensors as S\nItem { S.Gyroscope { } }\n"),
        lowered("import QtQuick\nimport QtSensors\nItem { Gyroscope { } }\n")
    );
}

/// Every type of `QtSensors` the table describes is `Ljos.Sensors`', or
/// keeps a file that makes one.
#[test]
fn a_type_of_qt_sensors_ljos_sensors_has_not_keeps_the_file() {
    let sensors = qt_types::module(SENSORS).expect("Ljos.Sensors is described");
    let types = qt_types::native_types("QtSensors").expect("QtSensors is described");
    assert!(types.contains(&"Accelerometer"), "{types:?}");
    for name in types {
        let source = format!("import QtQuick\nimport QtSensors\nItem {{ {name} {{ }} }}\n");
        match (
            sensors.type_named(name).is_some(),
            lower(&source, &no_locals),
        ) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {SENSORS} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.Sensors: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtSensors` names
/// the module that takes its place.
#[test]
fn ljos_sensors_takes_the_place_of_qt_sensors() {
    assert_eq!(crate::ljos_module_for("QtSensors"), Some(SENSORS));
    assert_eq!(crate::ljos_module_as_is("QtSensors"), Some(SENSORS));
}
