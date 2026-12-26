# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#rows-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#delegate-prop
#   https://doc.qt.io/qt-6/qml-qtquick-treeview.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A TableView without a delegate says how many rows its model has
  A TableView that has a model and no delegate has no cells to show. Its
  rows and columns are the model's all the same, also after the model gets
  or loses rows, and a view synced to it or a delegate given later finds
  them. (Issue 1959.)

  Background:
    Given the file "Models.qml":
      """qml
      import QtQuick; import QtQml.Models; import Qt.labs.qmlmodels
      Item {
        id: root; objectName: "root"; width: 200; height: 200
        property string out: ""; property string told: ""
        property alias view: view; property alias tree: tree
        property var list: ListModel { ListElement { a: 1 } }
        property var table: TableModel { TableModelColumn { display: "a" } TableModelColumn { display: "b" } rows: [ { a: 1, b: 2 } ] }
        property var branches: TreeModel { TableModelColumn { display: "a" } rows: [ { a: "x", rows: [ { a: "y" }, { a: "z" } ] } ] }
        property int number: 1
        TableView { id: view; objectName: "view"; width: 100; height: 80; onRowsChanged: root.told += rows + " " }
        TreeView { id: tree; objectName: "tree"; width: 100; height: 80; model: root.branches }
        TableView { id: synced; width: 100; height: 80; syncView: view; model: 9; delegate: Rectangle { implicitWidth: 10; implicitHeight: 10 } }
        function seen() { out = [view.rows, view.columns, view.contentHeight].join(" "); told = told.trim() }
        function branch() { out = [tree.rows, tree.columns].join(" ") }
      }
      """

  Scenario Outline: <what>, and the rows of the view follow
    Given the QML:
      """qml
      import QtQuick
      Models { view.model: <model>; function change() { <change> } }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "seen" of "root" is called
    Then the property "out" of "root" is "<out>"
    And the property "told" of "root" is "<told>"
    And the log has no warnings

    Examples: A ListModel
      | what                           | model | change                                  | out   | told   |
      | A row is appended              | list  | list.append({ a: 2 })                   | 2 1 0 | 1 2 |
      | The only row is removed        | list  | list.remove(0)                          | 0 1 0 | 1 0 |
      | The model is cleared           | list  | list.clear()                            | 0 1 0 | 1 0 |
      | A row is set                   | list  | list.set(0, { a: 5 })                   | 1 1 0 | 1   |

    Examples: A TableModel
      | what                           | model | change                                  | out   | told  |
      | A table's row is appended      | table | table.appendRow({ a: 3, b: 4 })         | 2 2 0 | 1 2 |
      | A table's row is removed       | table | table.removeRow(0)                      | 0 2 0 | 1 0 |
      | A table is cleared             | table | table.clear()                           | 0 2 0 | 1 0 |
      | A table gets other rows        | table | table.rows = [ { a: 1, b: 1 }, { a: 2, b: 2 }, { a: 3, b: 3 } ] | 3 2 0 | 1 3 |

    Examples: Another model
      | what                           | model  | change            | out   | told  |
      | A number grows                 | number | number = 4        | 4 1 0 | 1 4 |
      | A model takes the place of one | list   | view.model = 7    | 7 1 0 | 1 7 |

  Scenario: Rows that come and go in one turn leave a table without a delegate with the rows of the model
    Given the QML:
      """qml
      import QtQuick
      Models { view.model: list; function change() { list.append({ a: 2 }); list.remove(0) } }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "seen" of "root" is called
    Then the property "out" of "root" is "1 1 0"
    And the log has no warnings

  Scenario Outline: <what> in a tree without a delegate
    Given the QML:
      """qml
      import QtQuick
      Models { function change() { <change> } }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "branch" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | what                      | change                                            | out |
      | Nothing changes           |                                                   | 1 1 |
      | A row is expanded         | tree.expand(0)                                    | 3 1 |
      | A row is closed again     | tree.expand(0); tree.collapse(0)                  | 1 1 |
      | Rows come under a row     | tree.expand(0); branches.appendRow(tree.index(0, 0), { a: "w" }) | 4 1 |
      | The tree is cleared       | branches.clear()                                  | 0 1 |

  Scenario: A delegate given later shows the rows that came before it
    Given the QML:
      """qml
      import QtQuick
      Models {
        view.model: list
        function change() { list.append({ a: 2 }); list.append({ a: 3 }) }
        function show() { view.delegate = cell }
        function cells() { out = [view.rows, view.contentHeight, view.itemAtCell(0, 2) !== null].join(" ") }
        Component { id: cell; Rectangle { implicitWidth: 20; implicitHeight: 10 } }
      }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "show" of "root" is called
    And 50 milliseconds pass
    And the method "cells" of "root" is called
    Then the property "out" of "root" is "3 30 true"

  Scenario: A view whose delegate is taken away still follows
    Given the QML:
      """qml
      import QtQuick
      Models {
        view.model: list; view.delegate: Rectangle { implicitWidth: 20; implicitHeight: 10 }
        function change() { view.delegate = null }
        function more() { list.append({ a: 2 }) }
      }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "more" of "root" is called
    And 50 milliseconds pass
    And the method "seen" of "root" is called
    Then the property "out" of "root" is "2 1 0"
