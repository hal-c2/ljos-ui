# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-behavior.html
#   hal-c2/hal-c2#2110 (the glass example's scrim, left over the window
#   after a narrow start)
# Verified on Qt 6.11.1 (qml, offscreen).

@qt-parity
Feature: A Behavior on a binding a handler takes back at once
  A binding with a Behavior can be given a new value and, by a handler of
  the change that gave it, its old one again, before its animation has
  started. The property ends at the value the binding gives last, and
  moves nowhere in between: a scrim that fades in with an overlay and
  one that is put away in the same step stays out of sight. A Behavior
  on a member of a value (`font.pixelSize`) ends the same way.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real w: 1000
        property bool collapsed: false
        readonly property bool compact: w < 768
        onCompactChanged: if (compact) collapsed = true
        readonly property bool active: compact && !collapsed
        Rectangle {
          id: scrim; objectName: "scrim"
          width: 100; height: 100
          opacity: root.active ? 1 : 0
          visible: opacity > 0
          Behavior on opacity { NumberAnimation { duration: 220 } }
        }
        Text {
          id: label; objectName: "label"
          text: "Hi"
          font.pixelSize: root.active ? 30 : 10
          visible: font.pixelSize > 10
          Behavior on font.pixelSize { NumberAnimation { duration: 220 } }
        }
      }
      """

  Scenario: The property ends at the value the binding gives last
    When the property "w" of "root" is set to 640
    And 500 milliseconds pass
    Then the property "opacity" of "scrim" is 0
    And the property "visible" of "scrim" is false

  Scenario: The property moves nowhere on the way
    When the property "w" of "root" is set to 640
    And 100 milliseconds pass
    Then the property "opacity" of "scrim" is 0
    And the property "visible" of "scrim" is false

  Scenario: A member ends at the value the binding gives last
    When the property "w" of "root" is set to 640
    And 500 milliseconds pass
    Then the property "font.pixelSize" of "label" is 10
    And the property "visible" of "label" is false

  Scenario: A member moves nowhere on the way
    When the property "w" of "root" is set to 640
    And 100 milliseconds pass
    Then the property "font.pixelSize" of "label" is 10
    And the property "visible" of "label" is false
