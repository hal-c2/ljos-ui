# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#implicitWidth-prop
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html
#   hal-c2/ljos-ui#1542 (the device's positioners write the implicit size
#   they work out as the desktop does)

@qt-parity
Feature: A binding on an implicit size the item works out itself
  An item that works out its own implicit size from its content, as a
  positioner, a text, an image and a loader do, keeps that size to
  itself: a file that binds it is refused. A text field is a text input
  that lets a program set it again. A layout or a shape works out its
  implicit size as well but lets a program bind it, and the size it
  works out does not take the binding away: when what the binding
  reads changes, it gives the size again.

  Scenario Outline: A <type> refuses a binding on its implicit width
    Given the file "Bound.qml":
      """qml
      import QtQuick
      Item {
        property real wanted: 10
        <type> { implicitWidth: parent.wanted }
      }
      """
    Then loading "Bound.qml" is rejected

    Examples:
      | type          |
      | Row           |
      | Column        |
      | Grid          |
      | Flow          |
      | Text          |
      | TextInput     |
      | TextEdit      |
      | Image         |
      | AnimatedImage |
      | BorderImage   |
      | Loader        |

  Scenario Outline: A <type> keeps a binding on its implicit width
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"
        property real wanted: 10
        <type> {
          objectName: "layout"
          implicitWidth: root.wanted
          Rectangle { objectName: "cell"; implicitWidth: 30; implicitHeight: 10 }
        }
      }
      """
    When the property "implicitWidth" of "cell" is set to 40
    And the property "wanted" of "root" is set to 70
    Then the property "implicitWidth" of "layout" is 70

    Examples:
      | type        |
      | RowLayout   |
      | ColumnLayout |
      | GridLayout  |

  Scenario: A TextField takes a binding on its implicit width
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root; objectName: "root"
        property real wanted: 10
        TextField { objectName: "field"; implicitWidth: root.wanted }
      }
      """
    When the property "wanted" of "root" is set to 70
    Then the property "implicitWidth" of "field" is 70

  Scenario: A Shape keeps a binding on its implicit width when its path changes
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Shapes
      Item {
        id: root; objectName: "root"
        property real wanted: 10
        property real reach: 30
        Shape {
          objectName: "shape"
          implicitWidth: root.wanted
          ShapePath { PathLine { x: root.reach; y: 10 } }
        }
      }
      """
    When the property "reach" of "root" is set to 40
    And the property "wanted" of "root" is set to 70
    Then the property "implicitWidth" of "shape" is 70
