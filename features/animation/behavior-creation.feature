# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-behavior.html
#   https://doc.qt.io/qt-6/qtquick-statesanimations-behaviors.html
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
# Verified on Qt 6.12.0 (qml6, offscreen).

@qt-parity
Feature: A Behavior in a component does not animate the values it is created with
  A component's own values, the values the file that makes it writes over
  them, and its bindings settling on those are what the object is created
  with. A Behavior inside the component lets them in as they are; only a
  change once the object is made is animated.

  Background:
    Given the file "Plate.qml":
      """qml
      import QtQuick
      Rectangle {
        property color ground: "#ffffff"
        property real span: 5
        width: span * 2; height: 10; opacity: 0.5
        color: ground
        Behavior on color { ColorAnimation { duration: 200 } }
        Behavior on width { NumberAnimation { duration: 200 } }
        Behavior on opacity { SpringAnimation { spring: 2; damping: 0.2 } }
      }
      """
    And the file "Label.qml":
      """qml
      import QtQuick
      Text {
        property int size: 10
        text: "a"; font.pixelSize: size
        Behavior on font.pixelSize { NumberAnimation { duration: 200 } }
      }
      """

  Scenario: A binding in the component that reads a value the file gives it is not animated
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Plate { objectName: "p"; ground: "#0e7c66"; span: 20 }
      }
      """
    When "Main.qml" is loaded
    Then the property "color" of "p" is "#0e7c66"
    And the property "width" of "p" is 40

  Scenario: A value the file writes over the component's own is not animated
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Plate { objectName: "p"; opacity: 1 }
      }
      """
    When "Main.qml" is loaded
    Then the property "opacity" of "p" is 1

  Scenario: A member the component's binding gives from a value the file gives is not animated
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Label { objectName: "l"; size: 30 }
      }
      """
    When "Main.qml" is loaded
    Then the property "font.pixelSize" of "l" is 30

  Scenario: The values createObject is given are not animated
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        Component { id: plate; Plate { } }
        function make() { plate.createObject(root, { objectName: "q", ground: "#0e7c66" }) }
      }
      """
    When "Main.qml" is loaded
    And the method "make" of "root" is called
    Then the property "color" of "q" is "#0e7c66"

  Scenario: A change once the object is made is animated
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Plate { objectName: "p"; ground: "#0e7c66" }
      }
      """
    When "Main.qml" is loaded
    And the property "ground" of "p" is set to "#ff0000"
    Then the property "color" of "p" is "#0e7c66"

  Scenario: A value written when the object is completed is animated
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Plate { id: p; objectName: "p"; ground: "#0e7c66" }
        Component.onCompleted: p.ground = "#ff0000"
      }
      """
    When "Main.qml" is loaded
    Then the property "color" of "p" is "#0e7c66"

  Scenario: The change once the object is made arrives
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Plate { objectName: "p"; ground: "#0e7c66" }
      }
      """
    When "Main.qml" is loaded
    And the property "ground" of "p" is set to "#ff0000"
    And 1 second passes
    Then the property "color" of "p" is "#ff0000"

  # The Qt oracle waits in real time, so it cannot stop at an exact instant of an animation.
  @ljos-only
  Scenario: A change once the object is made is on its way part of the time
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Plate { objectName: "p"; span: 20 }
      }
      """
    When "Main.qml" is loaded
    And the property "span" of "p" is set to 40
    And 100 milliseconds pass
    Then the property "width" of "p" is at least 45
    And the property "width" of "p" is at most 75
