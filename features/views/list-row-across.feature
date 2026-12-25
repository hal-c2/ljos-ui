# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html
#   https://doc.qt.io/qt-6/qml-qtquick-viewtransition.html#destination-prop
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1877

@qt-parity @api-QtQuick.ListView @api-QtQuick.GridView @api-QtQuick.PathView
Feature: Where a view puts its rows across itself
  A list puts every row it makes at 0 across itself, whatever place the
  delegate gives it. A binding for that place stays, and takes the row there
  the next time it runs. A grid does the same for both axes of its cells, and
  a path takes the place over for good.

  Rule: A list puts its rows at 0 across

    Scenario Outline: <what> in a list that is <list>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int away: 30
          property string got
          ListView {
            id: view
            width: 200; height: 100; model: 3
            <settings>
            delegate: Rectangle { width: 50; height: 20; <place> }
          }
          function at(v) { return Array.from({ length: v.count }, (_, i) => v.itemAtIndex(i)).map(o => `${o.x},${o.y}`).join(" ") }
          Component.onCompleted: { view.forceLayout(); got = at(view) }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what              | list          | settings                                                             | place                                                 | rows                    |
        | an x              | vertical      |                                                                      | x: 30; y: 5                                           | 0,0 0,20 0,40           |
        | a bound x         | vertical      |                                                                      | x: root.away                                          | 0,0 0,20 0,40           |
        | an x set later    | vertical      |                                                                      | Component.onCompleted: x = 30                         | 0,0 0,20 0,40           |
        | an x              | right to left | layoutDirection: Qt.RightToLeft                                      | x: 30                                                 | 0,0 0,20 0,40           |
        | an x              | bottom to top | verticalLayoutDirection: ListView.BottomToTop                        | x: 30                                                 | 0,-20 0,-40 0,-60       |
        | a y               | horizontal    | orientation: ListView.Horizontal                                     | x: 5; y: 30                                           | 0,0 50,0 100,0          |
        | a bound y         | horizontal    | orientation: ListView.Horizontal                                     | y: root.away                                          | 0,0 50,0 100,0          |
        | a y               | from the far end | orientation: ListView.Horizontal; layoutDirection: Qt.RightToLeft | y: 30                                                 | -50,0 -100,0 -150,0     |
        | a centre anchor   | vertical      |                                                                      | anchors.horizontalCenter: parent?.horizontalCenter    | 75,0 75,20 75,40        |
        | a right anchor    | vertical      |                                                                      | anchors.right: parent?.right; anchors.rightMargin: 4  | 146,0 146,20 146,40     |
        | an anchor offset  | vertical      |                                                                      | x: 9; anchors.horizontalCenterOffset: 4               | 0,0 0,20 0,40           |

    Scenario: A binding takes the row away the next time it runs, until the list lays its rows out
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int away: 30
          property string bound
          property string wider
          property string more
          ListView {
            id: view
            width: 200; height: 100; model: 3
            delegate: Rectangle { x: root.away; width: 50; height: 20 }
          }
          function at(v) { return Array.from({ length: v.count }, (_, i) => v.itemAtIndex(i)).map(o => `${o.x},${o.y}`).join(" ") }
          Component.onCompleted: {
            view.forceLayout()
            away = 40
            bound = at(view)
            view.width = 150
            view.forceLayout()
            wider = at(view)
            away = 50
            more = at(view)
          }
        }
        """
      Then the property "bound" of "root" is "40,0 40,20 40,40"
      And the property "wider" of "root" is "40,0 0,20 0,40"
      And the property "more" of "root" is "50,0 50,20 50,40"

    Scenario: The highlight starts at 0 across, the header, the footer and the headings where they say
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          ListView {
            id: view
            width: 200; height: 100; model: 3
            header: Item { x: 31; width: 50; height: 20 }
            footer: Item { x: 32; width: 50; height: 20 }
            section.property: "modelData"
            section.delegate: Item { objectName: "heading"; x: 33; width: 50; height: 5 }
            highlight: Item { x: 34; width: 50; height: 20 }
            delegate: Item { anchors.right: parent?.right; width: 50; height: 20 }
          }
          Component.onCompleted: {
            view.forceLayout()
            const heading = Array.from(view.contentItem.children).find(o => o.objectName === "heading")
            got = [view.headerItem.x, view.footerItem.x, heading.x, view.highlightItem.x].join(" ")
          }
        }
        """
      Then the property "got" of "root" is "31 32 33 0"

    Scenario: A transition is told the row goes to 0 across
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var added: []
          property string got: added.join(" ")
          ListView {
            id: view
            width: 200; height: 100
            model: ListModel { id: rows; ListElement { n: 1 } }
            delegate: Item { x: 30; width: 20; height: 10 }
            add: Transition {
              id: add
              ScriptAction { script: added = [...added, add.ViewTransition.destination.x, add.ViewTransition.destination.y] }
            }
          }
          Component.onCompleted: { view.forceLayout(); rows.append({ n: 2 }) }
        }
        """
      When 200 milliseconds pass
      Then the property "got" of "root" is "0 10"

  Rule: A grid puts its cells on both axes, and its header and footer where its lines start

    Scenario Outline: The header and the footer of a grid that is <grid>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          GridView {
            id: view
            width: 200; height: 100; cellWidth: 60; cellHeight: 30; model: 5
            <settings>
            header: Item { x: 30; y: 30; width: 50; height: 20 }
            footer: Item { x: 30; y: 30; width: 50; height: 20 }
            delegate: Item { x: 7; y: 9; width: 50; height: 20 }
          }
          Component.onCompleted: {
            view.forceLayout()
            const { headerItem: head, footerItem: foot } = view
            got = `${head.x},${head.y} ${foot.x},${foot.y}`
          }
        }
        """
      Then the property "got" of "root" is "<places>"

      Examples:
        | grid                       | settings                                                           | places       |
        | filled left to right       |                                                                    | 0,-20 0,60   |
        | filled right to left       | layoutDirection: Qt.RightToLeft                                    | 130,-20 130,60 |
        | filled from the bottom up  | verticalLayoutDirection: GridView.BottomToTop                      | 0,0 0,-80    |
        | filled down its columns    | flow: GridView.FlowTopToBottom                                     | -50,0 120,0  |

  Rule: A path takes the place of its rows over

    Scenario: A binding for the place of a row in a PathView is gone once the path put the row
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int away: 9
          property string bound
          PathView {
            id: view
            width: 200; height: 100; model: 3
            delegate: Item { x: root.away; y: root.away; width: 50; height: 20 }
            path: Path { startX: 25; startY: 50; PathLine { x: 325; y: 50 } }
          }
          function at() { return [30, 130, 230].map(x => view.itemAt(x, 50)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
          Timer {
            interval: 50; running: true
            onTriggered: {
              root.away = 40
              bound = at()
            }
          }
        }
        """
      When 200 milliseconds pass
      Then the property "bound" of "root" is "0,40 100,40 200,40"
