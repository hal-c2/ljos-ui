# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-attributes
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html
# Verified on Qt 6.11.2 (qml6, offscreen); the cut, also on qml6 6.12.0.

@qt-parity
Feature: A component can hold a property of its own type
  A menu that opens from another menu points at its parent, a tree node
  at the node above it: the file that defines a type declares a property
  of that same type. The property holds an object of the type, or
  nothing, and a binding reads through it.

  Background:
    Given the file "Node.qml":
      """qml
      import QtQuick
      Item {
        property Node up
        property int depth: up ? up.depth + 1 : 0
        property string trail: up ? up.trail + "/" + objectName : objectName
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        Node { id: top; objectName: "top" }
        Node { id: mid; objectName: "mid"; up: top }
        Node { id: leaf; objectName: "leaf"; up: mid }
        function cut() { mid.up = null }
      }
      """

  Scenario: A property of the component's own type reads through to the object it holds
    Then the property "depth" of "leaf" is 2
    And the property "trail" of "leaf" is "top/mid/leaf"
    And the property "depth" of "top" is 0

  Scenario: Setting the property from a script follows into the bindings
    When the method "cut" of "root" is called
    Then the property "depth" of "mid" is 0
    And the property "depth" of "leaf" is 1
    And the property "trail" of "leaf" is "mid/leaf"
