# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html (model, delegate, itemAtCell, moveRow)
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-objectmodel.html
#   https://doc.qt.io/qt-6/qml-qtquick-treeview.html (model)
#   https://github.com/hal-c2/ljos-ui/issues/1879
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A table shows the rows of a model that brings their delegates
  A `DelegateModel` has its rows' delegate, and an `ObjectModel` the items
  themselves. A table shows them in one column, with what the model brings
  and not with a delegate of its own.

  `shown` is the delegate of each of the table's rows and its y, with `-`
  for a row the table shows none of, and `size` the table's rows and columns
  and its content's size.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 300; height: 300
        property alias table: table; property alias names: names; property alias brought: brought
        property var brings: brought
        property int made: 0; property int gone: 0; property string shown: ""; property string size: ""
        ListModel { id: names }
        DelegateModel {
          id: brought; model: names
          delegate: Rectangle {
            objectName: name + index; implicitWidth: 50; implicitHeight: 20
            Component.onCompleted: root.made++
            Component.onDestruction: root.gone++
          }
        }
        TableView { id: table; width: 100; height: 100; model: root.brings }
        function look() {
          const cells = Array.from({ length: table.rows }, (_, row) => table.itemAtCell(0, row))
          shown = cells.map(o => o ? o.objectName + "@" + o.y : "-").join(" ")
          size = `${table.rows}x${table.columns} ${table.contentWidth}x${table.contentHeight}`
        }
        Component.onCompleted: { for (const n of "abcd") names.append({ name: n }) }
      }
      """

  @qt-parity @api-QtQuick.TableView.model @api-QtQml.Models.DelegateModel
  Scenario: The model's delegate shows its rows in one column
    Given the QML:
      """qml
      Main { }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "a0@0 b1@20 c2@40 d3@60"
    And the property "size" of "root" is "4x1 50x80"
    And the property "made" of "root" is 4

  @qt-parity @api-QtQuick.TableView.model @api-QtQml.Models.DelegateModel
  Scenario Outline: The table follows the model: <what>
    Given the QML:
      """qml
      Main { function change() { <what> } }
      """
    When 200 milliseconds pass
    And the method "change" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "<shown>"
    And the property "size" of "root" is "<size>"

    Examples:
      | what                             | shown                       | size      |
      | names.append({ name: "e" })      | a0@0 b1@20 c2@40 d3@60 e4@80 | 5x1 50x100 |
      | names.insert(0, { name: "z" })   | z0@0 a1@20 b2@40 c3@60 d4@80 | 5x1 50x100 |
      | names.remove(1)                  | a0@0 c1@20 d2@40            | 3x1 50x60 |
      | names.move(0, 2, 1)              | b0@0 c1@20 a2@40 d3@60      | 4x1 50x80 |
      | names.setProperty(1, "name", "q") | a0@0 q1@20 c2@40 d3@60     | 4x1 50x80 |

  @qt-parity @api-QtQuick.TableView.model @api-QtQml.Models.DelegateModel
  Scenario: A cleared model leaves no rows, and one filled again has them
    Given the QML:
      """qml
      Main {
        function clear() { names.clear() }
        function fill() { names.append({ name: "y" }) }
      }
      """
    When 200 milliseconds pass
    And the method "clear" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is ""
    When the method "fill" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "y0@0"

  # Qt 6.12's table does not hear what moves or leaves through a group, and
  # shows the rows as they were.
  @qt-diverges @api-QtQuick.TableView.model @api-QtQml.Models.DelegateModel.items
  Scenario Outline: The table follows the model's groups: <what>
    Given the QML:
      """qml
      import QtQuick
      Main {
        brought.delegate: Component { Item { objectName: name; implicitWidth: 50; implicitHeight: 20 } }
        function change() { <what> }
      }
      """
    When 200 milliseconds pass
    And the method "change" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "<shown>"

    Examples:
      | what                        | shown              |
      | brought.items.move(0, 2, 1) | b@0 c@20 a@40 d@60 |
      | brought.items.remove(0)     | b@0 c@20 d@40      |

  @qt-parity @api-QtQuick.TableView.delegate @api-QtQml.Models.DelegateModel.delegate
  Scenario: The table's own delegate is for models that bring none
    Given the QML:
      """qml
      import QtQuick
      Main {
        function plain() { brings = 2 }
        table.delegate: Component { Item { objectName: "own" + index; implicitWidth: 30; implicitHeight: 10 } }
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "a0@0 b1@20 c2@40 d3@60"
    When the method "plain" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "own0@0 own1@10"
    And the property "gone" of "root" is 4

  # Qt 6.12.1 crashes when a view is given a proxy without a source.
  @ljos-only @api-QtQuick.TableView.delegate @api-QtQml.Models.SortFilterProxyModel.model
  Scenario: A SortFilterProxyModel's source may come after the table has the proxy
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Main {
        id: main
        SortFilterProxyModel { id: proxy }
        brings: proxy
        function plain() { proxy.model = names }
        table.delegate: Component { Item { objectName: "own" + index; implicitWidth: 30; implicitHeight: 10 } }
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is ""
    When the method "plain" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "own0@0 own1@10 own2@20 own3@30"

  # Qt 6.12's proxies refuse a DelegateModel.
  @ljos-only
  Scenario: A SortFilterProxyModel that gets a DelegateModel brings its delegates, until it has another
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Main {
        id: main
        SortFilterProxyModel { id: proxy; model: names }
        brings: proxy
        function plain() { proxy.model = names }
        function bring() { proxy.model = brought }
        table.delegate: Component { Item { objectName: "own" + index; implicitWidth: 30; implicitHeight: 10 } }
      }
      """
    When 200 milliseconds pass
    And the method "bring" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "a0@0 b1@20 c2@40 d3@60"
    When the method "plain" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "own0@0 own1@10 own2@20 own3@30"

  # Qt 6.12.1 crashes when a view is given a proxy without a source.
  @ljos-only @api-QtQuick.TreeView.model @api-QtQml.Models.SortFilterProxyModel.model
  Scenario: A tree takes a SortFilterProxyModel without a source, and shows the one it gets
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 200; height: 200
        ListModel { id: names; ListElement { name: "a" } ListElement { name: "b" } }
        SortFilterProxyModel { id: proxy }
        TreeView {
          objectName: "tree"; width: 100; height: 100; model: proxy
          delegate: Item { implicitWidth: 50; implicitHeight: 20 }
        }
        function give() { proxy.model = names }
      }
      """
    When 200 milliseconds pass
    Then the property "rows" of "tree" is 0
    When the method "give" of "root" is called
    And 200 milliseconds pass
    Then the property "rows" of "tree" is 2

  @qt-parity @api-QtQuick.TableView.model @api-QtQml.Models.DelegateModel.delegate
  Scenario: A DelegateModel without a delegate has no rows until it gets one
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Main {
        id: root
        property Component late: Item { objectName: "late" + index; implicitWidth: 40; implicitHeight: 15 }
        DelegateModel { id: bare; model: 2 }
        brings: bare
        table.delegate: Component { Item { objectName: "own" + index; implicitWidth: 30; implicitHeight: 10 } }
        function give() { bare.delegate = late }
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is ""
    And the property "size" of "root" is "0x1 0x0"
    When the method "give" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "late0@0 late1@15"

  @qt-parity @api-QtQuick.TableView.view @api-QtQml.Models.DelegateModel.delegate
  Scenario Outline: The model's delegate is told its place in the table: <roles>
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        objectName: "root"; width: 200; height: 200; property string got: ""
        ListModel { id: names; ListElement { <first> } ListElement { <second> } }
        TableView {
          id: table; objectName: "table"; width: 100; height: 100
          model: DelegateModel {
            model: names
            delegate: Item {
              required property string name; required property int row; required property int column
              readonly property string at: name + row + "," + column + (TableView.view ? TableView.view.objectName : "")
              implicitWidth: 50; implicitHeight: 20
            }
          }
        }
        function look() { got = [0, 1].map(row => table.itemAtCell(0, row)?.at).join(" ") }
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "got" of "root" is "<got>"

    Examples:
      | roles                | first                        | second                         | got                    |
      | none of those names  | name: "a"                    | name: "b"                      | a0,0table b1,0table    |
      | roles of those names | name: "a"; row: 7; column: 8 | name: "b"; row: 17; column: 18 | a7,8table b17,18table  |

  @qt-parity @api-QtQuick.TableView.model @api-QtQuick.TableView.reuseItems
  Scenario: Only the rows in sight have a delegate, and the pool gives those that come
    Given the QML:
      """qml
      import QtQuick
      Main {
        id: root
        function many() { for (let i = 0; i < 96; i++) names.append({ name: "n" }) }
        function down() { table.positionViewAtRow(50, TableView.AlignTop) }
        function sight() { shown = [0, 49, 50, 52, 99].map(row => table.itemAtCell(0, row)?.objectName ?? "-").join(" ") }
      }
      """
    When the method "many" of "root" is called
    And 200 milliseconds pass
    And the method "down" of "root" is called
    And 200 milliseconds pass
    And the method "sight" of "root" is called
    Then the property "shown" of "root" is "- - n50 n52 -"

  @qt-parity @api-QtQuick.TableView.moveRow @api-QtQuick.TableView.setRowHeight
  Scenario: The table's own order and heights hold for the model's rows, a height with its row
    Given the QML:
      """qml
      Main {
        function change() { table.moveRow(0, 2); table.setRowHeight(0, 35) }
        function back() { table.clearRowReordering() }
      }
      """
    When 200 milliseconds pass
    And the method "change" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "b1@0 c2@35 a0@55 d3@75"
    When the method "back" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "a0@0 b1@20 c2@55 d3@75"

  @qt-parity @api-QtQuick.TableView.model @api-Qt.labs.qmlmodels.TableModel
  Scenario: A table model's other columns are not in a DelegateModel's rows
    Given the QML:
      """qml
      import Qt.labs.qmlmodels
      import QtQuick
      import QtQml.Models
      Main {
        brings: DelegateModel {
          model: TableModel {
            TableModelColumn { display: "x" }
            TableModelColumn { display: "y" }
            rows: [{ x: "p", y: 1 }, { x: "q", y: 2 }]
          }
          delegate: Item { objectName: model.display; implicitWidth: 45; implicitHeight: 25 }
        }
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "p@0 q@25"
    And the property "size" of "root" is "2x1 45x50"

  @qt-parity @api-QtQuick.TableView.model @api-QtQml.Models.ObjectModel
  Scenario Outline: An ObjectModel's items are the rows, <what>
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Main {
        brings: ObjectModel {
          id: items
          Rectangle { objectName: "x"; implicitWidth: 60; implicitHeight: 20 }
          Rectangle { objectName: "y"; implicitWidth: 40; implicitHeight: 30 }
          Rectangle { objectName: "z"; implicitWidth: 50; implicitHeight: 25 }
        }
        function change() { <change> }
      }
      """
    When 200 milliseconds pass
    And the method "change" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "<shown>"
    And the property "size" of "root" is "<size>"

    Examples:
      | what                   | change                   | shown          | size      |
      | as they were given     |                          | x@0 y@20 z@50  | 3x1 60x75 |
      | after one was removed  | items.remove(0)          | y@0 z@30       | 2x1 50x55 |
      | after one was moved    | items.move(0, 2)         | y@0 z@30 x@55  | 3x1 60x75 |

  @qt-parity @api-QtQuick.TreeView.model
  Scenario: A tree has no rows of such a model, and says so
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        objectName: "root"; width: 200; height: 200
        TreeView {
          objectName: "tree"; width: 100; height: 100
          model: DelegateModel { model: 3; delegate: Item { implicitWidth: 50; implicitHeight: 20 } }
        }
      }
      """
    When 200 milliseconds pass
    Then the property "rows" of "tree" is 0
    And the property "columns" of "tree" is 0
    And the log has a warning matching "TreeView only accepts a model of type QAbstractItemModel"

  @qt-parity @api-QtQuick.TableView.model @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: A table shows a combo box's rows while its popup was not opened
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        ComboBox {
          id: box; x: 150; model: 3
          delegate: ItemDelegate { objectName: "d" + index; width: 90; height: 20; implicitHeight: 20; text: index }
        }
        brings: box.delegateModel
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "d0@0 d1@20 d2@40"

  @qt-parity @api-QtQuick.TableView.model @api-QtQuick.ListView.model
  Scenario: A list given the table's model takes its rows, and the table keeps their places
    Given the QML:
      """qml
      import QtQuick
      Main {
        ListView { id: list; x: 150; width: 100; height: 100 }
        function share() { list.model = brought }
        function part() { list.model = null }
        function there() { shown = list.count + " " + (list.itemAtIndex(0)?.objectName ?? "-") }
      }
      """
    When 200 milliseconds pass
    And the method "share" of "root" is called
    And 200 milliseconds pass
    And the method "there" of "root" is called
    Then the property "shown" of "root" is "4 a0"
    When the method "look" of "root" is called
    Then the property "size" of "root" is "4x1 50x80"
    And the property "made" of "root" is 4

  @qt-parity @api-QtQuick.TableView.model
  Scenario Outline: A table leaves the rows <first> shows where they are
    Given the QML:
      """qml
      import QtQuick
      Main {
        id: root
        brings: null
        property string there: ""
        <view>
        function share() { brings = brought }
        function others() { there = Array.from(<parent>.children).map(o => o.objectName).filter(o => o).sort().join(" ") }
      }
      """
    When 200 milliseconds pass
    And the method "share" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    And the method "others" of "root" is called
    Then the property "there" of "root" is "a0 b1 c2 d3"
    And the property "size" of "root" is "4x1 50x80"
    And the property "made" of "root" is 4

    Examples:
      | first         | view                                                                       | parent             |
      | a list        | ListView { id: other; x: 150; width: 100; height: 100; model: root.brought }  | other.contentItem  |
      | another table | TableView { id: other; x: 150; width: 100; height: 100; model: root.brought } | other.contentItem  |
      | a repeater    | Column { id: other; x: 150; Repeater { model: root.brought } }                | other              |
