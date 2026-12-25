# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html
#   https://doc.qt.io/qt-6/qml-qtquick-itemview.html
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1878

@qt-parity @api-QtQuick.ListView @api-QtQuick.GridView
Feature: Rows that something else than their view moved
  A view puts a row when it makes it, and all of them again when what they
  are laid out by changes. In between a row stays where a script, a drag or
  a binding of its own took it, and the view goes by where it is: the rows
  it makes next follow the last one, and it scrolls to a row where that is.

  Rule: A row that was moved stays until the view lays its rows out

    Scenario Outline: <what> leaves the rows of a view where they are
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got
          ListModel { id: rows }
          <view> {
            id: view
            width: 100; height: 110; model: rows
            <settings>
            delegate: Item { width: 100; height: 20 }
          }
          function at() { return Array.from({ length: 6 }, (_, i) => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
          Component.onCompleted: {
            for (let n = 0; n < 20; n++) rows.append({ n })
            view.forceLayout()
            for (const i of <pushed>) { view.itemAtIndex(i).x = 7; view.itemAtIndex(i).y = 9 }
            <act>
            view.forceLayout()
            got = at()
          }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what               | view     | settings                       | pushed             | act                                             | rows                    |
        | nothing            | ListView |                                | [0, 1, 2, 3, 4, 5] |                                                 | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | nothing            | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] |                                                 | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | scrolling a little | ListView |                                | [0, 1, 2, 3, 4, 5] | view.contentY = 3                               | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | scrolling a little | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.contentY = 3                               | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | scrolling and back | ListView |                                | [0, 1, 2, 3, 4, 5] | view.contentY = 30; view.contentY = 0           | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | scrolling and back | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.contentY = 30; view.contentY = 0           | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | a method           | ListView |                                | [0, 1, 2, 3, 4, 5] | view.positionViewAtIndex(2, ListView.Beginning) | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | a method           | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.positionViewAtIndex(2, ListView.Beginning) | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | the current row    | ListView |                                | [0, 1, 2, 3, 4, 5] | view.currentIndex = 3                           | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | the current row    | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.currentIndex = 3                           | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | the cache          | ListView |                                | [0, 1, 2, 3, 4, 5] | view.cacheBuffer = 100                          | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | the cache          | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.cacheBuffer = 100                          | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | the margin         | ListView |                                | [0, 1, 2, 3, 4, 5] | view.topMargin = 2                              | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | the margin         | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.topMargin = 2                              | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | no highlight       | ListView |                                | [0, 1, 2, 3, 4, 5] | view.highlightFollowsCurrentItem = false        | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | no highlight       | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.highlightFollowsCurrentItem = false        | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | a width            | ListView |                                | [0, 1, 2, 3, 4, 5] | view.itemAtIndex(2).width = 21                  | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | a width            | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.itemAtIndex(2).width = 21                  | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | a role             | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.set(1, { n: 77 })                          | 7,9 7,9 7,9 7,9 7,9 7,9 |
        | a role             | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.set(1, { n: 77 })                          | 7,9 7,9 7,9 7,9 7,9 7,9 |

    Scenario Outline: <what> puts the rows after the first one, where that is
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got
          ListModel { id: rows }
          <view> {
            id: view
            width: 100; height: 110; model: rows
            <settings>
            delegate: Item { width: 100; height: 20 }
          }
          function at() { return Array.from({ length: 6 }, (_, i) => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
          Component.onCompleted: {
            for (let n = 0; n < 20; n++) rows.append({ n })
            view.forceLayout()
            for (const i of <pushed>) { view.itemAtIndex(i).x = 7; view.itemAtIndex(i).y = 9 }
            <act>
            view.forceLayout()
            got = at()
          }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what                 | view     | settings                       | pushed             | act                       | rows                          |
        | a height             | ListView |                                | [0, 1, 2, 3, 4, 5] | view.height = 120         | 7,9 0,29 0,49 0,69 0,89 0,109 |
        | a height             | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.height = 120         | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a width              | ListView |                                | [0, 1, 2, 3, 4, 5] | view.width = 120          | 7,9 0,29 0,49 0,69 0,89 0,109 |
        | a width              | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.width = 120          | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | the first row alone  | ListView |                                | [0]                | view.height = 120         | 7,9 0,29 0,49 0,69 0,89 0,109 |
        | the first row alone  | GridView | cellWidth: 100; cellHeight: 20 | [0]                | view.height = 120         | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | another row alone    | ListView |                                | [2]                | view.height = 120         | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | another row alone    | GridView | cellWidth: 100; cellHeight: 20 | [2]                | view.height = 120         | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | a new last row       | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.append({ n: 99 })    | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a new last row       | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.append({ n: 99 })    | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a new row further on | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.insert(2, { n: 99 }) | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a new row further on | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.insert(2, { n: 99 }) | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a row that goes      | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.remove(2)            | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a row that goes      | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.remove(2)            | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a row that moves     | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.move(1, 3, 1)        | 0,9 0,29 0,49 0,69 0,89 0,109 |
        | a row that moves     | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.move(1, 3, 1)        | 0,9 0,29 0,49 0,69 0,89 0,109 |

    Scenario Outline: <what> puts the rows from the beginning
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got
          ListModel { id: rows }
          <view> {
            id: view
            width: 100; height: 110; model: rows
            <settings>
            delegate: Item { width: 100; height: 20 }
          }
          function at() { return Array.from({ length: 6 }, (_, i) => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
          Component.onCompleted: {
            for (let n = 0; n < 20; n++) rows.append({ n })
            view.forceLayout()
            for (const i of <pushed>) { view.itemAtIndex(i).x = 7; view.itemAtIndex(i).y = 9 }
            <act>
            view.forceLayout()
            got = at()
          }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what               | view     | settings                       | pushed             | act                                   | rows                          |
        | a new first row    | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.insert(0, { n: 99 })             | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | a new first row    | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.insert(0, { n: 99 })             | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | the first row gone | ListView |                                | [0, 1, 2, 3, 4, 5] | rows.remove(0)                        | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | the first row gone | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | rows.remove(0)                        | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | the model again    | ListView |                                | [0, 1, 2, 3, 4, 5] | view.model = null; view.model = rows  | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | the model again    | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.model = null; view.model = rows  | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | another direction  | ListView |                                | [0, 1, 2, 3, 4, 5] | view.layoutDirection = Qt.RightToLeft | 0,0 0,20 0,40 0,60 0,80 0,100 |
        | another direction  | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3, 4, 5] | view.layoutDirection = Qt.RightToLeft | 0,0 0,20 0,40 0,60 0,80 0,100 |

    Scenario Outline: <what> puts the rows of a list again
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got
          ListView {
            id: view
            width: 100; height: 110; model: 6
            delegate: Item { width: 100; height: 20 }
          }
          function at() { return Array.from({ length: 6 }, (_, i) => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
          Component.onCompleted: {
            view.forceLayout()
            for (let i = 0; i < 6; i++) { const o = view.itemAtIndex(i); o.x = 7; o.y = 9 }
            <act>
            view.forceLayout()
            got = at()
          }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what               | act                             | rows                          |
        | the spacing        | view.spacing = 1                | 7,9 0,30 0,51 0,72 0,93 0,114 |
        | a taller first row | view.itemAtIndex(0).height = 21 | 7,9 0,30 0,50 0,70 0,90 0,110 |
        | a taller third row | view.itemAtIndex(2).height = 21 | 7,9 0,29 0,49 0,70 0,90 0,110 |

  Rule: The view goes by where its rows are

    Scenario Outline: A <view> scrolled to <y> with the rows at <pushed> moved
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got
          property real origin
          property real length
          <view> {
            id: view
            width: 100; height: 110; cacheBuffer: 0; model: <model>; currentIndex: -1
            <settings>
            delegate: Item { width: 100; height: 20 }
          }
          function at() { return Array.from({ length: 8 }, (_, i) => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
          Component.onCompleted: {
            view.forceLayout()
            for (const i of <pushed>) { view.itemAtIndex(i).x = 7; view.itemAtIndex(i).y = <to> }
            view.contentY = <y>
            view.forceLayout()
            got = at()
            origin = view.originY
            length = view.contentHeight
          }
        }
        """
      Then the property "got" of "root" is "<rows>"
      And the property "origin" of "root" is <origin>
      And the property "length" of "root" is <length>

      Examples:
        | view     | settings                       | model | pushed             | to  | y  | rows                                   | origin | length |
        | ListView |                                | 20    | [0, 1, 2, 3, 4, 5] | 9   | 10 | 7,9 7,9 7,9 7,9 7,9 7,9 0,29 0,49      | 9      | 300    |
        | ListView |                                | 20    | [0, 1, 2, 3, 4, 5] | 9   | 40 | - - - - - - 0,29 0,49                  | -91    | 400    |
        | ListView |                                | 20    | [2]                | 9   | 40 | - 0,20 7,9 0,60 0,80 0,100 0,120 0,140 | 0      | 400    |
        | ListView |                                | 20    | [4]                | 9   | 5  | 0,0 0,20 0,40 0,60 7,9 0,100 - -       | 0      | 400    |
        | ListView |                                | 20    | [4]                | 300 | 25 | - 0,20 0,40 0,60 7,300 0,100 0,120 -   | 0      | 400    |
        | GridView | cellWidth: 100; cellHeight: 20 | 20    | [2]                | 9   | 40 | - 0,20 7,9 0,60 0,80 0,100 0,120 0,140 | 0      | 400    |
        | GridView | cellWidth: 100; cellHeight: 20 | 6     | [4]                | 9   | 5  | 0,0 0,20 0,40 0,60 7,9 0,100 - -       | 0      | 120    |
        | GridView | cellWidth: 100; cellHeight: 20 | 6     | [4]                | 300 | 5  | 0,0 0,20 0,40 0,60 7,300 0,100 - -     | 0      | 120    |

    Scenario Outline: A <view> sent to row <row> with the rows at <pushed> moved
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real got
          <view> {
            id: view
            width: 100; height: 100; model: 20
            <settings>
            delegate: Item { width: 100; height: 20 }
          }
          Component.onCompleted: {
            view.forceLayout()
            for (const i of <pushed>) view.itemAtIndex(i).y = 9
            view.positionViewAtIndex(<row>, ListView.Beginning)
            got = view.contentY
          }
        }
        """
      Then the property "got" of "root" is <y>

      Examples:
        | view     | settings                       | pushed       | row | y   |
        | ListView |                                | [2]          | 2   | 9   |
        | ListView |                                | [1]          | 2   | 40  |
        | ListView |                                | [0, 1, 2, 3] | 10  | 200 |
        | GridView | cellWidth: 100; cellHeight: 20 | [2]          | 2   | 9   |
        | GridView | cellWidth: 100; cellHeight: 20 | [1]          | 2   | 40  |
        | GridView | cellWidth: 100; cellHeight: 20 | [0, 1, 2, 3] | 10  | 200 |

    Scenario Outline: The first cell there is stays where it was moved to when <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          GridView {
            id: view
            width: 90; height: 100; cellWidth: 30; cellHeight: 20; cacheBuffer: 0; model: 60
            delegate: Item { width: 30; height: 20 }
          }
          function at() { return [6, 7, 8, 9].map(i => view.itemAtIndex(i)).map(o => `${o.x},${o.y}`).join(" ") }
          Component.onCompleted: {
            view.forceLayout()
            view.contentY = 59
            view.forceLayout()
            for (const i of [6, 7, 8]) view.itemAtIndex(i).y += 7
            <act>
            view.forceLayout()
            got = `${at()} from ${view.originY}`
          }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what                             | act                                                           | rows                           |
        | the cells get taller             | view.cellHeight = 26                                          | 0,47 30,47 60,47 0,73 from -5  |
        | the cells get lower              | view.cellHeight = 16                                          | 0,47 30,47 60,47 0,63 from 15  |
        | the cells get wider              | view.cellWidth = 45                                           | 0,47 45,47 0,67 45,67 from -13 |
        | the view gets narrower           | view.width = 60                                               | 0,47 30,47 0,67 30,67 from -13 |
        | the cells get taller, then wider | view.cellHeight = 26; view.forceLayout(); view.cellWidth = 45 | 0,47 45,47 0,73 45,73 from -31 |

    Scenario Outline: The cell at a point of a grid with <what> is the one that is there
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          GridView {
            id: view
            width: 90; height: 60; cellWidth: 30; cellHeight: 20; cacheBuffer: 0; model: 30
            <settings>
            delegate: Item { width: <size>; height: <size> }
          }
          function at(x, y) {
            const row = view.indexAt(x, y)
            if (view.itemAt(x, y) !== view.itemAtIndex(row)) throw new Error("itemAt")
            return row
          }
          Component.onCompleted: {
            view.forceLayout()
            <act>
            got = <points>.map(p => at(...p)).join(" ")
          }
        }
        """
      Then the property "got" of "root" is "<rows>"

      Examples:
        | what                                | settings                                      | size | act                                                                                  | points                                                  | rows           |
        | nothing moved                       |                                               | 20   |                                                                                      | [[5, 5], [35, 19], [35, 20], [5, 90], [-1, 5], [90, 5]] | 0 1 4 -1 -1 -1 |
        | delegates smaller than it           |                                               | 5    |                                                                                      | [[1, 1], [29, 19], [30, 19], [29, 20]]                  | 0 0 1 3        |
        | delegates larger than it            |                                               | 50   |                                                                                      | [[1, 1], [29, 19], [30, 19], [29, 20]]                  | 0 0 1 3        |
        | the first one moved down            |                                               | 20   | view.itemAtIndex(0).y = 7                                                            | [[5, 5], [5, 8], [29, 26], [5, 27], [35, 5]]            | -1 0 0 3 1     |
        | the first one moved right           |                                               | 20   | view.itemAtIndex(0).x = 7                                                            | [[3, 5], [8, 5], [36, 5], [38, 5]]                      | -1 0 0 1       |
        | a later one moved right             |                                               | 20   | view.itemAtIndex(4).x = 47                                                           | [[32, 25], [48, 25], [76, 25], [78, 25]]                | -1 4 4 5       |
        | one of the next line down           |                                               | 20   | view.itemAtIndex(3).y = 27                                                           | [[5, 22], [5, 28], [5, 45], [5, 47]]                    | -1 3 3 6       |
        | the first one held by a line        |                                               | 20   | const o = view.itemAtIndex(1); o.anchors.top = o.parent.top; o.anchors.topMargin = 7 | [[35, 3], [35, 8], [35, 25], [35, 28]]                  | -1 1 1 4       |
        | one moved, from the bottom          | verticalLayoutDirection: GridView.BottomToTop | 20   | view.itemAtIndex(0).y -= 7                                                           | [[5, -3], [5, -8], [5, -26], [5, -28]]                  | -1 0 0 3       |
        | one moved, from the right           | layoutDirection: Qt.RightToLeft               | 20   | view.itemAtIndex(0).x -= 7                                                           | [[5, 5], [52, 5], [54, 5], [82, 5], [84, 5]]            | 2 1 0 0 -1     |
        | one moved, down its columns         | flow: GridView.FlowTopToBottom                | 20   | view.itemAtIndex(0).x = 7                                                            | [[3, 5], [8, 5], [36, 5], [38, 5]]                      | -1 0 0 3       |
        | the first one moved, laid out again |                                               | 20   | view.itemAtIndex(0).y = 7; view.cellHeight = 26; view.forceLayout()                  | [[5, 5], [5, 8], [5, 32], [5, 34]]                      | -1 0 0 3       |

    Scenario Outline: A row of a <view> that a transition moves is at the point it goes to
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          ListModel { id: rows }
          <view> {
            id: view
            width: 90; height: 60; model: rows
            <settings>
            displaced: Transition { NumberAnimation { properties: "x,y"; duration: 60000 } }
            delegate: Item { width: 30; height: 20 }
          }
          Component.onCompleted: { for (let n = 0; n < 9; n++) rows.append({ n }) }
          Timer {
            interval: 50; running: true
            onTriggered: {
              rows.insert(0, { n: 9 })
              view.forceLayout()
              got = [[5, 5], [35, 5], [65, 5], [5, 25], [35, 25], [5, 45]].map(p => view.indexAt(...p)).join(" ")
            }
          }
        }
        """
      When 200 milliseconds pass
      Then the property "got" of "root" is "<rows>"

      Examples:
        | view     | settings                      | rows           |
        | ListView |                               | 0 -1 -1 1 -1 2 |
        | GridView | cellWidth: 30; cellHeight: 20 | 0 1 2 3 4 6    |

    Scenario: A heading stays when its row is moved, and the row goes back under it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string moved
          property string put
          ListView {
            id: view
            width: 100; height: 100; model: 4
            section.property: "modelData"
            section.delegate: Item { objectName: "heading"; width: 50; height: 5 }
            delegate: Item { width: 100; height: 20 }
          }
          function at() {
            const headings = Array.from(view.contentItem.children).filter(o => o.objectName === "heading")
            return [view.itemAtIndex(0), view.itemAtIndex(1), ...headings].map(o => o.y).sort((a, b) => a - b).join(" ")
          }
          Component.onCompleted: {
            view.forceLayout()
            view.itemAtIndex(0).y = 9
            view.contentY = 3; view.forceLayout(); moved = at()
            view.spacing = 2; view.forceLayout(); put = at()
          }
        }
        """
      Then the property "moved" of "root" is "0 9 25 30 50 75"
      And the property "put" of "root" is "0 5 27 32 54 81"
