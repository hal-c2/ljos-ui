# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html (reuseItems, pooled, reused, editDelegate)
#   https://doc.qt.io/qt-6/qml-qtquick-treeview.html (expand, collapse)
#   https://github.com/hal-c2/ljos-ui/issues/1879
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: The delegates of rows that leave a table are there for those that come
  A row taken out of the model, or folded away in a tree, gives its delegate
  to the pool, and a row that comes takes it from there. An editor on it
  closes.

  `log` is what the delegates said since it was last read, sorted: `made`,
  `pooled`, `reused` and `gone`, each with the row's text.

  Background:
    Given the file "Cell.qml":
      """qml
      import QtQuick
      Item {
        id: cell
        required property var display; required property bool editing
        property Item teller
        function say(what) { teller.said.push(what + " " + display) }
        implicitWidth: 50; implicitHeight: 20
        Component.onCompleted: say("made")
        Component.onDestruction: say("gone")
        TableView.onPooled: say("pooled")
        TableView.onReused: say("reused")
        onEditingChanged: say(editing ? "edited" : "left")
        TableView.editDelegate: Item {
          implicitWidth: 10; implicitHeight: 10
          Component.onDestruction: cell.say("closed")
        }
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"; width: 200; height: 200
        property var said: []; property string log: ""; property string rows: ""; property Item view
        function look() {
          log = said.sort().join(", "); said = []
          rows = Array.from({ length: view.rows }, (_, row) => view.itemAtCell(0, row)?.display ?? "-").join(" ")
        }
      }
      """

  @qt-parity @api-QtQuick.TableView.reuseItems @api-QtQuick.TableView.pooled @api-QtQuick.TableView.reused
  Scenario: A row removed from the model gives its delegate to one added later
    Given the QML:
      """qml
      import Qt.labs.qmlmodels
      import QtQuick
      Main {
        id: root; view: table
        TableModel { id: names; TableModelColumn { display: "name" } rows: ["a", "b", "c"].map(name => ({ name })) }
        TableView { id: table; anchors.fill: parent; model: names; delegate: Cell { teller: root } }
        function take() { names.removeRow(1) }
        function add() { names.appendRow({ name: "d" }) }
      }
      """
    When 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "made a, made b, made c"
    When the method "take" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "pooled b"
    And the property "rows" of "root" is "a c"
    When the method "add" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "reused d"
    And the property "rows" of "root" is "a c d"

  @qt-parity @api-QtQuick.TreeView.collapse @api-QtQuick.TableView.pooled @api-QtQuick.TableView.reused
  Scenario: The rows of a folded branch give their delegates to those unfolded later
    Given the QML:
      """qml
      import Qt.labs.qmlmodels
      import QtQuick
      Main {
        id: root; view: tree
        TreeModel {
          id: names
          TableModelColumn { display: "name" }
          rows: [{ name: "a", rows: [{ name: "a1" }, { name: "a2" }] }, { name: "b" }]
        }
        TreeView { id: tree; anchors.fill: parent; model: names; delegate: Cell { teller: root } }
        function unfold() { tree.expand(0) }
        function fold() { tree.collapse(0) }
      }
      """
    When 200 milliseconds pass
    And the method "unfold" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "made a, made a1, made a2, made b"
    When the method "fold" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "pooled a1, pooled a2"
    And the property "rows" of "root" is "a b"
    When the method "unfold" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "reused a1, reused a2"
    And the property "rows" of "root" is "a a1 a2 b"

  @qt-parity @api-QtQuick.TableView.editDelegate @api-QtQuick.TableView.pooled
  Scenario: The editor of a row that is removed closes with it
    Given the QML:
      """qml
      import Qt.labs.qmlmodels
      import QtQuick
      import QtQml.Models
      Main {
        id: root; view: table
        TableModel { id: names; TableModelColumn { display: "name" } rows: ["a", "b", "c"].map(name => ({ name })) }
        TableView {
          id: table; anchors.fill: parent; model: names; delegate: Cell { teller: root }
          selectionModel: ItemSelectionModel { }
        }
        function edit() { table.edit(table.index(1, 0)) }
        function take() { names.removeRow(1) }
      }
      """
    When 200 milliseconds pass
    And the method "edit" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "edited b, made a, made b, made c"
    When the method "take" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "closed b, left b, pooled b"
    And the property "rows" of "root" is "a c"

  # Qt 6.12 pools the edited row's delegate too when a row above it goes, and
  # shows one row's delegate twice.
  @qt-diverges @api-QtQuick.TableView.editDelegate
  Scenario: An editor stays on its row when one above it is removed
    Given the QML:
      """qml
      import Qt.labs.qmlmodels
      import QtQuick
      import QtQml.Models
      Main {
        id: root; view: table
        TableModel { id: names; TableModelColumn { display: "name" } rows: ["a", "b", "c"].map(name => ({ name })) }
        TableView {
          id: table; anchors.fill: parent; model: names; delegate: Cell { teller: root }
          selectionModel: ItemSelectionModel { }
        }
        function edit() { table.edit(table.index(1, 0)) }
        function take() { names.removeRow(0) }
        function close() { table.closeEditor() }
      }
      """
    When 200 milliseconds pass
    And the method "edit" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    And the method "take" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "pooled a"
    And the property "rows" of "root" is "b c"
    When the method "close" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "log" of "root" is "closed b, left b"
