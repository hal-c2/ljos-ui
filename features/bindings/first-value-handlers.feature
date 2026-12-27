# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-signals.html#property-change-signal-handlers
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Every file's change handler is told of a property's first value
  An object can be made by several files: `Panel.qml` declares a property, `Used.qml` is a
  `Panel` with more, and a third file uses that. Each can write `onValueChanged`. The first value
  of a binding is a change, wherever the binding is written, and the handlers of all the files
  are told of it: the component's own first, then outwards. None is told of a number or a
  string that is only written there.

  Background:
    Given the file "Logs.qml":
      """qml
      import QtQuick
      Item {
        property string log: ""
        property real five: 5
      }
      """

  Rule: The component gives the value

    Scenario Outline: It is <what>, and all are told
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs {
          <property>: <value>
          on<Name>Changed: log += "Panel " + JSON.stringify(<shown>) + ";"
        }
        """
      And the file "Used.qml":
        """qml
        import QtQuick
        Panel { on<Name>Changed: log += "Used " + JSON.stringify(<shown>) + ";" }
        """
      And the QML:
        """qml
        import QtQuick
        Used {
          objectName: "root"
          on<Name>Changed: log += "outside " + JSON.stringify(<shown>) + ";"
        }
        """
      Then the property "log" of "root" is "Panel <told>;Used <told>;outside <told>;"

      Examples:
        | what                              | property                | value            | Name  | shown    | told  |
        | a binding on another property     | property real value     | five             | Value | value    | 5     |
        | a binding on nothing that changes | property real value     | Math.max(3, 4)   | Value | value    | 4     |
        | a block                           | property real value     | { return 2 + 1 } | Value | value    | 3     |
        | a binding of a built-in property  | width                   | five * 2         | Width | width    | 10    |
        | an array                          | property var value      | [1, 2]           | Value | value    | [1,2] |
        | an object                         | property var value      | ({ a: five })    | Value | value.a  | 5     |
        | a list of numbers                 | property list<int> value | [1, 2]          | Value | value[1] | 2     |

    Scenario Outline: It is <what>, and nobody is told
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs { property real value: <value>; onValueChanged: log += "Panel;" }
        """
      And the file "Used.qml":
        """qml
        import QtQuick
        Panel { onValueChanged: log += "Used;" }
        """
      And the QML:
        """qml
        import QtQuick
        Used { objectName: "root"; onValueChanged: log += "outside " + value + ";" }
        """
      Then the property "log" of "root" is ""
      When the property "value" of "root" is set to 8
      Then the property "log" of "root" is "Panel;Used;outside 8;"

      Examples:
        | what                                    | value    |
        | a number                                | 3        |
        | a binding with the value it had without | five - 5 |

    # As a font and a colour are (features/bindings/equal-value-at-creation.feature).
    @backlog
    Scenario: An object bound to null, a list bound to an empty one and a border's width bound to 1 are told
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          property string log: ""
          property Item one: Math.max(0, 1) ? null : this
          onOneChanged: log += "object;"
          border.width: Math.max(0, 1)
          border.onWidthChanged: log += "border;"
          property list<int> many: { return [] }
          onManyChanged: log += "list;"
        }
        """
      Then the property "log" of "root" is "border;object;list;"

    Scenario: What the binding reads changes later, and all are told again
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs { property real value: five; onValueChanged: log += "Panel " + value + ";" }
        """
      And the QML:
        """qml
        import QtQuick
        Panel {
          objectName: "root"
          onValueChanged: log += "outside " + value + ";"
          Component.onCompleted: { log += "made;"; five = 6 }
        }
        """
      Then the property "log" of "root" is "Panel 5;outside 5;made;Panel 6;outside 6;"

  Rule: A file that uses the component gives the value

    Background:
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs {
          property real value: five
          property var many: [1, 2]
          property string manyLog: ""
          onValueChanged: log += "Panel " + value + ";"
          onManyChanged: manyLog += "Panel " + JSON.stringify(many) + ";"
        }
        """

    Scenario Outline: It gives <what>
      Given the file "Used.qml":
        """qml
        import QtQuick
        Panel {
          <given>
          onValueChanged: log += "Used " + value + ";"
          onManyChanged: manyLog += "Used " + JSON.stringify(many) + ";"
        }
        """
      And the QML:
        """qml
        import QtQuick
        Used {
          objectName: "root"
          onValueChanged: log += "outside " + value + ";"
          onManyChanged: manyLog += "outside " + JSON.stringify(many) + ";"
        }
        """
      Then the property "log" of "root" is "<value told>"
      And the property "manyLog" of "root" is "<many told>"

      Examples:
        | what                              | given                    | value told                | many told                               |
        | a binding in place of the binding | value: five + 2; many: 0 | Panel 7;Used 7;outside 7; | Panel 0;                                |
        | an array in place of the array    | value: 3; many: [3]      | Panel 3;                  | Panel [3];Used [3];outside [3];         |

  Rule: The handlers run once the object is whole

    Scenario: They run before anything is complete
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs {
          property real value: five
          onValueChanged: log += "Panel;"
          Component.onCompleted: log += "Panel made;"
        }
        """
      And the file "Used.qml":
        """qml
        import QtQuick
        Panel { onValueChanged: log += "Used;"; Component.onCompleted: log += "Used made;" }
        """
      And the QML:
        """qml
        import QtQuick
        Used {
          objectName: "root"
          onValueChanged: log += "outside;"
          Component.onCompleted: log += "outside made;"
        }
        """
      Then the property "log" of "root" is "Panel;Used;outside;Panel made;Used made;outside made;"

    Scenario: A Connections to the object is told of later changes only
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs {
          id: own
          property real value: five
          Connections { target: own; function onValueChanged() { own.log += "inside " + own.value + ";" } }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Panel {
          id: panel
          objectName: "root"
          Connections { target: panel; function onValueChanged() { panel.log += "outside " + panel.value + ";" } }
        }
        """
      Then the property "log" of "root" is ""
      When the property "five" of "root" is set to 6
      Then the property "log" of "root" is "outside 6;inside 6;"

    Scenario: A handler outside does not make the component's binding run sooner, or twice
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs {
          property int runs: 0
          property string room: "its own"
          property string value: [++runs, room, five, parent ? "parent" : "alone"].join(" ")
          onValueChanged: log += "Panel " + value + ";"
        }
        """
      And the file "Used.qml":
        """qml
        import QtQuick
        Panel { onValueChanged: log += "Used " + value + ";" }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property alias log: used.log
          Used { id: used; five: 8; room: "given"; onValueChanged: log += "outside " + value + ";" }
        }
        """
      Then the property "log" of "root" is "Panel 1 given 8 parent;Used 1 given 8 parent;outside 1 given 8 parent;"

    Scenario: The component's binding reads its parent and what it is given
      Given the file "Half.qml":
        """qml
        import QtQuick
        Item {
          property real half: parent.width / 2
          property var list: []
          property int first: list[0].size
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 300
          property string log: ""
          Half {
            list: [{ size: 3 }]
            onHalfChanged: root.log += "half " + half + ";"
            onFirstChanged: root.log += "first " + first + ";"
          }
        }
        """
      Then the property "log" of "root" is "half 150;first 3;"
      And the log has no warnings

  Rule: It does not matter how the object is made

    Background:
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Logs {
          property real value: five
          width: five + 1
          onValueChanged: log += "Panel " + value + ";"
          onWidthChanged: log += "Panel wide;"
          Component.onCompleted: log += "made;"
        }
        """
      And the file "Used.qml":
        """qml
        import QtQuick
        Panel { value: five + 1; onValueChanged: log += "Used " + value + ";" }
        """
      And the file "Outside.qml":
        """qml
        import QtQuick
        Used {
          onValueChanged: log += "outside " + value + ";"
          onWidthChanged: log += "outside wide;"
          Repeater { model: 20; Item { property real at: index } }
        }
        """

    Scenario Outline: By <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property Item made
          property string narrow: made ? made.log.split(";").filter(told => !told.endsWith("wide")).join(";") : ""
          property string wide: made ? made.log.split(";").filter(told => told.endsWith("wide")).join(";") : ""
          Component { id: outside; Outside {} }
          <maker>
        }
        """
      Then the property "narrow" of "root" is "Panel 6;Used 6;outside 6;made;"
      And the property "wide" of "root" is "Panel wide;outside wide"

      Examples:
        | what                       | maker                                                                                                                                                        |
        | a Loader                   | Loader { sourceComponent: outside; onLoaded: root.made = item }                                                                                              |
        | an asynchronous Loader     | Loader { asynchronous: true; source: "Outside.qml"; onLoaded: root.made = item }                                                                             |
        | a Repeater                 | Repeater { model: 1; delegate: outside; onItemAdded: (at, item) => root.made = item }                                                                        |
        | createObject               | Component.onCompleted: made = outside.createObject(root)                                                                                                     |
        | incubateObject             | Component.onCompleted: { const i = outside.incubateObject(root); if (i.status === Component.Ready) made = i.object; else i.onStatusChanged = () => made = i.object } |
