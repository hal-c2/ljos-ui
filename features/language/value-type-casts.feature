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

  # https://github.com/hal-c2/ljos-ui/issues/2056
  @qt-parity
  Scenario Outline: A function that evaluates <expression> gets <is>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      Item {
        objectName: "root"
        property string is
        function run() {
          const key = "int"
          try { is = String(<expression>) } catch (e) { is = "" + e }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "is" of "root" is "<is>"

    Examples:
      | expression                              | is                      |
      | new Q.point()                           | QPointF(0, 0)           |
      | new Q.point(undefined)                  | QPointF(0, 0)           |
      | new Q.point({ x: 3, y: 4 })             | QPointF(3, 4)           |
      | new Q.point({ x: 3, y: 4 }, 5)          | QPointF(3, 4)           |
      | new Q.point(Qt.size(3, 4))              | QPointF(0, 0)           |
      | new Q.point([3, 4])                     | QPointF(0, 0)           |
      | new Q.size()                            | QSizeF(-1, -1)          |
      | new Q.rect({ x: 1, width: 2 })          | QRectF(1, 0, 2, 0)      |
      | new Q.vector2d("text")                  | QVector2D(0, 0)         |
      | new Q.vector3d("1,2,3")                 | QVector3D(1, 2, 3)      |
      | new Q.quaternion()                      | QQuaternion(1, 0, 0, 0) |
      | new Q.color()                           | #000000                 |
      | new Q.color("red")                      | #ff0000                 |
      | new Q.color(Qt.rgba(1, 0, 0, 1))        | #ff0000                 |
      | new Q.color(5)                          | #000000                 |
      | new Q.font("Arial").family              | Arial                   |
      | new Q.font({ pixelSize: 33 }).pixelSize | 33                      |
      | new Q.point() instanceof Q.point        | true                    |
      | Q[key]                                  | QML/int                 |
      | Q["po" + "int"] === Q.point             | true                    |
      | key in Q                                | true                    |
      | new Q.point(3, 4)                       | TypeError: Passing incompatible arguments to C++ functions from JavaScript is not allowed. |
      | new Q.size(null)                        | TypeError: Passing incompatible arguments to C++ functions from JavaScript is not allowed. |
      | new Q.font(5)                           | TypeError: Passing incompatible arguments to C++ functions from JavaScript is not allowed. |
      | Q.point()                               | TypeError: Function can only be called with \|new\|. |

  @qt-parity
  Scenario Outline: A script file that evaluates <expression> gets <is>
    Given the file "names.js":
      """js
      .pragma library
      .import QtQuick as Q
      function run(key) { return String(<expression>) }
      """
    And the QML:
      """qml
      import QtQuick
      import "names.js" as Names
      Item {
        objectName: "root"
        property string is: Names.run("int")
      }
      """
    Then the property "is" of "root" is "<is>"

    Examples:
      | expression                  | is             |
      | new Q.point()               | QPointF(0, 0)  |
      | new Q.point({ x: 3, y: 4 }) | QPointF(3, 4)  |
      | new Q.size()                | QSizeF(-1, -1) |
      | new Q.color("red")          | #ff0000        |
      | Q[key]                      | QML/int        |
      | 5.5 instanceof Q.int        | false          |

  @qt-parity
  Scenario Outline: A binding to <expression> is <is>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      Item {
        objectName: "root"
        property string key: "int"
        property string is: String(<expression>)
      }
      """
    Then the property "is" of "root" is "<is>"

    Examples:
      | expression                  | is             |
      | new Q.point()               | QPointF(0, 0)  |
      | new Q.point({ x: 3, y: 4 }) | QPointF(3, 4)  |
      | new Q.size()                | QSizeF(-1, -1) |
      | new Q.color("red")          | #ff0000        |
      | Q[key]                      | QML/int        |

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

  # Measured on Qt 6.11.2 and 6.12.1: a name is looked up at each place, and an
  # assignment that reads (`size += 1`) reads the type.
  @qt-parity
  Scenario Outline: One script reads the type of a name and writes the property, by <way>
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        id: item
        objectName: "root"
        property int size: 3
        property string string: "s"
        property string seen
        property string kept
        Component.onCompleted: {
          <script>
          kept = item.size + " " + item.string
        }
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the property "kept" of "root" is "<kept>"

    Examples:
      | way                           | script                                                                               | seen              | kept          |
      | a read and then a write       | seen = String(size); size = 8                                                        | QML/size          | 8 s           |
      | a write and then a read       | size = 8; seen = String(size)                                                        | QML/size          | 8 s           |
      | a write between two reads     | const was = String(size); size = 8; seen = was + " " + size                          | QML/size QML/size | 8 s           |
      | a read between two writes     | size = 8; seen = String(size); size = 9                                              | QML/size          | 9 s           |
      | a read in a function inside   | size = 8; seen = [1].map(() => String(size))[0]                                      | QML/size          | 8 s           |
      | a write in a function inside  | seen = String(size); [1].forEach(() => { size = 8 })                                 | QML/size          | 8 s           |
      | a loop that writes it         | seen = String(size); for (size of [1, 2]);                                           | QML/size          | 2 s           |
      | a variable of the name in one | seen = [1].map(() => { let size = 5; size = 6; return size }) + " " + size; size = 8 | 6 QML/size        | 8 s           |
      | an assignment that adds to it | seen = String(string); string += "a"                                                 | QML/string        | 3 QML/stringa |
      | one that adds before a read   | string += "a"; seen = String(string)                                                 | QML/string        | 3 QML/stringa |
      | a count up and its value      | seen = size++ + " " + size                                                           | NaN QML/size      | 0 s           |
      | a count down before a write   | --size; seen = String(size); string = "t"                                            | QML/size          | 0 t           |

  @qt-parity
  Scenario: A number added to the property of a value type's name is text, which the property does not take
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        id: item
        objectName: "root"
        property int size: 3
        property string said
        Component.onCompleted: {
          const type = String(size)
          try { size += 1 } catch (e) { said = type + ": " + e + ", " + item.size }
        }
      }
      """
    Then the property "said" of "root" is "QML/size: Error: Cannot assign QString to int, 3"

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
