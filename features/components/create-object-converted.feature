# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   https://doc.qt.io/qt-6/qml-color.html
# Verified on Qt 6.11.2 and 6.12.0 (qml6, offscreen); the scenarios marked
# @qt-diverges say where the two differ and which one Ljós follows.
# Found by ljos-fuzz (creation), buckets value:load-handlers:bool, value:step:bool,
# value:step:number, value:step:text-number, value:load-handlers:invalid-qt,
# value:load-handlers:nan-ljos, value:onChanged+onCompleted:empty-qt and
# warning:other(qt-only):Could_not_set_initial_property_pN; and, with Qt 6.11.2 as the
# oracle, value:step:null-ljos and the other buckets of an object Qt 6.12.0 gives back null.

@qt-parity
Feature: What createObject makes of its initial properties
  An initial property is converted to the property's type as a value from outside QML is:
  a string "0" is false, a number is rounded to an int, a bool too, and what is no colour is an invalid
  one. One that cannot be converted at all is told, and createObject gives back no object.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 3
        property string seen: ""
        property string log: ""
        Component {
          id: typed
          QtObject {
            property bool b: true
            property int i
            property color c: "red"
            property real r: root.n * 2
            property point at
            onRChanged: root.log += "r;"
          }
        }
        function give(props) {
          var o = typed.createObject(root, props)
          seen = o === null ? "none" : [o.b, o.i, o.c.valid, o.r].join(",")
        }
        function giveNaN() { give({i: NaN}) }
      }
      """

  Scenario Outline: An initial <type> given <given> is converted
    When the method "give" of "root" is called with {"<prop>": <given>}
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "Could not set initial property"

    Examples:
      | type   | prop | given   | seen           |
      | bool   | b    | "0"     | false,0,true,6 |
      | bool   | b    | 0.1     | false,0,true,6 |
      | bool   | b    | "false" | false,0,true,6 |
      | int    | i    | "2.5"   | true,3,true,6  |
      | int    | i    | 2.5     | true,3,true,6  |
      | int    | i    | -2.5    | true,-3,true,6 |
      | colour | c    | false   | true,0,false,6 |
      | colour | c    | 3       | true,0,false,6 |

  Scenario: An initial int given NaN is told
    When the method "giveNaN" of "root" is called
    Then the log has a warning matching "Could not set initial property i"

  Scenario: An initial property that cannot be converted is told
    When the method "give" of "root" is called with {"r": ""}
    Then the log has a warning matching "Could not set initial property r"

  # Qt 6.11.2 makes the object with the int at 0; Qt 6.12.0 completes it,
  # destroys it and gives back null. Ljós follows 6.12.
  @qt-diverges
  Scenario: An initial int given NaN leaves no object
    When the method "giveNaN" of "root" is called
    Then the property "seen" of "root" is "none"

  # Qt 6.11.2 makes the object with the real at 0 and its binding gone;
  # Qt 6.12.0 completes it, destroys it and gives back null. Ljós follows 6.12.
  @qt-diverges
  Scenario: An initial real given "" leaves no object
    When the method "give" of "root" is called with {"r": ""}
    Then the property "seen" of "root" is "none"

  # Qt 6.11.2 makes the object with the point at the origin; Qt 6.12.0 says it
  # cannot set the point, completes the object, destroys it and gives back
  # null. Ljós follows 6.12.
  @qt-diverges
  Scenario Outline: An initial point given <given> leaves no object
    When the method "give" of "root" is called with {"at": <given>}
    Then the property "seen" of "root" is "none"
    And the log has a warning matching "Could not set initial property at"

    Examples:
      | given |
      | 0     |
      | false |
      | ""    |

  # Issue #2066. Qt 6.11.2 makes the object, a point at the origin and any other type with
  # its own value; Qt 6.12.1 gives back null. Ljós follows 6.12, as above.
  @qt-diverges
  Scenario Outline: An initial <type> given <given> leaves no object
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "maker"
        property string seen
        Component { id: component; QtObject { property <type> given: <own> } }
        function run() { seen = String(component.createObject(root, { given: <given> })) }
      }
      """
    When the method "run" of "maker" is called
    Then the property "seen" of "maker" is "null"
    And the log has a warning matching "Could not set initial property given"

    Examples:
      | type   | own            | given                   |
      | point  | Qt.point(9, 9) | new Date(4)             |
      | point  | Qt.point(9, 9) | new URL("http://a.b/c") |
      | point  | Qt.point(9, 9) | /a/                     |
      | color  | "blue"         | /a/                     |
      | string | "own"          | /a/                     |
      | url    | "x:y"          | new Date(4)             |

  # Issue #2066. The same on Qt 6.11.2 and 6.12.1.
  Scenario Outline: An initial <type> given <given> is <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "maker"
        property string seen
        Component { id: component; QtObject { property <type> given: <own> } }
        function run() { seen = String(component.createObject(root, { given: <given> }).given) }
      }
      """
    When the method "run" of "maker" is called
    Then the property "seen" of "maker" is "<seen>"
    And the log has no warnings

    Examples:
      | type       | own                       | given                                  | seen                   |
      | point      | Qt.point(9, 9)            | { x: 1, y: 2 }                         | QPointF(1, 2)          |
      | point      | Qt.point(9, 9)            | { y: 2 }                               | QPointF(0, 2)          |
      | point      | Qt.point(9, 9)            | {}                                     | QPointF(0, 0)          |
      | point      | Qt.point(9, 9)            | function () { return 1 }               | QPointF(0, 0)          |
      | size       | Qt.size(9, 9)             | { width: 4, height: 5 }                | QSizeF(4, 5)           |
      | rect       | Qt.rect(9, 9, 9, 9)       | { x: 1, y: 2, width: 4, height: 5 }    | QRectF(1, 2, 4, 5)     |
      | vector2d   | Qt.vector2d(9, 9)         | { x: 1, y: 2 }                         | QVector2D(1, 2)        |
      | vector3d   | Qt.vector3d(9, 9, 9)      | { x: 1, y: 2, z: 3 }                   | QVector3D(1, 2, 3)     |
      | vector4d   | Qt.vector4d(9, 9, 9, 9)   | { x: 1, y: 2, z: 3, w: 4 }             | QVector4D(1, 2, 3, 4)  |
      | quaternion | Qt.quaternion(9, 9, 9, 9) | { scalar: 5, x: 1, y: 2, z: 3 }        | QQuaternion(5, 1, 2, 3) |
      | color      | "blue"                    | { r: 1 }                               | #ff0000                |
      | color      | "blue"                    | function () { return 1 }               | #000000                |
      | color      | "blue"                    | new Date(4)                            | #000000                |
      | color      | "blue"                    | new URL("http://a.b/c")                | #000000                |
      | string     | "own"                     | new URL("http://a.b/c")                | http://a.b/c           |
      | string     | "own"                     | new Date(NaN)                          |                        |
      | url        | "x:y"                     | new URL("http://a.b/c")                | http://a.b/c           |

  # Issue #2066. An assignment gives the text JavaScript prints for the Date. The same on Qt
  # 6.11.2 and 6.12.1.
  Scenario: An initial string given a Date is its ISO text to the millisecond
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "maker"
        property bool same
        Component { id: component; QtObject { property string given } }
        function run() {
          same = component.createObject(root, { given: new Date(2026, 0, 2, 3, 4, 5, 6) }).given === "2026-01-02T03:04:05.006"
        }
      }
      """
    When the method "run" of "maker" is called
    Then the property "same" of "maker" is true
    And the log has no warnings

  # Issue #2066. The same on Qt 6.11.2 and 6.12.1.
  Scenario: An initial font given an object takes its fields and the type's own for the rest
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "maker"
        property string seen
        Component { id: component; Text { font.bold: true } }
        function run() {
          const font = component.createObject(root, { font: { family: "given", pixelSize: 7 } }).font
          seen = [font.family, font.pixelSize, font.bold].join(" ")
        }
      }
      """
    When the method "run" of "maker" is called
    Then the property "seen" of "maker" is "given 7 false"
    And the log has no warnings
