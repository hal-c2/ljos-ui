# Sources:
#   docs/DIALECT.md (Ljós's own API, the compat pass)
#   https://doc.qt.io/qt-6/qml-qtquick-pinchhandler.html
#   https://doc.qt.io/qt-6/qml-qtquick-fontloader.html
#   https://github.com/hal-c2/ljos-ui/issues/1295
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: `ljos migrate` lowers a pinch and a font loader to Ljos.Ui
  Ljos.Ui has Qt's `PinchHandler` as its `Pinch` gesture and Qt's
  `FontLoader` as it is, so a file that uses them is lowered and not
  kept.

  Rule: A pinch and a font loader are Ljos.Ui's

    Scenario: A `PinchHandler` is lowered to the `Pinch` gesture
      Given the file "Photo.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 200
          PinchHandler { acceptedDevices: PointerDevice.TouchScreen }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Photo.qml"
      And the file "Photo.ljos" mentions "Pinch { devices: PointerDevice.TouchScreen }"

    Scenario: A `FontLoader` is lowered as it is
      Given the file "Label.qml":
        """qml
        import QtQuick
        Text {
          FontLoader { id: face; source: "Face.ttf" }
          font.family: face.name
          text: "A"
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Label.qml"
      And the file "Label.ljos" mentions "FontLoader { id: face; source: \"Face.ttf\" }"
