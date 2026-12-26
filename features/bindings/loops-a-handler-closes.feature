# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   https://doc.qt.io/qt-6/qtqml-syntax-signals.html#property-change-signal-handlers
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: A loop that a handler closes over several bindings
  A change goes from binding to binding, and the handler of the last one, or
  what a type makes of its value, changes something one of them reads. Each of
  them is still giving its value then. The loop is reported for the one that is
  asked for another: it keeps what it gave, and the others agree with it.

  Rule: The binding that reads what the handler wrote keeps its value

    @qt-parity
    Scenario Outline: The handler of the third writes what "<name>" reads
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int from: 0
          property int more: 0
          property int a: r.from <a>
          property int b: r.a <b>
          property int c: r.b <c>
          onCChanged: if (r.more < 5) r.more = r.more + 1
        }
        """
      When the property "from" of "r" is set to 10
      Then the property "a" of "r" is 10
      And the property "b" of "r" is 10
      And the property "c" of "r" is 10
      And the property "more" of "r" is 1
      And the log has 1 warnings matching "Binding loop detected"
      And the log has a warning matching "Binding loop detected for property .<name>."

      Examples:
        | name | a | b | c |
        | a | + r.more | | |
        | b | | + r.more | |
        | c | | | + r.more |

    @qt-parity
    Scenario: A handler connected from outside closes the loop the same way
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int from: 0
          property int more: 0
          property int a: r.from + r.more
          property int b: r.a
          Connections {
            target: r
            function onBChanged() { if (r.more < 5) r.more = r.more + 1 }
          }
        }
        """
      When the property "from" of "r" is set to 10
      Then the property "a" of "r" is 10
      And the property "b" of "r" is 10
      And the property "more" of "r" is 1
      And the log has 1 warnings matching "Binding loop detected"
      And the log has a warning matching "Binding loop detected for property .a."

    @qt-parity
    Scenario: Two handlers on the way write what the first binding reads
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int from: 0
          property int more: 0
          property int a: r.from + r.more
          property alias b: i.b
          property alias c: j.c
          Item { id: i; property int b: r.a; onBChanged: r.more = Math.min(5, r.more + 1) }
          Item { id: j; property int c: i.b; onCChanged: r.more = Math.min(5, r.more + 1) }
        }
        """
      When the property "from" of "r" is set to 10
      Then the property "a" of "r" is 10
      And the property "b" of "r" is 10
      And the property "c" of "r" is 10
      And the property "more" of "r" is 2
      And the log has 2 warnings matching "Binding loop detected for property .a."

    @qt-parity
    Scenario: The next change is followed, and is a loop again
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int from: 0
          property int more: 0
          property int a: Math.min(r.from + r.more, 10)
          property int b: r.a
          onBChanged: if (r.more < 5) r.more = r.more + 1
        }
        """
      When the property "from" of "r" is set to 10
      And the property "from" of "r" is set to 3
      Then the property "a" of "r" is 4
      And the property "b" of "r" is 4
      And the property "more" of "r" is 2
      And the log has 2 warnings matching "Binding loop detected for property .a."

    @qt-parity
    Scenario: A binding given at run time is one the change came through
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int from: 10
          property int more: 0
          property int a: 0
          property int b: r.a
          onBChanged: if (r.more < 5) r.more = r.more + 1
          function start() { r.a = Qt.binding(() => r.from + r.more) }
        }
        """
      When the method "start" of "r" is called
      Then the property "a" of "r" is 10
      And the property "b" of "r" is 10
      And the property "more" of "r" is 1
      And the log has 1 warnings matching "Binding loop detected"
      And the log has a warning matching "Binding loop detected for property .a."

  Rule: A binding that is not giving its value is asked again

    @qt-parity
    Scenario: The change came to the last binding by another way
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int from: 1
          property int step: 0
          property int a: r.from
          property int b: r.a + r.step
          onBChanged: if (r.step > 0 && r.from < 5) r.from = r.from + 1
        }
        """
      When the property "step" of "r" is set to 1
      Then the property "a" of "r" is 2
      And the property "b" of "r" is 2
      And the log has 1 warnings matching "Binding loop detected"
      And the log has a warning matching "Binding loop detected for property .b."

    @qt-parity
    Scenario: While an object is made its first binding is done before the next
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property int more: 0
          property int a: 10 + r.more
          property int b: r.a
          onBChanged: if (r.more < 1) r.more = 1
        }
        """
      Then the property "a" of "r" is 11
      And the property "b" of "r" is 10
      And the log has 1 warnings matching "Binding loop detected"
      And the log has a warning matching "Binding loop detected for property .b."

  Rule: What a type makes of a value is part of the change that gave it

    @qt-parity
    Scenario Outline: The model of a <type> comes through a property
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: r
          objectName: "r"
          property int n: v.count + 1
          <type> { id: v; objectName: "v"; model: r.n; delegate: Item {} }
        }
        """
      Then the property "count" of "v" is 2
      And the property "n" of "r" is 2
      And the log has a warning matching "Binding loop detected for property .n."
      And the log has no warning matching "Binding loop detected for property .model."

      Examples:
        | type |
        | Repeater |
        | Instantiator |

    @qt-parity
    Scenario: Whether a Loader is active comes through a property
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "r"
          property bool want: false
          property bool on: r.want && !l.item
          Loader { id: l; objectName: "l"; active: r.on; sourceComponent: Item {} }
        }
        """
      When the property "want" of "r" is set to true
      Then the property "on" of "r" is true
      And the property "active" of "l" is true
      And the log has 1 warnings matching "Binding loop detected"
      And the log has a warning matching "Binding loop detected for property .on."
