# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-sortfilterproxymodel.html
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: A model that is given itself
  A model may be given one that has its rows from it: itself, or another
  that was given it. No program ends or hangs over that. A DelegateModel
  takes a DelegateModel as one row, which is that object, and not as its
  rows. A proxy, and a DelegateModel over a proxy, have the rows of what
  they are given, so there the one that would close the ring is not used,
  with a warning, until it has its rows from elsewhere.

  Rule: A DelegateModel is one row to a DelegateModel

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property var view; property var row; property string seen
          Component { id: one; Rectangle { property string of: modelData.objectName ?? modelData; implicitWidth: 10; implicitHeight: 10; width: 10; height: 10 } }
          DelegateModel { id: own; objectName: "own"; model: own; delegate: one }
          DelegateModel { id: a; objectName: "a"; model: 3; delegate: one }
          DelegateModel { id: b; objectName: "b"; model: 3; delegate: one }
          DelegateModel { id: c; objectName: "c"; model: 3; delegate: one }
          property var models: ({ own, a, b, c })
          Component { id: list; ListView { width: 100; height: 100; function first() { return itemAtIndex(0) } } }
          Component { id: grid; GridView { width: 100; height: 100; function first() { return itemAtIndex(0) } } }
          Component { id: path; PathView { width: 100; height: 100; path: Path { PathLine { x: 100 } } function first() { return itemAtIndex(0) } } }
          Component { id: table; TableView { width: 100; height: 100; property int count: rows; function first() { return itemAtCell(Qt.point(0, 0)) } } }
          Component { id: repeater; Repeater { function first() { return itemAt(0) } } }
          Component { id: instantiator; Instantiator { function first() { return objectAt(0) } } }
          property var kinds: ({ list, grid, path, table, repeater, instantiator })
          function show(kind, name) { view = kinds[kind].createObject(root, { model: models[name] }) }
          function give(name, other) { models[name].model = models[other] }
          function number(name) { models[name].model = 2 }
          function look() { seen = view.count + " " + view.first()?.of }
        }
        """

    @qt-parity
    Scenario Outline: A <kind> shows one row of a DelegateModel that is its own model
      When the method "show" of "root" is called with "<kind>", "own"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "1 own"
      And the property "count" of "own" is 1
      And the log has no warnings

      Examples:
        | kind         |
        | list         |
        | grid         |
        | path         |
        | table        |
        | repeater     |
        | instantiator |

    @qt-parity
    Scenario Outline: A shown DelegateModel that is given itself later, <how>
      When the method "show" of "root" is called with "list", "a"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "3 0"
      When the method "give" of "root" is called with <first>
      And the method "give" of "root" is called with <second>
      And the method "give" of "root" is called with <third>
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has no warnings
      When the method "number" of "root" is called with "a"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "2 0"

      Examples:
        | how              | first    | second   | third    | seen |
        | itself           | "a", "a" | "a", "a" | "a", "a" | 1 a  |
        | through another  | "b", "a" | "b", "a" | "a", "b" | 1 b  |
        | through two more | "b", "c" | "c", "a" | "a", "b" | 1 b  |

    @qt-parity
    Scenario: A DelegateModel of three rows is one row to another
      When the method "give" of "root" is called with "a", "b"
      And the method "show" of "root" is called with "list", "a"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "1 b"
      And the property "count" of "b" is 3
      And the log has no warnings

  Rule: A row of a DelegateModel may hold a view of that model

    Background:
      Given the file "Inner.qml":
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property string kind: "list"; property int made; property string outer; property string inner
          property var views: []
          Component { id: list; ListView { width: 40; height: 40; model: dm; function at(i) { return itemAtIndex(i) } } }
          Component { id: grid; GridView { width: 40; height: 40; model: dm; function at(i) { return itemAtIndex(i) } } }
          Component { id: repeater; Repeater { model: dm; function at(i) { return itemAt(i) } } }
          DelegateModel {
            id: dm; model: 2
            delegate: Item {
              id: holder; objectName: "row" + index; width: 40; height: 40
              Component.onCompleted: { root.made++; root.views.push(({ list, grid, repeater })[root.kind].createObject(holder)) }
            }
          }
          ListView { id: view; width: 200; height: 200; model: dm }
          function look() { outer = view.count + " " + [0, 1].map(i => view.itemAtIndex(i)?.parent === view.contentItem).join(" ") }
          function lookInside() { inner = views.map(v => v.count + ":" + [0, 1].map(i => v.at(i)?.objectName ?? "none").join(",")).join(" ") }
        }
        """
      And the file "Declared.qml":
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int made; property string outer
          DelegateModel {
            id: dm; model: 2
            delegate: Item {
              width: 40; height: 40; Component.onCompleted: root.made++
              ListView { width: 40; height: 40; model: dm }
              Repeater { model: dm }
            }
          }
          ListView { id: view; width: 200; height: 200; model: dm }
          function look() { outer = view.count + " " + [0, 1].map(i => view.itemAtIndex(i)?.parent === view.contentItem).join(" ") }
        }
        """

    @qt-parity
    Scenario Outline: Each row is made once and stays in the outer view, around a <kind>
      Given the QML:
        """qml
        import QtQuick
        Inner { kind: "<kind>" }
        """
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "made" of "root" is 2
      And the property "outer" of "root" is "2 true true"

      Examples:
        | kind     |
        | list     |
        | grid     |
        | repeater |

    @qt-parity
    Scenario: Each row is made once around views its delegate declares
      Given the QML:
        """qml
        import QtQuick
        Declared {}
        """
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "made" of "root" is 2
      And the property "outer" of "root" is "2 true true"

    # Qt answers the inner view with the outer one's items, which are not in it, and warns that
    # an item was given a parent it already holds. In Ljós the inner view counts the rows and has
    # no item for one, as none of them can be in it.
    @qt-diverges
    Scenario Outline: A <kind> in a row has none of the items
      Given the QML:
        """qml
        import QtQuick
        Inner { kind: "<kind>" }
        """
      When 100 milliseconds pass
      And the method "lookInside" of "root" is called
      Then the property "inner" of "root" is "2:none,none 2:none,none"
      And the log has no warnings

      Examples:
        | kind     |
        | list     |
        | grid     |
        | repeater |

  # Qt 6.11's SortFilterProxyModel takes no DelegateModel ("supports only QAIM for now") and
  # Qt 6.12.1 ends with a segmentation fault here. Ljós warns, and has no rows.
  @qt-diverges
  Rule: A ring through a proxy is not closed

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property string seen
          ListModel { id: two; ListElement { n: 1 } ListElement { n: 2 } }
          Component { id: one; Rectangle { width: 10; height: 10 } }
          DelegateModel { id: dm; model: 3; delegate: one }
          SortFilterProxyModel { id: proxy; model: dm }
          SortFilterProxyModel { id: over; model: proxy }
          ListView { id: list; width: 100; height: 100; model: dm }
          Repeater { id: repeater; model: over; delegate: one }
          function join() { dm.model = over }
          function apart() { proxy.model = two }
          function number() { dm.model = 4 }
          function look() { seen = [dm.count, proxy.rowCount(), over.rowCount(), list.count, repeater.count].join(" ") }
        }
        """
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "3 3 3 3 3"
      When the method "join" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called

    Scenario: The DelegateModel that would close it has no rows
      Then the property "seen" of "root" is "0 0 0 0 0"
      And the log has 1 warnings matching "QML DelegateModel: its model has its rows from this one, so it is not used"

    Scenario: The refused model is used once it has its rows from elsewhere
      When the method "apart" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "2 2 2 2 2"
      And the log has 1 warnings matching "has its rows from this one"

    Scenario: Another model takes the place of the refused one
      When the method "number" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "4 4 4 4 4"
      When the method "apart" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "4 2 2 4 2"
      And the log has 1 warnings matching "has its rows from this one"
