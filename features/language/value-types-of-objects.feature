# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-font.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# Found by ljos-fuzz (bindings), bucket
# warning:assign(ljos-only):Unable_to_assign_QQuickText_QML_N_to_QPointF.

@qt-parity
Feature: What a value type is made of an object's properties
  A point, a size, a colour, a font or another value given an object is made of the
  properties it has by the names of the value's parts, whether the object is one of the
  scene or a script's own. A part the object has not is the empty value's. The value is
  made once: it does not follow the object, and nothing is warned about.

  Scenario Outline: A <type> given an object of the scene is made of its properties
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        QtObject {
          id: parts
          property real x: 3
          property int y: 4
          property real z: 5
          property real w: 6
          property real width: 7
          property real height: 8
          property real scalar: 9
          property real r: 1
          property real g: 0
          property real b: 0.2
        }
        property <type> v: parts
        property string seen: String(v)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | type       | seen                    |
      | point      | QPointF(3, 4)           |
      | size       | QSizeF(7, 8)            |
      | rect       | QRectF(3, 4, 7, 8)      |
      | vector2d   | QVector2D(3, 4)         |
      | vector3d   | QVector3D(3, 4, 5)      |
      | vector4d   | QVector4D(3, 4, 5, 6)   |
      | quaternion | QQuaternion(9, 3, 4, 5) |
      | color      | #ff0033                 |

  Scenario Outline: A point <how> an object of the scene is its x and y
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        Item { id: inner; x: 3; y: 4 }
        property var held: inner
        property point v
        property alias other: root.v
        property string seen
        signal sent(at: point)
        onSent: at => v = at
        function pass(o) { return o }
        function take(at: point) { v = at }
        Binding { id: late; target: root; property: "v"; value: inner; when: false }
        function go() { <write>; seen = String(v) }
      }
      """
    When the method "go" of "root" is called
    Then the property "seen" of "root" is "QPointF(3, 4)"
    And the log has no warning matching "assign|convert"

    Examples:
      | how                       | write                          |
      | a script gives            | v = inner                      |
      | given what a variable has | v = held                       |
      | given what a call returns | v = pass(inner)                |
      | given through an alias of | other = inner                  |
      | bound by a script to      | v = Qt.binding(() => inner)    |
      | a Binding gives           | late.when = true               |
      | a signal carries for      | sent(inner)                    |
      | a parameter is made of    | take(inner)                    |

  Scenario: A value made of an object does not follow it
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Item { id: inner; x: 3; y: 4 }
        property point v: inner
        property string seen
        function go() { inner.x = 30; seen = String(v) }
      }
      """
    When the method "go" of "root" is called
    Then the property "seen" of "root" is "QPointF(3, 4)"

  Scenario Outline: A <type> given an object of the scene without its parts is the empty value
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        QtObject { id: bare }
        property <type> v: bare
        property string seen: String(<read>)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | type       | read    | seen                    |
      | point      | v       | QPointF(0, 0)           |
      | size       | v       | QSizeF(-1, -1)          |
      | quaternion | v       | QQuaternion(1, 0, 0, 0) |
      | color      | v.valid | false                   |

  Scenario Outline: A part of an object of the scene that is <what> gives <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        QtObject { id: parts; property var width: <part>; property real height: 2 }
        property size v: parts
        property string seen: String(v)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | what                 | part  | seen          |
      | the text of a number | " 5 " | QSizeF(5, 2)  |
      | another text         | "zz"  | QSizeF(-1, 2) |
      | a hexadecimal text   | "0x1" | QSizeF(-1, 2) |
      | an empty text        | ""    | QSizeF(-1, 2) |
      | a bool               | true  | QSizeF(1, 2)  |
      | null                 | null  | QSizeF(-1, 2) |

  Scenario Outline: A part of a script's object that is <part> is the number JavaScript makes of it
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property var o: ({ width: <part>, height: 2 })
        property size v: o
        property string seen: String(v)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | part      | seen           |
      | "7"       | QSizeF(7, 2)   |
      | "zz"      | QSizeF(nan, 2) |
      | "0x10"    | QSizeF(16, 2)  |
      | ""        | QSizeF(0, 2)   |
      | null      | QSizeF(0, 2)   |
      | undefined | QSizeF(-1, 2)  |
      | true      | QSizeF(1, 2)   |
      | [3]       | QSizeF(3, 2)   |
      | ({})      | QSizeF(nan, 2) |

  Scenario Outline: A font given <what> takes the members it has
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        QtObject {
          id: scene
          property string family: "Zed"
          property string pixelSize: "30"
          property int weight: 300
          property bool bold: true
          property string italic: "false"
          property int underline: 1
          property string capitalization: "AllUppercase"
        }
        property var o: ({ family: "Zed", pointSize: 12, pixelSize: "30", weight: 300, bold: true, italic: 0, underline: 1, capitalization: Font.AllUppercase })
        property font v: <given>
        property string seen: [v.family, v.pixelSize, v.weight, v.italic, v.underline, v.strikeout, v.capitalization].join()
      }
      """
    Then the property "seen" of "root" is "Zed,30,300,false,true,false,1"
    And the log has no warning matching "assign"

    Examples:
      | what                   | given |
      | an object of the scene | scene |
      | a script's object      | o     |

  Scenario Outline: A <type> <how> has <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Item { id: inner; x: 3; y: 4 }
        property <type> ps
        property string seen
        function go() { <write>; seen = Array.from(ps).join(" ") }
      }
      """
    When the method "go" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | type        | how                                | write                              | seen                        |
      | list<point> | assigned an array of objects       | ps = [inner, { x: 1, y: "2" }]     | QPointF(3, 4) QPointF(1, 2) |
      | list<point> | an object of the scene is added to | ps.push(inner)                     | QPointF(0, 0)               |
      | list<point> | a script's object is added to      | ps.push({ x: 1, y: 2 })            | QPointF(1, 2)               |
      | list<point> | assigned a script's object         | ps = { x: 1, y: 2 }                | QPointF(0, 0)               |
      | list<point> | assigned an object of the scene    | ps = inner                         | QPointF(0, 0)               |

  Scenario Outline: <method> makes a value of an object of the scene
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        Item { id: inner; x: 3; y: 4; width: 5; height: 6 }
        property string seen
        Component {
          id: typed
          QtObject { property point at; property size area }
        }
        function go() {
          const o = <make>
          seen = String(o.at) + " " + String(o.area)
        }
      }
      """
    When the method "go" of "root" is called
    Then the property "seen" of "root" is "QPointF(3, 4) QSizeF(5, 6)"
    And the log has no warning matching "assign|set initial"

    Examples:
      | method         | make                                                                        |
      | createObject   | typed.createObject(root, { at: inner, area: inner })                        |
      | incubateObject | typed.incubateObject(root, { at: inner, area: inner }, Qt.Synchronous).object |

  Scenario Outline: A colour given an object of the scene with <parts> parts is made of them
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        QtObject { id: hsv; property real r: 1; property real hsvHue: 0.5; property real hsvSaturation: 1; property real hsvValue: 1 }
        QtObject { id: hsl; property real hslHue: 0.5; property string hslSaturation: "1"; property real hslLightness: 0.5 }
        property color v: <parts>
        property string seen: String(v)
      }
      """
    Then the property "seen" of "root" is "#00ffff"

    Examples:
      | parts |
      | hsv   |
      | hsl   |

  Scenario: A font takes no families of an object of the scene, and a null name is empty
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        QtObject {
          id: names
          property var family: null
          property var styleName: null
          property var families: ["Zed", "Zee"]
          property int pixelSize: 20
          property int size: 30
        }
        property font v: names
        property string seen: [v.family, v.styleName, v.pixelSize].join()
      }
      """
    Then the property "seen" of "root" is ",,20"

  Scenario: A state gives a point an object of the scene
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        Item { id: inner; x: 3; y: 4 }
        property point v
        property string seen
        states: State { name: "on"; PropertyChanges { root.v: inner } }
        function go() { state = "on"; seen = String(v) }
      }
      """
    When the method "go" of "root" is called
    Then the property "seen" of "root" is "QPointF(3, 4)"
    And the log has no warning matching "assign"

  Scenario Outline: A <animation> gives a <type> the empty value of an object of the scene
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        Item { id: inner; x: 3; y: 4; width: 5; height: 6 }
        property <type> v: <start>
        property string seen
        <animation> { id: animation; target: root; property: "v"; <given> }
        function go() { animation.start(); seen = String(v) }
      }
      """
    When the method "go" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign|convert"

    Examples:
      | animation         | type  | start               | given                  | seen               |
      | PropertyAction    | point | Qt.point(1, 1)      | value: inner           | QPointF(0, 0)      |
      | PropertyAction    | size  | Qt.size(1, 1)       | value: inner           | QSizeF(-1, -1)     |
      | PropertyAction    | rect  | Qt.rect(1, 1, 1, 1) | value: inner           | QRectF(0, 0, 0, 0) |
      | PropertyAnimation | size  | Qt.size(1, 1)       | to: inner; duration: 0 | QSizeF(-1, -1)     |
