# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#grouped-properties
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#attached-properties-and-attached-signal-handlers
#   https://doc.qt.io/qt-6/qml-qtquick-rectangle.html#border-prop
#   https://tc39.es/ecma262/#sec-weakmap-objects
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A grouped or attached property is one object
  `rect.border` is the same object each time a script reads it, and so is what a type attached to
  an object. A script compares them, and has them for the keys of a Map, a Set or a WeakMap.

  @qt-parity
  Scenario Outline: <group> is the object it was
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      import QtQuick.Layouts
      Item {
        id: root
        objectName: "root"
        Rectangle { id: rect; Layout.fillWidth: true }
        Button { id: button }
        MouseArea { id: area }
        Flickable { id: flick }
        readonly property bool bound: <group> === <group>
        property bool same
        Component.onCompleted: same = <group> === <group> && Object.is(<group>, <group>)
      }
      """
    Then the property "bound" of "root" is true
    And the property "same" of "root" is true
    And the log has no warnings

    Examples: a grouped property
      | group             |
      | rect.border       |
      | rect.anchors      |
      | rect.layer        |
      | button.icon       |
      | button.palette    |
      | area.drag         |
      | flick.visibleArea |

    Examples: what a type attached
      | group              |
      | rect.Layout        |
      | rect.Keys          |
      | rect.KeyNavigation |
      | rect.Accessible    |
      | rect.Drag          |
      | button.ToolTip     |

  @qt-parity
  Scenario Outline: The group is the same object <how>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        objectName: "root"
        id: root
        property alias edge: rect.border
        property var held: rect.border
        property bool same
        signal passed(var group)
        property var got
        onPassed: (group) => got = group
        Rectangle { id: rect; Layout.fillWidth: true }
        function look() { const first = rect.border; same = <script> }
      }
      """
    When the method "look" of "root" is called
    Then the property "same" of "root" is true
    And the log has no warnings

    Examples:
      | how                              | script                                                                                         |
      | through an alias of it           | root.edge === rect.border && edge === rect.border                                              |
      | in a property that holds it      | held === rect.border                                                                           |
      | as the argument of a signal      | (passed(rect.border), got === rect.border)                                                     |
      | after a member of it was written | (rect.border.width += 1, first === rect.border)                                                |
      | as the key of a Map              | new Map([[first, 1], [rect.border, 2]]).size === 1                                             |
      | in a Set                         | new Set([first, rect.border, rect.anchors, rect.anchors, rect.Layout, rect.Layout]).size === 3 |
      | as the key of a WeakMap          | new WeakMap([[first, 1], [rect.Layout, 2]]).get(rect.border) === 1                             |
      | to a list's indexOf              | [rect.anchors, first].indexOf(rect.border) === 1                                               |

  @qt-parity
  Scenario Outline: The group of another <what> is another object
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property bool same
        Rectangle { id: rect }
        Rectangle { id: other }
        function look() { same = <script> }
      }
      """
    When the method "look" of "root" is called
    Then the property "same" of "root" is false

    Examples:
      | what   | script                       |
      | object | rect.border === other.border |
      | name   | rect.border === rect.anchors |

  @qt-parity
  Scenario: What a script puts on the group is there at the next read
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property int count
        Rectangle { id: rect }
        function mark() { rect.border.mine = 4; count = rect.border.mine }
      }
      """
    When the method "mark" of "root" is called
    Then the property "count" of "root" is 4

  @qt-parity
  Scenario: The groups of an object that takes no more members still read and write
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string seen
        Rectangle { id: rect; border.width: 3 }
        function seal() {
          Object.preventExtensions(rect)
          rect.border.width += 1
          seen = rect.border.width + " " + Object.getOwnPropertyNames(rect).some(n => n.startsWith("__"))
        }
      }
      """
    When the method "seal" of "root" is called
    Then the property "seen" of "root" is "4 false"
    And the log has no warnings
