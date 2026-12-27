# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-behavior.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
# https://github.com/hal-c2/ljos-ui/issues/2166
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Behaviors on two members of one value
  Each member of a value may have a Behavior of its own: a change of the value takes each of
  them there with its own animation, and what has none is new at once.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real n: 0
        property vector3d v
        property vector3d b
        property vector3d w: Qt.vector3d(n, n, n)
        b.x: n; b.y: n; b.z: n
        function whole() { v = Qt.vector3d(100, 100, 100) }
        function one() { v.x = 100 }
        function each() { v.x = 100; v.y = 100; v.z = 100 }
        Behavior on v.x { NumberAnimation { duration: 1000 } }
        Behavior on v.y { NumberAnimation { duration: 3000 } }
        Behavior on b.x { NumberAnimation { duration: 1000 } }
        Behavior on b.y { NumberAnimation { duration: 3000 } }
        Behavior on w.x { NumberAnimation { duration: 1000 } }
        Behavior on w.y { NumberAnimation { duration: 3000 } }
        property string vs: [v.x, v.y, v.z].join(" ")
        property string bs: [b.x, b.y, b.z].join(" ")
        property string ws: [w.x, w.y, w.z].join(" ")
        states: State { name: "on"
          PropertyChanges { root.v.x: 100; root.v.y: 100; root.v.z: 100 } }
      }
      """

  Scenario: Each member written has its own animation
    When the method "each" of "root" is called
    Then the property "vs" of "root" is "0 0 100"
    When 2 seconds pass
    Then the property "v.x" of "root" is 100
    And the property "v.y" of "root" is at least 40
    And the property "v.y" of "root" is at most 95
    When 2 seconds pass
    Then the property "vs" of "root" is "100 100 100"

  Scenario: A write of one member leaves the other
    When the method "one" of "root" is called
    And 2 seconds pass
    Then the property "vs" of "root" is "100 0 0"

  Scenario: A write of the other member lets the first go on
    When the method "one" of "root" is called
    And 500 milliseconds pass
    And the method "each" of "root" is called
    And 4 seconds pass
    Then the property "vs" of "root" is "100 100 100"

  Scenario: What the members' bindings give is animated, and the bindings stay
    When the property "n" of "root" is set to 100
    Then the property "bs" of "root" is "0 0 100"
    When 2 seconds pass
    Then the property "b.x" of "root" is 100
    And the property "b.y" of "root" is at least 40
    And the property "b.y" of "root" is at most 95
    When 2 seconds pass
    Then the property "bs" of "root" is "100 100 100"
    When the property "n" of "root" is set to 20
    And 4 seconds pass
    Then the property "bs" of "root" is "20 20 20"

  Scenario: A state's values are animated there and back
    When the property "state" of "root" is set to "on"
    Then the property "vs" of "root" is "0 0 100"
    When 2 seconds pass
    Then the property "v.x" of "root" is 100
    And the property "v.y" of "root" is at least 40
    And the property "v.y" of "root" is at most 95
    When 2 seconds pass
    Then the property "vs" of "root" is "100 100 100"
    When the property "state" of "root" is set to ""
    Then the property "vs" of "root" is "100 100 0"
    When 4 seconds pass
    Then the property "vs" of "root" is "0 0 0"

  # Qt 6.11 animates only the member whose Behavior comes first when the
  # whole value is written, and what a binding of the whole value gives
  # later never arrives. A Behavior is for every change of what it is on.
  @qt-diverges
  Scenario: A write of the whole value is animated by both
    When the method "whole" of "root" is called
    Then the property "vs" of "root" is "0 0 100"
    When 2 seconds pass
    Then the property "v.x" of "root" is 100
    And the property "v.y" of "root" is at least 40
    And the property "v.y" of "root" is at most 95
    When 2 seconds pass
    Then the property "vs" of "root" is "100 100 100"

  # As above: on Qt 6.11 `w` stays (0, 0, 0).
  @qt-diverges
  Scenario: What a binding of the whole value gives is animated by both
    When the property "n" of "root" is set to 100
    Then the property "ws" of "root" is "0 0 100"
    When 2 seconds pass
    Then the property "w.x" of "root" is 100
    And the property "w.y" of "root" is at least 40
    And the property "w.y" of "root" is at most 95
    When 2 seconds pass
    Then the property "ws" of "root" is "100 100 100"
