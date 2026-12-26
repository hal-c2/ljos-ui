# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-horizontalheaderview.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-verticalheaderview.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: A control whose model has its rows from the control
  A ComboBox and a SearchField give their rows away as delegateModel, a
  header view its sections as model. What is made of those may come back to
  the control as its own model, or as the model of the view it heads. No
  program ends or hangs over that: the model that would close the ring is
  not used, with a warning, until it has its rows from elsewhere.

  Rule: A header of a view that shows the header's own model

    Background:
      Given the file "Headed.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property alias table: table; property alias rows: rows; property alias across: across; property alias down: down
          DelegateModel { id: rows; objectName: "rows"; model: 3; delegate: Rectangle { implicitWidth: 10; implicitHeight: 10 } }
          TableView { id: table; objectName: "table"; width: 100; height: 100; model: 3; delegate: Rectangle { implicitWidth: 10; implicitHeight: 10 } }
          HorizontalHeaderView { id: across; objectName: "across"; syncView: table; width: 100; height: 20 }
          VerticalHeaderView { id: down; objectName: "down"; syncView: table; width: 20; height: 100 }
          function give(header) { table.model = root[header].model }
          function giveRows(header) { rows.model = root[header].model; table.model = rows }
          function number() { table.model = 2 }
          function numberRows() { rows.model = 2 }
        }
        """

    @qt-parity
    Scenario Outline: The view has no rows until it is given another model, <header>
      Given the QML:
        """qml
        import QtQuick
        Headed {}
        """
      When 50 milliseconds pass
      Then the property "rows" of "table" is 3
      When the method "give" of "root" is called with "<header>"
      And 100 milliseconds pass
      Then the property "rows" of "table" is 0
      When the method "number" of "root" is called
      And 100 milliseconds pass
      Then the property "rows" of "table" is 2

      Examples:
        | header |
        | across |
        | down   |

    @qt-parity
    Scenario Outline: Through a DelegateModel the view has no rows either, <header>
      Given the QML:
        """qml
        import QtQuick
        Headed {}
        """
      When 50 milliseconds pass
      And the method "giveRows" of "root" is called with "<header>"
      And 100 milliseconds pass
      Then the property "rows" of "table" is 0
      And the property "count" of "rows" is 0
      When the method "numberRows" of "root" is called
      And 100 milliseconds pass
      Then the property "rows" of "table" is 2
      And the property "count" of "rows" is 2

      Examples:
        | header |
        | across |
        | down   |

    # Qt says nothing: the view is empty and the program does not tell why.
    @qt-diverges
    Scenario Outline: The header says that it does not use the model, <header>
      Given the QML:
        """qml
        import QtQuick
        Headed {}
        """
      When 50 milliseconds pass
      And the method "give" of "root" is called with "<header>"
      And 100 milliseconds pass
      Then the log has 1 warnings matching "QML <type>: the model of its syncView has its rows from this one, so it is not used"
      And the log has 1 warnings matching "."

      Examples:
        | header | type                 |
        | across | HorizontalHeaderView |
        | down   | VerticalHeaderView   |

    # Qt warns of a "recursive syncView connection" here, and has a section all the same.
    @qt-diverges
    Scenario Outline: Headers that head each other are told of once, <how>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          width: 200; height: 200
          HorizontalHeaderView { id: across; syncView: <first>; width: 100; height: 20 }
          VerticalHeaderView { id: down; syncView: <second>; width: 20; height: 100 }
        }
        """
      When 100 milliseconds pass
      Then the log has <warnings> warnings matching "the model of its syncView has its rows from this one, so it is not used"
      And the log has <warnings> warnings matching "recursive syncView connection detected!"
      And the log has <all> warnings matching "."

      Examples:
        | how          | first  | second | warnings | all |
        | itself       | across | null   | 1        | 2   |
        | both itself  | across | down   | 2        | 4   |
        | each other   | down   | across | 1        | 2   |

    # Qt 6.11.2 ends with a segmentation fault when the view is shown.
    @qt-diverges
    Scenario: Through a proxy the view has no rows
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Headed {
          id: headed
          SortFilterProxyModel { id: proxy; model: headed.down.model }
          ListModel { id: two; ListElement { n: 1 } ListElement { n: 2 } }
          function giveProxy() { table.model = proxy }
          function giveList() { table.model = two }
        }
        """
      When 50 milliseconds pass
      And the method "giveProxy" of "root" is called
      And 100 milliseconds pass
      Then the property "rows" of "table" is 0
      And the log has 1 warnings matching "QML VerticalHeaderView: the model of its syncView has its rows from this one, so it is not used"
      When the method "giveList" of "root" is called
      And 100 milliseconds pass
      Then the property "rows" of "table" is 2
      And the property "rows" of "down" is 2

  Rule: A control that is given its own delegateModel

    Background:
      Given the file "Boxes.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 200; height: 400
          property string kind: "combo"; property string seen
          property var box: kind === "combo" ? combo : search
          property var other: kind === "combo" ? second : more
          ListModel { id: two; ListElement { n: 1 } ListElement { n: 2 } }
          ComboBox { id: combo; model: 3 } ComboBox { id: second; model: 3 }
          SearchField { id: search; suggestionModel: 3 }
          SearchField { id: more; suggestionModel: 3 }
          DelegateModel { id: rows; model: root.box.delegateModel; delegate: ItemDelegate { text: index } }
          TableView { id: table; width: 100; height: 80; delegate: Rectangle { implicitWidth: 10; implicitHeight: 10 } }
          VerticalHeaderView { id: header; syncView: table; width: 20; height: 80 }
          function give(b, m) { if (kind === "combo") b.model = m; else b.suggestionModel = m }
          function giveOwn() { give(box, box.delegateModel) }
          function giveEachOther() { give(box, other.delegateModel); give(other, box.delegateModel) }
          function giveRows() { give(box, rows) }
          function giveHeader() { table.model = box.delegateModel; give(box, header.model) }
          function number() { give(box, 2) }
          function giveTableList() { table.model = two }
          function open() { box.popup.open() }
          function look() { seen = String(box.delegateModel?.count ?? 0) }
        }
        """

    @qt-parity
    Scenario: A ComboBox shows one row of a DelegateModel over its own rows
      Given the QML:
        """qml
        import QtQuick
        Boxes {}
        """
      When 50 milliseconds pass
      And the method "giveRows" of "root" is called
      And the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "1"
      And the log has no warnings

    # Qt 6.11.2 ends with a segmentation fault at all of these but the DelegateModel over the
    # rows of the ComboBox, which is above.
    @qt-diverges
    Scenario Outline: A <kind> <what> opens, and shows the rows of the next model
      Given the QML:
        """qml
        import QtQuick
        Boxes { kind: "<kind>" }
        """
      When 50 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "3"
      When the method "<method>" of "root" is called
      And the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "<rows>"
      When the method "number" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "2"

      Examples:
        | kind   | what                              | method        | rows |
        | combo  | given its own rows                | giveOwn       | 0    |
        | combo  | given another's that has its rows | giveEachOther | 0    |
        | combo  | given a DelegateModel over them   | giveRows      | 1    |
        | combo  | given a header of its rows        | giveHeader    | 0    |
        | search | given its own rows                | giveOwn       | 0    |
        | search | given another's that has its rows | giveEachOther | 0    |
        | search | given a DelegateModel over them   | giveRows      | 1    |
        | search | given a header of its rows        | giveHeader    | 0    |

    # Qt 6.11.2 ends with a segmentation fault here.
    @qt-diverges
    Scenario Outline: A <type> takes a refused model once that has its rows from elsewhere
      Given the QML:
        """qml
        import QtQuick
        Boxes { kind: "<kind>" }
        """
      When 50 milliseconds pass
      And the method "giveHeader" of "root" is called
      And 100 milliseconds pass
      Then the log has 1 warnings matching "QML <type>: its model has its rows from this one, so it is not used"
      When the method "giveTableList" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "2"

      Examples:
        | kind   | type        |
        | combo  | ComboBox    |
        | search | SearchField |
