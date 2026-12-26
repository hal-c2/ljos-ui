# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-objecttypes.html
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html#inline-components
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
# Verified on Qt 6.12.1 (qml6, offscreen), except where a scenario is @ljos-only.

Feature: A value cast to a QML type with as
  `object as Type` is the object where it is of that type or of one derived from it, and null
  where it is not, so a script can ask for a member of the type and get nothing from another.

  Background:
    Given the file "Swatch.qml":
      """qml
      import QtQuick
      Rectangle { }
      """

  @qt-parity
  Scenario Outline: <value> as <type> is the object: <is>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      import QtQuick.Controls
      import QtQuick.Layouts
      Item {
        id: root
        objectName: "root"
        component Tile: Rectangle { }
        Rectangle { id: rect }
        Swatch { id: swatch }
        Tile { id: tile }
        ToolTip { id: tip }
        ListView { id: list }
        Timer { id: timer }
        readonly property bool bound: (<value> as <type>) === <value>
        readonly property bool boundNull: (<value> as <type>) === null
        property bool same
        property bool none
        Component.onCompleted: { same = (<value> as <type>) === <value>; none = (<value> as <type>) === null }
      }
      """
    Then the property "bound" of "root" is <is>
    And the property "boundNull" of "root" is <null>
    And the property "same" of "root" is <is>
    And the property "none" of "root" is <null>
    And the log has no warnings

    Examples: a type of a module, and its bases
      | value | type      | is    | null  |
      | rect  | Rectangle | true  | false |
      | rect  | Item      | true  | false |
      | rect  | QtObject  | true  | false |
      | rect  | Text      | false | true  |
      | timer | Timer     | true  | false |
      | timer | Item      | false | true  |

    Examples: a type reached through a module's name
      | value | type        | is    | null  |
      | rect  | Q.Rectangle | true  | false |
      | rect  | Q.Text      | false | true  |

    Examples: a type a file is, and an inline component
      | value  | type      | is    | null  |
      | swatch | Swatch    | true  | false |
      | swatch | Rectangle | true  | false |
      | rect   | Swatch    | false | true  |
      | tile   | Tile      | true  | false |
      | rect   | Tile      | false | true  |

    Examples: a type with an attached type
      | value | type     | is    | null  |
      | tip   | ToolTip  | true  | false |
      | rect  | ToolTip  | false | true  |
      | list  | ListView | true  | false |
      | rect  | Layout   | false | true  |
      | rect  | Keys     | false | true  |

  @qt-parity
  Scenario Outline: <value> as Item is null
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property point spot: Qt.point(1, 2)
        property bool none: false
        Component.onCompleted: none = (<value> as Item) === null
      }
      """
    Then the property "none" of "root" is true
    And the log has no warnings

    Examples:
      | value          |
      | null           |
      | undefined      |
      | 5              |
      | "text"         |
      | true           |
      | ({})           |
      | []             |
      | (() => 1)      |
      | Item           |
      | spot           |

  @qt-parity
  Scenario Outline: <value>, an object of another's, is a QtObject and no other type
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root
        objectName: "root"
        property bool object
        property bool instance
        property bool item
        Rectangle { id: rect }
        Component.onCompleted: {
          object = (<value> as QtObject) !== null
          instance = <value> instanceof QtObject
          item = (<value> as Item) !== null || <value> instanceof Item
        }
      }
      """
    Then the property "object" of "root" is true
    And the property "instance" of "root" is true
    And the property "item" of "root" is false
    And the log has no warnings

    Examples: a group
      | value        |
      | rect.border  |
      | rect.anchors |
      | rect.layer   |
      | rect.palette |
      | Qt           |

    Examples: what a type attaches
      | value       |
      | rect.Layout |
      | rect.Keys   |

  # What has members of its own is not always an object: a button's icon is a value, as a font is.
  @qt-parity
  Scenario Outline: <value>, a value that has members, is no QtObject
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root
        objectName: "root"
        property string is
        Button { id: button }
        Action { id: action }
        NumberAnimation { id: move }
        Behavior on opacity { id: fade; NumberAnimation { } }
        TapHandler { id: tap }
        DragHandler { id: drag }
        PinchHandler { id: pinch }
        Component.onCompleted: is = [<value> instanceof QtObject, (<value> as QtObject) === null,
          typeof <value>.destroy].join()
      }
      """
    Then the property "is" of "root" is "false,true,undefined"
    And the log has no warnings

    Examples:
      | value                           |
      | button.icon                     |
      | action.icon                     |
      | button.font                     |
      | move.easing                     |
      | fade.targetProperty             |
      | tap.point                       |
      | drag.centroid                   |
      | pinch.centroid                  |
      | root.SafeArea.margins           |
      | root.SafeArea.additionalMargins |

  @qt-parity
  Scenario Outline: What a cast that fails gives is read as null: <expression>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Rectangle { id: rect; width: 7 }
        property string is
        Component.onCompleted: is = String(<expression>)
      }
      """
    Then the property "is" of "root" is "<is>"

    Examples:
      | expression                             | is        |
      | (rect as Text)?.text                   | undefined |
      | (rect as Text) ?? "none"               | none      |
      | (rect as Rectangle)?.width             | 7         |
      | (rect as Rectangle).width              | 7         |
      | (rect as Item as Rectangle).width      | 7         |
      | rect as Text as Item                   | null      |
      | rect as Item === rect                  | true      |
      | 1 + 2 as Item                          | null      |
      | [rect].map(o => o as Rectangle).length | 1         |
      | [rect].map(o => o as Text)[0]          | null      |

  @qt-parity
  Scenario: Reading a member of a cast that fails is an error
    Given the QML:
      """qml
      import QtQuick
      Item {
        Rectangle { id: rect }
        Component.onCompleted: console.log((rect as Text).text)
      }
      """
    Then the log has a warning matching "TypeError: Cannot read property 'text' of null"

  @qt-parity
  Scenario: The object a cast gives is written and called through
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Rectangle { id: rect; function grow() { width = 9 } }
        property var held: rect
        property string color: rect.color
        property int border: rect.border.width
        property int size: rect.width
        Component.onCompleted: {
          (held as Rectangle).color = "blue";
          (held as Rectangle).border.width = 3;
          (held as Rectangle).grow()
        }
      }
      """
    Then the property "color" of "root" is "#0000ff"
    And the property "border" of "root" is 3
    And the property "size" of "root" is 9

  @qt-parity
  Scenario: The value cast is evaluated once
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int asked: 0
        property string is
        function next() { asked++; return root }
        Component.onCompleted: { const it = next() as Text; is = String(it) }
      }
      """
    Then the property "asked" of "root" is 1
    And the property "is" of "root" is "null"

  @qt-parity
  Scenario: A binding that casts follows what it reads
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool texts: true
        Text { id: label; text: "x" }
        Rectangle { id: rect }
        property Item shown: texts ? label : rect
        property string is: (shown as Text)?.text ?? "none"
      }
      """
    Then the property "is" of "root" is "x"
    When the property "texts" of "root" is set to false
    Then the property "is" of "root" is "none"

  @qt-parity
  Scenario: A cast to a type a local holds
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Rectangle { id: rect }
        Text { id: label }
        property bool is: false
        property bool none: false
        Component.onCompleted: {
          const T = Rectangle
          is = (rect as T) === rect
          none = (label as T) === null
        }
      }
      """
    Then the property "is" of "root" is true
    And the property "none" of "root" is true

  @qt-parity
  Scenario: A cast in a script file, to a type it imports
    Given the file "kinds.js":
      """
      .import QtQuick as Q
      function item(o) { return o as Q.Item }
      """
    And the QML:
      """qml
      import QtQuick
      import "kinds.js" as Kinds
      Item {
        objectName: "root"
        Rectangle { id: rect }
        Timer { id: timer }
        property bool rectIsItem: Kinds.item(rect) === rect
        property bool timerIsNone: Kinds.item(timer) === null
      }
      """
    Then the property "rectIsItem" of "root" is true
    And the property "timerIsNone" of "root" is true

  # A script with no import of its own names the types its importer imports.
  @qt-parity
  Scenario Outline: A cast in a script file that imports nothing, to <what>
    Given the file "kit/Dial.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "kinds.js":
      """
      function is(o) {
        try { return String(<cast>) } catch (e) { return e.name + ": " + e.message }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      import "kit" as K
      import "kinds.js" as Kinds
      Item {
        objectName: "root"
        Rectangle { id: rect; radius: 3 }
        K.Dial { id: dial }
        property string is: Kinds.is({ rect, dial })
      }
      """
    Then the property "is" of "root" is "<is>"

    Examples:
      | what                                | cast                           | is                                  |
      | its importer's type                 | (o.rect as Rectangle).radius   | 3                                   |
      | a type the object is not of         | o.rect as Text                 | null                                |
      | a type through a qualifier          | (o.rect as Q.Rectangle).radius | 3                                   |
      | another type through a qualifier    | o.rect as Q.Text               | null                                |
      | a file's type through a qualifier   | (o.dial as K.Dial) === o.dial  | true                                |
      | a file's type the object is not of  | o.rect as K.Dial               | null                                |
      | a type the qualifier does not have  | o.rect as Q.Nope               | null                                |
      | a type its importer does not import | o.rect as Nope                 | ReferenceError: Nope is not defined |

  @qt-parity
  Scenario Outline: A cast in a script file with "<head>" sees none of its importer's types
    Given the file "kinds.js":
      """
      <head>
      function is(o) {
        try { return String(o as <type>) } catch (e) { return e.name + ": " + e.message }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      import "kinds.js" as Kinds
      Item {
        objectName: "root"
        property string is: Kinds.is(this)
      }
      """
    Then the property "is" of "root" is "ReferenceError: <name> is not defined"

    Examples:
      | head                 | type   | name |
      | .import QtQuick as M | Item   | Item |
      | .import QtQuick as M | Q.Item | Q    |
      | .pragma library      | Item   | Item |
      | .pragma library      | Q.Item | Q    |

  @qt-parity
  Scenario: A cast to a name that is no type
    Given the QML:
      """qml
      import QtQuick
      Item {
        Rectangle { id: rect }
        Component.onCompleted: console.log(rect as Nope)
      }
      """
    Then the log has a warning matching "ReferenceError: Nope is not defined"

  @qt-parity
  Scenario Outline: A cast to <name>, which the module does not have, is null
    Given the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      Item {
        objectName: "root"
        property string is
        Rectangle { id: rect }
        Component.onCompleted: is = [(rect as <name>) === null, (null as <name>) === null].join()
      }
      """
    Then the property "is" of "root" is "true,true"
    And the log has no warnings

    Examples:
      | name   |
      | Q.Nope |
      | Q.nope |

  @qt-parity
  Scenario: A type's name may be written with escapes
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string is
        Rectangle { id: rect }
        Component.onCompleted: {
          const T = Text, R = Rectangle
          is = [(rect as \u0054) === null, (rect as \u0052) === rect,
            (rect as \u0054ext) === null, (rect as \u0052ectangle) === rect].join()
        }
      }
      """
    Then the property "is" of "root" is "true,true,true,true"

  @qt-parity
  Scenario: An object of a script's that looks like a group of properties is no QtObject
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string is
        Rectangle { id: rect }
        Component.onCompleted: {
          const like = { __ljosGroupOf: rect, __ljosGroupPrefix: "border.", width: 1 }
          is = [like instanceof QtObject, (like as QtObject) === null, rect.border instanceof QtObject].join()
        }
      }
      """
    Then the property "is" of "root" is "false,true,true"

  # In a TypeScript module `as` speaks of types alone and changes no value. `as const` is the one
  # the dialect takes (docs/DIALECT.md, ts-no-cast).
  @ljos-only
  Scenario: as const in a TypeScript module changes nothing
    Given the file "kinds.ts":
      """
      const kind = { name: "a" } as const
      export function first(): string { return kind.name }
      """
    And the QML:
      """qml
      import QtQuick
      import "kinds.ts" as Kinds
      Item {
        objectName: "root"
        property string is: Kinds.first()
      }
      """
    Then the property "is" of "root" is "a"

  @qt-parity
  Scenario Outline: A value type is no name to cast to <where>
    Given the QML:
      """qml
      <pragma>
      import QtQuick
      Item {
        objectName: "root"
        property string is
        property string text
        function tried(f) { try { return String(f()) } catch (e) { return String(e) } }
        Component.onCompleted: { is = tried(() => 5 as int); text = tried(() => "x" as string) }
      }
      """
    Then the property "is" of "root" is "ReferenceError: int is not defined"
    And the property "text" of "root" is "ReferenceError: string is not defined"

    Examples:
      | where                                | pragma                                                           |
      | in a file with no pragma             |                                                                  |
      | in a file whose values are asserted  | pragma ValueTypeBehavior: Assertable                             |
      | in a file that says so in a string   | pragma ValueTypeBehavior: "Assertable"                           |
      | where the pragma takes it back       | pragma ValueTypeBehavior: Addressable, Inaddressable             |
      | where the pragma takes only one back | pragma ValueTypeBehavior: Addressable, Assertable, Inaddressable |

  @qt-parity
  Scenario Outline: Under ValueTypeBehavior <behavior> a value is cast to its type
    Given the QML:
      """qml
      pragma ValueTypeBehavior: <behavior>
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string is
        Component.onCompleted: is = [5 as int, 1.5 as real, "x" as string, true as bool,
          root as Text, (root as Item) === root].join()
      }
      """
    Then the property "is" of "root" is "5,1.5,x,true,,true"

    Examples:
      | behavior                    |
      | Addressable                 |
      | Addressable, Assertable     |
      | "Addressable"               |
      | 'Addressable'               |
      | "Addressable", "Assertable" |
      | Assertable, "Addressable"   |
      | Inaddressable, Addressable  |
      | Reference, Addressable      |
