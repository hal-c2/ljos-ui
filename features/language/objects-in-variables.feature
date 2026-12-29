# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-objecttypes.html
#   https://doc.qt.io/qt-6/qml-font.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Writing a member of an object held in a variable
  A variable given an object is that object, not a copy of it as one given a point or a font is
  (`value-types-in-variables.feature`). Writing one of its members writes the object.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string out
        property Text held: label
        property var any: label
        Text { id: label; text: "x" }
        function object() { const it = held, same = it; it.width = 40; same.height = 9; const mine = label; mine.z += 2; out = [label.width, label.height, label.z, it === label].join() }
        function either() { const it = any; it.width = 50; out = [label.width, it === label].join() }
        function deep() { const it = held; it.font.bold = true; const f = it.font; f.pixelSize = 31; out = [label.font.bold, label.font.pixelSize].join() }
      }
      """

  Scenario: A member of an object held in a constant is written on the object
    When the method "object" of "root" is called
    Then the property "out" of "root" is "40,9,2,true"

  Scenario: So is one of an object a var property holds
    When the method "either" of "root" is called
    Then the property "out" of "root" is "50,true"

  Scenario: A font of an object held in a constant is written back to the object
    When the method "deep" of "root" is called
    Then the property "out" of "root" is "true,31"
