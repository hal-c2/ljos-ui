# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#binding-method
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A script writes one member of a value
  `label.font.italic = true` ends what `font.italic` was bound to, and nothing else: the other
  members of the font go on following what they are bound to. Writing the whole value ends them all.

  Background:
    Given the file "writes.js":
      """js
      function make(target) { target.font.italic = true }
      function own() { label.font.italic = true }
      function unqualified() { face.italic = true }
      """
    And the file "Caption.qml":
      """qml
      import QtQuick
      Text { font.pixelSize: 12 }
      """

  @qt-parity
  Scenario Outline: A font's size goes on following when <who> writes its italic
    Given the QML:
      """qml
      import QtQuick
      import "writes.js" as Writes
      Item {
        id: root
        objectName: "root"
        property real n: 12
        property alias whole: label.font
        property alias slanted: label.font.italic
        readonly property string is: label.font.pixelSize + " " + label.font.italic
        Caption { id: label; font.pixelSize: root.n }
        function write() { <write> }
      }
      """
    When the method "write" of "root" is called
    Then the property "is" of "root" is "12 true"
    When the property "n" of "root" is set to 24
    Then the property "is" of "root" is "24 true"
    And the log has no warnings

    Examples:
      | who                               | write                                          |
      | the object's own file             | label.font.italic = true                       |
      | a name in brackets                | label["font"]["italic"] = true                 |
      | an alias of the font              | whole.italic = true                            |
      | an alias of the member            | slanted = true                                 |
      | a variable that holds the font    | const f = label.font; f.italic = true          |
      | a variable that may be assigned   | let f = label.font; f.italic = true            |
      | a script file given the object    | Writes.make(label)                             |
      | a script file by the object's id  | Writes.own()                                   |

  @qt-parity
  Scenario: A script file writes a member of a property of the file that imports it
    Given the QML:
      """qml
      import QtQuick
      import "writes.js" as Writes
      Item {
        id: root
        objectName: "root"
        property real n: 12
        property font face
        face.pixelSize: n
        readonly property string is: face.pixelSize + " " + face.italic
        function write() { Writes.unqualified() }
      }
      """
    When the method "write" of "root" is called
    And the property "n" of "root" is set to 24
    Then the property "is" of "root" is "24 true"
    And the log has no warnings

  @qt-parity
  Scenario: A member of a singleton's font is written
    Given the file "qmldir":
      """
      singleton Look 1.0 Look.qml
      """
    And the file "Look.qml":
      """qml
      pragma Singleton
      import QtQuick
      QtObject {
        property real n: 12
        property font face
        face.pixelSize: n
        readonly property string is: face.pixelSize + " " + face.italic + " " + face.bold
      }
      """
    And the QML:
      """qml
      import QtQuick
      import "."
      Item {
        objectName: "root"
        readonly property string is: Look.is
        function write() {
          Look.face.italic = true
          Look.face.bold = Qt.binding(() => Look.n > 20)
        }
        function grow() { Look.n = 24 }
      }
      """
    When the method "write" of "root" is called
    Then the property "is" of "root" is "12 true false"
    When the method "grow" of "root" is called
    Then the property "is" of "root" is "24 true true"

  @qt-parity
  Scenario: The member written no longer follows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 12
        readonly property string is: label.font.pixelSize + " " + label.font.letterSpacing
        Text { id: label; font.pixelSize: root.n; font.letterSpacing: root.n }
        function write() { label.font.pixelSize += 1 }
      }
      """
    When the method "write" of "root" is called
    Then the property "is" of "root" is "13 12"
    When the property "n" of "root" is set to 24
    Then the property "is" of "root" is "13 24"

  @qt-parity
  Scenario: The whole font written ends every member's binding
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 12
        readonly property string is: label.font.pixelSize + " " + label.font.italic
        Text { id: label; font.pixelSize: root.n; font.italic: root.n > 20 }
        function write() { label.font = Qt.font({ pixelSize: 9 }) }
      }
      """
    When the method "write" of "root" is called
    And the property "n" of "root" is set to 24
    Then the property "is" of "root" is "9 false"

  @qt-parity
  Scenario: A member written ends the binding of the whole font
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 12
        readonly property string is: label.font.pixelSize + " " + label.font.italic
        Text { id: other; font.pixelSize: root.n }
        Text { id: label; font: other.font }
        function write() { label.font.italic = true }
      }
      """
    When the method "write" of "root" is called
    And the property "n" of "root" is set to 24
    Then the property "is" of "root" is "12 true"

  @qt-parity
  Scenario: Qt.binding binds the member it is written to
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 12
        readonly property string is: label.font.pixelSize + " " + label.font.letterSpacing
        Text { id: label; font.pixelSize: root.n; font.letterSpacing: root.n }
        function write() {
          label.font.pixelSize = 40
          label.font.pixelSize = Qt.binding(() => root.n * 2)
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "is" of "root" is "24 12"
    When the property "n" of "root" is set to 20
    Then the property "is" of "root" is "40 20"

  # Qt 6.11: the write has ended the member's binding by the time a value of another type is
  # refused. A function is refused before.
  @qt-parity
  Scenario Outline: A write of <what> that is refused <ends> the member's binding
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 12
        property string said
        readonly property string is: label.font.pixelSize + " " + label.font.letterSpacing
        Text { id: label; font.pixelSize: root.n; font.letterSpacing: root.n }
        function write() {
          // A function's refusal is a plain text on Qt, an Error with it in Ljós.
          try { label.font.pixelSize = <value> } catch (e) { said = e.message ?? e }
        }
      }
      """
    When the method "write" of "root" is called
    And the property "n" of "root" is set to 24
    Then the property "said" of "root" is "<said>"
    And the property "is" of "root" is "<is>"

    Examples:
      | what       | value    | ends   | said                                                     | is    |
      | text       | "x"      | ends   | Cannot assign QString to int                             | 12 24 |
      | a function | () => 20 | leaves | Cannot assign JavaScript function to value-type property | 24 24 |

  @qt-parity
  Scenario Outline: A member of a <type> goes on following when another is written
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 1
        property <type> v
        v.<bound>: n
        readonly property string is: v.<bound> + " " + v.<written>
        function write() { v.<written> = 5 }
      }
      """
    When the method "write" of "root" is called
    And the property "n" of "root" is set to 3
    Then the property "is" of "root" is "3 5"
    And the log has no warnings

    Examples:
      | type       | bound | written |
      | point      | x     | y       |
      | size       | width | height  |
      | rect       | x     | width   |
      | vector2d   | y     | x       |
      | vector3d   | x     | z       |
      | vector4d   | w     | x       |
      | quaternion | x     | y       |

  @qt-parity
  Scenario: A channel of a colour goes on following when another is written
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real n: 0
        property color c
        c.r: n
        readonly property string is: String(c)
        function write() { c.b = 1 }
      }
      """
    When the method "write" of "root" is called
    And the property "n" of "root" is set to 1
    Then the property "is" of "root" is "#ff00ff"

  # Qt 6.11: the icon is a value itself, so its colour is a value in a value. Qt throws the text
  # alone, and Ljós an Error with it.
  @qt-parity
  Scenario: Qt.binding is refused for a channel of a button's icon
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root
        objectName: "root"
        property real n: 1
        property string said
        readonly property string is: String(button.icon.color)
        Button { id: button; icon.color: "black" }
        function bind() {
          try { button.icon.color.r = Qt.binding(() => root.n) } catch (e) { said = String(e).replace("Error: ", "") }
        }
        function write() { button.icon.color.r = 1 }
      }
      """
    When the method "bind" of "root" is called
    Then the property "said" of "root" is "Cannot create binding on nested value type property"
    And the property "is" of "root" is "#000000"
    When the method "write" of "root" is called
    Then the property "is" of "root" is "#ff0000"

  # https://github.com/hal-c2/ljos-ui/issues/2057
  # Qt 6.11: a write to a value in a value leaves the binding of that value be. A border is an object.
  @qt-parity
  Scenario Outline: A script writes a channel of a bound colour <of>, and the binding <goes>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        property color tint: "#102030"
        property alias icon: button.icon
        property alias shade: button.icon.color
        property string is
        Button { id: button; icon.color: root.tint }
        Rectangle { id: box; color: root.tint; border.color: root.tint }
        function run() {
          <write>
          is = "" + <reads>
          tint = "#405060"
          is += " " + <reads>
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "is" of "root" is "<is>"

    Examples: The colour is in a value
      | of                                | write                                            | reads             | goes    | is              |
      | in an icon                        | button.icon.color.b = 1                          | button.icon.color | goes on | #1020ff #405060 |
      | in an icon, and then another      | button.icon.color.b = 1; button.icon.color.g = 0 | button.icon.color | goes on | #1000ff #405060 |
      | in an alias of an icon            | root.icon.color.b = 1                            | button.icon.color | goes on | #1020ff #405060 |
      | in a variable that holds the icon | const i = button.icon; i.color.b = 1             | button.icon.color | goes on | #1020ff #405060 |

    Examples: The colour is an object's
      | of                             | write                  | reads             | goes | is              |
      | through an alias of the colour | shade.b = 1            | button.icon.color | ends | #1020ff #1020ff |
      | of a rectangle                 | box.color.b = 1        | box.color         | ends | #1020ff #1020ff |
      | in a rectangle's border        | box.border.color.b = 1 | box.border.color  | ends | #1020ff #1020ff |

  @qt-parity
  Scenario Outline: A second variable given the value writes where the first was read<and>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property point spot: Qt.point(1, 2)
        property string out
        Text { id: label; text: "x" }
        function write() { <write>; out = <reads> }
      }
      """
    When the method "write" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | and                                         | write                                                           | reads                              | out                         |
      |                                             | const p = spot; const q = p; q.x = 5                            | q + "," + spot                     | QPointF(5, 2),QPointF(5, 2) |
      | , and so does a third                       | const f = label.font; const g = f; const h = g; h.italic = true | h.italic + "," + label.font.italic | true,true                   |
      | , starting from what the property holds now | const p = spot; const q = p; spot = Qt.point(8, 9); q.x = 5     | q + "," + spot                     | QPointF(5, 9),QPointF(5, 9) |

  Scenario Outline: Qt.binding binds <member> of <whose>, until a later write of it
    Given the QML:
      """qml
      import QtQuick
      <type> {
        id: root
        objectName: "root"
        property int c: 30
        property bool on: true
        property point spot: Qt.point(1, 2)
        property rect box: Qt.rect(1, 2, 3, 4)
        property string is
        <type> {
          id: other
          property point spot: Qt.point(1, 2)
          property rect box: Qt.rect(1, 2, 3, 4)
        }
        function look() { is = String(<object><member>) }
        function bind() { <object><member> = Qt.binding(() => <gives>); look() }
        function write() { <object><member> = <plain>; look() }
        function move() { c += 1; on = !on; look() }
      }
      """
    When the method "bind" of "root" is called
    Then the property "is" of "root" is "<first>"
    When the method "move" of "root" is called
    Then the property "is" of "root" is "<then>"
    When the method "write" of "root" is called
    And the method "move" of "root" is called
    Then the property "is" of "root" is "<kept>"
    And the log has no warnings

    Examples:
      | whose                | type      | object | member           | gives           | first | then  | plain | kept  |
      | the object           | Text      |        | font.pixelSize   | root.c          | 30    | 31    | 9     | 9     |
      | the object           | Text      |        | font.bold        | root.on         | true  | false | false | false |
      | the object           | Text      |        | font.family      | "f" + root.c    | f30   | f31   | "g"   | g     |
      | the object           | Item      |        | spot.x           | root.c          | 30    | 31    | 9     | 9     |
      | the object           | Item      |        | box.width        | root.c          | 30    | 31    | 9     | 9     |
      | the object           | Image     |        | sourceSize.width | root.c          | 30    | 31    | 9     | 9     |
      | the object           | Rectangle |        | border.color.r   | root.on ? 1 : 0 | 1     | 0     | 1     | 1     |
      | the object by its id | Text      | root.  | font.pixelSize   | root.c          | 30    | 31    | 9     | 9     |
      | the object by its id | Text      | root.  | font.bold        | root.on         | true  | false | false | false |
      | the object by its id | Text      | root.  | font.family      | "f" + root.c    | f30   | f31   | "g"   | g     |
      | the object by its id | Item      | root.  | spot.x           | root.c          | 30    | 31    | 9     | 9     |
      | the object by its id | Item      | root.  | box.width        | root.c          | 30    | 31    | 9     | 9     |
      | the object by its id | Image     | root.  | sourceSize.width | root.c          | 30    | 31    | 9     | 9     |
      | another object       | Text      | other. | font.pixelSize   | root.c          | 30    | 31    | 9     | 9     |
      | another object       | Text      | other. | font.bold        | root.on         | true  | false | false | false |
      | another object       | Text      | other. | font.family      | "f" + root.c    | f30   | f31   | "g"   | g     |
      | another object       | Item      | other. | spot.x           | root.c          | 30    | 31    | 9     | 9     |
      | another object       | Item      | other. | box.width        | root.c          | 30    | 31    | 9     | 9     |
      | another object       | Image     | other. | sourceSize.width | root.c          | 30    | 31    | 9     | 9     |
      | another object       | Rectangle | other. | border.color.r   | root.on ? 1 : 0 | 1     | 0     | 1     | 1     |
