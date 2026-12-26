# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#incubateObject-method
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#attached-properties-and-attached-signal-handlers
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The type that attaches in a dotted name given to createObject and incubateObject
  `"Layout.preferredWidth"` among the initial properties of createObject names a type, as the
  declaration does. It is a type that the file of the script or the component's own file imports:
  one that only another file of the application imports is not found, and no object is made.
  incubateObject asks the file of the script alone, and makes the object without what it did not
  find.

  Scenario Outline: <who> imports the type for createObject
    Given the file "Cell.qml":
      """qml
      import QtQuick
      <component>
      Item { }
      """
    And the QML:
      """qml
      import QtQuick
      <script>
      Item {
        id: root; objectName: "root"
        property string got
        function make(name) {
          const o = Qt.createComponent("Cell.qml").createObject(root, { [name]: 40 })
          got = o === null ? "nothing" : "made"
        }
      }
      """
    When the method "make" of "root" is called with "<name>"
    Then the property "got" of "root" is "<got>"

    Examples:
      | who                   | component              | script                      | name                    | got     |
      | The script's file     |                        | import QtQuick.Layouts      | Layout.preferredWidth   | made    |
      | The component's file  | import QtQuick.Layouts |                             | Layout.preferredWidth   | made    |
      | Under a name, a file  |                        | import QtQuick.Layouts as L | L.Layout.preferredWidth | made    |
      | Under a name, neither |                        | import QtQuick.Layouts as L | Layout.preferredWidth   | nothing |
      | Neither file          |                        |                             | Layout.preferredWidth   | nothing |

  Scenario Outline: <who> imports the type for incubateObject
    Given the file "Cell.qml":
      """qml
      import QtQuick
      <component>
      Item { }
      """
    And the QML:
      """qml
      import QtQuick
      <script>
      Item {
        id: root; objectName: "root"
        property bool made
        function make(name) {
          const o = Qt.createComponent("Cell.qml").incubateObject(root, { [name]: 40 }, Qt.Synchronous)
          made = o.object !== null
        }
      }
      """
    When the method "make" of "root" is called with "<name>"
    Then the property "made" of "root" is true
    And the log has <warnings> warnings matching "Cannot resolve property"

    Examples:
      | who                   | component              | script                      | name                    | warnings |
      | The script's file     |                        | import QtQuick.Layouts      | Layout.preferredWidth   | 0        |
      | The component's file  | import QtQuick.Layouts |                             | Layout.preferredWidth   | 1        |
      | Under a name, a file  |                        | import QtQuick.Layouts as L | L.Layout.preferredWidth | 0        |
      | Under a name, neither |                        | import QtQuick.Layouts as L | Layout.preferredWidth   | 1        |
      | Neither file          |                        |                             | Layout.preferredWidth   | 1        |
