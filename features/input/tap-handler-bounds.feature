# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-taphandler.html#gesturePolicy-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pointerhandler.html#margin-prop
# Verified on Qt 6.12.1 (offscreen).

@qt-parity
Feature: Where a tap may be let go
  A tap is let go over the item its TapHandler is in, or in the handler's
  margin around it. That holds for every gesture policy, DragThreshold too:
  the drag distance is how far a press may go within the item. The policies
  differ in when a press that left is given up: ReleaseWithinBounds waits
  for where it is let go, the others give it up at once and it stays so.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        width: 300; height: 300
        property string log: ""
        property alias policy: tap.gesturePolicy
        property alias margin: tap.margin
        property alias aside: item.x
        Item {
          id: item
          width: 100; height: 100
          TapHandler {
            id: tap
            onPressedChanged: root.log += pressed ? "pressed," : "released,"
            onTapped: root.log += "tapped " + tapCount + ","
            onCanceled: root.log += "canceled,"
          }
        }
      }
      """

  Scenario Outline: A press moved to <x> and let go there under policy <policy>
    When the property "policy" of "root" is set to <policy>
    And the user presses the pointer at 96, 10
    And the user moves the pointer to <x>, 10
    Then the property "log" of "root" is "<moved>"
    When the user releases the pointer at <x>, 10
    Then the property "log" of "root" is "<told>"

    Examples:
      | policy | x   | moved                      | told                       |
      | 0      | 99  | pressed,                   | pressed,tapped 1,released, |
      | 1      | 99  | pressed,                   | pressed,tapped 1,released, |
      | 2      | 99  | pressed,                   | pressed,tapped 1,released, |
      | 3      | 99  | pressed,                   | pressed,tapped 1,released, |
      | 0      | 100 | pressed,released,canceled, | pressed,released,canceled, |
      | 1      | 100 | pressed,released,canceled, | pressed,released,canceled, |
      | 2      | 100 | pressed,                   | pressed,released,canceled, |
      | 3      | 100 | pressed,released,canceled, | pressed,released,canceled, |
      | 0      | 101 | pressed,released,canceled, | pressed,released,canceled, |
      | 1      | 101 | pressed,released,canceled, | pressed,released,canceled, |
      | 2      | 101 | pressed,                   | pressed,released,canceled, |
      | 3      | 101 | pressed,released,canceled, | pressed,released,canceled, |

  Scenario Outline: A press that left the item and came back under policy <policy>
    When the property "policy" of "root" is set to <policy>
    And the user presses the pointer at 96, 10
    And the user moves the pointer to 101, 10
    And the user moves the pointer to 96, 10
    And the user releases the pointer at 96, 10
    Then the property "log" of "root" is "<log>"

    Examples:
      | policy | log                        |
      | 0      | pressed,released,canceled, |
      | 1      | pressed,released,canceled, |
      | 2      | pressed,tapped 1,released, |
      | 3      | pressed,released,canceled, |

  Scenario Outline: An item that goes from under the pointer is not tapped under policy <policy>
    When the property "policy" of "root" is set to <policy>
    And the user presses the pointer at 10, 10
    And the property "aside" of "root" is set to 50
    And the user releases the pointer at 10, 10
    Then the property "log" of "root" is "pressed,released,canceled,"

    Examples:
      | policy |
      | 0      |
      | 1      |
      | 2      |
      | 3      |

  Scenario Outline: With a margin of <margin>, a press let go at <x> under policy <policy>
    When the property "policy" of "root" is set to <policy>
    And the property "margin" of "root" is set to <margin>
    And the user presses the pointer at 96, 10
    And the user moves the pointer to <x>, 10
    And the user releases the pointer at <x>, 10
    Then the property "log" of "root" is "<told>"

    Examples: The margin is part of the handler, up to its edge and on it
      | margin | policy | x   | told                       |
      | 5      | 0      | 103 | pressed,tapped 1,released, |
      | 5      | 1      | 103 | pressed,tapped 1,released, |
      | 5      | 2      | 103 | pressed,tapped 1,released, |
      | 5      | 3      | 103 | pressed,tapped 1,released, |
      | 5      | 0      | 105 | pressed,tapped 1,released, |
      | 5      | 1      | 105 | pressed,tapped 1,released, |
      | 5      | 2      | 105 | pressed,tapped 1,released, |
      | 5      | 3      | 105 | pressed,tapped 1,released, |

  Scenario Outline: With a margin below 0, a press let go at <x> under policy <policy>
    When the property "policy" of "root" is set to <policy>
    And the property "margin" of "root" is set to -8
    And the user presses the pointer at 91, 10
    And the user moves the pointer to <x>, 10
    And the user releases the pointer at <x>, 10
    Then the property "log" of "root" is "<told>"

    Examples: It takes nothing from where the press may be let go
      | policy | x   | told                       |
      | 0      | 99  | pressed,tapped 1,released, |
      | 1      | 99  | pressed,tapped 1,released, |
      | 2      | 99  | pressed,tapped 1,released, |
      | 3      | 99  | pressed,tapped 1,released, |
      | 0      | 100 | pressed,released,canceled, |
      | 3      | 100 | pressed,released,canceled, |

  Scenario: A press past the margin is no tap
    When the property "margin" of "root" is set to 5
    And the user presses the pointer at 98, 10
    And the user moves the pointer to 106, 10
    And the user releases the pointer at 106, 10
    Then the property "log" of "root" is "pressed,released,canceled,"
