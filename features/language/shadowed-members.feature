# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
#   https://doc.qt.io/qt-6/qtqml-documents-scope.html
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1653

@qt-parity
Feature: A declared member hides the base type's member of its name
  A type may declare a property, a signal or a function under a name its
  base already has for something else. Whoever reads the name, inside the
  object or through its id, finds what the most derived type declares.

  Rule: A property hides a method of the base

    Scenario Outline: A property named after <type>'s <name> reads as the property
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          <type> {
            id: base
            objectName: "base"
            property int <name>: 5
            property string inside: typeof <name> + " " + <name>
            function add() { <name> += 1; return <name> }
          }
          property string got: typeof base.<name> + " " + base.<name>
          function write() { base.<name> = 7; return base.add() + " " + got }
        }
        """
      Then the property "inside" of "base" is "number 5"
      And the property "got" of "root" is "number 5"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "number 8"
      And the property "inside" of "base" is "number 8"

      Examples:
        | type      | name                |
        | Item      | childAt             |
        | Item      | forceActiveFocus    |
        | Item      | mapToItem           |
        | ListView  | positionViewAtIndex |
        | ListView  | itemAtIndex         |
        | ListView  | forceLayout         |
        | GridView  | indexAt             |
        | ListModel | append              |
        | Timer     | restart             |
        | Text      | forceLayout         |
        | TextEdit  | selectAll           |
        | ComboBox  | find                |
        | Button    | toggle              |
        | Canvas    | requestPaint        |

    Scenario Outline: A property hides <what> the component's file declares
      Given the file "Base.qml":
        """qml
        import QtQuick
        QtObject {
          <declares>
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property Base made: Base {
            property int f: 9
            property int twice: f * 2
          }
          property string got: typeof made.f + " " + made.f + " " + made.twice
        }
        """
      Then the property "got" of "root" is "number 9 18"

      Examples:
        | what       | declares                    |
        | a function | function f() { return "f" } |
        | a signal   | signal f(int n)             |

    Scenario: A property an inline component declares over a method
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          component Rows: ListView {
            property string forceLayout: "own"
            function read() { return forceLayout }
          }
          Rows { id: plain }
          Rows { id: given; forceLayout: "given" }
          property string got: [plain.forceLayout, plain.read(), given.forceLayout, given.read()].join(" ")
        }
        """
      Then the property "got" of "root" is "own own given given"

    Scenario: An alias hides a method, and a write goes through it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          ListView {
            id: base
            property alias forceLayout: held.n
            QtObject { id: held; property int n: 1 }
          }
          property int got: base.forceLayout
          Component.onCompleted: base.forceLayout = 8
        }
        """
      Then the property "got" of "root" is 8

    Scenario: What follows a property that hides a method hears it change
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var seen: []
          ListView {
            id: base
            property int forceLayout: 1
            onForceLayoutChanged: root.seen.push("handler " + forceLayout)
          }
          Connections {
            target: base
            function onForceLayoutChanged() { root.seen.push("connection " + base.forceLayout) }
          }
          property int bound: base.forceLayout + 1
          property string got
          Component.onCompleted: { base.forceLayout = 4; got = seen.join(", ") + ", bound " + bound }
        }
        """
      Then the property "got" of "root" is "handler 4, connection 4, bound 5"

    Scenario: A readonly property that hides a method refuses a write
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          ListView { id: base; readonly property int forceLayout: 6 }
          property int got: base.forceLayout
          property string error
          Component.onCompleted: {
            try { base.forceLayout = 1 } catch (e) { error = e.message }
          }
        }
        """
      Then the property "error" of "root" is "Cannot assign to read-only property \"forceLayout\""
      And the property "got" of "root" is 6

    Scenario: A property and a function of one name in one object are the property
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int f: 3
          function f() { return "called" }
          property string got: typeof f + " " + typeof root.f + " " + (f + root.f)
        }
        """
      Then the property "got" of "root" is "number number 6"

  Rule: A signal or a function hides what the base has

    Scenario: A signal hides a function of the base
      Given the file "Base.qml":
        """qml
        import QtQuick
        QtObject {
          function f() { return "base" }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var seen: []
          property Base made: Base {
            id: made
            signal f(int n)
            onF: (n) => seen.push(n)
            function inside() { f(4) }
          }
          property string got
          Component.onCompleted: { made.f(3); made.inside(); got = typeof made.f.connect + " " + seen }
        }
        """
      Then the property "got" of "root" is "function 3,4"

    Scenario Outline: A function hides <what> of the base
      Given the file "Base.qml":
        """qml
        import QtQuick
        QtObject {
          <declares>
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property Base made: Base {
            function f() { return "own" }
            function inside() { return f() }
          }
          property string got: made.f() + " " + made.inside()
        }
        """
      Then the property "got" of "root" is "own own"

      Examples:
        | what       | declares                       |
        | a function | function f() { return "base" } |
        | a property | property int f: 1              |

    Scenario: A new property's change signal hides a function of the base
      Given the file "Base.qml":
        """qml
        import QtQuick
        QtObject {
          function sizeChanged() { return "base" }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int changes: 0
          property Base made: Base {
            property int size: 1
            onSizeChanged: changes += 1
          }
          property string got
          Component.onCompleted: { got = typeof made.sizeChanged() + " " + changes }
        }
        """
      Then the property "got" of "root" is "undefined 1"

  Rule: A delegate finds the members around it by their bare names

    Scenario: A delegate emits a signal and calls a function of the object around it
      Given the QML:
        """qml
        import QtQuick
        ListView {
          id: root
          objectName: "root"
          width: 100; height: 100
          property var seen: []
          signal picked(int row)
          function add(n) { return n + 1 }
          onPicked: (row) => seen.push(row)
          model: ListModel { ListElement { name: "a" } ListElement { name: "b" } }
          delegate: Item {
            height: 10
            property string kinds: typeof picked + " " + typeof add + " " + typeof picked.connect
            property var held: add
            Component.onCompleted: { picked(index); root.seen.push(kinds + " " + held(index)) }
          }
          function got() { return seen.join(", ") }
          property string text
          Timer { running: true; interval: 1; onTriggered: root.text = root.got() }
        }
        """
      When 100 milliseconds pass
      Then the property "text" of "root" is "0, function function function 1, 1, function function function 2"

    Scenario: A delegate reads a property that hides a method of the view
      Given the QML:
        """qml
        import QtQuick
        Column {
          objectName: "root"
          property int forceLayout: 4
          property string got
          Repeater {
            model: ListModel { ListElement { name: "a" } }
            Item { Component.onCompleted: got = name + " " + typeof forceLayout + " " + (forceLayout + 1) }
          }
        }
        """
      Then the property "got" of "root" is "a number 5"
