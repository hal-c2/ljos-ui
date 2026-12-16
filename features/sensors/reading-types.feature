# Sources:
#   https://doc.qt.io/qt-6/qml-qtsensors-accelerometer.html
#   https://doc.qt.io/qt-6/qml-qtsensors-gyroscope.html
#   https://doc.qt.io/qt-6/qml-qtsensors-magnetometer.html
#   https://doc.qt.io/qt-6/qml-qtsensors-compass.html
#   https://doc.qt.io/qt-6/qml-qtsensors-pressuresensor.html
#   https://doc.qt.io/qt-6/qml-qtsensors-ambientlightsensor.html
#   https://doc.qt.io/qt-6/qml-qtsensors-orientationsensor.html
#   docs/DIALECT.md (§5.1: ts-no-any)
# Qt's documentation types each sensor's `reading` as that sensor's reading
# type. Qt's QML does not check types, and a `.ljos` file is Ljós's own, so
# there is nothing to compare with.

@ljos-only @headless
Feature: Each sensor's reading has that sensor's reading type
  Every sensor has the `reading` that `Sensor` declares. An accelerometer's
  reading is an AccelerometerReading, a compass's is a CompassReading, and
  so on. A `.ljos` file with typed scripts reads the reading's own members
  with no cast.

  Scenario Outline: A strict `.ljos` file reads the reading of a <type>
    Given the file "Read.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Sensors
      <type> {
        property real value: reading.<property>
      }
      """
    When the files are checked
    Then the check reports:
      """
      1 files, 0 errors, 0 warnings
      """

    Examples:
      | type               | property         |
      | Accelerometer      | x                |
      | Gyroscope          | z                |
      | Magnetometer       | calibrationLevel |
      | Compass            | azimuth          |
      | PressureSensor     | temperature      |
      | AmbientLightSensor | lightLevel       |
      | OrientationSensor  | orientation      |

  Scenario: A strict `.ljos` file reads a sensor's reading through its id
    The documentation's sensor example reads the reading this way. A build
    with Qt's table, which declares `reading` once on the base sensor and
    its `timestamp` as a 64-bit integer, checks it the same: the qt_types
    and compiler unit tests hold that path, since this ledger runs with no
    Qt table.
    Given the file "Read.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Sensors
      Item {
        Accelerometer { id: acc }
        property bool fresh: acc.reading !== null && acc.reading.timestamp > 0
        property string shown: `${acc.reading.x.toFixed(1)}, ${acc.reading.y.toFixed(1)}`
      }
      """
    When the files are checked
    Then the check reports:
      """
      1 files, 0 errors, 0 warnings
      """

  Scenario: A member another sensor's reading has is reported
    Given the file "Read.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Sensors
      Compass {
        property real value: reading.x
      }
      """
    When the files are checked
    Then the check reports:
      """
      Read.ljos:4:38: error: `x` has no type: a CompassReading has no member of that name [ts-no-any]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A strict `.ljos` file reads an accelerometer's reading as it comes
    Given the system has an accelerometer
    And the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Sensors
      Accelerometer {
        objectName: "acc"; dataRate: 25; active: true
        property real y: reading.y
      }
      """
    When 1 second passes
    And the accelerometer reads 0.5, 2, -9.5
    Then the property "y" of "acc" is 2
