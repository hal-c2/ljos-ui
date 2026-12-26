# Sources:
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html#value-type-behavior
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A value cast to a value type with as
  A file whose pragma ValueTypeBehavior is Addressable names the value types in its scripts, and
  any file names them through its import. A cast makes a value of the type of what is none, with a
  warning, unless the pragma is Assertable too: then what is not of the type gives no value.

  @qt-parity
  Scenario Outline: <value> as <type> is <text>, and the log says so
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        objectName: "root"
        property string bound: String(<value> as <type>)
        property string ran
        function run() { ran = String(<value> as <type>) }
        Component.onCompleted: run()
      }
      """
    Then the property "bound" of "root" is "<text>"
    And the property "ran" of "root" is "<text>"
    And the log has a warning matching "<warning>"

    Examples: a value made of another
      | value          | type       | text                    | warning                                                                       |
      | "text"         | int        | 0                       | Scenario.qml:7: Coercing a value to QML/int using a type assertion            |
      | "12"           | int        | 12                      | Scenario.qml:7: Coercing a value to QML/int using a type assertion            |
      | 5.7            | int        | 5                       | Scenario.qml:7: Coercing a value to QML/int using a type assertion            |
      | true           | int        | 1                       | Scenario.qml:7: Coercing a value to QML/int using a type assertion            |
      | "1.5"          | real       | 1.5                     | Scenario.qml:7: Coercing a value to QML/double using a type assertion         |
      | "text"         | double     | NaN                     | Scenario.qml:7: Coercing a value to QML/double using a type assertion         |
      | ""             | bool       | false                   | Scenario.qml:7: Coercing a value to QML/bool using a type assertion           |
      | 5              | string     | 5                       | Scenario.qml:7: Coercing a value to QML/string using a type assertion         |
      | 5              | date       | Invalid Date            | Scenario.qml:7: Coercing a value to QML/date using a type assertion           |
      | "red"          | color      | #ff0000                 | Scenario.qml:7: Coercing a value to QtQuick/color using a type assertion      |
      | 5              | color      | #000000                 | Scenario.qml:7: Coercing a value to QtQuick/color using a type assertion      |
      | ({x: 1, y: 2}) | point      | QPointF(1, 2)           | Scenario.qml:7: Coercing a value to QML/point using a type assertion          |
      | ({width: 3})   | size       | QSizeF(3, -1)           | Scenario.qml:7: Coercing a value to QML/size using a type assertion           |
      | ({x: 1})       | rect       | QRectF(1, 0, 0, 0)      | Scenario.qml:7: Coercing a value to QML/rect using a type assertion           |
      | ({x: 1, z: 3}) | vector3d   | QVector3D(1, 0, 3)      | Scenario.qml:7: Coercing a value to QtQuick/vector3d using a type assertion   |
      | ({x: 1})       | quaternion | QQuaternion(1, 1, 0, 0) | Scenario.qml:7: Coercing a value to QtQuick/quaternion using a type assertion |

    Examples: no value
      | value            | type  | text      | warning                                                                                       |
      | Qt.point(1, 2)   | size  | null      | Scenario.qml:7: Coercing between incompatible value types mistakenly yields null              |
      | Qt.rect(1,2,3,4) | color | null      | Scenario.qml:7: Coercing between incompatible value types mistakenly yields null              |
      | Qt.size(1, 2)    | int   | null      | Scenario.qml:7: Coercing between incompatible value types mistakenly yields null              |
      | SafeArea.margins | rect  | null      | Scenario.qml:7: Coercing between incompatible value types mistakenly yields null              |
      | parent           | point | null      | Scenario.qml:7: Coercing from instances of object types to value types mistakenly yields null |
      | 5                | point | undefined | Could not find any constructor for value type                                                 |

  @qt-parity
  Scenario Outline: <value> as <type> is the value itself
    Given the QML:
      """qml
      pragma ValueTypeBehavior: <behavior>
      import QtQuick
      Item {
        objectName: "root"
        Text { id: label; font.pixelSize: 24 }
        property string text: String(<value> as <type>)
        property bool same: (<value> as <type>) === <value>
      }
      """
    Then the property "text" of "root" is "<text>"
    And the property "same" of "root" is true
    And the log has no warnings

    Examples:
      | behavior                | value                | type     | text            |
      | Addressable             | 5                    | int      | 5               |
      | Addressable             | 5.5                  | real     | 5.5             |
      | Addressable             | "text"               | string   | text            |
      | Addressable             | true                 | bool     | true            |
      | Addressable             | Qt.point(1, 2)       | point    | QPointF(1, 2)   |
      | Addressable             | Qt.vector2d(1, 2)    | vector2d | QVector2D(1, 2) |
      | Addressable             | Qt.color("red")      | color    | #ff0000         |
      | Addressable             | label.font.pixelSize | int      | 24              |
      | Assertable, Addressable | Qt.size(1, 2)        | size     | QSizeF(1, 2)    |
      | Assertable, Addressable | 5                    | int      | 5               |

  @qt-parity
  Scenario Outline: Under Assertable <value> as <type> makes nothing
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable, Assertable
      import QtQuick
      Item {
        id: item
        objectName: "root"
        property string text: String(<value> as <type>)
      }
      """
    Then the property "text" of "root" is "<text>"
    And the log has no warnings

    Examples:
      | value          | type   | text      |
      | "text"         | int    | undefined |
      | 5.7            | int    | undefined |
      | 5              | string | undefined |
      | "red"          | color  | undefined |
      | Qt.point(1, 2) | size   | undefined |
      | ({x: 1})       | point  | undefined |
      | item           | int    | null      |
      | item           | point  | undefined |

  @qt-parity
  Scenario Outline: The last word of the pragma on a behavior counts, as in <behavior>
    Given the QML:
      """qml
      pragma ValueTypeBehavior: <behavior>
      import QtQuick
      Item {
        objectName: "root"
        property string text: String("12.5" as int)
      }
      """
    Then the property "text" of "root" is "<text>"

    Examples:
      | behavior                              | text      |
      | Inaddressable, Addressable            | 12        |
      | Addressable, Assertable, Inassertable | 12        |
      | Addressable, Inassertable, Assertable | undefined |

  @qt-parity
  Scenario Outline: An object cast to <type> is null
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        objectName: "root"
        Rectangle { id: box }
        property bool none: (box as <type>) === null
        property bool groupIsNone: (box.border as <type>) === null
      }
      """
    Then the property "none" of "root" is true
    And the property "groupIsNone" of "root" is true

    Examples:
      | type   |
      | int    |
      | string |
      | point  |
      | color  |
      | font   |

  @qt-parity
  Scenario: Every file names a value type through its import
    Given the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      import QtQml as M
      Item {
        objectName: "root"
        property var point: Qt.point(1, 2)
        property string whole: String("12" as Q.int)
        property string of: String(point as M.point)
        property bool other: (point as Q.size) === null
        property bool is: point instanceof Q.point
        property bool isNot: point instanceof Q.size
        property string shown: [Q.size, Q.color, Q.real].join(" ")
        property bool one: Q.int === M.int && Q.real === Q.double
      }
      """
    Then the property "whole" of "root" is "12"
    And the property "of" of "root" is "QPointF(1, 2)"
    And the property "other" of "root" is true
    And the property "is" of "root" is true
    And the property "isNot" of "root" is false
    And the property "shown" of "root" is "QML/size QtQuick/color QML/double"
    And the property "one" of "root" is true

  @qt-parity
  Scenario: A value type's name is the type over a property, and the property where it is written
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        id: item
        objectName: "root"
        property int size: 3
        property string read: String(size)
        property string through: String(item.size)
        property string own
        Component.onCompleted: {
          size = 8
          const point = 7
          own = String(point)
        }
      }
      """
    Then the property "read" of "root" is "QML/size"
    And the property "through" of "root" is "8"
    And the property "own" of "root" is "7"

  @qt-parity
  Scenario: A cast to no type of the file is a name that is not there
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string said
        Component.onCompleted: {
          try { said = String(5 as int) } catch (e) { said = String(e) }
        }
      }
      """
    Then the property "said" of "root" is "ReferenceError: int is not defined"

  @qt-parity
  Scenario Outline: A small letter's name in a cast is what the script has under it, under <pragma>
    Given the QML:
      """qml
      pragma <pragma>
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int count: 5
        property string local
        property string others
        property string none
        Text { id: label }
        function tried(f) { try { return String(f()) } catch (e) { return String(e) } }
        Component.onCompleted: {
          const r = Rectangle, t = Text, o = {}
          local = [(label as r) === null, (label as t) === label].join()
          others = [label as o, label as root, label as count].map(it => it === null).join()
          none = tried(() => label as nosuch) + ", " + tried(() => 5 as nosuch)
        }
      }
      """
    Then the property "local" of "root" is "true,true"
    And the property "others" of "root" is "true,true,true"
    And the property "none" of "root" is "ReferenceError: nosuch is not defined, ReferenceError: nosuch is not defined"

    Examples:
      | pragma                                     |
      | ComponentBehavior: Bound                   |
      | ValueTypeBehavior: Addressable             |
      | ValueTypeBehavior: Addressable, Assertable |

  @qt-parity
  Scenario Outline: A member written through a cast is written where the value is, by <write>
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        objectName: "root"
        property int big: 12
        Text { objectName: "label"; id: label; font.pixelSize: parent.big }
        Component.onCompleted: {
          <write>
          big = 24
        }
      }
      """
    Then the property "font.italic" of "label" is true
    And the property "font.pixelSize" of "label" is 24

    Examples:
      | write                                                      |
      | (label.font as font).italic = true                         |
      | const f = label.font as font; f.italic = true              |
      | const r = label.font; const f = r as font; f.italic = true |
