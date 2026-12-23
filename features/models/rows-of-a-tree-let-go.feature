# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html#active-prop
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#destruction-signal
#   docs/ARCHITECTURE.md §6.1 (Destruction)
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A tree that was let go makes no more rows
  A Loader that is turned off tells its item that it goes, and deletes it a little later. Rows added
  to a model in between are not made: nobody would see them, and an object that never hears
  Component.onDestruction keeps what it took in Component.onCompleted.

  @qt-parity
  Rule: No view makes a row once its Loader was turned off

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 100; height: 100
          property int made: 0; property int told: 0
          component Cell: Item { implicitWidth: 10; implicitHeight: 10; width: 10; height: 10
            Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
          ListModel { id: feed; ListElement { n: 0 } ListElement { n: 1 } }
          Component { id: repeater; Item { Repeater { model: feed; delegate: Cell {} } } }
          Component { id: instantiator; Instantiator { model: feed; delegate: Cell {} } }
          Component { id: listView; ListView { model: feed; delegate: Cell {} } }
          Component { id: gridView; GridView { model: feed; delegate: Cell {} } }
          Component { id: pathView; PathView { model: feed; path: Path { PathLine { x: 90 } } delegate: Cell {} } }
          Component { id: tableView; TableView { model: feed; delegate: Cell {} } }
          Component { id: outerCell; Cell {} }
          Component { id: outer; Item { Repeater { model: feed; delegate: outerCell } } }
          Loader { id: l; anchors.fill: parent }
          function show(name) { l.sourceComponent = { repeater, instantiator, listView, gridView, pathView, tableView, outer }[name] }
          function add() { for (let i = 0; i < 5; i++) feed.append({ n: i }) }
          function letGo() { const v = l.item; l.active = false; add(); v.forceLayout?.() }
        }
        """

    Scenario Outline: The rows added to a <view> in a Loader that was just turned off are not made
      When the method "show" of "root" is called with "<view>"
      And 100 milliseconds pass
      Then the property "made" of "root" is 2
      When the method "letGo" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 2
      And the property "told" of "root" is 2

      Examples:
        | view         |
        | repeater     |
        | instantiator |
        | listView     |
        | gridView     |
        | pathView     |
        | tableView    |

    Scenario: The rows of a delegate written outside the tree are not made either
      When the method "show" of "root" is called with "outer"
      And the method "letGo" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 2
      And the property "told" of "root" is 2

    Scenario: Rows added while the view is shown are made
      When the method "show" of "root" is called with "listView"
      And the method "add" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 7
      And the property "told" of "root" is 0

  @qt-parity
  Rule: However the tree is let go, no row is made that is not told

    Background:
      Given the file "Other.qml":
        """qml
        import QtQuick
        Item {}
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int made: 0; property int told: 0
          component Page: Item { Repeater { model: feed
              Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ } } }
          ListModel { id: feed }
          ListModel { id: places }
          Component { id: page; Page {} }
          Component { id: other; Item {} }
          Loader { id: l }
          Repeater { model: places; Page {} }
          function add() { for (let i = 0; i < 5; i++) feed.append({ n: i }) }
          function off() { l.sourceComponent = page; l.active = false; add() }
          function unset() { l.sourceComponent = page; l.sourceComponent = null; add() }
          function swapped() { l.sourceComponent = page; l.sourceComponent = other; add() }
          function sourced() { l.sourceComponent = page; l.source = "Other.qml"; add() }
          function removed() { places.append({ n: 0 }); places.remove(0); add() }
          function byHand() { const p = page.createObject(root); p.destroy(); add() }
        }
        """

    Scenario Outline: Rows added right after a tree is let go by <way>
      When the method "<way>" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is <made>
      And the property "told" of "root" is <made>

      Examples:
        | way     | made |
        | off     | 0    |
        | unset   | 0    |
        | swapped | 0    |
        | sourced | 0    |
        | removed | 0    |

      Examples: An object destroyed by hand is told only as it is deleted, so it goes on until then
        | way    | made |
        | byHand | 5    |

  Rule: A Loader in a delegate that was removed is let go with it

    # Qt tells the delegate and not what the Loader in it holds, which goes on making rows until the
    # delegate is deleted, and then tells them. Ljós tells the whole tree at once.
    @qt-diverges
    Scenario: Rows added to a view in a Loader of a removed delegate are not made
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int made: 0; property int told: 0
          ListModel { id: feed; ListElement { n: 0 } }
          ListModel { id: places; ListElement { n: 0 } }
          Repeater {
            model: places
            Loader {
              sourceComponent: Item { Repeater { model: feed
                Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ } } }
            }
          }
          function remove() { places.remove(0); for (let i = 0; i < 5; i++) feed.append({ n: i }) }
        }
        """
      When the method "remove" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 1
      And the property "told" of "root" is 1
