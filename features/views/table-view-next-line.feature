# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html (Reusing items)
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#reuseItems-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.TableView.reuseItems
Feature: A TableView makes the next row and column with its first cells
  A TableView that begins, or begins anew with another model or delegate,
  makes the cells of the column after those in sight and of the row after
  those too, and pools them: the first line that scrolls in needs no new
  delegate. A view that has cells already makes only those it shows, and so
  does one that does not reuse its delegates.

  Background:
    Given the file "Ahead.qml":
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      Item {
        id: root; objectName: "root"; width: 300; height: 200; property string out: ""
        property alias view: view; property alias cells: cells; property alias other: other
        property var log: ({ made: [], pooled: [], reused: [], gone: [] })
        function go() {
          out = Object.keys(log).filter(k => log[k].length > 0).map(k => k + " " + log[k].sort().join(" ")).join("; ")
          log = { made: [], pooled: [], reused: [], gone: [] }
        }
        component Cell: Item {
          id: cell; implicitWidth: 100; implicitHeight: 20
          property string at: row + "," + column
          Component.onCompleted: root.log.made.push(at)
          Component.onDestruction: root.log.gone.push(at)
          TableView.onPooled: root.log.pooled.push(at)
          TableView.onReused: root.log.reused.push(at)
        }
        Component { id: other; Cell { objectName: "other" } }
        TableModel { id: cells
          TableModelColumn { display: "a" } TableModelColumn { display: "a" } TableModelColumn { display: "a" }
          rows: Array.from({ length: 9 }, () => ({ a: 0 }))
        }
        TableView { id: view; width: 100; height: 40; model: cells; delegate: Cell {} }
      }
      """

  Scenario Outline: The first cells: <given>
    Given the QML:
      """qml
      import QtQuick
      Ahead { <given> }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | given                                        | out |
      | view.height: 40                              | made 0,0 0,1 1,0 1,1 2,0 2,1; pooled 0,1 1,1 2,0 2,1 |
      | view.model: 9                                | made 0,0 1,0 2,0; pooled 2,0 |
      | view.model: 2                                | made 0,0 1,0 |
      | view.width: 300                              | made 0,0 0,1 0,2 1,0 1,1 1,2 2,0 2,1 2,2; pooled 2,0 2,1 2,2 |
      | view.contentY: 0; view.reuseItems: false     | made 0,0 1,0 |
      | view.rowHeightProvider: r => r === 2 ? 0 : 20 | made 0,0 0,1 1,0 1,1 3,0 3,1; pooled 0,1 1,1 3,0 3,1 |
      | view.rowHeightProvider: r => r > 1 ? 0 : 20  | made 0,0 0,1 1,0 1,1; pooled 0,1 1,1 |
      | view.columnWidthProvider: c => c === 1 ? 0 : 100 | made 0,0 0,2 1,0 1,2 2,0 2,2; pooled 0,2 1,2 2,0 2,2 |
      | view.height: 0                               |     |

  Scenario Outline: A view that begins later, or anew: <change>
    Given the QML:
      """qml
      import QtQuick
      Ahead { <given>; function change() { <change> } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | given          | change                | out |
      | view.model: 9; view.height: 0 | view.height = 40 | made 0,0 1,0 2,0; pooled 2,0 |
      | view.model: null | view.model = 9      | made 0,0 1,0 2,0; pooled 2,0 |
      | view.model: 9  | view.model = 8        | made 0,0 1,0 2,0; pooled 2,0; gone 0,0 1,0 2,0 |

  Scenario Outline: The line ahead of a view that begins anew: <change>
    Given the QML:
      """qml
      import QtQuick
      Ahead { <given>; function change() { <change> } function ahead() { out = log.pooled.sort().join(" ") } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "ahead" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | given           | change                | out |
      | view.model: 9   | view.delegate = other | 2,0 |
      | view.width: 300 | cells.rows = [1, 2, 3].map(i => ({ a: i, b: i, c: i })) | 2,0 2,1 2,2 |

  Scenario Outline: A view that has cells makes none ahead: <change>
    Given the QML:
      """qml
      import QtQuick
      Ahead { <given>; function change() { <change> } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | given         | change                   | out |
      | view.model: 9 | view.contentY = 5        | reused 2,0 |
      | view.model: 9 | view.contentY = 20       | pooled 0,0; reused 2,0 |
      | view.width: 300 | view.contentY = 5      | reused 2,0 2,1 2,2 |
      | view.height: 40 | view.contentX = 5      | reused 0,1 1,1 |
      | view.height: 40 | view.contentX = 5; view.contentY = 5 | reused 0,1 1,1 2,0 2,1 |
      | view.model: 9 | view.forceLayout()       |     |
      | view.width: 300 | cells.appendRow({ a: 1, b: 1, c: 1 }) |   |
      | view.model: 9 | view.reuseItems = false  | gone 2,0 |

  Scenario: A TreeView does so too
    Given the QML:
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      Ahead {
        id: ahead
        view.model: null
        TreeView { width: 100; height: 40
          delegate: ahead.other
          model: TreeModel {
            TableModelColumn { display: "a" }
            rows: Array.from({ length: 9 }, () => ({ a: 0 }))
          }
        }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "made 0,0 1,0 2,0; pooled 2,0"
