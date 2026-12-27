# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-propertyanimation.html
#   https://doc.qt.io/qt-6/qml-qtquick-numberanimation.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
# https://github.com/hal-c2/ljos-ui/issues/2166
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: An animation names a member of a value
  `property: "font.pixelSize"` and `properties: "p.x,p.y"` animate members of the value a
  property holds, as `border.width` animates a property of a group. The value's other
  members stay as they are, and may change while the animation runs.

  Scenario Outline: <type> takes <member> to its end
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point p: Qt.point(0, 7)
        property size s: Qt.size(0, 7)
        property rect r: Qt.rect(0, 2, 7, 4)
        property vector3d v: Qt.vector3d(0, 7, 0)
        property color c: "#000000"
        property var end: <member>
        property var other: <other>
        Text { id: t; font.pixelSize: 10; font.bold: true; font.family: "Foo" }
        Rectangle { id: b; border.width: 3; border.color: "#000000" }
        <type> {
          target: <target>; property: "<name>"; to: <to>; <how>; running: true
        }
      }
      """
    When 3 seconds pass
    Then the property "end" of "root" is <end>
    And the property "other" of "root" is <kept>

    Examples:
      | type              | target | name           | member           | to  | how             | end | other         | kept  |
      | NumberAnimation   | root   | p.x            | p.x              | 50  | duration: 100   | 50  | p.y           | 7     |
      | NumberAnimation   | root   | s.width        | s.width          | 50  | duration: 100   | 50  | s.height      | 7     |
      | NumberAnimation   | root   | r.x            | r.x              | 50  | duration: 100   | 50  | r.width       | 7     |
      | NumberAnimation   | root   | v.z            | v.z              | 50  | duration: 100   | 50  | v.y           | 7     |
      | NumberAnimation   | root   | c.g            | c.g              | 1   | duration: 100   | 1   | c.r           | 0     |
      | NumberAnimation   | t      | font.pixelSize | t.font.pixelSize | 30  | duration: 100   | 30  | t.font.bold   | true  |
      | NumberAnimation   | b      | border.color.b | b.border.color.b | 1   | duration: 100   | 1   | b.border.width | 3    |
      | PropertyAnimation | root   | p.x            | p.x              | 50  | duration: 100   | 50  | p.y           | 7     |
      | RotationAnimation | root   | v.x            | v.x              | 90  | duration: 100   | 90  | v.y           | 7     |
      | SmoothedAnimation | root   | p.x            | p.x              | 50  | velocity: 200   | 50  | p.y           | 7     |
      | SpringAnimation   | root   | p.x            | p.x              | 50  | spring: 5; damping: 0.5; epsilon: 0.5 | 50 | p.y | 7 |

  Scenario: Several members of one value are animated at once
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point p: Qt.point(0, 0)
        property point q: Qt.point(0, 0)
        property vector3d v: Qt.vector3d(0, 0, 0)
        property string ends: [p.x, p.y, q.x, q.y, v.x, v.y, v.z].join(" ")
        NumberAnimation { target: root; property: "p.x"; to: 50; duration: 100; running: true }
        NumberAnimation { target: root; property: "p.y"; to: 70; duration: 200; running: true }
        NumberAnimation { target: root; properties: "q.x,q.y"; to: 50; duration: 100; running: true }
        NumberAnimation { target: root; properties: "v.x, v.z"; to: 9; duration: 100; running: true }
      }
      """
    When 1 second passes
    Then the property "ends" of "root" is "50 70 50 50 9 0 9"

  Scenario: An int member tells its changes, not every step
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property var seen: []
        property string told: ""
        Text {
          id: t; font.pixelSize: 10
          onFontChanged: { root.seen.push(font.pixelSize); root.told = root.seen.join(" ") }
        }
        NumberAnimation {
          target: t; property: "font.pixelSize"; to: 12; duration: 400; running: true
        }
      }
      """
    When 1 second passes
    Then the property "told" of "root" is "10 11 12"

  Scenario Outline: <written> is written while p.x is animated
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point p: Qt.point(0, 0)
        property real px: p.x
        property real py: p.y
        function write() { <write> }
        NumberAnimation { target: root; property: "p.x"; to: 100; duration: 2000; running: true }
      }
      """
    When 500 milliseconds pass
    And the method "write" of "root" is called
    Then the property "py" of "root" is <py>
    When 500 milliseconds pass
    Then the property "px" of "root" is at least 20
    And the property "py" of "root" is <py>
    When 2 seconds pass
    Then the property "px" of "root" is 100
    And the property "py" of "root" is <py>

    Examples:
      | written          | write                 | py |
      | The member       | p.x = -500            | 0  |
      | Another member   | p.y = 7               | 7  |
      | The whole value  | p = Qt.point(-500, 9) | 9  |

  Scenario Outline: The binding of <bound> stays under the animation
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property int n: 10
        property real size: t.font.pixelSize
        property bool bold: t.font.bold
        Text { id: t; <binding> }
        NumberAnimation {
          target: t; property: "font.pixelSize"; to: 50; duration: 100; running: true
        }
      }
      """
    When 1 second passes
    Then the property "size" of "root" is 50
    When the property "n" of "root" is set to 20
    Then the property "size" of "root" is 20
    And the property "bold" of "root" is true

    Examples:
      | bound     | binding                                                        |
      | the member | font.pixelSize: n; font.bold: true                            |
      | the whole  | font: Qt.font({ family: "Foo", pixelSize: n, bold: true })    |

  Scenario: The binding of another member goes on while the animation runs
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property bool on: false
        property real size: t.font.pixelSize
        property bool bold: t.font.bold
        Text { id: t; font.pixelSize: 10; font.bold: on }
        NumberAnimation {
          target: t; property: "font.pixelSize"; to: 50; duration: 2000; running: true
        }
      }
      """
    When 1 second passes
    And the property "on" of "root" is set to true
    Then the property "bold" of "root" is true
    And the property "size" of "root" is at least 20
    When 2 seconds pass
    Then the property "size" of "root" is 50
    And the property "bold" of "root" is true

  Scenario Outline: A member is reached through <through>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property alias f: t.font
        property alias px: child.p
        property Item child: Item { id: child; property point p: Qt.point(0, 0) }
        property real end: <member>
        Text { id: t; font.pixelSize: 10 }
        NumberAnimation { target: root; property: "<name>"; to: 50; duration: 100; running: true }
      }
      """
    When 1 second passes
    Then the property "end" of "root" is 50

    Examples:
      | through                | name        | member           |
      | an alias to the value  | f.pixelSize | t.font.pixelSize |
      | an alias to a point    | px.y        | child.p.y        |
      | an object the item has | child.p.x   | child.p.x        |

  Scenario Outline: <name> is no member to animate
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point p: Qt.point(0, 7)
        property string s: "abc"
        property alias font: t.font
        Text { id: t; font.pixelSize: 10 }
        NumberAnimation { target: root; property: "<name>"; to: 50; duration: 100; running: true }
      }
      """
    When 1 second passes
    Then the log has a warning matching "Cannot animate non-existent property .<name>."

    Examples:
      | name      |
      | font.nope |
      | p.z       |
      | p.x.y     |
      | s.length  |

  Scenario: A member of a read-only value is not animated
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        readonly property point p: Qt.point(3, 7)
        property real px: p.x
        NumberAnimation { target: root; property: "p.x"; to: 50; duration: 100; running: true }
      }
      """
    When 1 second passes
    Then the log has a warning matching "Cannot animate read-only property .p.x."
    And the property "px" of "root" is 3
