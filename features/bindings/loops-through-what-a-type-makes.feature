# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: Binding loops through what a type makes of the value
  A type makes something of a value it is given: a Repeater its items of a
  `model`, a Loader its item once it is `active`. A binding that reads what
  the type made is a binding loop, though no binding leads back to it. It
  is reported for the bound property, which keeps the value it has, and a
  later change is followed again.

  Rule: A model that follows its own rows ends at the second round

    @qt-parity
    Scenario Outline: The model of a <type> asks for one row more than there are
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          <type> { objectName: "v"; model: count + 1; delegate: Item {} }
        }
        """
      Then the property "count" of "v" is 2
      And the log has a warning matching "Binding loop detected for property .model."

      Examples:
        | type |
        | Repeater |
        | Instantiator |
        | DelegateModel |

    @qt-parity
    Scenario: The model of a PathView asks for one row more than there are
      Given the QML:
        """qml
        import QtQuick
        PathView {
          objectName: "v"
          width: 100
          height: 100
          path: Path { PathLine { x: 100; y: 0 } }
          model: count + 1
          delegate: Item { width: 10; height: 10 }
        }
        """
      Then the property "count" of "v" is 2
      And the log has a warning matching "Binding loop detected for property .model."

    @qt-parity
    Scenario Outline: The model of a <type> that asks for one row more is a loop
      Given the QML:
        """qml
        import QtQuick
        <type> {
          objectName: "v"
          width: 100
          height: 100
          model: count + 1
          delegate: Item { width: 10; height: 10 }
        }
        """
      Then the log has a warning matching "Binding loop detected for property .model."

      Examples:
        | type |
        | ListView |
        | GridView |

    # Qt's ListView and GridView go one round further before the loop is
    # found, and have three rows. Here every type ends at the same round.
    @qt-diverges
    Scenario Outline: A <type> ends the loop at the round a Repeater ends it
      Given the QML:
        """qml
        import QtQuick
        <type> {
          objectName: "v"
          width: 100
          height: 100
          model: count + 1
          delegate: Item { width: 10; height: 10 }
        }
        """
      Then the property "count" of "v" is 2

      Examples:
        | type |
        | ListView |
        | GridView |

    # Qt asks a TableView's layout to run again without end ("possible
    # QQuickItem::polish() loop"), and names no binding.
    @qt-diverges
    Scenario: The model of a TableView asks for one row more than there are
      Given the QML:
        """qml
        import QtQuick
        TableView {
          objectName: "v"
          width: 100
          height: 100
          model: rows + 1
          delegate: Item { implicitWidth: 10; implicitHeight: 10 }
        }
        """
      Then the log has a warning matching "Binding loop detected for property .model."
      And the log has no warning matching "re-ran"

    # Qt reports the loop, and then the program crashes.
    @qt-diverges
    Scenario: The model of a ComboBox asks for one row more than there are
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          ComboBox { objectName: "v"; model: count + 1 }
        }
        """
      Then the property "count" of "v" is 2
      And the log has a warning matching "Binding loop detected for property .model."

    @qt-parity
    Scenario: The model of a Tumbler asks for one row more than there are
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          Tumbler { objectName: "v"; width: 60; height: 100; model: count + 1 }
        }
        """
      Then the property "count" of "v" is 2
      And the log has 1 warnings matching "QML Tumbler: Binding loop detected for property .model."

    # Qt reports the loop, and then the program crashes.
    @qt-diverges
    Scenario: The suggestions of a SearchField ask for one more than there are
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          SearchField { objectName: "v"; suggestionModel: suggestionCount + 1 }
        }
        """
      Then the property "suggestionCount" of "v" is 2
      And the log has 2 warnings matching "QML SearchField: Binding loop detected for property .suggestionModel."

    @qt-parity
    Scenario: The model of a Repeater counts its parent's children
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: box
          objectName: "box"
          property int made: children.length
          Repeater { model: box.children.length; delegate: Item {} }
        }
        """
      Then the property "made" of "box" is 3
      And the log has a warning matching "Binding loop detected for property .model."

    @qt-parity
    Scenario: The model of a Repeater measures its parent's children
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: box
          Repeater {
            objectName: "v"
            model: Math.min(4, box.childrenRect.height / 10 + 1)
            delegate: Item { width: 10; height: 10; y: index * 10 }
          }
        }
        """
      Then the property "count" of "v" is 2
      And the log has a warning matching "Binding loop detected for property .model."

    @qt-parity
    Scenario: A later change of what the model reads is followed
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int extra: 1
          Repeater {
            objectName: "v"
            model: Math.min(4, count + root.extra)
            delegate: Item {}
          }
        }
        """
      Then the property "count" of "v" is 2
      When the property "extra" of "root" is set to 2
      Then the property "count" of "v" is 4

  Rule: A model that reads its own count is a loop though it settles

    @qt-parity
    Scenario Outline: The <model> of a <type> is <value>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          <type> {
            objectName: "v"
            width: 100
            height: 100
            <model>: <value>
            delegate: ItemDelegate { text: index }
          }
        }
        """
      Then the property "<count>" of "v" is <rows>
      And the log has 1 warnings matching "QML <type>: Binding loop detected for property .<model>."

      Examples:
        | type | model | count | value | rows |
        | Repeater | model | count | count | 0 |
        | Repeater | model | count | Math.max(count, 2) | 2 |
        | ListView | model | count | count | 0 |
        | ListView | model | count | Math.max(count, 2) | 2 |
        | GridView | model | count | count | 0 |
        | GridView | model | count | Math.max(count, 2) | 2 |
        | ComboBox | model | count | count | 0 |
        | ComboBox | model | count | Math.max(count, 2) | 2 |
        | SearchField | suggestionModel | suggestionCount | suggestionCount | 0 |
        | SearchField | suggestionModel | suggestionCount | Math.max(suggestionCount, 2) | 2 |

    @qt-parity
    Scenario Outline: The model of a <type> reads the count and is <value>
      Given the QML:
        """qml
        import QtQuick
        Item {
          <type> {
            id: v
            width: 100
            height: 100
            model: { const rows = v.count; return rows > 5 ? 1 : <value> }
            delegate: Item { width: 10; height: 10 }
          }
        }
        """
      Then the log has <n> warnings matching "Binding loop detected for property .model."

      Examples: No model is none to make rows of
        | type | value | n |
        | Repeater | undefined | 0 |
        | ListView | undefined | 0 |

      Examples: An empty one is
        | type | value | n |
        | Repeater | null | 1 |
        | Repeater | [] | 1 |
        | ListView | null | 1 |
        | ListView | [] | 1 |

    @qt-parity
    Scenario Outline: The model of a <type> reads a property that follows the count
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          property int rows: v.count
          <type> {
            id: v
            objectName: "v"
            width: 100
            height: 100
            model: Math.max(root.rows, 2)
            delegate: Item { width: 10; height: 10 }
          }
        }
        """
      Then the property "count" of "v" is 2
      And the log has no warnings

      Examples:
        | type |
        | Repeater |
        | ListView |
        | GridView |

    @qt-parity
    Scenario Outline: The model of a <type> follows its own count unreported
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        import QtQuick.Controls.Basic
        Item {
          <type> { objectName: "v"; model: Math.max(count, 2)<delegate> }
        }
        """
      Then the property "count" of "v" is 2
      And the log has no warnings

      Examples:
        | type | delegate |
        | Instantiator | ; delegate: Item {} |
        | DelegateModel | ; delegate: Item {} |
        | Tumbler | ; width: 60; height: 100 |

  Rule: What a handler changes while the rows are made is part of the change

    @qt-parity
    Scenario Outline: A <type> whose count handler asks for another row
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root
          objectName: "root"
          property int rows: 1
          <type> {
            objectName: "v"
            model: root.rows
            delegate: Item { width: 10; height: 10 }
            onCountChanged: if (count < 4) root.rows = count + 1
          }
        }
        """
      Then the property "count" of "v" is 2
      And the property "rows" of "root" is 3
      And the log has a warning matching "Binding loop detected for property .model."
      When the property "rows" of "root" is set to 2
      Then the property "count" of "v" is 2
      And the property "rows" of "root" is 2

      Examples:
        | type |
        | Repeater |
        | Instantiator |
        | ListView |
        | PathView |

    @qt-parity
    Scenario: A Repeater's delegate asks for another row when it is made
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int rows: 1
          Repeater {
            objectName: "v"
            model: root.rows
            delegate: Item { Component.onCompleted: if (root.rows < 4) root.rows++ }
          }
        }
        """
      Then the property "count" of "v" is 2
      And the property "rows" of "root" is 4
      And the log has a warning matching "Binding loop detected for property .model."

    @qt-parity
    Scenario: A Repeater's itemAdded handler asks for another row
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int rows: 1
          Repeater {
            objectName: "v"
            model: root.rows
            delegate: Item {}
            onItemAdded: if (root.rows < 4) root.rows++
          }
        }
        """
      Then the property "count" of "v" is 2
      And the property "rows" of "root" is 4
      And the log has a warning matching "Binding loop detected for property .model."

  Rule: A Loader that is active for as long as it has no item

    @qt-parity
    Scenario: The item a Loader makes turns it off
      Given the QML:
        """qml
        import QtQuick
        Loader {
          objectName: "v"
          property bool empty: item === null
          active: item === null
          sourceComponent: Item {}
        }
        """
      Then the property "active" of "v" is false
      And the property "empty" of "v" is true
      And the log has 1 warnings matching "Binding loop detected for property .active."

  Rule: A loop a later layout carries is ended and named

    @qt-parity
    Scenario: The current index of a view follows the place of the current item
      Given the QML:
        """qml
        import QtQuick
        ListView {
          objectName: "v"
          width: 50
          height: 50
          model: 5
          currentIndex: currentItem ? currentItem.y / 10 + 1 : 0
          delegate: Item { width: 10; height: 10 }
        }
        """
      Then the log has a warning matching "Binding loop detected for property .currentIndex."

    @qt-parity
    Scenario: The size of a font follows the height it gives the text
      Given the QML:
        """qml
        import QtQuick
        Text {
          text: "word"
          font.pixelSize: implicitHeight > 40 ? 10 : implicitHeight + 1
        }
        """
      Then the log has a warning matching "Binding loop detected for property .font"

    # Qt asks the view's layout to run again without end ("possible
    # QQuickItem::polish() loop"), and names no binding.
    @qt-diverges
    Scenario: The spacing of a view follows the height of its contents
      Given the QML:
        """qml
        import QtQuick
        ListView {
          objectName: "v"
          width: 50
          height: 50
          spacing: contentHeight > 200 ? 0 : contentHeight
          model: 3
          delegate: Item { width: 10; height: 10 }
        }
        """
      Then the log has a warning matching "Binding loop detected for property .spacing."
      And the log has no warning matching "re-ran"

  Rule: A loop through a size keeps what the binding the change came to first gave

    # "wwwwwwwwwwww" is wide, for which the text is "w", which is narrow, for
    # which it is wide again: no round of it is the last.

    @qt-parity
    Scenario Outline: The text of a <type> swings with the width it takes
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          <type> {
            objectName: "v"
            property bool on: false
            text: on ? (<width> > 60 ? "w" : "wwwwwwwwwwww") : "no"
          }
        }
        """
      When the property "on" of "v" is set to true
      Then the property "text" of "v" is "wwwwwwwwwwww"
      And the log has a warning matching "QML (QQuick)?<type>.?: Binding loop detected for property .text."
      When the property "on" of "v" is set to false
      Then the property "text" of "v" is "no"

      Examples:
        | type       | width                |
        | Text       | implicitWidth        |
        | Label      | implicitWidth        |
        | CheckBox   | implicitWidth        |
        | Button     | implicitContentWidth |
        | ToolButton | implicitContentWidth |

    @qt-parity
    Scenario: The text of a Button swings through a property of its parent
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property bool on: false
          property string said: on ? (b.implicitContentWidth > 60 ? "w" : "wwwwwwwwwwww") : "no"
          Button { id: b; objectName: "b"; text: parent.said }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "said" of "root" is "wwwwwwwwwwww"
      And the property "text" of "b" is "wwwwwwwwwwww"
      And the log has a warning matching "Binding loop detected for property .said."

    @qt-parity
    Scenario: A swing through two properties that starts with the first
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool on: false
          property string a: on ? (t.implicitWidth > 60 ? "w" : "wwwwwwwwwwww") : "w"
          property string b: a
          Text { id: t; objectName: "t"; text: parent.b }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "a" of "root" is "wwwwwwwwwwww"
      And the property "b" of "root" is "wwwwwwwwwwww"
      And the property "text" of "t" is "wwwwwwwwwwww"
      And the log has a warning matching "Binding loop detected for property .a."

    @qt-parity
    Scenario: A swing through two properties that starts with the second
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool on: false
          property string a: t.implicitWidth > 60 ? "w" : "wwwwwwwwwwww"
          property string b: on ? a : "no"
          Text { id: t; objectName: "t"; text: parent.b }
        }
        """
      Then the property "a" of "root" is "wwwwwwwwwwww"
      And the log has no warnings
      When the property "on" of "root" is set to true
      Then the property "b" of "root" is "wwwwwwwwwwww"
      And the property "a" of "root" is "w"
      And the property "text" of "t" is "wwwwwwwwwwww"
      And the log has a warning matching "Binding loop detected for property .b."

    @qt-parity
    Scenario Outline: A swing starts when "<name>" is given its binding
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real wide: t.implicitWidth
          property string a: <a>
          property string b: <b>
          Text { id: t; objectName: "t"; text: parent.b }
        }
        """
      When the property "<name>" of "root" is bound to "<expr>"
      Then the property "a" of "root" is "<a then>"
      And the property "b" of "root" is "<b then>"
      And the property "text" of "t" is "<b then>"
      And the log has a warning matching "Binding loop detected for property .<name>."

      Examples:
        | name | a                                | b    | expr                             | a then       | b then       |
        | a    | "no"                             | a    | wide > 60 ? 'w' : 'wwwwwwwwwwww' | wwwwwwwwwwww | wwwwwwwwwwww |
        | b    | wide > 60 ? "w" : "wwwwwwwwwwww" | "no" | a                                | w            | wwwwwwwwwwww |

    @qt-parity
    Scenario Outline: A swing two properties are made with, "<first>" declared first
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string <first>: <first is>
          property string <second>: <second is>
          Text { id: t; objectName: "t"; text: parent.b }
        }
        """
      Then the property "a" of "root" is "w"
      And the property "b" of "root" is "w"
      And the property "text" of "t" is "w"
      And the log has a warning matching "Binding loop detected for property .a."
      # The text is on screen by then, which starts nothing again.
      When 50 milliseconds pass
      Then the property "a" of "root" is "w"
      And the property "text" of "t" is "w"

      Examples:
        | first | first is                                    | second | second is                                   |
        | a     | t.implicitWidth > 60 ? "w" : "wwwwwwwwwwww" | b      | a                                           |
        | b     | a                                           | a      | t.implicitWidth > 60 ? "w" : "wwwwwwwwwwww" |

    @qt-parity
    Scenario: What hears a value of a loop hears the one it ends at
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool on: false
          property string a: on ? (t.implicitWidth > 60 ? "w" : "wwwwwwwwwwww") : "w"
          property string heard: ""
          onAChanged: heard = a
          Text { id: t; objectName: "t"; property string said; text: parent.a; onTextChanged: said = t.text }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "heard" of "root" is "wwwwwwwwwwww"
      And the property "said" of "t" is "wwwwwwwwwwww"
      And the log has 1 warnings matching "."

  Rule: What settles by itself is no loop

    @qt-parity
    Scenario: The model of a Repeater in a Row follows the width of the Row
      Given the QML:
        """qml
        import QtQuick
        Item {
          Row {
            id: row
            Repeater {
              objectName: "v"
              model: Math.min(4, row.width / 10 + 1)
              delegate: Item { width: 10; height: 10 }
            }
          }
        }
        """
      When 200 milliseconds pass
      Then the property "count" of "v" is 4
      And the log has no warnings

    # Qt reports a loop, and has the same rows in the end.
    @qt-diverges
    Scenario: The model of a ListView follows the height its rows take
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListView {
            objectName: "v"
            width: 50
            height: contentHeight
            model: Math.min(4, contentHeight / 10 + 1)
            delegate: Item { width: 10; height: 10 }
          }
        }
        """
      Then the property "count" of "v" is 4
      And the property "height" of "v" is 40
      And the log has no warnings

    @qt-parity
    Scenario: Another model is no loop, whatever reads the count
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int rows: 1
          property int shown: v.count
          Repeater { id: v; model: root.rows; delegate: Item {} }
        }
        """
      When the property "rows" of "root" is set to 3
      Then the property "shown" of "root" is 3
      And the log has no warnings

    # Qt stops at the second round, warns, and leaves "ww".
    @qt-diverges
    Scenario Outline: The text of a <type> comes to rest after some rounds
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          <type> { objectName: "v"; text: "w".repeat(Math.min(5, Math.floor(<width> / 8) + 1)) }
        }
        """
      Then the property "text" of "v" is "wwwww"
      And the log has no warnings

      Examples:
        | type   | width                |
        | Text   | implicitWidth        |
        | Button | implicitContentWidth |

    @qt-parity
    Scenario: A text whose width gives it the text it has
      Given the QML:
        """qml
        import QtQuick
        Text { objectName: "v"; text: implicitWidth > 1000 ? "long" : "short" }
        """
      Then the property "text" of "v" is "short"
      And the log has no warnings
