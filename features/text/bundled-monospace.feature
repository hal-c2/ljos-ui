# Sources:
#   https://doc.qt.io/qt-6/qml-font.html#family-prop
#   https://doc.qt.io/qt-6/qml-qtquick-fontinfo.html
# Without the system's fonts (the scenario runner, `ljos render`) Ljós has
# Liberation Sans and, for `monospace`, Liberation Mono's regular face.

@ljos-only
Feature: Fixed-pitch text without the system's fonts
  A picture or a test of a code block is made where only the bundled fonts
  are read. Its text is still set in a face whose characters are all one
  width, and the rest of the text in the proportional face.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 200; height: 120
        Text { id: thin; text: "iiii"; font.family: "monospace"; font.pixelSize: 14 }
        Text { id: wide; y: 20; text: "mmmm"; font.family: "monospace"; font.pixelSize: 14 }
        Text { id: sansThin; y: 40; text: "iiii"; font.pixelSize: 14 }
        Text { id: sansWide; y: 60; text: "mmmm"; font.pixelSize: 14 }
        FontInfo { id: fixed; objectName: "fixed"; font.family: "monospace" }
        property bool oneWidth: thin.contentWidth === wide.contentWidth
        property bool sansOneWidth: sansThin.contentWidth === sansWide.contentWidth
      }
      """

  Scenario: Monospace text is set in a fixed-pitch face
    Then the property "oneWidth" of "root" is true
    And the property "family" of "fixed" is "Liberation Mono"
    And the property "fixedPitch" of "fixed" is true

  Scenario: Other text stays in the proportional face
    Then the property "sansOneWidth" of "root" is false
