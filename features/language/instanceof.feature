# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-objecttypes.html
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html#inline-components
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A QML type on the right of instanceof
  A type's name is a value in a script. `object instanceof Type` says whether the object is of
  that type or of one derived from it, for the types of a module, a file and an inline component.

  Background:
    Given the file "Swatch.qml":
      """qml
      import QtQuick
      Rectangle { }
      """
    And the file "Plain.qml":
      """qml
      import QtQuick
      Item { }
      """

  Scenario Outline: <object> instanceof <type> is <is>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root
        objectName: "root"
        component Tile: Rectangle { }
        Rectangle { id: rect }
        Swatch { id: swatch }
        Tile { id: tile }
        Button { id: button }
        Timer { id: timer }
        Menu { id: menu; MenuItem { text: "a" } MenuSeparator { } }
        AbstractButton { id: bare }
        TabBar { id: bar }
        property bool is
        Component.onCompleted: is = <object> instanceof <type>
      }
      """
    Then the property "is" of "root" is <is>

    Examples: a type of a module, and its bases
      | object         | type          | is    |
      | rect           | Rectangle     | true  |
      | rect           | Item          | true  |
      | rect           | QtObject      | true  |
      | rect           | Text          | false |
      | timer          | Timer         | true  |
      | timer          | QtObject      | true  |
      | timer          | Item          | false |
      | root           | Item          | true  |

    Examples: a type of Qt Quick Controls
      | object         | type          | is    |
      | button         | Button        | true  |
      | button         | Item          | true  |
      | button         | Rectangle     | false |
      | menu.itemAt(0) | MenuItem      | true  |
      | menu.itemAt(1) | MenuSeparator | true  |
      | menu.itemAt(0) | MenuSeparator | false |

    # A style's file is a type of its own: a Button is built on the template it is styled from,
    # not on the style's AbstractButton.
    Examples: a type of the style that others only share a template with
      | object         | type           | is    |
      | bare           | AbstractButton | true  |
      | button         | AbstractButton | false |
      | button         | Control        | false |
      | bar            | Container      | false |

    Examples: a type a file is, and an inline component
      | object         | type          | is    |
      | swatch         | Swatch        | true  |
      | swatch         | Rectangle     | true  |
      | swatch         | Plain         | false |
      | swatch         | Tile          | false |
      | tile           | Tile          | true  |
      | tile           | Rectangle     | true  |
      | tile           | Swatch        | false |

  # A type with an attached type is that attached object as a value (`"" + ToolTip`
  # names the attached object of the scope), and still the type to instanceof.
  Scenario Outline: <object> instanceof <type>, a type with an attached type, is <is>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      import QtQuick.Layouts
      Item {
        id: root
        objectName: "root"
        ToolTip { id: tip }
        ListView { id: list }
        Rectangle { id: rect }
        property bool is: !<is>
        Component.onCompleted: is = <object> instanceof <type>
      }
      """
    Then the property "is" of "root" is <is>
    And the log has no warnings

    Examples:
      | object | type     | is    |
      | tip    | ToolTip  | true  |
      | rect   | ToolTip  | false |
      | list   | ListView | true  |
      | rect   | ListView | false |
      | rect   | Keys     | false |
      | rect   | Layout   | false |

  # The same type reached through a module imported under a name.
  Scenario Outline: <object> instanceof <type>, a type with an attached type through a namespace, is <is>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick as Q
      import QtQuick.Controls as C
      import QtQuick.Layouts as L
      Item {
        id: root
        objectName: "root"
        C.ToolTip { id: tip }
        ListView { id: list }
        Rectangle { id: rect }
        property bool is: !<is>
        Component.onCompleted: is = <object> instanceof <type>
      }
      """
    Then the property "is" of "root" is <is>
    And the log has no warnings

    Examples:
      | object | type       | is    |
      | tip    | C.ToolTip  | true  |
      | rect   | C.ToolTip  | false |
      | list   | Q.ListView | true  |
      | rect   | (Q.Keys)   | false |
      | rect   | L.Layout   | false |

  Scenario Outline: <value> is no instance of a QML type
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property bool is: true
        Component.onCompleted: is = <value> instanceof Item
      }
      """
    Then the property "is" of "root" is false

    Examples:
      | value      |
      | 5          |
      | null       |
      | "text"     |
      | ({})       |
      | Item       |
      | new Date() |

  Scenario: A type a script imports from a module is a type to instanceof
    Given the file "kinds.js":
      """
      .import QtQuick as Q
      function isItem(o) { return o instanceof Q.Item }
      """
    And the QML:
      """qml
      import QtQuick
      import "kinds.js" as Kinds
      Item {
        objectName: "root"
        Rectangle { id: rect }
        Timer { id: timer }
        property bool rectIsItem: Kinds.isItem(rect)
        property bool timerIsItem: Kinds.isItem(timer)
      }
      """
    Then the property "rectIsItem" of "root" is true
    And the property "timerIsItem" of "root" is false

  Scenario: What throws when it is looked into is no object
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string is
        Component.onCompleted: {
          const gone = Proxy.revocable({}, {}); gone.revoke()
          const no = () => { throw new Error("no") }
          const shut = new Proxy({}, { get: no, has: no, getOwnPropertyDescriptor: no, getPrototypeOf: no })
          is = [gone.proxy, shut].map(it =>
            [it instanceof QtObject, it instanceof Item, it as QtObject, it as Item].join()).join(" ")
        }
      }
      """
    Then the property "is" of "root" is "false,false,, false,false,,"

  @qt-parity
  Scenario: An array is no object of a type, however much it holds
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        component Tag: Item {}
        property string is
        Component.onCompleted: {
          let deep = [], twice = []
          for (let i = 0; i < 40; i++) { deep = [deep]; twice = [twice, twice] }
          const loop = []; loop.push(loop)
          is = [deep, twice, loop].map(it =>
            [it instanceof Tag, it instanceof Item, it as Tag, it as Item].join()).join(" ")
        }
      }
      """
    Then the property "is" of "root" is "false,false,, false,false,, false,false,,"
