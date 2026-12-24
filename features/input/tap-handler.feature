# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-taphandler.html
#   https://doc.qt.io/qt-6/qtquick-input-handlers.html
# The Qt oracle cannot inject pointer input, so these run on Ljós only.

@ljos-only
Feature: TapHandler
  A TapHandler reports taps on its parent item without blocking items below.

  Scenario: A tap fires tapped and singleTapped
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        width: 200; height: 200
        property int taps: 0
        property int singles: 0
        Item {
          width: 100; height: 100
          TapHandler { onTapped: root.taps++; onSingleTapped: root.singles++ }
        }
        id: root
      }
      """
    When the user touches 10, 10
    Then the property "taps" of "root" is 1
    And the property "singles" of "root" is 1

  Scenario: A second tap soon after counts as a double tap
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        width: 200; height: 200
        property int doubles: 0
        Item {
          width: 100; height: 100
          TapHandler { onDoubleTapped: root.doubles++ }
        }
        id: root
      }
      """
    When the user touches 10, 10
    And the user touches 12, 10
    Then the property "doubles" of "root" is 1

  Scenario: The default gesture policy does not block a MouseArea below
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        width: 200; height: 200
        property int clicks: 0
        property int taps: 0
        MouseArea { width: 100; height: 100; onClicked: root.clicks++ }
        Item {
          width: 100; height: 100
          TapHandler { onTapped: root.taps++ }
        }
        id: root
      }
      """
    When the user touches 10, 10
    Then the property "taps" of "root" is 1
    And the property "clicks" of "root" is 1

  # Qt's runner agrees: crates/ljos_test/tests/qml/suite/tst_tap_handler_arguments.qml.
  Scenario: An id named like the button is the object
    The button tapped passes has no name, so a handler that does not declare
    it is not given it, and `button` is the document's id.
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        property int n: 0
        property var declared: "none"
        Rectangle {
          id: button
          signal clicked
          width: 24; height: 24
          TapHandler { onTapped: button.clicked() }
          onClicked: parent.n++
        }
        Rectangle {
          x: 50; width: 24; height: 24
          TapHandler { onTapped: (eventPoint, button) => root.declared = button }
        }
      }
      """
    When the user touches 5, 5
    And the user touches 55, 5
    Then the property "n" of "root" is 1
    And the property "declared" of "root" is 1

  # With no target a handler taps as it would with its default one.
  Scenario Outline: A tap with no target taps on its item under <policy>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        property int taps: 0
        Item {
          width: 100; height: 100
          TapHandler { target: null; gesturePolicy: TapHandler.<policy>; onTapped: root.taps++ }
        }
      }
      """
    When the user touches 10, 10
    Then the property "taps" of "root" is 1

    Examples:
      | policy              |
      | DragThreshold       |
      | WithinBounds        |
      | ReleaseWithinBounds |
      | DragWithinBounds    |

  # Whatever the policy, a tap is let go over the item the handler is in,
  # whatever its target. Qt 6.12.1's own test runner, which can press, says
  # the same of these.
  Scenario Outline: A tap with no target let go at <x> of its item's 100 is <taps> under <policy>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        property int taps: 0
        Item {
          width: 100; height: 100
          TapHandler { target: null; gesturePolicy: TapHandler.<policy>; onTapped: root.taps++ }
        }
      }
      """
    When the user presses the pointer at 92, 10
    And the user moves the pointer to <x>, 10
    And the user releases the pointer at <x>, 10
    Then the property "taps" of "root" is <taps>

    Examples:
      | policy              | x   | taps |
      | DragThreshold       | 98  | 1    |
      | DragThreshold       | 101 | 0    |
      | WithinBounds        | 98  | 1    |
      | WithinBounds        | 101 | 0    |
      | ReleaseWithinBounds | 98  | 1    |
      | ReleaseWithinBounds | 101 | 0    |
      | DragWithinBounds    | 98  | 1    |
      | DragWithinBounds    | 101 | 0    |
