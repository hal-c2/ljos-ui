# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#rowHeightProvider-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#columnWidthProvider-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#syncView-prop
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Hidden rows and columns of a TableView
  A row or a column of size 0 is hidden: it has no cells and takes no
  spacing, so the lines on both sides of it are one rowSpacing or
  columnSpacing apart, in a view synced to the table as well. Where
  every line is hidden the first one stays, 0 large, in a view that
  showed cells before and in one that is synced to such a view.

  Background:
    Given the file "Lines.qml":
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      Item {
        id: root; objectName: "root"; width: 300; height: 200; property string out: ""
        property var rows: []; property var columns: []
        component Cells: TableView {
          width: 100; height: 110
          delegate: Item { implicitWidth: 30; implicitHeight: 20 }
          model: TableModel {
            TableModelColumn { display: "a" } TableModelColumn { display: "a" } TableModelColumn { display: "a" }
            rows: [{ a: 0 }, { a: 1 }, { a: 2 }]
          }
          function place(i, at, size) { return i ? i[at] + "+" + i[size] : "-" }
          function down() { return [topRow, bottomRow, contentHeight].concat([0, 1, 2].map(r => place(itemAtCell(Qt.point(Math.max(0, leftColumn), r)), "y", "height"))).join(" ") }
          function across() { return [leftColumn, rightColumn, contentWidth].concat([0, 1, 2].map(c => place(itemAtCell(Qt.point(c, Math.max(0, topRow))), "x", "width"))).join(" ") }
        }
        property TableView main: Cells {
          parent: root; rowSpacing: 2; columnSpacing: 2
          rowHeightProvider: r => root.rows.includes(r) ? 0 : 20; columnWidthProvider: c => root.columns.includes(c) ? 0 : 30
        }
        property TableView side: Cells { parent: root; x: 150; syncView: root.main }
        function hide(what, lines) { root[what] = lines; main.forceLayout() }
      }
      """

  Scenario Outline: A hidden <line> takes no spacing, <where>
    Given the QML:
      """qml
      import QtQuick
      Lines { <line>s: <hidden>; function go() { out = main.<way>() + " | " + side.<way>() } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | line   | where          | hidden | way    | out                                                |
      | row    | none is        | []     | down   | 0 2 64 0+20 22+20 44+20 \| 0 2 64 0+20 22+20 44+20 |
      | row    | the first      | [0]    | down   | 1 2 42 - 0+20 22+20 \| 1 2 42 - 0+20 22+20         |
      | row    | between others | [1]    | down   | 0 2 42 0+20 - 22+20 \| 0 2 42 0+20 - 22+20         |
      | row    | the last       | [2]    | down   | 0 1 42 0+20 22+20 - \| 0 1 42 0+20 22+20 -         |
      | row    | all but one    | [0, 1] | down   | 2 2 20 - - 0+20 \| 2 2 20 - - 0+20                 |
      | column | none is        | []     | across | 0 2 94 0+30 32+30 64+30 \| 0 2 94 0+30 32+30 64+30 |
      | column | the first      | [0]    | across | 1 2 62 - 0+30 32+30 \| 1 2 62 - 0+30 32+30         |
      | column | between others | [1]    | across | 0 2 62 0+30 - 32+30 \| 0 2 62 0+30 - 32+30         |
      | column | the last       | [2]    | across | 0 1 62 0+30 32+30 - \| 0 1 62 0+30 32+30 -         |
      | column | all but one    | [0, 1] | across | 2 2 30 - - 0+30 \| 2 2 30 - - 0+30                 |

  Scenario Outline: A <line> hidden by <call> takes no spacing
    Given the QML:
      """qml
      import QtQuick
      Lines {
        main.rowHeightProvider: undefined; main.columnWidthProvider: undefined
        function hide() { main.<call>(1, 0) }
        function go() { out = main.<way>() + " | " + side.<way>() }
      }
      """
    When 50 milliseconds pass
    And the method "hide" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | line   | call           | way    | out                                        |
      | row    | setRowHeight   | down   | 0 2 42 0+20 - 22+20 \| 0 2 42 0+20 - 22+20 |
      | column | setColumnWidth | across | 0 2 62 0+30 - 32+30 \| 0 2 62 0+30 - 32+30 |

  Scenario Outline: Where every <line> is hidden later the first one stays, 0 large
    Given the QML:
      """qml
      import QtQuick
      Lines { function all() { hide("<line>s", [0, 1, 2]) } function none() { hide("<line>s", []) } function go() { out = main.<way>() + " | " + side.<way>() } }
      """
    When 50 milliseconds pass
    And the method "all" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "0 0 0 0+0 - - | 0 0 0 0+0 - -"
    When the method "all" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "0 0 0 0+0 - - | 0 0 0 0+0 - -"
    When the method "none" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<shown>"

    Examples:
      | line   | way    | shown                                              |
      | row    | down   | 0 2 64 0+20 22+20 44+20 \| 0 2 64 0+20 22+20 44+20 |
      | column | across | 0 2 94 0+30 32+30 64+30 \| 0 2 94 0+30 32+30 64+30 |

  Scenario Outline: A view synced to one that never had a <line> to show has the first one, 0 large
    Given the QML:
      """qml
      import QtQuick
      Lines { <line>s: [0, 1, 2]; function go() { out = main.<way>() + " | " + side.<way>() } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "-1 -1 50 - - - | 0 0 50 0+0 - -"

    Examples:
      | line   | way    |
      | row    | down   |
      | column | across |

  Scenario Outline: A view that never had a cell is 50 by 50 whatever its providers say: <given>
    Given the QML:
      """qml
      import QtQuick
      Item { objectName: "root"; width: 300; height: 200; property string out: ""
        function go() { out = [view.topRow, view.leftColumn, view.contentWidth, view.contentHeight].join(" ") }
        TableView { id: view
          model: 8; delegate: Item { implicitWidth: 30; implicitHeight: 20 }
          <given>
        }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "-1 -1 50 50"

    Examples:
      | given                                                                                            |
      | width: 0; height: 100; columnWidthProvider: c => 30; rowHeightProvider: r => 20                  |
      | width: 100; height: 0; columnWidthProvider: c => 30; rowHeightProvider: r => 20                  |
      | width: 100; height: 100; columnWidthProvider: c => 0; rowHeightProvider: r => 20                 |
      | width: 100; height: 100; columnWidthProvider: c => 30; rowHeightProvider: r => 0                 |
      | width: 100; height: 0; columnWidthProvider: c => 30; rowHeightProvider: r => r === 0 ? 0 : 20    |
