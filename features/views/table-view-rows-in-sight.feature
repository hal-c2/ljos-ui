# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#bottomRow-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#isRowLoaded-method
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#rowHeightProvider-prop
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Which rows of a TableView have cells
  A row has cells while some of it is in sight. One that begins exactly
  where the view ends has none, as one that ends where the view begins:
  a view 100 high over rows of 20 shows five. A view that had cells and
  loses its height keeps one row, and one column when it loses its width.

  Background:
    Given the file "Cells.qml":
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      Item {
        id: root; objectName: "root"; width: 300; height: 200; property string out: ""
        property alias view: view
        TableView { id: view
          width: 100; height: 100
          delegate: Item { implicitWidth: 30; implicitHeight: 20 }
          model: TableModel {
            TableModelColumn { display: "a" } TableModelColumn { display: "a" } TableModelColumn { display: "a" } TableModelColumn { display: "a" } TableModelColumn { display: "a" }
            rows: Array.from({ length: 20 }, () => ({ a: 0 }))
          }
        }
        function shown() { return view.topRow + " " + view.bottomRow }
        function loaded(what) { return [0, 1, 2, 3, 4].filter(i => what === "row" ? view.isRowLoaded(i) && view.rowHeight(i) === 20 : view.isColumnLoaded(i) && view.columnWidth(i) === 30).join(",") }
      }
      """

  Scenario Outline: From row to row: <given>
    Given the QML:
      """qml
      import QtQuick
      Cells { <given>; function go() { out = shown() + " " + view.contentHeight } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | given                                                         | out     |
      | view.height: 100                                              | 0 4 400 |
      | view.height: 101                                              | 0 5 400 |
      | view.height: 99                                               | 0 4 400 |
      | view.height: 50; view.rowSpacing: 5                           | 0 1 495 |
      | view.height: 51; view.rowSpacing: 5                           | 0 2 495 |
      | view.height: 20; view.contentY: 20                            | 1 1 400 |
      | view.height: 20; view.contentY: 30                            | 1 2 400 |
      | view.height: 0                                                | -1 -1 50 |

  Scenario Outline: The row where the view ends is asked whether it is hidden: <hidden>
    Given the QML:
      """qml
      import QtQuick
      Cells { view.rowHeightProvider: r => <hidden> ? 0 : 20; function go() { out = shown() + " " + view.contentHeight } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | hidden  | out     |
      | r === 5 | 0 4 380 |
      | r === 6 | 0 4 400 |
      | r === 4 | 0 5 380 |

  Scenario Outline: A view that is scrolled or gets another height: <change>
    Given the QML:
      """qml
      import QtQuick
      Cells { function change() { <change> } function go() { out = shown() } }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | change                                | out |
      | view.contentY = 5                     | 0 5 |
      | view.contentY = 5; view.contentY = 0  | 0 4 |
      | view.contentY = 20                    | 1 5 |
      | view.contentY = 300                   | 15 19 |
      | view.height = 80                      | 0 3 |
      | view.height = 120                     | 0 5 |

  Scenario Outline: A view that loses its room keeps its first row or column in sight: <change>
    Given the QML:
      """qml
      import QtQuick
      Cells { <given>
        function change() { <change> }
        function back() { view.width = 100; view.height = 100 }
        function go() { out = shown() + " " + view.leftColumn + " " + view.rightColumn + " " + view.contentWidth + " " + view.contentHeight }
      }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"
    When the method "back" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<back>"

    Examples:
      | given | change | out | back |
      | view.reuseItems: true | view.height = 0 | 0 0 0 3 150 400 | 0 4 0 3 150 400 |
      | view.reuseItems: false | view.height = 0 | 0 0 0 3 150 400 | 0 4 0 3 150 400 |
      | view.reuseItems: true | view.height = -10 | 0 0 0 3 150 400 | 0 4 0 3 150 400 |
      | view.reuseItems: true | view.width = 0 | 0 4 0 0 150 400 | 0 4 0 3 150 400 |
      | view.reuseItems: true | view.width = 0; view.height = 0 | 0 0 0 0 150 400 | 0 4 0 3 150 400 |
      | view.contentX: 35; view.contentY: 45 | view.width = 0; view.height = 0 | 2 2 1 1 150 400 | 2 7 1 4 150 400 |
      | view.rowSpacing: 10; view.columnSpacing: 10 | view.contentX = 35; view.contentY = 25; view.width = 0; view.height = 0 | 1 1 1 1 190 590 | 1 4 1 3 190 590 |

  Scenario: A row is loaded wherever the view is across
    Given the QML:
      """qml
      import QtQuick
      Cells { function go() { view.contentX = 35; view.contentY = 45; out = loaded("row") + " | " + loaded("column") } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "2,3,4 | 1,2,3,4"
