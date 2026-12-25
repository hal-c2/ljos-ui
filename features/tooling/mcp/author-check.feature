# Sources:
#   docs/ARCHITECTURE.md section 19.3
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
# The authoring tools are Ljós's own: Qt has nothing to compare them with.
# A file given here is written without the spaces its doc string is indented by, so the
# first column of a line is 1. A name one of Qt's types lacks is an error where the build
# has Qt's table (`@qt-table`), as Qt fails to load the file and the compiler stops it; a
# build without it reads Qt's types against Ljós's own table (`@no-qt-table`), which may
# lack what Qt has, so there it is a warning, as the compiler's is.

@ljos-only @headless
Feature: Checking QML with the authoring tools
  `qml_check` tells an agent what is wrong with a file before anything
  runs it, each finding with its file, line, column, severity and code.
  A name that is no member of the type it is written on is reported as
  the compiler and `ljos check` report it, as surely as they do. What
  only compiling finds is reported too, and what both find, once.

  Background:
    Given the authoring tools are connected
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
          widht: 100
          onWidhtChanged: console.log("never")
          Rectangle { border.widht: 2 }
      }
      """

  Rule: A name the type does not have is found where it is written

    @qt-table
    Scenario Outline: A name one of Qt's types lacks is an error
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics" has 3 entries
      And the answer's "/diagnostics/<nth>/file" is "Main.qml"
      And the answer's "/diagnostics/<nth>/line" is <line>
      And the answer's "/diagnostics/<nth>/column" is <column>
      And the answer's "/diagnostics/<nth>/severity" is "error"
      And the answer's "/diagnostics/<nth>/code" is "<code>"
      And the answer's "/diagnostics/<nth>/message" matches "<message>"

      Examples:
        | nth | line | column | code             | message                                                  |
        | 0   | 3    | 5      | unknown-property | `widht` is not a property of `Item`; did you mean `width` |
        | 1   | 4    | 5      | unknown-signal   | did you mean `onWidthChanged`                            |
        | 2   | 5    | 17     | unknown-property | `widht` is not a property of `border`                    |

    @no-qt-table
    Scenario Outline: Read against Ljós's own table, a name it does not list is a warning
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics" has 3 entries
      And the answer's "/diagnostics/<nth>/line" is <line>
      And the answer's "/diagnostics/<nth>/column" is <column>
      And the answer's "/diagnostics/<nth>/severity" is "warning"
      And the answer's "/diagnostics/<nth>/code" is "<code>"

      Examples:
        | nth | line | column | code             |
        | 0   | 3    | 5      | unknown-property |
        | 1   | 4    | 5      | unknown-signal   |
        | 2   | 5    | 17     | unknown-property |

    Scenario: A name a module only Ljós describes lacks is a warning
      Given the file "tst_case.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
            name: "Case"
            wen: true
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["tst_case.qml"]}
        """
      Then the answer's "/diagnostics" has 1 entries
      And the answer's "/diagnostics/0/line" is 5
      And the answer's "/diagnostics/0/column" is 5
      And the answer's "/diagnostics/0/severity" is "warning"
      And the answer's "/diagnostics/0/message" matches "did you mean `when`"

    # Qt refuses each of these names too, and names the last one:
    # `Cannot assign to non-existent property "polcy"`. A name is of what the
    # names before it lead to, however many there are.
    @qt-table
    Scenario Outline: A name what a type attaches lacks is found however deep it is
      Given the file "Attached.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Controls as C
        import QtQuick.Layouts
        ScrollView {
            ScrollBar.vertical.polcy: ScrollBar.AlwaysOn
            C.ScrollBar.horizontal.polcy: ScrollBar.AlwaysOn
            ScrollBar.vertical { polcy: ScrollBar.AlwaysOn }
            Layout.filWidth: true
            Keys.onPresed: console.log("never")
            Drag.hotSpot.z: 1
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Attached.qml"]}
        """
      Then the answer's "/diagnostics" has 6 entries
      And the answer's "/diagnostics/<nth>/line" is <line>
      And the answer's "/diagnostics/<nth>/column" is <column>
      And the answer's "/diagnostics/<nth>/severity" is "error"
      And the answer's "/diagnostics/<nth>/code" is "<code>"
      And the answer's "/diagnostics/<nth>/message" matches "<message>"

      Examples:
        | nth | line | column | code             | message                                                                       |
        | 0   | 6    | 5      | unknown-property | `polcy` is not a property of `ScrollBar.vertical`; did you mean `policy`      |
        | 1   | 7    | 5      | unknown-property | `polcy` is not a property of `C.ScrollBar.horizontal`; did you mean `policy`  |
        | 2   | 8    | 26     | unknown-property | `polcy` is not a property of `ScrollBar.vertical`; did you mean `policy`      |
        | 3   | 9    | 5      | unknown-property | `filWidth` is not a member of what `Layout` attaches; did you mean `fillWidth` |
        | 4   | 10   | 5      | unknown-signal   | `presed`, which `Keys` does not have; did you mean `onPressed`                |
        | 5   | 11   | 5      | unknown-property | `z` is not a property of `Drag.hotSpot`                                       |

    # `View` is a type of its own that `Kit.ljos` exports: `Kit.View` is its name where the file is
    # beside the one that writes it, and where the file is imported whole.
    Scenario Outline: What a type another file exports attaches is looked up by its name with that file's, <how>
      Given the file "Kit.ljos":
        """ljos
        import Ljos.Ui
        export component View: ListView {}
        """
      And the file "<file>":
        """
        import <module>
        <import>
        Item {
            Kit.View.delayRemove: true
            Kit.View.nowhere: true
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["<file>"]}
        """
      Then the answer's "/diagnostics" has 1 entries
      And the answer's "/diagnostics/0/file" is "<file>"
      And the answer's "/diagnostics/0/line" is 5
      And the answer's "/diagnostics/0/column" is 5
      And the answer's "/diagnostics/0/code" is "unknown-property"
      And the answer's "/diagnostics/0/message" matches "`nowhere` is not a member of what `Kit.View` attaches"

      Examples:
        | how                 | file      | module  | import                            |
        | beside it           | Main.qml  | QtQuick | // Kit.ljos is beside this file.  |
        | imported as a whole | Main.ljos | Ljos.Ui | import * as Kit from "./Kit.ljos" |

    @no-qt-table
    Scenario Outline: Read against Ljós's own table, a name what a type attaches lacks is a warning
      Given the file "Attached.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Controls as C
        import QtQuick.Layouts
        ScrollView {
            ScrollBar.vertical.polcy: ScrollBar.AlwaysOn
            C.ScrollBar.horizontal.polcy: ScrollBar.AlwaysOn
            ScrollBar.vertical { polcy: ScrollBar.AlwaysOn }
            Layout.filWidth: true
            Keys.onPresed: console.log("never")
            Drag.hotSpot.z: 1
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Attached.qml"]}
        """
      Then the answer's "/diagnostics" has 6 entries
      And the answer's "/diagnostics/<nth>/line" is <line>
      And the answer's "/diagnostics/<nth>/column" is <column>
      And the answer's "/diagnostics/<nth>/severity" is "warning"
      And the answer's "/diagnostics/<nth>/code" is "<code>"

      Examples:
        | nth | line | column | code             |
        | 0   | 6    | 5      | unknown-property |
        | 1   | 7    | 5      | unknown-property |
        | 2   | 8    | 26     | unknown-property |
        | 3   | 9    | 5      | unknown-property |
        | 4   | 10   | 5      | unknown-signal   |
        | 5   | 11   | 5      | unknown-property |

    Scenario: What a type attaches is no finding, whatever its module is imported as
      Given the file "Right.qml":
        """qml
        import QtQuick
        import QtQuick as Q
        import QtQuick.Controls
        import QtQuick.Controls as C
        import QtQuick.Layouts
        ScrollView {
            ScrollBar.vertical.policy: ScrollBar.AlwaysOn
            C.ScrollBar.horizontal.policy: C.ScrollBar.AlwaysOff
            ScrollBar.vertical { size: 0.5; onPositionChanged: console.log("moved") }
            Layout.fillWidth: true
            Layout.onFillWidthChanged: console.log("wide")
            Keys.onPressed: event => console.log(event.key)
            Q.Keys.onReleased: event => console.log(event.key)
            Drag.hotSpot.x: 1
            Q.Drag.hotSpot { y: 1 }
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Right.qml"]}
        """
      Then the answer's "/diagnostics" has 0 entries

    Scenario: What Ljós adds to Qt's types is no finding
      Given the file "Added.qml":
        """qml
        import QtQuick
        Item {
            Text { font.scaleWithSystem: true }
            Component.onReloaded: console.log("again")
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Added.qml"]}
        """
      Then the answer's "/diagnostics" has 0 entries

    Scenario: A property's change handler is a member whatever its signal is called
      Given the file "Hover.qml":
        """qml
        import QtQuick
        MouseArea {
            hoverEnabled: true
            onContainsMouseChanged: console.log(containsMouse)
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Hover.qml"]}
        """
      Then the answer's "/diagnostics" has 0 entries

  Rule: What the compiler finds is reported as `ljos check` reports it

    Scenario: A value a property cannot hold is found by compiling the file
      Given the file "Align.qml":
        """qml
        import QtQuick
        Text {
            horizontalAlignment: "left"
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Align.qml"]}
        """
      Then the answer's "/diagnostics" has 1 entries
      And the answer's "/diagnostics/0/file" is "Align.qml"
      And the answer's "/diagnostics/0/line" is 3
      And the answer's "/diagnostics/0/column" is 26
      And the answer's "/diagnostics/0/severity" is "error"
      And the answer's "/diagnostics/0/code" is "invalid-assignment"
      And the answer's "/diagnostics/0/message" is "Invalid property assignment: unknown enumeration"

    Scenario: A value of the wrong kind has the same code as a key of no enumeration
      Given the file "Tall.qml":
        """qml
        import QtQuick
        Item {
            height: "tall"
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Tall.qml"]}
        """
      Then the answer's "/diagnostics" has 1 entries
      And the answer's "/diagnostics/0/column" is 13
      And the answer's "/diagnostics/0/code" is "invalid-assignment"
      And the answer's "/diagnostics/0/message" is "Invalid property assignment: number expected"

    Scenario: What the compiler and the front end both find is reported once
      Given the file "Twice.qml":
        """qml
        import QtQuick
        Item {
            id: a
            Rectanglez { }
            Item { id: a }
        }
        """
      When the agent calls the tool "qml_check" with:
        """json
        {"paths": ["Twice.qml"]}
        """
      Then the answer's "/diagnostics" has 2 entries
      And the answer's "/diagnostics/0/code" is "unknown-type"
      And the answer's "/diagnostics/1/code" is "duplicate-id"
