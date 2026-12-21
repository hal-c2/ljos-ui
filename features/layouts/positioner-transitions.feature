# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#populate-prop
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#add-prop
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#move-prop
#   https://doc.qt.io/qt-6/qtquick-positioning-layouts.html
# Verified on Qt 6.11.2 (qml6, offscreen); a child that leaves, on Qt 6.12.0.

@qt-parity
Feature: Positioner transitions and anchored children
  A positioner runs populate when it first places its children and move when
  a child changes place. A child anchored along the positioner's axis makes
  it give up, with a warning.

  Scenario: A Column with an anchored child does not function
    Given the QML:
      """qml
      import QtQuick
      Column {
        objectName: "col"
        Rectangle { objectName: "a"; width: 10; height: 10 }
        Rectangle { objectName: "b"; width: 10; height: 10; anchors.top: parent.top }
      }
      """
    Then the log has a warning matching "Cannot specify top, bottom, verticalCenter, fill or centerIn anchors for items inside Column"
    And the property "y" of "a" is 0

  Scenario: A child takes the place of one that went away, with a move transition
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Column {
          Rectangle { id: a; objectName: "a"; width: 10; height: 10 }
          Rectangle { id: b; objectName: "b"; width: 10; height: 10 }
          move: Transition { PropertyAnimation { properties: "y"; duration: 50 } }
        }
        Timer { interval: 10; running: true; onTriggered: a.visible = false }
      }
      """
    When 200 milliseconds pass
    Then the property "y" of "b" is 0

  Scenario: A child that fades in finishes though its positioner places it again where it is
    Given the QML:
      """qml
      import QtQuick
      Flow {
        objectName: "flow"
        width: 100; spacing: 4
        add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
        Rectangle { width: 20; height: 20 }
        Rectangle { objectName: "late"; width: 0; height: 20 }
      }
      """
    When 50 milliseconds pass
    And the property "width" of "late" is set to 20
    And 50 milliseconds pass
    And the property "width" of "flow" is set to 110
    And 300 milliseconds pass
    Then the property "opacity" of "late" is 1

  Scenario Outline: A child that leaves in the middle of a move stays where it was left
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property real leftAt
        property real since: b.x - leftAt
        function leave() { b.parent = away; leftAt = b.x }
        <positioner> {
          Rectangle { objectName: "a"; width: 20; height: 10; visible: false }
          Rectangle { id: b; width: 10; height: 10 }
          move: Transition { NumberAnimation { properties: "x"; duration: 400 } }
        }
        Item { id: away; y: 100 }
      }
      """
    When 50 milliseconds pass
    And the property "visible" of "a" is set to true
    And 200 milliseconds pass
    And the method "leave" of "root" is called
    And 600 milliseconds pass
    Then the property "since" of "root" is 0

    Examples:
      | positioner |
      | Row        |
      | Grid       |
      | Flow       |

  Scenario: A child that leaves in the middle of a move is put where its new positioner places it
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function leave() { b.parent = other }
        Row {
          Rectangle { objectName: "a"; width: 20; height: 10; visible: false }
          Rectangle { id: b; objectName: "b"; width: 10; height: 10 }
          move: Transition { NumberAnimation { properties: "x"; duration: 400 } }
        }
        Flow { id: other; y: 50; width: 100 }
      }
      """
    When 50 milliseconds pass
    And the property "visible" of "a" is set to true
    And 200 milliseconds pass
    And the method "leave" of "root" is called
    And 600 milliseconds pass
    Then the property "x" of "b" is 0
