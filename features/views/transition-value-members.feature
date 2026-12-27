# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-viewtransition.html
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html
#   https://doc.qt.io/qt-6/qml-qtquick-column.html
# https://github.com/hal-c2/ljos-ui/issues/2166
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The transitions of views and positioners animate members of values
  What a view or a positioner runs on an item may name a member of a value the item has, as
  it may name any of its properties.

  Scenario: Rows that arrive and rows that are pushed aside
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"; width: 200; height: 400
        function insert() { rows.insert(0, { k: 7 }) }
        property string seen: ""
        function look(i) { const d = view.itemAtIndex(i)
          seen = [d.p.x, d.p.y, d.font.pixelSize, d.border.color.b, d.y].join(" ") }
        ListModel { id: rows; ListElement { k: 0 } }
        ListView {
          id: view; anchors.fill: parent; model: rows
          delegate: Rectangle { property point p: Qt.point(0, 0); width: 10; height: 20
            property alias font: t.font; border.color: "#000000"
            Text { id: t; font.pixelSize: 12 } }
          add: Transition {
            NumberAnimation { properties: "p.x,font.pixelSize"; from: 5; to: 50; duration: 100 } }
          displaced: Transition {
            NumberAnimation { properties: "p.y,border.color.b"; to: 1; duration: 100 }
            NumberAnimation { property: "y"; duration: 100 } }
        }
      }
      """
    When 100 milliseconds pass
    And the method "insert" of "root" is called
    And 1 second passes
    And the method "look" of "root" is called with 0
    Then the property "seen" of "root" is "50 0 50 0 0"
    When the method "look" of "root" is called with 1
    Then the property "seen" of "root" is "0 1 12 1 20"

  Scenario: An item a positioner moves
    Given the QML:
      """qml
      import QtQuick
      Column {
        objectName: "root"
        property real px: moved.p.x
        property real py: moved.p.y
        property real at: moved.y
        function grow() { first.height = 50 }
        move: Transition {
          NumberAnimation { property: "p.y"; to: 9; duration: 100 }
          NumberAnimation { property: "y"; duration: 100 }
        }
        Item { id: first; width: 10; height: 20 }
        Item { id: moved; property point p: Qt.point(3, 0); width: 10; height: 20 }
      }
      """
    When 100 milliseconds pass
    And the method "grow" of "root" is called
    And 1 second passes
    Then the property "at" of "root" is 50
    And the property "px" of "root" is 3
    And the property "py" of "root" is 9
