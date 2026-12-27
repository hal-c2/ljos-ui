# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#enabled-prop
#   https://doc.qt.io/qt-6/qml-qtquick-taphandler.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A TapHandler in an item that is not enabled
  An item with `enabled: false` takes no pointer events, and neither do its
  TapHandlers: the press goes to what lies beneath. What counts is whether
  the item is enabled when the press comes. A MouseArea's own `enabled` is
  about its own clicks, and leaves its handlers on.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string log: ""
        component Told: TapHandler {
          property string name
          onPressedChanged: root.log += name + (pressed ? " pressed," : " released,")
          onTapped: root.log += name + " tapped,"
        }
        Item { width: 100; height: 100; Told { name: "under" } }
        Item {
          objectName: "around"; width: 100; height: 100
          Item { objectName: "item"; width: 100; height: 100; Told { objectName: "tap"; name: "over" } }
        }
        MouseArea { objectName: "area"; x: 100; width: 100; height: 100; onClicked: root.log += "clicked,"; Told { name: "area" } }
      }
      """

  Scenario Outline: With <what> not enabled the item beneath alone is tapped
    When the property "enabled" of "<what>" is set to false
    And the user touches 50, 50
    Then the property "log" of "root" is "under pressed,under tapped,under released,"

    Examples:
      | what   |
      | item   |
      | around |
      | tap    |

  Scenario Outline: A handler that takes the press for itself leaves it to the item beneath
    When the property "gesturePolicy" of "tap" is set to <policy>
    And the user touches 50, 50
    Then the property "log" of "root" is "over pressed,over tapped,over released,"
    When the property "log" of "root" is set to ""
    And the property "enabled" of "item" is set to false
    And the user touches 50, 50
    Then the property "log" of "root" is "under pressed,under tapped,under released,"

    Examples:
      | policy |
      | 1      |
      | 2      |

  Scenario: An item disabled while it is pressed is still tapped
    When the user presses the pointer at 50, 50
    And the property "enabled" of "item" is set to false
    And the user releases the pointer at 50, 50
    Then the property "log" of "root" is "over pressed,under pressed,over tapped,over released,under tapped,under released,"

  Scenario: An item enabled while it is pressed is not tapped
    When the property "enabled" of "item" is set to false
    And the user presses the pointer at 50, 50
    And the property "enabled" of "item" is set to true
    And the user releases the pointer at 50, 50
    Then the property "log" of "root" is "under pressed,under tapped,under released,"

  Scenario: A MouseArea that is not enabled has its handler tapped
    When the property "enabled" of "area" is set to false
    And the user touches 150, 50
    Then the property "log" of "root" is "area pressed,area tapped,area released,"
