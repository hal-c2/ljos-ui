# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html (originX, originY)
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1936

@qt-parity @api-QtQuick.GridView @api-QtQuick.GridView.cellWidth @api-QtQuick.GridView.cellHeight
Feature: The first line of a scrolled grid stays where it is
  Whatever makes a grid lay its cells out again, what is looked at does not
  jump: the first line there is stays, and the lines before it are counted
  back from it. So a grid can start before 0 or after it, as its origin says.

  Scenario Outline: The first line stays with <what>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string got
        ListModel { id: rows }
        GridView {
          id: view
          width: 90; height: 100; cellWidth: 30; cellHeight: 20; cacheBuffer: 0; model: rows
          <settings>
          delegate: Item { width: 30; height: 20 }
        }
        function at(cells) { return cells.map(i => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
        Component.onCompleted: {
          for (let n = 0; n < 60; n++) rows.append({ n })
          view.forceLayout()
          <scrolled>
          view.forceLayout()
          <act>
          view.forceLayout()
          got = `${at(<cells>)}, from ${view.flow ? view.originX : view.originY}`
        }
      }
      """
    Then the property "got" of "root" is "<places>, from <origin>"

    Examples:
      | what                             | settings                                      | scrolled             | act                                                            | cells            | places                     | origin |
      | higher cells                     |                                               | view.contentY = 59   | view.cellHeight = 26                                           | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,66      | -12    |
      | lower cells                      |                                               | view.contentY = 59   | view.cellHeight = 16                                           | [9, 10, 11, 12]  | 0,56 30,56 60,56 0,72      | 8      |
      | wider cells                      |                                               | view.contentY = 59   | view.cellWidth = 45                                            | [6, 7, 8, 9]     | 0,40 45,40 0,60 45,60      | -20    |
      | a narrower view                  |                                               | view.contentY = 59   | view.width = 60                                                | [6, 7, 8, 9]     | 0,40 30,40 0,60 30,60      | -20    |
      | a wider view                     |                                               | view.contentY = 119  | view.width = 150                                               | [15, 16, 19, 20] | 0,100 30,100 120,100 0,120 | 40     |
      | a narrower view and higher cells |                                               | view.contentY = 59   | view.width = 60; view.cellHeight = 26                          | [6, 7, 8, 9]     | 0,40 30,40 0,66 30,66      | -38    |
      | higher cells and back            |                                               | view.contentY = 59   | view.cellHeight = 26; view.forceLayout(); view.cellHeight = 20 | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60      | 0      |
      | no width and back                |                                               | view.contentY = 59   | view.width = 0; view.forceLayout(); view.width = 90            | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60      | 0      |
      | higher cells, at the beginning   |                                               |                      | view.cellHeight = 26                                           | [0, 1, 2, 3]     | 0,0 30,0 60,0 0,26         | 0      |
      | a narrower view, from the bottom | verticalLayoutDirection: GridView.BottomToTop | view.contentY = -159 | view.width = 60                                                | [6, 7, 8, 9]     | 0,-60 30,-60 0,-80 30,-80  | -580   |
      | a narrower view, from the right  | layoutDirection: Qt.RightToLeft               | view.contentY = 59   | view.width = 60                                                | [6, 7, 8, 9]     | 30,40 0,40 30,60 0,60      | -20    |
      | narrower cells, down its columns | flow: GridView.FlowTopToBottom                | view.contentX = 59   | view.cellWidth = 26                                            | [10, 11, 14, 15] | 56,0 56,20 56,80 82,0      | 4      |

  Scenario Outline: The first line stays when <what>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string got
        ListModel { id: rows }
        GridView {
          id: view
          width: 90; height: 100; cellWidth: 30; cellHeight: 20; cacheBuffer: 0; model: rows
          <settings>
          delegate: Item { width: 30; height: 20 }
        }
        function at(cells) { return cells.map(i => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
        Component.onCompleted: {
          for (let n = 0; n < 60; n++) rows.append({ n })
          view.forceLayout()
          view.contentY = <scrolled>
          view.forceLayout()
          <act>
          view.forceLayout()
          got = `${at(<cells>)}, from ${view.originY}`
        }
      }
      """
    Then the property "got" of "root" is "<places>, from <origin>"

    Examples:
      | what                                 | settings                                      | scrolled | act                                                                                      | cells            | places                    | origin |
      | a line before it came                |                                               | 59       | for (let n = 0; n < 3; n++) rows.insert(0, { n })                                        | [9, 10, 11, 12]  | 0,40 30,40 60,40 0,60     | -20    |
      | two lines and a cell before it came  |                                               | 59       | for (let n = 0; n < 7; n++) rows.insert(0, { n })                                        | [12, 13, 14, 15] | 0,40 30,40 60,40 0,60     | -40    |
      | a cell before it came                |                                               | 59       | for (let n = 0; n < 1; n++) rows.insert(0, { n })                                        | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | a line came where it starts          |                                               | 59       | for (let n = 0; n < 3; n++) rows.insert(6, { n })                                        | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | a line after it came                 |                                               | 59       | for (let n = 0; n < 3; n++) rows.insert(9, { n })                                        | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | a line before it went                |                                               | 59       | rows.remove(0, 3)                                                                        | [3, 4, 5, 6]     | 0,40 30,40 60,40 0,60     | 20     |
      | a line and two cells before it went  |                                               | 59       | rows.remove(0, 5)                                                                        | [3, 4, 5, 6]     | 0,40 30,40 60,40 0,60     | 20     |
      | a cell before it went                |                                               | 59       | rows.remove(0)                                                                           | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | it went with all before it           |                                               | 59       | rows.remove(0, 10)                                                                       | [0, 1, 2, 3]     | 0,40 30,40 60,40 0,60     | 40     |
      | it went with two cells before it     |                                               | 59       | rows.remove(4, 3)                                                                        | [3, 4, 5, 6]     | 0,40 30,40 60,40 0,60     | 20     |
      | it went alone                        |                                               | 59       | rows.remove(6, 3)                                                                        | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | every line there was went            |                                               | 59       | rows.remove(0, 30)                                                                       | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | a line before it moved behind it     |                                               | 59       | rows.move(0, 20, 3)                                                                      | [3, 4, 5, 6]     | 0,40 30,40 60,40 0,60     | 20     |
      | a line behind it moved before it     |                                               | 59       | rows.move(20, 0, 3)                                                                      | [9, 10, 11, 12]  | 0,40 30,40 60,40 0,60     | -20    |
      | its first cell moved behind it       |                                               | 59       | rows.move(6, 20, 1)                                                                      | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | a cell went and a line came          |                                               | 59       | rows.remove(0); for (let n = 0; n < 3; n++) rows.insert(0, { n })                        | [9, 10, 11, 12]  | 0,40 30,40 60,40 0,60     | -20    |
      | a line came and went again           |                                               | 59       | for (let n = 0; n < 3; n++) rows.insert(0, { n }); view.forceLayout(); rows.remove(0, 3) | [6, 7, 8, 9]     | 0,40 30,40 60,40 0,60     | 0      |
      | a line came and the cells are higher |                                               | 59       | view.cellHeight = 26; for (let n = 0; n < 3; n++) rows.insert(0, { n })                  | [9, 10, 11, 12]  | 0,40 30,40 60,40 0,66     | -38    |
      | a line came at the beginning         |                                               | 0        | for (let n = 0; n < 3; n++) rows.insert(0, { n })                                        | [0, 1, 2, 3]     | 0,0 30,0 60,0 0,20        | 0      |
      | a line came, from the bottom         | verticalLayoutDirection: GridView.BottomToTop | -159     | for (let n = 0; n < 3; n++) rows.insert(0, { n })                                        | [9, 10, 11, 12]  | 0,-60 30,-60 60,-60 0,-80 | -400   |

  Scenario Outline: The first cell stays where something else moved it when <what>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string got
        ListModel { id: rows }
        GridView {
          id: view
          width: 90; height: 100; cellWidth: 30; cellHeight: 20; cacheBuffer: 0; model: rows
          delegate: Item { width: 30; height: 20 }
        }
        function at(cells) { return cells.map(i => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
        Component.onCompleted: {
          for (let n = 0; n < 60; n++) rows.append({ n })
          view.forceLayout()
          view.contentY = 59
          view.forceLayout()
          view.itemAtIndex(6).y += 5
          <act>
          view.forceLayout()
          got = `${at(<cells>)}, from ${view.originY}`
        }
      }
      """
    Then the property "got" of "root" is "<places>, from <origin>"

    Examples:
      | what                                           | act                                               | cells           | places                | origin |
      | a line before it came                          | for (let n = 0; n < 3; n++) rows.insert(0, { n }) | [9, 10, 11, 12] | 0,45 30,45 60,45 0,65 | -15    |
      | a line before it went                          | rows.remove(0, 3)                                 | [3, 4, 5, 6]    | 0,45 30,45 60,45 0,65 | 25     |
      | a cell came in the middle of the line after it | rows.insert(10, { n: 60 })                        | [6, 7, 8, 9]    | 0,45 30,45 60,45 0,65 | 5      |

  Scenario Outline: Where the first cell was moved to says nothing once <what>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string got
        ListModel { id: rows }
        GridView {
          id: view
          width: 90; height: 100; cellWidth: 30; cellHeight: 20; cacheBuffer: 0; model: rows
          delegate: Item { width: 30; height: 20 }
        }
        function at(cells) { return cells.map(i => view.itemAtIndex(i)).map(o => o ? `${o.x},${o.y}` : "-").join(" ") }
        Component.onCompleted: {
          for (let n = 0; n < 60; n++) rows.append({ n })
          view.forceLayout()
          view.contentY = 59
          view.forceLayout()
          view.itemAtIndex(6).y += 5
          <act>
          view.forceLayout()
          got = `${at(<cells>)}, from ${view.originY}`
        }
      }
      """
    Then the property "got" of "root" is "<places>, from <origin>"

    Examples:
      | what                              | act                       | cells        | places                | origin |
      | it went                           | rows.remove(6)            | [6, 7, 8, 9] | 0,40 30,40 60,40 0,60 | 0      |
      | it went with the line before it   | rows.remove(3, 6)         | [3, 4, 5, 6] | 0,40 30,40 60,40 0,60 | 20     |
      | a cell came before it in its line | rows.insert(6, { n: 60 }) | [6, 7, 8, 9] | 0,40 30,40 60,40 0,60 | 0      |
      | it moved on by one                | rows.move(6, 7, 1)        | [6, 7, 8, 9] | 0,40 30,40 60,40 0,60 | 0      |

  Scenario Outline: A grid whose lines moved on goes by where they start: <go>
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
        Component.onCompleted: {
          view.forceLayout()
          view.contentY = 59
          view.forceLayout()
          view.cellHeight = 26
          view.forceLayout()
          view.<go>
          got = `${view.contentY}, from ${view.originY}, ${view.contentHeight} long`
          view.forceLayout()
          got += `, row 4 at ${view.itemAtIndex(4)?.y}`
        }
      }
      """
    Then the property "got" of "root" is "<place>, from <origin>, 520 long, row 4 at <row 4>"

    Examples:
      | go                                          | place | origin | row 4     |
      | positionViewAtIndex(30, GridView.Beginning) | 248   | -12    | undefined |
      | positionViewAtEnd()                         | 408   | -12    | undefined |
      | positionViewAtIndex(0, GridView.Contain)    | -12   | -12    | 14        |
      | positionViewAtIndex(2, GridView.Beginning)  | -12   | -12    | 14        |
      | positionViewAtBeginning()                   | 0     | 0      | 26        |
      | positionViewAtIndex(0, GridView.Beginning)  | 0     | 0      | 26        |

  Scenario: A grid that has its first row goes back to where that is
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
        Component.onCompleted: {
          view.forceLayout()
          view.contentY = 59
          view.forceLayout()
          view.cellHeight = 26
          view.forceLayout()
          view.contentY = 10
          view.forceLayout()
          view.positionViewAtBeginning()
          got = `${view.contentY}, from ${view.originY}`
        }
      }
      """
    Then the property "got" of "root" is "-12, from -12"
